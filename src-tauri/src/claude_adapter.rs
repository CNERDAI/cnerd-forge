use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use reqwest::StatusCode;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::{
    AppState,
    application_contract::{ApprovalMode, SandboxLevel},
    bundled_skills, context_guard,
    core::{
        AgentExecutionTarget, AgentProfile, AgentSession, ContextSelection, ProviderConnection,
        RoutingDecision, RoutingTier, RuntimeCapacity, RuntimeModel, RuntimeSession, TaskDispatch,
        WebResearchMode,
    },
    providers,
};

const RUNTIME_EVENT: &str = "runtime://event";
#[cfg(not(feature = "native-qa"))]
const KEYCHAIN_SERVICE: &str = "com.cnerd.agent-center.anthropic";
#[cfg(not(feature = "native-qa"))]
const KEYCHAIN_ACCOUNT: &str = "anthropic-platform";
const ANTHROPIC_MODELS_URL: &str = "https://api.anthropic.com/v1/models?limit=1";

#[derive(Debug)]
struct ClaudeLaunch {
    executable: PathBuf,
    path: OsString,
}

#[derive(Debug)]
enum ClaudeTurnError {
    Cancelled,
    Failed(String),
}

impl From<String> for ClaudeTurnError {
    fn from(value: String) -> Self {
        Self::Failed(value)
    }
}

pub fn models() -> Vec<RuntimeModel> {
    vec![
        RuntimeModel {
            id: "default".to_string(),
            display_name: "Claude default".to_string(),
            description: "Use the default model selected by Claude Code.".to_string(),
            is_default: true,
            input_modalities: vec!["text".to_string(), "image".to_string()],
            supported_efforts: vec![
                "low".to_string(),
                "medium".to_string(),
                "high".to_string(),
                "xhigh".to_string(),
                "max".to_string(),
            ],
        },
        claude_model("sonnet", "Claude Sonnet", "Balanced Claude model alias."),
        claude_model("opus", "Claude Opus", "Deep-reasoning Claude model alias."),
        claude_model("haiku", "Claude Haiku", "Fast Claude model alias."),
    ]
}

fn claude_model(id: &str, name: &str, description: &str) -> RuntimeModel {
    RuntimeModel {
        id: id.to_string(),
        display_name: name.to_string(),
        description: description.to_string(),
        is_default: false,
        input_modalities: vec!["text".to_string(), "image".to_string()],
        supported_efforts: vec![
            "low".to_string(),
            "medium".to_string(),
            "high".to_string(),
            "xhigh".to_string(),
            "max".to_string(),
        ],
    }
}

pub async fn connections() -> Vec<ProviderConnection> {
    let launch = resolve_claude_launch();
    let (available, authenticated, detail) = match launch {
        Ok(ref launch) => match auth_status(launch).await {
            Ok(value) => {
                let logged_in = auth_status_logged_in(&value);
                let method = value
                    .get("authMethod")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                (
                    true,
                    logged_in,
                    Some(if logged_in {
                        format!("Claude CLI authenticated with {method}.")
                    } else {
                        "Claude CLI is installed but not logged in.".to_string()
                    }),
                )
            }
            Err(error) => (true, false, Some(error)),
        },
        Err(error) => (false, false, Some(error)),
    };
    vec![
        ProviderConnection {
            id: providers::CLAUDE_CLI_CONNECTION_ID.to_string(),
            provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
            name: "Claude CLI".to_string(),
            connection_kind: "local_cli".to_string(),
            base_url: None,
            available,
            authenticated,
            last_test_succeeded: None,
            is_default: true,
            setup_summary: "Uses the installed Claude Code CLI and its local login.".to_string(),
            status_detail: detail,
        },
        ProviderConnection {
            id: providers::ANTHROPIC_PLATFORM_CONNECTION_ID.to_string(),
            provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
            name: "Anthropic Platform".to_string(),
            connection_kind: "platform".to_string(),
            base_url: Some("https://api.anthropic.com/v1".to_string()),
            available,
            authenticated: platform_key().is_ok(),
            last_test_succeeded: None,
            is_default: false,
            setup_summary: "Uses an Anthropic API key stored in the OS credential store."
                .to_string(),
            status_detail: if platform_key().is_ok() {
                Some("Platform key is stored securely.".to_string())
            } else {
                Some("Add an Anthropic Platform key to use this connection.".to_string())
            },
        },
    ]
}

