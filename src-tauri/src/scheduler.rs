use chrono::{DateTime, Duration, Utc};
use tauri::AppHandle;
#[cfg(not(feature = "native-qa"))]
use tauri::{Emitter, Manager};

use crate::{
    application_contract::EnvironmentState, persistence::Database, product_mode::WorkspaceMode,
    workflows, workspace,
};

#[cfg(not(feature = "native-qa"))]
use crate::AppState;

pub const EVENT_NAME: &str = "scheduler://changed";

pub const ACTIVE: &str = "active";
pub const PAUSED: &str = "paused";
pub const COMPLETED: &str = "completed";

pub const ONCE: &str = "once";
pub const INTERVAL: &str = "interval";
pub const WORKFLOW_COMPLETED: &str = "workflow_completed";
pub const GIT_DIRTY: &str = "git_dirty";
pub(crate) const GIT_INSPECTION_FAILURE_LIMIT: u8 = 3;

pub const PENDING: &str = "pending";
pub const DISPATCHED: &str = "dispatched";
pub const RUN_COMPLETED: &str = "completed";
pub const ENDED: &str = "ended";
pub const SKIPPED: &str = "skipped";

pub const MIN_INTERVAL_MINUTES: i64 = 15;
pub const MAX_INTERVAL_MINUTES: i64 = 10_080;
pub const MAX_NAME_CHARACTERS: usize = 80;

pub fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.chars().count() < 3 {
        return Err("Give this schedule a short, descriptive name.".to_string());
    }
    if name.chars().count() > MAX_NAME_CHARACTERS {
        return Err(format!(
            "Keep the schedule name under {MAX_NAME_CHARACTERS} characters."
        ));
    }
    Ok(name.to_string())
}

pub fn validate_trigger(
    trigger_kind: &str,
    scheduled_at: Option<&str>,
    interval_minutes: Option<i64>,
    project_is_git: bool,
) -> Result<Option<String>, String> {
    match trigger_kind {
        ONCE => {
            let scheduled_at = scheduled_at
                .ok_or_else(|| "Choose when this one-time schedule should run.".to_string())?;
            let parsed = parse_timestamp(scheduled_at)?;
            if parsed <= Utc::now() {
                return Err("Choose a future time for this one-time schedule.".to_string());
            }
            Ok(Some(parsed.to_rfc3339()))
        }
        INTERVAL => {
            let minutes = interval_minutes.ok_or_else(|| {
                "Choose an interval between 15 minutes and seven days.".to_string()
            })?;
            if !(MIN_INTERVAL_MINUTES..=MAX_INTERVAL_MINUTES).contains(&minutes) {
                return Err("Choose an interval between 15 minutes and seven days.".to_string());
            }
            Ok(None)
        }
        WORKFLOW_COMPLETED => Ok(None),
        GIT_DIRTY if project_is_git => Ok(None),
        GIT_DIRTY => Err("Git-change schedules require a Git project.".to_string()),
        _ => Err("Choose a supported local schedule trigger.".to_string()),
    }
}

pub fn parse_timestamp(value: &str) -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(value)
        .map(|value| value.with_timezone(&Utc))
        .map_err(|_| "The scheduled time is not valid.".to_string())
}

pub fn next_interval_after(
    anchor: DateTime<Utc>,
    now: DateTime<Utc>,
    interval_minutes: i64,
) -> DateTime<Utc> {
    if anchor > now {
        return anchor;
    }
    let interval_seconds = interval_minutes * 60;
    let elapsed = (now - anchor).num_seconds();
    let steps = elapsed.div_euclid(interval_seconds) + 1;
    anchor + Duration::seconds(steps * interval_seconds)
}

