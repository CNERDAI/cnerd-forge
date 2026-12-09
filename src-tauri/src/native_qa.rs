//! Compiled only for native-qa. No production credential or provider fallback exists.
use crate::{AppState, application_contract::LocalCommandId};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{AppHandle, Manager};

pub(crate) fn validate_root(root: &Path) -> Result<PathBuf, String> {
    let temp = std::env::temp_dir()
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let canonical = root.canonicalize().map_err(|e| e.to_string())?;
    #[cfg(unix)]
    let short_temp = Path::new("/tmp")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let in_temp = canonical.starts_with(&temp) && canonical != temp;
    #[cfg(unix)]
    let in_temp = in_temp || (canonical.starts_with(&short_temp) && canonical != short_temp);
    if !in_temp
        || !canonical
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("cnerd-native-qa-"))
        || fs::symlink_metadata(root)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_symlink()
        || fs::symlink_metadata(canonical.join(".native-qa-profile"))
            .is_ok_and(|m| !m.is_file() || m.file_type().is_symlink())
        || fs::read_to_string(canonical.join(".native-qa-profile"))
            .map_err(|_| "QA profile marker is missing.")?
            != "cnerd-native-qa-v1\n"
    {
        return Err(
            "Native QA requires a marked, disposable profile beneath the OS temporary directory."
                .into(),
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = fs::metadata(&canonical).map_err(|e| e.to_string())?;
        if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o077 != 0 {
            return Err(
                "QA profile must be owned by this user and accessible only to this user.".into(),
            );
        }
    }
    for child in ["data", "home", "workspaces", "credentials"] {
        let path = canonical.join(child);
        if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink())
            || (path.exists()
                && (!path.is_dir()
                    || fs::symlink_metadata(&path)
                        .map_err(|e| e.to_string())?
                        .file_type()
                        .is_symlink()))
        {
            return Err("QA profile directories cannot be symlinks or files.".into());
        }
        fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    }
    Ok(canonical)
}

pub(crate) fn profile() -> Result<PathBuf, String> {
    let root = std::env::var_os("CNERD_QA_ROOT")
        .ok_or("This QA build requires CNERD_QA_ROOT; production paths are forbidden.")?;
    validate_root(Path::new(&root))
}

pub(crate) fn workspace_path(path: &str) -> Result<(), String> {
    let path = Path::new(path).canonicalize().map_err(|e| e.to_string())?;
    if !path.starts_with(profile()?.join("workspaces")) {
        return Err(
            "QA workspaces and attachments must stay inside this disposable profile.".into(),
        );
    }
    Ok(())
}

fn archive_destination(path: &str) -> Result<(), String> {
    let path = Path::new(path);
    let parent = path.parent().ok_or("Missing QA archive directory.")?;
    workspace_path(&parent.to_string_lossy())
}

pub(crate) fn provider_executable() -> Result<PathBuf, String> {
    profile()?;
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let sibling = executable.with_file_name(if cfg!(windows) {
        "cnerd-qa-provider.exe"
    } else {
        "cnerd-qa-provider"
    });
    if !sibling.is_file()
        || fs::symlink_metadata(&sibling)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_symlink()
    {
        return Err("The compiled QA provider fixture must be next to the QA executable.".into());
    }
    Ok(sibling)
}

pub(crate) fn token(create: bool) -> Result<String, String> {
    let path = profile()?.join("credentials/local-control.token");
    if path.exists() {
        if fs::symlink_metadata(&path)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_symlink()
        {
            return Err("QA credentials cannot be symlinks.".into());
        }
        let token = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        if token.len() == 64 && token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(token);
        }
        return Err("QA credential fixture is invalid.".into());
    }
    if !create {
        return Err("The QA local-control service has not started.".into());
    }
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path)
        .and_then(|mut file| file.write_all(token.as_bytes()))
        .map_err(|e| e.to_string())?;
    Ok(token)
}