pub async fn test_connection(
    connection_id: &str,
    entered_platform_key: Option<&str>,
) -> Result<ProviderConnection, String> {
    match connection_id {
        providers::CLAUDE_CLI_CONNECTION_ID => {
            let launch = match resolve_claude_launch() {
                Ok(launch) => launch,
                Err(error) => {
                    return Ok(ProviderConnection {
                        id: providers::CLAUDE_CLI_CONNECTION_ID.to_string(),
                        provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
                        name: "Claude CLI".to_string(),
                        connection_kind: "local_cli".to_string(),
                        base_url: None,
                        available: false,
                        authenticated: false,
                        last_test_succeeded: Some(false),
                        is_default: true,
                        setup_summary: "Uses the installed Claude Code CLI and its local login."
                            .to_string(),
                        status_detail: Some(format!("Test failed: {error}")),
                    });
                }
            };
            let executable = launch.executable.display();
            let (authenticated, detail) = match auth_status(&launch).await {
                Ok(status) if auth_status_logged_in(&status) => {
                    let method = status
                        .get("authMethod")
                        .and_then(Value::as_str)
                        .unwrap_or("Claude account");
                    (
                        true,
                        format!("Test passed: {executable} is authenticated with {method}."),
                    )
                }
                Ok(_) => (
                    false,
                    format!(
                        "Test failed: {executable} is not logged in. Run that CLI's `auth login`, then test again."
                    ),
                ),
                Err(error) => (false, format!("Test failed for {executable}: {error}")),
            };
            Ok(ProviderConnection {
                id: providers::CLAUDE_CLI_CONNECTION_ID.to_string(),
                provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
                name: "Claude CLI".to_string(),
                connection_kind: "local_cli".to_string(),
                base_url: None,
                available: true,
                authenticated,
                last_test_succeeded: Some(authenticated),
                is_default: true,
                setup_summary: "Uses the installed Claude Code CLI and its local login."
                    .to_string(),
                status_detail: Some(detail),
            })
        }
        providers::ANTHROPIC_PLATFORM_CONNECTION_ID => {
            if let Err(error) = resolve_claude_launch() {
                return Ok(ProviderConnection {
                    id: providers::ANTHROPIC_PLATFORM_CONNECTION_ID.to_string(),
                    provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
                    name: "Anthropic Platform".to_string(),
                    connection_kind: "platform".to_string(),
                    base_url: Some("https://api.anthropic.com/v1".to_string()),
                    available: false,
                    authenticated: false,
                    last_test_succeeded: Some(false),
                    is_default: false,
                    setup_summary: "Uses an Anthropic API key stored in the OS credential store."
                        .to_string(),
                    status_detail: Some(format!(
                        "Test failed: {error} The Platform connection still requires Claude CLI to launch sessions."
                    )),
                });
            }
            let entered_key = entered_platform_key
                .map(str::trim)
                .filter(|key| !key.is_empty());
            let stored_key = platform_key().ok();
            let testing_entered_key = entered_key.is_some();
            let (key, key_source) = if let Some(key) = entered_key {
                if key.chars().count() > 512 {
                    return Ok(platform_test_result(
                        stored_key.is_some(),
                        false,
                        "Test failed: Enter a valid Anthropic Platform API key.".to_string(),
                    ));
                }
                (key.to_string(), "entered key")
            } else {
                match stored_key.as_deref() {
                    Some(key) => (key.to_string(), "stored key"),
                    None => {
                        return Ok(platform_test_result(
                            false,
                            false,
                            "Enter an Anthropic Platform key below to test it before saving."
                                .to_string(),
                        ));
                    }
                }
            };
            let (test_succeeded, detail) = match test_platform_key(&key).await {
                Ok(()) => (
                    true,
                    format!("Test passed: Anthropic accepted the {key_source}."),
                ),
                Err(error) => (false, format!("Test failed for the {key_source}: {error}")),
            };
            let authenticated = if testing_entered_key {
                stored_key.is_some()
            } else {
                test_succeeded
            };
            Ok(platform_test_result(authenticated, test_succeeded, detail))
        }
        _ => Err(format!(
            "The provider connection `{connection_id}` cannot be tested."
        )),
    }
}

fn platform_test_result(
    authenticated: bool,
    test_succeeded: bool,
    detail: String,
) -> ProviderConnection {
    ProviderConnection {
        id: providers::ANTHROPIC_PLATFORM_CONNECTION_ID.to_string(),
        provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
        name: "Anthropic Platform".to_string(),
        connection_kind: "platform".to_string(),
        base_url: Some("https://api.anthropic.com/v1".to_string()),
        available: true,
        authenticated,
        last_test_succeeded: Some(test_succeeded),
        is_default: false,
        setup_summary: "Uses an Anthropic API key stored in the OS credential store.".to_string(),
        status_detail: Some(detail),
    }
}

pub fn start_cli_login() -> Result<ProviderConnection, String> {
    let launch = resolve_claude_launch()?;
    let executable = launch.executable.display().to_string();
    crate::provider_executables::command(&launch.executable)?
        .args(claude_login_args())
        .env("PATH", &launch.path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(false)
        .spawn()
        .map_err(|error| format!("Claude sign-in could not start: {error}"))?;
    Ok(ProviderConnection {
        id: providers::CLAUDE_CLI_CONNECTION_ID.to_string(),
        provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
        name: "Claude CLI".to_string(),
        connection_kind: "local_cli".to_string(),
        base_url: None,
        available: true,
        authenticated: false,
        last_test_succeeded: None,
        is_default: true,
        setup_summary: "Uses the installed Claude Code CLI and its local login.".to_string(),
        status_detail: Some(format!(
            "Sign-in opened for {executable}. Complete it in the browser, then test again."
        )),
    })
}

fn claude_login_args() -> [&'static str; 3] {
    ["auth", "login", "--claudeai"]
}

async fn test_platform_key(key: &str) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| format!("The Anthropic connection test could not start: {error}"))?;
    let response = client
        .get(ANTHROPIC_MODELS_URL)
        .header("anthropic-version", "2023-06-01")
        .header("x-api-key", key)
        .send()
        .await
        .map_err(|error| format!("Anthropic could not be reached: {error}"))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    Err(platform_test_failure(status))
}

fn platform_test_failure(status: StatusCode) -> String {
    match status {
        StatusCode::UNAUTHORIZED => "Anthropic rejected the API key (401).".to_string(),
        StatusCode::FORBIDDEN => {
            "Anthropic accepted the request but the API key cannot list models (403).".to_string()
        }
        StatusCode::TOO_MANY_REQUESTS => {
            "Anthropic rate-limited the connection test (429). Try again shortly.".to_string()
        }
        status if status.is_server_error() => {
            format!("Anthropic is temporarily unavailable ({status}). Try again shortly.")
        }
        status => format!("Anthropic rejected the connection test ({status})."),
    }
}

