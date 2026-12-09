use std::{
    collections::{HashMap, HashSet, VecDeque},
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc, Mutex as StdMutex,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
    },
    time::Duration,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdout},
    sync::{Mutex, oneshot},
    time::timeout,
};

use crate::{
    AppState, agent_profiles,
    application_contract::{
        ApprovalMode, ApprovalResolutionSource, EscalationPolicy, ProviderCapability, SandboxLevel,
    },
    approvals::ApprovalDecision,
    bundled_skills, context_guard,
    core::{
        AgentProfile, AgentSession, AvailableSkillSnapshot, ContextSelection,
        ConversationCompression, LiveRuntimeSummary, RoutingTier, RunPlanPreview, RuntimeCapacity,
        RuntimeModel, RuntimeSession, SessionRoutingLock, TaskAttachment, TaskDispatch,
        WebResearchMode,
    },
    model_router, permissions,
    persistence::{Database, MAX_LIVE_SESSIONS, MIN_LIVE_SESSIONS},
    providers, skill_router, team, telemetry,
};

const CODEX_EVENT: &str = "codex://event";
const MAX_TASK_ATTACHMENTS: usize = 8;
const MAX_ATTACHMENT_BYTES: u64 = 25 * 1024 * 1024;
const START_ACK_TIMEOUT: Duration = Duration::from_secs(30);
const INTERRUPT_CONFIRMATION_TIMEOUT: Duration = Duration::from_secs(10);
const COMPACTION_COMPLETION_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const RETIRED_OPERATION_LIMIT: usize = 32;