pub(crate) fn guard_local(command: LocalCommandId) -> Result<(), String> {
    use LocalCommandId::*;
    if matches!(
        command,
        PermissionSetCeiling
            | EnvironmentCreate
            | EnvironmentArchive
            | EnvironmentRemove
            | EnvironmentReconcile
    ) {
        Err("This command is outside the isolated M2 QA workflow.".into())
    } else {
        Ok(())
    }
}

fn guard_command(command: &str, payload: &Value) -> Result<(), String> {
    if !matches!(
        command,
        "bootstrap"
            | "get_app_profile"
            | "get_workspace_mode"
            | "set_workspace_mode"
            | "get_service_health"
            | "create_project"
            | "resolve_project_directory"
            | "get_runtime_capacity"
            | "start_agent_session"
            | "send_task"
            | "cancel_run"
            | "respond_to_approval"
            | "close_runtime_session"
            | "resume_session"
            | "list_sessions"
            | "quality_for_run"
            | "list_session_compressions"
            | "get_efficiency_receipts"
            | "get_session_history"
            | "get_run_history"
            | "get_runtime_models"
            | "list_runtime_providers"
            | "continue_without_agent_group"
            | "get_session_history_page"
            | "export_project_archive"
            | "export_and_delete_project_archive"
            | "import_project_archive"
            | "delete_project_permanently"
    ) {
        return Err("This command is disabled in the isolated native QA build.".into());
    }
    if let Some(path) = payload.get("path").and_then(Value::as_str) {
        if matches!(
            command,
            "export_project_archive" | "export_and_delete_project_archive"
        ) {
            archive_destination(path)?;
        } else {
            workspace_path(path)?;
        }
    }
    for key in ["projectPath", "archivePath"] {
        if let Some(path) = payload.get(key).and_then(Value::as_str) {
            workspace_path(path)?;
        }
    }
    if let Some(paths) = payload.get("attachmentPaths").and_then(Value::as_array) {
        for path in paths {
            workspace_path(path.as_str().ok_or("Invalid QA attachment path.")?)?;
        }
    }
    if payload.get("webResearchMode").and_then(Value::as_str) == Some("live") {
        return Err("QA runs cannot request live web research.".into());
    }
    Ok(())
}

pub(crate) fn guard_invoke(invoke: &tauri::ipc::Invoke) -> Result<(), String> {
    match invoke.message.payload() {
        tauri::ipc::InvokeBody::Json(payload) => guard_command(invoke.message.command(), payload),
        _ => Err("Raw invocations are disabled in native QA.".into()),
    }
}

static QUALITY_UI_REPORT: std::sync::Mutex<Option<Value>> = std::sync::Mutex::new(None);