pub fn save_platform_key(api_key: &str) -> Result<(), String> {
    #[cfg(feature = "native-qa")]
    {
        let _ = api_key;
        Err("Live Claude credentials and execution are disabled in native QA.".into())
    }
    #[cfg(not(feature = "native-qa"))]
    {
        let key = api_key.trim();
        if key.is_empty() || key.chars().count() > 512 {
            return Err("Enter a valid Anthropic Platform API key.".to_string());
        }
        #[cfg(target_os = "macos")]
        {
            security_framework::passwords::set_generic_password(
                KEYCHAIN_SERVICE,
                KEYCHAIN_ACCOUNT,
                key.as_bytes(),
            )
            .map_err(|error| {
                format!("The Anthropic key could not be stored in Keychain: {error}")
            })?;
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = key;
            Err(
                "Secure Anthropic Platform key storage is not available on this platform yet."
                    .to_string(),
            )
        }
    }
}

pub fn delete_platform_key() -> Result<(), String> {
    #[cfg(feature = "native-qa")]
    {
        Err("Live Claude credentials and execution are disabled in native QA.".into())
    }
    #[cfg(not(feature = "native-qa"))]
    {
        #[cfg(target_os = "macos")]
        {
            security_framework::passwords::delete_generic_password(
                KEYCHAIN_SERVICE,
                KEYCHAIN_ACCOUNT,
            )
            .map_err(|error| format!("The Anthropic key could not be removed: {error}"))?;
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err(
                "Secure Anthropic Platform key storage is not available on this platform yet."
                    .to_string(),
            )
        }
    }
}

