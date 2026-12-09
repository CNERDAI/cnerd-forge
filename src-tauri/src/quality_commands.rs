use crate::{AppState, quality::QualityTask};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

#[tauri::command]
pub fn quality_for_run(
    run_id: String,
    state: State<'_, AppState>,
) -> Result<Option<QualityTask>, String> {
    state.db.quality_for_run(&run_id)
}
#[tauri::command]
pub async fn quality_human_action(
    app: AppHandle,
    task_id: String,
    revision: i64,
    action: String,
    requirement_id: String,
    observation: String,
    paths: Vec<String>,
    passed: bool,
    state: State<'_, AppState>,
) -> Result<QualityTask, String> {
    let task = state.db.quality_get(&task_id)?;
    if task.revision != revision {
        return Err("Task changed; refresh before deciding".into());
    }
    let verb = match action.as_str() {
        "verify" => {
            if passed {
                "Record a passing human observation"
            } else {
                "Record a failed human observation"
            }
        }
        "review_request" => "Request independent review of this verified revision",
        "accept" => "Accept this verified deliverable",
        "close" => "Close this task incomplete",
        "correct" => "Return for correction and invalidate previous evidence",
        "finding" => "Record a blocking finding",
        "resolve" => "Resolve the selected finding",
        "criterion" => "Add an acceptance criterion",
        "objective" => "Revise this objective",
        "evaluation_config" => "Set evaluation configuration and invalidate prior checks",
        _ => return Err("Unknown quality action".into()),
    };
    let requirement = task.requirements.iter().find(|r| r.id == requirement_id);
    let independent = if requirement.is_some_and(|r| r.review) {
        "\nConfirm that you independently reviewed the result, rather than relying only on the implementing agent's claims."
    } else {
        ""
    };
    let message = format!(
        "{verb}?\n\nTask: {}\nRevision: {}\nCheck: {}\nObservation: {}\nArtifacts: {}{independent}\n\nThis records your decision. It does not authorize deployment, publication or other external actions.",
        task.objective,
        revision,
        requirement
            .map(|r| r.label.as_str())
            .unwrap_or(&requirement_id),
        observation,
        paths.join(", ")
    );
    let artifacts_before = state.db.quality_artifacts(&task_id, &paths)?;
    let approved = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .message(message)
            .title("Forge quality decision")
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
    })
    .await
    .map_err(|e| e.to_string())?;
    if !approved {
        return Err("Quality decision cancelled; no change recorded".into());
    }
    let artifacts_after = state.db.quality_artifacts(&task_id, &paths)?;
    if serde_json::to_string(&artifacts_before).ok() != serde_json::to_string(&artifacts_after).ok()
    {
        return Err("Evidence changed during confirmation; inspect it again".into());
    }
    state.db.quality_human_action(
        &task_id,
        revision,
        &action,
        &requirement_id,
        &observation,
        &paths,
        passed,
    )
}
#[tauri::command]
pub async fn quality_qualify(
    app: AppHandle,
    task_id: String,
    revision: i64,
    path: String,
    configuration: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let task = state.db.quality_get(&task_id)?;
    let message = format!(
        "Qualify this definition for the tested configuration?\n\n{}\nFile: {path}\nConfiguration: {configuration}\nSuite: behavior/1\n\nThis requires all six behavioral scenarios, structural validation and independent review. Other configurations remain unqualified.",
        task.objective
    );
    let approved = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .message(message)
            .title("Qualify definition")
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
    })
    .await
    .map_err(|e| e.to_string())?;
    if !approved {
        return Err("Qualification cancelled".into());
    }
    state
        .db
        .quality_qualify(&task_id, revision, &path, &configuration)
}

#[tauri::command]
pub fn quality_resume_collaboration(
    app: AppHandle,
    run_id: String,
    state: State<'_, AppState>,
) -> Result<crate::core::CollaborationRun, String> {
    crate::collaboration::resume_quality(app, state, run_id)
}
#[tauri::command]
pub fn quality_definition_status(
    project_id: String,
    path: String,
    configuration: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .db
        .quality_definition_status(&project_id, &path, &configuration)
}

#[tauri::command]
pub fn quality_begin(
    task_id: String,
    objective: String,
    state: State<'_, AppState>,
) -> Result<QualityTask, String> {
    state.db.quality_begin(&task_id, &objective)
}