pub async fn list_models() -> Result<Vec<RuntimeModel>, String> {
    let launch = resolve_codex_launch()?;
    let workspace_path = std::env::current_dir()
        .map_err(|error| format!("Could not resolve the catalog working folder: {error}"))?;
    let mut child = crate::provider_executables::command(&launch.executable)?
        .args(["app-server", "--listen", "stdio://"])
        .current_dir(workspace_path)
        .env("PATH", &launch.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| {
            format!(
                "Codex model catalog could not start from {} ({error}).",
                launch.executable.display()
            )
        })?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Codex model catalog did not expose an input stream.".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Codex model catalog did not expose an event stream.".to_string())?;
    let mut lines = BufReader::new(stdout).lines();

    let result = async {
        send_json(
            &mut stdin,
            &json!({
                "method": "initialize",
                "id": 1,
                "params": {
                    "clientInfo": {
                        "name": "cnerd_agent_center",
                        "title": "CNerd Forge",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }),
        )
        .await?;
        wait_for_response(&mut lines, 1)
            .await
            .map_err(|error| format!("Codex model catalog did not initialize: {error}"))?;
        send_json(
            &mut stdin,
            &json!({ "method": "initialized", "params": {} }),
        )
        .await?;

        let mut models = Vec::new();
        let mut cursor: Option<String> = None;
        let mut request_id = 2_u64;
        loop {
            send_json(
                &mut stdin,
                &json!({
                    "method": "model/list",
                    "id": request_id,
                    "params": {
                        "cursor": cursor,
                        "limit": 100,
                        "includeHidden": false
                    }
                }),
            )
            .await?;
            let (response, _) = wait_for_response(&mut lines, request_id)
                .await
                .map_err(|error| format!("Codex model catalog could not load: {error}"))?;
            models.extend(parse_model_page(&response));
            cursor = response
                .pointer("/result/nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string);
            if cursor.is_none() {
                break;
            }
            request_id += 1;
        }
        Ok(models)
    }
    .await;

    drop(stdin);
    drop(lines);
    let _ = crate::provider_executables::kill_tree_and_wait(&mut child).await;
    result
}

#[derive(Debug)]
pub(crate) struct CodexLaunch {
    pub(crate) executable: PathBuf,
    pub(crate) path: OsString,
}

pub struct RuntimeManager {
    registry: Mutex<RuntimeRegistry>,
    max_live_sessions: AtomicU8,
    profile_switching: std::sync::atomic::AtomicBool,
}

#[derive(Default)]
struct RuntimeRegistry {
    connections: HashMap<String, Arc<RuntimeConnection>>,
    external_connections: HashMap<String, Arc<ExternalRuntimeConnection>>,
    launching_projects: HashMap<String, usize>,
}

pub struct ExternalRuntimeConnection {
    pub session_id: String,
    pub project_id: String,
    pub provider_id: String,
    pub(crate) state: Mutex<String>,
    active_run_id: Mutex<Option<String>>,
    last_activity_at: Mutex<String>,
    cancel_sender: Mutex<Option<(String, oneshot::Sender<()>)>>,
}

impl RuntimeManager {
    pub fn new(max_live_sessions: u8) -> Self {
        Self {
            registry: Mutex::new(RuntimeRegistry::default()),
            profile_switching: std::sync::atomic::AtomicBool::new(false),
            max_live_sessions: AtomicU8::new(
                max_live_sessions.clamp(MIN_LIVE_SESSIONS, MAX_LIVE_SESSIONS),
            ),
        }
    }

    async fn connection(&self, session_id: &str) -> Option<Arc<RuntimeConnection>> {
        self.registry
            .lock()
            .await
            .connections
            .get(session_id)
            .cloned()
    }

    pub fn is_profile_switching(&self) -> bool {
        self.profile_switching.load(Ordering::Acquire)
    }

    pub(crate) async fn while_idle<T>(
        &self,
        operation: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let registry = self.registry.lock().await;
        if !registry.connections.is_empty()
            || !registry.external_connections.is_empty()
            || !registry.launching_projects.is_empty()
        {
            return Err(
                "Close all live or starting agent sessions before switching to Manager mode."
                    .into(),
            );
        }
        operation()
    }

    pub async fn prepare_profile_switch(&self) -> Result<(), String> {
        let registry = self.registry.lock().await;
        if !registry.connections.is_empty()
            || !registry.external_connections.is_empty()
            || !registry.launching_projects.is_empty()
        {
            return Err(
                "Close all live or starting agent sessions before switching profiles.".into(),
            );
        }
        if self.profile_switching.swap(true, Ordering::AcqRel) {
            return Err("A profile switch is already in progress.".into());
        }
        Ok(())
    }

    pub fn cancel_profile_switch(&self) {
        self.profile_switching.store(false, Ordering::Release);
    }

    async fn reserve_launch(
        &self,
        project_id: &str,
        requested_session_id: Option<&str>,
    ) -> Result<(), String> {
        let mut registry = self.registry.lock().await;
        if self.is_profile_switching() {
            return Err("Forge is restarting to switch profiles.".into());
        }
        if requested_session_id.is_some_and(|session_id| {
            registry.connections.contains_key(session_id)
                || registry.external_connections.contains_key(session_id)
        }) {
            return Err("That session is already live.".to_string());
        }
        let launching = registry.launching_projects.values().sum::<usize>();
        let occupied = registry.connections.len() + registry.external_connections.len() + launching;
        let limit = usize::from(self.max_live_sessions.load(Ordering::Acquire));
        if occupied >= limit {
            return Err(format!(
                "The live-session limit of {limit} has been reached. Close an idle session or wait for a queued collaboration participant."
            ));
        }
        *registry
            .launching_projects
            .entry(project_id.to_string())
            .or_insert(0) += 1;
        Ok(())
    }

    async fn release_launch(&self, project_id: &str) {
        let mut registry = self.registry.lock().await;
        release_project_launch(&mut registry.launching_projects, project_id);
    }

    async fn activate(
        &self,
        project_id: String,
        session_id: String,
        connection: Arc<RuntimeConnection>,
    ) {
        let mut registry = self.registry.lock().await;
        release_project_launch(&mut registry.launching_projects, &project_id);
        registry.connections.insert(session_id, connection);
    }

    async fn remove(&self, session_id: &str) -> Option<Arc<RuntimeConnection>> {
        let mut registry = self.registry.lock().await;
        registry.connections.remove(session_id)
    }

    pub async fn reserve_external_launch(
        &self,
        project_id: &str,
        requested_session_id: Option<&str>,
    ) -> Result<(), String> {
        self.reserve_launch(project_id, requested_session_id).await
    }

    pub async fn release_external_launch(&self, project_id: &str) {
        self.release_launch(project_id).await;
    }

    pub async fn activate_external(
        &self,
        project_id: String,
        session_id: String,
        provider_id: String,
    ) -> Arc<ExternalRuntimeConnection> {
        let connection = Arc::new(ExternalRuntimeConnection {
            session_id: session_id.clone(),
            project_id: project_id.clone(),
            provider_id,
            state: Mutex::new("ready".to_string()),
            active_run_id: Mutex::new(None),
            last_activity_at: Mutex::new(chrono::Utc::now().to_rfc3339()),
            cancel_sender: Mutex::new(None),
        });
        let mut registry = self.registry.lock().await;
        release_project_launch(&mut registry.launching_projects, &project_id);
        registry
            .external_connections
            .insert(session_id, connection.clone());
        connection
    }

    pub async fn external_connection(
        &self,
        session_id: &str,
    ) -> Option<Arc<ExternalRuntimeConnection>> {
        self.registry
            .lock()
            .await
            .external_connections
            .get(session_id)
            .cloned()
    }

    pub async fn is_session_live(&self, session_id: &str) -> bool {
        let registry = self.registry.lock().await;
        registry.connections.contains_key(session_id)
            || registry.external_connections.contains_key(session_id)
    }

    pub async fn remove_external(
        &self,
        session_id: &str,
    ) -> Option<Arc<ExternalRuntimeConnection>> {
        self.registry
            .lock()
            .await
            .external_connections
            .remove(session_id)
    }

    pub async fn update_external(
        &self,
        session_id: &str,
        runtime_state: &str,
        active_run_id: Option<&str>,
    ) -> Result<(), String> {
        let connection = self
            .external_connection(session_id)
            .await
            .ok_or_else(|| "The provider session is not live.".to_string())?;
        *connection.state.lock().await = runtime_state.to_string();
        *connection.active_run_id.lock().await = active_run_id.map(str::to_string);
        *connection.last_activity_at.lock().await = chrono::Utc::now().to_rfc3339();
        Ok(())
    }

    pub async fn reserve_external_run(
        &self,
        session_id: &str,
        run_id: &str,
    ) -> Result<oneshot::Receiver<()>, String> {
        let connection = self
            .external_connection(session_id)
            .await
            .ok_or_else(|| "The provider session is not live.".to_string())?;
        let mut slot = connection.cancel_sender.lock().await;
        if slot.is_some() {
            return Err("The provider already owns an active run.".into());
        }
        let (sender, receiver) = oneshot::channel();
        *slot = Some((run_id.to_string(), sender));
        Ok(receiver)
    }

    pub async fn finish_external_run(
        &self,
        session_id: &str,
        run_id: &str,
        runtime_state: &str,
    ) -> Result<(), String> {
        let connection = self
            .external_connection(session_id)
            .await
            .ok_or("The provider session is not live.")?;
        let mut slot = connection.cancel_sender.lock().await;
        if slot.as_ref().is_some_and(|(owner, _)| owner == run_id) {
            *slot = None;
            *connection.state.lock().await = runtime_state.into();
            *connection.active_run_id.lock().await = None;
        }
        Ok(())
    }

    pub async fn cancel_external(&self, session_id: &str) -> Result<(), String> {
        let connection = self
            .external_connection(session_id)
            .await
            .ok_or_else(|| "The provider session is not live.".to_string())?;
        if let Some((_, sender)) = connection.cancel_sender.lock().await.as_mut() {
            // Keep the ownership reservation until the run has finished shutting down.
            let (replacement, _) = oneshot::channel();
            let sender = std::mem::replace(sender, replacement);
            let _ = sender.send(());
        }
        Ok(())
    }

    pub async fn capacity(&self) -> RuntimeCapacity {
        let (connections, external_connections) = {
            let registry = self.registry.lock().await;
            (
                registry.connections.values().cloned().collect::<Vec<_>>(),
                registry
                    .external_connections
                    .values()
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        };
        let mut live_sessions = Vec::with_capacity(connections.len() + external_connections.len());
        for connection in connections {
            let operation_kind = connection
                .foreground_operation
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .current
                .as_ref()
                .map(|operation| operation.kind);
            let state = if !connection.pending_approval_ids.lock().await.is_empty() {
                "awaiting_approval"
            } else if operation_kind == Some(ForegroundOperationKind::Compression) {
                "compacting"
            } else if matches!(
                operation_kind,
                Some(ForegroundOperationKind::Task | ForegroundOperationKind::StructuredProposal)
            ) {
                "working"
            } else if operation_kind == Some(ForegroundOperationKind::Closing) {
                "closing"
            } else {
                "ready"
            };
            live_sessions.push(LiveRuntimeSummary {
                session_id: connection.session_id.clone(),
                project_id: connection.project_id.clone(),
                provider_id: crate::providers::CODEX_PROVIDER_ID.to_string(),
                state: state.to_string(),
                active_run_id: connection.active_run_id.lock().await.clone(),
                last_activity_at: connection.last_activity_at.lock().await.clone(),
            });
        }
        for connection in external_connections {
            live_sessions.push(LiveRuntimeSummary {
                session_id: connection.session_id.clone(),
                project_id: connection.project_id.clone(),
                provider_id: connection.provider_id.clone(),
                state: connection.state.lock().await.clone(),
                active_run_id: connection.active_run_id.lock().await.clone(),
                last_activity_at: connection.last_activity_at.lock().await.clone(),
            });
        }
        live_sessions.sort_by(|left, right| right.last_activity_at.cmp(&left.last_activity_at));
        RuntimeCapacity {
            max_live_sessions: self.max_live_sessions.load(Ordering::Acquire),
            live_sessions,
        }
    }

    pub async fn project_is_live(&self, project_id: &str) -> bool {
        let registry = self.registry.lock().await;
        registry
            .connections
            .values()
            .any(|connection| connection.project_id == project_id)
            || registry
                .external_connections
                .values()
                .any(|connection| connection.project_id == project_id)
            || registry.launching_projects.contains_key(project_id)
    }

    pub async fn set_limit(&self, value: u8) -> Result<RuntimeCapacity, String> {
        if !(MIN_LIVE_SESSIONS..=MAX_LIVE_SESSIONS).contains(&value) {
            return Err(format!(
                "Live sessions must be between {MIN_LIVE_SESSIONS} and {MAX_LIVE_SESSIONS}."
            ));
        }
        let registry = self.registry.lock().await;
        let live_count = registry.connections.len()
            + registry.external_connections.len()
            + registry.launching_projects.values().sum::<usize>();
        drop(registry);
        if live_count > usize::from(value) {
            return Err(format!(
                "Close {} live session{} before lowering the limit to {value}.",
                live_count - usize::from(value),
                if live_count - usize::from(value) == 1 {
                    ""
                } else {
                    "s"
                }
            ));
        }
        self.max_live_sessions.store(value, Ordering::Release);
        Ok(self.capacity().await)
    }
}

fn release_project_launch(launching_projects: &mut HashMap<String, usize>, project_id: &str) {
    if let Some(count) = launching_projects.get_mut(project_id) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            launching_projects.remove(project_id);
        }
    }
}

pub async fn is_active_session(runtime: &RuntimeManager, session_id: &str) -> bool {
    runtime.connection(session_id).await.is_some()
        || runtime.external_connection(session_id).await.is_some()
}

struct RuntimeConnection {
    child: Mutex<Child>,
    stdin: Arc<Mutex<tokio::process::ChildStdin>>,
    thread_id: String,
    routing_thread_id: Option<String>,
    web_research_mode: Mutex<WebResearchMode>,
    session_id: String,
    project_id: String,
    active_turn_id: Arc<Mutex<Option<String>>>,
    active_run_id: Arc<Mutex<Option<String>>>,
    run_in_progress: Arc<AtomicBool>,
    foreground_operation: Arc<StdMutex<ForegroundOperationState>>,
    active_compression_id: Arc<Mutex<Option<String>>>,
    compression_request_id: Arc<Mutex<Option<u64>>>,
    compression_in_progress: Arc<AtomicBool>,
    profile: AgentProfile,
    budget_interrupt_sent: Arc<AtomicBool>,
    intentional_shutdown: Arc<AtomicBool>,
    // Set before CNERD force-stops the provider so the exit is reported accurately.
    forced_stop_reason: Arc<StdMutex<Option<String>>>,
    next_request_id: Arc<AtomicU64>,
    structured_capture: Arc<Mutex<Option<StructuredCapture>>>,
    models: Vec<RuntimeModel>,
    available_skills: Vec<AvailableSkillSnapshot>,
    routing_lock: Arc<Mutex<Option<SessionRoutingLock>>>,
    catalog_revision: String,
    pending_responses: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    provider_usage_baselines: Arc<Mutex<HashMap<String, ProviderUsage>>>,
    preflight_capture: Arc<Mutex<Option<PromptPreflightCapture>>>,
    pending_approval_ids: Arc<Mutex<HashSet<String>>>,
    last_activity_at: Arc<Mutex<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ForegroundOperationKind {
    Task,
    StructuredProposal,
    Compression,
    Closing,
}

#[derive(Debug, Clone)]
struct ForegroundOperation {
    token: u64,
    kind: ForegroundOperationKind,
    durable_id: Option<String>,
    request_id: Option<u64>,
    turn_id: Option<String>,
    stopping: bool,
}

#[derive(Debug, Default)]
struct ForegroundOperationState {
    next_token: u64,
    current: Option<ForegroundOperation>,
    retired: VecDeque<u64>,
    retired_turn_ids: VecDeque<String>,
}

impl ForegroundOperationState {
    fn reserve(&mut self, kind: ForegroundOperationKind) -> Result<u64, String> {
        if let Some(current) = self.current.as_ref() {
            let label = match current.kind {
                ForegroundOperationKind::Task | ForegroundOperationKind::StructuredProposal => {
                    "The current run must finish or be cancelled before starting another operation."
                }
                ForegroundOperationKind::Compression => {
                    "Wait for context compaction to finish before starting another operation."
                }
                ForegroundOperationKind::Closing => "This session is closing.",
            };
            return Err(label.to_string());
        }
        self.next_token = self.next_token.wrapping_add(1).max(1);
        let token = self.next_token;
        self.current = Some(ForegroundOperation {
            token,
            kind,
            durable_id: None,
            request_id: None,
            turn_id: None,
            stopping: false,
        });
        Ok(token)
    }

    fn current_for(&self, token: u64) -> Option<&ForegroundOperation> {
        self.current
            .as_ref()
            .filter(|operation| operation.token == token)
    }

    fn current_for_mut(&mut self, token: u64) -> Option<&mut ForegroundOperation> {
        self.current
            .as_mut()
            .filter(|operation| operation.token == token)
    }

    fn retire(&mut self, token: u64) -> bool {
        if self.current_for(token).is_none() {
            return false;
        }
        let operation = self.current.take().expect("matching operation exists");
        if let Some(turn_id) = operation.turn_id {
            self.retired_turn_ids.push_back(turn_id);
        }
        self.retired.push_back(token);
        while self.retired.len() > RETIRED_OPERATION_LIMIT {
            self.retired.pop_front();
        }
        while self.retired_turn_ids.len() > RETIRED_OPERATION_LIMIT {
            self.retired_turn_ids.pop_front();
        }
        true
    }

    fn accepted_or_retired(&self, token: u64) -> bool {
        self.current_for(token)
            .is_some_and(|operation| operation.turn_id.is_some())
            || self.retired.contains(&token)
    }
}

struct OperationReservation {
    owner: Arc<StdMutex<ForegroundOperationState>>,
    token: u64,
    armed: bool,
}

impl OperationReservation {
    fn reserve(
        owner: Arc<StdMutex<ForegroundOperationState>>,
        kind: ForegroundOperationKind,
    ) -> Result<Self, String> {
        let token = owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .reserve(kind)?;
        Ok(Self {
            owner,
            token,
            armed: true,
        })
    }

    fn bind_durable_id(&self, durable_id: &str) {
        if let Some(operation) = self
            .owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .current_for_mut(self.token)
        {
            operation.durable_id = Some(durable_id.to_string());
        }
    }

    fn bind_request(&self, request_id: u64) {
        if let Some(operation) = self
            .owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .current_for_mut(self.token)
        {
            operation.request_id = Some(request_id);
        }
    }

    fn mark_stopping(&self) {
        if let Some(operation) = self
            .owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .current_for_mut(self.token)
        {
            operation.stopping = true;
        }
    }

    fn disarm(mut self) -> u64 {
        self.armed = false;
        self.token
    }
}

impl Drop for OperationReservation {
    fn drop(&mut self) {
        if self.armed {
            self.owner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .retire(self.token);
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ProviderUsage {
    usd_micros: Option<i64>,
    credits_micros: Option<i64>,
}

struct StructuredCapture {
    run_id: String,
    text: String,
    sender: Option<oneshot::Sender<Result<String, String>>>,
}

struct PromptPreflightCapture {
    request_id: u64,
    turn_id: Option<String>,
    text: String,
    sender: Option<oneshot::Sender<Result<String, String>>>,
}

struct ConversationForkSource {
    session: AgentSession,
    through_run_id: String,
    provider_turn_id: String,
}

#[derive(serde::Deserialize)]
struct PromptPreflightResult {
    tier: RoutingTier,
    reason: String,
    #[serde(default)]
    skills: Vec<String>,
}

pub async fn start_session(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    _workspace_path: String,
    mut profile: AgentProfile,
) -> Result<RuntimeSession, String> {
    let _permission_guard = state.permission_gate.lock().await;
    let environment = state.db.primary_environment(&project_id)?;
    if environment.state != crate::application_contract::EnvironmentState::Ready {
        return Err("The primary environment is not ready for a helper session.".to_string());
    }
    providers::validate_execution_target(&profile.default_execution_target)?;
    let provider = providers::require_available(&profile.default_execution_target.provider_id)?;
    providers::require_capability(&provider, ProviderCapability::Streaming)?;
    let requested_sandbox = SandboxLevel::from_storage(&profile.sandbox_mode)?;
    let permission_policy = permissions::effective_policy(
        requested_sandbox,
        state.db.machine_permission_ceiling()?,
        ApprovalMode::Manual,
        EscalationPolicy::Ask,
    );
    providers::validate_sandbox(
        &profile.default_execution_target.provider_id,
        permission_policy.effective,
    )?;
    profile.sandbox_mode = permission_policy.effective.as_storage_str().to_string();
    start_session_in_environment(
        app,
        state.clone(),
        project_id,
        environment.workspace_path,
        profile,
        environment.id,
        permission_policy.approval_mode,
        requested_sandbox,
    )
    .await
}

pub async fn start_session_in_environment(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    workspace_path: String,
    profile: AgentProfile,
    environment_id: String,
    approval_mode: ApprovalMode,
    requested_sandbox: SandboxLevel,
) -> Result<RuntimeSession, String> {
    launch_session(
        app,
        state,
        project_id,
        workspace_path,
        profile,
        None,
        None,
        Some(environment_id),
        approval_mode,
        requested_sandbox,
    )
    .await
}

pub async fn resume_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session: AgentSession,
    workspace_path: String,
) -> Result<RuntimeSession, String> {
    let approval_mode = session.approval_mode;
    let requested_sandbox = session.requested_sandbox_mode;
    let profile = session_profile_snapshot(&session);
    let project_id = session.project_id.clone();
    launch_session(
        app,
        state,
        project_id,
        workspace_path,
        profile,
        Some(session),
        None,
        None,
        approval_mode,
        requested_sandbox,
    )
    .await
}

pub async fn branch_conversation(
    app: AppHandle,
    state: State<'_, AppState>,
    source_session: AgentSession,
    workspace_path: String,
    through_run_id: String,
    provider_turn_id: String,
) -> Result<RuntimeSession, String> {
    let environment_id = source_session.environment_id.clone();
    let approval_mode = source_session.approval_mode;
    let requested_sandbox = source_session.requested_sandbox_mode;
    let profile = session_profile_snapshot(&source_session);
    let project_id = source_session.project_id.clone();
    launch_session(
        app,
        state,
        project_id,
        workspace_path,
        profile,
        None,
        Some(ConversationForkSource {
            session: source_session,
            through_run_id,
            provider_turn_id,
        }),
        Some(environment_id),
        approval_mode,
        requested_sandbox,
    )
    .await
}

async fn launch_session(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    workspace_path: String,
    profile: AgentProfile,
    existing_session: Option<AgentSession>,
    fork_source: Option<ConversationForkSource>,
    new_environment_id: Option<String>,
    approval_mode: ApprovalMode,
    requested_sandbox: SandboxLevel,
) -> Result<RuntimeSession, String> {
    state
        .runtime
        .reserve_launch(
            &project_id,
            existing_session.as_ref().map(|session| session.id.as_str()),
        )
        .await?;
    let result = launch_reserved_session(
        app,
        state.clone(),
        project_id.clone(),
        workspace_path,
        profile,
        existing_session,
        fork_source,
        new_environment_id,
        approval_mode,
        requested_sandbox,
    )
    .await;
    if result.is_err() {
        state.runtime.release_launch(&project_id).await;
    }
    result
}

async fn launch_reserved_session(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    workspace_path: String,
    profile: AgentProfile,
    existing_session: Option<AgentSession>,
    fork_source: Option<ConversationForkSource>,
    new_environment_id: Option<String>,
    approval_mode: ApprovalMode,
    requested_sandbox: SandboxLevel,
) -> Result<RuntimeSession, String> {
    let project = state.db.get_project(&project_id)?;
    let legacy_skill_scope = project.skill_scope_mode == "legacy";
    let app_data_root = crate::native_paths::app_data_dir(app.app_handle())
        .map_err(|error| format!("Could not find the local app-data folder: {error}"))?;
    let registered_skill_root = if legacy_skill_scope {
        bundled_skills::legacy_root(&app, &app_data_root)?
    } else {
        bundled_skills::core_root(&app, &app_data_root)?
    };
    let mut available_skills = if legacy_skill_scope {
        bundled_skills::available_snapshots(&app)?
    } else {
        bundled_skills::core_snapshots(&app)?
    };

    let launch = resolve_codex_launch()?;
    let mut child = crate::provider_executables::command(&launch.executable)?
        .args(["app-server", "--listen", "stdio://"])
        .current_dir(&workspace_path)
        .env("PATH", &launch.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| {
            format!(
                "Codex App Server could not start from {} ({error}). Install Codex CLI or set CNERD_CODEX_BIN to its executable.",
                launch.executable.display()
            )
        })?;

    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Codex App Server did not expose an input stream.".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Codex App Server did not expose an event stream.".to_string())?;
    let stderr = child.stderr.take();
    let mut lines = BufReader::new(stdout).lines();
    let mut stdin = stdin;

    send_json(
        &mut stdin,
        &json!({
            "method": "initialize",
            "id": 1,
            "params": {
                "clientInfo": {
                    "name": "cnerd_agent_center",
                    "title": "CNerd Forge",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
    )
    .await?;
    let (_, mut pending) = wait_for_response(&mut lines, 1)
        .await
        .map_err(|error| format!("Codex App Server did not initialize: {error}"))?;
    send_json(
        &mut stdin,
        &json!({ "method": "initialized", "params": {} }),
    )
    .await?;
    send_json(
        &mut stdin,
        &json!({
            "method": "skills/extraRoots/set",
            "id": 2,
            "params": {
                "extraRoots": [registered_skill_root.to_string_lossy().to_string()]
            }
        }),
    )
    .await?;
    let (_, skill_root_pending) = wait_for_response(&mut lines, 2)
        .await
        .map_err(|error| format!("Codex could not register CNERD default skills: {error}"))?;
    pending.extend(skill_root_pending);
    send_json(
        &mut stdin,
        &json!({
            "method": "skills/list",
            "id": 3,
            "params": {
                "cwds": [workspace_path.clone()],
                "forceReload": true
            }
        }),
    )
    .await?;
    let (skills_response, skills_pending) = wait_for_response(&mut lines, 3)
        .await
        .map_err(|error| format!("Codex could not verify CNERD default skills: {error}"))?;
    pending.extend(skills_pending);
    merge_discovered_skills(&mut available_skills, &skills_response);
    for required in [
        "operational-integrity",
        "understand-first",
        "common-sense-ui",
    ] {
        let discovered = skills_response
            .pointer("/result/data")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .flat_map(|entry| {
                entry
                    .get("skills")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
            })
            .any(|skill| skill.get("name").and_then(Value::as_str) == Some(required));
        if !discovered {
            return Err(format!(
                "Codex did not discover the required bundled skill '{required}'. Reinstall this CNERD build."
            ));
        }
    }
    let mut catalog = Vec::new();
    let mut catalog_cursor: Option<String> = None;
    let mut startup_request_id = 4_u64;
    loop {
        let request_id = startup_request_id;
        startup_request_id += 1;
        let request = json!({
            "method": "model/list",
            "id": request_id,
            "params": {
                "cursor": catalog_cursor,
                "limit": 100,
                "includeHidden": false
            }
        });
        if send_json(&mut stdin, &request).await.is_err() {
            catalog.clear();
            break;
        }
        let Ok((response, page_pending)) = wait_for_response(&mut lines, request_id).await else {
            catalog.clear();
            break;
        };
        pending.extend(page_pending);
        if response.get("error").is_some() {
            catalog.clear();
            break;
        }
        catalog.extend(parse_model_page(&response));
        catalog_cursor = response
            .pointer("/result/nextCursor")
            .and_then(Value::as_str)
            .map(str::to_string);
        if catalog_cursor.is_none() {
            break;
        }
    }
    let catalog_revision = model_router::catalog_revision(&catalog);
    if profile.default_execution_target.model_policy == "pinned" {
        let pinned_id = profile
            .default_execution_target
            .model_id
            .as_deref()
            .ok_or_else(|| "The pinned OpenAI target does not name a model.".to_string())?;
        let pinned = catalog.iter().find(|model| model.id == pinned_id).ok_or_else(|| {
            format!(
                "The pinned OpenAI model `{pinned_id}` is not available in the current Codex catalog. No fallback was selected."
            )
        })?;
        model_router::validate_effort(
            pinned,
            profile.default_execution_target.reasoning_effort.as_deref(),
        )?;
    }
    let thread_request_id = startup_request_id;
    let resume_thread_id = existing_session
        .as_ref()
        .map(|session| session.provider_session_ref.clone());
    let fork_boundary = fork_source.as_ref().map(|source| {
        (
            source.session.provider_session_ref.as_str(),
            source.provider_turn_id.as_str(),
        )
    });
    send_json(
        &mut stdin,
        &thread_open_request(
            thread_request_id,
            &workspace_path,
            &profile.sandbox_mode,
            resume_thread_id.as_deref(),
            fork_boundary,
        ),
    )
    .await?;
    let thread_action = if fork_source.is_some() {
        "fork"
    } else if resume_thread_id.is_some() {
        "resume"
    } else {
        "start"
    };
    let (mut thread_response, later_pending) = wait_for_raw_response(&mut lines, thread_request_id)
        .await
        .map_err(|error| format!("Codex could not {thread_action} the thread: {error}"))?;
    pending.extend(later_pending);
    let mut opened_thread_request_id = thread_request_id;
    let mut replaced_empty_session_thread = false;
    if let Some(error) = thread_response.get("error") {
        let empty_session_lost_before_first_turn =
            existing_session.as_ref().is_some_and(|session| {
                is_missing_rollout_error(error)
                    && state
                        .db
                        .list_runs(&session.id)
                        .is_ok_and(|runs| runs.is_empty())
            });
        if empty_session_lost_before_first_turn {
            opened_thread_request_id += 1;
            send_json(
                &mut stdin,
                &thread_open_request(
                    opened_thread_request_id,
                    &workspace_path,
                    &profile.sandbox_mode,
                    None,
                    None,
                ),
            )
            .await?;
            let (replacement_response, replacement_pending) =
                wait_for_response(&mut lines, opened_thread_request_id)
                    .await
                    .map_err(|error| {
                        format!(
                            "Codex could not replace the empty session thread after its original rollout was unavailable: {error}"
                        )
                    })?;
            pending.extend(replacement_pending);
            thread_response = replacement_response;
            replaced_empty_session_thread = true;
        } else {
            return Err(format!(
                "Codex could not {thread_action} the thread: {}",
                provider_error_message(error, "The provider rejected the request.")
            ));
        }
    }
    if let Some(error) = thread_response.get("error") {
        return Err(format!(
            "Codex could not replace the empty session thread after its original rollout was unavailable: {}",
            provider_error_message(error, "The provider rejected the request.")
        ));
    }
    let thread_id = thread_response
        .pointer("/result/thread/id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Codex did not return a thread identifier after {thread_action}."))?
        .to_string();
    if !replaced_empty_session_thread
        && resume_thread_id
            .as_deref()
            .is_some_and(|expected| expected != thread_id)
    {
        return Err("Codex resumed a different thread than the selected session.".to_string());
    }

    let routing_thread_request_id = opened_thread_request_id + 1;
    let routing_thread_id = if send_json(
        &mut stdin,
        &json!({
            "method": "thread/start",
            "id": routing_thread_request_id,
            "params": {
                "cwd": workspace_path,
                "approvalPolicy": "never",
                "sandbox": "read-only",
                "config": { "web_search": "disabled" }
            }
        }),
    )
    .await
    .is_ok()
    {
        match wait_for_response(&mut lines, routing_thread_request_id).await {
            Ok((response, later_pending)) => {
                pending.extend(later_pending);
                response
                    .pointer("/result/thread/id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            }
            Err(_) => None,
        }
    } else {
        None
    };

    let (session_id, routing_lock) = match existing_session {
        Some(session) => {
            available_skills = session.available_skills.clone();
            if replaced_empty_session_thread {
                state.db.replace_empty_session_provider_ref(
                    &session.id,
                    &session.provider_session_ref,
                    &thread_id,
                )?;
            }
            state.db.mark_session_resumed(&session.id)?;
            (session.id, session.routing_lock)
        }
        None => {
            if let Some(source) = fork_source.as_ref() {
                available_skills = source.session.available_skills.clone();
            }
            let session = state.db.create_session_with_environment_target(
                &project_id,
                crate::providers::CODEX_PROVIDER_ID,
                &thread_id,
                &profile,
                &available_skills,
                &profile.default_execution_target,
                None,
                None,
                new_environment_id.as_deref(),
                approval_mode,
                Some(requested_sandbox),
            )?;
            let routing_lock = fork_source
                .as_ref()
                .and_then(|source| source.session.routing_lock.clone());
            if let Some(source) = fork_source.as_ref() {
                state.db.clone_session_history(
                    &source.session.id,
                    &session.id,
                    &source.through_run_id,
                )?;
            }
            if let Some(lock) = routing_lock.as_ref() {
                state.db.save_session_routing_lock(&session.id, lock)?;
            }
            (session.id, routing_lock)
        }
    };
    let stdin = Arc::new(Mutex::new(stdin));
    let active_turn_id = Arc::new(Mutex::new(None));
    let active_run_id = Arc::new(Mutex::new(None));
    let run_in_progress = Arc::new(AtomicBool::new(false));
    let foreground_operation = Arc::new(StdMutex::new(ForegroundOperationState::default()));
    let active_compression_id = Arc::new(Mutex::new(None));
    let compression_request_id = Arc::new(Mutex::new(None));
    let compression_in_progress = Arc::new(AtomicBool::new(false));
    let budget_interrupt_sent = Arc::new(AtomicBool::new(false));
    let intentional_shutdown = Arc::new(AtomicBool::new(false));
    let forced_stop_reason = Arc::new(StdMutex::new(None));
    let next_request_id = Arc::new(AtomicU64::new(routing_thread_request_id + 1));
    let structured_capture = Arc::new(Mutex::new(None));
    let pending_responses = Arc::new(Mutex::new(HashMap::new()));
    let provider_usage_baselines = Arc::new(Mutex::new(HashMap::new()));
    let preflight_capture = Arc::new(Mutex::new(None));
    let pending_approval_ids = Arc::new(Mutex::new(HashSet::new()));
    let last_activity_at = Arc::new(Mutex::new(chrono::Utc::now().to_rfc3339()));

    let connection = Arc::new(RuntimeConnection {
        child: Mutex::new(child),
        stdin: stdin.clone(),
        thread_id: thread_id.clone(),
        routing_thread_id: routing_thread_id.clone(),
        web_research_mode: Mutex::new(WebResearchMode::Disabled),
        session_id: session_id.clone(),
        project_id: project_id.clone(),
        active_turn_id: active_turn_id.clone(),
        active_run_id: active_run_id.clone(),
        run_in_progress: run_in_progress.clone(),
        foreground_operation: foreground_operation.clone(),
        active_compression_id: active_compression_id.clone(),
        compression_request_id: compression_request_id.clone(),
        compression_in_progress: compression_in_progress.clone(),
        profile: profile.clone(),
        budget_interrupt_sent: budget_interrupt_sent.clone(),
        intentional_shutdown: intentional_shutdown.clone(),
        forced_stop_reason: forced_stop_reason.clone(),
        next_request_id: next_request_id.clone(),
        structured_capture: structured_capture.clone(),
        models: catalog,
        available_skills: available_skills.clone(),
        routing_lock: Arc::new(Mutex::new(routing_lock)),
        catalog_revision,
        pending_responses: pending_responses.clone(),
        provider_usage_baselines: provider_usage_baselines.clone(),
        preflight_capture: preflight_capture.clone(),
        pending_approval_ids: pending_approval_ids.clone(),
        last_activity_at: last_activity_at.clone(),
    });
    state
        .runtime
        .activate(project_id.clone(), session_id.clone(), connection)
        .await;

    for message in pending {
        emit_message(&app, &session_id, &project_id, message.clone());
    }
    tokio::spawn(forward_stdout(
        lines,
        app.clone(),
        session_id.clone(),
        project_id.clone(),
        active_turn_id,
        active_run_id,
        run_in_progress,
        foreground_operation,
        active_compression_id,
        compression_request_id,
        compression_in_progress,
        stdin,
        thread_id.clone(),
        routing_thread_id,
        next_request_id,
        structured_capture,
        profile.tool_call_limit,
        profile.name,
        budget_interrupt_sent,
        intentional_shutdown,
        forced_stop_reason,
        pending_responses,
        provider_usage_baselines,
        preflight_capture,
        pending_approval_ids,
        last_activity_at,
        workspace_path,
    ));
    if let Some(stderr) = stderr {
        tokio::spawn(forward_stderr(
            stderr,
            app,
            session_id.clone(),
            project_id.clone(),
        ));
    }

    Ok(RuntimeSession {
        session_id,
        project_id,
        provider_id: crate::providers::CODEX_PROVIDER_ID.to_string(),
        provider_session_ref: thread_id,
        execution_target: profile.default_execution_target.clone(),
    })
}

fn thread_open_request(
    request_id: u64,
    workspace_path: &str,
    sandbox_mode: &str,
    resume_thread_id: Option<&str>,
    fork_boundary: Option<(&str, &str)>,
) -> Value {
    match (resume_thread_id, fork_boundary) {
        (None, Some((thread_id, last_turn_id))) => json!({
            "method": "thread/fork",
            "id": request_id,
            "params": {
                "threadId": thread_id,
                "lastTurnId": last_turn_id,
                "cwd": workspace_path,
                "approvalPolicy": "on-request",
                "sandbox": sandbox_mode,
                "config": { "web_search": "disabled" }
            }
        }),
        (Some(thread_id), None) => json!({
            "method": "thread/resume",
            "id": request_id,
            "params": {
                "threadId": thread_id,
                "cwd": workspace_path,
                "approvalPolicy": "on-request",
                "sandbox": sandbox_mode,
                "config": { "web_search": "disabled" }
            }
        }),
        (None, None) => json!({
            "method": "thread/start",
            "id": request_id,
            "params": {
                "cwd": workspace_path,
                "approvalPolicy": "on-request",
                "sandbox": sandbox_mode,
                "config": { "web_search": "disabled" }
            }
        }),
        (Some(_), Some(_)) => unreachable!("a thread cannot resume and fork at once"),
    }
}

fn is_missing_rollout_error(error: &Value) -> bool {
    provider_error_message(error, "")
        .to_ascii_lowercase()
        .contains("no rollout found for thread id")
}

fn session_profile_snapshot(session: &AgentSession) -> AgentProfile {
    AgentProfile {
        id: session
            .agent_profile_id
            .clone()
            .unwrap_or_else(|| format!("session:{}", session.id)),
        project_id: session.project_id.clone(),
        role: session.agent_profile_role.clone(),
        kind: "session-snapshot".to_string(),
        state: "active".to_string(),
        base_role: Some(session.agent_profile_role.clone()),
        name: session.agent_profile_name.clone(),
        description: session.agent_profile_description.clone(),
        base_instructions: session.agent_profile_instructions.clone(),
        additional_instructions: String::new(),
        instructions: session.agent_profile_instructions.clone(),
        sandbox_mode: session.sandbox_mode.clone(),
        context_file_limit: session.context_file_limit,
        context_token_budget: session.context_token_budget,
        run_seconds: session.run_seconds,
        tool_call_limit: session.tool_call_limit,
        default_execution_target: session.execution_target.clone(),
        is_default: false,
        revision: 1,
        created_at: session.started_at.clone(),
        updated_at: session
            .ended_at
            .clone()
            .unwrap_or_else(|| session.started_at.clone()),
    }
}

pub(crate) fn resolve_codex_launch() -> Result<CodexLaunch, String> {
    #[cfg(feature = "native-qa")]
    return Ok(CodexLaunch {
        executable: crate::native_qa::provider_executable()?,
        path: std::env::var_os("PATH").unwrap_or_default(),
    });
    #[cfg(not(feature = "native-qa"))]
    {
        let configured = std::env::var_os("CNERD_CODEX_BIN").filter(|value| !value.is_empty());
        let current_path = std::env::var_os("PATH");
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let executable = find_codex_executable(
            configured.as_deref(),
            current_path.as_deref(),
            home.as_deref(),
            is_executable_file,
        )?;
        let path = build_codex_child_path(current_path.as_deref(), home.as_deref(), &executable)?;
        Ok(CodexLaunch { executable, path })
    }
}

fn find_codex_executable<F>(
    configured: Option<&OsStr>,
    current_path: Option<&OsStr>,
    home: Option<&Path>,
    is_executable: F,
) -> Result<PathBuf, String>
where
    F: Fn(&Path) -> bool,
{
    crate::provider_executables::resolve(
        "codex",
        configured,
        current_path,
        standard_codex_candidates(home),
        is_executable,
    )
}

fn standard_codex_candidates(home: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(home) = home {
        for relative in [
            ".npm-global/bin/codex",
            ".local/bin/codex",
            ".local/share/pnpm/codex",
            ".local/share/mise/shims/codex",
            ".volta/bin/codex",
            ".bun/bin/codex",
            ".asdf/shims/codex",
        ] {
            candidates.push(home.join(relative));
        }
    }
    candidates.extend([
        PathBuf::from("/opt/homebrew/bin/codex"),
        PathBuf::from("/usr/local/bin/codex"),
        PathBuf::from("/usr/bin/codex"),
    ]);
    candidates
}

fn build_codex_child_path(
    current_path: Option<&OsStr>,
    home: Option<&Path>,
    executable: &Path,
) -> Result<OsString, String> {
    let mut directories = Vec::new();
    if let Some(parent) = executable.parent() {
        directories.push(parent.to_path_buf());
    }
    if let Some(home) = home {
        for relative in [
            ".local/bin",
            ".npm-global/bin",
            ".volta/bin",
            ".bun/bin",
            ".asdf/shims",
            ".local/share/mise/shims",
        ] {
            directories.push(home.join(relative));
        }
    }
    directories.extend([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
        PathBuf::from("/usr/sbin"),
        PathBuf::from("/sbin"),
    ]);
    if let Some(current_path) = current_path {
        directories.extend(std::env::split_paths(current_path));
    }
    deduplicate_paths(&mut directories);
    std::env::join_paths(directories)
        .map_err(|error| format!("Could not prepare the Codex runtime environment: {error}"))
}

fn deduplicate_paths(paths: &mut Vec<PathBuf>) {
    let mut seen = HashSet::new();
    paths.retain(|path| seen.insert(path.clone()));
}

fn is_executable_file(path: &Path) -> bool {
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

pub async fn preview_run_plan(
    state: State<'_, AppState>,
    session_id: String,
    prompt: String,
    attachment_paths: Vec<String>,
    override_tier: Option<RoutingTier>,
    check_skills: bool,
    excluded_skill_names: Vec<String>,
) -> Result<RunPlanPreview, String> {
    let attachments = prepare_task_attachments(attachment_paths)?;
    let (profile, models, catalog_revision, available_skills, routing_lock) = {
        let connection = state
            .runtime
            .connection(&session_id)
            .await
            .ok_or_else(|| "Start a Codex session to preview model routing.".to_string())?;
        (
            connection.profile.clone(),
            connection.models.clone(),
            connection.catalog_revision.clone(),
            connection.available_skills.clone(),
            connection.routing_lock.lock().await.clone(),
        )
    };
    let project = state.db.project_for_session(&session_id)?;
    let session = state.db.get_session(&session_id)?;
    let environment = state.db.get_environment(&session.environment_id)?;
    validate_attachment_scope(&attachments, Path::new(&environment.workspace_path))?;
    let index = context_guard::build_index_async(&project.id, &environment.workspace_path).await?;
    state.db.save_context_index(&environment.id, &index)?;
    let decisions = state.db.active_project_decisions(&project.id)?;
    let context_selection = context_guard::select_context_with_budget(
        &index,
        prompt.trim(),
        &decisions,
        profile.context_file_limit.try_into().unwrap_or(8),
        profile.context_token_budget,
    );
    let recommendation = model_router::decide(
        &prompt,
        &attachments,
        &context_selection,
        None,
        &models,
        &catalog_revision,
    );
    let routing_locked = routing_lock.is_some();
    let risk_escalation_recommended = routing_lock.as_ref().is_some_and(|locked| {
        recommendation.recommended_tier == RoutingTier::Deep && locked.tier != RoutingTier::Deep
    });
    let mut routing_decision = model_router::resolve_execution_target(
        model_router::decide(
            &prompt,
            &attachments,
            &context_selection,
            override_tier.or(routing_lock.as_ref().map(|locked| locked.tier)),
            &models,
            &catalog_revision,
        ),
        &profile.default_execution_target,
        routing_lock.as_ref().filter(|_| override_tier.is_none()),
        &attachments,
        &models,
    )?;
    routing_decision.requested_override = override_tier;
    let routing_options = [
        None,
        Some(RoutingTier::Economy),
        Some(RoutingTier::Balanced),
        Some(RoutingTier::Deep),
    ]
    .into_iter()
    .map(|tier| {
        let proposed = model_router::decide(
            &prompt,
            &attachments,
            &context_selection,
            tier.or(routing_lock.as_ref().map(|locked| locked.tier)),
            &models,
            &catalog_revision,
        );
        let mut option = model_router::resolve_execution_target(
            proposed.clone(),
            &profile.default_execution_target,
            routing_lock.as_ref().filter(|_| tier.is_none()),
            &attachments,
            &models,
        )
        .unwrap_or_else(|error| {
            let mut unavailable = proposed;
            unavailable.routing_available = false;
            unavailable.reasons.push(error);
            unavailable
        });
        option.requested_override = tier;
        option
    })
    .collect();
    let excluded = excluded_skill_names.into_iter().collect::<HashSet<_>>();
    let skill_suggestions = if check_skills {
        skill_router::suggest(&prompt, &available_skills)
            .into_iter()
            .filter(|skill| !excluded.contains(&skill.name))
            .collect()
    } else {
        Vec::new()
    };
    Ok(RunPlanPreview {
        context_selection,
        routing_decision,
        routing_options,
        skill_suggestions,
        routing_locked,
        risk_escalation_recommended,
    })
}

async fn request_prompt_preflight(
    connection: &RuntimeConnection,
    prompt: &str,
    candidate_skills: &[String],
    fixed_tier: Option<RoutingTier>,
) -> Result<PromptPreflightResult, String> {
    let routing_thread_id = connection
        .routing_thread_id
        .as_ref()
        .ok_or_else(|| "Fast prompt analysis is unavailable.".to_string())?
        .clone();
    let model = connection
        .models
        .iter()
        .find(|model| model.id == "gpt-5.6-luna")
        .map(|model| model.id.clone())
        .ok_or_else(|| {
            "Economy preflight model unavailable; using deterministic routing.".to_string()
        })?;
    let request_id = connection.next_request_id.fetch_add(1, Ordering::AcqRel);
    let (sender, receiver) = oneshot::channel();
    *connection.preflight_capture.lock().await = Some(PromptPreflightCapture {
        request_id,
        turn_id: None,
        text: String::new(),
        sender: Some(sender),
    });
    let tier_instruction = fixed_tier.map_or_else(
        || "Choose economy, balanced, or deep. Use economy for simple factual, wording, documentation, formatting, or explanation work; deep for security, destructive, production, migration, architecture, concurrency, or cross-cutting work; otherwise balanced.".to_string(),
        |tier| format!("The user fixed the tier to {}. Return that exact tier and do not analyze or change it.", tier.as_str()),
    );
    let skill_instruction = if candidate_skills.is_empty() {
        "Return an empty skills array.".to_string()
    } else {
        format!(
            "From this visible, user-removable shortlist, keep only skills that materially help. Never add another skill. Shortlist: {}.",
            candidate_skills.join(", ")
        )
    };
    let analysis_prompt = format!(
        "You are a tiny routing preflight. Do not use tools. Do not answer the user's request. {tier_instruction} {skill_instruction} Give one short user-facing reason.\n\nUser prompt:\n{prompt}"
    );
    let skill_schema = if candidate_skills.is_empty() {
        json!({ "type": "string" })
    } else {
        json!({ "type": "string", "enum": candidate_skills })
    };
    let schema = json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["tier", "reason", "skills"],
        "properties": {
            "tier": { "type": "string", "enum": ["economy", "balanced", "deep"] },
            "reason": { "type": "string", "maxLength": 120 },
            "skills": { "type": "array", "maxItems": 2, "items": skill_schema }
        }
    });
    let message = json!({
        "method": "turn/start",
        "id": request_id,
        "params": {
            "threadId": routing_thread_id,
            "input": turn_input(&analysis_prompt, &[]),
            "outputSchema": schema,
            "model": model,
            "effort": "low"
        }
    });
    let (ack_sender, ack_receiver) = oneshot::channel();
    connection
        .pending_responses
        .lock()
        .await
        .insert(request_id, ack_sender);
    if let Err(error) = send_json(&mut *connection.stdin.lock().await, &message).await {
        connection
            .pending_responses
            .lock()
            .await
            .remove(&request_id);
        let mut capture = connection.preflight_capture.lock().await;
        if capture.as_ref().map(|capture| capture.request_id) == Some(request_id) {
            *capture = None;
        }
        return Err(error);
    }
    if let Ok(Ok(response)) = timeout(Duration::from_secs(10), ack_receiver).await {
        if let Some(error) = response.get("error") {
            let mut capture = connection.preflight_capture.lock().await;
            if capture.as_ref().map(|capture| capture.request_id) == Some(request_id) {
                *capture = None;
            }
            return Err(provider_error_message(
                error,
                "Fast prompt analysis was rejected.",
            ));
        }
        if let Some(turn_id) = response.pointer("/result/turn/id").and_then(Value::as_str)
            && let Some(capture) = connection.preflight_capture.lock().await.as_mut()
            && capture.request_id == request_id
        {
            capture.turn_id = Some(turn_id.to_string());
        }
    } else {
        connection
            .pending_responses
            .lock()
            .await
            .remove(&request_id);
    }
    let text = match timeout(Duration::from_secs(15), receiver).await {
        Ok(Ok(result)) => result?,
        Ok(Err(_)) => return Err("Fast prompt analysis channel closed.".to_string()),
        Err(_) => {
            let mut capture = connection.preflight_capture.lock().await;
            if capture.as_ref().map(|capture| capture.request_id) == Some(request_id) {
                *capture = None;
            }
            return Err("Fast prompt analysis timed out.".to_string());
        }
    };
    serde_json::from_str(&text)
        .map_err(|error| format!("Fast prompt analysis returned invalid data: {error}"))
}

pub async fn send_task(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    prompt: String,
    attachment_paths: Vec<String>,
    override_tier: Option<RoutingTier>,
    check_skills: bool,
    selected_skill_names: Vec<String>,
    web_research_mode: WebResearchMode,
) -> Result<TaskDispatch, String> {
    send_task_with_prompt_limit(
        app,
        state,
        session_id,
        prompt,
        attachment_paths,
        override_tier,
        check_skills,
        selected_skill_names,
        web_research_mode,
        20_000,
        "Keep the task under 20,000 characters for this alpha.",
    )
    .await
}

pub(crate) async fn send_collaboration_task(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    prompt: String,
    attachment_paths: Vec<String>,
) -> Result<TaskDispatch, String> {
    send_task_with_prompt_limit(
        app,
        state,
        session_id,
        prompt,
        attachment_paths,
        None,
        false,
        Vec::new(),
        WebResearchMode::Disabled,
        120_000,
        "The collaboration exchange exceeded 120,000 characters. Shorten the source material or use fewer peer rounds.",
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn send_task_with_prompt_limit(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    prompt: String,
    attachment_paths: Vec<String>,
    override_tier: Option<RoutingTier>,
    check_skills: bool,
    selected_skill_names: Vec<String>,
    web_research_mode: WebResearchMode,
    prompt_character_limit: usize,
    prompt_limit_message: &str,
) -> Result<TaskDispatch, String> {
    let attachments = prepare_task_attachments(attachment_paths)?;
    let prompt = prompt.trim();
    if prompt.is_empty() && attachments.is_empty() {
        return Err(
            "Describe the project task or attach a file before starting the run.".to_string(),
        );
    }
    if prompt.chars().count() > prompt_character_limit {
        return Err(prompt_limit_message.to_string());
    }
    let prompt = if prompt.is_empty() {
        if attachments.len() == 1 {
            "Review the attached file.".to_string()
        } else {
            "Review the attached files.".to_string()
        }
    } else {
        prompt.to_string()
    };

    let connection = state
        .runtime
        .connection(&session_id)
        .await
        .ok_or_else(|| "Start a Codex session before sending a task.".to_string())?;
    let operation = OperationReservation::reserve(
        connection.foreground_operation.clone(),
        ForegroundOperationKind::Task,
    )?;
    let (profile, models, catalog_revision, available_skills, existing_lock) = (
        connection.profile.clone(),
        connection.models.clone(),
        connection.catalog_revision.clone(),
        connection.available_skills.clone(),
        connection.routing_lock.lock().await.clone(),
    );
    let project = state.db.project_for_session(&session_id)?;
    let session = state.db.get_session(&session_id)?;
    let environment = state.db.get_environment(&session.environment_id)?;
    validate_attachment_scope(&attachments, Path::new(&environment.workspace_path))?;
    let index = context_guard::build_index_async(&project.id, &environment.workspace_path).await?;
    state.db.save_context_index(&environment.id, &index)?;
    let decisions = state.db.active_project_decisions(&project.id)?;
    let context_selection = context_guard::select_context_with_budget(
        &index,
        &prompt,
        &decisions,
        profile.context_file_limit.try_into().unwrap_or(8),
        profile.context_token_budget,
    );
    let recommendation = model_router::decide(
        &prompt,
        &attachments,
        &context_selection,
        None,
        &models,
        &catalog_revision,
    );

    let usage_baseline = request_combined_provider_usage(
        connection.stdin.clone(),
        connection.next_request_id.clone(),
        connection.pending_responses.clone(),
        &connection.thread_id,
        connection.routing_thread_id.as_deref(),
        Duration::from_millis(750),
    )
    .await;

    let available_names = available_skills
        .iter()
        .map(|skill| skill.name.as_str())
        .collect::<HashSet<_>>();
    let mut applied_skills = skill_router::manual_mentions(&prompt, &available_skills);
    if check_skills {
        for name in selected_skill_names {
            if available_names.contains(name.as_str()) && !applied_skills.contains(&name) {
                applied_skills.push(name);
            }
        }
    }
    applied_skills.sort();
    applied_skills.dedup();

    let target_pinned = profile.default_execution_target.model_policy == "pinned";
    let should_analyze_model = override_tier.is_none() && existing_lock.is_none() && !target_pinned;
    let should_confirm_skills = check_skills && !applied_skills.is_empty();
    let preflight = if should_analyze_model || should_confirm_skills {
        request_prompt_preflight(
            &connection,
            &prompt,
            &applied_skills,
            override_tier.or(existing_lock.as_ref().map(|locked| locked.tier)),
        )
        .await
        .ok()
    } else {
        None
    };
    if let Some(preflight) = preflight.as_ref() {
        applied_skills.retain(|name| preflight.skills.contains(name));
    }

    let selected_tier = override_tier
        .or(existing_lock.as_ref().map(|locked| locked.tier))
        .or_else(|| preflight.as_ref().map(|result| result.tier))
        .unwrap_or(recommendation.recommended_tier);
    let selected_tier =
        if should_analyze_model && recommendation.recommended_tier == RoutingTier::Deep {
            RoutingTier::Deep
        } else {
            selected_tier
        };
    let retained_lock = existing_lock
        .as_ref()
        .filter(|_| override_tier.is_none() && !target_pinned);
    let lock_source = if target_pinned {
        "execution target"
    } else if override_tier.is_some() {
        "manual"
    } else if let Some(locked) = retained_lock {
        &locked.source
    } else {
        "Auto"
    };
    let lock_reason = retained_lock
        .map(|locked| locked.reason.as_str())
        .or_else(|| {
            preflight
                .as_ref()
                .map(|result| result.reason.trim())
                .filter(|reason| !reason.is_empty())
        })
        .unwrap_or_else(|| {
            recommendation
                .reasons
                .first()
                .map(String::as_str)
                .unwrap_or("Best fit for this session")
        });
    let mut routing_decision = model_router::resolve_execution_target(
        model_router::decide(
            &prompt,
            &attachments,
            &context_selection,
            Some(selected_tier),
            &models,
            &catalog_revision,
        ),
        &profile.default_execution_target,
        existing_lock.as_ref().filter(|_| override_tier.is_none()),
        &attachments,
        &models,
    )?;
    routing_decision.requested_override = override_tier;
    routing_decision.recommended_tier = recommendation.recommended_tier;
    routing_decision
        .reasons
        .retain(|reason| !reason.starts_with("One-run"));
    routing_decision.reasons.insert(
        0,
        format!("{lock_source} session selection · {lock_reason}"),
    );
    let routing_lock = retained_lock
        .cloned()
        .unwrap_or_else(|| SessionRoutingLock {
            tier: routing_decision.resolved_tier,
            model_id: routing_decision.model_id.clone(),
            model_display_name: routing_decision.model_display_name.clone(),
            effort: routing_decision.effort.clone(),
            source: lock_source.to_string(),
            reason: lock_reason.to_string(),
            locked_at: chrono::Utc::now().to_rfc3339(),
        });
    *connection.routing_lock.lock().await = Some(routing_lock.clone());
    state
        .db
        .save_session_routing_lock(&session_id, &routing_lock)?;

    configure_web_research(&connection, web_research_mode).await?;

    let assembled_prompt =
        crate::quality::augment(&skill_router::assemble_prompt(&prompt, &applied_skills));

    let mut dispatch = state.db.create_run(
        &session_id,
        &prompt,
        &attachments,
        &context_selection,
        &assembled_prompt,
        &applied_skills,
        check_skills,
        web_research_mode,
    )?;
    operation.bind_durable_id(&dispatch.run.id);
    let routing_decision =
        save_created_run_routing(&state.db, &dispatch.run.id, &routing_decision)?;
    dispatch.routing_decision = Some(routing_decision.clone());
    if let Some((baseline, raw)) = usage_baseline {
        let _ = state.db.save_session_usage_snapshot(
            &session_id,
            baseline.usd_micros,
            baseline.credits_micros,
            &raw,
        );
        connection
            .provider_usage_baselines
            .lock()
            .await
            .insert(dispatch.run.id.clone(), baseline);
    }
    *connection.active_run_id.lock().await = Some(dispatch.run.id.clone());
    *connection.active_turn_id.lock().await = None;
    connection.run_in_progress.store(true, Ordering::Release);
    connection
        .budget_interrupt_sent
        .store(false, Ordering::Release);
    let request_id = connection.next_request_id.fetch_add(1, Ordering::AcqRel);
    operation.bind_request(request_id);
    let guided_prompt =
        agent_profiles::task_prompt(&profile, &assembled_prompt, &context_selection.manifest);
    let message = json!({
        "method": "turn/start",
        "id": request_id,
        "params": {
            "threadId": connection.thread_id,
            "input": turn_input(&guided_prompt, &attachments),
            "model": routing_decision.model_id,
            "effort": routing_decision.effort
        }
    });

    if let Err(error) =
        send_turn_start_and_wait(&connection, &message, request_id, operation.token).await
    {
        *connection.active_run_id.lock().await = None;
        connection.run_in_progress.store(false, Ordering::Release);
        state.db.mark_run_failed(&dispatch.run.id, &error)?;
        if error.contains("could not be confirmed") {
            operation.mark_stopping();
            let token = operation.disarm();
            terminate_uncertain_start(&app, &state, &connection, token, &error).await;
        }
        return Err(error);
    }
    operation.disarm();

    let run_id = dispatch.run.id.clone();
    emit_message(
        &app,
        &connection.session_id,
        &connection.project_id,
        json!({
            "method": "routing.updated",
            "params": {
                "runId": run_id,
                "decision": routing_decision
            }
        }),
    );
    let profile_name = profile.name.clone();
    let run_seconds = profile.run_seconds;
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(run_seconds.try_into().unwrap_or(60))).await;
        enforce_run_timeout(&app, &session_id, &run_id, &profile_name, run_seconds).await;
    });

    Ok(dispatch)
}

/// `create_run` has already persisted a running row; if the routing record cannot
/// be saved the run never starts, so fail the row instead of leaving it running.
fn save_created_run_routing(
    database: &crate::persistence::Database,
    run_id: &str,
    routing: &crate::core::RoutingDecision,
) -> Result<crate::core::RoutingDecision, String> {
    database
        .save_routing_decision(run_id, routing)
        .inspect_err(|error| {
            let _ = database.mark_run_failed(run_id, &format!("The run could not start: {error}"));
        })
}

pub async fn send_team_task(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    prompt: String,
    template_id: String,
    agent_names: Vec<String>,
    attachment_paths: Vec<String>,
    override_tier: Option<RoutingTier>,
    check_skills: bool,
    selected_skill_names: Vec<String>,
) -> Result<TaskDispatch, String> {
    team::require_enforced_capability()?;
    let guided = team::supervisor_prompt(&template_id, &agent_names, prompt.trim())?;
    let dispatch = send_task(
        app,
        state.clone(),
        session_id,
        guided,
        attachment_paths,
        override_tier,
        check_skills,
        selected_skill_names,
        WebResearchMode::Disabled,
    )
    .await?;
    state.db.set_run_purpose(&dispatch.run.id, "team")?;
    Ok(dispatch)
}

pub async fn request_structured_proposal(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    prompt: String,
    output_schema: Value,
) -> Result<(TaskDispatch, String), String> {
    let connection =
        state.runtime.connection(&session_id).await.ok_or_else(|| {
            "Start the proposal session before requesting a proposal.".to_string()
        })?;
    let operation = OperationReservation::reserve(
        connection.foreground_operation.clone(),
        ForegroundOperationKind::StructuredProposal,
    )?;
    let (profile, models, catalog_revision) = (
        connection.profile.clone(),
        connection.models.clone(),
        connection.catalog_revision.clone(),
    );
    let timestamp = chrono::Utc::now().to_rfc3339();
    let selection = ContextSelection {
        strategy: "definition-proposal".to_string(),
        index_revision: "definition-only".to_string(),
        indexed_at: timestamp,
        candidate_files: 0,
        candidate_bytes: 0,
        candidate_decisions: 0,
        selected_files: Vec::new(),
        selected_decisions: Vec::new(),
        selected_bytes: 0,
        decision_characters: 0,
        estimated_tokens: (prompt.len() / 4).try_into().unwrap_or(i64::MAX),
        file_limit: 0,
        token_budget: profile.context_token_budget,
        budget_limited: false,
        reduction_percent: 100.0,
        truncated: false,
        manifest: "Definition proposal mode: no repository files or project memory were selected."
            .to_string(),
    };
    let prompt = crate::quality::augment(&prompt);
    let saved_lock = connection.routing_lock.lock().await.clone();
    let routing_decision = model_router::resolve_execution_target(
        model_router::decide(&prompt, &[], &selection, None, &models, &catalog_revision),
        &profile.default_execution_target,
        saved_lock.as_ref(),
        &[],
        &models,
    )?;
    configure_web_research(&connection, WebResearchMode::Disabled).await?;
    let mut dispatch = state.db.create_run(
        &session_id,
        &prompt,
        &[],
        &selection,
        &prompt,
        &[],
        false,
        WebResearchMode::Disabled,
    )?;
    operation.bind_durable_id(&dispatch.run.id);
    let routing_decision =
        save_created_run_routing(&state.db, &dispatch.run.id, &routing_decision)?;
    dispatch.routing_decision = Some(routing_decision.clone());
    if let Some((baseline, raw)) = request_combined_provider_usage(
        connection.stdin.clone(),
        connection.next_request_id.clone(),
        connection.pending_responses.clone(),
        &connection.thread_id,
        connection.routing_thread_id.as_deref(),
        Duration::from_millis(750),
    )
    .await
    {
        let _ = state.db.save_session_usage_snapshot(
            &session_id,
            baseline.usd_micros,
            baseline.credits_micros,
            &raw,
        );
        connection
            .provider_usage_baselines
            .lock()
            .await
            .insert(dispatch.run.id.clone(), baseline);
    }
    let (sender, receiver) = oneshot::channel();
    *connection.structured_capture.lock().await = Some(StructuredCapture {
        run_id: dispatch.run.id.clone(),
        text: String::new(),
        sender: Some(sender),
    });
    *connection.active_run_id.lock().await = Some(dispatch.run.id.clone());
    *connection.active_turn_id.lock().await = None;
    connection.run_in_progress.store(true, Ordering::Release);
    connection
        .budget_interrupt_sent
        .store(false, Ordering::Release);
    let request_id = connection.next_request_id.fetch_add(1, Ordering::AcqRel);
    operation.bind_request(request_id);
    let message = json!({
        "method": "turn/start",
        "id": request_id,
        "params": {
            "threadId": connection.thread_id,
            "input": turn_input(&prompt, &[]),
            "outputSchema": output_schema,
            "model": routing_decision.model_id,
            "effort": routing_decision.effort
        }
    });
    if let Err(error) =
        send_turn_start_and_wait(&connection, &message, request_id, operation.token).await
    {
        *connection.structured_capture.lock().await = None;
        *connection.active_run_id.lock().await = None;
        connection.run_in_progress.store(false, Ordering::Release);
        state.db.mark_run_failed(&dispatch.run.id, &error)?;
        if error.contains("could not be confirmed") {
            operation.mark_stopping();
            let token = operation.disarm();
            terminate_uncertain_start(&app, &state, &connection, token, &error).await;
        }
        return Err(error);
    }
    operation.disarm();
    let run_id = dispatch.run.id.clone();
    emit_message(
        &app,
        &connection.session_id,
        &connection.project_id,
        json!({
            "method": "routing.updated",
            "params": { "runId": run_id, "decision": routing_decision }
        }),
    );
    let run_seconds = profile.run_seconds;
    let profile_name = profile.name.clone();
    let timeout_app = app.clone();
    let timeout_session = session_id.clone();
    let timeout_run = run_id.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(run_seconds.try_into().unwrap_or(60))).await;
        enforce_run_timeout(
            &timeout_app,
            &timeout_session,
            &timeout_run,
            &profile_name,
            run_seconds,
        )
        .await;
    });
    let result = timeout(
        Duration::from_secs(run_seconds.saturating_add(20).try_into().unwrap_or(80)),
        receiver,
    )
    .await
    .map_err(|_| "Codex did not finish the proposal before the profile limit.".to_string())?
    .map_err(|_| "The proposal response channel closed unexpectedly.".to_string())??;
    Ok((dispatch, result))
}

pub fn prepare_task_attachments(paths: Vec<String>) -> Result<Vec<TaskAttachment>, String> {
    let mut attachments = Vec::new();
    let mut seen = HashSet::new();
    for raw_path in paths {
        if raw_path.trim().is_empty() {
            continue;
        }
        let requested_path = PathBuf::from(&raw_path);
        if !requested_path.is_absolute() {
            return Err("Attachments must use absolute local file paths.".to_string());
        }
        let path = std::fs::canonicalize(&requested_path).map_err(|error| {
            format!(
                "Could not attach {}: {error}",
                requested_path
                    .file_name()
                    .unwrap_or_else(|| requested_path.as_os_str())
                    .to_string_lossy()
            )
        })?;
        if !seen.insert(path.clone()) {
            continue;
        }
        if attachments.len() >= MAX_TASK_ATTACHMENTS {
            return Err(format!(
                "Attach no more than {MAX_TASK_ATTACHMENTS} files to one task."
            ));
        }
        let metadata = std::fs::metadata(&path)
            .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;
        if !metadata.is_file() {
            return Err(format!(
                "{} is a folder. Choose individual files to attach.",
                path.display()
            ));
        }
        if metadata.len() > MAX_ATTACHMENT_BYTES {
            return Err(format!(
                "{} is larger than the 25 MB attachment limit.",
                path.file_name()
                    .unwrap_or_else(|| path.as_os_str())
                    .to_string_lossy()
            ));
        }
        let name = path
            .file_name()
            .ok_or_else(|| "An attachment is missing a file name.".to_string())?
            .to_string_lossy()
            .to_string();
        attachments.push(TaskAttachment {
            kind: if is_supported_image(&path) {
                "image".to_string()
            } else {
                "file".to_string()
            },
            path: path.to_string_lossy().to_string(),
            name,
            size_bytes: metadata.len().try_into().unwrap_or(i64::MAX),
            sha256: format!(
                "{:x}",
                Sha256::digest(
                    std::fs::read(&path)
                        .map_err(|error| format!("Could not hash {}: {error}", path.display()))?
                )
            ),
        });
    }
    Ok(attachments)
}

pub fn validate_attachment_scope(
    attachments: &[TaskAttachment],
    workspace_path: &Path,
) -> Result<(), String> {
    canonical_workspace_attachments(attachments, workspace_path).map(|_| ())
}

/// Returns the attachments with each path replaced by the canonical path that was
/// checked against the workspace, so a caller that reads the files reads exactly
/// what was scoped rather than re-resolving the original path.
pub(crate) fn canonical_workspace_attachments(
    attachments: &[TaskAttachment],
    workspace_path: &Path,
) -> Result<Vec<TaskAttachment>, String> {
    let workspace = std::fs::canonicalize(workspace_path)
        .map_err(|error| format!("The selected environment could not be resolved: {error}"))?;
    attachments
        .iter()
        .map(|attachment| {
            let path = std::fs::canonicalize(&attachment.path)
                .map_err(|error| format!("Could not resolve {}: {error}", attachment.name))?;
            if path != workspace && !path.starts_with(&workspace) {
                return Err(format!(
                    "{} is outside the selected environment. Copy it into the environment before attaching it.",
                    attachment.name
                ));
            }
            Ok(TaskAttachment {
                path: path.to_string_lossy().into_owned(),
                ..attachment.clone()
            })
        })
        .collect()
}

fn is_supported_image(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp" | "gif")
    )
}

fn parse_model_page(response: &Value) -> Vec<RuntimeModel> {
    response
        .pointer("/result/data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|model| {
            let id = model
                .get("model")
                .or_else(|| model.get("id"))
                .and_then(Value::as_str)?;
            Some(RuntimeModel {
                id: id.to_string(),
                display_name: model
                    .get("displayName")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .to_string(),
                description: model
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                is_default: model
                    .get("isDefault")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                input_modalities: model
                    .get("inputModalities")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect(),
                supported_efforts: model
                    .get("supportedReasoningEfforts")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|effort| {
                        effort
                            .get("reasoningEffort")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .collect(),
            })
        })
        .collect()
}

fn merge_discovered_skills(skills: &mut Vec<AvailableSkillSnapshot>, response: &Value) {
    let discovered = response
        .pointer("/result/data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|entry| {
            entry
                .get("skills")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        });
    for skill in discovered {
        let Some(name) = skill.get("name").and_then(Value::as_str) else {
            continue;
        };
        let description = skill
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let source = skill
            .get("path")
            .or_else(|| skill.get("source"))
            .and_then(Value::as_str)
            .unwrap_or("Codex skill catalog");
        if let Some(existing) = skills.iter_mut().find(|candidate| candidate.name == name) {
            if existing.description.is_empty() {
                existing.description = description.to_string();
            }
        } else {
            skills.push(AvailableSkillSnapshot {
                name: name.to_string(),
                description: description.to_string(),
                version: "catalog".to_string(),
                fingerprint: {
                    let source = Path::new(source);
                    let root = if source.file_name().is_some_and(|n| n == "SKILL.md") {
                        source.parent().unwrap_or(source)
                    } else {
                        source
                    };
                    crate::skill_library::skill_bundle_fingerprint(root)
                        .map(|v| v.0)
                        .unwrap_or_else(|_| "unverified-provider-definition".into())
                },
                source: source.to_string(),
            });
        }
    }
    skills.sort_by(|left, right| left.name.cmp(&right.name));
    skills.dedup_by(|left, right| left.name == right.name);
}

fn turn_input(guided_prompt: &str, attachments: &[TaskAttachment]) -> Vec<Value> {
    let mut input = vec![json!({
        "type": "text",
        "text": guided_prompt,
        "text_elements": []
    })];
    input.extend(attachments.iter().map(|attachment| {
        if attachment.kind == "image" {
            json!({ "type": "localImage", "path": attachment.path })
        } else {
            json!({
                "type": "mention",
                "name": attachment.name,
                "path": attachment.path
            })
        }
    }));
    input
}

pub async fn compact_context(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<ConversationCompression, String> {
    let connection = state
        .runtime
        .connection(&session_id)
        .await
        .ok_or_else(|| "Start a Codex session before compacting context.".to_string())?;
    let operation = OperationReservation::reserve(
        connection.foreground_operation.clone(),
        ForegroundOperationKind::Compression,
    )?;
    if state.db.list_runs(&session_id)?.is_empty() {
        return Err("Complete a task before compacting this conversation.".to_string());
    }

    let compression = state.db.create_conversation_compression(&session_id)?;
    operation.bind_durable_id(&compression.id);
    let request_id = connection.next_request_id.fetch_add(1, Ordering::AcqRel);
    operation.bind_request(request_id);
    *connection.active_compression_id.lock().await = Some(compression.id.clone());
    *connection.compression_request_id.lock().await = Some(request_id);
    connection
        .compression_in_progress
        .store(true, Ordering::Release);
    let message = json!({
        "method": "thread/compact/start",
        "id": request_id,
        "params": { "threadId": connection.thread_id }
    });

    let (ack_sender, ack_receiver) = oneshot::channel();
    connection
        .pending_responses
        .lock()
        .await
        .insert(request_id, ack_sender);
    if let Err(error) = send_json(&mut *connection.stdin.lock().await, &message).await {
        connection
            .pending_responses
            .lock()
            .await
            .remove(&request_id);
        state.db.mark_compression_failed(&compression.id, &error)?;
        clear_compression(&connection).await;
        emit_compression_failure(
            &app,
            &connection.session_id,
            &connection.project_id,
            &compression.id,
            &error,
        );
        return Err(error);
    }

    let acknowledgement = timeout(START_ACK_TIMEOUT, ack_receiver).await;
    match acknowledgement {
        Ok(Ok(response)) if response.get("error").is_none() => {}
        Ok(Ok(response)) => {
            let error = provider_error_message(
                response.get("error").unwrap_or(&response),
                "Codex rejected context compaction.",
            );
            state.db.mark_compression_failed(&compression.id, &error)?;
            clear_compression(&connection).await;
            emit_compression_failure(
                &app,
                &connection.session_id,
                &connection.project_id,
                &compression.id,
                &error,
            );
            return Err(error);
        }
        _ => {
            connection
                .pending_responses
                .lock()
                .await
                .remove(&request_id);
            let accepted = connection
                .foreground_operation
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .accepted_or_retired(operation.token);
            if !accepted {
                let error = "Context compaction delivery could not be confirmed within 30 seconds. The session will be stopped before retry is available.".to_string();
                state.db.mark_compression_failed(&compression.id, &error)?;
                operation.mark_stopping();
                let token = operation.disarm();
                terminate_uncertain_start(&app, &state, &connection, token, &error).await;
                return Err(error);
            }
        }
    }

    let operation_token = operation.disarm();
    let timeout_app = app.clone();
    let timeout_session_id = session_id.clone();
    let timeout_compression_id = compression.id.clone();
    tokio::spawn(async move {
        tokio::time::sleep(COMPACTION_COMPLETION_TIMEOUT).await;
        enforce_compression_timeout(
            &timeout_app,
            &timeout_session_id,
            &timeout_compression_id,
            operation_token,
        )
        .await;
    });
    Ok(compression)
}

pub async fn cancel_run(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    let connection = state
        .runtime
        .connection(&session_id)
        .await
        .ok_or_else(|| "There is no live Codex session to cancel.".to_string())?;
    let turn_id = connection
        .active_turn_id
        .lock()
        .await
        .clone()
        .ok_or_else(|| "Codex has not started the turn yet. Try again in a moment.".to_string())?;
    let request_id = connection.next_request_id.fetch_add(1, Ordering::AcqRel);
    if connection
        .budget_interrupt_sent
        .swap(true, Ordering::AcqRel)
    {
        return Err("This run is already being interrupted.".to_string());
    }
    let result = send_json(
        &mut *connection.stdin.lock().await,
        &json!({
            "method": "turn/interrupt",
            "id": request_id,
            "params": { "threadId": connection.thread_id, "turnId": turn_id }
        }),
    )
    .await;
    let escalate = settle_interrupt_write(
        result,
        &connection.child,
        &connection.active_run_id,
        &connection.run_in_progress,
        &connection.budget_interrupt_sent,
        &connection.forced_stop_reason,
    )
    .await?;
    if let Some(run_id) = escalate {
        escalate_unconfirmed_interrupt(connection.clone(), run_id);
    }
    Ok(())
}

const INTERRUPT_WRITE_FAILED_REASON: &str = "CNERD could not deliver the interrupt to Codex, so it stopped the provider process; the run did not complete.";

/// Decides what follows a `turn/interrupt` write. A delivered interrupt returns the
/// run to watch for the confirmation timeout. An undeliverable one (for example a
/// broken stdin pipe while stdout is still open) cannot be confirmed by Codex, so
/// the provider is stopped now, exactly as the timeout would; the exit path then
/// marks the run failed with that reason. Only when there is no run left to stop is
/// the interrupt flag released and the write error returned.
async fn settle_interrupt_write(
    result: Result<(), String>,
    child: &Mutex<Child>,
    active_run_id: &Mutex<Option<String>>,
    run_in_progress: &AtomicBool,
    interrupt_sent: &AtomicBool,
    forced_stop_reason: &StdMutex<Option<String>>,
) -> Result<Option<String>, String> {
    let run_id = active_run_id.lock().await.clone();
    let Err(error) = result else {
        return Ok(run_id);
    };
    if let Some(run_id) = run_id
        && force_stop_if_still_interrupting(
            child,
            active_run_id,
            run_in_progress,
            interrupt_sent,
            forced_stop_reason,
            &run_id,
            INTERRUPT_WRITE_FAILED_REASON,
        )
        .await
    {
        return Ok(None);
    }
    interrupt_sent.store(false, Ordering::Release);
    Err(error)
}

const INTERRUPT_ESCALATION_REASON: &str = "Codex did not confirm the interrupt within 10 seconds. CNERD stopped the provider process; the run did not complete.";

// An interrupt only asks Codex to stop. If the turn never completes, stop the
// process so the session cannot stay "live" (blocking close and delete) forever.
// The process exit marks the run failed through the normal termination path.
fn escalate_unconfirmed_interrupt(connection: Arc<RuntimeConnection>, run_id: String) {
    tokio::spawn(async move {
        tokio::time::sleep(INTERRUPT_CONFIRMATION_TIMEOUT).await;
        force_stop_if_still_interrupting(
            &connection.child,
            &connection.active_run_id,
            &connection.run_in_progress,
            &connection.budget_interrupt_sent,
            &connection.forced_stop_reason,
            &run_id,
            INTERRUPT_ESCALATION_REASON,
        )
        .await;
    });
}

async fn force_stop_if_still_interrupting(
    child: &Mutex<Child>,
    active_run_id: &Mutex<Option<String>>,
    run_in_progress: &AtomicBool,
    interrupt_sent: &AtomicBool,
    forced_stop_reason: &StdMutex<Option<String>>,
    run_id: &str,
    reason: &str,
) -> bool {
    let still_interrupting = active_run_id.lock().await.as_deref() == Some(run_id)
        && run_in_progress.load(Ordering::Acquire)
        && interrupt_sent.load(Ordering::Acquire);
    if !still_interrupting {
        return false;
    }
    *forced_stop_reason
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(reason.to_string());
    let _ = crate::provider_executables::kill_tree(&mut *child.lock().await);
    true
}

pub async fn respond_to_approval(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    run_id: String,
    request_id: Value,
    decision: ApprovalDecision,
    source: ApprovalResolutionSource,
    resolution_rule: Option<String>,
    resolution_reason: Option<String>,
) -> Result<(), String> {
    let connection =
        state.runtime.connection(&session_id).await.ok_or_else(|| {
            "The Codex session for this approval is no longer running.".to_string()
        })?;
    if connection.active_run_id.lock().await.as_deref() != Some(run_id.as_str()) {
        return Err("This approval is no longer attached to the active run.".to_string());
    }
    // Serialize provider decisions with interrupts. The interrupt path marks its
    // intent before waiting for this lock, so whichever action wins this point
    // has an unambiguous ordering on the provider stream.
    let mut stdin = connection.stdin.lock().await;
    if connection.active_run_id.lock().await.as_deref() != Some(run_id.as_str()) {
        return Err("This approval is no longer attached to the active run.".to_string());
    }
    if connection.budget_interrupt_sent.load(Ordering::Acquire) {
        return Err(
            "This run is being interrupted and can no longer accept approvals.".to_string(),
        );
    }

    let response = prepare_approval_delivery(
        &state.db,
        &connection.pending_approval_ids,
        &run_id,
        &request_id,
        decision,
        source,
        resolution_rule.as_deref(),
        resolution_reason.as_deref(),
    )
    .await?;

    if let Err(error) = send_json(&mut *stdin, &response).await {
        let _ = state.db.mark_approval_delivery_uncertain(
            &run_id,
            &request_id,
            "CNERD recorded the decision, but delivery to the provider could not be confirmed.",
        );
        return Err(error);
    }
    let local_event = approval_resolution_event(
        &run_id,
        &request_id,
        decision,
        source,
        resolution_rule.as_deref(),
        resolution_reason.as_deref(),
    );
    state
        .db
        .record_runtime_message_then(&run_id, &local_event, |sequence| {
            emit_sequenced_message(
                &app,
                &connection.session_id,
                &connection.project_id,
                Some(&run_id),
                Some(sequence),
                &local_event,
            )
        })?;
    Ok(())
}

fn approval_resolution_event(
    run_id: &str,
    request_id: &Value,
    decision: ApprovalDecision,
    source: ApprovalResolutionSource,
    resolution_rule: Option<&str>,
    resolution_reason: Option<&str>,
) -> Value {
    json!({
        "method": "approval/resolved",
        "params": {
            "requestId": request_id,
            "decision": decision.as_protocol_value(),
            "runId": run_id,
            "resolutionSource": source,
            "resolutionRule": resolution_rule,
            "resolutionReason": resolution_reason
        }
    })
}

#[allow(clippy::too_many_arguments)]
async fn prepare_approval_delivery(
    database: &Database,
    pending_approval_ids: &Arc<Mutex<HashSet<String>>>,
    run_id: &str,
    request_id: &Value,
    decision: ApprovalDecision,
    source: ApprovalResolutionSource,
    resolution_rule: Option<&str>,
    resolution_reason: Option<&str>,
) -> Result<Value, String> {
    database.resolve_approval_with_metadata(
        run_id,
        request_id,
        decision.as_state(),
        source,
        resolution_rule,
        resolution_reason,
    )?;
    pending_approval_ids
        .lock()
        .await
        .remove(&provider_request_key(request_id));
    Ok(approval_provider_response(request_id, decision))
}

fn approval_provider_response(request_id: &Value, decision: ApprovalDecision) -> Value {
    json!({
        "id": request_id,
        "result": { "decision": decision.as_protocol_value() }
    })
}

fn native_auto_safe_request_id(approval_mode: ApprovalMode, message: &Value) -> Option<Value> {
    if approval_mode != ApprovalMode::AutoSafe
        || !matches!(
            message.get("method").and_then(Value::as_str),
            Some("item/commandExecution/requestApproval" | "item/fileChange/requestApproval")
        )
    {
        return None;
    }
    message.get("id").cloned()
}

// The canonical item/started is emitted after patch verification and before
// Codex requests a decision. Streaming patch updates are previews.
pub(crate) fn approval_file_changes(
    item: &Value,
) -> Option<Vec<crate::permissions::FileChange<'_>>> {
    use crate::permissions::FileChange;

    fn path(value: &Value) -> Option<&Path> {
        let name = value.as_str()?;
        (!name.trim().is_empty() && !name.contains('\0')).then(|| Path::new(name))
    }

    item.get("changes")?
        .as_array()?
        .iter()
        .map(|change| {
            let source = path(change.get("path")?)?;
            let kind = change.get("kind")?;
            if kind
                .as_object()?
                .keys()
                .any(|key| key != "type" && key != "move_path")
            {
                return None;
            }
            let destination = kind.get("move_path").filter(|value| !value.is_null());
            // Codex's patch operation supports text adds, updates, moves and deletes.
            // An unknown operation or a different kind shape needs manual review.
            match (kind.get("type")?.as_str()?, destination) {
                ("add", None) => Some(FileChange::Add(source)),
                ("update", None) => Some(FileChange::Update(source)),
                ("update", Some(destination)) => Some(FileChange::Move(source, path(destination)?)),
                ("delete", None) => Some(FileChange::Delete(source)),
                _ => None,
            }
        })
        .collect()
}

pub(crate) fn emit_auto_safe_refusal(
    app: &AppHandle,
    session: &AgentSession,
    run_id: &str,
    event: &Value,
) -> Result<(), String> {
    app.state::<AppState>()
        .db
        .record_runtime_message_then(run_id, event, |sequence| {
            emit_sequenced_message(
                app,
                &session.id,
                &session.project_id,
                Some(run_id),
                Some(sequence),
                event,
            )
        })?;
    Ok(())
}

async fn resolve_native_auto_safe_approval(
    app: &AppHandle,
    session_id: &str,
    run_id: Option<&str>,
    message: &Value,
    run_cwd: &str,
    approval_stream_complete: bool,
) {
    let Some(run_id) = run_id else { return };
    let state = app.state::<AppState>();
    let Ok(session) = state.db.get_session(session_id) else {
        return;
    };
    let Some(request_id) = native_auto_safe_request_id(session.approval_mode, message) else {
        return;
    };
    // The shared native response path reloads the persisted approval, rechecks the
    // workspace boundary and allowlist, and atomically claims the provider request.
    // Unsafe actions remain pending for a person instead of being silently denied.
    let _ = crate::respond_to_auto_safe_approval(
        app.clone(),
        state,
        session,
        run_id.to_string(),
        request_id,
        run_cwd,
        approval_stream_complete,
    )
    .await;
}

pub async fn shutdown_runtime(runtime: &RuntimeManager) -> Vec<(String, String)> {
    let (connections, external_connections) = {
        let mut registry = runtime.registry.lock().await;
        registry.launching_projects.clear();
        (
            registry
                .connections
                .drain()
                .map(|(_, connection)| connection)
                .collect::<Vec<_>>(),
            registry
                .external_connections
                .values()
                .cloned()
                .collect::<Vec<_>>(),
        )
    };
    let mut errors = Vec::new();
    for connection in connections {
        if !connection.run_in_progress.load(Ordering::Acquire)
            && !connection.compression_in_progress.load(Ordering::Acquire)
        {
            connection
                .intentional_shutdown
                .store(true, Ordering::Release);
        }
        if let Err(error) =
            crate::provider_executables::kill_tree_and_wait(&mut *connection.child.lock().await)
                .await
        {
            errors.push((
                connection.session_id.clone(),
                format!("The Codex runtime could not close during application shutdown: {error}"),
            ));
        }
    }
    for connection in external_connections {
        let _ = runtime.cancel_external(&connection.session_id).await;
        let stopped = tokio::time::timeout(Duration::from_secs(5), async {
            while connection.cancel_sender.lock().await.is_some() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        if stopped.is_err() {
            errors.push((
                connection.session_id.clone(),
                "Provider did not finish shutdown within five seconds.".into(),
            ));
        }
        runtime.remove_external(&connection.session_id).await;
    }
    errors
}

pub async fn close_runtime_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<RuntimeCapacity, String> {
    let connection = state
        .runtime
        .connection(&session_id)
        .await
        .ok_or_else(|| "That session is no longer live.".to_string())?;
    let closing = OperationReservation::reserve(
        connection.foreground_operation.clone(),
        ForegroundOperationKind::Closing,
    )?;
    if let Some((usage, raw)) = request_combined_provider_usage(
        connection.stdin.clone(),
        connection.next_request_id.clone(),
        connection.pending_responses.clone(),
        &connection.thread_id,
        connection.routing_thread_id.as_deref(),
        Duration::from_millis(750),
    )
    .await
    {
        let _ = state.db.save_session_usage_snapshot(
            &session_id,
            usage.usd_micros,
            usage.credits_micros,
            &raw,
        );
    }
    connection
        .intentional_shutdown
        .store(true, Ordering::Release);
    crate::provider_executables::kill_tree_and_wait(&mut *connection.child.lock().await)
        .await
        .map_err(|error| format!("The Codex session could not be closed: {error}"))?;
    let closing_token = closing.disarm();
    connection
        .foreground_operation
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .retire(closing_token);
    state.runtime.remove(&session_id).await;
    state.db.mark_runtime_closed(&session_id)?;
    Ok(state.runtime.capacity().await)
}

pub(crate) async fn wait_for_response<R: tokio::io::AsyncBufRead + Unpin>(
    lines: &mut Lines<R>,
    request_id: u64,
) -> Result<(Value, Vec<Value>), String> {
    let (message, pending) = wait_for_raw_response(lines, request_id).await?;
    if let Some(error) = message.get("error") {
        return Err(provider_error_message(error, "Codex rejected the request"));
    }
    Ok((message, pending))
}

// Thread resume handles a missing empty rollout itself. Preserve that protocol error
// and intervening notifications; other startup callers still reject errors above.
async fn wait_for_raw_response<R: tokio::io::AsyncBufRead + Unpin>(
    lines: &mut Lines<R>,
    request_id: u64,
) -> Result<(Value, Vec<Value>), String> {
    timeout(Duration::from_secs(15), async {
        let mut pending = Vec::new();
        loop {
            // `Lines` is only a carrier here: reading the inner reader directly keeps the
            // startup handshake bounded and lossy like the event stream, and leaves the
            // `Lines` buffers empty for callers that later take `into_inner`.
            let line = match read_provider_line(lines.get_mut(), MAX_PROVIDER_EVENT_BYTES)
                .await
                .map_err(|error| format!("The Codex event stream failed: {error}"))?
                .ok_or_else(|| "The Codex process exited unexpectedly.".to_string())?
            {
                ProviderLine::Complete(line) => line,
                ProviderLine::Oversized(_) => {
                    return Err(format!(
                        "Codex sent a startup message larger than the {MAX_PROVIDER_EVENT_BYTES}-byte limit."
                    ));
                }
            };
            let message: Value = serde_json::from_str(&line).map_err(|error| {
                format!("Codex returned malformed JSON during startup: {error}")
            })?;
            if message.get("id").and_then(Value::as_u64) == Some(request_id) {
                return Ok((message, pending));
            }
            pending.push(message);
        }
    })
    .await
    .map_err(|_| "Codex did not respond within 15 seconds.".to_string())?
}

async fn request_provider_usage(
    stdin: Arc<Mutex<tokio::process::ChildStdin>>,
    next_request_id: Arc<AtomicU64>,
    pending_responses: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    thread_id: &str,
    ceiling: Duration,
) -> Option<(ProviderUsage, Value)> {
    let request_id = next_request_id.fetch_add(1, Ordering::AcqRel);
    let (sender, receiver) = oneshot::channel();
    pending_responses.lock().await.insert(request_id, sender);
    let request = json!({
        "method": "account/usage/read",
        "id": request_id,
        "params": { "threadId": thread_id }
    });
    if send_json(&mut *stdin.lock().await, &request).await.is_err() {
        pending_responses.lock().await.remove(&request_id);
        return None;
    }
    let response = match timeout(ceiling, receiver).await {
        Ok(Ok(response)) => response,
        _ => {
            pending_responses.lock().await.remove(&request_id);
            return None;
        }
    };
    let thread_usage = response.pointer("/result/threadUsage")?;
    Some((
        ProviderUsage {
            usd_micros: thread_usage
                .get("estimatedUsageUsdMicros")
                .and_then(Value::as_i64),
            credits_micros: thread_usage
                .get("estimatedUsageCreditsMicros")
                .and_then(Value::as_i64),
        },
        thread_usage.clone(),
    ))
}

fn web_research_config_request(
    request_id: u64,
    thread_id: &str,
    current: WebResearchMode,
    mode: WebResearchMode,
) -> Option<Value> {
    // Starting/resuming a connection already sets Disabled. A redundant resume
    // fails for fresh threads whose first turn has not created a rollout yet.
    if current == mode {
        return None;
    }
    Some(json!({
        "method": "thread/resume",
        "id": request_id,
        "params": {
            "threadId": thread_id,
            "config": { "web_search": mode.as_storage_str() }
        }
    }))
}

async fn configure_web_research(
    connection: &RuntimeConnection,
    mode: WebResearchMode,
) -> Result<(), String> {
    let mut current_mode = connection.web_research_mode.lock().await;
    let request_id = connection.next_request_id.fetch_add(1, Ordering::AcqRel);
    let Some(request) =
        web_research_config_request(request_id, &connection.thread_id, *current_mode, mode)
    else {
        return Ok(());
    };
    let (sender, receiver) = oneshot::channel();
    connection
        .pending_responses
        .lock()
        .await
        .insert(request_id, sender);
    if let Err(error) = send_json(&mut *connection.stdin.lock().await, &request).await {
        connection
            .pending_responses
            .lock()
            .await
            .remove(&request_id);
        return Err(format!(
            "Codex web research could not be configured for this run: {error}"
        ));
    }
    let response = match timeout(Duration::from_secs(10), receiver).await {
        Ok(Ok(response)) => response,
        _ => {
            connection
                .pending_responses
                .lock()
                .await
                .remove(&request_id);
            return Err(
                "Codex did not confirm the web research setting for this run within 10 seconds."
                    .to_string(),
            );
        }
    };
    if let Some(error) = response.get("error") {
        return Err(format!(
            "Codex rejected the web research setting for this run: {}",
            provider_error_message(error, "The provider rejected the configuration override.")
        ));
    }
    let resumed_thread_id = response
        .pointer("/result/thread/id")
        .and_then(Value::as_str)
        .unwrap_or(&connection.thread_id);
    if resumed_thread_id != connection.thread_id {
        return Err("Codex configured a different thread than the active session.".to_string());
    }
    *current_mode = mode;
    Ok(())
}

async fn request_combined_provider_usage(
    stdin: Arc<Mutex<tokio::process::ChildStdin>>,
    next_request_id: Arc<AtomicU64>,
    pending_responses: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    thread_id: &str,
    routing_thread_id: Option<&str>,
    ceiling: Duration,
) -> Option<(ProviderUsage, Value)> {
    let main = request_provider_usage(
        stdin.clone(),
        next_request_id.clone(),
        pending_responses.clone(),
        thread_id,
        ceiling,
    );
    if let Some(routing_thread_id) = routing_thread_id {
        let routing = request_provider_usage(
            stdin,
            next_request_id,
            pending_responses,
            routing_thread_id,
            ceiling,
        );
        let (main, routing) = tokio::join!(main, routing);
        let (main_usage, main_raw) = main?;
        let (routing_usage, routing_raw) = routing.unwrap_or_default();
        let sum = |left: Option<i64>, right: Option<i64>| match (left, right) {
            (Some(left), Some(right)) => Some(left.saturating_add(right)),
            (Some(value), None) | (None, Some(value)) => Some(value),
            (None, None) => None,
        };
        return Some((
            ProviderUsage {
                usd_micros: sum(main_usage.usd_micros, routing_usage.usd_micros),
                credits_micros: sum(main_usage.credits_micros, routing_usage.credits_micros),
            },
            json!({ "taskThread": main_raw, "routingThread": routing_raw }),
        ));
    }
    main.await
}

async fn finalize_provider_usage(
    app: AppHandle,
    session_id: String,
    run_id: String,
    thread_id: String,
    routing_thread_id: Option<String>,
    stdin: Arc<Mutex<tokio::process::ChildStdin>>,
    next_request_id: Arc<AtomicU64>,
    pending_responses: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    baseline: ProviderUsage,
) {
    for delay in [250_u64, 750, 2_000] {
        tokio::time::sleep(Duration::from_millis(delay)).await;
        let Some((current, raw)) = request_combined_provider_usage(
            stdin.clone(),
            next_request_id.clone(),
            pending_responses.clone(),
            &thread_id,
            routing_thread_id.as_deref(),
            Duration::from_millis(750),
        )
        .await
        else {
            continue;
        };
        let state = app.state::<AppState>();
        let _ = state.db.save_session_usage_snapshot(
            &session_id,
            current.usd_micros,
            current.credits_micros,
            &raw,
        );
        let advanced = current
            .usd_micros
            .zip(baseline.usd_micros)
            .is_some_and(|(current, baseline)| current > baseline)
            || current
                .credits_micros
                .zip(baseline.credits_micros)
                .is_some_and(|(current, baseline)| current > baseline);
        if advanced {
            if let (Some(current_cost), Some(baseline_cost)) =
                (current.usd_micros, baseline.usd_micros)
            {
                let credits = current
                    .credits_micros
                    .zip(baseline.credits_micros)
                    .map(|(current, baseline)| current.saturating_sub(baseline));
                let _ = state.db.finalize_provider_run_cost(
                    &run_id,
                    current_cost.saturating_sub(baseline_cost),
                    credits,
                );
            }
            emit_efficiency_update(&app, &session_id, &run_id);
            return;
        }
    }
    emit_efficiency_update(&app, &session_id, &run_id);
}

fn spawn_session_usage_refresh(
    app: AppHandle,
    session_id: String,
    thread_id: String,
    routing_thread_id: Option<String>,
    stdin: Arc<Mutex<tokio::process::ChildStdin>>,
    next_request_id: Arc<AtomicU64>,
    pending_responses: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let Some((usage, raw)) = request_combined_provider_usage(
            stdin,
            next_request_id,
            pending_responses,
            &thread_id,
            routing_thread_id.as_deref(),
            Duration::from_millis(750),
        )
        .await
        else {
            return;
        };
        let state = app.state::<AppState>();
        let _ = state.db.save_session_usage_snapshot(
            &session_id,
            usage.usd_micros,
            usage.credits_micros,
            &raw,
        );
    });
}

async fn route_pending_response(
    message: &Value,
    pending_responses: &Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
) -> bool {
    let Some(response_id) = message.get("id").and_then(Value::as_u64) else {
        return false;
    };
    let Some(sender) = pending_responses.lock().await.remove(&response_id) else {
        return false;
    };
    let _ = sender.send(message.clone());
    true
}

struct RootLifecycleTransition {
    persistence_error: Option<String>,
    run_id: Option<String>,
    approval_is_actionable: bool,
    matched_operation_token: Option<u64>,
    turn_completed: bool,
    ignored_completion: bool,
}

fn parse_approval_stream_line(
    line: ProviderLine,
    approval_stream_complete: &mut bool,
) -> Result<Value, (String, String)> {
    let parsed = match line {
        ProviderLine::Complete(line) => {
            serde_json::from_str::<Value>(&line).map_err(|error| (error.to_string(), line))
        }
        ProviderLine::Oversized(prefix) => Err((
            format!("the event exceeded the {MAX_PROVIDER_EVENT_BYTES}-byte limit and was skipped"),
            prefix,
        )),
    };
    if parsed.is_err() {
        *approval_stream_complete = false;
    }
    parsed
}

/// `emit` forwards the message to the UI with its run and persisted sequence.
/// It runs while the record is still ordered against every other recorded
/// event, so the UI receives persisted events in sequence order. It is not
/// called for an ignored completion, an approval request that is no longer
/// actionable, or a message whose record failed. A message outside any run is
/// not persisted and is emitted with no sequence.
#[allow(clippy::too_many_arguments)]
async fn apply_root_lifecycle_message(
    database: &Database,
    thread_id: &str,
    message: &Value,
    active_turn_id: &Arc<Mutex<Option<String>>>,
    active_run_id: &Arc<Mutex<Option<String>>>,
    foreground_operation: &Arc<StdMutex<ForegroundOperationState>>,
    pending_approval_ids: &Arc<Mutex<HashSet<String>>>,
    emit: impl FnOnce(Option<&str>, Option<i64>),
) -> RootLifecycleTransition {
    let method = message.get("method").and_then(Value::as_str);
    let message_thread_id = message.pointer("/params/threadId").and_then(Value::as_str);
    let is_root_thread = message_thread_id == Some(thread_id);
    let is_root_event = message_thread_id
        .map(|event_thread_id| event_thread_id == thread_id)
        .unwrap_or(true);
    let run_id = active_run_id.lock().await.clone();
    let is_approval_request = matches!(
        method,
        Some("item/commandExecution/requestApproval" | "item/fileChange/requestApproval")
    );
    let approval_is_actionable = is_approval_request
        && is_root_event
        && run_id.as_deref().is_some_and(|run_id| {
            database
                .get_task_run(run_id)
                .is_ok_and(|run| run.state == "running")
        });
    if approval_is_actionable {
        if let Some(request_id) = message.get("id") {
            pending_approval_ids
                .lock()
                .await
                .insert(provider_request_key(request_id));
        }
    } else if matches!(method, Some("approval/resolved" | "serverRequest/resolved"))
        && let Some(request_id) = message
            .pointer("/params/requestId")
            .or_else(|| message.get("id"))
    {
        pending_approval_ids
            .lock()
            .await
            .remove(&provider_request_key(request_id));
    }
    let event_turn_id = message
        .pointer("/result/turn/id")
        .or_else(|| message.pointer("/params/turn/id"))
        .and_then(Value::as_str);
    let mut matched_operation_token = None;
    if is_root_thread
        && matches!(method, Some("turn/started" | "turn/completed"))
        && let Some(turn_id) = event_turn_id
        && let Some((token, operation_run_id)) =
            bind_current_root_turn(foreground_operation, turn_id)
        && operation_run_id.as_deref() == run_id.as_deref()
    {
        *active_turn_id.lock().await = Some(turn_id.to_string());
        matched_operation_token = Some(token);
    }
    let turn_completed = method == Some("turn/completed") && matched_operation_token.is_some();
    let ignored_completion = method == Some("turn/completed") && !turn_completed;
    // An approval request that is no longer actionable is replaced by a warning.
    let emits = !ignored_completion && (!is_approval_request || approval_is_actionable);
    let persistence_error = if !ignored_completion && let Some(run_id) = run_id.as_deref() {
        database
            .record_runtime_message_then(run_id, message, |sequence| {
                if emits {
                    emit(Some(run_id), Some(sequence));
                }
            })
            .err()
    } else {
        if emits {
            emit(None, None);
        }
        None
    };
    RootLifecycleTransition {
        persistence_error,
        run_id,
        approval_is_actionable,
        matched_operation_token,
        turn_completed,
        ignored_completion,
    }
}

async fn finish_root_lifecycle(
    operation_token: Option<u64>,
    foreground_operation: &Arc<StdMutex<ForegroundOperationState>>,
    active_turn_id: &Arc<Mutex<Option<String>>>,
    active_run_id: &Arc<Mutex<Option<String>>>,
    run_in_progress: &Arc<AtomicBool>,
    pending_approval_ids: &Arc<Mutex<HashSet<String>>>,
) {
    if let Some(token) = operation_token {
        foreground_operation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retire(token);
    }
    *active_turn_id.lock().await = None;
    *active_run_id.lock().await = None;
    run_in_progress.store(false, Ordering::Release);
    pending_approval_ids.lock().await.clear();
}

async fn forward_stdout(
    lines: Lines<BufReader<ChildStdout>>,
    app: AppHandle,
    session_id: String,
    project_id: String,
    active_turn_id: Arc<Mutex<Option<String>>>,
    active_run_id: Arc<Mutex<Option<String>>>,
    run_in_progress: Arc<AtomicBool>,
    foreground_operation: Arc<StdMutex<ForegroundOperationState>>,
    active_compression_id: Arc<Mutex<Option<String>>>,
    compression_request_id: Arc<Mutex<Option<u64>>>,
    compression_in_progress: Arc<AtomicBool>,
    stdin: Arc<Mutex<tokio::process::ChildStdin>>,
    thread_id: String,
    routing_thread_id: Option<String>,
    next_request_id: Arc<AtomicU64>,
    structured_capture: Arc<Mutex<Option<StructuredCapture>>>,
    tool_call_limit: i64,
    profile_name: String,
    budget_interrupt_sent: Arc<AtomicBool>,
    intentional_shutdown: Arc<AtomicBool>,
    forced_stop_reason: Arc<StdMutex<Option<String>>>,
    pending_responses: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    provider_usage_baselines: Arc<Mutex<HashMap<String, ProviderUsage>>>,
    preflight_capture: Arc<Mutex<Option<PromptPreflightCapture>>>,
    pending_approval_ids: Arc<Mutex<HashSet<String>>>,
    last_activity_at: Arc<Mutex<String>>,
    workspace_path: String,
) {
    let mut persistence_failed = false;
    let mut approval_stream_complete = true;
    let mut compaction_turn_active = false;
    let mut counted_run_id: Option<String> = None;
    let mut active_tool_calls = 0_i64;
    let mut reader = lines.into_inner();
    while let Ok(Some(line)) = read_provider_line(&mut reader, MAX_PROVIDER_EVENT_BYTES).await {
        *last_activity_at.lock().await = chrono::Utc::now().to_rfc3339();
        let message = match parse_approval_stream_line(line, &mut approval_stream_complete) {
            Ok(message) => message,
            Err((error, line)) => {
                emit_message(
                    &app,
                    &session_id,
                    &project_id,
                    json!({
                        "method": "runtime/malformedEvent",
                        "params": {
                            "message": format!("Codex emitted malformed event data: {error}"),
                            "preview": line.chars().take(400).collect::<String>()
                        }
                    }),
                );
                continue;
            }
        };

        let response_id = message.get("id").and_then(Value::as_u64);
        if route_pending_response(&message, &pending_responses).await {
            continue;
        }
        let expected_compression_response = *compression_request_id.lock().await;
        if response_id.is_some() && response_id == expected_compression_response {
            if let Some(error) = message.get("error") {
                let reason = provider_error_message(error, "Codex could not compact the context.");
                if let Some(compression_id) = finish_compression_tracking(
                    &active_compression_id,
                    &compression_request_id,
                    &compression_in_progress,
                )
                .await
                {
                    retire_durable_operation(
                        &foreground_operation,
                        ForegroundOperationKind::Compression,
                        &compression_id,
                    );
                    let state = app.state::<AppState>();
                    let _ = state.db.mark_compression_failed(&compression_id, &reason);
                    emit_compression_failure(
                        &app,
                        &session_id,
                        &project_id,
                        &compression_id,
                        &reason,
                    );
                }
                continue;
            }
            *compression_request_id.lock().await = None;
        }

        if compression_in_progress.load(Ordering::Acquire)
            && message.get("method").and_then(Value::as_str) == Some("error")
        {
            let reason = provider_error_message(
                message
                    .get("params")
                    .and_then(|params| params.get("error"))
                    .unwrap_or(&message),
                "Codex could not compact the context.",
            );
            if let Some(compression_id) = finish_compression_tracking(
                &active_compression_id,
                &compression_request_id,
                &compression_in_progress,
            )
            .await
            {
                retire_durable_operation(
                    &foreground_operation,
                    ForegroundOperationKind::Compression,
                    &compression_id,
                );
                let state = app.state::<AppState>();
                let _ = state.db.mark_compression_failed(&compression_id, &reason);
                emit_compression_failure(&app, &session_id, &project_id, &compression_id, &reason);
            }
            continue;
        }

        let method = message.get("method").and_then(Value::as_str);
        let message_thread_id = message.pointer("/params/threadId").and_then(Value::as_str);
        if routing_thread_id.as_deref() == message_thread_id {
            let routing_turn_id = message
                .pointer("/params/turn/id")
                .or_else(|| message.pointer("/params/turnId"))
                .and_then(Value::as_str);
            if method == Some("turn/started")
                && let Some(turn_id) = routing_turn_id
                && let Some(capture) = preflight_capture.lock().await.as_mut()
                && capture.turn_id.is_none()
            {
                capture.turn_id = Some(turn_id.to_string());
            }
            if method == Some("item/completed")
                && message.pointer("/params/item/type").and_then(Value::as_str)
                    == Some("agentMessage")
                && let Some(text) = message.pointer("/params/item/text").and_then(Value::as_str)
                && let Some(capture) = preflight_capture.lock().await.as_mut()
                && routing_turn_id
                    .map(|turn_id| capture.turn_id.as_deref() == Some(turn_id))
                    .unwrap_or(true)
            {
                capture.text = text.to_string();
            }
            if method == Some("turn/completed") {
                let matches_capture = {
                    let capture = preflight_capture.lock().await;
                    capture.as_ref().is_some_and(|capture| {
                        routing_turn_id
                            .map(|turn_id| capture.turn_id.as_deref() == Some(turn_id))
                            .unwrap_or(false)
                    })
                };
                if matches_capture
                    && let Some(mut capture) = preflight_capture.lock().await.take()
                    && let Some(sender) = capture.sender.take()
                {
                    let status = message
                        .pointer("/params/turn/status")
                        .and_then(Value::as_str)
                        .unwrap_or("failed");
                    let result = if !persistence_failed
                        && status == "completed"
                        && !capture.text.trim().is_empty()
                    {
                        Ok(capture.text)
                    } else {
                        Err("Fast prompt analysis did not complete.".to_string())
                    };
                    let _ = sender.send(result);
                }
            }
            continue;
        }
        if method == Some("item/completed")
            && message.pointer("/params/item/type").and_then(Value::as_str) == Some("agentMessage")
            && let Some(text) = message.pointer("/params/item/text").and_then(Value::as_str)
            && let Some(capture) = structured_capture.lock().await.as_mut()
        {
            capture.text = text.to_string();
        }
        if method == Some("turn/started") && compression_in_progress.load(Ordering::Acquire) {
            if let Some(turn_id) = message.pointer("/params/turn/id").and_then(Value::as_str) {
                bind_current_compression_turn(&foreground_operation, turn_id);
            }
            compaction_turn_active = true;
            continue;
        }
        let compaction_completion_matches = method == Some("turn/completed")
            && compaction_turn_active
            && message
                .pointer("/params/turn/id")
                .and_then(Value::as_str)
                .is_some_and(|turn_id| {
                    bind_current_compression_turn(&foreground_operation, turn_id)
                });
        if compaction_completion_matches {
            compaction_turn_active = false;
            if let Some(compression_id) = finish_compression_tracking(
                &active_compression_id,
                &compression_request_id,
                &compression_in_progress,
            )
            .await
            {
                retire_durable_operation(
                    &foreground_operation,
                    ForegroundOperationKind::Compression,
                    &compression_id,
                );
                let state = app.state::<AppState>();
                let status = message
                    .pointer("/params/turn/status")
                    .and_then(Value::as_str)
                    .unwrap_or("completed");
                if status == "completed" {
                    if let Err(error) = state.db.mark_compression_completed(&compression_id) {
                        emit_compression_failure(
                            &app,
                            &session_id,
                            &project_id,
                            &compression_id,
                            &crate::provider_lifecycle::diagnostic(&error),
                        );
                        continue;
                    }
                    emit_compression_lifecycle(
                        &app,
                        &session_id,
                        &project_id,
                        "compression/completed",
                        &compression_id,
                        None,
                    );
                    spawn_session_usage_refresh(
                        app.clone(),
                        session_id.clone(),
                        thread_id.clone(),
                        routing_thread_id.clone(),
                        stdin.clone(),
                        next_request_id.clone(),
                        pending_responses.clone(),
                    );
                } else {
                    let reason = message
                        .pointer("/params/turn/error/message")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            format!("Codex ended context compaction with status {status}.")
                        });
                    let _ = state.db.mark_compression_failed(&compression_id, &reason);
                    emit_compression_failure(
                        &app,
                        &session_id,
                        &project_id,
                        &compression_id,
                        &reason,
                    );
                }
            }
            continue;
        }
        if method == Some("turn/completed") && compaction_turn_active {
            emit_message(
                &app,
                &session_id,
                &project_id,
                json!({
                    "method": "runtime/warning",
                    "params": { "message": "Codex emitted an unmatched compaction completion; CNERD ignored it." }
                }),
            );
            continue;
        }

        if let Some(lifecycle) = context_compaction_lifecycle(&message) {
            let compression_id = active_compression_id.lock().await.clone();
            if let Some(compression_id) = compression_id {
                let state = app.state::<AppState>();
                match lifecycle {
                    CompressionLifecycle::Started { item_id } => {
                        let _ = state
                            .db
                            .mark_compression_started(&compression_id, item_id.as_deref());
                        emit_compression_lifecycle(
                            &app,
                            &session_id,
                            &project_id,
                            "compression/started",
                            &compression_id,
                            item_id.as_deref(),
                        );
                    }
                    CompressionLifecycle::Completed { item_id } => {
                        finish_compression_tracking(
                            &active_compression_id,
                            &compression_request_id,
                            &compression_in_progress,
                        )
                        .await;
                        retire_durable_operation(
                            &foreground_operation,
                            ForegroundOperationKind::Compression,
                            &compression_id,
                        );
                        if let Err(error) = state.db.mark_compression_completed(&compression_id) {
                            emit_compression_failure(
                                &app,
                                &session_id,
                                &project_id,
                                &compression_id,
                                &crate::provider_lifecycle::diagnostic(&error),
                            );
                            continue;
                        }
                        emit_compression_lifecycle(
                            &app,
                            &session_id,
                            &project_id,
                            "compression/completed",
                            &compression_id,
                            item_id.as_deref(),
                        );
                        spawn_session_usage_refresh(
                            app.clone(),
                            session_id.clone(),
                            thread_id.clone(),
                            routing_thread_id.clone(),
                            stdin.clone(),
                            next_request_id.clone(),
                            pending_responses.clone(),
                        );
                    }
                }
            }
            continue;
        }

        let state = app.state::<AppState>();
        // After a failed record, nothing more is shown as if it were saved.
        let emit_allowed = !persistence_failed;
        let lifecycle = apply_root_lifecycle_message(
            &state.db,
            &thread_id,
            &message,
            &active_turn_id,
            &active_run_id,
            &foreground_operation,
            &pending_approval_ids,
            |run_id, sequence| {
                if emit_allowed {
                    emit_sequenced_message(
                        &app,
                        &session_id,
                        &project_id,
                        run_id,
                        sequence,
                        &message,
                    );
                }
            },
        )
        .await;
        if let Some(error) = lifecycle.persistence_error.as_deref() {
            persistence_failed = true;
            emit_message(
                &app,
                &session_id,
                &project_id,
                json!({"method":"runtime/warning", "params":{"message":format!("History could not be saved; success is unverified. Close this session and check storage. {}", crate::provider_lifecycle::diagnostic(error))}}),
            );
        }
        if lifecycle.ignored_completion {
            emit_message(
                &app,
                &session_id,
                &project_id,
                json!({
                    "method": "runtime/warning",
                    "params": {
                        "message": "Codex emitted a completion that did not match the active root turn; CNERD ignored it."
                    }
                }),
            );
            continue;
        }
        let run_id = lifecycle.run_id;
        let approval_is_actionable = lifecycle.approval_is_actionable;
        let matched_operation_token = lifecycle.matched_operation_token;
        let turn_completed = lifecycle.turn_completed;
        let is_approval_request = matches!(
            method,
            Some("item/commandExecution/requestApproval" | "item/fileChange/requestApproval")
        );

        if counted_run_id != run_id {
            counted_run_id = run_id.clone();
            active_tool_calls = 0;
        }
        if let Some(run_id) = run_id.as_deref() {
            if method == Some("model/rerouted")
                && let Some(to_model) = message.pointer("/params/toModel").and_then(Value::as_str)
            {
                let reason = message.pointer("/params/reason").and_then(Value::as_str);
                if let Ok(decision) = state.db.update_routing_reroute(run_id, to_model, reason) {
                    emit_message(
                        &app,
                        &session_id,
                        &project_id,
                        json!({
                            "method": "routing.updated",
                            "params": { "runId": run_id, "decision": decision }
                        }),
                    );
                }
            }
            if method == Some("thread/tokenUsage/updated") {
                emit_efficiency_update(&app, &session_id, run_id);
            }
            if telemetry::starts_tool(&message) {
                active_tool_calls += 1;
                if active_tool_calls >= tool_call_limit
                    && let Some(turn_id) = active_turn_id.lock().await.clone()
                    && !budget_interrupt_sent.swap(true, Ordering::AcqRel)
                {
                    let reason = format!(
                        "{profile_name} reached its {tool_call_limit}-tool run limit. CNERD interrupted the run."
                    );
                    emit_budget_warning(&app, &session_id, &project_id, run_id, &reason);
                    let request_id = next_request_id.fetch_add(1, Ordering::AcqRel);
                    let _ = send_json(
                        &mut *stdin.lock().await,
                        &json!({
                            "method": "turn/interrupt",
                            "id": request_id,
                            "params": { "threadId": thread_id, "turnId": turn_id }
                        }),
                    )
                    .await;
                    if let Some(connection) = state.runtime.connection(&session_id).await {
                        escalate_unconfirmed_interrupt(connection, run_id.to_string());
                    }
                }
            }
        }
        if approval_is_actionable && persistence_failed {
            if let Some(request_id) = message.get("id") {
                pending_approval_ids
                    .lock()
                    .await
                    .remove(&provider_request_key(request_id));
                let response = approval_provider_response(request_id, ApprovalDecision::Decline);
                let delivery = send_json(&mut *stdin.lock().await, &response).await;
                let warning = match delivery {
                    Ok(()) => "CNERD declined an approval because its request could not be shown from saved history.".to_string(),
                    Err(error) => format!(
                        "CNERD could not deliver the decline for an unsaved approval. Close this session. {}",
                        crate::provider_lifecycle::diagnostic(&error)
                    ),
                };
                emit_message(
                    &app,
                    &session_id,
                    &project_id,
                    json!({
                        "method": "runtime/warning", "params": { "message": warning }
                    }),
                );
            }
        } else if is_approval_request && !approval_is_actionable {
            emit_message(
                &app,
                &session_id,
                &project_id,
                json!({
                    "method": "runtime/warning",
                    "params": {
                        "message": "Codex sent an approval request after the run ended, so CNERD ignored it."
                    }
                }),
            );
        } else if !persistence_failed {
            // Resolve inline: only this reader can persist a newer provider item
            // or request, and Codex waits for this one-shot decision before applying it.
            resolve_native_auto_safe_approval(
                &app,
                &session_id,
                run_id.as_deref(),
                &message,
                &workspace_path,
                approval_stream_complete,
            )
            .await;
        }
        if turn_completed {
            if let Some(completed_run_id) = run_id.clone() {
                let baseline = provider_usage_baselines
                    .lock()
                    .await
                    .remove(&completed_run_id);
                if let Some(baseline) = baseline {
                    tokio::spawn(finalize_provider_usage(
                        app.clone(),
                        session_id.clone(),
                        completed_run_id,
                        thread_id.clone(),
                        routing_thread_id.clone(),
                        stdin.clone(),
                        next_request_id.clone(),
                        pending_responses.clone(),
                        baseline,
                    ));
                } else {
                    emit_efficiency_update(&app, &session_id, &completed_run_id);
                }
            }
            if let Some(mut capture) = structured_capture.lock().await.take()
                && capture.run_id == run_id.unwrap_or_default()
                && let Some(sender) = capture.sender.take()
            {
                let status = message
                    .pointer("/params/turn/status")
                    .and_then(Value::as_str)
                    .unwrap_or("failed");
                let result = if !persistence_failed
                    && status == "completed"
                    && !capture.text.trim().is_empty()
                {
                    Ok(capture.text)
                } else {
                    Err(message
                        .pointer("/params/turn/error/message")
                        .and_then(Value::as_str)
                        .unwrap_or("Codex did not return a structured proposal.")
                        .to_string())
                };
                let _ = sender.send(result);
            }
            finish_root_lifecycle(
                matched_operation_token,
                &foreground_operation,
                &active_turn_id,
                &active_run_id,
                &run_in_progress,
                &pending_approval_ids,
            )
            .await;
        }
    }

    run_in_progress.store(false, Ordering::Release);
    if let Some(mut capture) = structured_capture.lock().await.take()
        && let Some(sender) = capture.sender.take()
    {
        let _ = sender.send(Err(
            "Codex App Server exited before completing the proposal.".to_string(),
        ));
    }
    compression_in_progress.store(false, Ordering::Release);
    pending_approval_ids.lock().await.clear();
    let active_operation_token = {
        foreground_operation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .current
            .as_ref()
            .map(|operation| operation.token)
    };
    if let Some(token) = active_operation_token {
        foreground_operation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retire(token);
    }
    let state = app.state::<AppState>();
    state.runtime.remove(&session_id).await;
    if intentional_shutdown.load(Ordering::Acquire) {
        let _ = state.db.mark_runtime_closed(&session_id);
        return;
    }
    let reason = forced_stop_reason
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
        .unwrap_or_else(|| "Codex App Server exited before the session was closed.".to_string());
    let reason = reason.as_str();
    if let Some(compression_id) = active_compression_id.lock().await.clone() {
        emit_compression_failure(&app, &session_id, &project_id, &compression_id, reason);
    }
    let _ = state.db.mark_runtime_terminated(&session_id, reason);
    emit_message(
        &app,
        &session_id,
        &project_id,
        json!({
            "method": "runtime/terminated",
            "params": { "sessionId": session_id, "message": reason }
        }),
    );
}