pub fn start(app: AppHandle) {
    #[cfg(feature = "native-qa")]
    {
        let _ = app;
        return;
    }
    #[cfg(not(feature = "native-qa"))]
    tauri::async_runtime::spawn(async move {
        loop {
            let result = {
                let state = app.state::<AppState>();
                tick(&state.db)
            };
            crate::provider_lifecycle::service_result(
                "scheduler",
                result.as_ref().map(|_| ()).map_err(Clone::clone),
            );
            match result {
                Ok(true) => {
                    let _ = app.emit(EVENT_NAME, serde_json::json!({"error": null}));
                }
                Ok(false) => {}
                Err(error) => {
                    let _ = app.emit(EVENT_NAME, serde_json::json!({"error": format!("The scheduler could not update history. Check storage before retrying. {}", crate::provider_lifecycle::diagnostic(&error))}));
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        }
    });
}

pub fn tick(database: &Database) -> Result<bool, String> {
    tick_at(database, &Utc::now().to_rfc3339())
}

pub(crate) fn tick_at(database: &Database, timestamp: &str) -> Result<bool, String> {
    let Ok(_mode_guard) = database.workspace_mode_gate.try_read() else {
        return Ok(false);
    };
    if database.workspace_mode()? != WorkspaceMode::Advanced {
        return Ok(false);
    }
    parse_timestamp(timestamp)?;
    let mut changed = database.evaluate_schedules(&timestamp)?;
    for (schedule_id, environment) in database.git_condition_schedules()? {
        if environment.state != EnvironmentState::Ready {
            database.record_schedule_evaluation_error(
                &schedule_id,
                &format!(
                    "Schedule paused because its environment is {}. Reconcile or choose a healthy environment before resuming.",
                    environment_state_label(environment.state)
                ),
                &timestamp,
            )?;
            changed = true;
            continue;
        }
        match workspace::inspect_workspace(&environment.workspace_path) {
            Ok(status) => {
                changed |= database.record_git_condition(
                    &schedule_id,
                    status.workspace_kind == "git" && status.is_dirty,
                    &timestamp,
                )?;
            }
            Err(error) => {
                changed |= database.record_git_inspection_error(&schedule_id, &error, timestamp)?
            }
        }
    }
    changed |= database.dispatch_yolo_scheduled_runs()?;
    Ok(changed)
}

fn environment_state_label(state: EnvironmentState) -> &'static str {
    match state {
        EnvironmentState::Creating => "creating",
        EnvironmentState::Ready => "ready",
        EnvironmentState::Archived => "archived",
        EnvironmentState::Missing => "missing",
        EnvironmentState::Locked => "locked",
        EnvironmentState::Error => "inconsistent",
        EnvironmentState::Removed => "removed",
    }
}

pub fn validate_workflow_inputs(objective: &str, retry_limit: i64) -> Result<String, String> {
    let objective = workflows::validate_objective(objective)?;
    workflows::validate_retry_limit(retry_limit)?;
    Ok(objective)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{persistence::SOFTWARE_DEVELOPMENT_GROUP_ID, workspace::WorkspaceStatus};
    use std::path::Path;

    #[test]
    fn interval_catch_up_advances_to_one_future_occurrence() {
        let anchor = parse_timestamp("2026-08-25T12:00:00Z").expect("anchor");
        let now = parse_timestamp("2026-08-25T15:05:00Z").expect("now");
        assert_eq!(
            next_interval_after(anchor, now, 60).to_rfc3339(),
            "2026-08-25T16:00:00+00:00"
        );
    }

    #[test]
    fn scheduler_inputs_are_bounded() {
        assert!(validate_name("Nightly review").is_ok());
        assert!(validate_name("x").is_err());
        assert!(validate_trigger(INTERVAL, None, Some(15), false).is_ok());
        assert!(validate_trigger(INTERVAL, None, Some(14), false).is_err());
        assert!(validate_trigger(GIT_DIRTY, None, None, true).is_ok());
        assert!(validate_trigger(GIT_DIRTY, None, None, false).is_err());
    }

    #[test]
    fn manager_skips_due_schedules_and_preserves_their_saved_state() {
        let database = Database::open(Path::new(":memory:")).unwrap();
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Mode fixture".into(),
                workspace_path: std::env::temp_dir().to_string_lossy().into_owned(),
                workspace_kind: "folder".into(),
                branch: String::new(),
                is_dirty: false,
            })
            .unwrap();
        let preview = database
            .preview_agent_group_application(&project.id, SOFTWARE_DEVELOPMENT_GROUP_ID)
            .unwrap();
        database
            .commit_agent_group_application(
                &project.id,
                SOFTWARE_DEVELOPMENT_GROUP_ID,
                &preview.preview_fingerprint,
                r#"{"groupId":"cnerd:agent-group:software-development","revision":1}"#,
                &[],
                &[],
            )
            .unwrap();
        database
            .save_workspace_mode(WorkspaceMode::Advanced)
            .unwrap();
        database
            .create_scheduled_workflow(
                &project.id,
                "Due check",
                "Review the local fixture",
                0,
                ONCE,
                Some("2100-01-02T00:00:00Z"),
                None,
                None,
            )
            .unwrap();
        let original = database.list_scheduled_workflows(&project.id).unwrap();

        database
            .save_workspace_mode(WorkspaceMode::Manager)
            .unwrap();
        let evaluation = "2100-01-03T00:00:00Z";
        assert!(!tick_at(&database, evaluation).unwrap());
        assert_eq!(
            database.list_scheduled_workflows(&project.id).unwrap(),
            original
        );
        assert!(
            database
                .list_delivery_workflows(&project.id)
                .unwrap()
                .is_empty()
        );

        database
            .save_workspace_mode(WorkspaceMode::Advanced)
            .unwrap();
        assert!(tick_at(&database, evaluation).unwrap());
        let schedules = database.list_scheduled_workflows(&project.id).unwrap();
        assert_eq!(schedules[0].runs.len(), 1);
        assert_eq!(schedules[0].runs[0].state, PENDING);
    }
}
