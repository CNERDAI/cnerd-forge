use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::RwLockReadGuard;

use crate::{AppState, application_contract::LocalCommandId, persistence::Database};

const MODE_CHANGED_EVENT: &str = "workspace-mode://changed";
pub(crate) const ADVANCED_REQUIRED: &str = "Switch to Advanced mode to use this feature.";
const BUSY: &str = "Wait for the current workspace operation to finish before switching modes.";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum WorkspaceMode {
    #[default]
    Manager,
    Advanced,
}

impl WorkspaceMode {
    pub(crate) fn from_storage(value: Option<&str>) -> Self {
        if value == Some("advanced") {
            Self::Advanced
        } else {
            Self::Manager
        }
    }

    pub(crate) fn as_storage_str(self) -> &'static str {
        match self {
            Self::Manager => "manager",
            Self::Advanced => "advanced",
        }
    }
}

#[tauri::command]
pub(crate) fn get_workspace_mode(state: State<'_, AppState>) -> Result<WorkspaceMode, String> {
    state.db.workspace_mode()
}

#[tauri::command]
pub(crate) async fn set_workspace_mode(
    app: AppHandle,
    mode: WorkspaceMode,
    state: State<'_, AppState>,
) -> Result<WorkspaceMode, String> {
    if state.db.workspace_mode()? == mode {
        return Ok(mode);
    }
    let _mode_guard = state.db.workspace_mode_gate.try_write().map_err(|_| BUSY)?;
    if mode == WorkspaceMode::Manager {
        let _permission_guard = state.permission_gate.try_lock().map_err(|_| BUSY)?;
        if state.runtime.is_profile_switching() {
            return Err("Forge is restarting to switch profiles.".into());
        }
        if state.terminal.has_open_terminal()? {
            return Err("Close the project terminal before switching to Manager mode.".into());
        }
        if state.onboarding.is_active().await {
            return Err(
                "Finish or cancel client onboarding before switching to Manager mode.".into(),
            );
        }
        state
            .runtime
            .while_idle(|| state.db.save_workspace_mode(mode))
            .await?;
    } else {
        state.db.save_workspace_mode(mode)?;
    }
    let _ = app.emit(MODE_CHANGED_EVENT, mode);
    Ok(mode)
}

pub(crate) fn begin_advanced(database: &Database) -> Result<RwLockReadGuard<'_, ()>, String> {
    let guard = database.workspace_mode_gate.try_read().map_err(|_| BUSY)?;
    if database.workspace_mode()? != WorkspaceMode::Advanced {
        return Err(ADVANCED_REQUIRED.into());
    }
    Ok(guard)
}

pub(crate) fn guard_workflow_session<'a>(
    database: &'a Database,
    session_id: &str,
) -> Result<Option<RwLockReadGuard<'a, ()>>, String> {
    if database.is_workflow_session(session_id)? {
        return begin_advanced(database).map(Some);
    }
    Ok(None)
}

pub(crate) fn guard_library_location<'a>(
    database: &'a Database,
    action: &str,
) -> Result<Option<RwLockReadGuard<'a, ()>>, String> {
    if action == "terminal" {
        return begin_advanced(database).map(Some);
    }
    Ok(None)
}

pub(crate) fn guard_invoke<'a>(
    database: &'a Database,
    command: &str,
) -> Result<Option<RwLockReadGuard<'a, ()>>, String> {
    if matches!(
        command,
        "create_managed_environment"
            | "archive_environment"
            | "remove_managed_environment"
            | "reconcile_project_environments"
            | "commit_repository_changes"
            | "pull_repository"
            | "push_repository"
            | "start_project_terminal"
            | "start_client_onboarding"
            | "start_collaboration"
            | "select_collaboration_finalizer"
            | "select_collaboration_writer"
            | "retry_collaboration_participant"
            | "quality_resume_collaboration"
            | "create_delivery_workflow"
            | "prepare_workflow_step"
            | "start_workflow_step_session"
            | "attach_workflow_run"
            | "approve_workflow_checkpoint"
            | "set_workflow_step_auto_continue"
            | "auto_continue_workflow_session"
            | "retry_workflow_step"
            | "create_scheduled_workflow"
            | "enqueue_scheduled_workflow_now"
            | "dispatch_scheduled_workflow_run"
            | "inspect_github_source"
            | "review_github_source_items"
            | "import_github_source_item"
            | "request_github_source_ai_review"
            | "search_skill_plugins"
            | "read_skill_plugin"
            | "install_skill_plugin"
            | "uninstall_skill_plugin"
    ) {
        return begin_advanced(database).map(Some);
    }
    Ok(None)
}