async fn enforce_compression_timeout(
    app: &AppHandle,
    session_id: &str,
    compression_id: &str,
    operation_token: u64,
) {
    let state = app.state::<AppState>();
    let Some(connection) = state.runtime.connection(session_id).await else {
        return;
    };
    let still_active = {
        let mut owner = connection
            .foreground_operation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(operation) = owner.current_for_mut(operation_token) else {
            return;
        };
        if operation.kind != ForegroundOperationKind::Compression
            || operation.durable_id.as_deref() != Some(compression_id)
        {
            false
        } else {
            operation.stopping = true;
            true
        }
    };
    if !still_active {
        return;
    }
    let reason = "Context compaction did not finish within five minutes. CNERD stopped the session to prevent overlapping work.";
    let _ = state.db.mark_compression_failed(compression_id, reason);
    emit_compression_failure(
        app,
        &connection.session_id,
        &connection.project_id,
        compression_id,
        reason,
    );
    terminate_uncertain_start(app, &state, &connection, operation_token, reason).await;
}

async fn enforce_run_timeout(
    app: &AppHandle,
    session_id: &str,
    run_id: &str,
    profile_name: &str,
    run_seconds: i64,
) {
    let state = app.state::<AppState>();
    let Some(connection) = state.runtime.connection(session_id).await else {
        return;
    };
    if connection.active_run_id.lock().await.as_deref() != Some(run_id)
        || !connection.run_in_progress.load(Ordering::Acquire)
        || connection
            .budget_interrupt_sent
            .swap(true, Ordering::AcqRel)
    {
        return;
    }
    let Some(turn_id) = connection.active_turn_id.lock().await.clone() else {
        connection
            .budget_interrupt_sent
            .store(false, Ordering::Release);
        return;
    };
    let reason = format!(
        "{profile_name} reached its {}-minute run limit. CNERD interrupted the run.",
        run_seconds / 60
    );
    emit_budget_warning(
        app,
        &connection.session_id,
        &connection.project_id,
        run_id,
        &reason,
    );
    let request_id = connection.next_request_id.fetch_add(1, Ordering::AcqRel);
    let _ = send_json(
        &mut *connection.stdin.lock().await,
        &json!({
            "method": "turn/interrupt",
            "id": request_id,
            "params": { "threadId": connection.thread_id, "turnId": turn_id }
        }),
    )
    .await;
    escalate_unconfirmed_interrupt(connection, run_id.to_string());
}

