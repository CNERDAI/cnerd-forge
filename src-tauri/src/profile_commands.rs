use crate::{
    AppState,
    app_profiles::{self, ProfileId, ProfileInfo},
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

#[tauri::command]
pub fn get_app_profile() -> Result<ProfileInfo, String> {
    Ok(app_profiles::current()?.info())
}

#[tauri::command]
pub async fn switch_app_profile(
    app: AppHandle,
    profile: ProfileId,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let context = app_profiles::current()?;
    if !context.can_switch {
        return Err("Compiled QA profiles cannot switch to user data.".into());
    }
    if profile == context.selected {
        return Ok(false);
    }
    let _guard = state.permission_gate.lock().await;
    if state.terminal.has_open_terminal()? {
        return Err("Close the project terminal before switching profiles.".into());
    }
    // Prevent new provider launches while confirmation is open, and check queued launches too.
    if state.onboarding.is_active().await {
        return Err("Wait for onboarding to finish or cancel it before switching profiles.".into());
    }
    state.runtime.prepare_profile_switch().await?;
    let dialog_app = app.clone();
    let target = profile.label();
    let approved = tauri::async_runtime::spawn_blocking(move || {
        dialog_app.dialog().message(format!(
            "Restart Forge in the {target} profile?\n\nProjects, teams and history stay saved in their own profile. Unsent messages and unsaved forms will be discarded.\n\nProject files and provider sign-ins are shared. The Test profile is not an execution sandbox."
        )).title("Switch Forge profile").buttons(MessageDialogButtons::OkCancel).blocking_show()
    }).await;
    match approved {
        Ok(true) => (),
        Ok(false) => {
            state.runtime.cancel_profile_switch();
            return Ok(false);
        }
        Err(e) => {
            state.runtime.cancel_profile_switch();
            return Err(e.to_string());
        }
    }
    // Validate the target directory before committing the selection. No data is copied or removed.
    if let Err(error) = context.select(profile) {
        state.runtime.cancel_profile_switch();
        return Err(error);
    }
    // Always deliver ExitRequested so the existing runtime/terminal/local-control cleanup runs.
    app.request_restart();
    Ok(true)
}