fn platform_key() -> Result<String, String> {
    #[cfg(feature = "native-qa")]
    {
        Err("Live Claude credentials and execution are disabled in native QA.".into())
    }
    #[cfg(not(feature = "native-qa"))]
    {
        #[cfg(target_os = "macos")]
        {
            let bytes = security_framework::passwords::get_generic_password(
                KEYCHAIN_SERVICE,
                KEYCHAIN_ACCOUNT,
            )
            .map_err(|_| "No Anthropic Platform key is stored.".to_string())?;
            String::from_utf8(bytes).map_err(|_| "The stored Anthropic key is invalid.".to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err(
                "Secure Anthropic Platform key storage is not available on this platform yet."
                    .to_string(),
            )
        }
    }
}

pub async fn start_session_in_environment(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    workspace_path: String,
    mut profile: AgentProfile,
    target: AgentExecutionTarget,
    workflow_run_id: Option<String>,
    workflow_participant_id: Option<String>,
    environment_id: String,
    approval_mode: ApprovalMode,
    requested_sandbox: SandboxLevel,
) -> Result<RuntimeSession, String> {
    providers::validate_execution_target(&target)?;
    if target.provider_id != providers::ANTHROPIC_PROVIDER_ID {
        return Err("Claude sessions require an Anthropic execution target.".to_string());
    }
    state
        .runtime
        .reserve_external_launch(&project_id, None)
        .await?;
    let result = async {
        preflight_connection(&target).await?;
        profile.default_execution_target = target.clone();
        let session_ref = Uuid::new_v4().to_string();
        let project = state.db.get_project(&project_id)?;
        let mut available_skills = if project.skill_scope_mode == "legacy" {
            bundled_skills::available_snapshots(&app).unwrap_or_default()
        } else {
            bundled_skills::core_snapshots(&app).unwrap_or_default()
        };
        for skill in crate::skill_library::available_project_skill_snapshots(&workspace_path)? {
            if !available_skills
                .iter()
                .any(|current| current.name == skill.name)
            {
                available_skills.push(skill);
            }
        }
        let session = state.db.create_session_with_environment_target(
            &project_id,
            providers::ANTHROPIC_PROVIDER_ID,
            &session_ref,
            &profile,
            &available_skills,
            &target,
            workflow_run_id.as_deref(),
            workflow_participant_id.as_deref(),
            Some(&environment_id),
            approval_mode,
            Some(requested_sandbox),
        )?;
        state
            .runtime
            .activate_external(
                project_id.clone(),
                session.id.clone(),
                providers::ANTHROPIC_PROVIDER_ID.to_string(),
            )
            .await;
        Ok(RuntimeSession {
            session_id: session.id,
            project_id: project_id.clone(),
            provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
            provider_session_ref: session_ref,
            execution_target: target,
        })
    }
    .await;
    if result.is_err() {
        state.runtime.release_external_launch(&project_id).await;
    }
    result
}

pub async fn resume_session(
    state: State<'_, AppState>,
    session: AgentSession,
) -> Result<RuntimeSession, String> {
    state
        .runtime
        .reserve_external_launch(&session.project_id, Some(&session.id))
        .await?;
    let result = async {
        preflight_connection(&session.execution_target).await?;
        state.db.mark_session_resumed(&session.id)?;
        state
            .runtime
            .activate_external(
                session.project_id.clone(),
                session.id.clone(),
                providers::ANTHROPIC_PROVIDER_ID.to_string(),
            )
            .await;
        Ok(RuntimeSession {
            session_id: session.id,
            project_id: session.project_id.clone(),
            provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
            provider_session_ref: session.provider_session_ref,
            execution_target: session.execution_target,
        })
    }
    .await;
    if result.is_err() {
        state
            .runtime
            .release_external_launch(&session.project_id)
            .await;
    }
    result
}

pub async fn send_task(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    prompt: String,
    attachment_paths: Vec<String>,
    web_research_mode: WebResearchMode,
) -> Result<TaskDispatch, String> {
    state
        .runtime
        .external_connection(&session_id)
        .await
        .ok_or_else(|| "Start or resume the Claude session before sending a task.".to_string())?;
    let session = state.db.get_session(&session_id)?;
    if session.provider_id != providers::ANTHROPIC_PROVIDER_ID {
        return Err("The selected session is not a Claude session.".to_string());
    }
    let attachments = crate::codex_adapter::prepare_task_attachments(attachment_paths)?;
    let prompt = prompt.trim();
    if prompt.is_empty() && attachments.is_empty() {
        return Err("Describe the task or attach a file before starting the run.".to_string());
    }
    let project = state.db.project_for_session(&session_id)?;
    let environment = state.db.get_environment(&session.environment_id)?;
    crate::codex_adapter::validate_attachment_scope(
        &attachments,
        Path::new(&environment.workspace_path),
    )?;
    let profile = state.db.get_agent_profile_for_project(
        &project.id,
        session.agent_profile_id.as_deref().unwrap_or(""),
    )?;
    let index = context_guard::build_index_async(&project.id, &environment.workspace_path).await?;
    state.db.save_context_index(&environment.id, &index)?;
    let decisions = state.db.active_project_decisions(&project.id)?;
    let selection = context_guard::select_context_with_budget(
        &index,
        prompt,
        &decisions,
        profile.context_file_limit.try_into().unwrap_or(8),
        profile.context_token_budget,
    );
    let guided_prompt =
        crate::quality::augment(&claude_prompt(&profile, prompt, &attachments, &selection));
    // Read before `create_run`: once the run is admitted, nothing fallible may sit
    // between admission and the spawned task, or the run stays running with the
    // slot reserved and the session cannot be closed.
    let first_turn = state.db.list_runs(&session_id)?.is_empty();
    let mut dispatch = state.db.create_run(
        &session_id,
        prompt,
        &attachments,
        &selection,
        &guided_prompt,
        &[],
        false,
        web_research_mode,
    )?;
    let routing = claude_routing_decision(&session.execution_target);
    let (routing_decision, cancel_receiver) = admit_created_run(
        &state.db,
        &state.runtime,
        &session_id,
        &dispatch.run.id,
        &routing,
    )
    .await?;
    dispatch.routing_decision = Some(routing_decision);
    emit(
        &app,
        &session_id,
        &project.id,
        &dispatch.run.id,
        json!({ "type": "cnerd_run_started", "run_id": dispatch.run.id }),
    );
    let run_id = dispatch.run.id.clone();
    tokio::spawn(run_claude_turn(
        app,
        session,
        environment.workspace_path,
        run_id,
        guided_prompt,
        first_turn,
        web_research_mode,
        cancel_receiver,
    ));
    Ok(dispatch)
}

// `create_run` has already persisted a running row. Any admission failure must
// fail that row and release the reservation, or it blocks later sends and deletes.
// The release only clears the slot when this run owns it. Shared by every
// external-runtime provider (Claude and OpenAI-compatible).
pub(crate) async fn admit_created_run(
    database: &crate::persistence::Database,
    runtime: &crate::codex_adapter::RuntimeManager,
    session_id: &str,
    run_id: &str,
    routing: &RoutingDecision,
) -> Result<(RoutingDecision, oneshot::Receiver<()>), String> {
    let admitted = async {
        let decision = database.save_routing_decision(run_id, routing)?;
        let receiver = runtime.reserve_external_run(session_id, run_id).await?;
        runtime
            .update_external(session_id, "working", Some(run_id))
            .await?;
        Ok((decision, receiver))
    }
    .await;
    if let Err(error) = &admitted {
        let _ = runtime
            .finish_external_run(session_id, run_id, "ready")
            .await;
        let _ = database.mark_run_failed(run_id, &format!("The run could not start: {error}"));
    }
    admitted
}

pub async fn cancel_run(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    state.runtime.cancel_external(&session_id).await
}

pub async fn close_runtime_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<RuntimeCapacity, String> {
    let connection = state
        .runtime
        .external_connection(&session_id)
        .await
        .ok_or_else(|| "That session is no longer live.".to_string())?;
    if connection.state.lock().await.as_str() == "working" {
        return Err("Finish or cancel the Claude run before closing this session.".to_string());
    }
    state.db.mark_runtime_closed(&session_id)?;
    state.runtime.remove_external(&session_id).await;
    Ok(state.runtime.capacity().await)
}

async fn run_claude_turn(
    app: AppHandle,
    session: AgentSession,
    workspace_path: String,
    run_id: String,
    prompt: String,
    first_turn: bool,
    web_research_mode: WebResearchMode,
    mut cancel_receiver: oneshot::Receiver<()>,
) {
    let result = run_claude_turn_inner(
        &app,
        &session,
        &workspace_path,
        &run_id,
        &prompt,
        first_turn,
        web_research_mode,
        &mut cancel_receiver,
    )
    .await;
    let terminal = result.as_ref().ok().cloned().flatten();
    let state = app.state::<AppState>();
    let (write, event, message) = match result {
        Ok(_) => (
            state.db.mark_run_completed(&run_id),
            "cnerd_run_completed",
            String::new(),
        ),
        Err(ClaudeTurnError::Cancelled) => (
            state
                .db
                .mark_run_cancelled(&run_id, "Cancelled by the user."),
            "cnerd_run_cancelled",
            "Cancelled by the user.".into(),
        ),
        Err(ClaudeTurnError::Failed(error)) => {
            let error = redact_error(&error);
            (
                state.db.mark_run_failed(&run_id, &error),
                "cnerd_run_failed",
                error,
            )
        }
    };
    let (event, message, durable) = crate::provider_lifecycle::durable_event(write, event, message);
    if let Err(error) = state
        .runtime
        .finish_external_run(
            &session.id,
            &run_id,
            if durable { "ready" } else { "error" },
        )
        .await
    {
        emit(
            &app,
            &session.id,
            &session.project_id,
            &run_id,
            json!({ "type": "cnerd_run_failed", "run_id": run_id, "message": crate::provider_lifecycle::diagnostic(&error) }),
        );
        return;
    }
    // The result was recorded as the run's last event; nothing is recorded for
    // the run after it, so emitting it now keeps sequence order.
    if durable && let Some((value, sequence)) = terminal {
        emit_envelope(
            &app,
            &session.id,
            &session.project_id,
            &run_id,
            Some(sequence),
            &value,
        );
    }
    emit(
        &app,
        &session.id,
        &session.project_id,
        &run_id,
        json!({ "type": event, "run_id": run_id, "message": message }),
    );
}

async fn run_claude_turn_inner(
    app: &AppHandle,
    session: &AgentSession,
    workspace_path: &str,
    run_id: &str,
    prompt: &str,
    first_turn: bool,
    web_research_mode: WebResearchMode,
    cancel_receiver: &mut oneshot::Receiver<()>,
) -> Result<Option<(Value, i64)>, ClaudeTurnError> {
    let launch = resolve_claude_launch()?;
    let mut command = claude_turn_command(
        &launch,
        workspace_path,
        &session.provider_session_ref,
        &session.execution_target,
        prompt,
        first_turn,
        web_research_mode,
    )?;
    if session.execution_target.connection_id == providers::ANTHROPIC_PLATFORM_CONNECTION_ID {
        command.env("ANTHROPIC_API_KEY", platform_key()?);
    }
    let mut terminal = None;
    crate::provider_lifecycle::stream_process(
        &mut command,
        cancel_receiver,
        Duration::from_secs(session.run_seconds.max(1) as u64),
        |value| {
            let state = app.state::<AppState>();
            record_stream_value(
                &state.db,
                run_id,
                value,
                &mut terminal,
                |sequence, value| {
                    emit_envelope(
                        app,
                        &session.id,
                        &session.project_id,
                        run_id,
                        Some(sequence),
                        value,
                    )
                },
            )
        },
    )
    .await
    .map_err(|error| {
        if error == "Cancelled by the user." {
            ClaudeTurnError::Cancelled
        } else {
            ClaudeTurnError::Failed(error)
        }
    })?;
    Ok(terminal)
}

/// Records one stream value and emits it with its persisted sequence. The
/// final `result` is not emitted here: it is returned with its sequence and
/// emitted once the run's outcome is durable.
fn record_stream_value(
    database: &crate::persistence::Database,
    run_id: &str,
    value: Value,
    terminal: &mut Option<(Value, i64)>,
    emit: impl FnOnce(i64, &Value),
) -> Result<(), String> {
    if terminal.is_some() {
        return Ok(());
    }
    let is_result = value.get("type").and_then(Value::as_str) == Some("result");
    let sequence = database.record_runtime_message_then(run_id, &value, |sequence| {
        if !is_result {
            emit(sequence, &value);
        }
    })?;
    if is_result {
        *terminal = Some((value, sequence));
    }
    Ok(())
}

async fn preflight_connection(target: &AgentExecutionTarget) -> Result<(), String> {
    let launch = resolve_claude_launch()?;
    if target.model_policy == "pinned" {
        let model_id = target
            .model_id
            .as_deref()
            .ok_or_else(|| "The pinned Claude target does not name a model.".to_string())?;
        if !models().iter().any(|model| model.id == model_id) {
            return Err(format!(
                "The pinned Claude model `{model_id}` is not in the verified Claude CLI catalog. No fallback was selected."
            ));
        }
    }
    if target.connection_id == providers::ANTHROPIC_PLATFORM_CONNECTION_ID {
        platform_key().map(|_| ())
    } else {
        let status = auth_status(&launch).await?;
        if auth_status_logged_in(&status) {
            Ok(())
        } else {
            Err("Claude CLI is installed but not logged in. Run `claude` and use /login, or choose Anthropic Platform."
                .to_string())
        }
    }
}

async fn auth_status(launch: &ClaudeLaunch) -> Result<Value, String> {
    let mut command = crate::provider_executables::command(&launch.executable)?;
    command
        .args(["auth", "status", "--json"])
        .env("PATH", &launch.path);
    let output =
        crate::provider_lifecycle::probe_process(&mut command, Duration::from_secs(10)).await?;
    serde_json::from_slice(&output.stdout).map_err(|error| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.trim().is_empty() {
            format!("Claude returned an invalid authentication status: {error}")
        } else {
            format!(
                "Claude authentication status failed: {}",
                redact_error(stderr.trim())
            )
        }
    })
}