fn emit_budget_warning(
    app: &AppHandle,
    session_id: &str,
    project_id: &str,
    run_id: &str,
    reason: &str,
) {
    let warning = json!({
        "method": "runtime/warning",
        "params": { "runId": run_id, "message": reason }
    });
    let state = app.state::<AppState>();
    let recorded = state
        .db
        .record_runtime_message_then(run_id, &warning, |sequence| {
            emit_sequenced_message(
                app,
                session_id,
                project_id,
                Some(run_id),
                Some(sequence),
                &warning,
            )
        });
    if recorded.is_err() {
        emit_message(app, session_id, project_id, warning);
    }
}

async fn clear_compression(connection: &RuntimeConnection) {
    if let Some(compression_id) = finish_compression_tracking(
        &connection.active_compression_id,
        &connection.compression_request_id,
        &connection.compression_in_progress,
    )
    .await
    {
        retire_durable_operation(
            &connection.foreground_operation,
            ForegroundOperationKind::Compression,
            &compression_id,
        );
    }
}

async fn finish_compression_tracking(
    active_compression_id: &Arc<Mutex<Option<String>>>,
    compression_request_id: &Arc<Mutex<Option<u64>>>,
    compression_in_progress: &Arc<AtomicBool>,
) -> Option<String> {
    let compression_id = active_compression_id.lock().await.take();
    *compression_request_id.lock().await = None;
    compression_in_progress.store(false, Ordering::Release);
    compression_id
}