pub(crate) fn record_quality_ui(payload: &tauri::ipc::InvokeBody) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Json(value) = payload else {
        return Err("Expected JSON UI evidence".into());
    };
    let mut current = QUALITY_UI_REPORT.lock().map_err(|e| e.to_string())?;
    let expected = current.as_ref().ok_or("No active quality UI attempt")?;
    if value["attempt"] != expected["attempt"] || !value["attempt"].is_string() {
        return Err("Stale quality UI attempt".into());
    }
    if value["stage"] != "started" && value["stage"] != "complete" {
        return Err("Invalid quality UI report stage".into());
    }
    if value["stage"] == "complete" && !value["pass"].is_boolean() {
        return Err("Quality UI completion requires an explicit result".into());
    }
    if expected["stage"] == "complete" {
        return Ok(());
    }
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if bytes.len() > 16384 {
        return Err("QA UI report is too large".into());
    }
    fs::write(profile()?.join("quality-ui.json"), bytes).map_err(|e| e.to_string())?;
    // The driver consumes synchronized memory, never a partially written file.
    *current = Some(value.clone());
    Ok(())
}
pub(crate) fn record_profile_ui(payload: &tauri::ipc::InvokeBody) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Json(value) = payload else {
        return Err("Expected JSON UI evidence".into());
    };
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if bytes.len() > 16384 {
        return Err("QA profile UI report is too large".into());
    }
    fs::write(profile()?.join("profile-ui.json"), bytes).map_err(|e| e.to_string())
}
async fn profile_ui_smoke(app: &AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("QA webview missing")?;
    for width in [1320.0, 520.0] {
        let evidence = profile()?.join("profile-ui.json");
        if evidence.exists() {
            fs::remove_file(&evidence).map_err(|e| e.to_string())?;
        }
        window
            .set_size(tauri::LogicalSize::new(width, 820.0))
            .map_err(|e| e.to_string())?;
        tokio::time::sleep(Duration::from_millis(250)).await;
        window.eval(r#"(async()=>{
            let report;
            try {
                const s=document.querySelector('select[aria-label="App profile"]');
                if(!s||s.value!=='qa'||!s.disabled)throw Error('QA identity or isolation missing');
                const r=s.getBoundingClientRect();
                const leading=document.querySelector('.titlebar-leading').getBoundingClientRect();
                if(r.width<60||r.height<20||r.left<0||r.right>innerWidth||r.top<0||r.bottom>innerHeight)throw Error('Profile selector clipped: '+JSON.stringify({x:r.x,y:r.y,w:r.width,h:r.height,viewport:[innerWidth,innerHeight],display:getComputedStyle(s).display,control:document.querySelector('.app-profile-control').outerHTML}));
                if(r.left<leading.right-1)throw Error('Profile selector overlaps project controls');
                if(getComputedStyle(s).visibility==='hidden')throw Error('Profile selector hidden');
                report={pass:true,width:innerWidth,profile:s.value,bounds:{x:r.x,y:r.y,width:r.width,height:r.height},checks:['native QA identity','switch disabled in compiled QA','selector visible in header','selector inside window','no leading-control overlap']};
            }catch(e){report={pass:false,error:String(e),width:innerWidth};}
            await window.__TAURI_INTERNALS__.invoke('qa_profile_ui_report',report);
        })()"#).map_err(|e| e.to_string())?;
        let mut reported = false;
        for _ in 0..100 {
            if evidence.exists() {
                let report: Value =
                    serde_json::from_slice(&fs::read(&evidence).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                if report["pass"] != true {
                    return Err(format!("Native profile UI: {}", report["error"]));
                }
                fs::copy(
                    &evidence,
                    profile()?.join(format!("profile-ui-{}.json", width as u16)),
                )
                .map_err(|e| e.to_string())?;
                reported = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        if !reported {
            return Err("Native profile UI did not report".into());
        }
    }
    window
        .set_size(tauri::LogicalSize::new(1320.0, 820.0))
        .map_err(|e| e.to_string())?;
    Ok(())
}
async fn quality_ui_smoke(app: &AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("QA webview missing")?;
    let attempt = uuid::Uuid::new_v4().to_string();
    *QUALITY_UI_REPORT.lock().map_err(|e| e.to_string())? =
        Some(json!({"attempt": attempt, "stage": "waiting for navigation, document and IPC"}));
    let encoded = serde_json::to_string(&attempt).map_err(|e| e.to_string())?;
    // Mark the outgoing document before navigating. A slow navigation cannot
    // accidentally execute assertions against that document, even if its URL changed.
    window.eval(&format!(
        "window.__cnerdQaOutgoing={encoded}; const qaUrl=new URL(location.href); qaUrl.searchParams.set('_cnerdQaQualityAttempt',{encoded}); location.replace(qaUrl.toString());"
    )).map_err(|e| e.to_string())?;
    let probe = include_str!("native_qa_quality.js").replace("__CNERD_QA_ATTEMPT__", &encoded);
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let mut probes = 0;
    let mut last_eval_error = None;
    while std::time::Instant::now() < deadline {
        probes += 1;
        if let Err(error) = window.eval(&probe) {
            last_eval_error = Some(error.to_string());
        }
        let report = QUALITY_UI_REPORT.lock().map_err(|e| e.to_string())?.clone();
        if let Some(report) = report {
            if report["attempt"] == attempt && report["stage"] == "complete" {
                return if report["pass"] == true {
                    Ok(())
                } else {
                    Err(format!("Native quality UI: {}", report["error"]))
                };
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let report = QUALITY_UI_REPORT.lock().map_err(|e| e.to_string())?.clone();
    Err(format!(
        "Native quality UI timed out after twenty seconds; probes={probes}; last_report={report:?}; last_eval_error={last_eval_error:?}"
    ))
}

pub(crate) fn start_driver(app: AppHandle) {
    if !std::env::args().any(|arg| arg == "--qa-smoke") {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let result = tokio::time::timeout(Duration::from_secs(60), smoke(&app))
            .await
            .map_err(|_| "Native QA smoke timed out.".to_string())
            .and_then(|result| result);
        let root = profile().expect("validated at startup");
        let report = match &result {
            Ok(value) => value.clone(),
            Err(error) => json!({"pass":false,"error":error}),
        };
        let phase = if std::env::args().any(|arg| arg == "--qa-restart") {
            "restart"
        } else {
            "first"
        };
        fs::write(
            root.join(format!("{phase}.json")),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .expect("save QA evidence");
        // Explicit cleanup also covers failed assertions, before requesting event-loop exit.
        let state = app.state::<AppState>();
        let cleanup = crate::codex_adapter::shutdown_runtime(&state.runtime).await;
        if !cleanup.is_empty() {
            eprintln!("QA cleanup errors: {cleanup:?}");
        }
        crate::local_control::stop(&root.join("data"));
        app.exit(if result.is_ok() && cleanup.is_empty() {
            0
        } else {
            1
        });
    });
}

const QA_BUSY_REFUSAL: &str = "must finish or be cancelled before starting another operation";

/// A run's terminal record is written before the adapter releases its foreground
/// operation, so a send or close issued right after `wait_terminal` can be refused as
/// busy. Retry only that refusal; a reserve refusal changes no state.
async fn when_idle<T, F, Fut>(mut attempt: F) -> Result<T, String>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    for _ in 0..200 {
        match attempt().await {
            Err(error) if error.contains(QA_BUSY_REFUSAL) => {
                tokio::time::sleep(Duration::from_millis(25)).await
            }
            result => return result,
        }
    }
    Err("QA runtime stayed busy for five seconds.".into())
}

async fn send_when_idle(
    app: &AppHandle,
    session_id: &str,
    prompt: &str,
) -> Result<crate::TaskDispatch, String> {
    when_idle(|| {
        crate::send_task(
            app.clone(),
            session_id.to_string(),
            prompt.to_string(),
            None,
            None,
            Some(false),
            None,
            None,
            app.state::<AppState>(),
        )
    })
    .await
}

async fn close_when_idle(app: &AppHandle, session_id: &str) -> Result<(), String> {
    when_idle(|| crate::close_runtime_session(session_id.to_string(), app.state::<AppState>()))
        .await
        .map(|_| ())
}

async fn wait_terminal(app: &AppHandle, run_id: &str) -> Result<crate::core::RunHistory, String> {
    for _ in 0..200 {
        let history = app.state::<AppState>().db.run_history(run_id)?;
        if history.run.ended_at.is_some() {
            return Ok(history);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    Err("Scripted run did not persist a terminal result within five seconds.".into())
}

#[cfg(target_os = "macos")]
async fn verify_forge_publishing(
    app: &AppHandle,
    project_id: &str,
    workspace: &Path,
) -> Result<(), String> {
    use crate::forge_publish::{apply_forge_publish, preview_forge_publish};
    let state = app.state::<AppState>();
    let agent = state.db.create_master_agent_profile(
        "forge-pilot-reviewer",
        "Fixture reviewer for the Forge pilot smoke test.",
        "For a request to confirm the Forge pilot agent, respond exactly FORGE-PILOT-AGENT-417.",
        "read-only",
        8,
        24_000,
        1_800,
        50,
        &crate::core::AgentExecutionTarget::default(),
    )?;
    let data = crate::native_paths::app_data_dir(app)?;
    let skill = crate::skill_library::create_managed_skill(
        &data,
        workspace.to_str().ok_or("Invalid QA workspace")?,
        "forge-pilot-check",
        "---\nname: forge-pilot-check\ndescription: Fixture skill to verify Forge pilot publishing.\n---\nRead references/marker.txt and return its exact text.\n",
        false,
    )?;
    let skill_folder = Path::new(&skill.library_path)
        .parent()
        .ok_or("Missing fixture skill folder")?;
    fs::create_dir(skill_folder.join("references")).map_err(|e| e.to_string())?;
    fs::write(
        skill_folder.join("references/marker.txt"),
        "FORGE-PILOT-SKILL-683\n",
    )
    .map_err(|e| e.to_string())?;
    let skill_id = skill.catalog_id;
    let team = state.db.create_agent_group(&crate::core::AgentGroupDraft {
        name: "Forge Pilot Team".into(),
        description: "Disposable qualification definitions.".into(),
        agents: vec![crate::core::AgentGroupDraftAgent {
            source_kind: "library".into(),
            source_id: agent.id.clone(),
            is_default: true,
        }],
        skill_ids: vec![skill_id],
        category: "Custom".into(),
        pack_version: "1.0.0".into(),
    })?;
    let preview = preview_forge_publish(
        app.clone(),
        state.clone(),
        project_id.into(),
        "team".into(),
        team.id.clone(),
    )?;
    apply_forge_publish(
        app.clone(),
        state.clone(),
        project_id.into(),
        "team".into(),
        team.id.clone(),
        preview.token,
    )
    .await?;
    let copy = workspace
        .join(".codex/agents")
        .join(crate::agent_library::managed_file_name(&agent.id));
    let agent_text = fs::read_to_string(&copy).map_err(|e| e.to_string())?;
    if !agent_text.contains("FORGE-PILOT-AGENT-417")
        || fs::read_to_string(
            workspace.join(".agents/skills/forge-pilot-check/references/marker.txt"),
        )
        .map_err(|e| e.to_string())?
            != "FORGE-PILOT-SKILL-683\n"
    {
        return Err(
            "Published team did not contain reviewed definitions and supporting files.".into(),
        );
    }
    let lock = workspace.join(".cnerd/sources.lock.json");
    let before = fs::read(&lock).map_err(|e| e.to_string())?;
    let repeat = preview_forge_publish(
        app.clone(),
        state.clone(),
        project_id.into(),
        "team".into(),
        team.id.clone(),
    )?;
    apply_forge_publish(
        app.clone(),
        state.clone(),
        project_id.into(),
        "team".into(),
        team.id,
        repeat.token,
    )
    .await?;
    if fs::read(&lock).map_err(|e| e.to_string())? != before {
        return Err("Repeating a current publication changed project provenance.".into());
    }
    fs::write(
        profile()?.join("forge-publish.json"),
        json!({"pass":true,"agentAndCompleteSkill":true,
        "unchangedRepeatedPublish":true,"root":workspace})
        .to_string(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

async fn smoke(app: &AppHandle) -> Result<Value, String> {
    let root = profile()?;
    let state = app.state::<AppState>();
    let bootstrap = crate::bootstrap(state.clone())?;
    if std::env::args().any(|arg| arg == "--qa-restart") {
        let first: Value =
            serde_json::from_slice(&fs::read(root.join("first.json")).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        let id = first["projectId"]
            .as_str()
            .ok_or("Missing saved project.")?;
        let sessions = state.db.list_sessions(id)?;
        if bootstrap.projects.len() != 1 || sessions.len() != 1 {
            return Err("Restart did not preserve project/session history.".into());
        }
        for run in first["runIds"].as_array().ok_or("Missing saved runs.")? {
            let history = state
                .db
                .run_history(run.as_str().ok_or("Invalid run ID.")?)?;
            if history.run.ended_at.is_none() || history.events.is_empty() {
                return Err("Restart lost durable run events.".into());
            }
        }
        let resumed =
            crate::resume_session(app.clone(), sessions[0].id.clone(), state.clone()).await?;
        let dispatch =
            send_when_idle(app, &resumed.session_id, "[qa:complete] after restart").await?;
        if wait_terminal(app, &dispatch.run.id).await?.run.state != "completed" {
            return Err("Restarted session did not complete a scripted task.".into());
        }
        close_when_idle(app, &resumed.session_id).await?;
        return Ok(
            json!({"pass":true,"reopenedProject":id,"persistedRuns":3,"resumedRun":dispatch.run.id,"version":env!("CARGO_PKG_VERSION")}),
        );
    }
    if !bootstrap.projects.is_empty() {
        return Err("Initial QA database was not empty.".into());
    }
    let workspace = root.join("workspaces/fixture");
    fs::create_dir_all(&workspace).map_err(|e| e.to_string())?;
    fs::write(workspace.join("README.md"), "# Disposable QA fixture\n")
        .map_err(|e| e.to_string())?;
    workspace_path(&workspace.to_string_lossy())?;
    let project = crate::create_project(workspace.to_string_lossy().into_owned(), state.clone())?;
    crate::continue_without_agent_group(project.id.clone(), state.clone())?;
    #[cfg(target_os = "macos")]
    verify_forge_publishing(app, &project.id, &workspace).await?;
    let runtime = crate::start_agent_session(
        app.clone(),
        project.id.clone(),
        crate::STANDARD_CHAT_PROFILE_ID.into(),
        None,
        None,
        Some(crate::application_contract::ApprovalMode::Manual),
        state.clone(),
    )
    .await?;
    let send = |prompt: &'static str| send_when_idle(app, &runtime.session_id, prompt);
    let complete = send("[qa:complete]").await?;
    let history = wait_terminal(app, &complete.run.id).await?;
    if history.run.state != "completed"
        || !history
            .events
            .iter()
            .any(|event| event.payload.to_string().contains("QA STREAM"))
    {
        return Err("Native stream/completion was not persisted.".into());
    }
    let task = state
        .db
        .quality_for_run(&complete.run.id)?
        .ok_or("QA run has no quality task")?;
    if task.state != "needs_verification"
        || state.db.quality_require_run(&complete.run.id, true).is_ok()
    {
        return Err("Finished QA run bypassed quality acceptance".into());
    }
    state.db.quality_candidate(
        &task.id,
        task.revision,
        "outcome",
        "Untrusted provider claims this is done",
    )?;
    if state
        .db
        .quality_require_run(&complete.run.id, false)
        .is_ok()
    {
        return Err("Candidate prose passed the quality gate".into());
    }
    quality_ui_smoke(app).await?;
    profile_ui_smoke(app).await?;
    let approved = send("[qa:approval]").await?;
    let approval = loop {
        let history = state.db.run_history(&approved.run.id)?;
        if let Some(approval) = history
            .approvals
            .into_iter()
            .find(|approval| approval.state == "pending")
        {
            break approval;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    };
    let request: Value = crate::persistence::provider_request_value(&approval.provider_request_id)?;
    crate::respond_to_approval(
        app.clone(),
        runtime.session_id.clone(),
        approved.run.id.clone(),
        request,
        crate::approvals::ApprovalDecision::Accept,
        None,
        state.clone(),
    )
    .await?;
    if wait_terminal(app, &approved.run.id).await?.run.state != "completed" {
        return Err("Approved QA run did not complete.".into());
    }
    let cancelled = send("[qa:hold]").await?;
    // Wait until the native adapter has processed turn/started, then use the real cancellation command.
    tokio::time::sleep(Duration::from_millis(100)).await;
    crate::cancel_run(runtime.session_id.clone(), state.clone()).await?;
    if wait_terminal(app, &cancelled.run.id).await?.run.state != "cancelled" {
        return Err("QA cancellation did not persist.".into());
    }
    close_when_idle(app, &runtime.session_id).await?;
    let group_id = crate::persistence::SOFTWARE_DEVELOPMENT_GROUP_ID;
    let preview = state
        .db
        .preview_agent_group_application(&project.id, group_id)?;
    state.db.commit_agent_group_application(
        &project.id,
        group_id,
        &preview.preview_fingerprint,
        r#"{"groupId":"cnerd:agent-group:software-development","revision":1}"#,
        &[],
        &[],
    )?;
    let before = "2100-01-01T00:00:00+00:00";
    state.db.create_scheduled_workflow(
        &project.id,
        "QA manual schedule",
        "Validate the disposable fixture",
        0,
        "once",
        Some("2100-01-02T00:00:00+00:00"),
        None,
        None,
    )?;
    if crate::scheduler::tick_at(&state.db, before)? {
        return Err("QA schedule fired before its explicit clock.".into());
    }
    if !crate::scheduler::tick_at(&state.db, "2100-01-03T00:00:00+00:00")? {
        return Err("Manual QA scheduler clock did not fire.".into());
    }
    let archive_path = root.join("workspaces/exported.json");
    crate::export_and_delete_project_archive(
        app.clone(),
        project.id.clone(),
        archive_path.to_string_lossy().into_owned(),
        state.clone(),
    )
    .await?;
    if state.db.get_project(&project.id).is_ok() {
        return Err("Verified export did not delete the project.".into());
    }
    let restored_path = root.join("workspaces/restored");
    fs::create_dir(&restored_path).map_err(|e| e.to_string())?;
    crate::import_project_archive(
        archive_path.to_string_lossy().into_owned(),
        restored_path.to_string_lossy().into_owned(),
        state.clone(),
    )?;
    if state
        .db
        .list_scheduled_workflows(&project.id)?
        .iter()
        .any(|schedule| schedule.state == "active")
        || crate::scheduler::tick_at(&state.db, "2101-01-01T00:00:00+00:00")?
    {
        return Err("Imported archive resumed scheduled execution.".into());
    }
    fs::write(root.join("ready.json"), "{}\n").map_err(|e| e.to_string())?;
    // The external harness exercises the real authenticated CLI while this event loop is alive.
    for _ in 0..200 {
        if root.join("cli-complete").is_file() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    if !root.join("cli-complete").is_file() {
        return Err("External CLI qualification did not finish.".into());
    }
    Ok(
        json!({"pass":true,"version":env!("CARGO_PKG_VERSION"),"projectId":project.id,"runIds":[complete.run.id,approved.run.id,cancelled.run.id],"archiveRoundTrip":true,"importedSchedulesInert":true,"scriptedProvider":"compiled Codex JSON-RPC fixture","scheduler":"manual clock","credentials":"disposable token file; no OS credential-store access"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn root_requires_disposable_marker_and_blocks_symlinks() {
        let root = std::env::temp_dir().join(format!("cnerd-native-qa-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        }
        assert!(validate_root(&root).is_err());
        fs::write(root.join(".native-qa-profile"), "cnerd-native-qa-v1\n").unwrap();
        assert!(validate_root(&root).is_ok());
        assert!(validate_root(&std::env::temp_dir()).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("home"), root.join("outside-link")).unwrap();
            assert!(validate_root(&root.join("outside-link")).is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unsupported_actions_are_rejected_before_dispatch() {
        for command in [
            "open_external_url",
            "test_anthropic_connection",
            "start_terminal",
            "push_repository",
            "send_team_task",
        ] {
            assert!(guard_command(command, &json!({})).is_err());
        }
        assert!(guard_local(LocalCommandId::PermissionSetCeiling).is_err());
        assert!(guard_local(LocalCommandId::Status).is_ok());
    }
}