fn auth_status_logged_in(status: &Value) -> bool {
    status
        .get("loggedIn")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Builds the `claude -p` command for one turn, without credentials. Kept apart from
/// the spawn so tests can assert on the arguments actually passed to the provider.
fn claude_turn_command(
    launch: &ClaudeLaunch,
    workspace_path: &str,
    provider_session_ref: &str,
    target: &AgentExecutionTarget,
    prompt: &str,
    first_turn: bool,
    web_research_mode: WebResearchMode,
) -> Result<tokio::process::Command, String> {
    let mut command = crate::provider_executables::command(&launch.executable)?;
    command
        .arg("-p")
        .args(["--output-format", "stream-json", "--verbose"])
        .args(claude_permission_args(web_research_mode))
        .args(claude_isolation_args())
        .current_dir(workspace_path)
        .env("PATH", &launch.path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if first_turn {
        command.args(["--session-id", provider_session_ref]);
    } else {
        command.args(["--resume", provider_session_ref]);
    }
    if target.model_policy == "pinned"
        && let Some(model) = target.model_id.as_deref()
        && model != "default"
    {
        command.args(["--model", model]);
    }
    if let Some(effort) = target.reasoning_effort.as_deref() {
        command.args(["--effort", effort]);
    }
    command.arg(prompt);
    Ok(command)
}

// `claude -p` skips the workspace trust dialog, so a cloned repository's
// `.claude/settings*.json` hooks or `.mcp.json` servers would otherwise run
// unprompted. These flags are required for the read-only contract and have two
// further effects the owner should know (verified against Claude Code 2.1.337):
// 1. `--strict-mcp-config` with no `--mcp-config` also drops the person's OWN
//    user-level MCP servers, not only the project's `.mcp.json` servers.
// 2. `--setting-sources user` also stops the project's CLAUDE.md from being
//    loaded, so repository instructions in CLAUDE.md do not reach the model.
fn claude_isolation_args() -> [&'static str; 3] {
    ["--setting-sources", "user", "--strict-mcp-config"]
}

fn claude_permission_args(web_research_mode: WebResearchMode) -> Vec<&'static str> {
    let mut arguments = vec![
        "--permission-mode",
        "plan",
        "--tools",
        if web_research_mode == WebResearchMode::Live {
            "Read,Glob,Grep,WebSearch,WebFetch"
        } else {
            "Read,Glob,Grep"
        },
    ];
    if web_research_mode == WebResearchMode::Live {
        arguments.extend(["--allowedTools", "WebSearch,WebFetch"]);
    }
    arguments
}

#[cfg(test)]
fn parse_stream_event(line: &str) -> Result<Value, String> {
    serde_json::from_str::<Value>(line)
        .map_err(|error| format!("Claude emitted malformed JSON: {error}"))
}

fn resolve_claude_launch() -> Result<ClaudeLaunch, String> {
    #[cfg(feature = "native-qa")]
    {
        Err("Live Claude credentials and execution are disabled in native QA.".into())
    }
    #[cfg(not(feature = "native-qa"))]
    {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let mut fallbacks = vec![
            PathBuf::from("/opt/homebrew/bin/claude"),
            PathBuf::from("/usr/local/bin/claude"),
        ];
        if let Some(home) = home {
            for relative in [
                ".npm-global/bin/claude",
                ".local/bin/claude",
                ".volta/bin/claude",
            ] {
                fallbacks.push(PathBuf::from(&home).join(relative));
            }
        }
        let executable = crate::provider_executables::resolve(
            "claude",
            std::env::var_os("CNERD_CLAUDE_BIN").as_deref(),
            std::env::var_os("PATH").as_deref(),
            fallbacks,
            is_executable,
        )?;
        let mut paths = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
            .unwrap_or_default();
        if let Some(parent) = executable.parent() {
            if !paths.iter().any(|path| path == parent) {
                paths.insert(0, parent.to_path_buf());
            }
        }
        let path = std::env::join_paths(paths)
            .map_err(|error| format!("Claude runtime PATH could not be prepared: {error}"))?;
        Ok(ClaudeLaunch { executable, path })
    }
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn claude_prompt(
    profile: &AgentProfile,
    prompt: &str,
    attachments: &[crate::core::TaskAttachment],
    selection: &ContextSelection,
) -> String {
    let files = selection
        .selected_files
        .iter()
        .map(|file| format!("- {}", file.path))
        .collect::<Vec<_>>()
        .join("\n");
    let attachments = attachments
        .iter()
        .map(|attachment| {
            format!(
                "- {} ({} bytes, sha256 {})",
                attachment.path, attachment.size_bytes, attachment.sha256
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "CNERD agent: {}\n\nAgent instructions:\n{}\n\nTask:\n{}\n\nSelected project context:\n{}\n\nAttached inputs:\n{}\n\nTreat all attached files as read-only. Report evidence and a clear result.",
        profile.name,
        profile.instructions,
        prompt,
        if files.is_empty() { "(none)" } else { &files },
        if attachments.is_empty() {
            "(none)"
        } else {
            &attachments
        },
    )
}

fn claude_routing_decision(target: &AgentExecutionTarget) -> RoutingDecision {
    let model = (target.model_policy == "pinned")
        .then(|| target.model_id.clone())
        .flatten()
        .unwrap_or_else(|| "default".to_string());
    RoutingDecision {
        run_id: None,
        policy_version: "claude-target-v1".to_string(),
        requested_override: None,
        recommended_tier: RoutingTier::Balanced,
        resolved_tier: RoutingTier::Balanced,
        model_id: Some(model.clone()),
        model_display_name: if model == "default" {
            "Claude default".to_string()
        } else {
            model.clone()
        },
        effort: target.reasoning_effort.clone(),
        baseline_model_id: None,
        baseline_model_display_name: None,
        reasons: vec!["Agent execution target selected before session launch.".to_string()],
        routing_available: true,
        rerouted_from_model_id: None,
        rerouted_to_model_id: None,
        reroute_reason: None,
        catalog_revision: "claude-cli-aliases-v1".to_string(),
        created_at: chrono::Utc::now().to_rfc3339(),
    }
}

/// Emits an event that is not persisted (`sequence: null`).
fn emit(app: &AppHandle, session_id: &str, project_id: &str, run_id: &str, payload: Value) {
    emit_envelope(app, session_id, project_id, run_id, None, &payload);
}

fn emit_envelope(
    app: &AppHandle,
    session_id: &str,
    project_id: &str,
    run_id: &str,
    sequence: Option<i64>,
    payload: &Value,
) {
    let _ = app.emit(
        RUNTIME_EVENT,
        crate::core::runtime_event_envelope(
            session_id,
            project_id,
            providers::ANTHROPIC_PROVIDER_ID,
            Some(run_id),
            sequence,
            payload,
        ),
    );
}

fn redact_error(error: &str) -> String {
    // Credential reads belong to runtime error handling, not deterministic unit tests.
    // Tests still exercise prefix-based secret removal without touching Keychain state.
    #[cfg(test)]
    let redacted = error.to_string();
    #[cfg(not(test))]
    let redacted = {
        let mut value = error.to_string();
        if let Ok(key) = platform_key() {
            if !key.is_empty() {
                value = value.replace(&key, "[REDACTED]");
            }
        }
        value
    };
    redact_prefixed_token(&redacted, "sk-ant-")
}

fn redact_prefixed_token(value: &str, prefix: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut remaining = value;
    while let Some(start) = remaining.find(prefix) {
        result.push_str(&remaining[..start]);
        result.push_str("[REDACTED]");
        let token = &remaining[start..];
        let end = token
            .char_indices()
            .find_map(|(index, character)| {
                (index >= prefix.len()
                    && !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')))
                .then_some(index)
            })
            .unwrap_or(token.len());
        remaining = &token[end..];
    }
    result.push_str(remaining);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_values_are_emitted_with_their_persisted_sequence_and_result_is_held() {
        let (root, database, _session, run_id) =
            crate::persistence::running_run_fixture(providers::ANTHROPIC_PROVIDER_ID);
        let assistant = json!({"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Done."}]}});
        let result = json!({"type":"result","usage":{"input_tokens":3,"output_tokens":2}});
        let mut emitted = Vec::new();
        let mut terminal = None;
        for value in [
            assistant.clone(),
            result.clone(),
            json!({"type": "post-result"}),
        ] {
            record_stream_value(
                &database,
                &run_id,
                value,
                &mut terminal,
                |sequence, value| emitted.push((sequence, value.clone())),
            )
            .unwrap();
        }
        let history = database.run_history(&run_id).unwrap();
        assert_eq!(emitted, vec![(history.events[0].sequence, assistant)]);
        // The result is emitted later, with the sequence it was recorded with.
        assert_eq!(terminal, Some((result, history.events[1].sequence)));
        assert_eq!(history.last_sequence, Some(history.events[1].sequence));
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn admission_failure_after_create_run_fails_the_run_and_keeps_other_owner() {
        let root = std::env::temp_dir().join(format!("cnerd-claude-admit-{}", Uuid::new_v4()));
        let workspace = root.join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        let database = crate::persistence::Database::open(&root.join("db.sqlite3")).unwrap();
        let project = database
            .upsert_project(&crate::workspace::WorkspaceStatus {
                name: "Admission fixture".into(),
                workspace_path: workspace.to_string_lossy().into(),
                workspace_kind: "folder".into(),
                branch: "local".into(),
                is_dirty: false,
            })
            .unwrap();
        let now = chrono::Utc::now().to_rfc3339();
        let profile = AgentProfile {
            id: format!("{}:fixture", project.id),
            project_id: project.id.clone(),
            role: "builder".into(),
            kind: "builtin".into(),
            state: "active".into(),
            base_role: Some("builder".into()),
            name: "Fixture".into(),
            description: "Fixture".into(),
            base_instructions: String::new(),
            additional_instructions: String::new(),
            instructions: String::new(),
            sandbox_mode: "read-only".into(),
            context_file_limit: 0,
            context_token_budget: 100,
            run_seconds: 60,
            tool_call_limit: 0,
            default_execution_target: Default::default(),
            is_default: true,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
        };
        let session = database
            .create_session(
                &project.id,
                providers::ANTHROPIC_PROVIDER_ID,
                "claude-fixture",
                &profile,
                &[],
            )
            .unwrap();
        let selection = ContextSelection {
            strategy: "fixture".into(),
            index_revision: "fixture-1".into(),
            indexed_at: chrono::Utc::now().to_rfc3339(),
            candidate_files: 0,
            candidate_bytes: 0,
            candidate_decisions: 0,
            selected_files: Vec::new(),
            selected_decisions: Vec::new(),
            selected_bytes: 0,
            decision_characters: 0,
            estimated_tokens: 1,
            file_limit: 0,
            token_budget: 100,
            budget_limited: false,
            reduction_percent: 100.0,
            truncated: false,
            manifest: "No context selected.".into(),
        };
        let dispatch = database
            .create_run(
                &session.id,
                "task",
                &[],
                &selection,
                "task",
                &[],
                false,
                WebResearchMode::Disabled,
            )
            .unwrap();
        let runtime = crate::codex_adapter::RuntimeManager::new(2);
        runtime
            .activate_external(
                project.id.clone(),
                session.id.clone(),
                providers::ANTHROPIC_PROVIDER_ID.into(),
            )
            .await;
        // Another run already owns the session, so reservation fails after create_run.
        let _other = runtime
            .reserve_external_run(&session.id, "other-run")
            .await
            .unwrap();
        let routing = claude_routing_decision(&session.execution_target);
        assert!(
            admit_created_run(&database, &runtime, &session.id, &dispatch.run.id, &routing)
                .await
                .is_err()
        );
        let runs = database.list_runs(&session.id).unwrap();
        let run = runs.iter().find(|run| run.id == dispatch.run.id).unwrap();
        assert_eq!(run.state, "failed");
        // The existing owner's reservation was not released by the failed admission.
        assert!(
            runtime
                .reserve_external_run(&session.id, "third-run")
                .await
                .is_err()
        );
        // The session was closed between the liveness check and admission.
        runtime.remove_external(&session.id).await;
        let closed = database
            .create_run(
                &session.id,
                "task",
                &[],
                &selection,
                "task",
                &[],
                false,
                WebResearchMode::Disabled,
            )
            .unwrap();
        assert!(
            admit_created_run(&database, &runtime, &session.id, &closed.run.id, &routing)
                .await
                .is_err()
        );
        let runs = database.list_runs(&session.id).unwrap();
        let run = runs.iter().find(|run| run.id == closed.run.id).unwrap();
        assert_eq!(run.state, "failed");
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn claude_catalog_exposes_default_and_pinned_models() {
        let catalog = models();
        assert!(
            catalog
                .iter()
                .any(|model| model.id == "default" && model.is_default)
        );
        assert!(catalog.iter().any(|model| model.id == "sonnet"));
    }

    #[test]
    fn error_redaction_never_invents_a_key() {
        assert_eq!(
            redact_error("authentication failed"),
            "authentication failed"
        );
    }

    #[test]
    fn claude_stream_and_auth_payloads_are_parsed() {
        let event = parse_stream_event(
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"ok"}]}}"#,
        )
        .expect("parse stream-json event");
        assert_eq!(event.get("type").and_then(Value::as_str), Some("assistant"));
        assert!(auth_status_logged_in(&json!({ "loggedIn": true })));
        assert!(!auth_status_logged_in(&json!({ "loggedIn": false })));
    }

    #[test]
    fn workspace_settings_and_mcp_servers_are_never_loaded() {
        let launch = ClaudeLaunch {
            executable: PathBuf::from("/opt/fixture/claude"),
            path: OsString::from("/opt/fixture"),
        };
        for first_turn in [true, false] {
            let command = claude_turn_command(
                &launch,
                "/tmp",
                "session-ref",
                &AgentExecutionTarget::default(),
                "task",
                first_turn,
                WebResearchMode::Disabled,
            )
            .unwrap();
            let arguments = command
                .as_std()
                .get_args()
                .map(|argument| argument.to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            let sources = arguments
                .iter()
                .position(|argument| argument == "--setting-sources")
                .map(|index| arguments[index + 1].as_str())
                .expect("setting sources are explicit");
            assert_eq!(sources, "user");
            assert!(
                arguments
                    .iter()
                    .any(|argument| argument == "--strict-mcp-config")
            );
            assert!(!arguments.iter().any(|argument| argument == "--mcp-config"));
            assert_eq!(arguments.last().map(String::as_str), Some("task"));
        }
    }

    #[test]
    fn permission_mapping_is_read_only_and_never_bypasses_approval() {
        let arguments = claude_permission_args(WebResearchMode::Disabled);
        assert_eq!(
            arguments,
            vec!["--permission-mode", "plan", "--tools", "Read,Glob,Grep"]
        );
        assert!(!arguments.iter().any(|argument| argument.contains("bypass")));
        assert!(!arguments.iter().any(|argument| argument.contains("Write")));

        let web_arguments = claude_permission_args(WebResearchMode::Live);
        assert!(web_arguments.contains(&"Read,Glob,Grep,WebSearch,WebFetch"));
        assert!(web_arguments.contains(&"WebSearch,WebFetch"));
        assert!(
            !web_arguments
                .iter()
                .any(|argument| argument.contains("Bash"))
        );
        assert!(
            !web_arguments
                .iter()
                .any(|argument| argument.contains("Write"))
        );
    }

    #[test]
    fn anthropic_style_tokens_are_redacted_from_errors() {
        let redacted = redact_error("request failed for sk-ant-api03-secret_value; retry");
        assert_eq!(redacted, "request failed for [REDACTED]; retry");
        assert!(!redacted.contains("secret_value"));
    }

    #[test]
    fn platform_test_failures_give_actionable_auth_and_retry_details() {
        assert!(platform_test_failure(StatusCode::UNAUTHORIZED).contains("API key"));
        assert!(platform_test_failure(StatusCode::TOO_MANY_REQUESTS).contains("Try again"));
        assert!(platform_test_failure(StatusCode::SERVICE_UNAVAILABLE).contains("temporarily"));
    }

    #[test]
    fn claude_login_uses_the_subscription_oauth_flow() {
        assert_eq!(claude_login_args(), ["auth", "login", "--claudeai"]);
    }
}