#[derive(Debug, PartialEq, Eq)]
enum CompressionLifecycle {
    Started { item_id: Option<String> },
    Completed { item_id: Option<String> },
}

fn context_compaction_lifecycle(message: &Value) -> Option<CompressionLifecycle> {
    let method = message.get("method").and_then(Value::as_str)?;
    if method == "thread/compacted" {
        return Some(CompressionLifecycle::Completed {
            item_id: message
                .pointer("/params/turnId")
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    if !matches!(method, "item/started" | "item/completed") {
        return None;
    }
    let item = message.pointer("/params/item")?;
    if item.get("type").and_then(Value::as_str) != Some("contextCompaction") {
        return None;
    }
    if method == "item/started" {
        return Some(CompressionLifecycle::Started {
            item_id: item.get("id").and_then(Value::as_str).map(str::to_string),
        });
    }
    Some(CompressionLifecycle::Completed {
        item_id: item.get("id").and_then(Value::as_str).map(str::to_string),
    })
}

fn provider_error_message(error: &Value, fallback: &str) -> String {
    error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or(fallback)
        .to_string()
}

fn emit_compression_failure(
    app: &AppHandle,
    session_id: &str,
    project_id: &str,
    compression_id: &str,
    message: &str,
) {
    emit_message(
        app,
        session_id,
        project_id,
        json!({
            "method": "compression/failed",
            "params": { "compressionId": compression_id, "message": message }
        }),
    );
}

fn emit_compression_lifecycle(
    app: &AppHandle,
    session_id: &str,
    project_id: &str,
    method: &str,
    compression_id: &str,
    item_id: Option<&str>,
) {
    emit_message(
        app,
        session_id,
        project_id,
        json!({
            "method": method,
            "params": {
                "compressionId": compression_id,
                "itemId": item_id.unwrap_or("context-compaction")
            }
        }),
    );
}

fn emit_efficiency_update(app: &AppHandle, session_id: &str, run_id: &str) {
    let state = app.state::<AppState>();
    let Ok(project) = state.db.project_for_session(session_id) else {
        return;
    };
    let Ok(receipts) = state
        .db
        .get_efficiency_receipts(&project.id, session_id, Some(run_id))
    else {
        return;
    };
    emit_message(
        app,
        session_id,
        &project.id,
        json!({
            "method": "efficiency.updated",
            "params": { "runId": run_id, "receipts": receipts }
        }),
    );
}

async fn forward_stderr(
    stderr: tokio::process::ChildStderr,
    app: AppHandle,
    session_id: String,
    project_id: String,
) {
    let mut reader = BufReader::new(stderr);
    // Keep draining on bad bytes; an undrained pipe would block the provider.
    while let Ok(Some(line)) = read_provider_line(&mut reader, MAX_PROVIDER_STDERR_LINE_BYTES).await
    {
        let line = match line {
            ProviderLine::Complete(line) | ProviderLine::Oversized(line) => line,
        };
        if !line.trim().is_empty() {
            emit_message(
                &app,
                &session_id,
                &project_id,
                json!({
                    "method": "runtime/stderr",
                    "params": { "message": line }
                }),
            );
        }
    }
}

const MAX_PROVIDER_EVENT_BYTES: usize = 16 * 1024 * 1024;
const MAX_PROVIDER_STDERR_LINE_BYTES: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum ProviderLine {
    Complete(String),
    /// The line exceeded the cap; only a lossy prefix is kept and the rest discarded.
    Oversized(String),
}

/// Reads one newline-terminated line without unbounded buffering. Invalid UTF-8 is
/// replaced rather than treated as end of stream. `Ok(None)` means EOF; `Err` is a
/// real I/O failure on the pipe.
async fn read_provider_line<R: tokio::io::AsyncBufRead + Unpin>(
    reader: &mut R,
    limit: usize,
) -> std::io::Result<Option<ProviderLine>> {
    let mut line = Vec::new();
    let mut oversized = false;
    let mut read_any = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            break;
        }
        read_any = true;
        let (count, ended) = match available.iter().position(|byte| *byte == b'\n') {
            Some(index) => (index + 1, true),
            None => (available.len(), false),
        };
        let content = &available[..if ended { count - 1 } else { count }];
        let room = limit.saturating_sub(line.len());
        if content.len() > room {
            oversized = true;
        }
        line.extend_from_slice(&content[..content.len().min(room)]);
        reader.consume(count);
        if ended {
            break;
        }
    }
    if !read_any {
        return Ok(None);
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    let text = String::from_utf8_lossy(&line).into_owned();
    Ok(Some(if oversized {
        ProviderLine::Oversized(text.chars().take(400).collect())
    } else {
        ProviderLine::Complete(text)
    }))
}

fn bind_operation_turn(
    owner: &Arc<StdMutex<ForegroundOperationState>>,
    token: u64,
    turn_id: &str,
) -> bool {
    let mut state = owner
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if state.retired.contains(&token) {
        return state
            .retired_turn_ids
            .iter()
            .any(|retired| retired == turn_id);
    }
    if state
        .retired_turn_ids
        .iter()
        .any(|retired| retired == turn_id)
    {
        return false;
    }
    let Some(operation) = state.current_for_mut(token) else {
        return false;
    };
    match operation.turn_id.as_deref() {
        Some(existing) => existing == turn_id,
        None => {
            operation.turn_id = Some(turn_id.to_string());
            true
        }
    }
}

fn bind_current_root_turn(
    owner: &Arc<StdMutex<ForegroundOperationState>>,
    turn_id: &str,
) -> Option<(u64, Option<String>)> {
    let mut state = owner
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if state
        .retired_turn_ids
        .iter()
        .any(|retired| retired == turn_id)
    {
        return None;
    }
    let operation = state.current.as_mut()?;
    if !matches!(
        operation.kind,
        ForegroundOperationKind::Task | ForegroundOperationKind::StructuredProposal
    ) || operation.stopping
    {
        return None;
    }
    if operation
        .turn_id
        .as_deref()
        .is_some_and(|existing| existing != turn_id)
    {
        return None;
    }
    operation.turn_id = Some(turn_id.to_string());
    Some((operation.token, operation.durable_id.clone()))
}

fn bind_current_compression_turn(
    owner: &Arc<StdMutex<ForegroundOperationState>>,
    turn_id: &str,
) -> bool {
    let token = {
        owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .current
            .as_ref()
            .filter(|operation| operation.kind == ForegroundOperationKind::Compression)
            .map(|operation| operation.token)
    };
    token.is_some_and(|token| bind_operation_turn(owner, token, turn_id))
}

fn provider_request_key(value: &Value) -> String {
    format!("json:{value}")
}

fn retire_durable_operation(
    owner: &Arc<StdMutex<ForegroundOperationState>>,
    kind: ForegroundOperationKind,
    durable_id: &str,
) -> bool {
    let mut state = owner
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let token = state.current.as_ref().and_then(|operation| {
        (operation.kind == kind && operation.durable_id.as_deref() == Some(durable_id))
            .then_some(operation.token)
    });
    token.is_some_and(|token| state.retire(token))
}

async fn send_turn_start_and_wait(
    connection: &RuntimeConnection,
    message: &Value,
    request_id: u64,
    operation_token: u64,
) -> Result<(), String> {
    let (sender, receiver) = oneshot::channel();
    connection
        .pending_responses
        .lock()
        .await
        .insert(request_id, sender);
    if let Err(error) = send_json(&mut *connection.stdin.lock().await, message).await {
        connection
            .pending_responses
            .lock()
            .await
            .remove(&request_id);
        return Err(format!(
            "Task delivery could not be confirmed: {error}. The session will be stopped before retry is available."
        ));
    }

    let response = match timeout(START_ACK_TIMEOUT, receiver).await {
        Ok(Ok(response)) => response,
        Ok(Err(_)) => {
            return Err(
                "Task delivery could not be confirmed because the response channel closed. The session will be stopped before retry is available."
                    .to_string(),
            );
        }
        Err(_) => {
            connection
                .pending_responses
                .lock()
                .await
                .remove(&request_id);
            let accepted = connection
                .foreground_operation
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .accepted_or_retired(operation_token);
            if accepted {
                return Ok(());
            }
            return Err(
                "Task delivery could not be confirmed within 30 seconds. The session will be stopped before retry is available; review the workspace because the earlier attempt may have made changes."
                    .to_string(),
            );
        }
    };

    if let Some(error) = response.get("error") {
        let accepted = connection
            .foreground_operation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .accepted_or_retired(operation_token);
        if accepted {
            return Ok(());
        }
        return Err(provider_error_message(
            error,
            "Codex rejected the task before it started.",
        ));
    }
    let turn_id = response
        .pointer("/result/turn/id")
        .and_then(Value::as_str)
        .ok_or_else(|| "Codex acknowledged the task without a turn identifier.".to_string())?;
    if !bind_operation_turn(&connection.foreground_operation, operation_token, turn_id) {
        return Err("Codex returned a turn identifier for an obsolete task request.".to_string());
    }
    *connection.active_turn_id.lock().await = Some(turn_id.to_string());
    Ok(())
}

async fn terminate_uncertain_start(
    app: &AppHandle,
    state: &State<'_, AppState>,
    connection: &RuntimeConnection,
    operation_token: u64,
    reason: &str,
) {
    let termination_confirmed = {
        let mut child = connection.child.lock().await;
        let _ = crate::provider_executables::kill_tree(&mut child);
        await_termination_confirmation(
            async { child.wait().await.map(|_| ()) },
            INTERRUPT_CONFIRMATION_TIMEOUT,
        )
        .await
    };
    if !termination_confirmed {
        emit_message(
            app,
            &connection.session_id,
            &connection.project_id,
            json!({
                "method": "runtime/terminationPending",
                "params": {
                    "sessionId": connection.session_id,
                    "message": "The provider process has not confirmed termination. This session remains unavailable for retry."
                }
            }),
        );
        return;
    }
    connection
        .foreground_operation
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .retire(operation_token);
    state.runtime.remove(&connection.session_id).await;
    let _ = state
        .db
        .mark_runtime_terminated(&connection.session_id, reason);
    emit_message(
        app,
        &connection.session_id,
        &connection.project_id,
        json!({
            "method": "runtime/terminated",
            "params": { "sessionId": connection.session_id, "message": reason }
        }),
    );
}

async fn await_termination_confirmation<F, E>(confirmation: F, ceiling: Duration) -> bool
where
    F: std::future::Future<Output = Result<(), E>>,
{
    matches!(timeout(ceiling, confirmation).await, Ok(Ok(())))
}

pub(crate) async fn send_json(
    stdin: &mut tokio::process::ChildStdin,
    message: &Value,
) -> Result<(), String> {
    let mut encoded = serde_json::to_vec(message)
        .map_err(|error| format!("Could not encode the Codex request: {error}"))?;
    encoded.push(b'\n');
    stdin
        .write_all(&encoded)
        .await
        .map_err(|error| format!("Could not send the request to Codex: {error}"))?;
    stdin
        .flush()
        .await
        .map_err(|error| format!("Could not flush the Codex request: {error}"))
}

/// Emits an event that is not persisted (`sequence: null`).
fn emit_message(app: &AppHandle, session_id: &str, project_id: &str, message: Value) {
    emit_sequenced_message(app, session_id, project_id, None, None, &message);
}

/// Emits an event with its run and persisted sequence; call it only from the
/// `emit` callback of `Database::record_runtime_message_then` so the UI receives
/// persisted events in sequence order.
fn emit_sequenced_message(
    app: &AppHandle,
    session_id: &str,
    project_id: &str,
    run_id: Option<&str>,
    sequence: Option<i64>,
    message: &Value,
) {
    let _ = app.emit(
        CODEX_EVENT,
        crate::core::runtime_event_envelope(
            session_id,
            project_id,
            crate::providers::CODEX_PROVIDER_ID,
            run_id,
            sequence,
            message,
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn profile_switch_excludes_pending_launches_and_prevents_new_ones() {
        let runtime = RuntimeManager::new(2);
        runtime.reserve_launch("project", None).await.unwrap();
        assert!(runtime.prepare_profile_switch().await.is_err());
        assert!(!runtime.is_profile_switching());
        runtime.release_launch("project").await;
        runtime.prepare_profile_switch().await.unwrap();
        assert!(runtime.reserve_launch("project", None).await.is_err());
        runtime.cancel_profile_switch();
        runtime.reserve_launch("project", None).await.unwrap();
        runtime.release_launch("project").await;
        runtime
            .activate_external("project".into(), "session".into(), "fixture".into())
            .await;
        assert!(runtime.prepare_profile_switch().await.is_err());
    }

    #[tokio::test]
    async fn workspace_mode_change_rejects_starting_and_live_providers() {
        let runtime = RuntimeManager::new(2);
        runtime.reserve_launch("project", None).await.unwrap();
        assert!(runtime.while_idle(|| Ok(())).await.is_err());
        runtime.release_launch("project").await;
        assert_eq!(
            runtime.while_idle(|| Ok("manager")).await.unwrap(),
            "manager"
        );
        runtime
            .activate_external("project".into(), "session".into(), "fixture".into())
            .await;
        assert!(runtime.while_idle(|| Ok(())).await.is_err());
    }

    #[tokio::test]
    async fn cancellation_is_reserved_before_work_and_stale_cleanup_cannot_clear_new_run() {
        let runtime = RuntimeManager::new(2);
        runtime
            .activate_external("project".into(), "session".into(), "fixture".into())
            .await;
        let mut first = runtime
            .reserve_external_run("session", "run-1")
            .await
            .unwrap();
        runtime.cancel_external("session").await.unwrap();
        assert_eq!(first.try_recv(), Ok(()));
        assert!(
            runtime
                .reserve_external_run("session", "run-2")
                .await
                .is_err()
        );
        runtime
            .finish_external_run("session", "run-1", "ready")
            .await
            .unwrap();
        let mut second = runtime
            .reserve_external_run("session", "run-2")
            .await
            .unwrap();
        runtime
            .finish_external_run("session", "run-1", "ready")
            .await
            .unwrap();
        runtime.cancel_external("session").await.unwrap();
        assert_eq!(second.try_recv(), Ok(()));
        runtime
            .finish_external_run("session", "run-2", "ready")
            .await
            .unwrap();
    }

    struct LifecycleFixture {
        root: PathBuf,
        database: Database,
        session: AgentSession,
    }

    #[tokio::test]
    async fn codex_completion_reports_failed_history_write_and_restart_recovers_run() {
        let fixture = lifecycle_fixture();
        let dispatch = create_fixture_run(&fixture, "fault-injected completion");
        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let reservation =
            OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Task).unwrap();
        reservation.bind_durable_id(&dispatch.run.id);
        let turn = Arc::new(Mutex::new(None));
        let run = Arc::new(Mutex::new(Some(dispatch.run.id.clone())));
        let approvals = Arc::new(Mutex::new(HashSet::new()));
        let connection = rusqlite::Connection::open(fixture.root.join("runtime.sqlite3")).unwrap();
        connection.execute_batch("CREATE TRIGGER injected_history_failure BEFORE INSERT ON agent_events BEGIN SELECT RAISE(ABORT, 'injected storage failure'); END;").unwrap();
        let message = json!({"method":"turn/completed","params":{"threadId":fixture.session.provider_session_ref,"turn":{"id":"turn-fault","status":"completed"}}});
        let transition = apply_root_lifecycle_message(
            &fixture.database,
            &fixture.session.provider_session_ref,
            &message,
            &turn,
            &run,
            &owner,
            &approvals,
            |_, _| {},
        )
        .await;
        assert!(transition.persistence_error.is_some());
        assert_eq!(
            fixture
                .database
                .get_task_run(&dispatch.run.id)
                .unwrap()
                .state,
            "running"
        );
        connection
            .execute_batch("DROP TRIGGER injected_history_failure;")
            .unwrap();
        drop(connection);
        fixture.database.recover_abandoned_runtimes().unwrap();
        assert_ne!(
            fixture
                .database
                .get_task_run(&dispatch.run.id)
                .unwrap()
                .state,
            "completed"
        );
    }

    struct ScriptedJsonLines {
        outbound: Vec<Value>,
        inbound: VecDeque<String>,
        held_responses: HashMap<u64, Value>,
        eof: bool,
        interrupt_confirmed: bool,
    }

    impl ScriptedJsonLines {
        fn new() -> Self {
            Self {
                outbound: Vec::new(),
                inbound: VecDeque::new(),
                held_responses: HashMap::new(),
                eof: false,
                interrupt_confirmed: true,
            }
        }

        fn record_outbound(&mut self, message: Value) {
            self.outbound.push(message);
        }

        fn emit(&mut self, message: Value) {
            self.inbound
                .push_back(serde_json::to_string(&message).expect("encode scripted line"));
        }

        fn hold_response(&mut self, request_id: u64, response: Value) {
            self.held_responses.insert(request_id, response);
        }

        fn release_response(&mut self, request_id: u64) -> Value {
            self.held_responses
                .remove(&request_id)
                .expect("held scripted response")
        }

        fn reject(&mut self, request_id: u64, message: &str) {
            self.hold_response(
                request_id,
                json!({ "id": request_id, "error": { "message": message } }),
            );
        }

        fn emit_eof_without_interrupt_confirmation(&mut self) {
            self.eof = true;
            self.interrupt_confirmed = false;
        }

        fn confirm_interrupt(&mut self) {
            self.interrupt_confirmed = true;
        }

        async fn await_interrupt_confirmation(&self, ceiling: Duration) -> bool {
            if self.interrupt_confirmed {
                await_termination_confirmation(async { Ok::<(), ()>(()) }, ceiling).await
            } else {
                await_termination_confirmation(std::future::pending::<Result<(), ()>>(), ceiling)
                    .await
            }
        }

        fn next(&mut self) -> Option<Value> {
            self.inbound
                .pop_front()
                .map(|line| serde_json::from_str(&line).expect("parse scripted line"))
        }
    }

    fn lifecycle_fixture() -> LifecycleFixture {
        let root =
            std::env::temp_dir().join(format!("cnerd-scripted-runtime-{}", uuid::Uuid::new_v4()));
        let workspace = root.join("workspace");
        std::fs::create_dir_all(&workspace).expect("create scripted runtime workspace");
        std::fs::write(workspace.join("README.md"), "# Scripted runtime fixture\n")
            .expect("write fixture file");
        let database = Database::open(&root.join("runtime.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&crate::workspace::WorkspaceStatus {
                name: "Scripted runtime fixture".to_string(),
                workspace_path: workspace.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create fixture project");
        let now = chrono::Utc::now().to_rfc3339();
        let profile = AgentProfile {
            id: format!("{}:scripted-builder", project.id),
            project_id: project.id.clone(),
            role: "builder".to_string(),
            kind: "builtin".to_string(),
            state: "active".to_string(),
            base_role: Some("builder".to_string()),
            name: "Scripted builder".to_string(),
            description: "Exercises the production runtime lifecycle with scripted JSON lines."
                .to_string(),
            base_instructions: "Follow the scripted fixture.".to_string(),
            additional_instructions: String::new(),
            instructions: "Follow the scripted fixture.".to_string(),
            sandbox_mode: "read-only".to_string(),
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
                crate::providers::CODEX_PROVIDER_ID,
                "thread-scripted",
                &profile,
                &[],
            )
            .expect("create fixture session");
        LifecycleFixture {
            root,
            database,
            session,
        }
    }

    fn create_fixture_run(fixture: &LifecycleFixture, prompt: &str) -> TaskDispatch {
        fixture
            .database
            .create_run(
                &fixture.session.id,
                prompt,
                &[],
                &ContextSelection {
                    strategy: "scripted-runtime".to_string(),
                    index_revision: "fixture-1".to_string(),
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
                    manifest: "No context selected.".to_string(),
                },
                prompt,
                &[],
                false,
                WebResearchMode::Disabled,
            )
            .expect("create scripted run")
    }

    async fn apply_scripted_root_messages(
        fixture: &LifecycleFixture,
        script: &mut ScriptedJsonLines,
        run_id: &str,
    ) -> (
        Arc<StdMutex<ForegroundOperationState>>,
        Arc<AtomicBool>,
        Arc<Mutex<HashSet<String>>>,
    ) {
        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let operation = OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Task)
            .expect("reserve scripted task");
        operation.bind_durable_id(run_id);
        let active_turn_id = Arc::new(Mutex::new(None));
        let active_run_id = Arc::new(Mutex::new(Some(run_id.to_string())));
        let run_in_progress = Arc::new(AtomicBool::new(true));
        let pending_approval_ids = Arc::new(Mutex::new(HashSet::new()));
        while let Some(message) = script.next() {
            let transition = apply_root_lifecycle_message(
                &fixture.database,
                &fixture.session.provider_session_ref,
                &message,
                &active_turn_id,
                &active_run_id,
                &owner,
                &pending_approval_ids,
                |_, _| {},
            )
            .await;
            assert!(!transition.ignored_completion);
            if transition.turn_completed {
                finish_root_lifecycle(
                    transition.matched_operation_token,
                    &owner,
                    &active_turn_id,
                    &active_run_id,
                    &run_in_progress,
                    &pending_approval_ids,
                )
                .await;
            }
        }
        (owner, run_in_progress, pending_approval_ids)
    }

    #[tokio::test]
    async fn root_messages_are_emitted_with_the_sequence_they_were_recorded_with() {
        let fixture = lifecycle_fixture();
        let dispatch = create_fixture_run(&fixture, "Sequence the events");
        let run_id = dispatch.run.id.clone();
        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let active_turn_id = Arc::new(Mutex::new(None));
        let no_run = Arc::new(Mutex::new(None));
        let active_run_id = Arc::new(Mutex::new(Some(run_id.clone())));
        let pending_approval_ids = Arc::new(Mutex::new(HashSet::new()));
        let thread = fixture.session.provider_session_ref.clone();
        let mut emitted = Vec::<(Option<String>, Option<i64>, Value)>::new();

        // Outside a run nothing is persisted, so the event has no sequence.
        let idle = json!({"method":"thread/status","params":{"threadId":thread}});
        apply_root_lifecycle_message(
            &fixture.database,
            &thread,
            &idle,
            &active_turn_id,
            &no_run,
            &owner,
            &pending_approval_ids,
            |run, sequence| emitted.push((run.map(str::to_string), sequence, idle.clone())),
        )
        .await;
        let messages = [
            json!({"method":"item/agentMessage/delta","params":{"threadId":thread,"itemId":"a","delta":"Hello"}}),
            json!({"method":"item/started","params":{"threadId":thread,"item":{"type":"commandExecution","id":"c1","command":"ls"}}}),
            json!({"method":"item/completed","params":{"threadId":thread,"item":{"type":"agentMessage","id":"a","text":"Hello"}}}),
        ];
        for message in &messages {
            apply_root_lifecycle_message(
                &fixture.database,
                &thread,
                message,
                &active_turn_id,
                &active_run_id,
                &owner,
                &pending_approval_ids,
                |run, sequence| emitted.push((run.map(str::to_string), sequence, message.clone())),
            )
            .await;
        }
        // An approval request for a run that is no longer running is recorded
        // but not emitted; the next event's sequence is still greater.
        fixture.database.mark_run_completed(&run_id).unwrap();
        let stale = json!({"id":9,"method":"item/commandExecution/requestApproval","params":{"threadId":thread,"command":"rm -rf build"}});
        let mut stale_emitted = false;
        apply_root_lifecycle_message(
            &fixture.database,
            &thread,
            &stale,
            &active_turn_id,
            &active_run_id,
            &owner,
            &pending_approval_ids,
            |_, _| stale_emitted = true,
        )
        .await;
        assert!(!stale_emitted);

        assert_eq!(emitted[0], (None, None, idle.clone()));
        let history = fixture.database.run_history(&run_id).unwrap();
        let persisted = history
            .events
            .iter()
            .map(|event| {
                (
                    Some(run_id.clone()),
                    Some(event.sequence),
                    event.payload.clone(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(emitted[1..], persisted[..3]);
        assert_eq!(persisted.len(), 4);
        assert_eq!(history.last_sequence, Some(4));
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn scripted_json_lines_accept_stream_complete_and_reload_saved_result() {
        let fixture = lifecycle_fixture();
        let dispatch = create_fixture_run(&fixture, "Reply READY");
        let mut script = ScriptedJsonLines::new();
        script.record_outbound(json!({
            "method": "turn/start",
            "id": 41,
            "params": { "threadId": fixture.session.provider_session_ref }
        }));
        script.hold_response(
            41,
            json!({ "id": 41, "result": { "turn": { "id": "turn-scripted" } } }),
        );
        script.emit(json!({
            "method": "turn/started",
            "params": {
                "threadId": fixture.session.provider_session_ref,
                "turn": { "id": "turn-scripted" }
            }
        }));
        script.emit(json!({
            "method": "item/agentMessage/delta",
            "params": {
                "threadId": fixture.session.provider_session_ref,
                "turnId": "turn-scripted",
                "itemId": "answer",
                "delta": "READY"
            }
        }));
        script.emit(json!({
            "method": "item/completed",
            "params": {
                "threadId": fixture.session.provider_session_ref,
                "turn": { "id": "turn-scripted" },
                "item": { "id": "answer", "type": "agentMessage", "text": "READY" }
            }
        }));
        script.emit(json!({
            "method": "turn/completed",
            "params": {
                "threadId": fixture.session.provider_session_ref,
                "turn": { "id": "turn-scripted", "status": "completed" }
            }
        }));

        let (owner, run_in_progress, pending_approvals) =
            apply_scripted_root_messages(&fixture, &mut script, &dispatch.run.id).await;
        let pending_responses = Arc::new(Mutex::new(HashMap::new()));
        let (sender, receiver) = oneshot::channel();
        pending_responses.lock().await.insert(41, sender);
        assert!(
            route_pending_response(&script.release_response(41), &pending_responses).await,
            "a delayed matching acknowledgment must still route"
        );
        assert_eq!(
            receiver
                .await
                .expect("receive delayed acknowledgement")
                .pointer("/result/turn/id")
                .and_then(Value::as_str),
            Some("turn-scripted")
        );
        assert_eq!(script.outbound.len(), 1);
        assert!(!run_in_progress.load(Ordering::Acquire));
        assert!(pending_approvals.lock().await.is_empty());
        assert!(owner.lock().expect("owner").current.is_none());
        let history = fixture
            .database
            .run_history(&dispatch.run.id)
            .expect("reload saved run");
        assert_eq!(history.run.state, "completed");
        assert_eq!(history.events.len(), 4);
        assert_eq!(
            fixture
                .database
                .run_text(&dispatch.run.id, crate::providers::CODEX_PROVIDER_ID)
                .expect("load saved result"),
            "READY"
        );

        drop(fixture.database);
        std::fs::remove_dir_all(fixture.root).expect("remove scripted fixture");
    }

    #[tokio::test]
    async fn scripted_json_lines_acknowledgement_before_start_event_completes_once() {
        let fixture = lifecycle_fixture();
        let dispatch = create_fixture_run(&fixture, "Reply after acknowledgement");
        let mut script = ScriptedJsonLines::new();
        script.record_outbound(json!({
            "method": "turn/start",
            "id": 42,
            "params": { "threadId": fixture.session.provider_session_ref }
        }));
        script.hold_response(
            42,
            json!({ "id": 42, "result": { "turn": { "id": "turn-reply-first" } } }),
        );
        let pending_responses = Arc::new(Mutex::new(HashMap::new()));
        let (sender, receiver) = oneshot::channel();
        pending_responses.lock().await.insert(42, sender);
        assert!(route_pending_response(&script.release_response(42), &pending_responses).await);
        let acknowledgement = receiver.await.expect("receive acknowledgement");
        let turn_id = acknowledgement
            .pointer("/result/turn/id")
            .and_then(Value::as_str)
            .expect("acknowledged turn id");

        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let operation = OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Task)
            .expect("reserve reply-first task");
        operation.bind_durable_id(&dispatch.run.id);
        operation.bind_request(42);
        assert!(bind_operation_turn(&owner, operation.token, turn_id));
        let operation_token = operation.disarm();
        let active_turn_id = Arc::new(Mutex::new(Some(turn_id.to_string())));
        let active_run_id = Arc::new(Mutex::new(Some(dispatch.run.id.clone())));
        let run_in_progress = Arc::new(AtomicBool::new(true));
        let pending_approval_ids = Arc::new(Mutex::new(HashSet::new()));
        for message in [
            json!({
                "method": "turn/started",
                "params": {
                    "threadId": fixture.session.provider_session_ref,
                    "turn": { "id": turn_id }
                }
            }),
            json!({
                "method": "item/agentMessage/delta",
                "params": {
                    "threadId": fixture.session.provider_session_ref,
                    "turnId": turn_id,
                    "delta": "DONE"
                }
            }),
            json!({
                "method": "turn/completed",
                "params": {
                    "threadId": fixture.session.provider_session_ref,
                    "turn": { "id": turn_id, "status": "completed" }
                }
            }),
        ] {
            let transition = apply_root_lifecycle_message(
                &fixture.database,
                &fixture.session.provider_session_ref,
                &message,
                &active_turn_id,
                &active_run_id,
                &owner,
                &pending_approval_ids,
                |_, _| {},
            )
            .await;
            if transition.turn_completed {
                finish_root_lifecycle(
                    transition.matched_operation_token,
                    &owner,
                    &active_turn_id,
                    &active_run_id,
                    &run_in_progress,
                    &pending_approval_ids,
                )
                .await;
            }
        }

        assert_eq!(script.outbound.len(), 1);
        assert!(operation_token > 0);
        assert!(!run_in_progress.load(Ordering::Acquire));
        let history = fixture
            .database
            .run_history(&dispatch.run.id)
            .expect("reload reply-first run");
        assert_eq!(history.run.state, "completed");
        assert_eq!(history.events.len(), 3);
        assert_eq!(
            fixture
                .database
                .run_text(&dispatch.run.id, crate::providers::CODEX_PROVIDER_ID)
                .expect("load reply-first text"),
            "DONE"
        );

        drop(fixture.database);
        std::fs::remove_dir_all(fixture.root).expect("remove scripted fixture");
    }

    #[test]
    fn auto_safe_file_change_uses_only_the_matching_canonical_start() {
        let fixture = lifecycle_fixture();
        let dispatch = create_fixture_run(&fixture, "Inspect file approval evidence");
        let run_id = &dispatch.run.id;
        let thread = &fixture.session.provider_session_ref;
        let request = |item: &str, id: i32| {
            json!({
                "id": id,
                "method": "item/fileChange/requestApproval",
                "params": { "threadId": thread, "turnId": "turn", "itemId": item, "grantRoot": null }
            })
        };
        let start = |thread: &str, turn: &str, item: &str| {
            json!({
                "method": "item/started",
                "params": {
                    "threadId": thread,
                    "turnId": turn,
                    "item": {
                        "type": "fileChange",
                        "id": item,
                        "status": "inProgress",
                        "changes": [
                            { "path": "src/new.rs", "kind": { "type": "add" }, "diff": "+new" },
                            { "path": "src/old.rs", "kind": { "type": "update", "move_path": "src/moved.rs" }, "diff": "+changed" }
                        ]
                    }
                }
            })
        };
        let has_snapshot = |id| {
            fixture
                .database
                .pending_approval_payload(run_id, &json!(id))
                .unwrap()
                .2
        };
        let record = |event| {
            fixture
                .database
                .record_runtime_message(run_id, &event)
                .unwrap()
        };
        let mut preview = json!({
            "method": "item/fileChange/patchUpdated",
            "params": { "threadId": thread, "turnId": "turn", "itemId": "patch", "changes": [] }
        });

        record(start("other-thread", "turn", "patch"));
        record(start(thread, "other-turn", "patch"));
        record(start(thread, "turn", "other-item"));
        record(request("patch", 41));
        assert!(has_snapshot(41).is_none());
        record(start(thread, "turn", "patch"));
        assert!(
            has_snapshot(41).is_none(),
            "a late start must not authorize an earlier request"
        );
        record(request("patch", 42));
        assert!(
            has_snapshot(42).is_none(),
            "a retry must not reuse the initial start"
        );

        for (id, item_id, field, value) in [
            (44, "wrong-type", "type", "commandExecution"),
            (45, "wrong-status", "status", "completed"),
        ] {
            let mut evidence = start(thread, "turn", item_id);
            evidence["params"]["item"][field] = json!(value);
            record(evidence);
            record(request(item_id, id));
            assert!(has_snapshot(id).is_none(), "{field}");
        }
        record(start(thread, "turn", "completed"));
        let mut completed = start(thread, "turn", "completed");
        completed["method"] = json!("item/completed");
        record(completed);
        record(request("completed", 46));
        assert!(has_snapshot(46).is_none());

        let duplicate = start(thread, "turn", "duplicate");
        record(duplicate.clone());
        record(duplicate);
        record(request("duplicate", 47));
        assert!(has_snapshot(47).is_none());

        preview["params"]["itemId"] = json!("valid");
        record(preview.clone());
        record(start(thread, "turn", "valid"));
        record(request("valid", 43));
        let item = has_snapshot(43).unwrap();
        assert_eq!(
            approval_file_changes(&item).unwrap(),
            [
                crate::permissions::FileChange::Add(Path::new("src/new.rs")),
                crate::permissions::FileChange::Move(
                    Path::new("src/old.rs"),
                    Path::new("src/moved.rs")
                ),
            ]
        );
        preview["params"]["changes"] = json!([
            { "path": ".git/config", "kind": { "type": "update" }, "diff": "+changed" }
        ]);
        record(preview);
        assert!(
            has_snapshot(43).is_none(),
            "an item update invalidates the original snapshot"
        );

        let refusal = json!({
            "method": "approval/autoSafeRefused",
            "params": {
                "requestId": 43, "itemId": "valid", "rule": "unknown_file_change_paths",
                "reason": "Reported paths: unknown.", "pathCount": null
            }
        });
        let sequence = fixture
            .database
            .record_runtime_message_then(run_id, &refusal, |_| {})
            .unwrap();
        let history = fixture.database.run_history(run_id).unwrap();
        assert_eq!(history.last_sequence, Some(sequence));
        assert!(history.approvals.iter().any(|approval| {
            approval.state == "pending"
                && approval.resolution_rule.as_deref() == Some("unknown_file_change_paths")
                && approval.resolution_reason.as_deref() == Some("Reported paths: unknown.")
        }));

        drop(fixture.database);
        std::fs::remove_dir_all(fixture.root).unwrap();
    }

    #[test]
    fn auto_safe_file_change_rejects_unrecognized_operations() {
        for kind in [
            json!({"type": "symlink"}),
            json!({"type": "update", "newMode": "120000"}),
            json!({"type": "update", "move_path": ""}),
            json!({"type": "add", "move_path": "another-file"}),
        ] {
            let item = json!({"changes": [
                {"path": "ordinary-file", "kind": {"type": "add"}, "diff": ""},
                {"path": "other-file", "kind": kind, "diff": ""},
            ]});
            assert!(approval_file_changes(&item).is_none(), "{kind}");
        }
    }

    #[tokio::test]
    async fn stdout_lifecycle_classifies_and_claims_an_automatic_approval() {
        let fixture = lifecycle_fixture();
        let dispatch = create_fixture_run(&fixture, "Inspect automatic approval");
        let run = &dispatch.run.id;
        let thread = &fixture.session.provider_session_ref;
        let workspace = fixture.root.join("workspace");
        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let active_turn = Arc::new(Mutex::new(None));
        let active_run = Arc::new(Mutex::new(Some(run.clone())));
        let pending = Arc::new(Mutex::new(HashSet::new()));
        let mut stream_complete = true;
        for event in [
            json!({"method": "item/started", "params": {
                "threadId": thread, "turnId": "turn", "item": {
                    "id": "item", "type": "fileChange", "status": "inProgress", "changes": [
                        {"path": workspace.join("notes.md"), "kind": {"type":"add"}, "diff": ""}
                    ]
                }
            }}),
            json!({"id": 48, "method": "item/fileChange/requestApproval", "params": {
                "threadId": thread, "turnId": "turn", "itemId": "item", "grantRoot": null
            }}),
        ] {
            let message = parse_approval_stream_line(
                ProviderLine::Complete(event.to_string()),
                &mut stream_complete,
            )
            .unwrap();
            let transition = apply_root_lifecycle_message(
                &fixture.database,
                thread,
                &message,
                &active_turn,
                &active_run,
                &owner,
                &pending,
                |_, _| {},
            )
            .await;
            assert!(transition.persistence_error.is_none());
        }
        let request = json!(48);
        assert!(
            pending
                .lock()
                .await
                .contains(&provider_request_key(&request))
        );
        let (action, payload, item) = fixture
            .database
            .pending_approval_payload(run, &request)
            .unwrap();
        let classify = |complete| {
            crate::classify_pending_auto_safe(
                &action,
                &payload["params"],
                item.as_ref(),
                &workspace,
                workspace.to_str().unwrap(),
                crate::application_contract::SandboxLevel::WorkspaceWrite,
                complete,
            )
        };
        let (decision, count) = classify(stream_complete);
        assert!(decision.safe, "{decision:?}");
        assert_eq!(count, Some(1));

        assert!(
            parse_approval_stream_line(ProviderLine::Complete("{".into()), &mut stream_complete)
                .is_err()
        );
        assert!(!stream_complete);
        parse_approval_stream_line(ProviderLine::Complete("{}".into()), &mut stream_complete)
            .unwrap();
        assert_eq!(
            classify(stream_complete).0.rule,
            "unknown_file_change_paths"
        );

        let response = prepare_approval_delivery(
            &fixture.database,
            &pending,
            run,
            &request,
            ApprovalDecision::Accept,
            ApprovalResolutionSource::AutoSafe,
            Some(decision.rule),
            Some(&decision.reason),
        )
        .await
        .unwrap();
        assert_eq!(
            response,
            json!({"id": 48, "result": {"decision": "accept"}})
        );
        assert!(pending.lock().await.is_empty());
        let resolved = approval_resolution_event(
            run,
            &request,
            ApprovalDecision::Accept,
            ApprovalResolutionSource::AutoSafe,
            Some(decision.rule),
            Some(&decision.reason),
        );
        assert_eq!(resolved["params"]["resolutionSource"], "auto_safe");
        assert_eq!(
            resolved["params"]["resolutionRule"],
            "workspace_file_change"
        );
        assert_eq!(resolved["params"]["resolutionReason"], decision.reason);
        let sequence = fixture
            .database
            .record_runtime_message_then(run, &resolved, |_| {})
            .unwrap();
        let history = fixture.database.run_history(run).unwrap();
        assert_eq!(history.last_sequence, Some(sequence));
        assert_eq!(
            history.approvals[0].resolution_source,
            Some(ApprovalResolutionSource::AutoSafe)
        );
        drop(fixture.database);
        std::fs::remove_dir_all(fixture.root).unwrap();
    }

    #[tokio::test]
    async fn scripted_json_lines_resolve_two_typed_approvals_and_complete() {
        let fixture = lifecycle_fixture();
        let dispatch = create_fixture_run(&fixture, "Request two approvals");
        let mut script = ScriptedJsonLines::new();
        script.emit(json!({
            "method": "turn/started",
            "params": {
                "threadId": fixture.session.provider_session_ref,
                "turn": { "id": "turn-approvals" }
            }
        }));
        for (request_id, method) in [
            (json!(17), "item/commandExecution/requestApproval"),
            (json!("17"), "item/fileChange/requestApproval"),
        ] {
            script.emit(json!({
                "id": request_id,
                "method": method,
                "params": {
                    "threadId": fixture.session.provider_session_ref,
                    "turnId": "turn-approvals",
                    "reason": "Scripted approval"
                }
            }));
        }

        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let operation = OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Task)
            .expect("reserve scripted approval task");
        operation.bind_durable_id(&dispatch.run.id);
        let active_turn_id = Arc::new(Mutex::new(None));
        let active_run_id = Arc::new(Mutex::new(Some(dispatch.run.id.clone())));
        let pending_approval_ids = Arc::new(Mutex::new(HashSet::new()));
        while let Some(message) = script.next() {
            apply_root_lifecycle_message(
                &fixture.database,
                &fixture.session.provider_session_ref,
                &message,
                &active_turn_id,
                &active_run_id,
                &owner,
                &pending_approval_ids,
                |_, _| {},
            )
            .await;
        }
        assert_eq!(pending_approval_ids.lock().await.len(), 2);
        let accepted = prepare_approval_delivery(
            &fixture.database,
            &pending_approval_ids,
            &dispatch.run.id,
            &json!(17),
            ApprovalDecision::Accept,
            ApprovalResolutionSource::ManualUi,
            Some("scripted"),
            Some("accepted in fixture"),
        )
        .await
        .expect("accept first approval");
        script.record_outbound(accepted);
        let declined = prepare_approval_delivery(
            &fixture.database,
            &pending_approval_ids,
            &dispatch.run.id,
            &json!("17"),
            ApprovalDecision::Decline,
            ApprovalResolutionSource::ManualUi,
            Some("scripted"),
            Some("declined in fixture"),
        )
        .await
        .expect("decline second approval");
        script.record_outbound(declined);
        assert!(pending_approval_ids.lock().await.is_empty());
        assert_eq!(script.outbound[0].get("id"), Some(&json!(17)));
        assert_eq!(script.outbound[1].get("id"), Some(&json!("17")));
        let before_completion = fixture
            .database
            .run_history(&dispatch.run.id)
            .expect("load approval history");
        assert_eq!(before_completion.approvals.len(), 2);
        assert_eq!(before_completion.approvals[0].state, "approved");
        assert_eq!(before_completion.approvals[1].state, "rejected");

        let completion = json!({
            "method": "turn/completed",
            "params": {
                "threadId": fixture.session.provider_session_ref,
                "turn": { "id": "turn-approvals", "status": "completed" }
            }
        });
        let transition = apply_root_lifecycle_message(
            &fixture.database,
            &fixture.session.provider_session_ref,
            &completion,
            &active_turn_id,
            &active_run_id,
            &owner,
            &pending_approval_ids,
            |_, _| {},
        )
        .await;
        assert!(transition.turn_completed);
        finish_root_lifecycle(
            transition.matched_operation_token,
            &owner,
            &active_turn_id,
            &active_run_id,
            &Arc::new(AtomicBool::new(true)),
            &pending_approval_ids,
        )
        .await;
        let completed = fixture
            .database
            .run_history(&dispatch.run.id)
            .expect("reload completed approval run");
        assert_eq!(completed.run.state, "completed");
        assert_eq!(completed.approvals[0].state, "approved");
        assert_eq!(completed.approvals[1].state, "rejected");

        drop(fixture.database);
        std::fs::remove_dir_all(fixture.root).expect("remove scripted fixture");
    }

    #[tokio::test]
    async fn scripted_rejection_retry_and_unknown_shutdown_do_not_duplicate_tasks() {
        let fixture = lifecycle_fixture();
        let first = create_fixture_run(&fixture, "First explicit attempt");
        let mut script = ScriptedJsonLines::new();
        script.record_outbound(json!({ "method": "turn/start", "id": 51 }));
        script.reject(51, "Scripted start rejection");
        let pending_responses = Arc::new(Mutex::new(HashMap::new()));
        let (sender, receiver) = oneshot::channel();
        pending_responses.lock().await.insert(51, sender);
        assert!(route_pending_response(&script.release_response(51), &pending_responses).await);
        let rejection = receiver.await.expect("receive rejection");
        assert_eq!(
            rejection.pointer("/error/message").and_then(Value::as_str),
            Some("Scripted start rejection")
        );
        fixture
            .database
            .mark_run_failed(&first.run.id, "Scripted start rejection")
            .expect("persist rejected attempt");

        let retry = create_fixture_run(&fixture, "Second explicit attempt");
        assert_eq!(retry.run.session_id, first.run.session_id);
        assert_eq!(
            fixture
                .database
                .list_runs(&fixture.session.id)
                .unwrap()
                .len(),
            2
        );
        fixture
            .database
            .mark_run_completed(&retry.run.id)
            .expect("complete explicit retry");

        let unknown = create_fixture_run(&fixture, "Unknown acceptance attempt");
        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let operation = OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Task)
            .expect("reserve unknown attempt");
        operation.bind_durable_id(&unknown.run.id);
        operation.mark_stopping();
        script.record_outbound(json!({ "method": "turn/start", "id": 52 }));
        script.hold_response(
            52,
            json!({ "id": 52, "result": { "turn": { "id": "late-turn" } } }),
        );
        script.emit_eof_without_interrupt_confirmation();
        assert!(script.eof);
        assert!(!script.interrupt_confirmed);
        assert!(
            !script.await_interrupt_confirmation(Duration::ZERO).await,
            "an unconfirmed interrupt must time out"
        );
        assert!(
            owner.lock().expect("owner").current.is_some(),
            "the stopping operation must continue owning the session"
        );
        assert_eq!(
            fixture
                .database
                .get_session(&fixture.session.id)
                .expect("reload still-live session")
                .state,
            "active"
        );

        script.confirm_interrupt();
        assert!(
            script
                .await_interrupt_confirmation(Duration::from_secs(1))
                .await,
            "the targeted shutdown must be confirmed before recovery"
        );
        owner.lock().expect("owner").retire(operation.disarm());
        fixture
            .database
            .mark_runtime_terminated(
                &fixture.session.id,
                "Acceptance was unknown; targeted shutdown was confirmed locally.",
            )
            .expect("persist targeted shutdown");
        let runs = fixture
            .database
            .list_runs(&fixture.session.id)
            .expect("reload attempts");
        assert_eq!(runs.len(), 3, "no hidden fourth task may be created");
        assert_eq!(runs.iter().filter(|run| run.state == "running").count(), 0);
        assert!(owner.lock().expect("owner").current.is_none());

        drop(fixture.database);
        std::fs::remove_dir_all(fixture.root).expect("remove scripted fixture");
    }

    #[test]
    fn foreground_operation_has_one_owner_and_stale_cleanup_cannot_clear_new_work() {
        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let first = OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Task)
            .expect("reserve task");
        assert!(
            OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Compression)
                .is_err(),
            "a second foreground operation must be rejected"
        );
        assert!(
            OperationReservation::reserve(
                owner.clone(),
                ForegroundOperationKind::StructuredProposal,
            )
            .is_err(),
            "a structured request must not overlap the task"
        );
        assert!(
            OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Closing).is_err(),
            "close and submission must have one consistent winner"
        );
        first.bind_durable_id("run-one");
        first.bind_request(17);
        let first_token = first.token;
        owner.lock().expect("operation owner").retire(first_token);
        let second =
            OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Compression)
                .expect("reserve next operation");
        drop(first);
        assert_eq!(
            owner
                .lock()
                .expect("operation owner")
                .current
                .as_ref()
                .map(|operation| operation.token),
            Some(second.token),
            "the old guard must not release the newer owner"
        );
        owner
            .lock()
            .expect("operation owner")
            .retire(second.disarm());
        let abandoned_prepare =
            OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Task)
                .expect("reserve preparation");
        drop(abandoned_prepare);
        assert!(
            OperationReservation::reserve(owner, ForegroundOperationKind::Closing).is_ok(),
            "a preparation failure must release its reservation"
        );
    }

    #[test]
    fn foreground_operation_rejects_retired_and_mismatched_turns() {
        let owner = Arc::new(StdMutex::new(ForegroundOperationState::default()));
        let operation = OperationReservation::reserve(owner.clone(), ForegroundOperationKind::Task)
            .expect("reserve task");
        operation.bind_durable_id("run-one");
        assert!(bind_operation_turn(&owner, operation.token, "turn-one"));
        assert!(!bind_operation_turn(&owner, operation.token, "turn-two"));
        owner
            .lock()
            .expect("operation owner")
            .retire(operation.token);
        assert!(
            bind_operation_turn(&owner, operation.token, "turn-one"),
            "a delayed matching acknowledgment must preserve a fast completion"
        );
        assert!(bind_current_root_turn(&owner, "turn-one").is_none());
    }

    #[test]
    fn provider_request_keys_preserve_json_identity_types() {
        assert_ne!(
            provider_request_key(&json!(17)),
            provider_request_key(&json!("17"))
        );
        assert_eq!(provider_request_key(&json!(17)), "json:17");
        assert_eq!(provider_request_key(&json!("17")), "json:\"17\"");
    }

    #[test]
    fn native_auto_safe_trigger_is_limited_to_persisted_auto_safe_approval_requests() {
        for method in [
            "item/commandExecution/requestApproval",
            "item/fileChange/requestApproval",
        ] {
            let message = json!({ "id": 17, "method": method, "params": {} });
            assert_eq!(
                native_auto_safe_request_id(ApprovalMode::AutoSafe, &message),
                Some(json!(17))
            );
            assert_eq!(
                native_auto_safe_request_id(ApprovalMode::Manual, &message),
                None
            );
        }
        assert_eq!(
            native_auto_safe_request_id(
                ApprovalMode::AutoSafe,
                &json!({ "id": 17, "method": "item/started", "params": {} })
            ),
            None
        );
        assert_eq!(
            native_auto_safe_request_id(
                ApprovalMode::AutoSafe,
                &json!({ "method": "item/commandExecution/requestApproval", "params": {} })
            ),
            None
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn undeliverable_interrupt_force_stops_the_run_at_once() {
        let mut command = tokio::process::Command::new("/bin/sleep");
        crate::provider_executables::isolate(&mut command);
        let child = Mutex::new(command.arg("30").kill_on_drop(true).spawn().unwrap());
        let active_run_id = Mutex::new(Some("run-1".to_string()));
        let run_in_progress = AtomicBool::new(true);
        let interrupt_sent = AtomicBool::new(true);
        let reason = StdMutex::new(None);

        // A broken stdin pipe: no timer is armed, the provider is stopped now and
        // the run is recorded as not completed.
        let next = settle_interrupt_write(
            Err("Broken pipe".into()),
            &child,
            &active_run_id,
            &run_in_progress,
            &interrupt_sent,
            &reason,
        )
        .await
        .unwrap();
        assert_eq!(next, None);
        let status = tokio::time::timeout(Duration::from_secs(5), child.lock().await.wait())
            .await
            .expect("provider stops")
            .unwrap();
        assert!(!status.success());
        assert_eq!(
            reason.lock().unwrap().as_deref(),
            Some(INTERRUPT_WRITE_FAILED_REASON)
        );
        assert!(interrupt_sent.load(Ordering::Acquire));

        // A delivered interrupt arms the confirmation timer for the active run.
        assert_eq!(
            settle_interrupt_write(
                Ok(()),
                &child,
                &active_run_id,
                &run_in_progress,
                &interrupt_sent,
                &reason,
            )
            .await
            .unwrap()
            .as_deref(),
            Some("run-1")
        );

        // No run left to stop: release the flag and report the write error.
        *active_run_id.lock().await = None;
        assert!(
            settle_interrupt_write(
                Err("Broken pipe".into()),
                &child,
                &active_run_id,
                &run_in_progress,
                &interrupt_sent,
                &reason,
            )
            .await
            .is_err()
        );
        assert!(!interrupt_sent.load(Ordering::Acquire));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unconfirmed_interrupt_force_stops_only_the_same_stopping_run() {
        let mut command = tokio::process::Command::new("/bin/sleep");
        crate::provider_executables::isolate(&mut command);
        let child = Mutex::new(command.arg("30").kill_on_drop(true).spawn().unwrap());
        let active_run_id = Mutex::new(Some("run-1".to_string()));
        let run_in_progress = AtomicBool::new(true);
        let interrupt_sent = AtomicBool::new(false);
        let reason = StdMutex::new(None);

        // No interrupt outstanding, or a different run: leave the provider alone.
        assert!(
            !force_stop_if_still_interrupting(
                &child,
                &active_run_id,
                &run_in_progress,
                &interrupt_sent,
                &reason,
                "run-1",
                INTERRUPT_ESCALATION_REASON,
            )
            .await
        );
        interrupt_sent.store(true, Ordering::Release);
        assert!(
            !force_stop_if_still_interrupting(
                &child,
                &active_run_id,
                &run_in_progress,
                &interrupt_sent,
                &reason,
                "run-0",
                INTERRUPT_ESCALATION_REASON,
            )
            .await
        );
        assert!(child.lock().await.try_wait().unwrap().is_none());
        assert!(reason.lock().unwrap().is_none());

        // The interrupted turn never completed: stop the process with a failure reason.
        assert!(
            force_stop_if_still_interrupting(
                &child,
                &active_run_id,
                &run_in_progress,
                &interrupt_sent,
                &reason,
                "run-1",
                INTERRUPT_ESCALATION_REASON,
            )
            .await
        );
        let status = tokio::time::timeout(Duration::from_secs(5), child.lock().await.wait())
            .await
            .expect("provider stops")
            .unwrap();
        assert!(!status.success());
        assert_eq!(
            reason.lock().unwrap().as_deref(),
            Some(INTERRUPT_ESCALATION_REASON)
        );
    }

    #[tokio::test]
    async fn provider_lines_survive_invalid_utf8_and_oversized_events() {
        let input: &[u8] = b"{\"a\":1}\r\nbad\xff\xfebytes\n0123456789abcdef\n{\"b\":2}";
        let mut reader = tokio::io::BufReader::with_capacity(4, input);
        let mut lines = Vec::new();
        while let Some(line) = read_provider_line(&mut reader, 10).await.unwrap() {
            lines.push(line);
        }
        assert_eq!(
            lines,
            vec![
                ProviderLine::Complete("{\"a\":1}".into()),
                ProviderLine::Complete("bad\u{fffd}\u{fffd}bytes".into()),
                ProviderLine::Oversized("0123456789".into()),
                ProviderLine::Complete("{\"b\":2}".into()),
            ]
        );
    }

    #[tokio::test]
    async fn runtime_admission_allows_same_project_and_enforces_global_capacity() {
        let runtime = RuntimeManager::new(2);

        runtime
            .reserve_launch("project-a", None)
            .await
            .expect("reserve first project");
        runtime
            .reserve_launch("project-a", None)
            .await
            .expect("reserve second session in the same project");
        assert!(runtime.reserve_launch("project-c", None).await.is_err());

        runtime.release_launch("project-a").await;
        runtime
            .reserve_launch("project-c", None)
            .await
            .expect("failed launch releases capacity");
    }

    #[tokio::test]
    async fn runtime_limit_accepts_one_through_five_and_rejects_unsafe_reduction() {
        let runtime = RuntimeManager::new(2);
        assert!(runtime.set_limit(0).await.is_err());
        assert!(runtime.set_limit(6).await.is_err());
        assert_eq!(
            runtime
                .set_limit(5)
                .await
                .expect("raise capacity")
                .max_live_sessions,
            5
        );
        runtime
            .reserve_launch("project-a", None)
            .await
            .expect("reserve first project");
        runtime
            .reserve_launch("project-b", None)
            .await
            .expect("reserve second project");
        assert!(runtime.set_limit(1).await.is_err());
    }

    #[test]
    fn builds_distinct_start_resume_and_fork_thread_requests() {
        let start = thread_open_request(10, "/tmp/project", "workspace-write", None, None);
        assert_eq!(
            start.get("method").and_then(Value::as_str),
            Some("thread/start")
        );
        assert_eq!(
            start.pointer("/params/cwd").and_then(Value::as_str),
            Some("/tmp/project")
        );
        assert!(start.pointer("/params/threadId").is_none());
        assert_eq!(
            start
                .pointer("/params/config/web_search")
                .and_then(Value::as_str),
            Some("disabled")
        );

        let resume = thread_open_request(
            11,
            "/tmp/project",
            "workspace-write",
            Some("thread-existing"),
            None,
        );
        assert_eq!(
            resume.get("method").and_then(Value::as_str),
            Some("thread/resume")
        );
        assert_eq!(
            resume.pointer("/params/threadId").and_then(Value::as_str),
            Some("thread-existing")
        );
        assert_eq!(
            resume.pointer("/params/sandbox").and_then(Value::as_str),
            Some("workspace-write")
        );
        assert_eq!(
            resume
                .pointer("/params/config/web_search")
                .and_then(Value::as_str),
            Some("disabled")
        );

        let fork = thread_open_request(
            12,
            "/tmp/project",
            "workspace-write",
            None,
            Some(("thread-existing", "turn-3")),
        );
        assert_eq!(
            fork.get("method").and_then(Value::as_str),
            Some("thread/fork")
        );
        assert_eq!(
            fork.pointer("/params/threadId").and_then(Value::as_str),
            Some("thread-existing")
        );
        assert_eq!(
            fork.pointer("/params/lastTurnId").and_then(Value::as_str),
            Some("turn-3")
        );
    }

    #[tokio::test]
    async fn empty_resume_error_reaches_recovery_without_swallowing_notifications() {
        let script = b"{\"method\":\"thread/status/changed\",\"params\":{}}\n{\"id\":12,\"error\":{\"message\":\"no rollout found for thread id empty\"}}\n";
        let mut lines = BufReader::new(&script[..]).lines();
        let (response, pending) = wait_for_raw_response(&mut lines, 12).await.unwrap();
        assert!(is_missing_rollout_error(&response["error"]));
        assert_eq!(pending.len(), 1);
        let mut lines = BufReader::new(&script[..]).lines();
        assert!(
            wait_for_response(&mut lines, 12)
                .await
                .unwrap_err()
                .contains("no rollout found")
        );
    }

    #[tokio::test]
    async fn startup_handshake_reads_are_lossy_and_bounded() {
        // Invalid UTF-8 inside a notification no longer ends the handshake.
        let mut script = b"{\"method\":\"note\",\"params\":{\"text\":\"".to_vec();
        script.extend_from_slice(&[0xff, 0xfe]);
        script.extend_from_slice(b"\"}}\n{\"id\":3,\"result\":{}}\n");
        let mut lines = BufReader::new(&script[..]).lines();
        let (response, pending) = wait_for_raw_response(&mut lines, 3).await.unwrap();
        assert_eq!(response["id"], 3);
        assert_eq!(pending.len(), 1);
        // A line beyond the cap is refused instead of buffered without limit.
        let mut huge = vec![b'x'; MAX_PROVIDER_EVENT_BYTES + 1];
        huge.push(b'\n');
        let mut lines = BufReader::new(&huge[..]).lines();
        assert!(
            wait_for_raw_response(&mut lines, 3)
                .await
                .unwrap_err()
                .contains("byte limit")
        );
    }

    #[test]
    fn recognizes_only_the_missing_rollout_resume_error() {
        assert!(is_missing_rollout_error(&json!({
            "message": "No rollout found for thread id thread-empty"
        })));
        assert!(!is_missing_rollout_error(&json!({
            "message": "Thread thread-empty is already active"
        })));
    }

    #[test]
    fn builds_explicit_per_run_web_research_overrides() {
        assert!(
            web_research_config_request(
                19,
                "fresh-thread",
                WebResearchMode::Disabled,
                WebResearchMode::Disabled
            )
            .is_none()
        );
        assert!(
            web_research_config_request(
                22,
                "thread-1",
                WebResearchMode::Live,
                WebResearchMode::Live
            )
            .is_none()
        );
        let live = web_research_config_request(
            20,
            "thread-1",
            WebResearchMode::Disabled,
            WebResearchMode::Live,
        )
        .unwrap();
        assert_eq!(
            live.get("method").and_then(Value::as_str),
            Some("thread/resume")
        );
        assert_eq!(
            live.pointer("/params/config/web_search")
                .and_then(Value::as_str),
            Some("live")
        );
        assert!(live.pointer("/params/excludeTurns").is_none());

        let disabled = web_research_config_request(
            21,
            "thread-1",
            WebResearchMode::Live,
            WebResearchMode::Disabled,
        )
        .unwrap();
        assert_eq!(
            disabled
                .pointer("/params/config/web_search")
                .and_then(Value::as_str),
            Some("disabled")
        );
    }

    #[test]
    fn prepares_image_and_file_inputs_without_duplicates() {
        let root = std::env::temp_dir().join(format!("cnerd-attachments-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("create attachment fixture");
        let image = root.join("reference.png");
        let file = root.join("requirements.md");
        std::fs::write(&image, b"image fixture").expect("write image fixture");
        std::fs::write(&file, b"# Requirements").expect("write file fixture");

        let attachments = prepare_task_attachments(vec![
            image.to_string_lossy().to_string(),
            file.to_string_lossy().to_string(),
            image.to_string_lossy().to_string(),
        ])
        .expect("prepare attachments");
        assert_eq!(attachments.len(), 2);
        assert_eq!(attachments[0].kind, "image");
        assert_eq!(attachments[1].kind, "file");
        let repeated = prepare_task_attachments(vec![
            image.to_string_lossy().to_string(),
            file.to_string_lossy().to_string(),
        ])
        .expect("prepare identical attachment bytes again");
        assert_eq!(
            attachments
                .iter()
                .map(|attachment| attachment.sha256.as_str())
                .collect::<Vec<_>>(),
            repeated
                .iter()
                .map(|attachment| attachment.sha256.as_str())
                .collect::<Vec<_>>()
        );

        let input = turn_input("Review these inputs", &attachments);
        assert_eq!(input[0].get("type").and_then(Value::as_str), Some("text"));
        assert_eq!(
            input[1].get("type").and_then(Value::as_str),
            Some("localImage")
        );
        assert_eq!(
            input[2].get("type").and_then(Value::as_str),
            Some("mention")
        );
        assert_eq!(
            input[2].get("name").and_then(Value::as_str),
            Some("requirements.md")
        );
        std::fs::write(&file, b"# Changed requirements").expect("change input bytes");
        let changed = prepare_task_attachments(vec![file.to_string_lossy().to_string()])
            .expect("hash changed input");
        assert_ne!(attachments[1].sha256, changed[0].sha256);

        std::fs::remove_dir_all(root).expect("remove attachment fixture");
    }

    #[test]
    fn rejects_folders_and_more_than_eight_attachments() {
        let root =
            std::env::temp_dir().join(format!("cnerd-attachment-limits-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("create attachment fixture");
        assert!(
            prepare_task_attachments(vec![root.to_string_lossy().to_string()])
                .expect_err("folders should be rejected")
                .contains("folder")
        );

        let mut paths = Vec::new();
        for index in 0..=MAX_TASK_ATTACHMENTS {
            let file = root.join(format!("file-{index}.txt"));
            std::fs::write(&file, index.to_string()).expect("write attachment fixture");
            paths.push(file.to_string_lossy().to_string());
        }
        assert!(
            prepare_task_attachments(paths)
                .expect_err("attachment count should be bounded")
                .contains("no more than 8")
        );

        std::fs::remove_dir_all(root).expect("remove attachment fixture");
    }

    #[test]
    fn attachment_scope_rejects_external_and_symlinked_files() {
        let root =
            std::env::temp_dir().join(format!("cnerd-attachment-scope-{}", uuid::Uuid::new_v4()));
        let workspace = root.join("workspace");
        let outside = root.join("outside");
        std::fs::create_dir_all(&workspace).expect("create workspace fixture");
        std::fs::create_dir_all(&outside).expect("create outside fixture");
        let inside = workspace.join("inside.txt");
        let external = outside.join("external.txt");
        std::fs::write(&inside, "inside").expect("write inside fixture");
        std::fs::write(&external, "outside").expect("write outside fixture");
        let inside_attachment =
            prepare_task_attachments(vec![inside.to_string_lossy().to_string()])
                .expect("prepare inside attachment");
        assert!(validate_attachment_scope(&inside_attachment, &workspace).is_ok());
        let external_attachment =
            prepare_task_attachments(vec![external.to_string_lossy().to_string()])
                .expect("prepare external attachment");
        assert!(validate_attachment_scope(&external_attachment, &workspace).is_err());

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let linked = workspace.join("linked.txt");
            symlink(&external, &linked).expect("link external attachment");
            let linked_attachment =
                prepare_task_attachments(vec![linked.to_string_lossy().to_string()])
                    .expect("prepare linked attachment");
            assert!(validate_attachment_scope(&linked_attachment, &workspace).is_err());
        }
        std::fs::remove_dir_all(root).expect("remove attachment-scope fixture");
    }

    #[test]
    fn discovers_user_npm_codex_when_gui_path_is_minimal() {
        let home = Path::new("/Users/example");
        let expected = home.join(if cfg!(windows) {
            ".npm-global/bin/codex.exe"
        } else {
            ".npm-global/bin/codex"
        });
        let discovered = find_codex_executable(
            None,
            Some(OsStr::new("/usr/bin:/bin")),
            Some(home),
            |candidate| candidate == expected,
        )
        .expect("the standard npm-global location should be discovered");

        assert_eq!(discovered, expected);
    }

    #[test]
    fn configured_codex_path_is_authoritative() {
        let configured = Path::new(if cfg!(windows) {
            "/custom/tools/codex.exe"
        } else {
            "/custom/tools/codex"
        });
        let discovered = find_codex_executable(
            Some(configured.as_os_str()),
            Some(OsStr::new("/usr/bin:/bin")),
            Some(Path::new("/Users/example")),
            |candidate| candidate == configured,
        )
        .expect("the configured executable should be selected");

        assert_eq!(discovered, configured);
    }

    #[test]
    fn child_path_includes_codex_and_node_runtime_locations() {
        let home = Path::new("/Users/example");
        let executable = home.join(".npm-global/bin/codex");
        let child_path =
            build_codex_child_path(Some(OsStr::new("/usr/bin:/bin")), Some(home), &executable)
                .expect("the child path should be valid");
        let directories = std::env::split_paths(&child_path).collect::<Vec<_>>();

        assert_eq!(
            directories.first().map(PathBuf::as_path),
            executable.parent()
        );
        assert!(directories.contains(&home.join(".local/bin")));
        assert!(directories.contains(&PathBuf::from("/opt/homebrew/bin")));
        assert_eq!(
            directories
                .iter()
                .filter(|directory| directory.as_path() == Path::new("/usr/bin"))
                .count(),
            1
        );
    }

    #[test]
    fn recognizes_current_and_legacy_context_compaction_lifecycle() {
        assert_eq!(
            context_compaction_lifecycle(&json!({
                "method": "thread/compacted",
                "params": { "threadId": "thread-1", "turnId": "compact-turn-1" }
            })),
            Some(CompressionLifecycle::Completed {
                item_id: Some("compact-turn-1".to_string())
            })
        );
        assert_eq!(
            context_compaction_lifecycle(&json!({
                "method": "item/started",
                "params": { "item": { "id": "compact-1", "type": "contextCompaction" } }
            })),
            Some(CompressionLifecycle::Started {
                item_id: Some("compact-1".to_string())
            })
        );
        assert_eq!(
            context_compaction_lifecycle(&json!({
                "method": "item/completed",
                "params": { "item": { "id": "compact-1", "type": "contextCompaction" } }
            })),
            Some(CompressionLifecycle::Completed {
                item_id: Some("compact-1".to_string())
            })
        );
        assert_eq!(
            context_compaction_lifecycle(&json!({
                "method": "item/started",
                "params": { "item": { "id": "command-1", "type": "commandExecution" } }
            })),
            None
        );
    }

    #[tokio::test]
    async fn finishing_compression_releases_every_runtime_guard() {
        let active_compression_id = Arc::new(Mutex::new(Some("compression-1".to_string())));
        let compression_request_id = Arc::new(Mutex::new(Some(42)));
        let compression_in_progress = Arc::new(AtomicBool::new(true));

        let completed_id = finish_compression_tracking(
            &active_compression_id,
            &compression_request_id,
            &compression_in_progress,
        )
        .await;

        assert_eq!(completed_id.as_deref(), Some("compression-1"));
        assert_eq!(*active_compression_id.lock().await, None);
        assert_eq!(*compression_request_id.lock().await, None);
        assert!(!compression_in_progress.load(Ordering::Acquire));
    }
}