pub(crate) fn guard_local(
    database: &Database,
    command: LocalCommandId,
) -> Result<Option<RwLockReadGuard<'_, ()>>, String> {
    use LocalCommandId::*;
    if matches!(
        command,
        EnvironmentCreate | EnvironmentArchive | EnvironmentRemove | EnvironmentReconcile
    ) {
        return begin_advanced(database).map(Some);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::*;

    #[test]
    fn workspace_mode_persists_in_its_own_profile() {
        let root = std::env::temp_dir().join(format!("forge-mode-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let normal_path = root.join("normal.sqlite3");
        let test_path = root.join("test.sqlite3");
        {
            let normal = Database::open(&normal_path).unwrap();
            let test = Database::open(&test_path).unwrap();
            assert_eq!(normal.workspace_mode().unwrap(), WorkspaceMode::Manager);
            normal.save_workspace_mode(WorkspaceMode::Advanced).unwrap();
            assert_eq!(test.workspace_mode().unwrap(), WorkspaceMode::Manager);
        }
        assert_eq!(
            Database::open(&normal_path)
                .unwrap()
                .workspace_mode()
                .unwrap(),
            WorkspaceMode::Advanced
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manager_restricts_entry_points_without_disabling_the_library() {
        let database = Database::open(Path::new(":memory:")).unwrap();
        let advanced_commands = [
            "start_workflow_step_session",
            "auto_continue_workflow_session",
            "dispatch_scheduled_workflow_run",
            "start_collaboration",
            "start_project_terminal",
            "create_managed_environment",
            "start_client_onboarding",
            "inspect_github_source",
            "install_skill_plugin",
            "commit_repository_changes",
            "pull_repository",
            "push_repository",
        ];
        for command in &advanced_commands {
            assert!(matches!(guard_invoke(&database, command), Err(e) if e == ADVANCED_REQUIRED));
        }
        assert!(matches!(
            guard_local(&database, LocalCommandId::EnvironmentCreate),
            Err(e) if e == ADVANCED_REQUIRED
        ));
        for command in [
            "start_agent_session",
            "cancel_delivery_workflow",
            "close_runtime_session",
            "cancel_client_onboarding",
            "list_collaboration_runs",
            "list_github_sources",
            "get_repository_status",
            "get_repository_diff",
            "import_library_item",
            "request_profile_proposal",
            "request_new_skill_proposal",
            "request_project_definition_proposal",
            "save_project_definition",
        ] {
            assert!(
                guard_invoke(&database, command).unwrap().is_none(),
                "{command}"
            );
        }
        assert!(
            guard_local(&database, LocalCommandId::RunCancel)
                .unwrap()
                .is_none()
        );
        assert!(
            guard_library_location(&database, "reveal")
                .unwrap()
                .is_none()
        );
        assert!(
            matches!(guard_library_location(&database, "terminal"), Err(e) if e == ADVANCED_REQUIRED)
        );
        database
            .save_workspace_mode(WorkspaceMode::Advanced)
            .unwrap();
        for command in advanced_commands {
            assert!(
                guard_invoke(&database, command).unwrap().is_some(),
                "{command}"
            );
        }
        let guard = guard_invoke(&database, "start_workflow_step_session").unwrap();
        assert!(guard.is_some());
        assert!(database.workspace_mode_gate.try_write().is_err());
    }
}
