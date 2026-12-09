use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    path::Path,
    sync::Mutex,
};

use chrono::{Duration, Utc};
use rusqlite::{
    Connection, OptionalExtension, params, params_from_iter,
    types::{Value as SqlValue, ValueRef},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    agent_profiles,
    application_contract::{
        ApprovalMode, ApprovalResolutionSource, EnvironmentKind, EnvironmentState,
        EscalationPolicy, SandboxLevel,
    },
    core::{
        AgentEvent, AgentExecutionTarget, AgentGroup, AgentGroupAgent, AgentGroupApplicationItem,
        AgentGroupApplicationPreview, AgentGroupDraft, AgentGroupSkill, AgentLibraryEntry,
        AgentProfile, AgentSession, Approval, AskCodexHistoryEntry, AskCodexHistorySummary,
        AvailableSkillSnapshot, BootstrapState, CollaborationParticipant, CollaborationRun,
        CollaborationTimelineEvent, ContextAudit, ContextIndex, ContextSelection,
        ConversationCompression, CostSource, DefinitionProposal, DeliveryWorkflow,
        DiscussionParticipantSummary, DiscussionSummary, EfficiencyReceipt, EfficiencyReceipts,
        Environment, GitHubSourceInspection, OpenAICompatibleConnectionRecord, Project,
        ProjectArchiveExport, ProjectDecision, ProjectMemoryStatus,
        ProjectRecommendationPreferences, ProjectStorageSummary, RoutingDecision, RoutingTier,
        RunHistory, ScheduledWorkflow, ScheduledWorkflowRun, SchedulerDispatch, SessionHistoryPage,
        SessionRoutingLock, SourceFinding, TaskAttachment, TaskDispatch, TaskRun, UsageRecord,
        WebResearchMode, WorkflowArtifact, WorkflowStep, WorkflowStepAttempt, WorkflowStepLaunch,
        WorkflowTemplate, WorkflowTemplatePhase,
    },
    efficiency, permissions,
    product_mode::WorkspaceMode,
    providers, scheduler, telemetry, workflows,
    workspace::WorkspaceStatus,
};

pub const DEFAULT_MAX_LIVE_SESSIONS: u8 = 2;
pub const MIN_LIVE_SESSIONS: u8 = 1;
pub const MAX_LIVE_SESSIONS: u8 = 5;
const MAX_LIVE_SESSIONS_SETTING: &str = "runtime.max_live_sessions";
const WORKSPACE_MODE_SETTING: &str = "workspace.mode";
const LEGACY_MAX_LIVE_PROJECTS_SETTING: &str = "runtime.max_live_projects";
const SKILL_LIBRARY_ROOTS_SETTING: &str = "library.skill_scan_roots";
const CLI_INSTALL_PATH_SETTING: &str = "cli.install_path";
const OPENAI_COMPATIBLE_NAME_SETTING: &str = "provider.openai_compatible.name";
const OPENAI_COMPATIBLE_BASE_URL_SETTING: &str = "provider.openai_compatible.base_url";
const OPENAI_COMPATIBLE_CONNECTIONS_SETTING: &str = "provider.openai_compatible.connections";
const PROJECT_ARCHIVE_FORMAT: &str = "cnerd-project-history";
const PROJECT_ARCHIVE_VERSION: u32 = 4;
pub const SOFTWARE_DEVELOPMENT_GROUP_ID: &str = "cnerd:agent-group:software-development";

mod archive;
mod migrations;
mod onboarding;
mod quality;

pub struct Database {
    connection: Mutex<Connection>,
    pub(crate) workspace_mode_gate: tokio::sync::RwLock<()>,
    pub(crate) master_library_gate: Mutex<()>,
    // Held from recording a runtime event to emitting it, so events reach the
    // UI in the order of their persisted sequence (see `record_runtime_message_then`).
    runtime_event_order: Mutex<()>,
}

type ArchiveRow = BTreeMap<String, Value>;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectHistoryArchive {
    format: String,
    version: u32,
    exported_at: String,
    project: Project,
    tables: BTreeMap<String, Vec<ArchiveRow>>,
}

const PROJECT_ARCHIVE_TABLES: &[(&str, &str)] = &[
    ("quality_tasks", "project_id = ?1"),
    (
        "quality_runs",
        "task_id IN (SELECT id FROM quality_tasks WHERE project_id = ?1)",
    ),
    ("definition_qualifications", "project_id = ?1"),
    (
        "quality_stage_sessions",
        "session_id IN (SELECT id FROM agent_sessions WHERE project_id=?1)",
    ),
    ("environments", "project_id = ?1"),
    ("agent_profiles", "project_id = ?1"),
    ("project_agent_group_skills", "project_id = ?1"),
    ("agent_sessions", "project_id = ?1"),
    (
        "task_runs",
        "session_id IN (SELECT id FROM agent_sessions WHERE project_id = ?1)",
    ),
    ("definition_proposals", "project_id = ?1"),
    ("ask_codex_history", "project_id = ?1"),
    ("delivery_workflows", "project_id = ?1"),
    ("workflow_templates", "project_id = ?1"),
    ("project_memory_settings", "project_id = ?1"),
    ("project_recommendation_preferences", "project_id = ?1"),
    ("collaboration_runs", "project_id = ?1"),
    (
        "collaboration_participants",
        "workflow_run_id IN (SELECT id FROM collaboration_runs WHERE project_id = ?1)",
    ),
    (
        "workflow_artifacts",
        "workflow_run_id IN (SELECT id FROM collaboration_runs WHERE project_id = ?1)",
    ),
    (
        "collaboration_events",
        "workflow_run_id IN (SELECT id FROM collaboration_runs WHERE project_id = ?1)",
    ),
    (
        "workflow_steps",
        "workflow_id IN (SELECT id FROM delivery_workflows WHERE project_id = ?1)",
    ),
    (
        "workflow_step_attempts",
        "step_id IN (
            SELECT ws.id FROM workflow_steps ws
            JOIN delivery_workflows dw ON dw.id = ws.workflow_id
            WHERE dw.project_id = ?1
        )",
    ),
    ("scheduled_workflows", "project_id = ?1"),
    ("scheduled_workflow_runs", "project_id = ?1"),
    (
        "conversation_compressions",
        "session_id IN (SELECT id FROM agent_sessions WHERE project_id = ?1)",
    ),
    (
        "agent_events",
        "run_id IN (
            SELECT tr.id FROM task_runs tr
            JOIN agent_sessions s ON s.id = tr.session_id
            WHERE s.project_id = ?1
        )",
    ),
    (
        "approvals",
        "run_id IN (
            SELECT tr.id FROM task_runs tr
            JOIN agent_sessions s ON s.id = tr.session_id
            WHERE s.project_id = ?1
        )",
    ),
    (
        "usage_records",
        "run_id IN (
            SELECT tr.id FROM task_runs tr
            JOIN agent_sessions s ON s.id = tr.session_id
            WHERE s.project_id = ?1
        )",
    ),
    (
        "routing_decisions",
        "run_id IN (
            SELECT tr.id FROM task_runs tr
            JOIN agent_sessions s ON s.id = tr.session_id
            WHERE s.project_id = ?1
        )",
    ),
    (
        "session_usage_snapshots",
        "session_id IN (SELECT id FROM agent_sessions WHERE project_id = ?1)",
    ),
    ("project_decisions", "project_id = ?1"),
    ("environment_indexes", "project_id = ?1"),
    ("context_audits", "project_id = ?1"),
    ("client_onboarding_runs", "project_id = ?1"),
];

const PROJECT_ARCHIVE_IMPORT_ORDER: &[&str] = &[
    "environments",
    "agent_profiles",
    "project_agent_group_skills",
    "agent_sessions",
    "task_runs",
    "quality_tasks",
    "quality_runs",
    "definition_qualifications",
    "conversation_compressions",
    "agent_events",
    "approvals",
    "usage_records",
    "routing_decisions",
    "session_usage_snapshots",
    "project_decisions",
    "environment_indexes",
    "context_audits",
    "definition_proposals",
    "ask_codex_history",
    "delivery_workflows",
    "workflow_templates",
    "project_memory_settings",
    "project_recommendation_preferences",
    "collaboration_runs",
    "collaboration_participants",
    "workflow_artifacts",
    "collaboration_events",
    "workflow_steps",
    "workflow_step_attempts",
    "quality_stage_sessions",
    "scheduled_workflows",
    "scheduled_workflow_runs",
    "settings",
    "client_onboarding_runs",
];

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::open_with_migration_hook(path, &mut |_| Ok(()))
    }

    fn open_with_migration_hook(
        path: &Path,
        checkpoint: &mut dyn FnMut(&str) -> Result<(), String>,
    ) -> Result<Self, String> {
        let connection = migrations::open_connection(path)?;
        let version = migrations::version(&connection)?;
        if version < migrations::SCHEMA_VERSION {
            let transaction = rusqlite::Transaction::new_unchecked(
                &connection,
                rusqlite::TransactionBehavior::Immediate,
            )
            .map_err(db_error)?;
            let backup = migrations::backup_legacy(path, &connection)?;
            let result = (|| {
                checkpoint("before-schema")?;
                Self::initialize_schema(&connection, checkpoint)?;
                if version < 2 {
                    connection.execute_batch("UPDATE delivery_workflows SET state='ended' WHERE state='active'; UPDATE workflow_steps SET auto_continue=0 WHERE workflow_id IN (SELECT id FROM delivery_workflows WHERE state='ended'); UPDATE scheduled_workflows SET state='paused',last_error='Quality policy upgrade: review before resuming' WHERE state='active'; UPDATE collaboration_runs SET state='paused',error_summary='Legacy quality not assessed. Start a replacement objective referencing this history.' WHERE state IN ('running','waiting','needs-attention');").map_err(db_error)?;
                }
                migrations::check_integrity(&connection)?;
                checkpoint("before-version")?;
                connection
                    .pragma_update(None, "user_version", migrations::SCHEMA_VERSION)
                    .map_err(db_error)?;
                checkpoint("before-commit")?;
                transaction.commit().map_err(db_error)
            })();
            if let Err(error) = result {
                return Err(format!(
                    "Database upgrade failed and was rolled back: {error}. Pre-upgrade backup: {}. Close the app before recovery; see docs/pre-release/database-recovery.md.",
                    backup
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "not needed for a new empty database".into())
                ));
            }
        }
        Ok(Self {
            connection: Mutex::new(connection),
            workspace_mode_gate: tokio::sync::RwLock::new(()),
            master_library_gate: Mutex::new(()),
            runtime_event_order: Mutex::new(()),
        })
    }

    fn initialize_schema(
        connection: &Connection,
        checkpoint: &mut dyn FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS projects (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    workspace_path TEXT NOT NULL UNIQUE,
                    workspace_kind TEXT NOT NULL DEFAULT 'git',
                    branch TEXT NOT NULL,
                    is_dirty INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    default_provider_id TEXT NOT NULL,
                    detached_at TEXT
                 );
                 CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS project_memory_settings (
                    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
                    enabled INTEGER NOT NULL DEFAULT 0,
                    relative_path TEXT NOT NULL DEFAULT 'CNERD Analysis',
                    state TEXT NOT NULL DEFAULT 'disabled',
                    last_synced_at TEXT,
                    error TEXT,
                    manifest_sha256 TEXT
                 );
                 CREATE TABLE IF NOT EXISTS project_recommendation_preferences (
                    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
                    schema_version INTEGER NOT NULL,
                    preferences_json TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS environments (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    name TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    workspace_path TEXT NOT NULL UNIQUE,
                    base_commit TEXT,
                    branch TEXT,
                    state TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    archived_at TEXT,
                    removed_at TEXT,
                    last_error TEXT,
                    UNIQUE(project_id, name)
                 );
                 CREATE TABLE IF NOT EXISTS agent_profiles (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    role TEXT NOT NULL,
                    kind TEXT NOT NULL DEFAULT 'builtin',
                    state TEXT NOT NULL DEFAULT 'active',
                    base_role TEXT,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL,
                    base_instructions TEXT NOT NULL DEFAULT '',
                    additional_instructions TEXT NOT NULL DEFAULT '',
                    instructions TEXT NOT NULL,
                    sandbox_mode TEXT NOT NULL,
                    context_file_limit INTEGER NOT NULL,
                    context_token_budget INTEGER NOT NULL,
                    run_seconds INTEGER NOT NULL,
                    tool_call_limit INTEGER NOT NULL,
                    default_execution_target_json TEXT NOT NULL DEFAULT '{}',
                    is_default INTEGER NOT NULL DEFAULT 0,
                    revision INTEGER NOT NULL DEFAULT 1,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    UNIQUE(project_id, role)
                 );
                 CREATE TABLE IF NOT EXISTS agent_profile_library (
                    id TEXT PRIMARY KEY,
                    role TEXT NOT NULL UNIQUE,
                    state TEXT NOT NULL DEFAULT 'active',
                    name TEXT NOT NULL,
                    description TEXT NOT NULL,
                    instructions TEXT NOT NULL,
                    sandbox_mode TEXT NOT NULL,
                    context_file_limit INTEGER NOT NULL,
                    context_token_budget INTEGER NOT NULL,
                    run_seconds INTEGER NOT NULL,
                    tool_call_limit INTEGER NOT NULL,
                    default_execution_target_json TEXT NOT NULL DEFAULT '{}',
                    revision INTEGER NOT NULL DEFAULT 1,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS master_library_revisions (
                    id TEXT PRIMARY KEY,
                    kind TEXT NOT NULL,
                    item_id TEXT NOT NULL,
                    version TEXT NOT NULL,
                    action TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    snapshot_json TEXT NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS idx_master_library_revisions_item
                    ON master_library_revisions(kind, item_id);

                 CREATE TABLE IF NOT EXISTS project_agent_profile_links (
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    profile_id TEXT NOT NULL REFERENCES agent_profile_library(id) ON DELETE CASCADE,
                    is_default INTEGER NOT NULL DEFAULT 0,
                    source_group_id TEXT,
                    attachment_mode TEXT NOT NULL DEFAULT 'link',
                    destination_path TEXT,
                    source_fingerprint TEXT,
                    created_at TEXT NOT NULL,
                    PRIMARY KEY(project_id, profile_id)
                 );
                 CREATE TABLE IF NOT EXISTS agent_groups (
                    id TEXT PRIMARY KEY,
                    slug TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    kind TEXT NOT NULL DEFAULT 'custom',
                    state TEXT NOT NULL DEFAULT 'draft',
                    revision INTEGER NOT NULL DEFAULT 1,
                    category TEXT NOT NULL DEFAULT 'Custom',
                    portable_pack_id TEXT,
                    pack_version TEXT NOT NULL DEFAULT '1.0.0',
                    software_delivery INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS agent_group_agents (
                    group_id TEXT NOT NULL REFERENCES agent_groups(id) ON DELETE CASCADE,
                    source_kind TEXT NOT NULL,
                    source_id TEXT NOT NULL,
                    position INTEGER NOT NULL,
                    is_default INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY(group_id, source_kind, source_id)
                 );
                 CREATE TABLE IF NOT EXISTS agent_group_skills (
                    group_id TEXT NOT NULL REFERENCES agent_groups(id) ON DELETE CASCADE,
                    skill_id TEXT NOT NULL,
                    position INTEGER NOT NULL,
                    PRIMARY KEY(group_id, skill_id)
                 );
                 CREATE TABLE IF NOT EXISTS project_agent_group_skills (
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    group_id TEXT NOT NULL,
                    skill_id TEXT NOT NULL,
                    destination_path TEXT NOT NULL,
                    ownership TEXT NOT NULL,
                    fingerprint TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    PRIMARY KEY(project_id, skill_id)
                 );
                 CREATE TABLE IF NOT EXISTS agent_sessions (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    provider_id TEXT NOT NULL,
                    provider_session_ref TEXT NOT NULL,
                    execution_target_json TEXT NOT NULL DEFAULT '{}',
                    workflow_run_id TEXT,
                    workflow_participant_id TEXT,
                    environment_id TEXT NOT NULL DEFAULT '',
                    agent_profile_id TEXT,
                    agent_profile_name TEXT NOT NULL DEFAULT 'General',
                    agent_profile_role TEXT NOT NULL DEFAULT 'general',
                    agent_profile_description TEXT NOT NULL DEFAULT '',
                    agent_profile_instructions TEXT NOT NULL DEFAULT '',
                    available_skills_json TEXT NOT NULL DEFAULT '[]',
                    routing_lock_json TEXT,
                    sandbox_mode TEXT NOT NULL DEFAULT 'workspace-write',
                    requested_sandbox_mode TEXT NOT NULL DEFAULT 'workspace-write',
                    machine_permission_ceiling TEXT NOT NULL DEFAULT 'workspace-write',
                    approval_mode TEXT NOT NULL DEFAULT 'manual',
                    escalation_policy TEXT NOT NULL DEFAULT 'ask',
                    permission_clamp_reason TEXT,
                    context_file_limit INTEGER NOT NULL DEFAULT 8,
                    context_token_budget INTEGER NOT NULL DEFAULT 24000,
                    run_seconds INTEGER NOT NULL DEFAULT 1800,
                    tool_call_limit INTEGER NOT NULL DEFAULT 50,
                    state TEXT NOT NULL,
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    archived_at TEXT
                 );
                 CREATE TABLE IF NOT EXISTS task_runs (
                    id TEXT PRIMARY KEY,
                    session_id TEXT NOT NULL REFERENCES agent_sessions(id) ON DELETE CASCADE,
                    prompt TEXT NOT NULL,
                    assembled_prompt TEXT,
                    applied_skills_json TEXT NOT NULL DEFAULT '[]',
                    skill_check_enabled INTEGER NOT NULL DEFAULT 1,
                    web_research_mode TEXT NOT NULL DEFAULT 'disabled',
                    attachments_json TEXT NOT NULL DEFAULT '[]',
                    run_purpose TEXT NOT NULL DEFAULT 'standard',
                    state TEXT NOT NULL,
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    error_summary TEXT
                 );
                 CREATE TABLE IF NOT EXISTS definition_proposals (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    target_kind TEXT NOT NULL,
                    target_id TEXT,
                    base_revision INTEGER,
                    draft_fingerprint TEXT NOT NULL,
                    proposed_name TEXT NOT NULL,
                    proposed_description TEXT NOT NULL,
                    proposed_instructions TEXT NOT NULL,
                    rationale TEXT NOT NULL,
                    run_id TEXT NOT NULL REFERENCES task_runs(id) ON DELETE CASCADE,
                    state TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS ask_codex_history (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    project_name TEXT NOT NULL,
                    target_kind TEXT NOT NULL,
                    target_id TEXT,
                    target_name TEXT NOT NULL,
                    target_path TEXT,
                    question TEXT NOT NULL,
                    base_name TEXT NOT NULL DEFAULT '',
                    base_description TEXT NOT NULL DEFAULT '',
                    base_instructions TEXT NOT NULL DEFAULT '',
                    draft_fingerprint TEXT NOT NULL DEFAULT '',
                    proposed_name TEXT,
                    proposed_description TEXT,
                    proposed_instructions TEXT,
                    rationale TEXT,
                    session_id TEXT,
                    run_id TEXT,
                    proposal_id TEXT UNIQUE,
                    state TEXT NOT NULL,
                    error_summary TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS remote_sources (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    repository_url TEXT NOT NULL,
                    requested_ref TEXT NOT NULL,
                    resolved_commit TEXT NOT NULL,
                    selected_path TEXT NOT NULL,
                    quarantine_path TEXT NOT NULL,
                    inspection_json TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS delivery_workflows (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    environment_id TEXT NOT NULL REFERENCES environments(id),
                    name TEXT NOT NULL,
                    objective TEXT NOT NULL,
                    state TEXT NOT NULL,
                    retry_limit INTEGER NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    completed_at TEXT
                 );
                 CREATE TABLE IF NOT EXISTS workflow_steps (
                    id TEXT PRIMARY KEY,
                    workflow_id TEXT NOT NULL REFERENCES delivery_workflows(id) ON DELETE CASCADE,
                    position INTEGER NOT NULL,
                    role TEXT NOT NULL,
                    name TEXT NOT NULL,
                    instructions TEXT NOT NULL,
                    state TEXT NOT NULL,
                    session_id TEXT REFERENCES agent_sessions(id) ON DELETE SET NULL,
                    run_id TEXT REFERENCES task_runs(id) ON DELETE SET NULL,
                    retry_count INTEGER NOT NULL DEFAULT 0,
                    auto_continue INTEGER NOT NULL DEFAULT 0,
                    handoff_note TEXT,
                    started_at TEXT,
                    completed_at TEXT,
                    UNIQUE(workflow_id, position)
                 );
                 CREATE TABLE IF NOT EXISTS workflow_step_attempts (
                    id TEXT PRIMARY KEY,
                    step_id TEXT NOT NULL REFERENCES workflow_steps(id) ON DELETE CASCADE,
                    attempt INTEGER NOT NULL,
                    session_id TEXT NOT NULL REFERENCES agent_sessions(id) ON DELETE CASCADE,
                    run_id TEXT NOT NULL UNIQUE REFERENCES task_runs(id) ON DELETE CASCADE,
                    state TEXT NOT NULL,
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    UNIQUE(step_id, attempt)
                 );
                 CREATE TABLE IF NOT EXISTS workflow_templates (
                    id TEXT PRIMARY KEY,
                    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
                    slug TEXT NOT NULL,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    state TEXT NOT NULL DEFAULT 'active',
                    revision INTEGER NOT NULL DEFAULT 1,
                    phases_json TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    UNIQUE(project_id, slug)
                 );
                 CREATE TABLE IF NOT EXISTS collaboration_runs (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    environment_id TEXT NOT NULL REFERENCES environments(id),
                    template_slug TEXT NOT NULL,
                    template_revision INTEGER NOT NULL DEFAULT 1,
                    title TEXT NOT NULL DEFAULT '',
                    objective TEXT NOT NULL,
                    parent_run_id TEXT REFERENCES collaboration_runs(id) ON DELETE SET NULL,
                    continuation_brief TEXT,
                    state TEXT NOT NULL,
                    current_phase TEXT NOT NULL,
                    review_rounds INTEGER NOT NULL,
                    approval_policy TEXT NOT NULL,
                    finalizer_participant_id TEXT,
                    writer_participant_id TEXT,
                    context_snapshot_json TEXT NOT NULL DEFAULT '{}',
                    input_snapshot_json TEXT NOT NULL DEFAULT '[]',
                    error_summary TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    completed_at TEXT,
                    portable_state TEXT NOT NULL DEFAULT 'disabled',
                    portable_relative_path TEXT,
                    portable_content_sha256 TEXT,
                    portable_synced_at TEXT,
                    portable_error TEXT
                 );
                 CREATE TABLE IF NOT EXISTS collaboration_participants (
                    id TEXT PRIMARY KEY,
                    workflow_run_id TEXT NOT NULL REFERENCES collaboration_runs(id) ON DELETE CASCADE,
                    position INTEGER NOT NULL,
                    agent_profile_id TEXT NOT NULL,
                    agent_name TEXT NOT NULL,
                    agent_role TEXT NOT NULL,
                    agent_revision INTEGER NOT NULL,
                    execution_target_json TEXT NOT NULL,
                    effective_sandbox_mode TEXT NOT NULL DEFAULT 'read-only',
                    state TEXT NOT NULL,
                    session_id TEXT REFERENCES agent_sessions(id) ON DELETE SET NULL,
                    active_run_id TEXT REFERENCES task_runs(id) ON DELETE SET NULL,
                    completed_rounds INTEGER NOT NULL DEFAULT 0,
                    error_summary TEXT,
                    started_at TEXT,
                    completed_at TEXT,
                    UNIQUE(workflow_run_id, position)
                 );
                 CREATE TABLE IF NOT EXISTS workflow_artifacts (
                    id TEXT PRIMARY KEY,
                    workflow_run_id TEXT NOT NULL REFERENCES collaboration_runs(id) ON DELETE CASCADE,
                    participant_id TEXT REFERENCES collaboration_participants(id) ON DELETE CASCADE,
                    artifact_kind TEXT NOT NULL,
                    round INTEGER NOT NULL DEFAULT 0,
                    content TEXT NOT NULL,
                    content_sha256 TEXT NOT NULL,
                    source_run_id TEXT REFERENCES task_runs(id) ON DELETE SET NULL,
                    created_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS collaboration_events (
                    id TEXT PRIMARY KEY,
                    workflow_run_id TEXT NOT NULL REFERENCES collaboration_runs(id) ON DELETE CASCADE,
                    sequence INTEGER NOT NULL,
                    event_type TEXT NOT NULL,
                    phase TEXT NOT NULL,
                    round INTEGER NOT NULL DEFAULT 0,
                    participant_id TEXT REFERENCES collaboration_participants(id) ON DELETE SET NULL,
                    source_participant_id TEXT REFERENCES collaboration_participants(id) ON DELETE SET NULL,
                    target_participant_id TEXT REFERENCES collaboration_participants(id) ON DELETE SET NULL,
                    artifact_id TEXT REFERENCES workflow_artifacts(id) ON DELETE SET NULL,
                    source_run_id TEXT REFERENCES task_runs(id) ON DELETE SET NULL,
                    summary TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    UNIQUE(workflow_run_id, sequence)
                 );
                 CREATE TABLE IF NOT EXISTS scheduled_workflows (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    environment_id TEXT NOT NULL REFERENCES environments(id),
                    name TEXT NOT NULL,
                    objective TEXT NOT NULL,
                    retry_limit INTEGER NOT NULL,
                    approval_policy TEXT NOT NULL DEFAULT 'manual',
                    trigger_kind TEXT NOT NULL,
                    scheduled_at TEXT,
                    interval_minutes INTEGER,
                    depends_on_schedule_id TEXT REFERENCES scheduled_workflows(id) ON DELETE SET NULL,
                    state TEXT NOT NULL,
                    next_run_at TEXT,
                    last_evaluated_at TEXT,
                    last_trigger_ref TEXT,
                    last_condition_met INTEGER NOT NULL DEFAULT 0,
                    last_error TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS scheduled_workflow_runs (
                    id TEXT PRIMARY KEY,
                    schedule_id TEXT NOT NULL REFERENCES scheduled_workflows(id) ON DELETE CASCADE,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    environment_id TEXT NOT NULL REFERENCES environments(id),
                    state TEXT NOT NULL,
                    trigger_kind TEXT NOT NULL,
                    trigger_ref TEXT NOT NULL,
                    queued_at TEXT NOT NULL,
                    dispatched_at TEXT,
                    workflow_id TEXT REFERENCES delivery_workflows(id) ON DELETE SET NULL,
                    completed_at TEXT,
                    status_note TEXT,
                    UNIQUE(schedule_id, trigger_ref)
                 );
                 CREATE TABLE IF NOT EXISTS conversation_compressions (
                    id TEXT PRIMARY KEY,
                    session_id TEXT NOT NULL REFERENCES agent_sessions(id) ON DELETE CASCADE,
                    trigger TEXT NOT NULL,
                    state TEXT NOT NULL,
                    provider_item_ref TEXT,
                    requested_at TEXT NOT NULL,
                    started_at TEXT,
                    completed_at TEXT,
                    error_summary TEXT
                 );
                 CREATE TABLE IF NOT EXISTS agent_events (
                    id TEXT PRIMARY KEY,
                    run_id TEXT NOT NULL REFERENCES task_runs(id) ON DELETE CASCADE,
                    sequence INTEGER NOT NULL,
                    event_type TEXT NOT NULL,
                    payload TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    UNIQUE(run_id, sequence)
                 );
                 CREATE TABLE IF NOT EXISTS approvals (
                    id TEXT PRIMARY KEY,
                    session_id TEXT NOT NULL DEFAULT '',
                    run_id TEXT NOT NULL REFERENCES task_runs(id) ON DELETE CASCADE,
                    event_id TEXT NOT NULL REFERENCES agent_events(id) ON DELETE CASCADE,
                    provider_request_id TEXT NOT NULL,
                    action_type TEXT NOT NULL,
                    summary TEXT NOT NULL,
                    state TEXT NOT NULL,
                    requested_at TEXT NOT NULL,
                    resolved_at TEXT,
                    resolution_source TEXT,
                    resolution_rule TEXT,
                    resolution_reason TEXT,
                    effective_sandbox_mode TEXT NOT NULL DEFAULT '',
                    UNIQUE(run_id, provider_request_id)
                 );
                 CREATE TABLE IF NOT EXISTS usage_records (
                    run_id TEXT PRIMARY KEY REFERENCES task_runs(id) ON DELETE CASCADE,
                    input_tokens INTEGER,
                    output_tokens INTEGER,
                    cached_tokens INTEGER,
                    cache_write_tokens INTEGER,
                    reasoning_output_tokens INTEGER,
                    total_tokens INTEGER,
                    context_tokens INTEGER,
                    tool_calls INTEGER NOT NULL DEFAULT 0,
                    accounting_scope TEXT NOT NULL DEFAULT 'legacy',
                    accounting_version TEXT NOT NULL DEFAULT '1',
                    calculated_cost_usd_micros INTEGER,
                    provider_cost_usd_micros INTEGER,
                    provider_credits_micros INTEGER,
                    routing_savings_usd_micros INTEGER,
                    cache_savings_usd_micros INTEGER,
                    cost_source TEXT NOT NULL DEFAULT 'legacy',
                    rate_card_version TEXT,
                    finalization_state TEXT NOT NULL DEFAULT 'legacy',
                    updated_at TEXT,
                    metadata TEXT NOT NULL DEFAULT '{}'
                 );
                 CREATE TABLE IF NOT EXISTS routing_decisions (
                    run_id TEXT PRIMARY KEY REFERENCES task_runs(id) ON DELETE CASCADE,
                    policy_version TEXT NOT NULL,
                    requested_override TEXT,
                    recommended_tier TEXT NOT NULL,
                    resolved_tier TEXT NOT NULL,
                    model_id TEXT,
                    model_display_name TEXT NOT NULL,
                    effort TEXT,
                    baseline_model_id TEXT,
                    baseline_model_display_name TEXT,
                    reasons_json TEXT NOT NULL,
                    routing_available INTEGER NOT NULL,
                    rerouted_from_model_id TEXT,
                    rerouted_to_model_id TEXT,
                    reroute_reason TEXT,
                    catalog_revision TEXT NOT NULL,
                    created_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS session_usage_snapshots (
                    session_id TEXT PRIMARY KEY REFERENCES agent_sessions(id) ON DELETE CASCADE,
                    estimated_usd_micros INTEGER,
                    estimated_credits_micros INTEGER,
                    raw_breakdown TEXT NOT NULL DEFAULT '{}',
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS project_decisions (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    category TEXT NOT NULL,
                    summary TEXT NOT NULL,
                    state TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS project_indexes (
                    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
                    revision TEXT NOT NULL,
                    indexed_at TEXT NOT NULL,
                    total_files INTEGER NOT NULL,
                    total_bytes INTEGER NOT NULL,
                    truncated INTEGER NOT NULL DEFAULT 0,
                    files_json TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS environment_indexes (
                    environment_id TEXT PRIMARY KEY REFERENCES environments(id) ON DELETE CASCADE,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    revision TEXT NOT NULL,
                    indexed_at TEXT NOT NULL,
                    total_files INTEGER NOT NULL,
                    total_bytes INTEGER NOT NULL,
                    truncated INTEGER NOT NULL DEFAULT 0,
                    files_json TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS context_audits (
                    id TEXT PRIMARY KEY,
                    run_id TEXT NOT NULL UNIQUE REFERENCES task_runs(id) ON DELETE CASCADE,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    index_revision TEXT NOT NULL,
                    strategy TEXT NOT NULL,
                    selection_json TEXT NOT NULL,
                    created_at TEXT NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS sessions_project_idx
                    ON agent_sessions(project_id, started_at DESC);
                 CREATE INDEX IF NOT EXISTS environments_project_idx
                    ON environments(project_id, state, created_at);
                 CREATE INDEX IF NOT EXISTS profiles_project_idx
                    ON agent_profiles(project_id, role);
                 CREATE INDEX IF NOT EXISTS agent_library_links_project_idx
                    ON project_agent_profile_links(project_id, profile_id);
                 CREATE INDEX IF NOT EXISTS runs_session_idx
                    ON task_runs(session_id, started_at DESC);
                 CREATE INDEX IF NOT EXISTS definition_proposals_project_idx
                    ON definition_proposals(project_id, created_at DESC);
                 CREATE INDEX IF NOT EXISTS ask_codex_history_created_idx
                    ON ask_codex_history(created_at DESC);
                 CREATE INDEX IF NOT EXISTS ask_codex_history_project_idx
                    ON ask_codex_history(project_id, created_at DESC);
                 CREATE INDEX IF NOT EXISTS remote_sources_project_idx
                    ON remote_sources(project_id, created_at DESC);
                 CREATE INDEX IF NOT EXISTS workflows_project_idx
                    ON delivery_workflows(project_id, created_at DESC);
                 CREATE INDEX IF NOT EXISTS workflow_steps_workflow_idx
                    ON workflow_steps(workflow_id, position);
                 CREATE UNIQUE INDEX IF NOT EXISTS workflow_steps_run_idx
                    ON workflow_steps(run_id) WHERE run_id IS NOT NULL;
                 CREATE INDEX IF NOT EXISTS workflow_attempts_step_idx
                    ON workflow_step_attempts(step_id, attempt);
                 CREATE INDEX IF NOT EXISTS schedules_project_idx
                    ON scheduled_workflows(project_id, created_at DESC);
                 CREATE INDEX IF NOT EXISTS schedules_due_idx
                    ON scheduled_workflows(state, next_run_at);
                 CREATE INDEX IF NOT EXISTS scheduled_runs_project_idx
                    ON scheduled_workflow_runs(project_id, queued_at DESC);
                 CREATE INDEX IF NOT EXISTS scheduled_runs_schedule_idx
                    ON scheduled_workflow_runs(schedule_id, queued_at DESC);
                 CREATE INDEX IF NOT EXISTS compressions_session_idx
                    ON conversation_compressions(session_id, requested_at DESC);
                 CREATE INDEX IF NOT EXISTS events_run_idx
                    ON agent_events(run_id, sequence);
                 CREATE INDEX IF NOT EXISTS context_audits_project_idx
                    ON context_audits(project_id, created_at DESC);
                 CREATE INDEX IF NOT EXISTS environment_indexes_project_idx
                    ON environment_indexes(project_id, indexed_at DESC);
                 CREATE INDEX IF NOT EXISTS project_decisions_project_idx
                    ON project_decisions(project_id, state, updated_at DESC);",
            )
            .map_err(|error| format!("Could not initialize local project history: {error}"))?;
        quality::initialize(connection)?;
        ensure_project_workspace_kind(connection)?;
        checkpoint("ensure_project_workspace_kind")?;
        ensure_project_detached_column(connection)?;
        checkpoint("ensure_project_detached_column")?;
        ensure_environment_schema(connection)?;
        checkpoint("ensure_environment_schema")?;
        ensure_portable_memory_schema(connection)?;
        checkpoint("ensure_portable_memory_schema")?;
        backfill_primary_environment_indexes(connection)?;
        checkpoint("backfill_primary_environment_indexes")?;
        ensure_agent_group_schema(connection)?;
        checkpoint("ensure_agent_group_schema")?;
        ensure_agent_profile_management_columns(connection)?;
        checkpoint("ensure_agent_profile_management_columns")?;
        ensure_agent_execution_target_columns(connection)?;
        checkpoint("ensure_agent_execution_target_columns")?;
        migrate_custom_profiles_to_library(connection)?;
        checkpoint("migrate_custom_profiles_to_library")?;
        ensure_agent_session_profile_columns(connection)?;
        checkpoint("ensure_agent_session_profile_columns")?;
        ensure_agent_session_execution_columns(connection)?;
        checkpoint("ensure_agent_session_execution_columns")?;
        ensure_agent_session_permission_columns(connection)?;
        checkpoint("ensure_agent_session_permission_columns")?;
        ensure_execution_environment_columns(connection)?;
        checkpoint("ensure_execution_environment_columns")?;
        ensure_approval_resolution_columns(connection)?;
        checkpoint("ensure_approval_resolution_columns")?;
        ensure_agent_session_archive_column(connection)?;
        checkpoint("ensure_agent_session_archive_column")?;
        ensure_task_run_attachment_column(connection)?;
        checkpoint("ensure_task_run_attachment_column")?;
        ensure_task_run_purpose_column(connection)?;
        checkpoint("ensure_task_run_purpose_column")?;
        ensure_workflow_step_auto_continue_column(connection)?;
        checkpoint("ensure_workflow_step_auto_continue_column")?;
        ensure_scheduled_workflow_approval_policy(connection)?;
        checkpoint("ensure_scheduled_workflow_approval_policy")?;
        ensure_prompt_intelligence_columns(connection)?;
        checkpoint("ensure_prompt_intelligence_columns")?;
        ensure_task_run_web_research_column(connection)?;
        checkpoint("ensure_task_run_web_research_column")?;
        ensure_usage_accounting_columns(connection)?;
        checkpoint("ensure_usage_accounting_columns")?;
        backfill_last_turn_usage(connection)?;
        checkpoint("backfill_last_turn_usage")?;
        backfill_ask_codex_history(connection)?;
        checkpoint("backfill_ask_codex_history")?;
        seed_software_development_group(connection)?;
        checkpoint("seed_software_development_group")?;
        migrate_existing_projects_to_software_group(connection)?;
        checkpoint("migrate_existing_projects_to_software_group")?;

        Ok(())
    }

    pub fn bootstrap(&self) -> Result<BootstrapState, String> {
        Ok(BootstrapState {
            projects: self.list_projects()?,
            selected_project_id: self.selected_project_id()?,
            skill_library_roots: self.skill_library_roots()?,
        })
    }

    pub(crate) fn workspace_mode(&self) -> Result<WorkspaceMode, String> {
        let connection = self.lock()?;
        let stored = connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [WORKSPACE_MODE_SETTING],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        Ok(WorkspaceMode::from_storage(stored.as_deref()))
    }

    pub(crate) fn save_workspace_mode(&self, mode: WorkspaceMode) -> Result<(), String> {
        let connection = self.lock()?;
        if mode == WorkspaceMode::Manager {
            let running: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM collaboration_runs WHERE state = 'running')",
                    [],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if running {
                return Err(
                    "Wait for the active collaboration before switching to Manager mode.".into(),
                );
            }
        }
        connection
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![WORKSPACE_MODE_SETTING, mode.as_storage_str()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub(crate) fn is_workflow_session(&self, session_id: &str) -> Result<bool, String> {
        self.lock()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM quality_stage_sessions WHERE session_id = ?1)
                     OR EXISTS(SELECT 1 FROM agent_sessions WHERE id = ?1 AND workflow_run_id IS NOT NULL)
                     OR EXISTS(SELECT 1 FROM collaboration_participants WHERE session_id = ?1)
                     OR EXISTS(SELECT 1 FROM workflow_steps WHERE session_id = ?1)",
                [session_id],
                |row| row.get(0),
            )
            .map_err(db_error)
    }

    pub fn skill_library_roots(&self) -> Result<Vec<String>, String> {
        let connection = self.lock()?;
        let stored = connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [SKILL_LIBRARY_ROOTS_SETTING],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        let Some(stored) = stored else {
            return Ok(Vec::new());
        };
        let roots = serde_json::from_str::<Vec<String>>(&stored).unwrap_or_default();
        Ok(roots
            .into_iter()
            .map(|root| root.trim().to_string())
            .filter(|root| !root.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .take(9)
            .collect())
    }

    pub fn save_skill_library_roots(&self, roots: &[String]) -> Result<(), String> {
        let roots = roots
            .iter()
            .map(|root| root.trim().to_string())
            .filter(|root| !root.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .take(9)
            .collect::<Vec<_>>();
        let value = serde_json::to_string(&roots)
            .map_err(|error| format!("Could not save the skill library folders: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![SKILL_LIBRARY_ROOTS_SETTING, value],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn openai_compatible_connections(
        &self,
    ) -> Result<Vec<OpenAICompatibleConnectionRecord>, String> {
        let connection = self.lock()?;
        let stored = connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [OPENAI_COMPATIBLE_CONNECTIONS_SETTING],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(stored) = stored {
            let records = serde_json::from_str::<Vec<OpenAICompatibleConnectionRecord>>(&stored)
                .map_err(|error| {
                    format!("Saved OpenAI-compatible connections are invalid: {error}")
                })?;
            if !records.is_empty() {
                return Ok(records);
            }
        }
        let legacy_name = connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [OPENAI_COMPATIBLE_NAME_SETTING],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        let legacy_url = connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [OPENAI_COMPATIBLE_BASE_URL_SETTING],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        Ok(match (legacy_name, legacy_url) {
            (Some(name), Some(base_url)) => vec![OpenAICompatibleConnectionRecord {
                id: providers::OPENAI_COMPATIBLE_CONNECTION_ID.to_string(),
                name,
                base_url,
            }],
            _ => Vec::new(),
        })
    }

    pub fn save_openai_compatible_connection(
        &self,
        id: Option<&str>,
        name: &str,
        base_url: &str,
    ) -> Result<OpenAICompatibleConnectionRecord, String> {
        let mut records = self.openai_compatible_connections()?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let id = id
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if records.len() == 1 && records[0].id == providers::OPENAI_COMPATIBLE_CONNECTION_ID
                {
                    records[0].id.clone()
                } else {
                    format!("openai-compatible-{}", Uuid::new_v4())
                }
            });
        let record = OpenAICompatibleConnectionRecord {
            id: id.clone(),
            name: name.to_string(),
            base_url: base_url.to_string(),
        };
        if let Some(existing) = records.iter_mut().find(|current| current.id == id) {
            *existing = record.clone();
        } else {
            records.push(record.clone());
        }
        let value = serde_json::to_string(&records).map_err(|error| error.to_string())?;
        transaction
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![OPENAI_COMPATIBLE_CONNECTIONS_SETTING, value],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error).map(|_| record)
    }

    pub fn project_recommendation_preferences(
        &self,
        project_id: &str,
    ) -> Result<Option<ProjectRecommendationPreferences>, String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        let stored = connection
            .query_row(
                "SELECT schema_version, preferences_json
                 FROM project_recommendation_preferences WHERE project_id = ?1",
                [project_id],
                |row| Ok((row.get::<_, u32>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(db_error)?;
        let Some((schema_version, encoded)) = stored else {
            return Ok(None);
        };
        if schema_version != 1 {
            return Err(format!(
                "Project recommendation preferences use unsupported schema version {schema_version}."
            ));
        }
        let preferences = serde_json::from_str::<ProjectRecommendationPreferences>(&encoded)
            .map_err(|error| format!("Project recommendation preferences are invalid: {error}"))?;
        validate_project_recommendation_preferences(&preferences)?;
        Ok(Some(preferences))
    }

    pub fn save_project_recommendation_preferences(
        &self,
        project_id: &str,
        preferences: &ProjectRecommendationPreferences,
    ) -> Result<ProjectRecommendationPreferences, String> {
        self.get_project(project_id)?;
        validate_project_recommendation_preferences(preferences)?;
        let encoded = serde_json::to_string(preferences)
            .map_err(|error| format!("Could not encode recommendation preferences: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO project_recommendation_preferences(
                    project_id, schema_version, preferences_json, updated_at
                 ) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(project_id) DO UPDATE SET
                    schema_version = excluded.schema_version,
                    preferences_json = excluded.preferences_json,
                    updated_at = excluded.updated_at",
                params![project_id, preferences.schema_version, encoded, now()],
            )
            .map_err(db_error)?;
        Ok(preferences.clone())
    }

    pub fn clear_project_recommendation_preferences(&self, project_id: &str) -> Result<(), String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        connection
            .execute(
                "DELETE FROM project_recommendation_preferences WHERE project_id = ?1",
                [project_id],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn max_live_sessions(&self) -> Result<u8, String> {
        let connection = self.lock()?;
        let current = connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [MAX_LIVE_SESSIONS_SETTING],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        let value = match current {
            Some(value) => Some(value),
            None => {
                let legacy = connection
                    .query_row(
                        "SELECT value FROM settings WHERE key = ?1",
                        [LEGACY_MAX_LIVE_PROJECTS_SETTING],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(db_error)?;
                if let Some(value) = legacy.as_ref().and_then(|value| value.parse::<u8>().ok())
                    && (MIN_LIVE_SESSIONS..=MAX_LIVE_SESSIONS).contains(&value)
                {
                    connection
                        .execute(
                            "INSERT OR IGNORE INTO settings(key, value) VALUES(?1, ?2)",
                            params![MAX_LIVE_SESSIONS_SETTING, value.to_string()],
                        )
                        .map_err(db_error)?;
                }
                legacy
            }
        };
        Ok(value
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|value| (MIN_LIVE_SESSIONS..=MAX_LIVE_SESSIONS).contains(value))
            .unwrap_or(DEFAULT_MAX_LIVE_SESSIONS))
    }

    pub fn set_max_live_sessions(&self, value: u8) -> Result<(), String> {
        if !(MIN_LIVE_SESSIONS..=MAX_LIVE_SESSIONS).contains(&value) {
            return Err(format!(
                "Live sessions must be between {MIN_LIVE_SESSIONS} and {MAX_LIVE_SESSIONS}."
            ));
        }
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![MAX_LIVE_SESSIONS_SETTING, value.to_string()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn machine_permission_ceiling(&self) -> Result<SandboxLevel, String> {
        let connection = self.lock()?;
        let stored = connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [permissions::MACHINE_CEILING_SETTING],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        stored
            .as_deref()
            .map(SandboxLevel::from_storage)
            .transpose()
            .map(|value| value.unwrap_or(SandboxLevel::WorkspaceWrite))
    }

    pub fn set_machine_permission_ceiling(&self, ceiling: SandboxLevel) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![
                    permissions::MACHINE_CEILING_SETTING,
                    ceiling.as_storage_str()
                ],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn cli_install_path(&self) -> Result<Option<String>, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [CLI_INSTALL_PATH_SETTING],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)
    }

    pub fn set_cli_install_path(&self, path: Option<&str>) -> Result<(), String> {
        let connection = self.lock()?;
        if let Some(path) = path {
            connection
                .execute(
                    "INSERT INTO settings(key, value) VALUES(?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![CLI_INSTALL_PATH_SETTING, path],
                )
                .map_err(db_error)?;
        } else {
            connection
                .execute(
                    "DELETE FROM settings WHERE key = ?1",
                    [CLI_INSTALL_PATH_SETTING],
                )
                .map_err(db_error)?;
        }
        Ok(())
    }

    pub fn list_environments(&self, project_id: &str) -> Result<Vec<Environment>, String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, project_id, name, kind, workspace_path, base_commit, branch, state,
                        created_at, updated_at, archived_at, removed_at, last_error
                 FROM environments WHERE project_id = ?1
                 ORDER BY kind = 'primary' DESC, created_at",
            )
            .map_err(db_error)?;
        statement
            .query_map([project_id], environment_from_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)
    }

    pub fn get_environment(&self, environment_id: &str) -> Result<Environment, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, project_id, name, kind, workspace_path, base_commit, branch, state,
                        created_at, updated_at, archived_at, removed_at, last_error
                 FROM environments WHERE id = ?1",
                [environment_id],
                environment_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected environment is no longer available.".to_string())
    }

    pub fn primary_environment(&self, project_id: &str) -> Result<Environment, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, project_id, name, kind, workspace_path, base_commit, branch, state,
                        created_at, updated_at, archived_at, removed_at, last_error
                 FROM environments WHERE project_id = ?1 AND kind = 'primary'",
                [project_id],
                environment_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "This project does not have a primary environment.".to_string())
    }

    pub fn insert_environment(&self, environment: &Environment) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO environments(
                    id, project_id, name, kind, workspace_path, base_commit, branch, state,
                    created_at, updated_at, archived_at, removed_at, last_error
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    environment.id,
                    environment.project_id,
                    environment.name,
                    environment_kind_text(environment.kind),
                    environment.workspace_path,
                    environment.base_commit,
                    environment.branch,
                    environment_state_text(environment.state),
                    environment.created_at,
                    environment.updated_at,
                    environment.archived_at,
                    environment.removed_at,
                    environment.last_error,
                ],
            )
            .map_err(|error| format!("The environment record could not be created: {error}"))?;
        Ok(())
    }

    pub fn set_environment_state(
        &self,
        environment_id: &str,
        state: EnvironmentState,
        error: Option<&str>,
    ) -> Result<Environment, String> {
        let timestamp = now();
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE environments
                 SET state = ?2, updated_at = ?3,
                     archived_at = CASE WHEN ?2 = 'archived' THEN ?3 ELSE archived_at END,
                     removed_at = CASE WHEN ?2 = 'removed' THEN ?3 ELSE removed_at END,
                     last_error = ?4
                 WHERE id = ?1",
                params![
                    environment_id,
                    environment_state_text(state),
                    timestamp,
                    error
                ],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The selected environment is no longer available.".to_string());
        }
        drop(connection);
        self.get_environment(environment_id)
    }

    pub fn environment_has_live_sessions(&self, environment_id: &str) -> Result<bool, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM agent_sessions
                    WHERE environment_id = ?1 AND ended_at IS NULL AND archived_at IS NULL
                 )",
                [environment_id],
                |row| row.get(0),
            )
            .map_err(db_error)
    }

    pub fn environment_blocking_references(
        &self,
        environment_id: &str,
    ) -> Result<Vec<String>, String> {
        let connection = self.lock()?;
        let checks = [
            (
                "live sessions",
                "SELECT EXISTS(SELECT 1 FROM agent_sessions WHERE environment_id = ?1 AND ended_at IS NULL AND archived_at IS NULL)",
            ),
            (
                "active delivery workflows",
                "SELECT EXISTS(SELECT 1 FROM delivery_workflows WHERE environment_id = ?1 AND state = 'active')",
            ),
            (
                "active collaboration runs",
                "SELECT EXISTS(SELECT 1 FROM collaboration_runs WHERE environment_id = ?1 AND state IN ('running', 'awaiting-writer', 'applying'))",
            ),
            (
                "queued scheduled runs",
                "SELECT EXISTS(SELECT 1 FROM scheduled_workflow_runs WHERE environment_id = ?1 AND state IN ('pending', 'dispatched'))",
            ),
            (
                "scheduled workflows",
                "SELECT EXISTS(SELECT 1 FROM scheduled_workflows WHERE environment_id = ?1)",
            ),
        ];
        let mut blockers = Vec::new();
        for (label, sql) in checks {
            let exists: bool = connection
                .query_row(sql, [environment_id], |row| row.get(0))
                .map_err(db_error)?;
            if exists {
                blockers.push(label.to_string());
            }
        }
        Ok(blockers)
    }

    pub fn list_projects(&self) -> Result<Vec<Project>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, name, workspace_path, workspace_kind, branch, is_dirty, created_at,
                        MAX(
                            projects.updated_at,
                            COALESCE((
                                SELECT MAX(COALESCE(agent_sessions.ended_at, agent_sessions.started_at))
                                FROM agent_sessions WHERE agent_sessions.project_id = projects.id
                            ), projects.updated_at),
                            COALESCE((
                                SELECT MAX(COALESCE(task_runs.ended_at, task_runs.started_at))
                                FROM task_runs
                                JOIN agent_sessions ON agent_sessions.id = task_runs.session_id
                                WHERE agent_sessions.project_id = projects.id
                            ), projects.updated_at),
                            COALESCE((
                                SELECT MAX(agent_events.created_at)
                                FROM agent_events
                                JOIN task_runs ON task_runs.id = agent_events.run_id
                                JOIN agent_sessions ON agent_sessions.id = task_runs.session_id
                                WHERE agent_sessions.project_id = projects.id
                            ), projects.updated_at),
                            COALESCE((
                                SELECT MAX(collaboration_runs.updated_at)
                                FROM collaboration_runs
                                WHERE collaboration_runs.project_id = projects.id
                            ), projects.updated_at)
                        ) AS updated_at,
                        default_provider_id, setup_state, primary_agent_group_id,
                        applied_agent_group_revision, applied_agent_group_snapshot, skill_scope_mode
                 FROM projects
                 WHERE detached_at IS NULL
                 ORDER BY updated_at DESC",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([], project_from_row)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    pub fn get_project(&self, project_id: &str) -> Result<Project, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, name, workspace_path, workspace_kind, branch, is_dirty, created_at,
                        updated_at, default_provider_id, setup_state, primary_agent_group_id,
                        applied_agent_group_revision, applied_agent_group_snapshot, skill_scope_mode
                 FROM projects WHERE id = ?1",
                [project_id],
                project_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected project is no longer available.".to_string())
    }

    pub fn project_is_detached(&self, project_id: &str) -> Result<bool, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT detached_at IS NOT NULL FROM projects WHERE id = ?1",
                [project_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected project is no longer available.".to_string())
    }

    pub fn project_storage_summary(
        &self,
        project_id: &str,
    ) -> Result<ProjectStorageSummary, String> {
        let connection = self.lock()?;
        project_storage_summary(&connection, project_id)
    }

    pub fn list_detached_projects(&self) -> Result<Vec<ProjectStorageSummary>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id FROM projects
                 WHERE detached_at IS NOT NULL
                 ORDER BY detached_at DESC",
            )
            .map_err(db_error)?;
        let ids = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        drop(statement);
        ids.iter()
            .map(|project_id| project_storage_summary(&connection, project_id))
            .collect()
    }

    pub fn get_creator_prompt(
        &self,
        project_id: &str,
        kind: &str,
    ) -> Result<Option<String>, String> {
        let key = creator_prompt_key(project_id, kind);
        let connection = self.lock()?;
        connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
            .map_err(db_error)
    }

    pub fn save_creator_prompt(
        &self,
        project_id: &str,
        kind: &str,
        prompt: &str,
    ) -> Result<(), String> {
        let key = creator_prompt_key(project_id, kind);
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, prompt],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn delete_creator_prompt(&self, project_id: &str, kind: &str) -> Result<(), String> {
        let key = creator_prompt_key(project_id, kind);
        let connection = self.lock()?;
        connection
            .execute("DELETE FROM settings WHERE key = ?1", [key])
            .map_err(db_error)?;
        Ok(())
    }

    pub fn set_project_default_provider(
        &self,
        project_id: &str,
        provider_id: &str,
    ) -> Result<Project, String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE projects SET default_provider_id = ?2, updated_at = ?3 WHERE id = ?1",
                params![project_id, provider_id, now()],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_project(project_id)
    }

    pub fn list_agent_groups(&self, include_archived: bool) -> Result<Vec<AgentGroup>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id FROM agent_groups
                 WHERE ?1 = 1 OR state != 'archived'
                 ORDER BY CASE kind WHEN 'builtin' THEN 0 ELSE 1 END, name COLLATE NOCASE",
            )
            .map_err(db_error)?;
        let ids = statement
            .query_map([include_archived], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        ids.iter()
            .map(|id| agent_group_from_connection(&connection, id))
            .collect()
    }

    pub fn get_agent_group(&self, group_id: &str) -> Result<AgentGroup, String> {
        let connection = self.lock()?;
        agent_group_from_connection(&connection, group_id)
    }

    pub fn project_connection_records(
        &self,
        project_id: &str,
    ) -> Result<
        (
            Vec<(String, Option<String>, Option<String>)>,
            Vec<(String, String, String)>,
        ),
        String,
    > {
        let connection = self.lock()?;
        let mut agents = connection.prepare("SELECT profile_id, source_group_id, destination_path FROM project_agent_profile_links WHERE project_id = ?1").map_err(db_error)?;
        let agents = agents
            .query_map([project_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        let mut skills = connection.prepare("SELECT skill_id, destination_path, ownership FROM project_agent_group_skills WHERE project_id = ?1").map_err(db_error)?;
        let skills = skills
            .query_map([project_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        Ok((agents, skills))
    }

    pub fn ensure_project_connections_idle(&self, project_id: &str) -> Result<(), String> {
        let connection = self.lock()?;
        if project_has_active_work(&connection, project_id)? {
            return Err("End active project work before removing a connection.".into());
        }
        Ok(())
    }

    /// Resolve the project-owned snapshot, falling back only for older project records.
    pub fn applied_project_team(&self, project_id: &str) -> Result<Option<AgentGroup>, String> {
        let project = self.get_project(project_id)?;
        let Some(group_id) = project.primary_agent_group_id else {
            return Ok(None);
        };
        if let Some(snapshot) = project.applied_agent_group_snapshot {
            if let Ok(group) = serde_json::from_str::<AgentGroup>(&snapshot) {
                if group.id == group_id {
                    return Ok(Some(group));
                }
            }
        }
        self.get_agent_group(&group_id).map(Some)
    }

    /// Disconnect one member without editing the shared library team or profile.
    /// File cleanup is performed by the removal command before this transaction.
    pub fn remove_project_connection(
        &self,
        project_id: &str,
        kind: &str,
        id: &str,
        migrate_legacy_skills: bool,
    ) -> Result<Project, String> {
        if !matches!(kind, "agent" | "skill") {
            return Err("Choose an agent or skill connection.".into());
        }
        let mut group = self.applied_project_team(project_id)?;
        let profiles = self.list_agent_profiles(project_id)?;
        let profile = profiles.iter().find(|profile| profile.id == id);
        if let Some(group) = &mut group {
            if kind == "agent" {
                group.agents.retain(|member| {
                    member.source_id != id
                        && !profile.is_some_and(|profile| {
                            member.source_kind == "builtin-role" && member.source_id == profile.role
                        })
                });
                // A removed lead must not leave a dangling default in the remaining team.
                if !group.agents.iter().any(|member| member.is_default) {
                    if let Some(member) = group.agents.first_mut() {
                        member.is_default = true;
                    }
                }
                group.valid =
                    !group.agents.is_empty() && group.agents.iter().all(|member| member.available);
                group.software_delivery = group.software_delivery
                    && ["architect", "builder", "reviewer", "tester"]
                        .iter()
                        .all(|role| {
                            group.agents.iter().any(|member| {
                                member.source_kind == "builtin-role" && member.source_id == *role
                            })
                        });
            } else {
                group.skills.retain(|member| member.skill_id != id);
            }
        }
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        if project_has_active_work(&transaction, project_id)? {
            return Err("End active project work before removing a connection.".into());
        }
        if kind == "agent" {
            transaction.execute("DELETE FROM project_agent_profile_links WHERE project_id = ?1 AND profile_id = ?2", params![project_id, id]).map_err(db_error)?;
            transaction
                .execute(
                    "UPDATE agent_profiles SET is_default = 0 WHERE project_id = ?1 AND id = ?2",
                    params![project_id, id],
                )
                .map_err(db_error)?;
            if let Some(default) = group
                .as_ref()
                .and_then(|team| team.agents.iter().find(|member| member.is_default))
            {
                if default.source_kind == "builtin-role" {
                    transaction.execute("UPDATE agent_profiles SET is_default = (role = ?2) WHERE project_id = ?1", params![project_id, default.source_id]).map_err(db_error)?;
                } else {
                    transaction.execute("UPDATE project_agent_profile_links SET is_default = (profile_id = ?2) WHERE project_id = ?1", params![project_id, default.source_id]).map_err(db_error)?;
                }
            }
        } else {
            transaction.execute("DELETE FROM project_agent_group_skills WHERE project_id = ?1 AND skill_id = ?2", params![project_id, id]).map_err(db_error)?;
        }
        let previous_snapshot = self_snapshot_from_transaction(&transaction, project_id)?;
        let snapshot = group
            .map(|group| {
                let mut value = serde_json::to_value(&group).map_err(|error| error.to_string())?;
                if let Some(files) = previous_snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.get("projectOwnedAgentFiles"))
                {
                    value["projectOwnedAgentFiles"] = files.clone();
                }
                serde_json::to_string(&value).map_err(|error| error.to_string())
            })
            .transpose()?;
        transaction.execute("UPDATE projects SET applied_agent_group_snapshot = ?2, updated_at = ?3 WHERE id = ?1", params![project_id, snapshot, now()]).map_err(db_error)?;
        if migrate_legacy_skills {
            transaction
                .execute(
                    "UPDATE projects SET skill_scope_mode = 'group' WHERE id = ?1",
                    [project_id],
                )
                .map_err(db_error)?;
        }
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_project(project_id)
    }

    pub fn continue_without_agent_group(&self, project_id: &str) -> Result<Project, String> {
        self.get_project(project_id)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        if project_has_active_work(&transaction, project_id)? {
            return Err(
                "End active project work before continuing without an Agent Team.".to_string(),
            );
        }
        transaction
            .execute(
                "DELETE FROM project_agent_profile_links
                 WHERE project_id = ?1 AND source_group_id IS NOT NULL",
                [project_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE agent_profiles SET is_default = 0 WHERE project_id = ?1",
                [project_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "DELETE FROM project_agent_group_skills WHERE project_id = ?1",
                [project_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE projects SET setup_state = 'ready', primary_agent_group_id = NULL,
                    applied_agent_group_revision = NULL, applied_agent_group_snapshot = NULL,
                    skill_scope_mode = 'group', updated_at = ?2 WHERE id = ?1",
                params![project_id, now()],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_project(project_id)
    }

    pub fn set_agent_group_pack_metadata(
        &self,
        group_id: &str,
        pack_id: &str,
        pack_version: &str,
        category: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE agent_groups SET portable_pack_id = ?2, pack_version = ?3, category = ?4 WHERE id = ?1",
                params![group_id, pack_id, pack_version, category],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The selected Agent Team is no longer available.".to_string());
        }
        Ok(())
    }

    pub fn create_agent_group(&self, draft: &AgentGroupDraft) -> Result<AgentGroup, String> {
        validate_agent_group_draft(draft)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        validate_agent_group_sources(&transaction, draft)?;
        let id = Uuid::new_v4().to_string();
        let slug = unique_agent_group_slug(&transaction, &slugify(&draft.name), None)?;
        let state = if draft.agents.iter().any(|agent| agent.is_default) {
            "active"
        } else {
            "draft"
        };
        let timestamp = now();
        transaction
            .execute(
                "INSERT INTO agent_groups(
                    id, slug, name, description, kind, state, revision, category, portable_pack_id,
                    pack_version, software_delivery, created_at, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, 'custom', ?5, 1, ?6, ?7, ?8, 0, ?9, ?9)",
                params![
                    id,
                    slug,
                    draft.name.trim(),
                    draft.description.trim(),
                    state,
                    if draft.category.trim().is_empty() {
                        "Custom"
                    } else {
                        draft.category.trim()
                    },
                    Uuid::new_v4().to_string(),
                    if draft.pack_version.trim().is_empty() {
                        "1.0.0"
                    } else {
                        draft.pack_version.trim()
                    },
                    timestamp
                ],
            )
            .map_err(db_error)?;
        replace_agent_group_members(&transaction, &id, draft)?;
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_agent_group(&id)
    }

    pub fn update_agent_group(
        &self,
        group_id: &str,
        expected_revision: i64,
        draft: &AgentGroupDraft,
    ) -> Result<AgentGroup, String> {
        validate_agent_group_draft(draft)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        validate_agent_group_sources(&transaction, draft)?;
        let (kind, revision): (String, i64) = transaction
            .query_row(
                "SELECT kind, revision FROM agent_groups WHERE id = ?1",
                [group_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected Agent Team is no longer available.".to_string())?;
        if kind == "builtin" {
            return Err("The built-in Software Development team is protected. Duplicate it to customize it.".to_string());
        }
        if revision != expected_revision {
            return Err(
                "This Agent Team changed since it was opened. Reload it before saving.".to_string(),
            );
        }
        let slug = unique_agent_group_slug(&transaction, &slugify(&draft.name), Some(group_id))?;
        let state = if draft.agents.iter().any(|agent| agent.is_default) {
            "active"
        } else {
            "draft"
        };
        transaction
            .execute(
                "UPDATE agent_groups SET slug = ?2, name = ?3, description = ?4, state = ?5,
                    category = ?6, pack_version = ?7,
                    revision = revision + 1, updated_at = ?8 WHERE id = ?1",
                params![
                    group_id,
                    slug,
                    draft.name.trim(),
                    draft.description.trim(),
                    state,
                    if draft.category.trim().is_empty() {
                        "Custom"
                    } else {
                        draft.category.trim()
                    },
                    if draft.pack_version.trim().is_empty() {
                        "1.0.0"
                    } else {
                        draft.pack_version.trim()
                    },
                    now()
                ],
            )
            .map_err(db_error)?;
        replace_agent_group_members(&transaction, group_id, draft)?;
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_agent_group(group_id)
    }

    pub fn duplicate_agent_group(
        &self,
        group_id: &str,
        name: Option<&str>,
    ) -> Result<AgentGroup, String> {
        let source = self.get_agent_group(group_id)?;
        let draft = AgentGroupDraft {
            name: name
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("{} Copy", source.name)),
            description: source.description,
            agents: source
                .agents
                .into_iter()
                .map(|agent| crate::core::AgentGroupDraftAgent {
                    source_kind: agent.source_kind,
                    source_id: agent.source_id,
                    is_default: agent.is_default,
                })
                .collect(),
            skill_ids: source
                .skills
                .into_iter()
                .map(|skill| skill.skill_id)
                .collect(),
            category: source.category,
            pack_version: source.pack_version,
        };
        let duplicate = self.create_agent_group(&draft)?;
        self.set_agent_group_pack_metadata(
            &duplicate.id,
            &Uuid::new_v4().to_string(),
            if draft.pack_version.trim().is_empty() {
                "1.0.0"
            } else {
                draft.pack_version.trim()
            },
            if draft.category.trim().is_empty() {
                "Custom"
            } else {
                draft.category.trim()
            },
        )?;
        self.get_agent_group(&duplicate.id)
    }

    pub fn archive_agent_group(&self, group_id: &str) -> Result<AgentGroup, String> {
        let connection = self.lock()?;
        let kind: String = connection
            .query_row(
                "SELECT kind FROM agent_groups WHERE id = ?1",
                [group_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected Agent Team is no longer available.".to_string())?;
        if kind == "builtin" {
            return Err("The built-in Software Development team cannot be archived.".to_string());
        }
        connection
            .execute(
                "UPDATE agent_groups SET state = 'archived', revision = revision + 1,
                    updated_at = ?2 WHERE id = ?1",
                params![group_id, now()],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_agent_group(group_id)
    }

    pub fn delete_agent_group(&self, group_id: &str) -> Result<(), String> {
        let connection = self.lock()?;
        let (kind, project_count): (String, i64) = connection
            .query_row(
                "SELECT kind, (SELECT COUNT(*) FROM projects WHERE primary_agent_group_id = agent_groups.id)
                 FROM agent_groups WHERE id = ?1",
                [group_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected Agent Team is no longer available.".to_string())?;
        if kind == "builtin" {
            return Err("The built-in Software Development team cannot be deleted.".to_string());
        }
        if project_count > 0 {
            return Err(
                "This Agent Team is still used by a project. Archive it instead.".to_string(),
            );
        }
        connection
            .execute("DELETE FROM agent_groups WHERE id = ?1", [group_id])
            .map_err(db_error)?;
        Ok(())
    }

    pub fn preview_agent_group_application(
        &self,
        project_id: &str,
        group_id: &str,
    ) -> Result<AgentGroupApplicationPreview, String> {
        let project = self.get_project(project_id)?;
        let group = self.get_agent_group(group_id)?;
        let connection = self.lock()?;
        let mut blockers = Vec::new();
        if group.state != "active" || !group.valid {
            blockers.push("Add an active default agent before using this team.".to_string());
        }
        if project_has_active_work(&connection, project_id)? {
            blockers.push("End the live session, delivery workflow, or active schedule before changing this project's team.".to_string());
        }
        let linked_agents = connection
            .query_row(
                "SELECT COUNT(*) FROM project_agent_profile_links
                 WHERE project_id = ?1 AND source_group_id IS NULL",
                [project_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(db_error)?;
        let mut items = group
            .agents
            .iter()
            .map(|agent| AgentGroupApplicationItem {
                kind: "agent".to_string(),
                name: agent.name.clone(),
                action: if agent.available { "add" } else { "blocked" }.to_string(),
                detail: if agent.is_default {
                    "Default agent".to_string()
                } else {
                    "Team member".to_string()
                },
            })
            .collect::<Vec<_>>();
        items.extend(group.skills.iter().map(|skill| AgentGroupApplicationItem {
            kind: "skill".to_string(),
            name: skill.name.clone(),
            action: "verify".to_string(),
            detail: "Project-local team skill".to_string(),
        }));
        if linked_agents > 0 {
            items.push(AgentGroupApplicationItem {
                kind: "agent".to_string(),
                name: format!("{linked_agents} manual agent(s)"),
                action: "preserve".to_string(),
                detail: "Manual project additions are never removed by a team update.".to_string(),
            });
        }
        let fingerprint_input = serde_json::json!({
            "projectId": project_id,
            "currentGroup": project.primary_agent_group_id,
            "currentRevision": project.applied_agent_group_revision,
            "groupId": group.id,
            "groupRevision": group.revision,
            "items": items,
        });
        let mut hasher = Sha256::new();
        hasher.update(fingerprint_input.to_string().as_bytes());
        Ok(AgentGroupApplicationPreview {
            project_id: project_id.to_string(),
            group_id: group.id.clone(),
            group_revision: group.revision,
            preview_fingerprint: format!("{:x}", hasher.finalize()),
            switching: project.primary_agent_group_id.as_deref() != Some(group_id),
            items,
            warnings: Vec::new(),
            blockers,
        })
    }

    pub fn commit_agent_group_application(
        &self,
        project_id: &str,
        group_id: &str,
        preview_fingerprint: &str,
        snapshot: &str,
        agent_records: &[(String, String, String)],
        skill_records: &[(String, String, String, String)],
    ) -> Result<Project, String> {
        let fresh = self.preview_agent_group_application(project_id, group_id)?;
        if fresh.preview_fingerprint != preview_fingerprint {
            return Err(
                "This preview is stale. Review the current changes before applying the Agent Team."
                    .to_string(),
            );
        }
        if !fresh.blockers.is_empty() {
            return Err(fresh.blockers.join(" "));
        }
        let group = self.get_agent_group(group_id)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        transaction
            .execute(
                "DELETE FROM project_agent_profile_links
                 WHERE project_id = ?1 AND source_group_id IS NOT NULL",
                [project_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE agent_profiles SET is_default = 0 WHERE project_id = ?1",
                [project_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE project_agent_profile_links SET is_default = 0 WHERE project_id = ?1",
                [project_id],
            )
            .map_err(db_error)?;
        if group
            .agents
            .iter()
            .any(|agent| agent.source_kind == "builtin-role")
        {
            ensure_default_agent_profiles(&transaction, project_id)?;
        }
        for agent in &group.agents {
            if agent.source_kind == "library" {
                let attachment = agent_records
                    .iter()
                    .find(|(profile_id, _, _)| profile_id == &agent.source_id);
                transaction
                    .execute(
                        "INSERT INTO project_agent_profile_links(
                            project_id, profile_id, is_default, source_group_id,
                            attachment_mode, destination_path, source_fingerprint, created_at
                         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                         ON CONFLICT(project_id, profile_id) DO UPDATE SET
                            is_default = excluded.is_default,
                            source_group_id = project_agent_profile_links.source_group_id,
                            attachment_mode = excluded.attachment_mode,
                            destination_path = excluded.destination_path,
                            source_fingerprint = excluded.source_fingerprint",
                        params![
                            project_id,
                            agent.source_id,
                            agent.is_default,
                            group_id,
                            if attachment.is_some() { "copy" } else { "link" },
                            attachment.map(|(_, path, _)| path.as_str()),
                            attachment.map(|(_, _, fingerprint)| fingerprint.as_str()),
                            now()
                        ],
                    )
                    .map_err(db_error)?;
            } else if agent.is_default {
                transaction
                    .execute(
                        "UPDATE agent_profiles SET is_default = 1, updated_at = ?3
                         WHERE project_id = ?1 AND role = ?2",
                        params![project_id, agent.source_id, now()],
                    )
                    .map_err(db_error)?;
            }
        }
        transaction
            .execute(
                "UPDATE projects SET setup_state = 'ready', primary_agent_group_id = ?2,
                    applied_agent_group_revision = ?3, applied_agent_group_snapshot = ?4,
                    skill_scope_mode = 'group', updated_at = ?5 WHERE id = ?1",
                params![project_id, group_id, group.revision, snapshot, now()],
            )
            .map_err(db_error)?;
        let previously_created_skills = {
            let mut statement = transaction.prepare("SELECT destination_path FROM project_agent_group_skills WHERE project_id = ?1 AND ownership = 'group-created'").map_err(db_error)?;
            statement
                .query_map([project_id], |row| row.get::<_, String>(0))
                .map_err(db_error)?
                .collect::<Result<BTreeSet<_>, _>>()
                .map_err(db_error)?
        };
        transaction
            .execute(
                "DELETE FROM project_agent_group_skills WHERE project_id = ?1",
                [project_id],
            )
            .map_err(db_error)?;
        for (skill_id, destination_path, ownership, fingerprint) in skill_records {
            transaction
                .execute(
                    "INSERT INTO project_agent_group_skills(
                        project_id, group_id, skill_id, destination_path, ownership,
                        fingerprint, created_at
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        project_id,
                        group_id,
                        skill_id,
                        destination_path,
                        if previously_created_skills.contains(destination_path) {
                            "group-created"
                        } else {
                            ownership.as_str()
                        },
                        fingerprint,
                        now()
                    ],
                )
                .map_err(db_error)?;
        }
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_project(project_id)
    }

    pub fn project_supports_software_delivery(&self, project_id: &str) -> Result<bool, String> {
        Ok(self
            .applied_project_team(project_id)?
            .is_some_and(|team| team.software_delivery))
    }

    pub fn skill_used_by_active_group(&self, skill_id: &str) -> Result<bool, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM agent_group_skills gs
                    JOIN agent_groups g ON g.id = gs.group_id
                    WHERE gs.skill_id = ?1 AND g.state = 'active'
                 )",
                [skill_id],
                |row| row.get(0),
            )
            .map_err(db_error)
    }

    pub fn upsert_project(&self, workspace: &WorkspaceStatus) -> Result<Project, String> {
        self.upsert_project_with_identity(workspace, None)
    }

    pub fn upsert_project_with_portable_identity(
        &self,
        workspace: &WorkspaceStatus,
        portable_project_id: &str,
    ) -> Result<Project, String> {
        self.upsert_project_with_identity(workspace, Some(portable_project_id))
    }

    fn upsert_project_with_identity(
        &self,
        workspace: &WorkspaceStatus,
        portable_project_id: Option<&str>,
    ) -> Result<Project, String> {
        let now = now();
        let connection = self.lock()?;
        let existing_id: Option<String> = connection
            .query_row(
                "SELECT id FROM projects WHERE workspace_path = ?1",
                [&workspace.workspace_path],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        let id = if let Some(existing_id) = existing_id {
            if portable_project_id.is_some_and(|portable_id| portable_id != existing_id) {
                return Err(
                    "This folder is already attached to a different CNERD project identity."
                        .to_string(),
                );
            }
            existing_id
        } else if let Some(portable_id) = portable_project_id {
            let collision: Option<String> = connection
                .query_row(
                    "SELECT workspace_path FROM projects WHERE id = ?1",
                    [portable_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?;
            if collision.is_some_and(|path| path != workspace.workspace_path) {
                return Err(
                    "This portable project identity is already associated with another folder."
                        .to_string(),
                );
            }
            portable_id.to_string()
        } else {
            Uuid::new_v4().to_string()
        };

        connection
            .execute(
                "INSERT INTO projects (
                    id, name, workspace_path, workspace_kind, branch, is_dirty, created_at,
                    updated_at, default_provider_id, setup_state, skill_scope_mode
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, 'codex', 'setup-needed', 'group')
                 ON CONFLICT(workspace_path) DO UPDATE SET
                    name = excluded.name,
                    workspace_kind = excluded.workspace_kind,
                    branch = excluded.branch,
                    is_dirty = excluded.is_dirty,
                    updated_at = excluded.updated_at,
                    detached_at = NULL",
                params![
                    id,
                    workspace.name,
                    workspace.workspace_path,
                    workspace.workspace_kind,
                    workspace.branch,
                    workspace.is_dirty,
                    now
                ],
            )
            .map_err(db_error)?;
        connection
            .execute(
                "INSERT INTO environments(
                    id, project_id, name, kind, workspace_path, branch, state, created_at, updated_at
                 ) VALUES(?1, ?2, 'Primary checkout', 'primary', ?3, ?4, 'ready', ?5, ?5)
                 ON CONFLICT(id) DO UPDATE SET workspace_path = excluded.workspace_path,
                    branch = excluded.branch, state = 'ready', updated_at = excluded.updated_at,
                    last_error = NULL",
                params![format!("primary:{id}"), id, workspace.workspace_path, workspace.branch, now],
            )
            .map_err(db_error)?;
        connection
            .execute(
                "INSERT INTO settings(key, value) VALUES('selected_project_id', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [&id],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_project(&id)
    }

    pub fn select_project(&self, project_id: &str) -> Result<(), String> {
        let mut connection = self.lock()?;
        let available: bool = connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM projects WHERE id = ?1 AND detached_at IS NULL
                 )",
                [project_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !available {
            return Err("The selected project is detached or no longer available.".to_string());
        }
        let transaction = connection.transaction().map_err(db_error)?;
        transaction
            .execute(
                "INSERT INTO settings(key, value) VALUES('selected_project_id', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [project_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE projects SET updated_at = ?2 WHERE id = ?1",
                params![project_id, now()],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)
    }

    pub fn detach_project(&self, project_id: &str) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let changed = transaction
            .execute(
                "UPDATE projects
                 SET detached_at = ?2, updated_at = ?2
                 WHERE id = ?1 AND detached_at IS NULL",
                params![project_id, now()],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The selected project is already detached or unavailable.".to_string());
        }
        transaction
            .execute(
                "UPDATE scheduled_workflows
                 SET state = ?2, updated_at = ?3
                 WHERE project_id = ?1 AND state = ?4",
                params![project_id, scheduler::PAUSED, now(), scheduler::ACTIVE],
            )
            .map_err(db_error)?;
        repair_selected_project(&transaction, project_id)?;
        transaction.commit().map_err(db_error)
    }

    pub fn reattach_project(
        &self,
        project_id: &str,
        workspace: &WorkspaceStatus,
    ) -> Result<Project, String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let detached: bool = transaction
            .query_row(
                "SELECT detached_at IS NOT NULL FROM projects WHERE id = ?1",
                [project_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The detached project is no longer available.".to_string())?;
        if !detached {
            return Err("That project is already attached.".to_string());
        }
        let path_owner = transaction
            .query_row(
                "SELECT id FROM projects WHERE workspace_path = ?1 AND id != ?2",
                params![workspace.workspace_path, project_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        if path_owner.is_some() {
            return Err("That folder is already attached to another CNERD project.".to_string());
        }
        let timestamp = now();
        transaction
            .execute(
                "UPDATE projects
                 SET name = ?2, workspace_path = ?3, workspace_kind = ?4, branch = ?5,
                     is_dirty = ?6, updated_at = ?7, detached_at = NULL
                 WHERE id = ?1",
                params![
                    project_id,
                    workspace.name,
                    workspace.workspace_path,
                    workspace.workspace_kind,
                    workspace.branch,
                    workspace.is_dirty,
                    timestamp
                ],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE environments
                 SET workspace_path = ?2, branch = ?3, state = 'ready', updated_at = ?4,
                     archived_at = NULL, removed_at = NULL, last_error = NULL
                 WHERE project_id = ?1 AND kind = 'primary'",
                params![
                    project_id,
                    workspace.workspace_path,
                    workspace.branch,
                    timestamp
                ],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "INSERT INTO settings(key, value) VALUES('selected_project_id', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [project_id],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_project(project_id)
    }

    pub fn export_project_archive(
        &self,
        project_id: &str,
        destination: &Path,
    ) -> Result<ProjectArchiveExport, String> {
        let connection = self.lock()?;
        archive::protect_database_destination(&connection, destination)?;
        let archive = build_project_archive(&connection, project_id)?;
        archive::validate(&connection, &archive)?;
        let encoded = archive::encode(&archive)?;
        archive::atomic_export(&archive::Filesystem, destination, &encoded)?.commit();
        Ok(ProjectArchiveExport {
            path: destination.to_string_lossy().to_string(),
            bytes_written: encoded.len().try_into().unwrap_or(u64::MAX),
        })
    }

    pub fn import_project_archive(
        &self,
        archive_path: &Path,
        workspace: &WorkspaceStatus,
    ) -> Result<Project, String> {
        self.import_project_archive_prepared(archive_path, workspace, || Ok(None))
    }

    pub fn import_project_archive_prepared(
        &self,
        archive_path: &Path,
        workspace: &WorkspaceStatus,
        prepare_guidance: impl FnOnce() -> Result<Option<std::path::PathBuf>, String>,
    ) -> Result<Project, String> {
        let archive = archive::read(archive_path)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        if archive.tables.contains_key("client_onboarding_runs") {
            onboarding::initialize(&transaction)?;
        }
        archive::validate(&transaction, &archive)?;
        let id_exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
                [&archive.project.id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if id_exists {
            return Err(
                "This project history already exists in CNERD. Reattach the detached project instead."
                    .to_string(),
            );
        }
        let path_exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE workspace_path = ?1)",
                [&workspace.workspace_path],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if path_exists {
            return Err(
                "That folder is already registered in CNERD. Remove its current entry before importing history."
                    .to_string(),
            );
        }

        transaction
            .execute_batch("PRAGMA defer_foreign_keys = ON;")
            .map_err(db_error)?;
        let legacy_import =
            archive.version == 1 && archive.project.primary_agent_group_id.is_none();
        let imported_group_id = if legacy_import {
            Some(SOFTWARE_DEVELOPMENT_GROUP_ID.to_string())
        } else {
            archive.project.primary_agent_group_id.clone()
        };
        let group_available = imported_group_id
            .as_deref()
            .map(|group_id| {
                transaction
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM agent_groups WHERE id = ?1)",
                        [group_id],
                        |row| row.get::<_, bool>(0),
                    )
                    .unwrap_or(false)
            })
            .unwrap_or(false);
        let imported_setup_state = if imported_group_id.is_some() && !group_available {
            "setup-needed"
        } else {
            archive.project.setup_state.as_str()
        };
        let imported_revision = if legacy_import {
            Some(1)
        } else {
            archive.project.applied_agent_group_revision
        };
        let imported_snapshot = if legacy_import {
            Some(r#"{"groupId":"cnerd:agent-group:software-development","revision":1,"legacy":true}"#.to_string())
        } else {
            archive.project.applied_agent_group_snapshot.clone()
        };
        let imported_skill_scope = if legacy_import {
            "legacy"
        } else {
            archive.project.skill_scope_mode.as_str()
        };
        transaction
            .execute(
                "INSERT INTO projects(
                    id, name, workspace_path, workspace_kind, branch, is_dirty, created_at,
                    updated_at, default_provider_id, setup_state, primary_agent_group_id,
                    applied_agent_group_revision, applied_agent_group_snapshot, skill_scope_mode,
                    detached_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, NULL)",
                params![
                    archive.project.id,
                    workspace.name,
                    workspace.workspace_path,
                    workspace.workspace_kind,
                    workspace.branch,
                    workspace.is_dirty,
                    archive.project.created_at,
                    now(),
                    archive.project.default_provider_id,
                    imported_setup_state,
                    if group_available {
                        imported_group_id.as_deref()
                    } else {
                        None
                    },
                    imported_revision,
                    imported_snapshot,
                    imported_skill_scope,
                ],
            )
            .map_err(db_error)?;
        for table in PROJECT_ARCHIVE_IMPORT_ORDER {
            let Some(rows) = archive.tables.get(*table) else {
                continue;
            };
            let has_environment = table_columns(&transaction, table)?
                .iter()
                .any(|column| column == "environment_id");
            for row in rows {
                let mut row = row.clone();
                if has_environment
                    && row
                        .get("environment_id")
                        .is_none_or(|value| value.is_null() || value.as_str() == Some(""))
                {
                    row.insert(
                        "environment_id".into(),
                        Value::String(format!("primary:{}", archive.project.id)),
                    );
                }
                if *table == "quality_tasks" {
                    let encoded = row
                        .get("document")
                        .and_then(Value::as_str)
                        .ok_or("Missing quality document")?;
                    let mut task: crate::quality::QualityTask =
                        serde_json::from_str(encoded).map_err(|e| e.to_string())?;
                    task.imported = true;
                    task.accepted_revision = None;
                    task.state = "needs_verification".into();
                    row.insert(
                        "document".into(),
                        Value::String(serde_json::to_string(&task).map_err(|e| e.to_string())?),
                    );
                }
                insert_archive_row(&transaction, table, &row)?;
            }
        }
        let primary_environment_id = format!("primary:{}", archive.project.id);
        transaction
            .execute(
                "INSERT INTO environments(
                    id, project_id, name, kind, workspace_path, base_commit, branch, state,
                    created_at, updated_at, archived_at, removed_at, last_error
                 ) VALUES(?1, ?2, 'Primary checkout', 'primary', ?3, NULL, ?4, 'ready', ?5, ?5,
                          NULL, NULL, NULL)
                 ON CONFLICT(id) DO UPDATE SET
                    workspace_path = excluded.workspace_path,
                    branch = excluded.branch,
                    state = 'ready',
                    updated_at = excluded.updated_at,
                    archived_at = NULL,
                    removed_at = NULL,
                    last_error = NULL",
                params![
                    primary_environment_id,
                    archive.project.id,
                    workspace.workspace_path,
                    workspace.branch,
                    now(),
                ],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE environments
                 SET state = 'missing',
                     last_error = 'This managed worktree belonged to the archived installation; reconcile or create a new managed environment.',
                     updated_at = ?2
                 WHERE project_id = ?1 AND kind = 'managed_worktree'
                   AND state NOT IN ('removed', 'missing')",
                params![archive.project.id, now()],
            )
            .map_err(db_error)?;
        for table in [
            "agent_sessions",
            "delivery_workflows",
            "collaboration_runs",
            "scheduled_workflows",
            "scheduled_workflow_runs",
        ] {
            transaction
                .execute(
                    &format!(
                        "UPDATE {table} SET environment_id = ?2
                         WHERE project_id = ?1 AND (environment_id IS NULL OR environment_id = '')"
                    ),
                    params![archive.project.id, primary_environment_id],
                )
                .map_err(db_error)?;
        }
        transaction
            .execute(
                "UPDATE approvals
                 SET session_id = COALESCE(
                         (SELECT tr.session_id FROM task_runs tr WHERE tr.id = approvals.run_id),
                         session_id
                     ),
                     effective_sandbox_mode = COALESCE(
                         (SELECT s.sandbox_mode FROM task_runs tr
                          JOIN agent_sessions s ON s.id = tr.session_id
                          WHERE tr.id = approvals.run_id),
                         effective_sandbox_mode
                     )
                 WHERE run_id IN (
                     SELECT tr.id FROM task_runs tr
                     JOIN agent_sessions s ON s.id = tr.session_id
                     WHERE s.project_id = ?1
                 )",
                [&archive.project.id],
            )
            .map_err(db_error)?;
        if group_available {
            restore_imported_group_agents(
                &transaction,
                &archive.project.id,
                imported_group_id.as_deref().expect("available group id"),
            )?;
        }
        transaction
            .execute(
                "UPDATE scheduled_workflows
                 SET state = ?2, updated_at = ?3
                 WHERE project_id = ?1 AND state = ?4",
                params![
                    archive.project.id,
                    scheduler::PAUSED,
                    now(),
                    scheduler::ACTIVE
                ],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "INSERT INTO settings(key, value) VALUES('selected_project_id', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [&archive.project.id],
            )
            .map_err(db_error)?;
        archive::make_inert(&transaction, &archive.project.id)?;
        let violations: i64 = transaction
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .map_err(db_error)?;
        if violations != 0 {
            return Err("The archive contains invalid relationships; nothing was imported.".into());
        }
        let created_guidance = prepare_guidance()?;
        let guidance_contents = created_guidance
            .as_ref()
            .and_then(|path| fs::read(path).ok());
        if let Err(error) = transaction.commit() {
            if let (Some(path), Some(contents)) = (created_guidance, guidance_contents)
                && fs::read(&path).is_ok_and(|current| current == contents)
            {
                let _ = fs::remove_file(path);
            }
            return Err(db_error(error));
        }
        drop(connection);
        self.get_project(&archive.project.id)
    }

    pub fn export_and_delete_project(
        &self,
        project_id: &str,
        destination: &Path,
    ) -> Result<ProjectArchiveExport, String> {
        self.export_and_delete_project_with_io(project_id, destination, &archive::Filesystem)
    }

    fn export_and_delete_project_with_io<I: archive::ArchiveIo>(
        &self,
        project_id: &str,
        destination: &Path,
        io: &I,
    ) -> Result<ProjectArchiveExport, String> {
        let mut connection = self.lock()?;
        archive::protect_database_destination(&connection, destination)?;
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let snapshot = build_project_archive(&transaction, project_id)?;
        archive::validate(&transaction, &snapshot)?;
        let encoded = archive::encode(&snapshot)?;
        let guard = archive::atomic_export(io, destination, &encoded)?;
        let current = build_project_archive(&transaction, project_id)?;
        if archive::snapshot_bytes(&snapshot)? != archive::snapshot_bytes(&current)? {
            return Err("The project changed after export; deletion was refused.".into());
        }
        transaction
            .execute(
                "DELETE FROM ask_codex_history WHERE project_id=?1",
                [project_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "DELETE FROM settings WHERE substr(key,1,length(?1))=?1",
                [format!("creator_prompt:{project_id}:")],
            )
            .map_err(db_error)?;
        repair_selected_project(&transaction, project_id)?;
        onboarding::delete_project_runs(&transaction, project_id)?;
        transaction
            .execute("DELETE FROM projects WHERE id=?1", [project_id])
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        guard.commit();
        Ok(ProjectArchiveExport {
            path: destination.to_string_lossy().into_owned(),
            bytes_written: encoded.len() as u64,
        })
    }

    pub fn delete_project_permanently(&self, project_id: &str) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
                [project_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !exists {
            return Err("The selected project is no longer available.".to_string());
        }
        transaction
            .execute(
                "DELETE FROM ask_codex_history WHERE project_id = ?1",
                [project_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "DELETE FROM settings WHERE substr(key,1,length(?1)) = ?1",
                [format!("creator_prompt:{project_id}:")],
            )
            .map_err(db_error)?;
        repair_selected_project(&transaction, project_id)?;
        onboarding::delete_project_runs(&transaction, project_id)?;
        transaction
            .execute("DELETE FROM projects WHERE id = ?1", [project_id])
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        let _ = connection.execute_batch("PRAGMA optimize; VACUUM;");
        Ok(())
    }

    pub fn refresh_project(
        &self,
        project_id: &str,
        workspace: &WorkspaceStatus,
    ) -> Result<Project, String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let timestamp = now();
        transaction
            .execute(
                "UPDATE projects
                 SET name = ?2, workspace_path = ?3, workspace_kind = ?4, branch = ?5,
                     is_dirty = ?6, updated_at = ?7
                 WHERE id = ?1",
                params![
                    project_id,
                    workspace.name,
                    workspace.workspace_path,
                    workspace.workspace_kind,
                    workspace.branch,
                    workspace.is_dirty,
                    timestamp
                ],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE environments
                 SET workspace_path = ?2, branch = ?3, state = 'ready', updated_at = ?4,
                     last_error = NULL
                 WHERE project_id = ?1 AND kind = 'primary'",
                params![
                    project_id,
                    workspace.workspace_path,
                    workspace.branch,
                    timestamp
                ],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_project(project_id)
    }

    pub fn list_project_decisions(&self, project_id: &str) -> Result<Vec<ProjectDecision>, String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, project_id, category, summary, state, created_at, updated_at
                 FROM project_decisions
                 WHERE project_id = ?1
                 ORDER BY CASE state WHEN 'active' THEN 0 ELSE 1 END, updated_at DESC",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([project_id], project_decision_from_row)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    pub fn active_project_decisions(
        &self,
        project_id: &str,
    ) -> Result<Vec<ProjectDecision>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, project_id, category, summary, state, created_at, updated_at
                 FROM project_decisions
                 WHERE project_id = ?1 AND state = 'active'
                 ORDER BY updated_at DESC, id",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([project_id], project_decision_from_row)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    pub fn create_project_decision(
        &self,
        project_id: &str,
        category: &str,
        summary: &str,
    ) -> Result<ProjectDecision, String> {
        self.get_project(project_id)?;
        let timestamp = now();
        let decision = ProjectDecision {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.to_string(),
            category: category.to_string(),
            summary: summary.to_string(),
            state: "active".to_string(),
            created_at: timestamp.clone(),
            updated_at: timestamp,
        };
        let connection = self.lock()?;
        ensure_no_active_decision_duplicate(&connection, project_id, category, summary, None)?;
        connection
            .execute(
                "INSERT INTO project_decisions(
                    id, project_id, category, summary, state, created_at, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    decision.id,
                    decision.project_id,
                    decision.category,
                    decision.summary,
                    decision.state,
                    decision.created_at,
                    decision.updated_at
                ],
            )
            .map_err(db_error)?;
        Ok(decision)
    }

    pub fn update_project_decision(
        &self,
        decision_id: &str,
        category: &str,
        summary: &str,
    ) -> Result<ProjectDecision, String> {
        let existing = self.get_project_decision(decision_id)?;
        let connection = self.lock()?;
        if existing.state == "active" {
            ensure_no_active_decision_duplicate(
                &connection,
                &existing.project_id,
                category,
                summary,
                Some(decision_id),
            )?;
        }
        connection
            .execute(
                "UPDATE project_decisions
                 SET category = ?2, summary = ?3, updated_at = ?4
                 WHERE id = ?1",
                params![decision_id, category, summary, now()],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_project_decision(decision_id)
    }

    pub fn set_project_decision_state(
        &self,
        decision_id: &str,
        state: &str,
    ) -> Result<ProjectDecision, String> {
        let existing = self.get_project_decision(decision_id)?;
        let connection = self.lock()?;
        if state == "active" {
            ensure_no_active_decision_duplicate(
                &connection,
                &existing.project_id,
                &existing.category,
                &existing.summary,
                Some(decision_id),
            )?;
        }
        connection
            .execute(
                "UPDATE project_decisions SET state = ?2, updated_at = ?3 WHERE id = ?1",
                params![decision_id, state, now()],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_project_decision(decision_id)
    }

    fn get_project_decision(&self, decision_id: &str) -> Result<ProjectDecision, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, project_id, category, summary, state, created_at, updated_at
                 FROM project_decisions WHERE id = ?1",
                [decision_id],
                project_decision_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected project decision is no longer available.".to_string())
    }

    pub fn list_agent_profiles(&self, project_id: &str) -> Result<Vec<AgentProfile>, String> {
        self.get_project(project_id)?;
        let applied_team = self.applied_project_team(project_id)?;
        let connection = self.lock()?;
        let mut profiles = {
            let mut statement = connection
                .prepare(
                    "SELECT id, project_id, role, kind, state, base_role, name, description,
                            base_instructions, additional_instructions, instructions, sandbox_mode,
                            context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                            default_execution_target_json, is_default, revision, created_at, updated_at
                     FROM agent_profiles
                     WHERE project_id = ?1 AND kind = 'builtin'
                     ORDER BY CASE role
                        WHEN 'architect' THEN 0 WHEN 'builder' THEN 1
                        WHEN 'reviewer' THEN 2 WHEN 'tester' THEN 3 ELSE 4 END",
                )
                .map_err(db_error)?;
            statement
                .query_map([project_id], agent_profile_from_row)
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        let mut library_profiles = {
            let mut statement = connection
                .prepare(
                    "SELECT library.id, links.project_id, library.role, 'custom', library.state,
                            NULL, library.name, library.description, library.instructions, '',
                            library.instructions, library.sandbox_mode, library.context_file_limit,
                            library.context_token_budget, library.run_seconds, library.tool_call_limit,
                            library.default_execution_target_json, links.is_default, library.revision,
                            library.created_at, library.updated_at
                     FROM agent_profile_library library
                     JOIN project_agent_profile_links links ON links.profile_id = library.id
                     WHERE links.project_id = ?1
                     ORDER BY CASE library.state WHEN 'active' THEN 0 ELSE 1 END,
                              library.name COLLATE NOCASE",
                )
                .map_err(db_error)?;
            statement
                .query_map([project_id], agent_profile_from_row)
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        profiles.retain(|profile| {
            applied_team.as_ref().is_some_and(|team| {
                team.agents.iter().any(|member| {
                    member.source_kind == "builtin-role" && member.source_id == profile.role
                })
            })
        });
        profiles.append(&mut library_profiles);
        Ok(profiles)
    }

    pub fn list_agent_library(&self, project_id: &str) -> Result<Vec<AgentLibraryEntry>, String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT library.id, ?1, library.role, 'custom', library.state, NULL,
                        library.name, library.description, library.instructions, '',
                        library.instructions, library.sandbox_mode, library.context_file_limit,
                        library.context_token_budget, library.run_seconds, library.tool_call_limit,
                        library.default_execution_target_json, COALESCE(links.is_default, 0), library.revision,
                        library.created_at, library.updated_at,
                        CASE WHEN links.attachment_mode = 'link' THEN 1 ELSE 0 END,
                        COALESCE(links.attachment_mode, 'missing'),
                        links.destination_path,
                        links.source_fingerprint
                 FROM agent_profile_library library
                 LEFT JOIN project_agent_profile_links links
                   ON links.profile_id = library.id AND links.project_id = ?1
                 ORDER BY CASE library.state WHEN 'active' THEN 0 ELSE 1 END,
                          library.name COLLATE NOCASE",
            )
            .map_err(db_error)?;
        statement
            .query_map([project_id], |row| {
                Ok(AgentLibraryEntry {
                    profile: agent_profile_from_row(row)?,
                    linked: row.get(21)?,
                    project_state: row.get(22)?,
                    project_path: row.get(23)?,
                    source_fingerprint: row.get(24)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)
    }

    pub(crate) fn list_master_agent_profiles(&self) -> Result<Vec<AgentProfile>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, '', role, 'custom', state, NULL, name, description,
                    instructions, '', instructions, sandbox_mode, context_file_limit,
                    context_token_budget, run_seconds, tool_call_limit,
                    default_execution_target_json, 0, revision, created_at, updated_at
             FROM agent_profile_library ORDER BY name COLLATE NOCASE, id",
            )
            .map_err(db_error)?;
        statement
            .query_map([], agent_profile_from_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)
    }

    pub(crate) fn save_master_revision(
        &self,
        kind: &str,
        id: &str,
        version: &str,
        action: &str,
        snapshot_json: &str,
    ) -> Result<(), String> {
        self.lock()?.execute(
            "INSERT INTO master_library_revisions (id, kind, item_id, version, action, created_at, snapshot_json)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7
             WHERE ?5 != 'previous' OR ?4 IS NOT (
                 SELECT version FROM master_library_revisions
                 WHERE kind = ?2 AND item_id = ?3 ORDER BY rowid DESC LIMIT 1
             )",
            params![Uuid::new_v4().to_string(), kind, id, version, action, now(), snapshot_json],
        ).map_err(db_error)?;
        Ok(())
    }

    pub(crate) fn master_revisions(
        &self,
        kind: &str,
        id: &str,
    ) -> Result<Vec<crate::master_library::MasterRevision>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, created_at, action FROM master_library_revisions
             WHERE kind = ?1 AND item_id = ?2 ORDER BY rowid DESC",
            )
            .map_err(db_error)?;
        statement
            .query_map(params![kind, id], |row| {
                Ok(crate::master_library::MasterRevision {
                    id: row.get(0)?,
                    created_at: row.get(1)?,
                    action: row.get(2)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)
    }

    pub(crate) fn master_revision_snapshot(
        &self,
        kind: &str,
        id: &str,
        revision_id: &str,
    ) -> Result<String, String> {
        self.lock()?
            .query_row(
                "SELECT snapshot_json FROM master_library_revisions
             WHERE kind = ?1 AND item_id = ?2 AND id = ?3",
                params![kind, id, revision_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "This revision is no longer available.".to_string())
    }

    pub fn get_agent_profile(&self, profile_id: &str) -> Result<AgentProfile, String> {
        let connection = self.lock()?;
        if let Some(profile) = connection
            .query_row(
                "SELECT id, project_id, role, kind, state, base_role, name, description,
                        base_instructions, additional_instructions, instructions, sandbox_mode,
                        context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                        default_execution_target_json, is_default, revision, created_at, updated_at
                 FROM agent_profiles WHERE id = ?1",
                [profile_id],
                agent_profile_from_row,
            )
            .optional()
            .map_err(db_error)?
        {
            return Ok(profile);
        }
        connection
            .query_row(
                "SELECT library.id,
                        COALESCE((SELECT links.project_id
                                  FROM project_agent_profile_links links
                                  WHERE links.profile_id = library.id
                                  ORDER BY links.created_at LIMIT 1), ''),
                        library.role, 'custom', library.state,
                        NULL, library.name, library.description, library.instructions, '',
                        library.instructions, library.sandbox_mode, library.context_file_limit,
                        library.context_token_budget, library.run_seconds, library.tool_call_limit,
                        library.default_execution_target_json,
                        COALESCE((SELECT links.is_default
                                  FROM project_agent_profile_links links
                                  WHERE links.profile_id = library.id
                                  ORDER BY links.created_at LIMIT 1), 0),
                        library.revision, library.created_at, library.updated_at
                 FROM agent_profile_library library
                 WHERE library.id = ?1",
                [profile_id],
                agent_profile_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected agent profile is no longer available.".to_string())
    }

    pub fn builtin_agent_profile_for_application(
        &self,
        project_id: &str,
        role: &str,
    ) -> Result<AgentProfile, String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        let stored = connection
            .query_row(
                "SELECT id, project_id, role, kind, state, base_role, name, description,
                        base_instructions, additional_instructions, instructions, sandbox_mode,
                        context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                        default_execution_target_json, is_default, revision, created_at, updated_at
                 FROM agent_profiles
                 WHERE project_id = ?1 AND role = ?2 AND kind = 'builtin'",
                params![project_id, role],
                agent_profile_from_row,
            )
            .optional()
            .map_err(db_error)?;
        stored
            .or_else(|| agent_profiles::instantiate_default(project_id, role))
            .ok_or_else(|| format!("The protected {role} profile is unavailable."))
    }

    pub fn get_agent_profile_for_project(
        &self,
        project_id: &str,
        profile_id: &str,
    ) -> Result<AgentProfile, String> {
        self.list_agent_profiles(project_id)?
            .into_iter()
            .find(|profile| profile.id == profile_id)
            .ok_or_else(|| "Link this agent to the project before using it.".to_string())
    }

    pub fn default_agent_profile(&self, project_id: &str) -> Result<AgentProfile, String> {
        let profiles = self.list_agent_profiles(project_id)?;
        profiles
            .iter()
            .find(|profile| profile.is_default)
            .or_else(|| profiles.first())
            .cloned()
            .ok_or_else(|| "This project has no available agent profile.".to_string())
    }

    pub fn update_agent_profile(
        &self,
        profile_id: &str,
        name: &str,
        description: &str,
        instructions: &str,
        additional_instructions: &str,
        sandbox_mode: &str,
        context_file_limit: i64,
        context_token_budget: i64,
        run_seconds: i64,
        tool_call_limit: i64,
        default_execution_target: &AgentExecutionTarget,
    ) -> Result<AgentProfile, String> {
        self.update_agent_profile_checked(
            profile_id,
            None,
            name,
            description,
            instructions,
            additional_instructions,
            sandbox_mode,
            context_file_limit,
            context_token_budget,
            run_seconds,
            tool_call_limit,
            default_execution_target,
        )
    }

    pub(crate) fn update_agent_profile_checked(
        &self,
        profile_id: &str,
        expected_revision: Option<i64>,
        name: &str,
        description: &str,
        instructions: &str,
        additional_instructions: &str,
        sandbox_mode: &str,
        context_file_limit: i64,
        context_token_budget: i64,
        run_seconds: i64,
        tool_call_limit: i64,
        default_execution_target: &AgentExecutionTarget,
    ) -> Result<AgentProfile, String> {
        let profile = self.get_agent_profile(profile_id)?;
        let editable_instructions = if profile.kind == agent_profiles::BUILTIN {
            additional_instructions
        } else {
            instructions
        };
        agent_profiles::validate_identity(name, description, editable_instructions)?;
        agent_profiles::validate_configuration(
            sandbox_mode,
            context_file_limit,
            context_token_budget,
            run_seconds,
            tool_call_limit,
        )?;
        crate::providers::validate_execution_target(default_execution_target)?;
        let encoded_target = serde_json::to_string(default_execution_target)
            .map_err(|error| format!("Execution target could not be saved: {error}"))?;
        if profile.state != agent_profiles::ACTIVE {
            return Err("Restore this profile before editing it.".to_string());
        }
        if profile.kind == agent_profiles::CUSTOM {
            if instructions.trim().is_empty() {
                return Err("Custom profiles need instructions.".to_string());
            }
            let connection = self.lock()?;
            ensure_unique_active_library_profile_name(&connection, name, Some(profile_id))?;
            let changed = connection
                .execute(
                    "UPDATE agent_profile_library
                     SET name = ?2, description = ?3, instructions = ?4, sandbox_mode = ?5,
                         context_file_limit = ?6, context_token_budget = ?7, run_seconds = ?8,
                         tool_call_limit = ?9, default_execution_target_json = ?10,
                         revision = revision + 1, updated_at = ?11
                     WHERE id = ?1 AND (?12 IS NULL OR revision = ?12)",
                    params![
                        profile_id,
                        name.trim(),
                        description.trim(),
                        instructions.trim(),
                        sandbox_mode,
                        context_file_limit,
                        context_token_budget,
                        run_seconds,
                        tool_call_limit,
                        encoded_target,
                        now(),
                        expected_revision,
                    ],
                )
                .map_err(db_error)?;
            if changed != 1 {
                return Err("This agent changed after review. Reload it before saving.".into());
            }
            drop(connection);
            return self.get_agent_profile(profile_id);
        }
        let connection = self.lock()?;
        ensure_unique_active_profile_name(
            &connection,
            &profile.project_id,
            name,
            Some(profile_id),
        )?;
        let base_instructions = if profile.kind == agent_profiles::BUILTIN {
            profile.base_instructions.clone()
        } else {
            instructions.trim().to_string()
        };
        if profile.kind == agent_profiles::CUSTOM && base_instructions.is_empty() {
            return Err("Custom profiles need instructions.".to_string());
        }
        let effective =
            agent_profiles::effective_instructions(&base_instructions, additional_instructions);
        connection
            .execute(
                "UPDATE agent_profiles
                 SET name = ?2, description = ?3, base_instructions = ?4,
                     additional_instructions = ?5, instructions = ?6, sandbox_mode = ?7,
                     context_file_limit = ?8, context_token_budget = ?9, run_seconds = ?10,
                     tool_call_limit = ?11, default_execution_target_json = ?12,
                     revision = revision + 1, updated_at = ?13
                 WHERE id = ?1",
                params![
                    profile_id,
                    name.trim(),
                    description.trim(),
                    base_instructions,
                    additional_instructions.trim(),
                    effective,
                    sandbox_mode,
                    context_file_limit,
                    context_token_budget,
                    run_seconds,
                    tool_call_limit,
                    encoded_target,
                    now()
                ],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_agent_profile(profile_id)
    }

    pub fn set_agent_execution_target(
        &self,
        profile_id: &str,
        target: &AgentExecutionTarget,
    ) -> Result<AgentProfile, String> {
        let profile = self.get_agent_profile(profile_id)?;
        crate::providers::validate_execution_target(target)?;
        let encoded = serde_json::to_string(target)
            .map_err(|error| format!("Execution target could not be saved: {error}"))?;
        let connection = self.lock()?;
        if profile.kind == agent_profiles::CUSTOM {
            connection
                .execute(
                    "UPDATE agent_profile_library
                     SET default_execution_target_json = ?2, revision = revision + 1,
                         updated_at = ?3 WHERE id = ?1",
                    params![profile_id, encoded, now()],
                )
                .map_err(db_error)?;
        } else {
            connection
                .execute(
                    "UPDATE agent_profiles
                     SET default_execution_target_json = ?2, revision = revision + 1,
                         updated_at = ?3 WHERE id = ?1",
                    params![profile_id, encoded, now()],
                )
                .map_err(db_error)?;
        }
        drop(connection);
        self.get_agent_profile(profile_id)
    }

    pub fn create_agent_profile(
        &self,
        project_id: &str,
        name: &str,
        description: &str,
        instructions: &str,
        sandbox_mode: &str,
        context_file_limit: i64,
        context_token_budget: i64,
        run_seconds: i64,
        tool_call_limit: i64,
        default_execution_target: &AgentExecutionTarget,
    ) -> Result<AgentProfile, String> {
        self.get_project(project_id)?;
        self.create_master_agent_profile(
            name,
            description,
            instructions,
            sandbox_mode,
            context_file_limit,
            context_token_budget,
            run_seconds,
            tool_call_limit,
            default_execution_target,
        )
    }

    pub(crate) fn create_master_agent_profile(
        &self,
        name: &str,
        description: &str,
        instructions: &str,
        sandbox_mode: &str,
        context_file_limit: i64,
        context_token_budget: i64,
        run_seconds: i64,
        tool_call_limit: i64,
        default_execution_target: &AgentExecutionTarget,
    ) -> Result<AgentProfile, String> {
        agent_profiles::validate_identity(name, description, "")?;
        agent_profiles::validate_configuration(
            sandbox_mode,
            context_file_limit,
            context_token_budget,
            run_seconds,
            tool_call_limit,
        )?;
        crate::providers::validate_execution_target(default_execution_target)?;
        let encoded_target = serde_json::to_string(default_execution_target)
            .map_err(|error| format!("Execution target could not be saved: {error}"))?;
        if instructions.trim().is_empty() {
            return Err("Custom profiles need instructions.".to_string());
        }
        let id = Uuid::new_v4().to_string();
        let role = format!("custom:{id}");
        let timestamp = now();
        let connection = self.lock()?;
        ensure_unique_active_library_profile_name(&connection, name, None)?;
        connection
            .execute(
                "INSERT INTO agent_profile_library(
                    id, role, state, name, description, instructions, sandbox_mode,
                    context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                    default_execution_target_json, revision, created_at, updated_at
                 ) VALUES(?1, ?2, 'active', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, ?12, ?12)",
                params![
                    id,
                    role,
                    name.trim(),
                    description.trim(),
                    instructions.trim(),
                    sandbox_mode,
                    context_file_limit,
                    context_token_budget,
                    run_seconds,
                    tool_call_limit,
                    encoded_target,
                    timestamp
                ],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_agent_profile(&id)
    }

    pub fn reset_agent_profile(&self, profile_id: &str) -> Result<AgentProfile, String> {
        let profile = self.get_agent_profile(profile_id)?;
        if profile.kind != agent_profiles::BUILTIN {
            return Err("Only protected built-in profiles can be reset.".to_string());
        }
        let base_role = profile.base_role.as_deref().unwrap_or(&profile.role);
        let defaults = agent_profiles::default_for_role(base_role)
            .ok_or_else(|| "The protected profile contract is unavailable.".to_string())?;
        let connection = self.lock()?;
        ensure_unique_active_profile_name(
            &connection,
            &profile.project_id,
            defaults.name,
            Some(profile_id),
        )?;
        connection
            .execute(
                "UPDATE agent_profiles SET name = ?2, description = ?3,
                    base_instructions = ?4, additional_instructions = '', instructions = ?4,
                    sandbox_mode = ?5, context_file_limit = ?6, context_token_budget = ?7,
                    run_seconds = ?8, tool_call_limit = ?9, revision = revision + 1,
                    updated_at = ?10 WHERE id = ?1",
                params![
                    profile_id,
                    defaults.name,
                    defaults.description,
                    defaults.instructions,
                    defaults.sandbox_mode,
                    defaults.context_file_limit,
                    defaults.context_token_budget,
                    defaults.run_seconds,
                    defaults.tool_call_limit,
                    now()
                ],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_agent_profile(profile_id)
    }

    pub fn set_agent_profile_state(
        &self,
        profile_id: &str,
        next_state: &str,
    ) -> Result<AgentProfile, String> {
        if !matches!(
            next_state,
            agent_profiles::ACTIVE | agent_profiles::ARCHIVED
        ) {
            return Err("Choose active or archived profile state.".to_string());
        }
        let profile = self.get_agent_profile(profile_id)?;
        if profile.kind == agent_profiles::BUILTIN {
            return Err("Protected built-in profiles cannot be archived.".to_string());
        }
        let connection = self.lock()?;
        if profile.kind == agent_profiles::CUSTOM {
            if next_state == agent_profiles::ARCHIVED {
                let used_by_group: bool = connection
                    .query_row(
                        "SELECT EXISTS(
                            SELECT 1 FROM agent_group_agents ga
                            JOIN agent_groups g ON g.id = ga.group_id
                            WHERE ga.source_kind = 'library' AND ga.source_id = ?1
                              AND g.state = 'active'
                         )",
                        [profile_id],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                if used_by_group {
                    return Err(
                        "Remove this agent from active Agent Teams before archiving it."
                            .to_string(),
                    );
                }
                let is_default: bool = connection
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM project_agent_profile_links
                         WHERE profile_id = ?1 AND is_default = 1)",
                        [profile_id],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                if is_default {
                    return Err(
                        "Choose another default in every linked project before archiving this agent."
                            .to_string(),
                    );
                }
                let active_session: bool = connection
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM agent_sessions
                         WHERE agent_profile_id = ?1 AND ended_at IS NULL
                           AND state IN ('ready', 'active'))",
                        [profile_id],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                if active_session {
                    return Err("End active sessions before archiving this agent.".to_string());
                }
            } else {
                ensure_unique_active_library_profile_name(
                    &connection,
                    &profile.name,
                    Some(profile_id),
                )?;
            }
            connection
                .execute(
                    "UPDATE agent_profile_library
                     SET state = ?2, revision = revision + 1, updated_at = ?3
                     WHERE id = ?1",
                    params![profile_id, next_state, now()],
                )
                .map_err(db_error)?;
            drop(connection);
            return self.get_agent_profile(profile_id);
        }
        if next_state == agent_profiles::ARCHIVED {
            if profile.is_default {
                return Err("Choose another default profile before archiving this one.".to_string());
            }
            let active_session: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM agent_sessions
                     WHERE agent_profile_id = ?1 AND ended_at IS NULL AND state IN ('ready', 'active'))",
                    [profile_id],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if active_session {
                return Err("End the active session before archiving this profile.".to_string());
            }
        } else {
            ensure_unique_active_profile_name(
                &connection,
                &profile.project_id,
                &profile.name,
                Some(profile_id),
            )?;
        }
        connection
            .execute(
                "UPDATE agent_profiles SET state = ?2, revision = revision + 1,
                    updated_at = ?3 WHERE id = ?1",
                params![profile_id, next_state, now()],
            )
            .map_err(db_error)?;
        drop(connection);
        self.get_agent_profile(profile_id)
    }

    pub fn validate_agent_profile_deletion(
        &self,
        profile_id: &str,
    ) -> Result<AgentProfile, String> {
        let profile = self.get_agent_profile(profile_id)?;
        if profile.kind == agent_profiles::BUILTIN {
            return Err("Protected built-in profiles cannot be deleted.".to_string());
        }
        if profile.kind == agent_profiles::CUSTOM {
            let connection = self.lock()?;
            let used_by_group: bool = connection
                .query_row(
                    "SELECT EXISTS(
                        SELECT 1 FROM agent_group_agents ga
                        JOIN agent_groups g ON g.id = ga.group_id
                        WHERE ga.source_kind = 'library' AND ga.source_id = ?1
                          AND g.state = 'active'
                     )",
                    [profile_id],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if used_by_group {
                return Err(
                    "Remove this agent from active Agent Teams before deleting it.".to_string(),
                );
            }
            let is_default: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM project_agent_profile_links
                     WHERE profile_id = ?1 AND is_default = 1)",
                    [profile_id],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if is_default {
                return Err(
                    "Choose another default in every linked project before deleting this agent."
                        .to_string(),
                );
            }
            let active_session: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM agent_sessions
                     WHERE agent_profile_id = ?1 AND ended_at IS NULL
                       AND state IN ('ready', 'active'))",
                    [profile_id],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if active_session {
                return Err("End active sessions before deleting this agent.".to_string());
            }
            return Ok(profile);
        }
        if profile.is_default {
            return Err("Choose another default profile before deleting this one.".to_string());
        }
        let connection = self.lock()?;
        let active_session: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM agent_sessions
                 WHERE agent_profile_id = ?1 AND ended_at IS NULL AND state IN ('ready', 'active'))",
                [profile_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if active_session {
            return Err("End the active session before deleting this profile.".to_string());
        }
        Ok(profile)
    }

    pub fn delete_agent_profile(&self, profile_id: &str) -> Result<(), String> {
        let profile = self.validate_agent_profile_deletion(profile_id)?;
        let connection = self.lock()?;
        let (statement, missing_error) = if profile.kind == agent_profiles::CUSTOM {
            (
                "DELETE FROM agent_profile_library WHERE id = ?1",
                "The selected agent is no longer in the library.",
            )
        } else {
            (
                "DELETE FROM agent_profiles WHERE id = ?1",
                "The selected agent profile is no longer available.",
            )
        };
        let deleted = connection
            .execute(statement, [profile_id])
            .map_err(db_error)?;
        if deleted == 0 {
            return Err(missing_error.to_string());
        }
        Ok(())
    }

    pub fn set_default_agent_profile(
        &self,
        project_id: &str,
        profile_id: &str,
    ) -> Result<AgentProfile, String> {
        let profile = self.get_agent_profile_for_project(project_id, profile_id)?;
        if profile.state != agent_profiles::ACTIVE {
            return Err("Restore this profile before making it the default.".to_string());
        }
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        transaction
            .execute(
                "UPDATE agent_profiles SET is_default = 0, updated_at = ?2
                 WHERE project_id = ?1",
                params![project_id, now()],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE project_agent_profile_links SET is_default = 0 WHERE project_id = ?1",
                [project_id],
            )
            .map_err(db_error)?;
        if profile.kind == agent_profiles::CUSTOM {
            transaction
                .execute(
                    "UPDATE project_agent_profile_links SET is_default = 1
                     WHERE project_id = ?1 AND profile_id = ?2",
                    params![project_id, profile_id],
                )
                .map_err(db_error)?;
        } else {
            transaction
                .execute(
                    "UPDATE agent_profiles SET is_default = 1, updated_at = ?3
                     WHERE project_id = ?1 AND id = ?2",
                    params![project_id, profile_id, now()],
                )
                .map_err(db_error)?;
        }
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_agent_profile_for_project(project_id, profile_id)
    }

    pub fn set_agent_profile_link(
        &self,
        project_id: &str,
        profile_id: &str,
        linked: bool,
    ) -> Result<(), String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        let profile_exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM agent_profile_library WHERE id = ?1)",
                [profile_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !profile_exists {
            return Err("The selected agent is no longer in the CNERD library.".to_string());
        }
        if linked {
            connection
                .execute(
                    "INSERT INTO project_agent_profile_links(
                        project_id, profile_id, is_default, attachment_mode, created_at
                     ) VALUES(?1, ?2, 0, 'link', ?3)
                     ON CONFLICT(project_id, profile_id) DO UPDATE SET
                        attachment_mode = 'link', destination_path = NULL,
                        source_fingerprint = NULL, source_group_id = NULL",
                    params![project_id, profile_id, now()],
                )
                .map_err(db_error)?;
            return Ok(());
        }
        let is_default: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM project_agent_profile_links
                 WHERE project_id = ?1 AND profile_id = ?2 AND is_default = 1)",
                params![project_id, profile_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if is_default {
            return Err("Choose another default agent before unlinking this one.".to_string());
        }
        let active_session: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM agent_sessions
                 WHERE project_id = ?1 AND agent_profile_id = ?2
                   AND ended_at IS NULL AND state IN ('ready', 'active'))",
                params![project_id, profile_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if active_session {
            return Err("End the active session before unlinking this agent.".to_string());
        }
        connection
            .execute(
                "DELETE FROM project_agent_profile_links
                 WHERE project_id = ?1 AND profile_id = ?2",
                params![project_id, profile_id],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn set_agent_profile_attachment(
        &self,
        project_id: &str,
        profile_id: &str,
        attachment_mode: &str,
        destination_path: &str,
        source_fingerprint: &str,
    ) -> Result<(), String> {
        if attachment_mode != "copy" {
            return Err("Only portable agent-copy attachments can be recorded here.".to_string());
        }
        self.get_project(project_id)?;
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO project_agent_profile_links(
                    project_id, profile_id, is_default, attachment_mode,
                    destination_path, source_fingerprint, created_at
                 ) VALUES(?1, ?2, 0, 'copy', ?3, ?4, ?5)
                 ON CONFLICT(project_id, profile_id) DO UPDATE SET
                    attachment_mode = 'copy', destination_path = excluded.destination_path,
                    source_fingerprint = excluded.source_fingerprint",
                params![
                    project_id,
                    profile_id,
                    destination_path,
                    source_fingerprint,
                    now()
                ],
            )
            .map_err(db_error)?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn reconcile_canceled_forge_attachment(
        &self,
        project: &str,
        profile: &str,
        target: &str,
        digest: &str,
        prior: Option<&(String, Option<String>, Option<String>)>,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        match prior {
            Some((mode, path, hash)) => {
                connection.execute(
                    "UPDATE project_agent_profile_links SET attachment_mode=?1, destination_path=?2, source_fingerprint=?3
                     WHERE project_id=?4 AND profile_id=?5 AND attachment_mode='copy' AND destination_path=?6 AND source_fingerprint=?7",
                    params![mode, path, hash, project, profile, target, digest],
                ).map_err(db_error)?;
            }
            None => {
                connection.execute(
                    "DELETE FROM project_agent_profile_links WHERE project_id=?1 AND profile_id=?2
                     AND attachment_mode='copy' AND destination_path=?3 AND source_fingerprint=?4 AND is_default=0 AND source_group_id IS NULL",
                    params![project, profile, target, digest],
                ).map_err(db_error)?;
            }
        }
        Ok(())
    }

    pub fn agent_profile_attachment(
        &self,
        project_id: &str,
        profile_id: &str,
    ) -> Result<Option<(String, Option<String>, Option<String>)>, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT attachment_mode, destination_path, source_fingerprint
                 FROM project_agent_profile_links
                 WHERE project_id = ?1 AND profile_id = ?2",
                params![project_id, profile_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(db_error)
    }

    pub fn linked_project_paths_for_agent(&self, profile_id: &str) -> Result<Vec<String>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT projects.workspace_path
                 FROM project_agent_profile_links links
                 JOIN projects ON projects.id = links.project_id
                 WHERE links.profile_id = ?1
                 ORDER BY projects.name COLLATE NOCASE",
            )
            .map_err(db_error)?;
        statement
            .query_map([profile_id], |row| row.get(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_ask_codex_history(
        &self,
        project_id: &str,
        project_name: &str,
        target_kind: &str,
        target_id: Option<&str>,
        target_name: &str,
        target_path: Option<&str>,
        question: &str,
        base_name: &str,
        base_description: &str,
        base_instructions: &str,
        draft_fingerprint: &str,
    ) -> Result<AskCodexHistoryEntry, String> {
        let question = question.trim();
        if question.is_empty() {
            return Err("Ask Codex history requires the original question.".to_string());
        }
        let timestamp = now();
        let entry = AskCodexHistoryEntry {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.to_string(),
            project_name: project_name.to_string(),
            target_kind: target_kind.to_string(),
            target_id: target_id.map(str::to_string),
            target_name: target_name.to_string(),
            target_path: target_path.map(str::to_string),
            question: question.to_string(),
            base_name: base_name.to_string(),
            base_description: base_description.to_string(),
            base_instructions: base_instructions.to_string(),
            draft_fingerprint: draft_fingerprint.to_string(),
            proposed_name: None,
            proposed_description: None,
            proposed_instructions: None,
            rationale: None,
            session_id: None,
            run_id: None,
            proposal_id: None,
            state: "running".to_string(),
            error_summary: None,
            created_at: timestamp.clone(),
            updated_at: timestamp,
        };
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO ask_codex_history(
                    id, project_id, project_name, target_kind, target_id, target_name,
                    target_path, question, base_name, base_description, base_instructions,
                    draft_fingerprint, state, created_at, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
                params![
                    entry.id,
                    entry.project_id,
                    entry.project_name,
                    entry.target_kind,
                    entry.target_id,
                    entry.target_name,
                    entry.target_path,
                    entry.question,
                    entry.base_name,
                    entry.base_description,
                    entry.base_instructions,
                    entry.draft_fingerprint,
                    entry.state,
                    entry.created_at
                ],
            )
            .map_err(db_error)?;
        Ok(entry)
    }

    pub fn attach_ask_codex_history_session(
        &self,
        history_id: &str,
        session_id: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE ask_codex_history
                 SET session_id = ?2, updated_at = ?3
                 WHERE id = ?1 AND state = 'running'",
                params![history_id, session_id, now()],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The Ask Codex history entry is no longer available.".to_string());
        }
        Ok(())
    }

    pub fn set_ask_codex_history_draft_fingerprint(
        &self,
        history_id: &str,
        fingerprint: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE ask_codex_history SET draft_fingerprint = ?2, updated_at = ?3 WHERE id = ?1 AND state = 'running'",
                params![history_id, fingerprint, now()],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The Ask Codex history entry is no longer available.".to_string());
        }
        Ok(())
    }

    /// Move one portable team discussion, its session, and proposal atomically.
    pub fn move_ask_codex_history(
        &self,
        history_id: &str,
        expected_project_id: &str,
        destination_project_id: &str,
    ) -> Result<AskCodexHistoryEntry, String> {
        let mut connection = self.lock()?;
        let tx = connection.transaction().map_err(db_error)?;
        let (source, kind, state, session_id, proposal_id): (String, String, String, Option<String>, Option<String>) = tx.query_row(
            "SELECT project_id, target_kind, state, session_id, proposal_id FROM ask_codex_history WHERE id = ?1",
            [history_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        ).map_err(db_error)?;
        if source != expected_project_id {
            return Err(
                "This discussion moved since it was opened. Refresh History and try again.".into(),
            );
        }
        if kind != "agent-team-pack" {
            return Err("Only team-creation discussions can move. Other proposals refer to files or agents in their original project.".into());
        }
        if state == "running" {
            return Err("Wait for team generation to finish before moving this discussion.".into());
        }
        let (destination_name, environment_id): (String, String) = tx.query_row(
            "SELECT p.name, e.id FROM projects p JOIN environments e ON e.project_id = p.id AND e.kind = 'primary'
             WHERE p.id = ?1 AND p.detached_at IS NULL AND e.archived_at IS NULL AND e.removed_at IS NULL",
            [destination_project_id], |row| Ok((row.get(0)?, row.get(1)?)),
        ).map_err(|_| "Choose an available destination project.".to_string())?;
        if source == destination_project_id {
            return Err("This discussion already belongs to that project.".into());
        }
        if let Some(session_id) = &session_id {
            let session: Option<(String, Option<String>, Option<String>, Option<String>)> = tx.query_row(
                "SELECT project_id, workflow_run_id, workflow_participant_id, ended_at FROM agent_sessions WHERE id = ?1",
                [session_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            ).optional().map_err(db_error)?;
            if let Some((project_id, workflow, participant, ended_at)) = session {
                if project_id != source || workflow.is_some() || participant.is_some() {
                    return Err(
                        "This session cannot be moved independently of its workflow.".into(),
                    );
                }
                if ended_at.is_none() {
                    return Err("Close the linked session before moving this discussion.".into());
                }
                let blocked: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM ask_codex_history WHERE session_id = ?1 AND id != ?2)
                     OR EXISTS(SELECT 1 FROM task_runs WHERE session_id = ?1 AND state IN ('requested', 'running'))
                     OR EXISTS(SELECT 1 FROM definition_proposals WHERE run_id IN (SELECT id FROM task_runs WHERE session_id = ?1) AND id != COALESCE(?3, ''))",
                    params![session_id, history_id, proposal_id], |row| row.get(0),
                ).map_err(db_error)?;
                if blocked {
                    return Err("This session has active work or other discussions. It cannot be moved as a single History entry.".into());
                }
                move_session_history(&tx, session_id, destination_project_id, &environment_id)?;
            }
        }
        if let Some(proposal_id) = proposal_id {
            tx.execute(
                "UPDATE definition_proposals SET project_id = ?2 WHERE id = ?1 AND project_id = ?3",
                params![proposal_id, destination_project_id, source],
            )
            .map_err(db_error)?;
        }
        tx.execute(
            "UPDATE ask_codex_history SET project_id = ?2, project_name = ?3 WHERE id = ?1",
            params![history_id, destination_project_id, destination_name],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        drop(connection);
        self.get_ask_codex_history(history_id)
    }

    pub fn mark_ask_codex_history_failed(
        &self,
        history_id: &str,
        error: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE ask_codex_history
                 SET state = 'failed', error_summary = ?2, updated_at = ?3
                 WHERE id = ?1 AND state = 'running'",
                params![history_id, error, now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn list_ask_codex_history(&self) -> Result<Vec<AskCodexHistorySummary>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, project_id, project_name, target_kind, target_id, target_name,
                        target_path, question, state, proposed_instructions IS NOT NULL,
                        session_id, run_id, created_at, updated_at
                 FROM ask_codex_history
                 ORDER BY created_at DESC",
            )
            .map_err(db_error)?;
        statement
            .query_map([], ask_codex_history_summary_from_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)
    }

    pub fn get_ask_codex_history(&self, history_id: &str) -> Result<AskCodexHistoryEntry, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, project_id, project_name, target_kind, target_id, target_name,
                        target_path, question, base_name, base_description, base_instructions,
                        draft_fingerprint, proposed_name, proposed_description,
                        proposed_instructions, rationale, session_id, run_id, proposal_id,
                        state, error_summary, created_at, updated_at
                 FROM ask_codex_history WHERE id = ?1",
                [history_id],
                ask_codex_history_entry_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The Ask Codex history entry is no longer available.".to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_definition_proposal(
        &self,
        project_id: &str,
        target_kind: &str,
        target_id: Option<&str>,
        base_revision: Option<i64>,
        draft_fingerprint: &str,
        proposed_name: &str,
        proposed_description: &str,
        proposed_instructions: &str,
        rationale: &str,
        run_id: &str,
        session_id: &str,
        history_id: &str,
    ) -> Result<DefinitionProposal, String> {
        self.get_project(project_id)?;
        let timestamp = now();
        let proposal = DefinitionProposal {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.to_string(),
            target_kind: target_kind.to_string(),
            target_id: target_id.map(str::to_string),
            base_revision,
            draft_fingerprint: draft_fingerprint.to_string(),
            proposed_name: proposed_name.to_string(),
            proposed_description: proposed_description.to_string(),
            proposed_instructions: proposed_instructions.to_string(),
            rationale: rationale.to_string(),
            run_id: run_id.to_string(),
            state: "proposed".to_string(),
            created_at: timestamp.clone(),
            updated_at: timestamp,
        };
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        transaction
            .execute(
                "INSERT INTO definition_proposals(
                    id, project_id, target_kind, target_id, base_revision, draft_fingerprint,
                    proposed_name, proposed_description, proposed_instructions, rationale,
                    run_id, state, created_at, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
                params![
                    proposal.id,
                    proposal.project_id,
                    proposal.target_kind,
                    proposal.target_id,
                    proposal.base_revision,
                    proposal.draft_fingerprint,
                    proposal.proposed_name,
                    proposal.proposed_description,
                    proposal.proposed_instructions,
                    proposal.rationale,
                    proposal.run_id,
                    proposal.state,
                    proposal.created_at
                ],
            )
            .map_err(db_error)?;
        let history_changed = transaction
            .execute(
                "UPDATE ask_codex_history
                 SET proposed_name = ?2, proposed_description = ?3,
                     proposed_instructions = ?4, rationale = ?5, session_id = ?6,
                     run_id = ?7, proposal_id = ?8, state = 'proposed',
                     error_summary = NULL, updated_at = ?9
                 WHERE id = ?1 AND state = 'running'",
                params![
                    history_id,
                    proposal.proposed_name,
                    proposal.proposed_description,
                    proposal.proposed_instructions,
                    proposal.rationale,
                    session_id,
                    proposal.run_id,
                    proposal.id,
                    proposal.updated_at
                ],
            )
            .map_err(db_error)?;
        if history_changed == 0 {
            return Err("The Ask Codex history entry is no longer available.".to_string());
        }
        transaction.commit().map_err(db_error)?;
        Ok(proposal)
    }

    pub fn set_definition_proposal_state(
        &self,
        proposal_id: &str,
        proposal_state: &str,
    ) -> Result<(), String> {
        if !matches!(proposal_state, "used" | "rejected") {
            return Err("Choose used or rejected proposal state.".to_string());
        }
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let timestamp = now();
        let changed = transaction
            .execute(
                "UPDATE definition_proposals SET state = ?2, updated_at = ?3 WHERE id = ?1",
                params![proposal_id, proposal_state, timestamp],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The AI proposal is no longer available.".to_string());
        }
        transaction
            .execute(
                "UPDATE ask_codex_history SET state = ?2, updated_at = ?3
                 WHERE proposal_id = ?1",
                params![proposal_id, proposal_state, timestamp],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        Ok(())
    }

    pub fn save_github_source(
        &self,
        inspection: &GitHubSourceInspection,
        quarantine_path: &str,
    ) -> Result<(), String> {
        self.get_project(&inspection.project_id)?;
        let encoded = serde_json::to_string(inspection)
            .map_err(|error| format!("The source inspection could not be stored: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO remote_sources(
                    id, project_id, repository_url, requested_ref, resolved_commit,
                    selected_path, quarantine_path, inspection_json, created_at, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
                params![
                    inspection.id,
                    inspection.project_id,
                    inspection.repository_url,
                    inspection.requested_ref,
                    inspection.resolved_commit,
                    inspection.selected_path,
                    quarantine_path,
                    encoded,
                    inspection.inspected_at,
                ],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn get_github_source(
        &self,
        source_id: &str,
    ) -> Result<(GitHubSourceInspection, String), String> {
        let connection = self.lock()?;
        let row = connection
            .query_row(
                "SELECT inspection_json, quarantine_path FROM remote_sources WHERE id = ?1",
                params![source_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The reviewed source is no longer available.".to_string())?;
        let inspection = serde_json::from_str(&row.0)
            .map_err(|error| format!("The saved source inspection is invalid: {error}"))?;
        Ok((inspection, row.1))
    }

    pub fn list_github_sources(
        &self,
        project_id: &str,
    ) -> Result<Vec<GitHubSourceInspection>, String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT inspection_json FROM remote_sources
                 WHERE project_id = ?1 ORDER BY created_at DESC",
            )
            .map_err(db_error)?;
        let encoded = statement
            .query_map(params![project_id], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        encoded
            .into_iter()
            .map(|value| {
                serde_json::from_str(&value)
                    .map_err(|error| format!("A saved source inspection is invalid: {error}"))
            })
            .collect()
    }

    pub fn review_github_source_items(
        &self,
        source_id: &str,
        item_ids: &[String],
    ) -> Result<GitHubSourceInspection, String> {
        if item_ids.is_empty() {
            return Err("Select at least one definition to review.".to_string());
        }
        let (mut inspection, _) = self.get_github_source(source_id)?;
        for item in &mut inspection.items {
            if item_ids.contains(&item.id) {
                if item.structurally_blocked {
                    return Err(format!(
                        "{} is structurally blocked and cannot be reviewed for import.",
                        item.name
                    ));
                }
                item.review_status = "reviewed".to_string();
            }
        }
        inspection.state = if inspection
            .items
            .iter()
            .any(|item| item.review_status == "reviewed")
        {
            "reviewed".to_string()
        } else {
            "findings".to_string()
        };
        let encoded = serde_json::to_string(&inspection)
            .map_err(|error| format!("The source review could not be stored: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE remote_sources SET inspection_json = ?2, updated_at = ?3 WHERE id = ?1",
                params![source_id, encoded, now()],
            )
            .map_err(db_error)?;
        Ok(inspection)
    }

    pub fn append_github_source_ai_findings(
        &self,
        source_id: &str,
        mut findings: Vec<SourceFinding>,
        run_id: &str,
    ) -> Result<GitHubSourceInspection, String> {
        let (mut inspection, _) = self.get_github_source(source_id)?;
        for finding in &mut findings {
            finding.category = format!("ai-review: {}", finding.category);
            finding
                .affected_files
                .push(format!("Reviewer run {}", &run_id[..run_id.len().min(8)]));
        }
        inspection.findings.extend(findings);
        let encoded = serde_json::to_string(&inspection)
            .map_err(|error| format!("The AI review findings could not be stored: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE remote_sources SET inspection_json = ?2, updated_at = ?3 WHERE id = ?1",
                params![source_id, encoded, now()],
            )
            .map_err(db_error)?;
        Ok(inspection)
    }

    pub fn mark_github_source_item_installed(
        &self,
        source_id: &str,
        item_id: &str,
    ) -> Result<(), String> {
        let (mut inspection, _) = self.get_github_source(source_id)?;
        let item = inspection
            .items
            .iter_mut()
            .find(|item| item.id == item_id)
            .ok_or_else(|| "The imported source item is no longer available.".to_string())?;
        item.project_state = "exact".to_string();
        let encoded = serde_json::to_string(&inspection)
            .map_err(|error| format!("The imported source state could not be stored: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE remote_sources SET inspection_json = ?2, updated_at = ?3 WHERE id = ?1",
                params![source_id, encoded, now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn create_session(
        &self,
        project_id: &str,
        provider_id: &str,
        provider_session_ref: &str,
        profile: &AgentProfile,
        available_skills: &[AvailableSkillSnapshot],
    ) -> Result<AgentSession, String> {
        self.create_session_with_target(
            project_id,
            provider_id,
            provider_session_ref,
            profile,
            available_skills,
            &profile.default_execution_target,
            None,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_session_with_target(
        &self,
        project_id: &str,
        provider_id: &str,
        provider_session_ref: &str,
        profile: &AgentProfile,
        available_skills: &[AvailableSkillSnapshot],
        execution_target: &AgentExecutionTarget,
        workflow_run_id: Option<&str>,
        workflow_participant_id: Option<&str>,
    ) -> Result<AgentSession, String> {
        self.create_session_with_environment_target(
            project_id,
            provider_id,
            provider_session_ref,
            profile,
            available_skills,
            execution_target,
            workflow_run_id,
            workflow_participant_id,
            None,
            ApprovalMode::Manual,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_session_with_environment_target(
        &self,
        project_id: &str,
        provider_id: &str,
        provider_session_ref: &str,
        profile: &AgentProfile,
        available_skills: &[AvailableSkillSnapshot],
        execution_target: &AgentExecutionTarget,
        workflow_run_id: Option<&str>,
        workflow_participant_id: Option<&str>,
        environment_id: Option<&str>,
        approval_mode: ApprovalMode,
        requested_sandbox_override: Option<SandboxLevel>,
    ) -> Result<AgentSession, String> {
        self.get_project(project_id)?;
        if profile.project_id != project_id {
            return Err("Choose an agent profile from this project.".to_string());
        }
        let environment = match environment_id {
            Some(environment_id) => self.get_environment(environment_id)?,
            None => self.primary_environment(project_id)?,
        };
        if environment.project_id != project_id {
            return Err("Choose an environment from this project.".to_string());
        }
        if environment.state != EnvironmentState::Ready {
            return Err("The selected environment is not ready for a new session.".to_string());
        }
        let requested_sandbox_mode = requested_sandbox_override
            .map(Ok)
            .unwrap_or_else(|| SandboxLevel::from_storage(&profile.sandbox_mode))?;
        let machine_permission_ceiling = self.machine_permission_ceiling()?;
        let mut permission_policy = permissions::effective_policy(
            requested_sandbox_mode,
            machine_permission_ceiling,
            approval_mode,
            EscalationPolicy::Ask,
        );
        if provider_id == providers::OPENAI_COMPATIBLE_PROVIDER_ID
            && permission_policy.effective != SandboxLevel::ReadOnly
        {
            permission_policy.effective = SandboxLevel::ReadOnly;
            permission_policy.clamp_reason = Some(
                "The OpenAI-compatible adapter reduced this session to read-only because it exposes no execution tools."
                    .to_string(),
            );
        }
        let started_at = now();
        let session = AgentSession {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.to_string(),
            provider_id: provider_id.to_string(),
            provider_session_ref: provider_session_ref.to_string(),
            execution_target: execution_target.clone(),
            workflow_run_id: workflow_run_id.map(str::to_string),
            workflow_participant_id: workflow_participant_id.map(str::to_string),
            environment_id: environment.id,
            agent_profile_id: Some(profile.id.clone()),
            agent_profile_name: profile.name.clone(),
            agent_profile_role: profile.role.clone(),
            agent_profile_description: profile.description.clone(),
            agent_profile_instructions: profile.instructions.clone(),
            available_skills: available_skills.to_vec(),
            routing_lock: None,
            sandbox_mode: permission_policy.effective.as_storage_str().to_string(),
            requested_sandbox_mode: permission_policy.requested,
            machine_permission_ceiling: permission_policy.machine_ceiling,
            approval_mode: permission_policy.approval_mode,
            escalation_policy: permission_policy.escalation_policy,
            permission_clamp_reason: permission_policy.clamp_reason,
            context_file_limit: profile.context_file_limit,
            context_token_budget: profile.context_token_budget,
            run_seconds: profile.run_seconds,
            tool_call_limit: profile.tool_call_limit,
            state: "ready".to_string(),
            started_at: started_at.clone(),
            last_activity_at: started_at,
            ended_at: None,
            archived_at: None,
        };
        let available_skills_json = serde_json::to_string(&session.available_skills)
            .map_err(|error| format!("Available skill snapshots could not be encoded: {error}"))?;
        let execution_target_json = serde_json::to_string(&session.execution_target)
            .map_err(|error| format!("Execution target could not be encoded: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO agent_sessions (
                    id, project_id, provider_id, provider_session_ref, execution_target_json,
                    workflow_run_id, workflow_participant_id, environment_id, agent_profile_id,
                    agent_profile_name, agent_profile_role, agent_profile_description,
                    agent_profile_instructions, available_skills_json, routing_lock_json, sandbox_mode,
                    requested_sandbox_mode, machine_permission_ceiling, approval_mode,
                    escalation_policy, permission_clamp_reason, context_file_limit,
                    context_token_budget, run_seconds, tool_call_limit, state, started_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                           NULL, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)",
                params![
                    session.id,
                    session.project_id,
                    session.provider_id,
                    session.provider_session_ref,
                    execution_target_json,
                    session.workflow_run_id,
                    session.workflow_participant_id,
                    session.environment_id,
                    session.agent_profile_id,
                    session.agent_profile_name,
                    session.agent_profile_role,
                    session.agent_profile_description,
                    session.agent_profile_instructions,
                    available_skills_json,
                    session.sandbox_mode,
                    session.requested_sandbox_mode.as_storage_str(),
                    session.machine_permission_ceiling.as_storage_str(),
                    approval_mode_text(session.approval_mode),
                    escalation_policy_text(session.escalation_policy),
                    session.permission_clamp_reason,
                    session.context_file_limit,
                    session.context_token_budget,
                    session.run_seconds,
                    session.tool_call_limit,
                    session.state,
                    session.started_at
                ],
            )
            .map_err(db_error)?;
        Ok(session)
    }

    pub fn clone_session_history(
        &self,
        source_session_id: &str,
        target_session_id: &str,
        through_run_id: &str,
    ) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let (source_project_id, source_thread_id): (String, String) = transaction
            .query_row(
                "SELECT project_id, provider_session_ref FROM agent_sessions WHERE id = ?1",
                [source_session_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The source session is no longer available.".to_string())?;
        let (target_project_id, target_thread_id): (String, String) = transaction
            .query_row(
                "SELECT project_id, provider_session_ref FROM agent_sessions WHERE id = ?1",
                [target_session_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The branched session is no longer available.".to_string())?;
        if source_project_id != target_project_id {
            return Err("A conversation branch must stay in the same project.".to_string());
        }

        let run_ids = {
            let mut statement = transaction
                .prepare(
                    "SELECT id FROM task_runs WHERE session_id = ?1
                     ORDER BY started_at, id",
                )
                .map_err(db_error)?;
            statement
                .query_map([source_session_id], |row| row.get::<_, String>(0))
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        let boundary = run_ids
            .iter()
            .position(|run_id| run_id == through_run_id)
            .ok_or_else(|| "The selected response is no longer in this session.".to_string())?;

        for source_run_id in run_ids.into_iter().take(boundary + 1) {
            let (
                prompt,
                assembled_prompt,
                applied_skills_json,
                skill_check_enabled,
                web_research_mode,
                attachments_json,
                state,
                started_at,
                ended_at,
                error_summary,
            ): (
                String,
                Option<String>,
                String,
                bool,
                String,
                String,
                String,
                String,
                Option<String>,
                Option<String>,
            ) = transaction
                .query_row(
                    "SELECT prompt, assembled_prompt, applied_skills_json, skill_check_enabled,
                            web_research_mode, attachments_json, state, started_at, ended_at,
                            error_summary
                     FROM task_runs WHERE id = ?1",
                    [&source_run_id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                            row.get(6)?,
                            row.get(7)?,
                            row.get(8)?,
                            row.get(9)?,
                        ))
                    },
                )
                .map_err(db_error)?;
            let target_run_id = Uuid::new_v4().to_string();
            transaction
                .execute(
                    "INSERT INTO task_runs(
                        id, session_id, prompt, assembled_prompt, applied_skills_json,
                        skill_check_enabled, web_research_mode, attachments_json, run_purpose,
                        state, started_at, ended_at, error_summary
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'branched-history', ?9, ?10, ?11, ?12)",
                    params![
                        target_run_id,
                        target_session_id,
                        prompt,
                        assembled_prompt,
                        applied_skills_json,
                        skill_check_enabled,
                        web_research_mode,
                        attachments_json,
                        state,
                        started_at,
                        ended_at,
                        error_summary
                    ],
                )
                .map_err(db_error)?;

            let events = {
                let mut statement = transaction
                    .prepare(
                        "SELECT sequence, event_type, payload, created_at
                         FROM agent_events WHERE run_id = ?1 ORDER BY sequence",
                    )
                    .map_err(db_error)?;
                statement
                    .query_map([&source_run_id], |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                        ))
                    })
                    .map_err(db_error)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(db_error)?
            };
            for (sequence, event_type, payload, created_at) in events {
                let rewritten_payload = serde_json::from_str::<Value>(&payload)
                    .map(|mut value| {
                        if value.pointer("/params/threadId").and_then(Value::as_str)
                            == Some(source_thread_id.as_str())
                            && let Some(thread_id) = value.pointer_mut("/params/threadId")
                        {
                            *thread_id = Value::String(target_thread_id.clone());
                        }
                        value.to_string()
                    })
                    .unwrap_or(payload);
                transaction
                    .execute(
                        "INSERT INTO agent_events(
                            id, run_id, sequence, event_type, payload, created_at
                         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            Uuid::new_v4().to_string(),
                            target_run_id,
                            sequence,
                            event_type,
                            rewritten_payload,
                            created_at
                        ],
                    )
                    .map_err(db_error)?;
            }

            transaction
                .execute(
                    "INSERT INTO context_audits(
                        id, run_id, project_id, index_revision, strategy, selection_json, created_at
                     )
                     SELECT ?1, ?2, project_id, index_revision, strategy, selection_json, created_at
                     FROM context_audits WHERE run_id = ?3",
                    params![Uuid::new_v4().to_string(), target_run_id, source_run_id],
                )
                .map_err(db_error)?;
            transaction
                .execute(
                    "INSERT INTO routing_decisions(
                        run_id, policy_version, requested_override, recommended_tier,
                        resolved_tier, model_id, model_display_name, effort, baseline_model_id,
                        baseline_model_display_name, reasons_json, routing_available,
                        rerouted_from_model_id, rerouted_to_model_id, reroute_reason,
                        catalog_revision, created_at
                     )
                     SELECT ?1, policy_version, requested_override, recommended_tier,
                            resolved_tier, model_id, model_display_name, effort, baseline_model_id,
                            baseline_model_display_name, reasons_json, routing_available,
                            rerouted_from_model_id, rerouted_to_model_id, reroute_reason,
                            catalog_revision, created_at
                     FROM routing_decisions WHERE run_id = ?2",
                    params![target_run_id, source_run_id],
                )
                .map_err(db_error)?;
        }
        transaction.commit().map_err(db_error)
    }

    /// Reassign saved history without moving workspace files or changing session identity.
    pub fn move_session(
        &self,
        session_id: &str,
        expected_project_id: &str,
        destination_project_id: &str,
    ) -> Result<AgentSession, String> {
        // Linked team proposals must follow the same atomic move as their history.
        let history_id: Option<String> = self
            .lock()?
            .query_row(
                "SELECT id FROM ask_codex_history WHERE session_id = ?1 LIMIT 1",
                [session_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(history_id) = history_id {
            self.move_ask_codex_history(&history_id, expected_project_id, destination_project_id)?;
            return self.get_session(session_id);
        }
        let mut connection = self.lock()?;
        let tx = connection.transaction().map_err(db_error)?;
        let (source, workflow, participant, ended): (String, Option<String>, Option<String>, Option<String>) = tx.query_row(
            "SELECT project_id, workflow_run_id, workflow_participant_id, ended_at FROM agent_sessions WHERE id = ?1",
            [session_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        ).map_err(db_error)?;
        if source != expected_project_id {
            return Err("This session has moved. Refresh the project and try again.".into());
        }
        if source == destination_project_id {
            return Err("This session already belongs to that project.".into());
        }
        if workflow.is_some() || participant.is_some() {
            return Err("Workflow sessions cannot move independently of their discussion.".into());
        }
        if ended.is_none() {
            return Err("Close this session before moving it to another project.".into());
        }
        let blocked: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM task_runs WHERE session_id = ?1 AND state IN ('requested', 'running'))
             OR EXISTS(SELECT 1 FROM definition_proposals WHERE run_id IN (SELECT id FROM task_runs WHERE session_id = ?1))
             OR EXISTS(SELECT 1 FROM ask_codex_history WHERE session_id = ?1)",
            [session_id], |row| row.get(0),
        ).map_err(db_error)?;
        if blocked {
            return Err("This session has active work or project-specific proposals and cannot move independently.".into());
        }
        let environment_id: String = tx.query_row(
            "SELECT e.id FROM projects p JOIN environments e ON e.project_id = p.id AND e.kind = 'primary'
             WHERE p.id = ?1 AND p.detached_at IS NULL AND e.archived_at IS NULL AND e.removed_at IS NULL AND e.state = 'ready'",
            [destination_project_id], |row| row.get(0),
        ).map_err(|_| "Choose an available destination project.".to_string())?;
        move_session_history(&tx, session_id, destination_project_id, &environment_id)?;
        tx.commit().map_err(db_error)?;
        drop(connection);
        self.get_session(session_id)
    }

    pub fn list_sessions(&self, project_id: &str) -> Result<Vec<AgentSession>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, project_id, provider_id, provider_session_ref, agent_profile_id,
                        execution_target_json, workflow_run_id, workflow_participant_id,
                        agent_profile_name, agent_profile_role, agent_profile_description,
                        agent_profile_instructions, available_skills_json, routing_lock_json, sandbox_mode,
                        context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                        state, started_at, ended_at, archived_at, environment_id,
                        requested_sandbox_mode, machine_permission_ceiling, approval_mode,
                        escalation_policy, permission_clamp_reason,
                        MAX(
                            s.started_at,
                            COALESCE(s.ended_at, s.started_at),
                            COALESCE((SELECT MAX(started_at) FROM task_runs WHERE session_id = s.id), s.started_at),
                            COALESCE((SELECT MAX(ended_at) FROM task_runs WHERE session_id = s.id), s.started_at),
                            COALESCE((
                                SELECT MAX(agent_events.created_at)
                                FROM agent_events
                                JOIN task_runs ON task_runs.id = agent_events.run_id
                                WHERE task_runs.session_id = s.id
                            ), s.started_at)
                        ) AS last_activity_at
                 FROM agent_sessions s WHERE project_id = ?1
                 ORDER BY archived_at IS NOT NULL, last_activity_at DESC",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([project_id], session_from_row)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    pub fn attach_session_to_workflow(
        &self,
        session_id: &str,
        workflow_run_id: &str,
        participant_id: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE agent_sessions
                 SET workflow_run_id = ?2, workflow_participant_id = ?3
                 WHERE id = ?1",
                params![session_id, workflow_run_id, participant_id],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The selected session is no longer available.".to_string());
        }
        Ok(())
    }

    pub fn get_session(&self, session_id: &str) -> Result<AgentSession, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, project_id, provider_id, provider_session_ref, agent_profile_id,
                        execution_target_json, workflow_run_id, workflow_participant_id,
                        agent_profile_name, agent_profile_role, agent_profile_description,
                        agent_profile_instructions, available_skills_json, routing_lock_json, sandbox_mode,
                        context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                        state, started_at, ended_at, archived_at, environment_id,
                        requested_sandbox_mode, machine_permission_ceiling, approval_mode,
                        escalation_policy, permission_clamp_reason,
                        MAX(
                            s.started_at,
                            COALESCE(s.ended_at, s.started_at),
                            COALESCE((SELECT MAX(started_at) FROM task_runs WHERE session_id = s.id), s.started_at),
                            COALESCE((SELECT MAX(ended_at) FROM task_runs WHERE session_id = s.id), s.started_at),
                            COALESCE((
                                SELECT MAX(agent_events.created_at)
                                FROM agent_events
                                JOIN task_runs ON task_runs.id = agent_events.run_id
                                WHERE task_runs.session_id = s.id
                            ), s.started_at)
                        ) AS last_activity_at
                 FROM agent_sessions s WHERE id = ?1",
                [session_id],
                session_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected session is no longer available.".to_string())
    }

    pub fn mark_session_resumed(&self, session_id: &str) -> Result<AgentSession, String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE agent_sessions
                 SET state = 'ready', ended_at = NULL, archived_at = NULL
                 WHERE id = ?1",
                [session_id],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The selected session is no longer available.".to_string());
        }
        connection
            .query_row(
                "SELECT id, project_id, provider_id, provider_session_ref, agent_profile_id,
                        execution_target_json, workflow_run_id, workflow_participant_id,
                        agent_profile_name, agent_profile_role, agent_profile_description,
                        agent_profile_instructions, available_skills_json, routing_lock_json, sandbox_mode,
                        context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                        state, started_at, ended_at, archived_at, environment_id,
                        requested_sandbox_mode, machine_permission_ceiling, approval_mode,
                        escalation_policy, permission_clamp_reason,
                        MAX(
                            s.started_at,
                            COALESCE(s.ended_at, s.started_at),
                            COALESCE((SELECT MAX(started_at) FROM task_runs WHERE session_id = s.id), s.started_at),
                            COALESCE((SELECT MAX(ended_at) FROM task_runs WHERE session_id = s.id), s.started_at),
                            COALESCE((
                                SELECT MAX(agent_events.created_at)
                                FROM agent_events
                                JOIN task_runs ON task_runs.id = agent_events.run_id
                                WHERE task_runs.session_id = s.id
                            ), s.started_at)
                        ) AS last_activity_at
                 FROM agent_sessions s WHERE id = ?1",
                [session_id],
                session_from_row,
            )
            .map_err(db_error)
    }

    pub fn replace_empty_session_provider_ref(
        &self,
        session_id: &str,
        expected_provider_ref: &str,
        replacement_provider_ref: &str,
    ) -> Result<(), String> {
        if replacement_provider_ref.trim().is_empty() {
            return Err("Codex did not return a replacement thread identifier.".to_string());
        }
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE agent_sessions
                 SET provider_session_ref = ?3
                 WHERE id = ?1
                   AND provider_session_ref = ?2
                   AND NOT EXISTS (
                       SELECT 1 FROM task_runs WHERE session_id = ?1
                   )",
                params![session_id, expected_provider_ref, replacement_provider_ref],
            )
            .map_err(db_error)?;
        if changed == 1 {
            return Ok(());
        }
        let current = connection
            .query_row(
                "SELECT provider_session_ref,
                        EXISTS(SELECT 1 FROM task_runs WHERE session_id = ?1)
                 FROM agent_sessions WHERE id = ?1",
                [session_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
            )
            .optional()
            .map_err(db_error)?;
        match current {
            None => Err("The selected session is no longer available.".to_string()),
            Some((_, true)) => Err(
                "CNERD will not replace a provider thread after the session has task history."
                    .to_string(),
            ),
            Some((current_ref, false)) if current_ref != expected_provider_ref => {
                Err("The session's provider thread changed while it was being resumed.".to_string())
            }
            Some(_) => Err("The empty session thread could not be replaced.".to_string()),
        }
    }

    pub fn set_session_archived(
        &self,
        session_id: &str,
        archived: bool,
    ) -> Result<AgentSession, String> {
        let connection = self.lock()?;
        ensure_session_is_not_running(&connection, session_id)?;
        let changed = if archived {
            connection.execute(
                "UPDATE agent_sessions SET archived_at = ?2 WHERE id = ?1",
                params![session_id, now()],
            )
        } else {
            connection.execute(
                "UPDATE agent_sessions SET archived_at = NULL WHERE id = ?1",
                [session_id],
            )
        }
        .map_err(db_error)?;
        if changed == 0 {
            return Err("The selected session is no longer available.".to_string());
        }
        connection
            .query_row(
                "SELECT id, project_id, provider_id, provider_session_ref, agent_profile_id,
                        execution_target_json, workflow_run_id, workflow_participant_id,
                        agent_profile_name, agent_profile_role, agent_profile_description,
                        agent_profile_instructions, available_skills_json, routing_lock_json, sandbox_mode,
                        context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                        state, started_at, ended_at, archived_at, environment_id,
                        requested_sandbox_mode, machine_permission_ceiling, approval_mode,
                        escalation_policy, permission_clamp_reason,
                        MAX(
                            s.started_at,
                            COALESCE(s.ended_at, s.started_at),
                            COALESCE((SELECT MAX(started_at) FROM task_runs WHERE session_id = s.id), s.started_at),
                            COALESCE((SELECT MAX(ended_at) FROM task_runs WHERE session_id = s.id), s.started_at),
                            COALESCE((
                                SELECT MAX(agent_events.created_at)
                                FROM agent_events
                                JOIN task_runs ON task_runs.id = agent_events.run_id
                                WHERE task_runs.session_id = s.id
                            ), s.started_at)
                        ) AS last_activity_at
                 FROM agent_sessions s WHERE id = ?1",
                [session_id],
                session_from_row,
            )
            .map_err(db_error)
    }

    pub fn set_session_approval_mode(
        &self,
        session_id: &str,
        approval_mode: ApprovalMode,
    ) -> Result<AgentSession, String> {
        let changed = self
            .lock()?
            .execute(
                "UPDATE agent_sessions SET approval_mode = ?2 WHERE id = ?1",
                params![session_id, approval_mode_text(approval_mode)],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The selected session is no longer available.".to_string());
        }
        self.get_session(session_id)
    }

    pub fn delete_session(&self, session_id: &str) -> Result<(), String> {
        let connection = self.lock()?;
        ensure_session_is_not_running(&connection, session_id)?;
        let changed = connection
            .execute("DELETE FROM agent_sessions WHERE id = ?1", [session_id])
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The selected session is no longer available.".to_string());
        }
        Ok(())
    }

    pub fn save_session_routing_lock(
        &self,
        session_id: &str,
        routing_lock: &SessionRoutingLock,
    ) -> Result<(), String> {
        let encoded = serde_json::to_string(routing_lock)
            .map_err(|error| format!("Session model selection could not be saved: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE agent_sessions SET routing_lock_json = ?2 WHERE id = ?1",
                params![session_id, encoded],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn list_delivery_workflows(
        &self,
        project_id: &str,
    ) -> Result<Vec<DeliveryWorkflow>, String> {
        self.get_project(project_id)?;
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id FROM delivery_workflows
                 WHERE project_id = ?1
                 ORDER BY created_at DESC",
            )
            .map_err(db_error)?;
        let workflow_ids = statement
            .query_map([project_id], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        drop(statement);
        workflow_ids
            .iter()
            .map(|workflow_id| load_delivery_workflow(&connection, workflow_id))
            .collect()
    }

    pub fn create_delivery_workflow(
        &self,
        project_id: &str,
        objective: &str,
        retry_limit: i64,
    ) -> Result<DeliveryWorkflow, String> {
        self.create_delivery_workflow_in_environment(project_id, objective, retry_limit, None)
    }

    pub fn create_delivery_workflow_in_environment(
        &self,
        project_id: &str,
        objective: &str,
        retry_limit: i64,
        environment_id: Option<&str>,
    ) -> Result<DeliveryWorkflow, String> {
        self.get_project(project_id)?;
        let environment = match environment_id {
            Some(environment_id) => self.get_environment(environment_id)?,
            None => self.primary_environment(project_id)?,
        };
        if environment.project_id != project_id {
            return Err("Choose an environment from this project.".to_string());
        }
        if environment.state != EnvironmentState::Ready {
            return Err("The selected environment is not ready for a workflow.".to_string());
        }
        if !self.project_supports_software_delivery(project_id)? {
            return Err(
                "Software delivery workflows are available only to Software Development projects."
                    .to_string(),
            );
        }
        let objective = workflows::validate_objective(objective)?;
        workflows::validate_retry_limit(retry_limit)?;
        let timestamp = now();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let workflow_id = insert_delivery_workflow(
            &transaction,
            project_id,
            &environment.id,
            &objective,
            retry_limit,
            &timestamp,
        )?;
        transaction.commit().map_err(db_error)?;
        load_delivery_workflow(&connection, &workflow_id)
    }

    pub fn prepare_workflow_step(&self, step_id: &str) -> Result<WorkflowStepLaunch, String> {
        let machine_ceiling = self.machine_permission_ceiling()?;
        let connection = self.lock()?;
        let workflow_id = connection
            .query_row(
                "SELECT workflow_id FROM workflow_steps WHERE id = ?1",
                [step_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected workflow stage is no longer available.".to_string())?;
        let workflow = load_delivery_workflow(&connection, &workflow_id)?;
        if workflow.state != workflows::ACTIVE {
            return Err("This workflow is no longer active.".to_string());
        }
        let step = workflow
            .steps
            .iter()
            .find(|step| step.id == step_id)
            .ok_or_else(|| "The selected workflow stage is no longer available.".to_string())?;
        if step.state != workflows::READY {
            return Err("This workflow stage is not ready to start.".to_string());
        }
        if step.role == agent_profiles::BUILDER && machine_ceiling == SandboxLevel::ReadOnly {
            return Err(
                "The Builder stage needs workspace-write access, but the machine ceiling is read-only. Raise the ceiling before starting this stage."
                    .to_string(),
            );
        }
        for prior in workflow.steps.iter().filter(|s| s.position < step.position) {
            quality::require_run(
                &connection,
                prior
                    .run_id
                    .as_deref()
                    .ok_or("Prior stage has no quality-assessed run")?,
                false,
            )?;
        }
        if workflow
            .steps
            .iter()
            .any(|prior| prior.position + 1 == step.position && prior.auto_continue)
        {
            quality::require_qualified_profile(&connection, &workflow.project_id, &step.role)?;
        }
        ensure_default_agent_profiles(&connection, &workflow.project_id)?;
        let profile_id = connection
            .query_row(
                "SELECT id FROM agent_profiles
                 WHERE project_id = ?1 AND role = ?2",
                params![workflow.project_id, step.role],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| format!("This project has no {} agent profile.", step.name))?;
        let approved_handoff = step.position.checked_sub(1).and_then(|previous_position| {
            workflow
                .steps
                .iter()
                .find(|candidate| {
                    candidate.position == previous_position
                        && candidate.state == workflows::STEP_COMPLETED
                })
                .and_then(|candidate| candidate.handoff_note.as_deref())
        });
        Ok(WorkflowStepLaunch {
            workflow_id,
            step_id: step_id.to_string(),
            environment_id: workflow.environment_id.clone(),
            profile_id,
            prompt: workflows::step_prompt(&workflow, step, approved_handoff),
        })
    }

    pub fn attach_workflow_run(
        &self,
        step_id: &str,
        run_id: &str,
    ) -> Result<DeliveryWorkflow, String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let attached: Option<String> = transaction
            .query_row(
                "SELECT workflow_id FROM workflow_steps WHERE id=?1 AND run_id=?2",
                params![step_id, run_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(workflow) = attached {
            return load_delivery_workflow(&transaction, &workflow);
        }
        let assessed: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM quality_runs WHERE run_id=?1)",
                [run_id],
                |r| r.get(0),
            )
            .map_err(db_error)?;
        if assessed {
            return Err("Workflow work must be admitted through its reserved session before execution starts".into());
        }
        let (workflow_id, project_id, role, step_state, retry_count): (
            String,
            String,
            String,
            String,
            i64,
        ) = transaction
            .query_row(
                "SELECT ws.workflow_id, dw.project_id, ws.role, ws.state, ws.retry_count
                 FROM workflow_steps ws
                 JOIN delivery_workflows dw ON dw.id = ws.workflow_id
                 WHERE ws.id = ?1 AND dw.state = ?2",
                params![step_id, workflows::ACTIVE],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The workflow stage is no longer active.".to_string())?;
        if step_state != workflows::READY {
            return Err("This workflow stage is not ready to attach a run.".to_string());
        }
        let (session_id, run_state, run_project_id, profile_role, started_at): (
            String,
            String,
            String,
            String,
            String,
        ) = transaction
            .query_row(
                "SELECT tr.session_id, tr.state, s.project_id, s.agent_profile_role,
                        tr.started_at
                 FROM task_runs tr
                 JOIN agent_sessions s ON s.id = tr.session_id
                 WHERE tr.id = ?1",
                [run_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The new task run is no longer available.".to_string())?;
        if run_project_id != project_id || profile_role != role {
            return Err("The task run does not match this workflow stage.".to_string());
        }
        let (position,stage,objective):(i64,String,String)=transaction.query_row("SELECT ws.position,ws.name,dw.objective FROM workflow_steps ws JOIN delivery_workflows dw ON dw.id=ws.workflow_id WHERE ws.id=?1",[step_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(db_error)?;
        quality::require_workflow_prior(&transaction, &workflow_id, position)?;
        quality::attach_stage(&transaction, run_id, &stage, &objective)?;
        let stage_state = workflow_stage_state_for_run(&run_state);
        let ended_at = if run_state == "running" {
            None
        } else {
            Some(now())
        };
        transaction
            .execute(
                "UPDATE workflow_steps
                 SET state = ?2, session_id = ?3, run_id = ?4, started_at = ?5,
                     completed_at = NULL
                 WHERE id = ?1",
                params![step_id, stage_state, session_id, run_id, started_at],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "INSERT INTO workflow_step_attempts(
                    id, step_id, attempt, session_id, run_id, state, started_at, ended_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    Uuid::new_v4().to_string(),
                    step_id,
                    retry_count,
                    session_id,
                    run_id,
                    stage_state,
                    started_at,
                    ended_at
                ],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE delivery_workflows SET updated_at = ?2 WHERE id = ?1",
                params![workflow_id, now()],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        load_delivery_workflow(&connection, &workflow_id)
    }

    pub fn approve_workflow_checkpoint(
        &self,
        step_id: &str,
        handoff_note: &str,
    ) -> Result<DeliveryWorkflow, String> {
        let handoff_note = workflows::validate_handoff(handoff_note)?;
        let timestamp = now();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let (workflow_id, position): (String, i64) = transaction
            .query_row(
                "SELECT ws.workflow_id, ws.position
                 FROM workflow_steps ws
                 JOIN delivery_workflows dw ON dw.id = ws.workflow_id
                 WHERE ws.id = ?1 AND ws.state = ?2 AND dw.state = ?3",
                params![step_id, workflows::AWAITING_CHECKPOINT, workflows::ACTIVE],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "This stage is not waiting for checkpoint approval.".to_string())?;
        let run_id: String = transaction
            .query_row(
                "SELECT run_id FROM workflow_steps WHERE id=?1",
                [step_id],
                |r| r.get(0),
            )
            .map_err(db_error)?;
        let is_final: bool = !transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM workflow_steps WHERE workflow_id=?1 AND position>?2)",
                params![workflow_id, position],
                |r| r.get::<_, bool>(0),
            )
            .map_err(db_error)?;
        quality::require_workflow_prior(&transaction, &workflow_id, position)?;
        quality::require_run(&transaction, &run_id, is_final)?;
        transaction
            .execute(
                "UPDATE workflow_steps
                 SET state = ?2, handoff_note = ?3, completed_at = ?4
                 WHERE id = ?1",
                params![step_id, workflows::STEP_COMPLETED, handoff_note, timestamp],
            )
            .map_err(db_error)?;
        let next_changed = transaction
            .execute(
                "UPDATE workflow_steps SET state = ?3
                 WHERE workflow_id = ?1 AND position = ?2 AND state = ?4",
                params![
                    workflow_id,
                    position + 1,
                    workflows::READY,
                    workflows::BLOCKED
                ],
            )
            .map_err(db_error)?;
        if next_changed == 0 {
            transaction
                .execute(
                    "UPDATE delivery_workflows
                     SET state = ?2, updated_at = ?3, completed_at = ?3
                     WHERE id = ?1",
                    params![workflow_id, workflows::COMPLETED, timestamp],
                )
                .map_err(db_error)?;
        } else {
            transaction
                .execute(
                    "UPDATE delivery_workflows SET updated_at = ?2 WHERE id = ?1",
                    params![workflow_id, timestamp],
                )
                .map_err(db_error)?;
        }
        transaction.commit().map_err(db_error)?;
        load_delivery_workflow(&connection, &workflow_id)
    }

    pub fn set_workflow_step_auto_continue(
        &self,
        step_id: &str,
        enabled: bool,
    ) -> Result<DeliveryWorkflow, String> {
        let connection = self.lock()?;
        let workflow_id = connection
            .query_row(
                "SELECT ws.workflow_id
                 FROM workflow_steps ws
                 JOIN delivery_workflows dw ON dw.id = ws.workflow_id
                 WHERE ws.id = ?1 AND dw.state = ?2
                   AND ws.state NOT IN (?3, ?4)
                   AND EXISTS (
                       SELECT 1 FROM workflow_steps next
                       WHERE next.workflow_id = ws.workflow_id
                         AND next.position = ws.position + 1
                   )",
                params![
                    step_id,
                    workflows::ACTIVE,
                    workflows::STEP_COMPLETED,
                    workflows::STEP_ENDED
                ],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| {
                "Auto-continue can only be changed for a pending handoff in an active workflow."
                    .to_string()
            })?;
        connection
            .execute(
                "UPDATE workflow_steps SET auto_continue = ?2 WHERE id = ?1",
                params![step_id, enabled],
            )
            .map_err(db_error)?;
        load_delivery_workflow(&connection, &workflow_id)
    }

    pub fn auto_continue_workflow_session(
        &self,
        session_id: &str,
    ) -> Result<Option<DeliveryWorkflow>, String> {
        let candidate = {
            let connection = self.lock()?;
            connection
                .query_row(
                    "SELECT ws.id, ws.run_id, ws.name, s.provider_id
                     FROM workflow_steps ws
                     JOIN delivery_workflows dw ON dw.id = ws.workflow_id
                     JOIN agent_sessions s ON s.id = ws.session_id
                     WHERE ws.session_id = ?1 AND ws.state = ?2
                       AND ws.auto_continue = 1 AND dw.state = ?3
                       AND EXISTS (
                           SELECT 1 FROM workflow_steps next
                           WHERE next.workflow_id = ws.workflow_id
                             AND next.position = ws.position + 1
                       )",
                    params![
                        session_id,
                        workflows::AWAITING_CHECKPOINT,
                        workflows::ACTIVE
                    ],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                        ))
                    },
                )
                .optional()
                .map_err(db_error)?
        };
        let Some((step_id, run_id, stage_name, provider_id)) = candidate else {
            return Ok(None);
        };
        {
            let c = self.lock()?;
            let (project,role):(String,String)=c.query_row("SELECT dw.project_id,next.role FROM workflow_steps current JOIN delivery_workflows dw ON dw.id=current.workflow_id JOIN workflow_steps next ON next.workflow_id=current.workflow_id AND next.position=current.position+1 WHERE current.id=?1",[&step_id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?;
            quality::require_qualified_profile(&c, &project, &role)?;
        }
        let result = self.run_text(&run_id, &provider_id)?;
        let handoff = workflows::automatic_handoff(&stage_name, &result)?;
        self.approve_workflow_checkpoint(&step_id, &handoff)
            .map(Some)
    }

    pub fn retry_workflow_step(&self, step_id: &str) -> Result<DeliveryWorkflow, String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let (workflow_id, retry_count, retry_limit): (String, i64, i64) = transaction
            .query_row(
                "SELECT ws.workflow_id, ws.retry_count, dw.retry_limit
                 FROM workflow_steps ws
                 JOIN delivery_workflows dw ON dw.id = ws.workflow_id
                 WHERE ws.id = ?1 AND ws.state = ?2 AND dw.state = ?3",
                params![step_id, workflows::FAILED, workflows::ACTIVE],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| {
                "Only a failed stage in an active workflow can be retried.".to_string()
            })?;
        if retry_count >= retry_limit {
            return Err("This stage has used its retry budget.".to_string());
        }
        transaction
            .execute(
                "UPDATE workflow_steps
                 SET state = ?2, retry_count = retry_count + 1, session_id = NULL,
                     run_id = NULL, handoff_note = NULL, started_at = NULL,
                     completed_at = NULL
                 WHERE id = ?1",
                params![step_id, workflows::READY],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE delivery_workflows SET updated_at = ?2 WHERE id = ?1",
                params![workflow_id, now()],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        load_delivery_workflow(&connection, &workflow_id)
    }

    pub fn cancel_delivery_workflow(&self, workflow_id: &str) -> Result<DeliveryWorkflow, String> {
        let timestamp = now();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let state = transaction
            .query_row(
                "SELECT state FROM delivery_workflows WHERE id = ?1",
                [workflow_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected workflow is no longer available.".to_string())?;
        if state != workflows::ACTIVE {
            return Err("This workflow is already closed.".to_string());
        }
        let running: bool = transaction
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM workflow_steps
                    WHERE workflow_id = ?1 AND state = ?2
                 )",
                params![workflow_id, workflows::RUNNING],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if running {
            return Err("Stop the running stage before cancelling this workflow.".to_string());
        }
        transaction
            .execute(
                "UPDATE delivery_workflows
                 SET state = ?2, updated_at = ?3, completed_at = ?3
                 WHERE id = ?1",
                params![workflow_id, workflows::ENDED, timestamp],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE workflow_steps SET state = ?2
                 WHERE workflow_id = ?1 AND state != ?3",
                params![
                    workflow_id,
                    workflows::STEP_ENDED,
                    workflows::STEP_COMPLETED
                ],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        load_delivery_workflow(&connection, workflow_id)
    }

    pub fn delete_delivery_workflow(&self, workflow_id: &str) -> Result<(), String> {
        let timestamp = now();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM delivery_workflows WHERE id = ?1)",
                [workflow_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !exists {
            return Err("The selected workflow is no longer available.".to_string());
        }
        let running: bool = transaction
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM workflow_steps
                    WHERE workflow_id = ?1 AND state = ?2
                 )",
                params![workflow_id, workflows::RUNNING],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if running {
            return Err("Stop the running stage before deleting this workflow.".to_string());
        }
        transaction
            .execute(
                "UPDATE scheduled_workflow_runs
                 SET state = CASE WHEN state = ?4 THEN ?2 ELSE state END,
                     completed_at = COALESCE(completed_at, ?3),
                     status_note = CASE
                         WHEN state = ?4 THEN 'Workflow deleted'
                         ELSE status_note
                     END,
                     workflow_id = NULL
                 WHERE workflow_id = ?1",
                params![
                    workflow_id,
                    scheduler::ENDED,
                    timestamp,
                    scheduler::DISPATCHED
                ],
            )
            .map_err(db_error)?;
        let deleted = transaction
            .execute(
                "DELETE FROM delivery_workflows WHERE id = ?1",
                [workflow_id],
            )
            .map_err(db_error)?;
        if deleted == 0 {
            return Err("The selected workflow is no longer available.".to_string());
        }
        transaction.commit().map_err(db_error)
    }

    pub fn list_scheduled_workflows(
        &self,
        project_id: &str,
    ) -> Result<Vec<ScheduledWorkflow>, String> {
        self.get_project(project_id)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        sync_scheduled_run_states(&transaction)?;
        transaction.commit().map_err(db_error)?;
        let mut statement = connection
            .prepare(
                "SELECT id FROM scheduled_workflows
                 WHERE project_id = ?1
                 ORDER BY created_at DESC",
            )
            .map_err(db_error)?;
        let schedule_ids = statement
            .query_map([project_id], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        drop(statement);
        schedule_ids
            .iter()
            .map(|schedule_id| load_scheduled_workflow(&connection, schedule_id))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_scheduled_workflow(
        &self,
        project_id: &str,
        name: &str,
        objective: &str,
        retry_limit: i64,
        trigger_kind: &str,
        scheduled_at: Option<&str>,
        interval_minutes: Option<i64>,
        depends_on_schedule_id: Option<&str>,
    ) -> Result<ScheduledWorkflow, String> {
        self.create_scheduled_workflow_with_policy(
            project_id,
            name,
            objective,
            retry_limit,
            "manual",
            trigger_kind,
            scheduled_at,
            interval_minutes,
            depends_on_schedule_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_scheduled_workflow_with_policy(
        &self,
        project_id: &str,
        name: &str,
        objective: &str,
        retry_limit: i64,
        approval_policy: &str,
        trigger_kind: &str,
        scheduled_at: Option<&str>,
        interval_minutes: Option<i64>,
        depends_on_schedule_id: Option<&str>,
    ) -> Result<ScheduledWorkflow, String> {
        self.create_scheduled_workflow_with_environment_policy(
            project_id,
            name,
            objective,
            retry_limit,
            approval_policy,
            trigger_kind,
            scheduled_at,
            interval_minutes,
            depends_on_schedule_id,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_scheduled_workflow_with_environment_policy(
        &self,
        project_id: &str,
        name: &str,
        objective: &str,
        retry_limit: i64,
        approval_policy: &str,
        trigger_kind: &str,
        scheduled_at: Option<&str>,
        interval_minutes: Option<i64>,
        depends_on_schedule_id: Option<&str>,
        environment_id: Option<&str>,
    ) -> Result<ScheduledWorkflow, String> {
        let project = self.get_project(project_id)?;
        let environment = match environment_id {
            Some(environment_id) => self.get_environment(environment_id)?,
            None => self.primary_environment(project_id)?,
        };
        if environment.project_id != project_id {
            return Err("Choose an environment from this project.".to_string());
        }
        if environment.state != EnvironmentState::Ready {
            return Err("The selected environment is not ready for a schedule.".to_string());
        }
        if !self.project_supports_software_delivery(project_id)? {
            return Err(
                "Software workflow schedules are available only to Software Development projects."
                    .to_string(),
            );
        }
        let name = scheduler::validate_name(name)?;
        let objective = scheduler::validate_workflow_inputs(objective, retry_limit)?;
        if !matches!(approval_policy, "manual" | "yolo") {
            return Err("Choose manual or YOLO approval mode for this schedule.".to_string());
        }
        let scheduled_at = scheduler::validate_trigger(
            trigger_kind,
            scheduled_at,
            interval_minutes,
            project.workspace_kind == "git",
        )?;
        let timestamp = now();
        let next_run_at = match trigger_kind {
            scheduler::ONCE => scheduled_at.clone(),
            scheduler::INTERVAL => Some(
                (Utc::now() + Duration::minutes(interval_minutes.expect("validated interval")))
                    .to_rfc3339(),
            ),
            _ => None,
        };
        let schedule_id = Uuid::new_v4().to_string();
        let connection = self.lock()?;
        if let Some(dependency_id) = depends_on_schedule_id {
            let dependency_project_id = connection
                .query_row(
                    "SELECT project_id FROM scheduled_workflows WHERE id = ?1",
                    [dependency_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(db_error)?
                .ok_or_else(|| "The prerequisite schedule is no longer available.".to_string())?;
            if dependency_project_id != project_id {
                return Err("Choose a prerequisite from this project.".to_string());
            }
        }
        connection
            .execute(
                "INSERT INTO scheduled_workflows(
                    id, project_id, environment_id, name, objective, retry_limit, approval_policy, trigger_kind, scheduled_at,
                    interval_minutes, depends_on_schedule_id, state, next_run_at, created_at,
                    updated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
                params![
                    schedule_id,
                    project_id,
                    environment.id,
                    name,
                    objective,
                    retry_limit,
                    approval_policy,
                    trigger_kind,
                    scheduled_at,
                    interval_minutes,
                    depends_on_schedule_id,
                    scheduler::ACTIVE,
                    next_run_at,
                    timestamp
                ],
            )
            .map_err(db_error)?;
        load_scheduled_workflow(&connection, &schedule_id)
    }

    pub fn set_scheduled_workflow_state(
        &self,
        schedule_id: &str,
        schedule_state: &str,
    ) -> Result<ScheduledWorkflow, String> {
        if !matches!(schedule_state, scheduler::ACTIVE | scheduler::PAUSED) {
            return Err("A schedule can be active or paused.".to_string());
        }
        let connection = self.lock()?;
        let (current_state, environment_state) = connection
            .query_row(
                "SELECT sw.state, e.state
                 FROM scheduled_workflows sw
                 JOIN environments e ON e.id = sw.environment_id
                 WHERE sw.id = ?1",
                [schedule_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected schedule is no longer available.".to_string())?;
        if current_state == scheduler::COMPLETED {
            return Err("A completed one-time schedule cannot be resumed.".to_string());
        }
        if schedule_state == scheduler::ACTIVE && environment_state != "ready" {
            return Err(format!(
                "This schedule cannot resume because its environment is {environment_state}. Reconcile the environment first."
            ));
        }
        connection
            .execute(
                "UPDATE scheduled_workflows
                 SET state = ?2, updated_at = ?3, last_error = NULL
                 WHERE id = ?1",
                params![schedule_id, schedule_state, now()],
            )
            .map_err(db_error)?;
        load_scheduled_workflow(&connection, schedule_id)
    }

    pub fn enqueue_scheduled_workflow_now(
        &self,
        schedule_id: &str,
    ) -> Result<ScheduledWorkflow, String> {
        let timestamp = now();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let (project_id, trigger_kind, state, environment_state, dependency_id): (
            String,
            String,
            String,
            String,
            Option<String>,
        ) = transaction
            .query_row(
                "SELECT sw.project_id, sw.trigger_kind, sw.state, e.state,
                        sw.depends_on_schedule_id
                 FROM scheduled_workflows sw
                 JOIN environments e ON e.id = sw.environment_id
                 WHERE sw.id = ?1",
                [schedule_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected schedule is no longer available.".to_string())?;
        if state != scheduler::ACTIVE {
            return Err("Resume this schedule before queuing it manually.".to_string());
        }
        if environment_state != "ready" {
            return Err(format!(
                "This schedule cannot queue a run because its environment is {environment_state}. Reconcile the environment first."
            ));
        }
        if !schedule_dependency_satisfied(&transaction, dependency_id.as_deref())? {
            return Err("This schedule is waiting for its prerequisite to complete.".to_string());
        }
        enqueue_scheduled_run(
            &transaction,
            schedule_id,
            &project_id,
            &trigger_kind,
            &format!("manual:{}", Uuid::new_v4()),
            &timestamp,
        )?;
        transaction
            .execute(
                "UPDATE scheduled_workflows SET updated_at = ?2 WHERE id = ?1",
                params![schedule_id, timestamp],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        load_scheduled_workflow(&connection, schedule_id)
    }

    pub fn skip_scheduled_workflow_run(
        &self,
        scheduled_run_id: &str,
    ) -> Result<ScheduledWorkflowRun, String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE scheduled_workflow_runs
                 SET state = ?2, completed_at = ?3, status_note = 'Skipped by user'
                 WHERE id = ?1 AND state = ?4",
                params![
                    scheduled_run_id,
                    scheduler::SKIPPED,
                    now(),
                    scheduler::PENDING
                ],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("Only a pending queue item can be skipped.".to_string());
        }
        load_scheduled_workflow_run(&connection, scheduled_run_id)
    }

    pub fn dispatch_scheduled_workflow_run(
        &self,
        scheduled_run_id: &str,
    ) -> Result<SchedulerDispatch, String> {
        self.dispatch_scheduled_run(scheduled_run_id, false)
    }

    fn dispatch_scheduled_run(
        &self,
        scheduled_run_id: &str,
        automatic: bool,
    ) -> Result<SchedulerDispatch, String> {
        let timestamp = now();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let (
            schedule_id,
            project_id,
            environment_id,
            run_state,
            objective,
            retry_limit,
            dependency_id,
            approval_policy,
        ): (String, String, String, String, String, i64, Option<String>, String) = transaction
            .query_row(
                "SELECT swr.schedule_id, swr.project_id, swr.environment_id, swr.state, sw.objective,
                        sw.retry_limit, sw.depends_on_schedule_id, sw.approval_policy
                 FROM scheduled_workflow_runs swr
                 JOIN scheduled_workflows sw ON sw.id = swr.schedule_id
                 JOIN projects p ON p.id = swr.project_id
                 WHERE swr.id = ?1 AND (NOT ?2 OR (
                     sw.state IN ('active', 'completed') AND sw.approval_policy = 'yolo'
                     AND p.detached_at IS NULL
                 ))",
                params![scheduled_run_id, automatic],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| SCHEDULED_RUN_UNAVAILABLE.to_string())?;
        if run_state != scheduler::PENDING {
            return Err("Only a pending queue item can create a workflow.".to_string());
        }
        let environment_state: String = transaction
            .query_row(
                "SELECT state FROM environments WHERE id = ?1 AND project_id = ?2",
                params![environment_id, project_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The schedule environment is missing.".to_string())?;
        if environment_state != "ready" {
            let message = format!(
                "Schedule paused because its environment is {environment_state}. Reconcile or choose a healthy environment before resuming."
            );
            transaction
                .execute(
                    "UPDATE scheduled_workflows SET state = ?2, last_error = ?3, updated_at = ?4 WHERE id = ?1",
                    params![schedule_id, scheduler::PAUSED, message, timestamp],
                )
                .map_err(db_error)?;
            transaction
                .execute(
                    "UPDATE scheduled_workflow_runs SET status_note = ?2 WHERE id = ?1",
                    params![scheduled_run_id, message],
                )
                .map_err(db_error)?;
            transaction.commit().map_err(db_error)?;
            return Err(message);
        }
        let supports_software: bool = transaction
            .query_row(
                "SELECT COALESCE(g.software_delivery, 0)
                 FROM projects p LEFT JOIN agent_groups g ON g.id = p.primary_agent_group_id
                 WHERE p.id = ?1",
                [&project_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !supports_software {
            return Err(
                "Software workflow schedules are available only to Software Development projects."
                    .to_string(),
            );
        }
        if !schedule_dependency_satisfied(&transaction, dependency_id.as_deref())? {
            return Err("This queue item is waiting for its prerequisite.".to_string());
        }
        let workflow_id = insert_delivery_workflow(
            &transaction,
            &project_id,
            &environment_id,
            &objective,
            retry_limit,
            &timestamp,
        )?;
        if approval_policy == "yolo" {
            for role in ["architect", "builder", "tester", "reviewer"] {
                quality::require_qualified_profile(&transaction, &project_id, role)?;
            }
        }
        transaction
            .execute(
                "UPDATE scheduled_workflow_runs
                 SET state = ?2, dispatched_at = ?3, workflow_id = ?4,
                     status_note = ?5
                 WHERE id = ?1",
                params![
                    scheduled_run_id,
                    scheduler::DISPATCHED,
                    timestamp,
                    workflow_id,
                    if approval_policy == "yolo" {
                        "Workflow auto-started by YOLO schedule"
                    } else {
                        "Workflow created by user"
                    }
                ],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE scheduled_workflows SET updated_at = ?2 WHERE id = ?1",
                params![schedule_id, timestamp],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        Ok(SchedulerDispatch {
            scheduled_run: load_scheduled_workflow_run(&connection, scheduled_run_id)?,
            workflow: load_delivery_workflow(&connection, &workflow_id)?,
        })
    }

    pub fn dispatch_yolo_scheduled_runs(&self) -> Result<bool, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT swr.id
                 FROM scheduled_workflow_runs swr
                 JOIN scheduled_workflows sw ON sw.id = swr.schedule_id
                 JOIN projects p ON p.id = swr.project_id
                 WHERE swr.state = ?1 AND sw.approval_policy = 'yolo'
                   AND sw.state IN ('active', 'completed') AND p.detached_at IS NULL
                 ORDER BY swr.queued_at",
            )
            .map_err(db_error)?;
        let ids = statement
            .query_map([scheduler::PENDING], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        drop(statement);
        drop(connection);
        let mut changed = false;
        for id in ids {
            match self.dispatch_scheduled_run(&id, true) {
                Ok(_) => changed = true,
                Err(error)
                    if error == ACTIVE_DELIVERY_WORKFLOW || error == SCHEDULED_RUN_UNAVAILABLE => {}
                Err(error) => {
                    self.lock()?
                        .execute(
                            "UPDATE scheduled_workflow_runs SET status_note=?2 WHERE id=?1",
                            params![id, error],
                        )
                        .map_err(db_error)?;
                }
            }
        }
        Ok(changed)
    }

    pub fn evaluate_schedules(&self, timestamp: &str) -> Result<bool, String> {
        let evaluation_time = scheduler::parse_timestamp(timestamp)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let paused = transaction
            .execute(
                "UPDATE scheduled_workflows
                 SET state = ?2,
                     last_error = 'Schedule paused because its environment is not ready. Reconcile the environment before resuming.',
                     last_evaluated_at = ?3,
                     updated_at = ?3
                 WHERE state = ?1 AND environment_id IN (
                    SELECT id FROM environments WHERE state != 'ready'
                 )",
                params![scheduler::ACTIVE, scheduler::PAUSED, timestamp],
            )
            .map_err(db_error)?;
        let mut changed = sync_scheduled_run_states(&transaction)? || paused > 0;
        let schedules = {
            let mut statement = transaction
                .prepare(
                    "SELECT sw.id, sw.project_id, sw.environment_id, sw.trigger_kind, sw.next_run_at,
                            sw.interval_minutes, sw.depends_on_schedule_id, sw.created_at
                     FROM scheduled_workflows sw
                     JOIN projects p ON p.id = sw.project_id
                     WHERE sw.state = ?1 AND sw.trigger_kind != ?2
                       AND p.detached_at IS NULL",
                )
                .map_err(db_error)?;
            statement
                .query_map(params![scheduler::ACTIVE, scheduler::GIT_DIRTY], |row| {
                    Ok(ScheduleEvaluation {
                        id: row.get(0)?,
                        project_id: row.get(1)?,
                        environment_id: row.get(2)?,
                        trigger_kind: row.get(3)?,
                        next_run_at: row.get(4)?,
                        interval_minutes: row.get(5)?,
                        dependency_id: row.get(6)?,
                        created_at: row.get(7)?,
                    })
                })
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        for schedule in schedules {
            transaction
                .execute(
                    "UPDATE scheduled_workflows
                     SET last_evaluated_at = ?2, last_error = NULL
                     WHERE id = ?1",
                    params![schedule.id, timestamp],
                )
                .map_err(db_error)?;
            if !schedule_dependency_satisfied(&transaction, schedule.dependency_id.as_deref())? {
                continue;
            }
            match schedule.trigger_kind.as_str() {
                scheduler::ONCE | scheduler::INTERVAL => {
                    let Some(next_run_at) = schedule.next_run_at.as_deref() else {
                        continue;
                    };
                    let due_time = scheduler::parse_timestamp(next_run_at)?;
                    if due_time > evaluation_time {
                        continue;
                    }
                    changed |= enqueue_scheduled_run(
                        &transaction,
                        &schedule.id,
                        &schedule.project_id,
                        &schedule.trigger_kind,
                        next_run_at,
                        timestamp,
                    )?;
                    if schedule.trigger_kind == scheduler::ONCE {
                        transaction
                            .execute(
                                "UPDATE scheduled_workflows
                                 SET state = ?2, next_run_at = NULL, last_trigger_ref = ?3,
                                     updated_at = ?4
                                 WHERE id = ?1",
                                params![schedule.id, scheduler::COMPLETED, next_run_at, timestamp],
                            )
                            .map_err(db_error)?;
                    } else {
                        let interval_minutes = schedule.interval_minutes.ok_or_else(|| {
                            "A recurring schedule is missing its interval.".to_string()
                        })?;
                        let next = scheduler::next_interval_after(
                            due_time,
                            evaluation_time,
                            interval_minutes,
                        )
                        .to_rfc3339();
                        transaction
                            .execute(
                                "UPDATE scheduled_workflows
                                 SET next_run_at = ?2, last_trigger_ref = ?3, updated_at = ?4
                                 WHERE id = ?1",
                                params![schedule.id, next, next_run_at, timestamp],
                            )
                            .map_err(db_error)?;
                    }
                }
                scheduler::WORKFLOW_COMPLETED => {
                    let completed_workflow = transaction
                        .query_row(
                            "SELECT dw.id FROM delivery_workflows dw
                             WHERE dw.project_id = ?1 AND dw.environment_id = ?5 AND dw.state = ?2
                               AND dw.completed_at IS NOT NULL AND dw.completed_at > ?3
                               AND NOT EXISTS(
                                  SELECT 1 FROM scheduled_workflow_runs swr
                                  WHERE swr.schedule_id = ?4 AND (swr.trigger_ref = dw.id OR swr.workflow_id = dw.id)
                               )
                             ORDER BY completed_at DESC LIMIT 1",
                            params![
                                schedule.project_id,
                                workflows::COMPLETED,
                                schedule.created_at,
                                schedule.id,
                                schedule.environment_id
                            ],
                            |row| row.get::<_, String>(0),
                        )
                        .optional()
                        .map_err(db_error)?;
                    if let Some(workflow_id) = completed_workflow {
                        let final_run:Option<String>=transaction.query_row("SELECT run_id FROM workflow_steps WHERE workflow_id=?1 ORDER BY position DESC LIMIT 1",[&workflow_id],|r|r.get(0)).optional().map_err(db_error)?.flatten();
                        if !final_run
                            .is_some_and(|id| quality::require_run(&transaction, &id, true).is_ok())
                            || quality::require_workflow_prior(&transaction, &workflow_id, i64::MAX)
                                .is_err()
                        {
                            continue;
                        }
                        changed |= enqueue_scheduled_run(
                            &transaction,
                            &schedule.id,
                            &schedule.project_id,
                            &schedule.trigger_kind,
                            &workflow_id,
                            timestamp,
                        )?;
                        transaction
                            .execute(
                                "UPDATE scheduled_workflows
                                 SET last_trigger_ref = ?2, updated_at = ?3
                                 WHERE id = ?1",
                                params![schedule.id, workflow_id, timestamp],
                            )
                            .map_err(db_error)?;
                    }
                }
                _ => {}
            }
        }
        transaction.commit().map_err(db_error)?;
        Ok(changed)
    }

    pub fn git_condition_schedules(&self) -> Result<Vec<(String, Environment)>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT e.id, e.project_id, e.name, e.kind, e.workspace_path, e.base_commit,
                        e.branch, e.state, e.created_at, e.updated_at, e.archived_at,
                        e.removed_at, e.last_error, sw.id
                 FROM scheduled_workflows sw
                 JOIN projects p ON p.id = sw.project_id
                 JOIN environments e ON e.id = sw.environment_id AND e.project_id = sw.project_id
                 WHERE sw.state = ?1 AND sw.trigger_kind = ?2
                   AND p.detached_at IS NULL",
            )
            .map_err(db_error)?;
        statement
            .query_map(params![scheduler::ACTIVE, scheduler::GIT_DIRTY], |row| {
                Ok((row.get(13)?, environment_from_row(row)?))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)
    }

    pub fn record_git_condition(
        &self,
        schedule_id: &str,
        condition_met: bool,
        timestamp: &str,
    ) -> Result<bool, String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let (project_id, state, trigger_kind, previous_met, dependency_id, had_error): (
            String,
            String,
            String,
            bool,
            Option<String>,
            bool,
        ) = transaction
            .query_row(
                "SELECT project_id, state, trigger_kind, last_condition_met,
                        depends_on_schedule_id, last_error IS NOT NULL
                 FROM scheduled_workflows WHERE id = ?1",
                [schedule_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected schedule is no longer available.".to_string())?;
        if state != scheduler::ACTIVE || trigger_kind != scheduler::GIT_DIRTY {
            return Ok(false);
        }
        let dependency_satisfied =
            schedule_dependency_satisfied(&transaction, dependency_id.as_deref())?;
        let mut changed = false;
        let stored_condition = if condition_met && !previous_met && dependency_satisfied {
            changed = enqueue_scheduled_run(
                &transaction,
                schedule_id,
                &project_id,
                scheduler::GIT_DIRTY,
                &format!("git-dirty:{timestamp}"),
                timestamp,
            )?;
            true
        } else if !condition_met {
            false
        } else {
            previous_met
        };
        transaction
            .execute(
                "UPDATE scheduled_workflows
                 SET last_condition_met = ?2, last_evaluated_at = ?3,
                     last_error = NULL, updated_at = CASE WHEN ?4 THEN ?3 ELSE updated_at END
                 WHERE id = ?1",
                params![
                    schedule_id,
                    stored_condition,
                    timestamp,
                    changed || had_error
                ],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        Ok(changed || had_error)
    }

    pub(crate) fn record_git_inspection_error(
        &self,
        schedule_id: &str,
        error: &str,
        timestamp: &str,
    ) -> Result<bool, String> {
        const PREFIX: &str = "Git inspection failure ";
        let mut connection = self.lock()?;
        let tx = connection.transaction().map_err(db_error)?;
        let Some(previous_error) = tx
            .query_row(
                "SELECT last_error FROM scheduled_workflows
             WHERE id=?1 AND state='active' AND trigger_kind='git_dirty'
               AND project_id IN (SELECT id FROM projects WHERE detached_at IS NULL)",
                [schedule_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map_err(db_error)?
        else {
            return Ok(false);
        };
        let failures = previous_error
            .as_deref()
            .and_then(|message| message.strip_prefix(PREFIX)?.split_once(':'))
            .and_then(|(count, _)| count.parse::<u8>().ok())
            .unwrap_or_default()
            .saturating_add(1);
        let state = if failures >= scheduler::GIT_INSPECTION_FAILURE_LIMIT {
            scheduler::PAUSED
        } else {
            scheduler::ACTIVE
        };
        let message = format!("{PREFIX}{failures}: {error}");
        tx.execute(
            "UPDATE scheduled_workflows SET state=?4,last_error=?3,last_evaluated_at=?2,updated_at=?2 WHERE id=?1",
            params![schedule_id, timestamp, message, state],
        ).map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(true)
    }

    pub fn record_schedule_evaluation_error(
        &self,
        schedule_id: &str,
        error: &str,
        timestamp: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE scheduled_workflows
                 SET state = ?4, last_evaluated_at = ?2, last_error = ?3, updated_at = ?2
                 WHERE id = ?1",
                params![schedule_id, timestamp, error, scheduler::PAUSED],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn create_conversation_compression(
        &self,
        session_id: &str,
    ) -> Result<ConversationCompression, String> {
        let compression = ConversationCompression {
            id: Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            trigger: "manual".to_string(),
            state: "requested".to_string(),
            provider_item_ref: None,
            requested_at: now(),
            started_at: None,
            completed_at: None,
            error_summary: None,
        };
        let connection = self.lock()?;
        let session_exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM agent_sessions WHERE id = ?1)",
                [session_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !session_exists {
            return Err("The selected session is no longer available.".to_string());
        }
        let conflicting_operations: i64 = connection
            .query_row(
                "SELECT
                    (SELECT COUNT(*) FROM task_runs WHERE session_id = ?1 AND state = 'running') +
                    (SELECT COUNT(*) FROM conversation_compressions
                     WHERE session_id = ?1 AND state IN ('requested', 'running'))",
                [session_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if conflicting_operations > 0 {
            return Err("The session already has an active run or context compaction.".to_string());
        }
        connection
            .execute(
                "INSERT INTO conversation_compressions(
                    id, session_id, trigger, state, requested_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5)",
                params![
                    compression.id,
                    compression.session_id,
                    compression.trigger,
                    compression.state,
                    compression.requested_at
                ],
            )
            .map_err(db_error)?;
        Ok(compression)
    }

    pub fn list_session_compressions(
        &self,
        session_id: &str,
    ) -> Result<Vec<ConversationCompression>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, session_id, trigger, state, provider_item_ref, requested_at,
                        started_at, completed_at, error_summary
                 FROM conversation_compressions
                 WHERE session_id = ?1
                 ORDER BY requested_at DESC",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([session_id], compression_from_row)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    pub fn mark_compression_started(
        &self,
        compression_id: &str,
        provider_item_ref: Option<&str>,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE conversation_compressions
                 SET state = 'running', provider_item_ref = COALESCE(?2, provider_item_ref),
                     started_at = COALESCE(started_at, ?3), error_summary = NULL
                 WHERE id = ?1 AND state IN ('requested', 'running')",
                params![compression_id, provider_item_ref, now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn mark_compression_completed(&self, compression_id: &str) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE conversation_compressions
                 SET state = 'completed', started_at = COALESCE(started_at, ?2),
                     completed_at = ?2, error_summary = NULL
                 WHERE id = ?1 AND state IN ('requested', 'running')",
                params![compression_id, now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn mark_compression_failed(&self, compression_id: &str, error: &str) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE conversation_compressions
                 SET state = 'failed', completed_at = ?2, error_summary = ?3
                 WHERE id = ?1 AND state IN ('requested', 'running')",
                params![compression_id, now(), error],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn create_run(
        &self,
        session_id: &str,
        prompt: &str,
        attachments: &[TaskAttachment],
        selection: &ContextSelection,
        assembled_prompt: &str,
        applied_skills: &[String],
        skill_check_enabled: bool,
        web_research_mode: WebResearchMode,
    ) -> Result<TaskDispatch, String> {
        let attachments_json = serde_json::to_string(attachments)
            .map_err(|error| format!("Task attachments could not be saved: {error}"))?;
        let run = TaskRun {
            id: Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            prompt: prompt.to_string(),
            assembled_prompt: Some(assembled_prompt.to_string()),
            applied_skills: applied_skills.to_vec(),
            skill_check_enabled,
            web_research_mode,
            attachments: attachments.to_vec(),
            run_purpose: "standard".to_string(),
            state: "running".to_string(),
            started_at: now(),
            ended_at: None,
            error_summary: None,
        };
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let project_id = transaction
            .query_row(
                "SELECT project_id FROM agent_sessions WHERE id = ?1",
                [session_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected session is no longer available.".to_string())?;
        let active_runs: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM task_runs WHERE session_id = ?1 AND state = 'running'",
                [session_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        let active_compressions: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM conversation_compressions
                 WHERE session_id = ?1 AND state IN ('requested', 'running')",
                [session_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if active_runs > 0 || active_compressions > 0 {
            return Err("The session already has an active run or context compaction.".to_string());
        }
        transaction
            .execute(
                "INSERT INTO task_runs (
                    id, session_id, prompt, assembled_prompt, applied_skills_json,
                    skill_check_enabled, web_research_mode, attachments_json, run_purpose, state,
                    started_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    run.id,
                    run.session_id,
                    run.prompt,
                    run.assembled_prompt,
                    serde_json::to_string(&run.applied_skills).unwrap_or_else(|_| "[]".to_string()),
                    run.skill_check_enabled,
                    run.web_research_mode.as_storage_str(),
                    attachments_json,
                    run.run_purpose,
                    run.state,
                    run.started_at
                ],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE agent_sessions SET state = 'active', ended_at = NULL WHERE id = ?1",
                [session_id],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "INSERT INTO usage_records(
                    run_id, accounting_scope, accounting_version, cost_source,
                    finalization_state, updated_at, metadata
                 ) VALUES(?1, 'turn-last', '1', 'unavailable', 'running', ?2, '{}')",
                params![run.id, now()],
            )
            .map_err(db_error)?;
        quality::admit_collaboration(&transaction, &run)?;
        quality::create_for_run(&transaction, &run, &project_id)?;
        quality::admit_bound_stage(&transaction, &run)?;
        let context_audit = ContextAudit {
            id: Uuid::new_v4().to_string(),
            run_id: run.id.clone(),
            project_id,
            selection: selection.clone(),
            created_at: now(),
        };
        let selection_json = serde_json::to_string(&context_audit.selection)
            .map_err(|error| format!("ContextGuard audit could not be encoded: {error}"))?;
        transaction
            .execute(
                "INSERT INTO context_audits(
                    id, run_id, project_id, index_revision, strategy, selection_json, created_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    context_audit.id,
                    context_audit.run_id,
                    context_audit.project_id,
                    context_audit.selection.index_revision,
                    context_audit.selection.strategy,
                    selection_json,
                    context_audit.created_at
                ],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        Ok(TaskDispatch {
            run,
            context_audit,
            routing_decision: None,
        })
    }

    pub fn save_routing_decision(
        &self,
        run_id: &str,
        decision: &RoutingDecision,
    ) -> Result<RoutingDecision, String> {
        let mut stored = decision.clone();
        stored.run_id = Some(run_id.to_string());
        let reasons = serde_json::to_string(&stored.reasons)
            .map_err(|error| format!("Routing reasons could not be saved: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO routing_decisions(
                    run_id, policy_version, requested_override, recommended_tier, resolved_tier,
                    model_id, model_display_name, effort, baseline_model_id,
                    baseline_model_display_name, reasons_json, routing_available,
                    rerouted_from_model_id, rerouted_to_model_id, reroute_reason,
                    catalog_revision, created_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                          ?15, ?16, ?17)
                 ON CONFLICT(run_id) DO UPDATE SET
                    model_id = excluded.model_id,
                    model_display_name = excluded.model_display_name,
                    effort = excluded.effort,
                    reasons_json = excluded.reasons_json,
                    routing_available = excluded.routing_available,
                    rerouted_from_model_id = excluded.rerouted_from_model_id,
                    rerouted_to_model_id = excluded.rerouted_to_model_id,
                    reroute_reason = excluded.reroute_reason",
                params![
                    run_id,
                    stored.policy_version,
                    stored.requested_override.map(RoutingTier::as_str),
                    stored.recommended_tier.as_str(),
                    stored.resolved_tier.as_str(),
                    stored.model_id,
                    stored.model_display_name,
                    stored.effort,
                    stored.baseline_model_id,
                    stored.baseline_model_display_name,
                    reasons,
                    stored.routing_available,
                    stored.rerouted_from_model_id,
                    stored.rerouted_to_model_id,
                    stored.reroute_reason,
                    stored.catalog_revision,
                    stored.created_at
                ],
            )
            .map_err(db_error)?;
        Ok(stored)
    }

    pub fn update_routing_reroute(
        &self,
        run_id: &str,
        to_model_id: &str,
        reason: Option<&str>,
    ) -> Result<RoutingDecision, String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE routing_decisions
                 SET rerouted_from_model_id = COALESCE(rerouted_from_model_id, model_id),
                     rerouted_to_model_id = ?2, reroute_reason = ?3, model_id = ?2,
                     model_display_name = ?2
                 WHERE run_id = ?1",
                params![run_id, to_model_id, reason],
            )
            .map_err(db_error)?;
        let decision = connection
            .query_row(
                "SELECT run_id, policy_version, requested_override, recommended_tier,
                        resolved_tier, model_id, model_display_name, effort, baseline_model_id,
                        baseline_model_display_name, reasons_json, routing_available,
                        rerouted_from_model_id, rerouted_to_model_id, reroute_reason,
                        catalog_revision, created_at
                 FROM routing_decisions WHERE run_id = ?1",
                [run_id],
                routing_decision_from_row,
            )
            .map_err(db_error)?;
        let usage = connection
            .query_row(
                &format!("SELECT {USAGE_SELECT} FROM usage_records u WHERE u.run_id = ?1"),
                [run_id],
                usage_from_row,
            )
            .optional()
            .map_err(db_error)?;
        if let Some(usage) = usage {
            let calculated =
                efficiency::model_cost(to_model_id, &usage).map(|cost| cost.actual_cost_usd_micros);
            let (routing_savings, cache_savings) = decision
                .baseline_model_id
                .as_deref()
                .and_then(|baseline| efficiency::savings(to_model_id, baseline, &usage))
                .map(|values| (Some(values.0), Some(values.1)))
                .unwrap_or((None, None));
            connection
                .execute(
                    "UPDATE usage_records
                     SET calculated_cost_usd_micros = ?2,
                         routing_savings_usd_micros = ?3,
                         cache_savings_usd_micros = ?4,
                         cost_source = CASE
                            WHEN provider_cost_usd_micros IS NOT NULL THEN 'provider-estimate'
                            WHEN ?2 IS NOT NULL THEN 'catalog-estimate'
                            ELSE 'unavailable' END,
                         updated_at = ?5
                     WHERE run_id = ?1",
                    params![run_id, calculated, routing_savings, cache_savings, now()],
                )
                .map_err(db_error)?;
        }
        Ok(decision)
    }

    pub fn set_run_purpose(&self, run_id: &str, purpose: &str) -> Result<(), String> {
        if !matches!(
            purpose,
            "standard" | "definition-proposal" | "source-review" | "team"
        ) {
            return Err("Choose a supported run purpose.".to_string());
        }
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE task_runs SET run_purpose = ?2 WHERE id = ?1",
                params![run_id, purpose],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The run is no longer available.".to_string());
        }
        Ok(())
    }

    pub fn project_for_session(&self, session_id: &str) -> Result<Project, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT p.id, p.name, p.workspace_path, p.workspace_kind, p.branch, p.is_dirty,
                        p.created_at, p.updated_at, p.default_provider_id, p.setup_state,
                        p.primary_agent_group_id, p.applied_agent_group_revision,
                        p.applied_agent_group_snapshot, p.skill_scope_mode
                 FROM projects p
                 JOIN agent_sessions s ON s.project_id = p.id
                 WHERE s.id = ?1",
                [session_id],
                project_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The project for this session is no longer available.".to_string())
    }

    pub fn save_context_index(
        &self,
        environment_id: &str,
        index: &ContextIndex,
    ) -> Result<(), String> {
        let files_json = serde_json::to_string(&index.files)
            .map_err(|error| format!("ContextGuard index could not be encoded: {error}"))?;
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO environment_indexes(
                    environment_id, project_id, revision, indexed_at, total_files, total_bytes,
                    truncated, files_json
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(environment_id) DO UPDATE SET
                    project_id = excluded.project_id,
                    revision = excluded.revision,
                    indexed_at = excluded.indexed_at,
                    total_files = excluded.total_files,
                    total_bytes = excluded.total_bytes,
                    truncated = excluded.truncated,
                    files_json = excluded.files_json",
                params![
                    environment_id,
                    index.project_id,
                    index.revision,
                    index.indexed_at,
                    index.total_files,
                    index.total_bytes,
                    index.truncated,
                    files_json
                ],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn context_index(&self, environment_id: &str) -> Result<Option<ContextIndex>, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT project_id, revision, indexed_at, total_files, total_bytes, truncated,
                        files_json
                 FROM environment_indexes WHERE environment_id = ?1",
                [environment_id],
                context_index_from_row,
            )
            .optional()
            .map_err(db_error)
    }

    pub fn list_runs(&self, session_id: &str) -> Result<Vec<TaskRun>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, session_id, prompt, attachments_json, run_purpose, state, started_at,
                        ended_at, error_summary, assembled_prompt, applied_skills_json,
                        skill_check_enabled, web_research_mode
                 FROM task_runs WHERE session_id = ?1 ORDER BY started_at DESC",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([session_id], run_from_row)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    pub fn run_history(&self, run_id: &str) -> Result<RunHistory, String> {
        let connection = self.lock()?;
        let run = connection
            .query_row(
                "SELECT id, session_id, prompt, attachments_json, run_purpose, state, started_at,
                        ended_at, error_summary, assembled_prompt, applied_skills_json,
                        skill_check_enabled, web_research_mode
                 FROM task_runs WHERE id = ?1",
                [run_id],
                run_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The selected run is no longer available.".to_string())?;

        let events = {
            let mut statement = connection
                .prepare(
                    "SELECT id, run_id, sequence, event_type, payload, created_at
                     FROM agent_events WHERE run_id = ?1 ORDER BY sequence",
                )
                .map_err(db_error)?;
            statement
                .query_map([run_id], event_from_row)
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        let approvals = {
            let mut statement = connection
                .prepare(
                    "SELECT id, session_id, run_id, event_id, provider_request_id, action_type, summary,
                            state, requested_at, resolved_at, resolution_source,
                            resolution_rule, resolution_reason, effective_sandbox_mode
                     FROM approvals WHERE run_id = ?1 ORDER BY requested_at",
                )
                .map_err(db_error)?;
            statement
                .query_map([run_id], approval_from_row)
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        let usage = connection
            .query_row(
                "SELECT run_id, input_tokens, output_tokens, cached_tokens, cache_write_tokens,
                        reasoning_output_tokens, total_tokens, context_tokens, tool_calls,
                        accounting_scope, accounting_version, calculated_cost_usd_micros,
                        provider_cost_usd_micros, provider_credits_micros,
                        routing_savings_usd_micros, cache_savings_usd_micros, cost_source,
                        rate_card_version, finalization_state, updated_at, metadata
                 FROM usage_records WHERE run_id = ?1",
                [run_id],
                usage_from_row,
            )
            .optional()
            .map_err(db_error)?;
        let context_audit = connection
            .query_row(
                "SELECT id, run_id, project_id, selection_json, created_at
                 FROM context_audits WHERE run_id = ?1",
                [run_id],
                context_audit_from_row,
            )
            .optional()
            .map_err(db_error)?;
        let routing_decision = connection
            .query_row(
                "SELECT run_id, policy_version, requested_override, recommended_tier,
                        resolved_tier, model_id, model_display_name, effort, baseline_model_id,
                        baseline_model_display_name, reasons_json, routing_available,
                        rerouted_from_model_id, rerouted_to_model_id, reroute_reason,
                        catalog_revision, created_at
                 FROM routing_decisions WHERE run_id = ?1",
                [run_id],
                routing_decision_from_row,
            )
            .optional()
            .map_err(db_error)?;

        // Events are read in sequence order under the same lock as the run, so
        // this is the highest sequence the snapshot includes.
        let last_sequence = events.last().map(|event| event.sequence);
        Ok(RunHistory {
            run,
            events,
            last_sequence,
            approvals,
            usage,
            context_audit,
            routing_decision,
        })
    }

    pub fn session_history_page(
        &self,
        session_id: &str,
        before_run_id: Option<&str>,
        limit: usize,
    ) -> Result<SessionHistoryPage, String> {
        let limit = limit.clamp(1, 100);
        let run_ids = {
            let connection = self.lock()?;
            let session_exists: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM agent_sessions WHERE id = ?1)",
                    [session_id],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if !session_exists {
                return Err("The selected session is no longer available.".to_string());
            }
            let mut statement = connection
                .prepare(
                    "SELECT id FROM task_runs
                     WHERE session_id = ?1
                     ORDER BY started_at DESC, id DESC",
                )
                .map_err(db_error)?;
            statement
                .query_map([session_id], |row| row.get::<_, String>(0))
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        let start = match before_run_id {
            Some(before_run_id) => run_ids
                .iter()
                .position(|run_id| run_id == before_run_id)
                .map(|index| index + 1)
                .ok_or_else(|| "The history cursor is no longer available.".to_string())?,
            None => 0,
        };
        let selected = run_ids
            .iter()
            .skip(start)
            .take(limit + 1)
            .cloned()
            .collect::<Vec<_>>();
        let has_more = selected.len() > limit;
        let mut runs = selected
            .into_iter()
            .take(limit)
            .map(|run_id| self.run_history(&run_id))
            .collect::<Result<Vec<_>, _>>()?;
        runs.reverse();
        Ok(SessionHistoryPage { runs, has_more })
    }

    pub fn save_session_usage_snapshot(
        &self,
        session_id: &str,
        estimated_usd_micros: Option<i64>,
        estimated_credits_micros: Option<i64>,
        raw_breakdown: &Value,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO session_usage_snapshots(
                    session_id, estimated_usd_micros, estimated_credits_micros,
                    raw_breakdown, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(session_id) DO UPDATE SET
                    estimated_usd_micros = excluded.estimated_usd_micros,
                    estimated_credits_micros = excluded.estimated_credits_micros,
                    raw_breakdown = excluded.raw_breakdown,
                    updated_at = excluded.updated_at",
                params![
                    session_id,
                    estimated_usd_micros,
                    estimated_credits_micros,
                    raw_breakdown.to_string(),
                    now()
                ],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn finalize_provider_run_cost(
        &self,
        run_id: &str,
        cost_usd_micros: i64,
        credits_micros: Option<i64>,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE usage_records
                 SET provider_cost_usd_micros = ?2, provider_credits_micros = ?3,
                     cost_source = 'provider-estimate', finalization_state = 'provider-final',
                     updated_at = ?4
                 WHERE run_id = ?1",
                params![run_id, cost_usd_micros.max(0), credits_micros, now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn get_efficiency_receipts(
        &self,
        project_id: &str,
        session_id: &str,
        run_id: Option<&str>,
    ) -> Result<EfficiencyReceipts, String> {
        let connection = self.lock()?;
        let belongs: bool = connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM agent_sessions WHERE id = ?1 AND project_id = ?2
                 )",
                params![session_id, project_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !belongs {
            return Err("The selected session does not belong to this project.".to_string());
        }

        let run = match run_id {
            Some(run_id) => {
                let run_belongs: bool = connection
                    .query_row(
                        "SELECT EXISTS(
                            SELECT 1 FROM task_runs WHERE id = ?1 AND session_id = ?2
                         )",
                        params![run_id, session_id],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                if !run_belongs {
                    return Err("The selected run does not belong to this session.".to_string());
                }
                Some(run_efficiency_receipt(&connection, run_id)?)
            }
            None => None,
        };
        let session = aggregate_efficiency_receipt(&connection, "session", session_id, None)?;
        let project = aggregate_efficiency_receipt(&connection, "project", project_id, None)?;
        Ok(EfficiencyReceipts {
            run,
            session,
            project,
        })
    }

    /// Records a runtime event and then calls `emit` with its per-run sequence
    /// before any other event can be recorded and emitted through this method.
    /// Every adapter emits persisted events this way, so the UI receives a run's
    /// persisted events in increasing sequence order and can drop any event whose
    /// sequence it has already applied. `emit` must not use the database.
    pub fn record_runtime_message_then(
        &self,
        run_id: &str,
        message: &Value,
        emit: impl FnOnce(i64),
    ) -> Result<i64, String> {
        let _order = self
            .runtime_event_order
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let sequence = self.record_runtime_message(run_id, message)?;
        emit(sequence);
        Ok(sequence)
    }

    /// Records a runtime event and returns its per-run sequence. Use
    /// `record_runtime_message_then` when the event is also emitted.
    pub fn record_runtime_message(&self, run_id: &str, message: &Value) -> Result<i64, String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let sequence: i64 = transaction
            .query_row(
                "SELECT COALESCE(MAX(sequence), 0) + 1 FROM agent_events WHERE run_id = ?1",
                [run_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        let event_id = Uuid::new_v4().to_string();
        let event_type = message
            .get("method")
            .and_then(Value::as_str)
            .or_else(|| message.get("type").and_then(Value::as_str))
            .unwrap_or("provider.response");
        let created_at = now();
        transaction
            .execute(
                "INSERT INTO agent_events(id, run_id, sequence, event_type, payload, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    event_id,
                    run_id,
                    sequence,
                    event_type,
                    message.to_string(),
                    created_at
                ],
            )
            .map_err(db_error)?;

        if let Some(model) = telemetry::provider_model(message) {
            transaction
                .execute(
                    "UPDATE routing_decisions
                     SET model_id = ?2, model_display_name = ?2
                     WHERE run_id = ?1",
                    params![run_id, model],
                )
                .map_err(db_error)?;
        }

        if matches!(
            event_type,
            "item/commandExecution/requestApproval" | "item/fileChange/requestApproval"
        ) {
            let run_is_active = transaction
                .query_row(
                    "SELECT state = 'running' FROM task_runs WHERE id = ?1",
                    [run_id],
                    |row| row.get::<_, bool>(0),
                )
                .optional()
                .map_err(db_error)?
                .unwrap_or(false);
            if run_is_active {
                let request_id = message
                    .get("id")
                    .map(request_id_text)
                    .unwrap_or_else(|| "unknown".to_string());
                let params = message.get("params").unwrap_or(&Value::Null);
                let action_type = if event_type.contains("commandExecution") {
                    "command"
                } else {
                    "file_change"
                };
                let summary = params
                    .get("command")
                    .or_else(|| params.get("reason"))
                    .or_else(|| params.get("grantRoot"))
                    .and_then(Value::as_str)
                    .unwrap_or("Codex requested approval")
                    .to_string();
                transaction
                    .execute(
                        "INSERT INTO approvals(
                            id, session_id, run_id, event_id, provider_request_id, action_type,
                            summary, state, requested_at, resolved_at, effective_sandbox_mode
                         ) VALUES(
                            ?1,
                            (SELECT session_id FROM task_runs WHERE id = ?2),
                            ?2, ?3, ?4, ?5, ?6, 'pending', ?7, NULL,
                            (SELECT s.sandbox_mode FROM task_runs tr
                             JOIN agent_sessions s ON s.id = tr.session_id WHERE tr.id = ?2)
                         )
                         ON CONFLICT(run_id, provider_request_id) DO UPDATE SET
                            event_id = excluded.event_id,
                            action_type = excluded.action_type,
                            summary = excluded.summary
                         WHERE approvals.state = 'pending'",
                        params![
                            Uuid::new_v4().to_string(),
                            run_id,
                            event_id,
                            request_id,
                            action_type,
                            summary,
                            created_at
                        ],
                    )
                    .map_err(db_error)?;
            }
        }

        if event_type == "approval/autoSafeRefused"
            && let Some(request_id) = message.pointer("/params/requestId")
        {
            let changed = transaction
                .execute(
                    "UPDATE approvals SET resolution_rule = ?3, resolution_reason = ?4
                     WHERE run_id = ?1 AND provider_request_id = ?2 AND state = 'pending'",
                    params![
                        run_id,
                        request_id_text(request_id),
                        message.pointer("/params/rule").and_then(Value::as_str),
                        message.pointer("/params/reason").and_then(Value::as_str)
                    ],
                )
                .map_err(db_error)?;
            if changed == 0 {
                return Err("This approval request is no longer pending.".to_string());
            }
        }

        if matches!(event_type, "approval/resolved" | "serverRequest/resolved")
            && let Some(request_id) = message
                .pointer("/params/requestId")
                .or_else(|| message.get("id"))
        {
            transaction
                .execute(
                    "UPDATE approvals
                     SET state = 'cancelled', resolved_at = ?3,
                         resolution_rule = 'provider_resolved',
                         resolution_reason = 'The provider resolved this request without reporting an approval verdict.'
                     WHERE run_id = ?1 AND provider_request_id = ?2 AND state = 'pending'",
                    params![run_id, request_id_text(request_id), created_at],
                )
                .map_err(db_error)?;
        }

        if telemetry::starts_tool(message) {
            transaction
                .execute(
                    "UPDATE usage_records SET tool_calls = tool_calls + 1 WHERE run_id = ?1",
                    [run_id],
                )
                .map_err(db_error)?;
        }

        if let Some(usage) = telemetry::usage_snapshot(message) {
            let routing_models = transaction
                .query_row(
                    "SELECT model_id, baseline_model_id FROM routing_decisions WHERE run_id = ?1",
                    [run_id],
                    |row| {
                        Ok((
                            row.get::<_, Option<String>>(0)?,
                            row.get::<_, Option<String>>(1)?,
                        ))
                    },
                )
                .optional()
                .map_err(db_error)?;
            let calculation_record = UsageRecord {
                run_id: run_id.to_string(),
                input_tokens: usage.input_tokens,
                output_tokens: usage.output_tokens,
                cached_tokens: usage.cached_tokens,
                cache_write_tokens: usage.cache_write_tokens,
                reasoning_output_tokens: usage.reasoning_output_tokens,
                total_tokens: usage.total_tokens,
                context_tokens: usage.context_tokens,
                tool_calls: 0,
                accounting_scope: "turn-last".to_string(),
                accounting_version: "1".to_string(),
                calculated_cost_usd_micros: None,
                provider_cost_usd_micros: None,
                provider_credits_micros: None,
                routing_savings_usd_micros: None,
                cache_savings_usd_micros: None,
                cost_source: "catalog-estimate".to_string(),
                rate_card_version: Some(efficiency::RATE_CARD_VERSION.to_string()),
                finalization_state: "live".to_string(),
                updated_at: None,
                metadata: usage.metadata.clone(),
            };
            let claude_catalog_cost = routing_models
                .as_ref()
                .and_then(|(selected, _)| selected.as_deref())
                .map(|model| {
                    claude_platform_catalog_cost(
                        &transaction,
                        run_id,
                        model,
                        calculation_record.input_tokens.unwrap_or(0),
                        calculation_record.cached_tokens.unwrap_or(0),
                        calculation_record.cache_write_tokens.unwrap_or(0),
                        calculation_record.output_tokens.unwrap_or(0),
                    )
                })
                .transpose()?
                .flatten();
            let calculated_cost =
                claude_catalog_cost
                    .as_ref()
                    .map(|(cost, _)| *cost)
                    .or_else(|| {
                        routing_models
                            .as_ref()
                            .and_then(|(selected, _)| selected.as_deref())
                            .and_then(|model| efficiency::model_cost(model, &calculation_record))
                            .map(|cost| cost.actual_cost_usd_micros)
                    });
            let rate_card_version = claude_catalog_cost
                .as_ref()
                .map(|(_, version)| version.as_str())
                .unwrap_or(efficiency::RATE_CARD_VERSION);
            let (routing_savings, cache_savings) = routing_models
                .as_ref()
                .and_then(|(selected, baseline)| {
                    efficiency::savings(
                        selected.as_deref()?,
                        baseline.as_deref()?,
                        &calculation_record,
                    )
                })
                .map(|values| (Some(values.0), Some(values.1)))
                .unwrap_or((None, None));
            transaction
                .execute(
                    "UPDATE usage_records
                     SET input_tokens = ?2, output_tokens = ?3, cached_tokens = ?4,
                         cache_write_tokens = ?5, reasoning_output_tokens = ?6,
                         total_tokens = ?7, context_tokens = ?8, metadata = ?9,
                         accounting_scope = 'turn-last', accounting_version = '1',
                         calculated_cost_usd_micros = ?10,
                         routing_savings_usd_micros = ?11,
                         cache_savings_usd_micros = ?12,
                         cost_source = CASE WHEN ?10 IS NULL THEN 'unavailable'
                                            ELSE 'catalog-estimate' END,
                         rate_card_version = ?13, finalization_state = 'live', updated_at = ?14
                     WHERE run_id = ?1",
                    params![
                        run_id,
                        usage.input_tokens,
                        usage.output_tokens,
                        usage.cached_tokens,
                        usage.cache_write_tokens,
                        usage.reasoning_output_tokens,
                        usage.total_tokens,
                        usage.context_tokens,
                        usage.metadata.to_string(),
                        calculated_cost,
                        routing_savings,
                        cache_savings,
                        rate_card_version,
                        now()
                    ],
                )
                .map_err(db_error)?;
        }

        // Child-agent turns are persisted in the parent run's event stream, but
        // they must never transition the parent task/session to a terminal state.
        // Native App Server events carry the originating thread id in params.
        let message_thread_id = message.pointer("/params/threadId").and_then(Value::as_str);
        let root_thread_id: Option<String> = transaction
            .query_row(
                "SELECT provider_session_ref FROM agent_sessions
                 WHERE id = (SELECT session_id FROM task_runs WHERE id = ?1)",
                [run_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        let is_root_event = message_thread_id
            .map(|thread_id| root_thread_id.as_deref() == Some(thread_id))
            .unwrap_or(true);

        if is_root_event {
            if let Some((state, error)) = telemetry::completed_run_state(message) {
                let timestamp = now();
                let changed = transaction
                    .execute(
                        "UPDATE task_runs SET state = ?2, ended_at = ?3, error_summary = ?4
                     WHERE id = ?1 AND state = 'running'",
                        params![run_id, state, timestamp, error],
                    )
                    .map_err(db_error)?;
                if changed > 0 {
                    transaction
                        .execute(
                            "UPDATE agent_sessions
                         SET state = CASE WHEN ?2 = 'failed' THEN 'failed' ELSE 'ready' END
                         WHERE id = (SELECT session_id FROM task_runs WHERE id = ?1)",
                            params![run_id, state],
                        )
                        .map_err(db_error)?;
                    finalize_usage_record(&transaction, run_id, &timestamp)?;
                    sync_workflow_run_state(&transaction, run_id, state, &timestamp)?;
                    invalidate_pending_approvals(
                        &transaction,
                        run_id,
                        &timestamp,
                        "The run ended before this approval was resolved.",
                    )?;
                }
            } else if let Some(error) = telemetry::runtime_error(message) {
                let timestamp = now();
                let changed = transaction
                    .execute(
                        "UPDATE task_runs
                     SET state = 'failed', ended_at = ?2, error_summary = ?3
                     WHERE id = ?1 AND state = 'running'",
                        params![run_id, timestamp, error],
                    )
                    .map_err(db_error)?;
                if changed > 0 {
                    sync_workflow_run_state(&transaction, run_id, "failed", &timestamp)?;
                    invalidate_pending_approvals(
                        &transaction,
                        run_id,
                        &timestamp,
                        "The provider failed before this approval was resolved.",
                    )?;
                    finalize_usage_record(&transaction, run_id, &timestamp)?;
                }
            }
        }

        transaction.commit().map_err(db_error)?;
        Ok(sequence)
    }

    pub fn resolve_approval(
        &self,
        run_id: &str,
        provider_request_id: &Value,
        state: &str,
    ) -> Result<(), String> {
        self.resolve_approval_with_metadata(
            run_id,
            provider_request_id,
            state,
            ApprovalResolutionSource::ManualUi,
            None,
            None,
        )
    }

    pub fn pending_approval_payload(
        &self,
        run_id: &str,
        provider_request_id: &Value,
    ) -> Result<(String, Value, Option<Value>), String> {
        let connection = self.lock()?;
        let (action, payload, sequence): (String, String, i64) = connection
            .query_row(
                "SELECT a.action_type, e.payload, e.sequence
                 FROM approvals a
                 JOIN agent_events e ON e.id = a.event_id
                 WHERE a.run_id = ?1 AND a.provider_request_id = ?2 AND a.state = 'pending'",
                params![run_id, request_id_text(provider_request_id)],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "This approval request is no longer pending.".to_string())?;
        let payload: Value = serde_json::from_str(&payload)
            .map_err(|_| "The pending approval payload is not valid JSON.".to_string())?;
        let item = if action == "file_change"
            && let Some(thread) = payload.pointer("/params/threadId").and_then(Value::as_str)
            && let Some(turn) = payload.pointer("/params/turnId").and_then(Value::as_str)
            && let Some(item) = payload.pointer("/params/itemId").and_then(Value::as_str)
            && !thread.is_empty()
            && !turn.is_empty()
            && !item.is_empty()
        {
            // Only an initial canonical fileChange start can authorize a patch.
            // A newer update or another request for the item may describe work
            // that differs from the original plan (such as a retry).
            let mut statement = connection.prepare(
                "SELECT event_type, json_extract(payload, '$.params.item'), sequence
                 FROM agent_events
                 WHERE run_id = ?1
                   AND event_type IN ('item/started', 'item/completed', 'item/fileChange/patchUpdated',
                                      'item/fileChange/requestApproval')
                   AND json_extract(payload, '$.params.threadId') = ?2
                   AND json_extract(payload, '$.params.turnId') = ?3
                   AND COALESCE(json_extract(payload, '$.params.item.id'),
                                json_extract(payload, '$.params.itemId')) = ?4
                   AND sequence != ?5
                   AND (event_type != 'item/fileChange/patchUpdated' OR sequence > (
                       SELECT COALESCE(MAX(start.sequence), 0) FROM agent_events start
                       WHERE start.run_id = ?1 AND start.event_type = 'item/started'
                         AND json_extract(start.payload, '$.params.threadId') = ?2
                         AND json_extract(start.payload, '$.params.turnId') = ?3
                         AND json_extract(start.payload, '$.params.item.id') = ?4
                   ))
                 ORDER BY sequence DESC
                 LIMIT 2",
            ).map_err(db_error)?;
            let mut rows = statement
                .query(params![run_id, thread, turn, item, sequence])
                .map_err(db_error)?;
            let latest = rows
                .next()
                .map_err(db_error)?
                .map(|row| {
                    Ok::<_, rusqlite::Error>((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })
                .transpose()
                .map_err(db_error)?;
            match latest {
                Some((event, Some(item), start_sequence))
                    if event == "item/started"
                        && start_sequence < sequence
                        && rows.next().map_err(db_error)?.is_none() =>
                {
                    serde_json::from_str::<Value>(&item).ok().filter(|item| {
                        item.get("type").and_then(Value::as_str) == Some("fileChange")
                            && item.get("status").and_then(Value::as_str) == Some("inProgress")
                    })
                }
                _ => None,
            }
        } else {
            None
        };
        Ok((action, payload, item))
    }

    pub fn resolve_approval_with_metadata(
        &self,
        run_id: &str,
        provider_request_id: &Value,
        state: &str,
        source: ApprovalResolutionSource,
        rule: Option<&str>,
        reason: Option<&str>,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE approvals
                 SET state = ?3, resolved_at = ?4, resolution_source = ?5,
                     resolution_rule = ?6, resolution_reason = ?7
                 WHERE run_id = ?1 AND provider_request_id = ?2 AND state = 'pending'
                   AND EXISTS(
                     SELECT 1 FROM task_runs
                     WHERE id = approvals.run_id AND state = 'running'
                   )",
                params![
                    run_id,
                    request_id_text(provider_request_id),
                    state,
                    now(),
                    approval_resolution_source_text(source),
                    rule,
                    reason
                ],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("This approval request is no longer pending.".to_string());
        }
        Ok(())
    }

    pub fn mark_approval_delivery_uncertain(
        &self,
        run_id: &str,
        provider_request_id: &Value,
        reason: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE approvals
                 SET state = 'delivery_uncertain', resolved_at = ?3,
                     resolution_reason = ?4
                 WHERE run_id = ?1 AND provider_request_id = ?2
                   AND state IN ('approved', 'rejected')",
                params![run_id, request_id_text(provider_request_id), now(), reason],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("This approval decision is no longer awaiting delivery.".to_string());
        }
        Ok(())
    }

    pub fn mark_runtime_terminated(&self, session_id: &str, reason: &str) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let timestamp = now();
        let run_ids = {
            let mut statement = transaction
                .prepare(
                    "SELECT id FROM task_runs
                     WHERE session_id = ?1 AND state = 'running'",
                )
                .map_err(db_error)?;
            statement
                .query_map([session_id], |row| row.get::<_, String>(0))
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        transaction
            .execute(
                "UPDATE agent_sessions SET state = 'failed', ended_at = ?2 WHERE id = ?1",
                params![session_id, timestamp],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE task_runs
                 SET state = 'failed', ended_at = ?2, error_summary = ?3
                 WHERE session_id = ?1 AND state = 'running'",
                params![session_id, timestamp, reason],
            )
            .map_err(db_error)?;
        for run_id in run_ids {
            sync_workflow_run_state(&transaction, &run_id, "failed", &timestamp)?;
            invalidate_pending_approvals(&transaction, &run_id, &timestamp, reason)?;
        }
        transaction
            .execute(
                "UPDATE conversation_compressions
                 SET state = 'failed', completed_at = ?2, error_summary = ?3
                 WHERE session_id = ?1 AND state IN ('requested', 'running')",
                params![session_id, timestamp, reason],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)
    }

    pub fn mark_runtime_closed(&self, session_id: &str) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE agent_sessions
                 SET state = CASE WHEN state = 'active' THEN 'ready' ELSE state END,
                     ended_at = ?2
                 WHERE id = ?1",
                params![session_id, now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn list_workflow_templates(
        &self,
        project_id: Option<&str>,
    ) -> Result<Vec<WorkflowTemplate>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id, project_id, slug, name, description, kind, state, revision,
                        phases_json, created_at, updated_at
                 FROM workflow_templates
                 WHERE state = 'active' AND (project_id IS NULL OR project_id = ?1)
                 ORDER BY project_id IS NOT NULL, name",
            )
            .map_err(db_error)?;
        statement
            .query_map([project_id], workflow_template_from_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)
    }

    pub fn create_collaboration_run(
        &self,
        request: &crate::core::StartCollaborationRequest,
        context_snapshot_json: &str,
        input_snapshot_json: &str,
    ) -> Result<CollaborationRun, String> {
        let environment = match request.environment_id.as_deref() {
            Some(environment_id) => self.get_environment(environment_id)?,
            None => self.primary_environment(&request.project_id)?,
        };
        if environment.project_id != request.project_id {
            return Err("Choose an environment from this project.".to_string());
        }
        if environment.state != EnvironmentState::Ready {
            return Err("The selected environment is not ready for collaboration.".to_string());
        }
        let objective = request.objective.trim();
        if objective.is_empty() {
            return Err("Describe the collaboration objective before starting.".to_string());
        }
        let title = discussion_title(&request.title, objective)?;
        let continuation_brief = request
            .continuation_brief
            .as_deref()
            .map(str::trim)
            .filter(|brief| !brief.is_empty());
        if continuation_brief.is_some_and(|brief| brief.chars().count() > 2_000) {
            return Err("Keep the continuation brief under 2,000 characters.".to_string());
        }
        if let Some(parent_run_id) = request.parent_run_id.as_deref() {
            let parent = self.get_collaboration_run(parent_run_id)?;
            if parent.project_id != request.project_id {
                return Err("Choose a previous Discussion from this project.".to_string());
            }
            if !parent
                .artifacts
                .iter()
                .any(|artifact| artifact.artifact_kind == "final-synthesis")
            {
                return Err(
                    "The previous Discussion does not have a collaborative result yet.".to_string(),
                );
            }
        }
        if !(2..=4).contains(&request.participants.len()) {
            return Err("Collaborate requires between two and four participants.".to_string());
        }
        if !(1..=3).contains(&request.review_rounds) {
            return Err("Peer conversation supports one to three review rounds.".to_string());
        }
        if !matches!(request.approval_policy.as_str(), "manual" | "yolo") {
            return Err("Choose either manual or YOLO approval mode.".to_string());
        }
        let mut participant_ids = HashSet::new();
        let mut exact_targets = HashSet::new();
        let mut profiles = Vec::with_capacity(request.participants.len());
        for participant in &request.participants {
            if participant.participant_id.trim().is_empty()
                || !participant_ids.insert(participant.participant_id.clone())
            {
                return Err("Each participant needs a unique identifier.".to_string());
            }
            crate::providers::validate_execution_target(&participant.execution_target)?;
            let model = if participant.execution_target.model_policy == "pinned" {
                participant
                    .execution_target
                    .model_id
                    .clone()
                    .unwrap_or_else(|| "default".to_string())
            } else {
                "auto".to_string()
            };
            let exact = (
                participant.agent_profile_id.clone(),
                participant.execution_target.provider_id.clone(),
                participant.execution_target.connection_id.clone(),
                model,
            );
            if !exact_targets.insert(exact) {
                return Err(
                    "Two participants cannot use the exact same agent, connection, and model."
                        .to_string(),
                );
            }
            profiles.push(self.get_agent_profile_for_project(
                &request.project_id,
                &participant.agent_profile_id,
            )?);
        }
        let finalizer_participant_id = request
            .finalizer_participant_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
            .unwrap_or(&request.participants[0].participant_id);
        if !participant_ids.contains(finalizer_participant_id) {
            return Err("Choose a final synthesizer from this collaboration.".to_string());
        }

        let timestamp = now();
        let run_id = Uuid::new_v4().to_string();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        if request.approval_policy == "yolo" {
            for participant in &request.participants {
                quality::require_qualified_participant(
                    &transaction,
                    &request.project_id,
                    &participant.agent_profile_id,
                    &serde_json::to_string(&participant.execution_target)
                        .map_err(|e| e.to_string())?,
                )?;
            }
        }
        transaction
            .execute(
                "INSERT INTO collaboration_runs(
                    id, project_id, environment_id, template_slug, template_revision, title, objective,
                    parent_run_id, continuation_brief, state,
                    current_phase, review_rounds, approval_policy, finalizer_participant_id,
                    context_snapshot_json, input_snapshot_json, portable_state, created_at, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8, 'running', 'initial',
                    ?9, ?10, ?11, ?12, ?13,
                    CASE WHEN EXISTS(
                        SELECT 1 FROM project_memory_settings
                        WHERE project_id = ?2 AND enabled = 1
                    ) THEN 'pending' ELSE 'disabled' END,
                    ?14, ?14)",
                params![
                    run_id,
                    request.project_id,
                    environment.id,
                    request.template_slug,
                    title,
                    objective,
                    request.parent_run_id,
                    continuation_brief,
                    request.review_rounds,
                    request.approval_policy,
                    finalizer_participant_id,
                    context_snapshot_json,
                    input_snapshot_json,
                    timestamp,
                ],
            )
            .map_err(db_error)?;
        for (position, (participant, profile)) in
            request.participants.iter().zip(profiles.iter()).enumerate()
        {
            let target_json = serde_json::to_string(&participant.execution_target)
                .map_err(|error| format!("Execution target could not be saved: {error}"))?;
            transaction
                .execute(
                    "INSERT INTO collaboration_participants(
                        id, workflow_run_id, position, agent_profile_id, agent_name, agent_role,
                        agent_revision, execution_target_json, effective_sandbox_mode, state,
                        completed_rounds
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'read-only', 'queued', 0)",
                    params![
                        participant.participant_id,
                        run_id,
                        i64::try_from(position).unwrap_or(i64::MAX),
                        participant.agent_profile_id,
                        profile.name,
                        profile.role,
                        profile.revision,
                        target_json,
                    ],
                )
                .map_err(db_error)?;
        }
        insert_collaboration_event(
            &transaction,
            &run_id,
            "run-started",
            "initial",
            0,
            None,
            None,
            None,
            None,
            None,
            &format!(
                "Collaboration started with {} participants and {} peer-review round{}.",
                request.participants.len(),
                request.review_rounds,
                if request.review_rounds == 1 { "" } else { "s" }
            ),
            &timestamp,
        )?;
        let finalizer_label = request
            .participants
            .iter()
            .position(|participant| participant.participant_id == finalizer_participant_id)
            .and_then(|position| {
                request
                    .participants
                    .get(position)
                    .zip(profiles.get(position))
            })
            .map(|(participant, profile)| {
                let provider = match participant.execution_target.provider_id.as_str() {
                    providers::CODEX_PROVIDER_ID => "Codex",
                    providers::ANTHROPIC_PROVIDER_ID => "Claude",
                    other => other,
                };
                format!("{provider} ({})", profile.name)
            })
            .unwrap_or_else(|| "The first participant".to_string());
        insert_collaboration_event(
            &transaction,
            &run_id,
            "finalizer-selected",
            "initial",
            0,
            Some(finalizer_participant_id),
            None,
            None,
            None,
            None,
            &format!("{finalizer_label} is the final synthesizer."),
            &timestamp,
        )?;
        transaction.commit().map_err(db_error)?;
        drop(connection);
        self.get_collaboration_run(&run_id)
    }

    pub fn list_collaboration_runs(
        &self,
        project_id: &str,
    ) -> Result<Vec<CollaborationRun>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT id FROM collaboration_runs WHERE project_id = ?1 ORDER BY created_at DESC",
            )
            .map_err(db_error)?;
        let ids = statement
            .query_map([project_id], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        drop(statement);
        drop(connection);
        ids.iter()
            .map(|id| self.get_collaboration_run(id))
            .collect()
    }

    pub fn list_discussion_summaries(
        &self,
        project_id: &str,
    ) -> Result<Vec<DiscussionSummary>, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT cr.id, cr.project_id, cr.title, cr.objective, cr.parent_run_id,
                        cr.state, cr.current_phase, cr.created_at, cr.updated_at,
                        cr.completed_at,
                        EXISTS(SELECT 1 FROM workflow_artifacts wa
                               WHERE wa.workflow_run_id = cr.id
                                 AND wa.artifact_kind = 'final-synthesis'),
                        cr.continuation_brief, cr.portable_state,
                        cr.portable_relative_path, cr.portable_error
                 FROM collaboration_runs cr
                 WHERE cr.project_id = ?1
                 ORDER BY cr.created_at DESC",
            )
            .map_err(db_error)?;
        let mut summaries = statement
            .query_map([project_id], |row| {
                Ok(DiscussionSummary {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    title: row.get(2)?,
                    objective: row.get(3)?,
                    parent_run_id: row.get(4)?,
                    state: row.get(5)?,
                    current_phase: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                    completed_at: row.get(9)?,
                    result_available: row.get(10)?,
                    continuation_brief: row.get(11)?,
                    portable_state: row.get(12)?,
                    portable_relative_path: row.get(13)?,
                    portable_error: row.get(14)?,
                    participants: Vec::new(),
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        drop(statement);
        for summary in &mut summaries {
            let mut participants = connection
                .prepare(
                    "SELECT cp.id, cp.position, cp.agent_name, cp.execution_target_json,
                            cp.state, cp.session_id,
                            EXISTS(SELECT 1 FROM workflow_artifacts wa
                                   WHERE wa.workflow_run_id = cp.workflow_run_id
                                     AND wa.participant_id = cp.id)
                     FROM collaboration_participants cp
                     WHERE cp.workflow_run_id = ?1
                     ORDER BY cp.position",
                )
                .map_err(db_error)?;
            summary.participants = participants
                .query_map([summary.id.as_str()], |row| {
                    let target_json: String = row.get(3)?;
                    let target =
                        serde_json::from_str::<crate::core::AgentExecutionTarget>(&target_json)
                            .unwrap_or_default();
                    Ok(DiscussionParticipantSummary {
                        id: row.get(0)?,
                        position: row.get(1)?,
                        agent_name: row.get(2)?,
                        provider_id: target.provider_id,
                        model_id: target.model_id,
                        state: row.get(4)?,
                        session_id: row.get(5)?,
                        analysis_available: row.get(6)?,
                    })
                })
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?;
        }
        Ok(summaries)
    }

    pub fn restore_portable_manifest(
        &self,
        project_id: &str,
        manifest: &crate::portable_memory::PortableProjectManifest,
        artifact_contents: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        if manifest.project_id != project_id {
            return Err(
                "The portable record project identity does not match the attachment.".to_string(),
            );
        }
        let environment = self.primary_environment(project_id)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let timestamp = now();
        transaction
            .execute(
                "INSERT INTO project_memory_settings(
                    project_id, enabled, relative_path, state, last_synced_at, error
                 ) VALUES(?1, 1, ?2, 'ready', ?3, NULL)
                 ON CONFLICT(project_id) DO UPDATE SET enabled = 1,
                    relative_path = excluded.relative_path, state = 'ready',
                    last_synced_at = excluded.last_synced_at, error = NULL",
                params![project_id, manifest.relative_path, timestamp],
            )
            .map_err(db_error)?;
        for decision in &manifest.decisions {
            transaction
                .execute(
                    "INSERT INTO project_decisions(
                        id, project_id, category, summary, state, created_at, updated_at
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT(id) DO UPDATE SET category = excluded.category,
                        summary = excluded.summary, state = excluded.state,
                        updated_at = excluded.updated_at",
                    params![
                        decision.id,
                        project_id,
                        decision.category,
                        decision.summary,
                        decision.state,
                        decision.created_at,
                        decision.updated_at,
                    ],
                )
                .map_err(db_error)?;
        }
        for discussion in &manifest.discussions {
            transaction
                .execute(
                    "INSERT INTO collaboration_runs(
                        id, project_id, environment_id, template_slug, template_revision,
                        title, objective, parent_run_id, continuation_brief, state,
                        current_phase, review_rounds, approval_policy, finalizer_participant_id,
                        context_snapshot_json, input_snapshot_json, created_at, updated_at,
                        completed_at, portable_state, portable_relative_path,
                        portable_content_sha256, portable_synced_at
                     ) VALUES(?1, ?2, ?3, 'recovered-discussion', 1, ?4, ?5, NULL, ?6,
                        'recovered', 'completed', 1, 'manual', ?7, '{}', '[]', ?8, ?9,
                        ?10, 'ready', ?11, ?12, ?13)
                     ON CONFLICT(id) DO UPDATE SET title = excluded.title,
                        objective = excluded.objective,
                        continuation_brief = excluded.continuation_brief,
                        state = 'recovered', current_phase = 'completed',
                        completed_at = excluded.completed_at,
                        portable_state = 'ready',
                        portable_relative_path = excluded.portable_relative_path,
                        portable_content_sha256 = excluded.portable_content_sha256,
                        portable_synced_at = excluded.portable_synced_at,
                        portable_error = NULL",
                    params![
                        discussion.id,
                        project_id,
                        environment.id,
                        discussion.title,
                        discussion.objective,
                        discussion.continuation_brief,
                        discussion
                            .participants
                            .first()
                            .map(|participant| participant.id.as_str()),
                        discussion.created_at,
                        discussion.updated_at,
                        discussion.completed_at,
                        discussion.relative_path,
                        discussion.result_sha256,
                        timestamp,
                    ],
                )
                .map_err(db_error)?;
            for participant in &discussion.participants {
                let target = AgentExecutionTarget {
                    provider_id: participant.provider_id.clone(),
                    connection_id: "recovered".to_string(),
                    model_policy: if participant.model_id.is_some() {
                        "pinned".to_string()
                    } else {
                        "auto".to_string()
                    },
                    model_id: participant.model_id.clone(),
                    reasoning_effort: None,
                };
                let target_json = serde_json::to_string(&target)
                    .map_err(|error| format!("Recovered participant target is invalid: {error}"))?;
                transaction
                    .execute(
                        "INSERT INTO collaboration_participants(
                            id, workflow_run_id, position, agent_profile_id, agent_name,
                            agent_role, agent_revision, execution_target_json,
                            effective_sandbox_mode, state, completed_rounds, completed_at
                         ) VALUES(?1, ?2, ?3, ?4, ?5, 'recovered', 1, ?6,
                            'read-only', 'recovered', 0, ?7)
                         ON CONFLICT(id) DO UPDATE SET agent_name = excluded.agent_name,
                            execution_target_json = excluded.execution_target_json,
                            state = 'recovered', session_id = NULL, active_run_id = NULL,
                            completed_at = excluded.completed_at",
                        params![
                            participant.id,
                            discussion.id,
                            participant.position,
                            format!("recovered:{}", participant.id),
                            participant.agent_name,
                            target_json,
                            discussion.completed_at,
                        ],
                    )
                    .map_err(db_error)?;
                if let Some(path) = participant.analysis_path.as_deref()
                    && let Some(content) = artifact_contents.get(path)
                {
                    transaction
                        .execute(
                            "INSERT INTO workflow_artifacts(
                                id, workflow_run_id, participant_id, artifact_kind,
                                round, content, content_sha256, source_run_id, created_at
                             ) VALUES(?1, ?2, ?3, 'recovered-analysis', 0, ?4, ?5, NULL, ?6)
                             ON CONFLICT(id) DO UPDATE SET content = excluded.content,
                                content_sha256 = excluded.content_sha256",
                            params![
                                format!("portable:{}:analysis", participant.id),
                                discussion.id,
                                participant.id,
                                content,
                                participant.content_sha256,
                                discussion.updated_at,
                            ],
                        )
                        .map_err(db_error)?;
                }
            }
            if let Some(path) = discussion.result_path.as_deref()
                && let Some(content) = artifact_contents.get(path)
            {
                transaction
                    .execute(
                        "INSERT INTO workflow_artifacts(
                            id, workflow_run_id, participant_id, artifact_kind,
                            round, content, content_sha256, source_run_id, created_at
                         ) VALUES(?1, ?2, NULL, 'final-synthesis', 0, ?3, ?4, NULL, ?5)
                         ON CONFLICT(id) DO UPDATE SET content = excluded.content,
                            content_sha256 = excluded.content_sha256",
                        params![
                            format!("portable:{}:result", discussion.id),
                            discussion.id,
                            content,
                            discussion.result_sha256,
                            discussion.updated_at,
                        ],
                    )
                    .map_err(db_error)?;
            }
            transaction
                .execute(
                    "INSERT OR IGNORE INTO collaboration_events(
                        id, workflow_run_id, sequence, event_type, phase, round,
                        summary, created_at
                     ) VALUES(?1, ?2, 1, 'portable-record-restored', 'completed', 0,
                        'Verified portable Discussion restored as read-only history.', ?3)",
                    params![
                        format!("portable:{}:restored", discussion.id),
                        discussion.id,
                        timestamp,
                    ],
                )
                .map_err(db_error)?;
        }
        for discussion in &manifest.discussions {
            if let Some(parent_id) = discussion.parent_discussion_id.as_deref() {
                transaction
                    .execute(
                        "UPDATE collaboration_runs SET parent_run_id = ?2 WHERE id = ?1",
                        params![discussion.id, parent_id],
                    )
                    .map_err(db_error)?;
            }
        }
        transaction.commit().map_err(db_error)
    }

    pub fn project_memory_status(&self, project_id: &str) -> Result<ProjectMemoryStatus, String> {
        let connection = self.lock()?;
        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
                [project_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !exists {
            return Err("The selected project is no longer available.".to_string());
        }
        let stored = connection
            .query_row(
                "SELECT enabled, relative_path, state, last_synced_at, error
                 FROM project_memory_settings WHERE project_id = ?1",
                [project_id],
                |row| {
                    Ok((
                        row.get::<_, bool>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?
            .unwrap_or((
                false,
                "CNERD Analysis".to_string(),
                "disabled".to_string(),
                None,
                None,
            ));
        let eligible_backfill_count = connection
            .query_row(
                "SELECT COUNT(*) FROM collaboration_runs cr
                 WHERE cr.project_id = ?1
                   AND cr.portable_state != 'ready'
                   AND EXISTS(SELECT 1 FROM workflow_artifacts wa
                              WHERE wa.workflow_run_id = cr.id
                                AND wa.artifact_kind = 'final-synthesis')",
                [project_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        Ok(ProjectMemoryStatus {
            project_id: project_id.to_string(),
            enabled: stored.0,
            relative_path: stored.1,
            state: stored.2,
            last_synced_at: stored.3,
            error: stored.4,
            eligible_backfill_count,
        })
    }

    pub fn set_project_memory_configuration(
        &self,
        project_id: &str,
        enabled: bool,
        relative_path: &str,
        state: &str,
        error: Option<&str>,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO project_memory_settings(
                    project_id, enabled, relative_path, state, last_synced_at, error
                 ) VALUES(?1, ?2, ?3, ?4, NULL, ?5)
                 ON CONFLICT(project_id) DO UPDATE SET
                    enabled = excluded.enabled,
                    relative_path = excluded.relative_path,
                    state = excluded.state,
                    error = excluded.error",
                params![project_id, enabled, relative_path, state, error],
            )
            .map_err(db_error)?;
        if !enabled {
            connection
                .execute(
                    "UPDATE collaboration_runs
                     SET portable_state = CASE WHEN portable_state = 'ready' THEN portable_state ELSE 'disabled' END,
                         portable_error = NULL
                     WHERE project_id = ?1",
                    [project_id],
                )
                .map_err(db_error)?;
        }
        Ok(())
    }

    pub fn project_memory_manifest_hash(&self, project_id: &str) -> Result<Option<String>, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT manifest_sha256 FROM project_memory_settings WHERE project_id = ?1",
                [project_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)
            .map(Option::flatten)
    }

    pub fn mark_project_memory_synced(
        &self,
        project_id: &str,
        manifest_sha256: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE project_memory_settings
                 SET state = 'ready', last_synced_at = ?2, error = NULL,
                     manifest_sha256 = ?3
                 WHERE project_id = ?1",
                params![project_id, now(), manifest_sha256],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn set_collaboration_portable_state(
        &self,
        run_id: &str,
        state: &str,
        relative_path: Option<&str>,
        content_sha256: Option<&str>,
        error: Option<&str>,
    ) -> Result<(), String> {
        let timestamp = now();
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE collaboration_runs
                 SET portable_state = ?2,
                     portable_relative_path = COALESCE(?3, portable_relative_path),
                     portable_content_sha256 = COALESCE(?4, portable_content_sha256),
                     portable_synced_at = CASE WHEN ?2 = 'ready' THEN ?6 ELSE portable_synced_at END,
                     portable_error = ?5, updated_at = ?6
                 WHERE id = ?1",
                params![run_id, state, relative_path, content_sha256, error, timestamp],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn rename_collaboration(&self, run_id: &str, title: &str) -> Result<(), String> {
        let title = discussion_title(title, title)?;
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE collaboration_runs SET title = ?2, portable_state = CASE
                    WHEN portable_state = 'disabled' THEN portable_state ELSE 'pending' END,
                    portable_error = NULL, updated_at = ?3 WHERE id = ?1",
                params![run_id, title, now()],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The Discussion is no longer available.".to_string());
        }
        Ok(())
    }

    pub fn set_collaboration_continuation_brief(
        &self,
        run_id: &str,
        brief: Option<&str>,
    ) -> Result<(), String> {
        if brief.is_some_and(|value| value.chars().count() > 2_000) {
            return Err("Keep the continuation brief under 2,000 characters.".to_string());
        }
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE collaboration_runs SET continuation_brief = ?2, updated_at = ?3
                 WHERE id = ?1",
                params![run_id, brief, now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn get_collaboration_run(&self, run_id: &str) -> Result<CollaborationRun, String> {
        let connection = self.lock()?;
        let mut run = connection
            .query_row(
                "SELECT id, project_id, environment_id, template_slug, template_revision, title,
                        objective, parent_run_id, continuation_brief, state, current_phase,
                        review_rounds, approval_policy, finalizer_participant_id,
                        writer_participant_id, context_snapshot_json, input_snapshot_json,
                        error_summary, created_at, updated_at, completed_at, portable_state,
                        portable_relative_path, portable_content_sha256, portable_synced_at,
                        portable_error
                 FROM collaboration_runs WHERE id = ?1",
                [run_id],
                collaboration_run_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The collaboration run is no longer available.".to_string())?;
        let mut participants = connection
            .prepare(
                "SELECT id, workflow_run_id, position, agent_profile_id, agent_name, agent_role,
                        agent_revision, execution_target_json, effective_sandbox_mode, state,
                        session_id, active_run_id, completed_rounds, error_summary, started_at,
                        completed_at
                 FROM collaboration_participants WHERE workflow_run_id = ?1 ORDER BY position",
            )
            .map_err(db_error)?;
        run.participants = participants
            .query_map([run_id], collaboration_participant_from_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        let mut artifacts = connection
            .prepare(
                "SELECT id, workflow_run_id, participant_id, artifact_kind, round, content,
                        content_sha256, source_run_id, created_at
                 FROM workflow_artifacts WHERE workflow_run_id = ?1 ORDER BY created_at, id",
            )
            .map_err(db_error)?;
        run.artifacts = artifacts
            .query_map([run_id], workflow_artifact_from_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        let mut timeline = connection
            .prepare(
                "SELECT id, workflow_run_id, sequence, event_type, phase, round,
                        participant_id, source_participant_id, target_participant_id,
                        artifact_id, source_run_id, summary, created_at
                 FROM collaboration_events WHERE workflow_run_id = ?1 ORDER BY sequence",
            )
            .map_err(db_error)?;
        run.timeline = timeline
            .query_map([run_id], collaboration_timeline_event_from_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        if run.timeline.is_empty() {
            run.timeline = reconstruct_collaboration_timeline(&run);
        }
        Ok(run)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_collaboration_event(
        &self,
        workflow_run_id: &str,
        event_type: &str,
        phase: &str,
        round: i64,
        participant_id: Option<&str>,
        source_participant_id: Option<&str>,
        target_participant_id: Option<&str>,
        artifact_id: Option<&str>,
        source_run_id: Option<&str>,
        summary: &str,
    ) -> Result<CollaborationTimelineEvent, String> {
        let timestamp = now();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let event = insert_collaboration_event(
            &transaction,
            workflow_run_id,
            event_type,
            phase,
            round,
            participant_id,
            source_participant_id,
            target_participant_id,
            artifact_id,
            source_run_id,
            summary,
            &timestamp,
        )?;
        transaction.commit().map_err(db_error)?;
        Ok(event)
    }

    pub fn set_collaboration_phase(
        &self,
        run_id: &str,
        state: &str,
        phase: &str,
        error_summary: Option<&str>,
    ) -> Result<(), String> {
        let timestamp = now();
        let connection = self.lock()?;
        if state == "completed"
            || (state == "running"
                && (phase == "implementation"
                    || phase == "verification"
                    || phase.starts_with("peer-round-")
                    || phase == "synthesis"))
        {
            quality::require_collaboration(&connection, run_id, state == "completed")?;
        }
        let changed = connection
            .execute(
                "UPDATE collaboration_runs
                 SET state = ?2, current_phase = ?3, error_summary = ?4, updated_at = ?5,
                     completed_at = CASE WHEN ?2 IN ('completed', 'cancelled') THEN ?5 ELSE completed_at END
                 WHERE id = ?1",
                params![run_id, state, phase, error_summary, timestamp],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The collaboration run is no longer available.".to_string());
        }
        Ok(())
    }

    pub fn set_collaboration_finalizer(
        &self,
        run_id: &str,
        participant_id: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        let belongs: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM collaboration_participants WHERE id = ?1 AND workflow_run_id = ?2)",
                params![participant_id, run_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !belongs {
            return Err("Choose a participant from this collaboration.".to_string());
        }
        let waiting:bool=connection.query_row("SELECT EXISTS(SELECT 1 FROM collaboration_runs WHERE id=?1 AND ((current_phase='awaiting-finalizer' AND finalizer_participant_id IS NULL) OR current_phase='synthesis-needs-attention'))",[run_id],|r|r.get(0)).map_err(db_error)?;
        if !waiting {
            return Err(
                "This workflow is not waiting for selection, or one was already selected.".into(),
            );
        }
        quality::require_collaboration(&connection, run_id, false)?;
        let changed = connection
            .execute(
                "UPDATE collaboration_runs
                 SET finalizer_participant_id = ?2, state = 'running', current_phase = 'synthesis', updated_at = ?3
                 WHERE id = ?1 AND (
                    (current_phase = 'awaiting-finalizer' AND finalizer_participant_id IS NULL)
                    OR current_phase = 'synthesis-needs-attention'
                 )",
                params![run_id, participant_id, now()],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err(
                "This workflow is not waiting for a finalizer, or one was already selected."
                    .to_string(),
            );
        }
        Ok(())
    }

    pub fn set_collaboration_writer(
        &self,
        run_id: &str,
        participant_id: &str,
    ) -> Result<(), String> {
        let connection = self.lock()?;
        let belongs: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM collaboration_participants WHERE id = ?1 AND workflow_run_id = ?2)",
                params![participant_id, run_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !belongs {
            return Err("Choose a writing participant from this collaboration.".to_string());
        }
        let waiting:bool=connection.query_row("SELECT EXISTS(SELECT 1 FROM collaboration_runs WHERE id=?1 AND (current_phase='awaiting-writer' AND writer_participant_id IS NULL))",[run_id],|r|r.get(0)).map_err(db_error)?;
        if !waiting {
            return Err(
                "This workflow is not waiting for selection, or one was already selected.".into(),
            );
        }
        quality::require_collaboration(&connection, run_id, false)?;
        let changed = connection
            .execute(
                "UPDATE collaboration_runs
                 SET writer_participant_id = ?2, state = 'running', current_phase = 'implementation', updated_at = ?3
                 WHERE id = ?1 AND current_phase = 'awaiting-writer' AND writer_participant_id IS NULL",
                params![run_id, participant_id, now()],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err(
                "This workflow is not waiting for a writer, or a writer was already selected."
                    .to_string(),
            );
        }
        Ok(())
    }

    pub fn update_collaboration_participant(
        &self,
        participant_id: &str,
        state: &str,
        session_id: Option<&str>,
        active_run_id: Option<&str>,
        completed_rounds: i64,
        error_summary: Option<&str>,
        terminal: bool,
    ) -> Result<(), String> {
        let timestamp = now();
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE collaboration_participants
                 SET state = ?2, session_id = COALESCE(?3, session_id), active_run_id = ?4,
                     completed_rounds = ?5, error_summary = ?6,
                     started_at = COALESCE(started_at, ?7),
                     completed_at = CASE WHEN ?8 THEN ?7 ELSE completed_at END
                 WHERE id = ?1",
                params![
                    participant_id,
                    state,
                    session_id,
                    active_run_id,
                    completed_rounds,
                    error_summary,
                    timestamp,
                    terminal,
                ],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The collaboration participant is no longer available.".to_string());
        }
        Ok(())
    }

    pub fn reset_collaboration_participant_for_retry(
        &self,
        run_id: &str,
        participant_id: &str,
    ) -> Result<(), String> {
        let timestamp = now();
        let connection = self.lock()?;
        let changed = connection
            .execute(
                "UPDATE collaboration_participants
                 SET state = 'queued', active_run_id = NULL, error_summary = NULL,
                     completed_at = NULL
                 WHERE id = ?1 AND workflow_run_id = ?2
                   AND state IN ('failed', 'interrupted', 'working', 'queued')",
                params![participant_id, run_id],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err(
                "Only a failed or interrupted collaboration participant can be retried."
                    .to_string(),
            );
        }
        connection
            .execute(
                "UPDATE collaboration_runs
                 SET state = 'running', current_phase = 'retrying-participant',
                     error_summary = NULL, updated_at = ?2, completed_at = NULL
                 WHERE id = ?1 AND state NOT IN ('completed', 'cancelled')",
                params![run_id, timestamp],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn create_workflow_artifact(
        &self,
        workflow_run_id: &str,
        participant_id: Option<&str>,
        artifact_kind: &str,
        round: i64,
        content: &str,
        source_run_id: Option<&str>,
    ) -> Result<WorkflowArtifact, String> {
        let artifact = WorkflowArtifact {
            id: Uuid::new_v4().to_string(),
            workflow_run_id: workflow_run_id.to_string(),
            participant_id: participant_id.map(str::to_string),
            artifact_kind: artifact_kind.to_string(),
            round,
            content: content.to_string(),
            content_sha256: format!("{:x}", Sha256::digest(content.as_bytes())),
            source_run_id: source_run_id.map(str::to_string),
            created_at: now(),
        };
        let connection = self.lock()?;
        connection
            .execute(
                "INSERT INTO workflow_artifacts(
                    id, workflow_run_id, participant_id, artifact_kind, round, content,
                    content_sha256, source_run_id, created_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    artifact.id,
                    artifact.workflow_run_id,
                    artifact.participant_id,
                    artifact.artifact_kind,
                    artifact.round,
                    artifact.content,
                    artifact.content_sha256,
                    artifact.source_run_id,
                    artifact.created_at,
                ],
            )
            .map_err(db_error)?;
        Ok(artifact)
    }

    pub fn mark_active_collaborations_paused(&self) -> Result<(), String> {
        let connection = self.lock()?;
        connection
            .execute(
                "UPDATE collaboration_runs
                 SET state = 'paused', updated_at = ?1,
                     error_summary = COALESCE(error_summary, 'Application exited while work was active.')
                 WHERE state = 'running'",
                [now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn mark_collaboration_runtime_shutdown_failed(
        &self,
        session_id: &str,
        error: &str,
    ) -> Result<(), String> {
        let timestamp = now();
        let run_id = {
            let mut connection = self.lock()?;
            let transaction = connection.transaction().map_err(db_error)?;
            let run_id = transaction
                .query_row(
                    "SELECT workflow_run_id FROM collaboration_participants
                     WHERE session_id = ?1 AND state IN ('queued', 'working', 'ready', 'interrupted')
                     LIMIT 1",
                    [session_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(db_error)?;
            if let Some(run_id) = run_id.as_deref() {
                transaction
                    .execute(
                        "UPDATE collaboration_participants
                         SET state = 'failed', active_run_id = NULL, error_summary = ?2,
                             completed_at = ?3
                         WHERE session_id = ?1 AND workflow_run_id = ?4",
                        params![session_id, error, timestamp, run_id],
                    )
                    .map_err(db_error)?;
                transaction
                    .execute(
                        "UPDATE collaboration_runs
                         SET state = 'needs-attention',
                             current_phase = CASE
                               WHEN current_phase LIKE '%needs-attention' THEN current_phase
                               ELSE current_phase || '-needs-attention'
                             END,
                             error_summary = ?2, updated_at = ?3
                         WHERE id = ?1 AND state NOT IN ('completed', 'cancelled')",
                        params![run_id, error, timestamp],
                    )
                    .map_err(db_error)?;
            }
            transaction.commit().map_err(db_error)?;
            run_id
        };
        if let Some(run_id) = run_id {
            self.record_collaboration_event(
                &run_id,
                "participant-failed",
                "shutdown",
                0,
                None,
                None,
                None,
                None,
                None,
                error,
            )?;
        }
        Ok(())
    }

    pub fn mark_run_failed(&self, run_id: &str, error: &str) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let timestamp = now();
        let changed = transaction
            .execute(
                "UPDATE task_runs SET state = 'failed', ended_at = ?2, error_summary = ?3
                 WHERE id = ?1 AND state = 'running'",
                params![run_id, timestamp, error],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Ok(());
        }
        sync_workflow_run_state(&transaction, run_id, "failed", &timestamp)?;
        invalidate_pending_approvals(
            &transaction,
            run_id,
            &timestamp,
            "The run failed before this approval was resolved.",
        )?;
        finalize_usage_record(&transaction, run_id, &timestamp)?;
        transaction.commit().map_err(db_error)
    }

    pub fn mark_run_cancelled(&self, run_id: &str, reason: &str) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let timestamp = now();
        let changed = transaction
            .execute(
                "UPDATE task_runs SET state = 'cancelled', ended_at = ?2, error_summary = ?3
                 WHERE id = ?1 AND state = 'running'",
                params![run_id, timestamp, reason],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Ok(());
        }
        transaction
            .execute(
                "UPDATE agent_sessions SET state = 'ready'
                 WHERE id = (SELECT session_id FROM task_runs WHERE id = ?1)",
                [run_id],
            )
            .map_err(db_error)?;
        sync_workflow_run_state(&transaction, run_id, "cancelled", &timestamp)?;
        invalidate_pending_approvals(
            &transaction,
            run_id,
            &timestamp,
            "The run was cancelled before this approval was resolved.",
        )?;
        finalize_usage_record(&transaction, run_id, &timestamp)?;
        transaction.commit().map_err(db_error)
    }

    pub fn mark_run_completed(&self, run_id: &str) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let timestamp = now();
        let changed = transaction
            .execute(
                "UPDATE task_runs SET state = 'completed', ended_at = ?2, error_summary = NULL
                 WHERE id = ?1 AND state = 'running'",
                params![run_id, timestamp],
            )
            .map_err(db_error)?;
        if changed == 0 {
            return Err("The run is no longer active.".to_string());
        }
        transaction
            .execute(
                "UPDATE agent_sessions SET state = 'ready'
                 WHERE id = (SELECT session_id FROM task_runs WHERE id = ?1)",
                [run_id],
            )
            .map_err(db_error)?;
        sync_workflow_run_state(&transaction, run_id, "completed", &timestamp)?;
        invalidate_pending_approvals(
            &transaction,
            run_id,
            &timestamp,
            "The run ended before this approval was resolved.",
        )?;
        finalize_usage_record(&transaction, run_id, &timestamp)?;
        transaction.commit().map_err(db_error)
    }

    pub fn recover_abandoned_runtimes(&self) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let timestamp = now();
        let reason = "Application restarted before the run completed.";
        let interrupted_run_ids = {
            let mut statement = transaction
                .prepare("SELECT id FROM task_runs WHERE state = 'running'")
                .map_err(db_error)?;
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        transaction
            .execute(
                "UPDATE task_runs
                 SET state = 'cancelled', ended_at = ?1, error_summary = ?2
                 WHERE state = 'running'",
                params![timestamp, reason],
            )
            .map_err(db_error)?;
        for run_id in &interrupted_run_ids {
            finalize_usage_record(&transaction, run_id, &timestamp)?;
            sync_workflow_run_state(&transaction, run_id, "cancelled", &timestamp)?;
            invalidate_pending_approvals(&transaction, run_id, &timestamp, reason)?;
        }
        let legacy_workflow_runs = {
            let mut statement = transaction
                .prepare(
                    "SELECT DISTINCT tr.id, tr.state
                     FROM task_runs tr
                     LEFT JOIN workflow_steps ws ON ws.run_id = tr.id
                     LEFT JOIN workflow_step_attempts wa ON wa.run_id = tr.id
                     WHERE tr.state != 'running'
                       AND (ws.state = ?1 OR wa.state = ?1)",
                )
                .map_err(db_error)?;
            statement
                .query_map([workflows::RUNNING], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        for (run_id, run_state) in legacy_workflow_runs {
            sync_workflow_run_state(&transaction, &run_id, &run_state, &timestamp)?;
        }
        transaction
            .execute(
                "UPDATE approvals
                 SET state = 'cancelled', resolved_at = ?1,
                     resolution_rule = 'run_terminal', resolution_reason = ?2
                 WHERE state = 'pending'
                   AND run_id IN (SELECT id FROM task_runs WHERE state != 'running')",
                params![timestamp, reason],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE conversation_compressions
                 SET state = 'failed', completed_at = ?1, error_summary = ?2
                 WHERE state IN ('requested', 'running')",
                params![timestamp, reason],
            )
            .map_err(db_error)?;
        transaction
            .execute(
                "UPDATE agent_sessions
                 SET state = 'ready', ended_at = COALESCE(ended_at, ?1)
                 WHERE ended_at IS NULL",
                [timestamp],
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)
    }

    pub fn repair_claude_telemetry(&self) -> Result<(), String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(db_error)?;
        let rows = {
            let mut statement = transaction
                .prepare(
                    "SELECT tr.id, tr.state, ae.payload
                     FROM task_runs tr
                     JOIN agent_sessions s ON s.id = tr.session_id
                     LEFT JOIN agent_events ae ON ae.run_id = tr.id
                     WHERE s.provider_id = 'anthropic'
                     ORDER BY tr.id, ae.sequence",
                )
                .map_err(db_error)?;
            statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                })
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        };
        let mut repaired: HashMap<
            String,
            (String, Option<String>, Option<telemetry::UsageSnapshot>),
        > = HashMap::new();
        for (run_id, state, payload) in rows {
            let entry = repaired.entry(run_id).or_insert((state, None, None));
            let Some(payload) = payload else { continue };
            let Ok(message) = serde_json::from_str::<Value>(&payload) else {
                continue;
            };
            if let Some(model) = telemetry::provider_model(&message) {
                entry.1 = Some(model.to_string());
            }
            if let Some(usage) = telemetry::usage_snapshot(&message) {
                entry.2 = Some(usage);
            }
        }
        let timestamp = now();
        for (run_id, (state, model, usage)) in repaired {
            if let Some(model) = model.as_deref() {
                transaction
                    .execute(
                        "UPDATE routing_decisions
                         SET model_id = ?2, model_display_name = ?2
                         WHERE run_id = ?1",
                        params![run_id, model],
                    )
                    .map_err(db_error)?;
            }
            if let Some(usage) = usage {
                let catalog_cost = model
                    .as_deref()
                    .map(|model| {
                        claude_platform_catalog_cost(
                            &transaction,
                            &run_id,
                            model,
                            usage.input_tokens.unwrap_or(0),
                            usage.cached_tokens.unwrap_or(0),
                            usage.cache_write_tokens.unwrap_or(0),
                            usage.output_tokens.unwrap_or(0),
                        )
                    })
                    .transpose()?
                    .flatten();
                transaction
                    .execute(
                        "UPDATE usage_records
                         SET input_tokens = ?2, output_tokens = ?3, cached_tokens = ?4,
                             cache_write_tokens = ?5, reasoning_output_tokens = ?6,
                             total_tokens = ?7, context_tokens = ?8, metadata = ?9,
                             accounting_scope = 'turn-last', accounting_version = '1',
                             calculated_cost_usd_micros = ?10,
                             routing_savings_usd_micros = NULL,
                             cache_savings_usd_micros = NULL,
                             cost_source = CASE WHEN ?10 IS NULL THEN 'unavailable'
                                                ELSE 'catalog-estimate' END,
                             rate_card_version = ?11,
                             finalization_state = CASE WHEN ?12 = 'running' THEN 'live'
                                                       WHEN ?10 IS NOT NULL THEN 'catalog-final'
                                                       ELSE 'unavailable' END,
                             updated_at = ?13
                         WHERE run_id = ?1",
                        params![
                            run_id,
                            usage.input_tokens,
                            usage.output_tokens,
                            usage.cached_tokens,
                            usage.cache_write_tokens,
                            usage.reasoning_output_tokens,
                            usage.total_tokens,
                            usage.context_tokens,
                            usage.metadata.to_string(),
                            catalog_cost.as_ref().map(|(cost, _)| *cost),
                            catalog_cost.as_ref().map(|(_, version)| version),
                            state,
                            timestamp
                        ],
                    )
                    .map_err(db_error)?;
            }
        }
        transaction.commit().map_err(db_error)
    }

    pub fn get_task_run(&self, run_id: &str) -> Result<TaskRun, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, session_id, prompt, attachments_json, run_purpose, state, started_at,
                        ended_at, error_summary, assembled_prompt, applied_skills_json,
                        skill_check_enabled, web_research_mode FROM task_runs WHERE id = ?1",
                [run_id],
                run_from_row,
            )
            .optional()
            .map_err(db_error)?
            .ok_or_else(|| "The run is no longer available.".to_string())
    }

    pub fn run_text(&self, run_id: &str, provider_id: &str) -> Result<String, String> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT payload FROM agent_events WHERE run_id = ?1 ORDER BY sequence")
            .map_err(db_error)?;
        let payloads = statement
            .query_map([run_id], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        let mut text = String::new();
        for payload in payloads {
            let Ok(value) = serde_json::from_str::<Value>(&payload) else {
                continue;
            };
            if provider_id == crate::providers::ANTHROPIC_PROVIDER_ID {
                if value.get("type").and_then(Value::as_str) == Some("assistant") {
                    if let Some(content) =
                        value.pointer("/message/content").and_then(Value::as_array)
                    {
                        for item in content {
                            if item.get("type").and_then(Value::as_str) == Some("text") {
                                if let Some(chunk) = item.get("text").and_then(Value::as_str) {
                                    text.push_str(chunk);
                                }
                            }
                        }
                    }
                }
            } else if provider_id == crate::providers::OPENAI_COMPATIBLE_PROVIDER_ID {
                if value.get("type").and_then(Value::as_str) == Some("openai_compatible_chunk")
                    && let Some(chunk) = value.get("delta").and_then(Value::as_str)
                {
                    text.push_str(chunk);
                }
            } else if value.get("method").and_then(Value::as_str) == Some("item/agentMessage/delta")
            {
                if let Some(chunk) = value.pointer("/params/delta").and_then(Value::as_str) {
                    text.push_str(chunk);
                }
            }
        }
        if text.trim().is_empty() {
            return Err("The provider completed without a usable text result.".to_string());
        }
        Ok(text)
    }

    fn selected_project_id(&self) -> Result<Option<String>, String> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT settings.value
                 FROM settings
                 JOIN projects ON projects.id = settings.value
                 WHERE settings.key = 'selected_project_id'
                   AND projects.detached_at IS NULL",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.connection
            .lock()
            .map_err(|_| "Local project history is temporarily unavailable.".to_string())
    }
}

struct ScheduleEvaluation {
    id: String,
    project_id: String,
    environment_id: String,
    trigger_kind: String,
    next_run_at: Option<String>,
    interval_minutes: Option<i64>,
    dependency_id: Option<String>,
    created_at: String,
}

fn workflow_template_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkflowTemplate> {
    let phases_json: String = row.get(8)?;
    Ok(WorkflowTemplate {
        id: row.get(0)?,
        project_id: row.get(1)?,
        slug: row.get(2)?,
        name: row.get(3)?,
        description: row.get(4)?,
        kind: row.get(5)?,
        state: row.get(6)?,
        revision: row.get(7)?,
        phases: serde_json::from_str::<Vec<WorkflowTemplatePhase>>(&phases_json)
            .unwrap_or_default(),
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

fn collaboration_run_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CollaborationRun> {
    Ok(CollaborationRun {
        id: row.get(0)?,
        project_id: row.get(1)?,
        environment_id: row.get(2)?,
        template_slug: row.get(3)?,
        template_revision: row.get(4)?,
        title: row.get(5)?,
        objective: row.get(6)?,
        parent_run_id: row.get(7)?,
        continuation_brief: row.get(8)?,
        state: row.get(9)?,
        current_phase: row.get(10)?,
        review_rounds: row.get(11)?,
        approval_policy: row.get(12)?,
        finalizer_participant_id: row.get(13)?,
        writer_participant_id: row.get(14)?,
        context_snapshot_json: row.get(15)?,
        input_snapshot_json: row.get(16)?,
        error_summary: row.get(17)?,
        created_at: row.get(18)?,
        updated_at: row.get(19)?,
        completed_at: row.get(20)?,
        portable_state: row.get(21)?,
        portable_relative_path: row.get(22)?,
        portable_content_sha256: row.get(23)?,
        portable_synced_at: row.get(24)?,
        portable_error: row.get(25)?,
        participants: Vec::new(),
        artifacts: Vec::new(),
        timeline: Vec::new(),
    })
}

fn collaboration_participant_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<CollaborationParticipant> {
    let execution_target_json: String = row.get(7)?;
    Ok(CollaborationParticipant {
        id: row.get(0)?,
        workflow_run_id: row.get(1)?,
        position: row.get(2)?,
        agent_profile_id: row.get(3)?,
        agent_name: row.get(4)?,
        agent_role: row.get(5)?,
        agent_revision: row.get(6)?,
        execution_target: serde_json::from_str(&execution_target_json).unwrap_or_default(),
        effective_sandbox_mode: row.get(8)?,
        state: row.get(9)?,
        session_id: row.get(10)?,
        active_run_id: row.get(11)?,
        completed_rounds: row.get(12)?,
        error_summary: row.get(13)?,
        started_at: row.get(14)?,
        completed_at: row.get(15)?,
    })
}

fn workflow_artifact_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkflowArtifact> {
    Ok(WorkflowArtifact {
        id: row.get(0)?,
        workflow_run_id: row.get(1)?,
        participant_id: row.get(2)?,
        artifact_kind: row.get(3)?,
        round: row.get(4)?,
        content: row.get(5)?,
        content_sha256: row.get(6)?,
        source_run_id: row.get(7)?,
        created_at: row.get(8)?,
    })
}

fn collaboration_timeline_event_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<CollaborationTimelineEvent> {
    Ok(CollaborationTimelineEvent {
        id: row.get(0)?,
        workflow_run_id: row.get(1)?,
        sequence: row.get(2)?,
        event_type: row.get(3)?,
        phase: row.get(4)?,
        round: row.get(5)?,
        participant_id: row.get(6)?,
        source_participant_id: row.get(7)?,
        target_participant_id: row.get(8)?,
        artifact_id: row.get(9)?,
        source_run_id: row.get(10)?,
        summary: row.get(11)?,
        created_at: row.get(12)?,
    })
}

#[allow(clippy::too_many_arguments)]
fn insert_collaboration_event(
    transaction: &rusqlite::Transaction<'_>,
    workflow_run_id: &str,
    event_type: &str,
    phase: &str,
    round: i64,
    participant_id: Option<&str>,
    source_participant_id: Option<&str>,
    target_participant_id: Option<&str>,
    artifact_id: Option<&str>,
    source_run_id: Option<&str>,
    summary: &str,
    created_at: &str,
) -> Result<CollaborationTimelineEvent, String> {
    let sequence = transaction
        .query_row(
            "SELECT COALESCE(MAX(sequence), 0) + 1 FROM collaboration_events WHERE workflow_run_id = ?1",
            [workflow_run_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(db_error)?;
    let event = CollaborationTimelineEvent {
        id: Uuid::new_v4().to_string(),
        workflow_run_id: workflow_run_id.to_string(),
        sequence,
        event_type: event_type.to_string(),
        phase: phase.to_string(),
        round,
        participant_id: participant_id.map(str::to_string),
        source_participant_id: source_participant_id.map(str::to_string),
        target_participant_id: target_participant_id.map(str::to_string),
        artifact_id: artifact_id.map(str::to_string),
        source_run_id: source_run_id.map(str::to_string),
        summary: summary.to_string(),
        created_at: created_at.to_string(),
    };
    transaction
        .execute(
            "INSERT INTO collaboration_events(
                id, workflow_run_id, sequence, event_type, phase, round, participant_id,
                source_participant_id, target_participant_id, artifact_id, source_run_id,
                summary, created_at
             ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                event.id,
                event.workflow_run_id,
                event.sequence,
                event.event_type,
                event.phase,
                event.round,
                event.participant_id,
                event.source_participant_id,
                event.target_participant_id,
                event.artifact_id,
                event.source_run_id,
                event.summary,
                event.created_at,
            ],
        )
        .map_err(db_error)?;
    Ok(event)
}

fn reconstruct_collaboration_timeline(run: &CollaborationRun) -> Vec<CollaborationTimelineEvent> {
    let mut events = Vec::new();
    let mut sequence = 0_i64;
    let mut push = |event_type: &str,
                    phase: &str,
                    round: i64,
                    participant_id: Option<String>,
                    source_participant_id: Option<String>,
                    target_participant_id: Option<String>,
                    artifact_id: Option<String>,
                    source_run_id: Option<String>,
                    summary: String,
                    created_at: String| {
        sequence += 1;
        events.push(CollaborationTimelineEvent {
            id: format!("legacy:{}:{sequence}", run.id),
            workflow_run_id: run.id.clone(),
            sequence,
            event_type: event_type.to_string(),
            phase: phase.to_string(),
            round,
            participant_id,
            source_participant_id,
            target_participant_id,
            artifact_id,
            source_run_id,
            summary,
            created_at,
        });
    };
    push(
        "history-reconstructed",
        "historical",
        0,
        None,
        None,
        None,
        None,
        None,
        "Historical collaboration view reconstructed from saved artifacts and participant states."
            .to_string(),
        run.created_at.clone(),
    );
    for artifact in &run.artifacts {
        let participant = artifact.participant_id.as_deref().and_then(|id| {
            run.participants
                .iter()
                .find(|participant| participant.id == id)
        });
        let participant_name = participant
            .map(collaboration_participant_label)
            .unwrap_or_else(|| "Workflow".to_string());
        let phase = match artifact.artifact_kind.as_str() {
            "initial" => "independent",
            "revision" => "peer-review",
            "final-synthesis" => "synthesis",
            other => other,
        };
        if artifact.artifact_kind == "revision" {
            for source in run
                .participants
                .iter()
                .filter(|source| artifact.participant_id.as_deref() != Some(source.id.as_str()))
            {
                push(
                    "handoff-delivered",
                    phase,
                    artifact.round,
                    artifact.participant_id.clone(),
                    Some(source.id.clone()),
                    artifact.participant_id.clone(),
                    None,
                    None,
                    format!(
                        "{} preceding result was delivered to {participant_name} for peer round {}.",
                        collaboration_participant_label(source),
                        artifact.round
                    ),
                    artifact.created_at.clone(),
                );
            }
        }
        push(
            "artifact-saved",
            phase,
            artifact.round,
            artifact.participant_id.clone(),
            None,
            None,
            Some(artifact.id.clone()),
            artifact.source_run_id.clone(),
            format!(
                "{participant_name} saved {}{}.",
                artifact.artifact_kind.replace('-', " "),
                if artifact.round > 0 {
                    format!(" for round {}", artifact.round)
                } else {
                    String::new()
                }
            ),
            artifact.created_at.clone(),
        );
    }
    for participant in run
        .participants
        .iter()
        .filter(|participant| participant.state == "failed")
    {
        push(
            "participant-failed",
            &run.current_phase,
            participant.completed_rounds,
            Some(participant.id.clone()),
            None,
            None,
            None,
            participant.active_run_id.clone(),
            format!(
                "{} failed: {}",
                collaboration_participant_label(participant),
                participant
                    .error_summary
                    .as_deref()
                    .unwrap_or("No error details were saved.")
            ),
            participant
                .completed_at
                .clone()
                .unwrap_or_else(|| run.updated_at.clone()),
        );
    }
    push(
        if run.state == "completed" {
            "run-completed"
        } else if run.state == "failed" {
            "run-failed"
        } else {
            "run-status"
        },
        &run.current_phase,
        run.review_rounds,
        None,
        None,
        None,
        None,
        None,
        format!("Historical run status: {}.", run.state.replace('-', " ")),
        run.updated_at.clone(),
    );
    events
}

fn collaboration_participant_label(participant: &CollaborationParticipant) -> String {
    let provider = match participant.execution_target.provider_id.as_str() {
        providers::CODEX_PROVIDER_ID => "Codex",
        providers::ANTHROPIC_PROVIDER_ID => "Claude",
        other => other,
    };
    format!("{provider} ({})", participant.agent_name)
}

const SCHEDULED_RUN_UNAVAILABLE: &str = "The selected queue item is no longer available.";
const ACTIVE_DELIVERY_WORKFLOW: &str = "Finish or end the active workflow before creating another.";

fn insert_delivery_workflow(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    environment_id: &str,
    objective: &str,
    retry_limit: i64,
    timestamp: &str,
) -> Result<String, String> {
    let active_exists: bool = transaction
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM delivery_workflows
                WHERE project_id = ?1 AND state = ?2
             )",
            params![project_id, workflows::ACTIVE],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if active_exists {
        return Err(ACTIVE_DELIVERY_WORKFLOW.into());
    }
    let workflow_id = Uuid::new_v4().to_string();
    transaction
        .execute(
            "INSERT INTO delivery_workflows(
                id, project_id, environment_id, name, objective, state, retry_limit, created_at, updated_at
             ) VALUES(?1, ?2, ?3, 'Delivery workflow', ?4, ?5, ?6, ?7, ?7)",
            params![
                workflow_id,
                project_id,
                environment_id,
                objective,
                workflows::ACTIVE,
                retry_limit,
                timestamp
            ],
        )
        .map_err(db_error)?;
    for (position, stage) in workflows::delivery_stages().iter().enumerate() {
        let state = if position == 0 {
            workflows::READY
        } else {
            workflows::BLOCKED
        };
        transaction
            .execute(
                "INSERT INTO workflow_steps(
                    id, workflow_id, position, role, name, instructions, state
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    Uuid::new_v4().to_string(),
                    workflow_id,
                    position as i64,
                    stage.role,
                    stage.name,
                    stage.instructions,
                    state
                ],
            )
            .map_err(db_error)?;
    }
    Ok(workflow_id)
}

fn load_scheduled_workflow(
    connection: &Connection,
    schedule_id: &str,
) -> Result<ScheduledWorkflow, String> {
    let mut schedule = connection
        .query_row(
            "SELECT id, project_id, environment_id, name, objective, retry_limit, approval_policy, trigger_kind, scheduled_at,
                    interval_minutes, depends_on_schedule_id, state, next_run_at,
                    last_evaluated_at, last_trigger_ref, last_condition_met, last_error,
                    created_at, updated_at
             FROM scheduled_workflows WHERE id = ?1",
            [schedule_id],
            scheduled_workflow_from_row,
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "The selected schedule is no longer available.".to_string())?;
    schedule.dependency_satisfied = schedule_dependency_satisfied_connection(
        connection,
        schedule.depends_on_schedule_id.as_deref(),
    )?;
    let mut statement = connection
        .prepare(
            "SELECT id, schedule_id, project_id, environment_id, state, trigger_kind, trigger_ref, queued_at,
                    dispatched_at, workflow_id, completed_at, status_note
             FROM scheduled_workflow_runs
             WHERE schedule_id = ?1
             ORDER BY queued_at DESC",
        )
        .map_err(db_error)?;
    schedule.runs = statement
        .query_map([schedule_id], scheduled_workflow_run_from_row)
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(schedule)
}

fn load_scheduled_workflow_run(
    connection: &Connection,
    scheduled_run_id: &str,
) -> Result<ScheduledWorkflowRun, String> {
    connection
        .query_row(
            "SELECT id, schedule_id, project_id, environment_id, state, trigger_kind, trigger_ref, queued_at,
                    dispatched_at, workflow_id, completed_at, status_note
             FROM scheduled_workflow_runs WHERE id = ?1",
            [scheduled_run_id],
            scheduled_workflow_run_from_row,
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "The selected queue item is no longer available.".to_string())
}

fn scheduled_workflow_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScheduledWorkflow> {
    Ok(ScheduledWorkflow {
        id: row.get(0)?,
        project_id: row.get(1)?,
        environment_id: row.get(2)?,
        name: row.get(3)?,
        objective: row.get(4)?,
        retry_limit: row.get(5)?,
        approval_policy: row.get(6)?,
        trigger_kind: row.get(7)?,
        scheduled_at: row.get(8)?,
        interval_minutes: row.get(9)?,
        depends_on_schedule_id: row.get(10)?,
        dependency_satisfied: true,
        state: row.get(11)?,
        next_run_at: row.get(12)?,
        last_evaluated_at: row.get(13)?,
        last_trigger_ref: row.get(14)?,
        last_condition_met: row.get(15)?,
        last_error: row.get(16)?,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
        runs: Vec::new(),
    })
}

fn scheduled_workflow_run_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<ScheduledWorkflowRun> {
    Ok(ScheduledWorkflowRun {
        id: row.get(0)?,
        schedule_id: row.get(1)?,
        project_id: row.get(2)?,
        environment_id: row.get(3)?,
        state: row.get(4)?,
        trigger_kind: row.get(5)?,
        trigger_ref: row.get(6)?,
        queued_at: row.get(7)?,
        dispatched_at: row.get(8)?,
        workflow_id: row.get(9)?,
        completed_at: row.get(10)?,
        status_note: row.get(11)?,
    })
}

fn schedule_dependency_satisfied(
    transaction: &rusqlite::Transaction<'_>,
    dependency_id: Option<&str>,
) -> Result<bool, String> {
    schedule_dependency_satisfied_connection(transaction, dependency_id)
}
fn schedule_dependency_satisfied_connection(
    connection: &Connection,
    dependency_id: Option<&str>,
) -> Result<bool, String> {
    let Some(id) = dependency_id else {
        return Ok(true);
    };
    let latest:Option<(String,Option<String>)>=connection.query_row("SELECT state,workflow_id FROM scheduled_workflow_runs WHERE schedule_id=?1 ORDER BY queued_at DESC,rowid DESC LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
    let Some((state, Some(workflow))) = latest else {
        return Ok(false);
    };
    if state != scheduler::RUN_COMPLETED {
        return Ok(false);
    };
    let run: Option<String> = connection
        .query_row(
            "SELECT run_id FROM workflow_steps WHERE workflow_id=?1 ORDER BY position DESC LIMIT 1",
            [workflow],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .flatten();
    Ok(run.is_some_and(|id| quality::require_run(connection, &id, true).is_ok()))
}

fn enqueue_scheduled_run(
    transaction: &rusqlite::Transaction<'_>,
    schedule_id: &str,
    project_id: &str,
    trigger_kind: &str,
    trigger_ref: &str,
    timestamp: &str,
) -> Result<bool, String> {
    let changed = transaction
        .execute(
            "INSERT OR IGNORE INTO scheduled_workflow_runs(
                id, schedule_id, project_id, environment_id, state, trigger_kind, trigger_ref, queued_at
             ) SELECT ?1, id, project_id, environment_id, ?4, ?5, ?6, ?7
               FROM scheduled_workflows WHERE id = ?2 AND project_id = ?3",
            params![
                Uuid::new_v4().to_string(),
                schedule_id,
                project_id,
                scheduler::PENDING,
                trigger_kind,
                trigger_ref,
                timestamp
            ],
        )
        .map_err(db_error)?;
    Ok(changed > 0)
}

fn sync_scheduled_run_states(transaction: &rusqlite::Transaction<'_>) -> Result<bool, String> {
    let timestamp = now();
    let completed = transaction
        .execute(
            "UPDATE scheduled_workflow_runs
             SET state = ?1, completed_at = COALESCE(
                    (SELECT completed_at FROM delivery_workflows
                     WHERE id = scheduled_workflow_runs.workflow_id), ?2
                 ), status_note = 'Workflow completed'
             WHERE state = ?3 AND EXISTS(
                SELECT 1 FROM delivery_workflows dw
                WHERE dw.id = scheduled_workflow_runs.workflow_id AND dw.state = ?4
             )",
            params![
                scheduler::RUN_COMPLETED,
                timestamp,
                scheduler::DISPATCHED,
                workflows::COMPLETED
            ],
        )
        .map_err(db_error)?;
    let ended = transaction
        .execute(
            "UPDATE scheduled_workflow_runs
             SET state = ?1, completed_at = COALESCE(
                    (SELECT completed_at FROM delivery_workflows
                     WHERE id = scheduled_workflow_runs.workflow_id), ?2
                ), status_note = 'Workflow cancelled'
             WHERE state = ?3 AND EXISTS(
                SELECT 1 FROM delivery_workflows dw
                WHERE dw.id = scheduled_workflow_runs.workflow_id AND dw.state = ?4
             )",
            params![
                scheduler::ENDED,
                timestamp,
                scheduler::DISPATCHED,
                workflows::ENDED
            ],
        )
        .map_err(db_error)?;
    Ok(completed + ended > 0)
}

fn load_delivery_workflow(
    connection: &Connection,
    workflow_id: &str,
) -> Result<DeliveryWorkflow, String> {
    let mut workflow = connection
        .query_row(
            "SELECT id, project_id, environment_id, name, objective, state, retry_limit, created_at,
                    updated_at, completed_at
             FROM delivery_workflows WHERE id = ?1",
            [workflow_id],
            delivery_workflow_from_row,
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "The selected workflow is no longer available.".to_string())?;
    let mut statement = connection
        .prepare(
            "SELECT id, workflow_id, position, role, name, instructions, state, session_id,
                    run_id, retry_count, auto_continue, handoff_note, started_at, completed_at
             FROM workflow_steps
             WHERE workflow_id = ?1
             ORDER BY position",
        )
        .map_err(db_error)?;
    let mut steps = statement
        .query_map([workflow_id], workflow_step_from_row)
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    drop(statement);
    for step in &mut steps {
        let mut statement = connection
            .prepare(
                "SELECT id, step_id, attempt, session_id, run_id, state, started_at, ended_at
                 FROM workflow_step_attempts
                 WHERE step_id = ?1
                 ORDER BY attempt",
            )
            .map_err(db_error)?;
        step.attempts = statement
            .query_map([&step.id], workflow_attempt_from_row)
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }
    workflow.steps = steps;
    Ok(workflow)
}

fn delivery_workflow_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DeliveryWorkflow> {
    Ok(DeliveryWorkflow {
        id: row.get(0)?,
        project_id: row.get(1)?,
        environment_id: row.get(2)?,
        name: row.get(3)?,
        objective: row.get(4)?,
        state: row.get(5)?,
        retry_limit: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        completed_at: row.get(9)?,
        steps: Vec::new(),
    })
}

fn workflow_step_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkflowStep> {
    Ok(WorkflowStep {
        id: row.get(0)?,
        workflow_id: row.get(1)?,
        position: row.get(2)?,
        role: row.get(3)?,
        name: row.get(4)?,
        instructions: row.get(5)?,
        state: row.get(6)?,
        session_id: row.get(7)?,
        run_id: row.get(8)?,
        retry_count: row.get(9)?,
        auto_continue: row.get(10)?,
        handoff_note: row.get(11)?,
        started_at: row.get(12)?,
        completed_at: row.get(13)?,
        attempts: Vec::new(),
    })
}

fn workflow_attempt_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkflowStepAttempt> {
    Ok(WorkflowStepAttempt {
        id: row.get(0)?,
        step_id: row.get(1)?,
        attempt: row.get(2)?,
        session_id: row.get(3)?,
        run_id: row.get(4)?,
        state: row.get(5)?,
        started_at: row.get(6)?,
        ended_at: row.get(7)?,
    })
}

fn workflow_stage_state_for_run(run_state: &str) -> &'static str {
    match run_state {
        "running" => workflows::RUNNING,
        "completed" => workflows::AWAITING_CHECKPOINT,
        _ => workflows::FAILED,
    }
}

fn sync_workflow_run_state(
    transaction: &rusqlite::Transaction<'_>,
    run_id: &str,
    run_state: &str,
    timestamp: &str,
) -> Result<(), String> {
    let stage_state = workflow_stage_state_for_run(run_state);
    transaction
        .execute(
            "UPDATE workflow_steps SET state = ?2
             WHERE run_id = ?1 AND state = ?3",
            params![run_id, stage_state, workflows::RUNNING],
        )
        .map_err(db_error)?;
    transaction
        .execute(
            "UPDATE workflow_step_attempts SET state = ?2, ended_at = ?3
             WHERE run_id = ?1 AND state = ?4",
            params![run_id, stage_state, timestamp, workflows::RUNNING],
        )
        .map_err(db_error)?;
    transaction
        .execute(
            "UPDATE delivery_workflows SET updated_at = ?2
             WHERE id = (
                SELECT workflow_id FROM workflow_steps WHERE run_id = ?1
             )",
            params![run_id, timestamp],
        )
        .map_err(db_error)?;
    Ok(())
}

fn invalidate_pending_approvals(
    transaction: &rusqlite::Transaction<'_>,
    run_id: &str,
    timestamp: &str,
    reason: &str,
) -> Result<(), String> {
    transaction
        .execute(
            "UPDATE approvals
             SET state = 'cancelled', resolved_at = ?2,
                 resolution_rule = 'run_terminal', resolution_reason = ?3
             WHERE run_id = ?1 AND state = 'pending'",
            params![run_id, timestamp, reason],
        )
        .map_err(db_error)?;
    Ok(())
}

fn finalize_usage_record(
    transaction: &rusqlite::Transaction<'_>,
    run_id: &str,
    timestamp: &str,
) -> Result<(), String> {
    transaction
        .execute(
            "UPDATE usage_records
             SET finalization_state = CASE
                    WHEN provider_cost_usd_micros IS NOT NULL THEN 'provider-final'
                    WHEN calculated_cost_usd_micros IS NOT NULL THEN 'catalog-final'
                    ELSE 'unavailable'
                 END,
                 cost_source = CASE
                    WHEN provider_cost_usd_micros IS NOT NULL THEN 'provider-estimate'
                    WHEN calculated_cost_usd_micros IS NOT NULL THEN 'catalog-estimate'
                    ELSE 'unavailable'
                 END,
                 updated_at = ?2
             WHERE run_id = ?1",
            params![run_id, timestamp],
        )
        .map_err(db_error)?;
    Ok(())
}

fn claude_platform_catalog_cost(
    connection: &Connection,
    run_id: &str,
    model: &str,
    input_tokens: i64,
    cached_tokens: i64,
    cache_write_tokens: i64,
    output_tokens: i64,
) -> Result<Option<(i64, String)>, String> {
    if !model.to_ascii_lowercase().contains("sonnet-5") {
        return Ok(None);
    }
    let target_and_time = connection
        .query_row(
            "SELECT s.execution_target_json, tr.started_at
             FROM task_runs tr
             JOIN agent_sessions s ON s.id = tr.session_id
             WHERE tr.id = ?1",
            [run_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(db_error)?;
    let Some((target_json, started_at)) = target_and_time else {
        return Ok(None);
    };
    let Ok(target) = serde_json::from_str::<AgentExecutionTarget>(&target_json) else {
        return Ok(None);
    };
    if target.connection_id != providers::ANTHROPIC_PLATFORM_CONNECTION_ID {
        return Ok(None);
    }
    let input = input_tokens.max(0);
    let cached = cached_tokens.max(0);
    let cache_write = cache_write_tokens.max(0);
    let base_input = input.saturating_sub(cached).saturating_sub(cache_write);
    let output = output_tokens.max(0);
    let after_change = started_at.as_str() >= "2026-09-01";
    let (cost, version) = if after_change {
        (
            base_input
                .saturating_mul(3)
                .saturating_add(cached.saturating_mul(3).saturating_add(5) / 10)
                .saturating_add(cache_write.saturating_mul(15).saturating_add(2) / 4)
                .saturating_add(output.saturating_mul(15)),
            "anthropic-sonnet-5-2026-09-01",
        )
    } else {
        (
            base_input
                .saturating_mul(2)
                .saturating_add(cached.saturating_add(2) / 5)
                .saturating_add(cache_write.saturating_mul(5).saturating_add(1) / 2)
                .saturating_add(output.saturating_mul(10)),
            "anthropic-sonnet-5-2026-08-31",
        )
    };
    Ok(Some((cost, version.to_string())))
}

fn project_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        workspace_path: row.get(2)?,
        workspace_kind: row.get(3)?,
        branch: row.get(4)?,
        is_dirty: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        default_provider_id: row.get(8)?,
        setup_state: row.get(9)?,
        primary_agent_group_id: row.get(10)?,
        applied_agent_group_revision: row.get(11)?,
        applied_agent_group_snapshot: row.get(12)?,
        skill_scope_mode: row.get(13)?,
    })
}

fn validate_project_recommendation_preferences(
    preferences: &ProjectRecommendationPreferences,
) -> Result<(), String> {
    if preferences.schema_version != 1 {
        return Err("Use recommendation preference schema version 1.".to_string());
    }
    if preferences.purpose.chars().count() > 500 {
        return Err("Keep the project purpose under 500 characters.".to_string());
    }
    if preferences.activity.chars().count() > 80 || preferences.domain.chars().count() > 80 {
        return Err("Keep the project activity and domain under 80 characters each.".to_string());
    }
    for (label, values) in [
        ("required capabilities", &preferences.required_capabilities),
        ("requested outputs", &preferences.requested_outputs),
        ("excluded capabilities", &preferences.excluded_capabilities),
    ] {
        if values.len() > 24 || values.iter().any(|value| value.chars().count() > 80) {
            return Err(format!(
                "Keep {label} to 24 entries of at most 80 characters each."
            ));
        }
    }
    Ok(())
}

fn project_decision_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectDecision> {
    Ok(ProjectDecision {
        id: row.get(0)?,
        project_id: row.get(1)?,
        category: row.get(2)?,
        summary: row.get(3)?,
        state: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn agent_profile_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AgentProfile> {
    let target_json: String = row.get(16)?;
    Ok(AgentProfile {
        id: row.get(0)?,
        project_id: row.get(1)?,
        role: row.get(2)?,
        kind: row.get(3)?,
        state: row.get(4)?,
        base_role: row.get(5)?,
        name: row.get(6)?,
        description: row.get(7)?,
        base_instructions: row.get(8)?,
        additional_instructions: row.get(9)?,
        instructions: row.get(10)?,
        sandbox_mode: row.get(11)?,
        context_file_limit: row.get(12)?,
        context_token_budget: row.get(13)?,
        run_seconds: row.get(14)?,
        tool_call_limit: row.get(15)?,
        default_execution_target: serde_json::from_str(&target_json).unwrap_or_default(),
        is_default: row.get(17)?,
        revision: row.get(18)?,
        created_at: row.get(19)?,
        updated_at: row.get(20)?,
    })
}

fn ensure_no_active_decision_duplicate(
    connection: &Connection,
    project_id: &str,
    category: &str,
    summary: &str,
    excluded_id: Option<&str>,
) -> Result<(), String> {
    let duplicate: bool = connection
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM project_decisions
                WHERE project_id = ?1 AND category = ?2 AND summary = ?3
                  AND state = 'active' AND (?4 IS NULL OR id != ?4)
             )",
            params![project_id, category, summary, excluded_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if duplicate {
        return Err("That project decision is already active.".to_string());
    }
    Ok(())
}

fn ensure_unique_active_profile_name(
    connection: &Connection,
    project_id: &str,
    name: &str,
    excluded_id: Option<&str>,
) -> Result<(), String> {
    let duplicate: bool = connection
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM agent_profiles
                WHERE project_id = ?1 AND state = 'active'
                  AND lower(name) = lower(?2) AND (?3 IS NULL OR id != ?3)
             )",
            params![project_id, name.trim(), excluded_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if duplicate {
        return Err("Active profile names must be unique in this project.".to_string());
    }
    Ok(())
}

fn ensure_unique_active_library_profile_name(
    connection: &Connection,
    name: &str,
    excluded_id: Option<&str>,
) -> Result<(), String> {
    let duplicate: bool = connection
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM agent_profile_library
                WHERE state = 'active' AND lower(name) = lower(?1)
                  AND (?2 IS NULL OR id != ?2)
             )",
            params![name.trim(), excluded_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if duplicate {
        return Err("Active agent names must be unique in the CNERD library.".to_string());
    }
    Ok(())
}

fn session_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AgentSession> {
    let execution_target_json: String = row.get(5)?;
    let available_skills_json: String = row.get(12)?;
    let routing_lock_json: Option<String> = row.get(13)?;
    Ok(AgentSession {
        id: row.get(0)?,
        project_id: row.get(1)?,
        provider_id: row.get(2)?,
        provider_session_ref: row.get(3)?,
        agent_profile_id: row.get(4)?,
        execution_target: serde_json::from_str(&execution_target_json).unwrap_or_default(),
        workflow_run_id: row.get(6)?,
        workflow_participant_id: row.get(7)?,
        agent_profile_name: row.get(8)?,
        agent_profile_role: row.get(9)?,
        agent_profile_description: row.get(10)?,
        agent_profile_instructions: row.get(11)?,
        available_skills: serde_json::from_str(&available_skills_json).unwrap_or_default(),
        routing_lock: routing_lock_json.and_then(|value| serde_json::from_str(&value).ok()),
        sandbox_mode: row.get(14)?,
        context_file_limit: row.get(15)?,
        context_token_budget: row.get(16)?,
        run_seconds: row.get(17)?,
        tool_call_limit: row.get(18)?,
        state: row.get(19)?,
        started_at: row.get(20)?,
        last_activity_at: row.get(29)?,
        ended_at: row.get(21)?,
        archived_at: row.get(22)?,
        environment_id: row.get(23)?,
        requested_sandbox_mode: SandboxLevel::from_storage(&row.get::<_, String>(24)?)
            .unwrap_or(SandboxLevel::WorkspaceWrite),
        machine_permission_ceiling: SandboxLevel::from_storage(&row.get::<_, String>(25)?)
            .unwrap_or(SandboxLevel::WorkspaceWrite),
        approval_mode: match row.get::<_, String>(26)?.as_str() {
            "auto_safe" | "yolo" => ApprovalMode::AutoSafe,
            _ => ApprovalMode::Manual,
        },
        escalation_policy: match row.get::<_, String>(27)?.as_str() {
            "deny" => EscalationPolicy::Deny,
            _ => EscalationPolicy::Ask,
        },
        permission_clamp_reason: row.get(28)?,
    })
}

fn environment_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Environment> {
    let kind: String = row.get(3)?;
    let state: String = row.get(7)?;
    Ok(Environment {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        kind: match kind.as_str() {
            "managed_worktree" => EnvironmentKind::ManagedWorktree,
            _ => EnvironmentKind::Primary,
        },
        workspace_path: row.get(4)?,
        base_commit: row.get(5)?,
        branch: row.get(6)?,
        state: match state.as_str() {
            "creating" => EnvironmentState::Creating,
            "ready" => EnvironmentState::Ready,
            "archived" => EnvironmentState::Archived,
            "missing" => EnvironmentState::Missing,
            "locked" => EnvironmentState::Locked,
            "removed" => EnvironmentState::Removed,
            _ => EnvironmentState::Error,
        },
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        archived_at: row.get(10)?,
        removed_at: row.get(11)?,
        last_error: row.get(12)?,
    })
}

fn environment_kind_text(kind: EnvironmentKind) -> &'static str {
    match kind {
        EnvironmentKind::Primary => "primary",
        EnvironmentKind::ManagedWorktree => "managed_worktree",
    }
}

fn environment_state_text(state: EnvironmentState) -> &'static str {
    match state {
        EnvironmentState::Creating => "creating",
        EnvironmentState::Ready => "ready",
        EnvironmentState::Archived => "archived",
        EnvironmentState::Missing => "missing",
        EnvironmentState::Locked => "locked",
        EnvironmentState::Error => "error",
        EnvironmentState::Removed => "removed",
    }
}

fn approval_mode_text(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Manual => "manual",
        ApprovalMode::AutoSafe => "auto_safe",
    }
}

fn escalation_policy_text(policy: EscalationPolicy) -> &'static str {
    match policy {
        EscalationPolicy::Ask => "ask",
        EscalationPolicy::Deny => "deny",
    }
}

fn approval_resolution_source_text(source: ApprovalResolutionSource) -> &'static str {
    match source {
        ApprovalResolutionSource::ManualUi => "manual_ui",
        ApprovalResolutionSource::ManualCli => "manual_cli",
        ApprovalResolutionSource::AutoSafe => "auto_safe",
    }
}

fn ensure_session_is_not_running(connection: &Connection, session_id: &str) -> Result<(), String> {
    let session_exists: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM agent_sessions WHERE id = ?1)",
            [session_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if !session_exists {
        return Err("The selected session is no longer available.".to_string());
    }
    let running: bool = connection
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM task_runs WHERE session_id = ?1 AND state = 'running'
             )",
            [session_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if running {
        return Err("Finish or cancel the running task before changing this session.".to_string());
    }
    Ok(())
}

fn compression_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConversationCompression> {
    Ok(ConversationCompression {
        id: row.get(0)?,
        session_id: row.get(1)?,
        trigger: row.get(2)?,
        state: row.get(3)?,
        provider_item_ref: row.get(4)?,
        requested_at: row.get(5)?,
        started_at: row.get(6)?,
        completed_at: row.get(7)?,
        error_summary: row.get(8)?,
    })
}

fn run_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskRun> {
    let attachments_json: String = row.get(3)?;
    let attachments = serde_json::from_str(&attachments_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(TaskRun {
        id: row.get(0)?,
        session_id: row.get(1)?,
        prompt: row.get(2)?,
        assembled_prompt: row.get(9)?,
        applied_skills: row
            .get::<_, Option<String>>(10)?
            .and_then(|value| serde_json::from_str(&value).ok())
            .unwrap_or_default(),
        skill_check_enabled: row.get::<_, Option<bool>>(11)?.unwrap_or(true),
        web_research_mode: match row
            .get::<_, Option<String>>(12)?
            .as_deref()
            .unwrap_or("disabled")
        {
            "live" => WebResearchMode::Live,
            _ => WebResearchMode::Disabled,
        },
        attachments,
        run_purpose: row.get(4)?,
        state: row.get(5)?,
        started_at: row.get(6)?,
        ended_at: row.get(7)?,
        error_summary: row.get(8)?,
    })
}

fn ask_codex_history_summary_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<AskCodexHistorySummary> {
    Ok(AskCodexHistorySummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        project_name: row.get(2)?,
        target_kind: row.get(3)?,
        target_id: row.get(4)?,
        target_name: row.get(5)?,
        target_path: row.get(6)?,
        question: row.get(7)?,
        state: row.get(8)?,
        has_proposal: row.get(9)?,
        session_id: row.get(10)?,
        run_id: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn ask_codex_history_entry_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<AskCodexHistoryEntry> {
    let proposed_instructions: Option<String> = row.get(14)?;
    Ok(AskCodexHistoryEntry {
        id: row.get(0)?,
        project_id: row.get(1)?,
        project_name: row.get(2)?,
        target_kind: row.get(3)?,
        target_id: row.get(4)?,
        target_name: row.get(5)?,
        target_path: row.get(6)?,
        question: row.get(7)?,
        base_name: row.get(8)?,
        base_description: row.get(9)?,
        base_instructions: row.get(10)?,
        draft_fingerprint: row.get(11)?,
        proposed_name: row.get(12)?,
        proposed_description: row.get(13)?,
        proposed_instructions: proposed_instructions.clone(),
        rationale: row.get(15)?,
        session_id: row.get(16)?,
        run_id: row.get(17)?,
        proposal_id: row.get(18)?,
        state: row.get(19)?,
        error_summary: row.get(20)?,
        created_at: row.get(21)?,
        updated_at: row.get(22)?,
    })
}

fn event_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AgentEvent> {
    let payload: String = row.get(4)?;
    Ok(AgentEvent {
        id: row.get(0)?,
        run_id: row.get(1)?,
        sequence: row.get(2)?,
        event_type: row.get(3)?,
        payload: serde_json::from_str(&payload).unwrap_or_else(|_| json!({ "raw": payload })),
        created_at: row.get(5)?,
    })
}

fn approval_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Approval> {
    Ok(Approval {
        id: row.get(0)?,
        session_id: row.get(1)?,
        run_id: row.get(2)?,
        event_id: row.get(3)?,
        provider_request_id: row.get(4)?,
        action_type: row.get(5)?,
        summary: row.get(6)?,
        state: row.get(7)?,
        requested_at: row.get(8)?,
        resolved_at: row.get(9)?,
        resolution_source: row
            .get::<_, Option<String>>(10)?
            .map(|value| match value.as_str() {
                "manual_cli" => ApprovalResolutionSource::ManualCli,
                "auto_safe" => ApprovalResolutionSource::AutoSafe,
                _ => ApprovalResolutionSource::ManualUi,
            }),
        resolution_rule: row.get(11)?,
        resolution_reason: row.get(12)?,
        effective_sandbox_mode: row.get(13)?,
    })
}

fn usage_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<UsageRecord> {
    let metadata: String = row.get(20)?;
    Ok(UsageRecord {
        run_id: row.get(0)?,
        input_tokens: row.get(1)?,
        output_tokens: row.get(2)?,
        cached_tokens: row.get(3)?,
        cache_write_tokens: row.get(4)?,
        reasoning_output_tokens: row.get(5)?,
        total_tokens: row.get(6)?,
        context_tokens: row.get(7)?,
        tool_calls: row.get(8)?,
        accounting_scope: row.get(9)?,
        accounting_version: row.get(10)?,
        calculated_cost_usd_micros: row.get(11)?,
        provider_cost_usd_micros: row.get(12)?,
        provider_credits_micros: row.get(13)?,
        routing_savings_usd_micros: row.get(14)?,
        cache_savings_usd_micros: row.get(15)?,
        cost_source: row.get(16)?,
        rate_card_version: row.get(17)?,
        finalization_state: row.get(18)?,
        updated_at: row.get(19)?,
        metadata: serde_json::from_str(&metadata).unwrap_or(Value::Null),
    })
}

fn routing_decision_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RoutingDecision> {
    let requested: Option<String> = row.get(2)?;
    let recommended: String = row.get(3)?;
    let resolved: String = row.get(4)?;
    let reasons: String = row.get(10)?;
    Ok(RoutingDecision {
        run_id: Some(row.get(0)?),
        policy_version: row.get(1)?,
        requested_override: requested.as_deref().and_then(parse_routing_tier),
        recommended_tier: parse_routing_tier(&recommended).unwrap_or(RoutingTier::Balanced),
        resolved_tier: parse_routing_tier(&resolved).unwrap_or(RoutingTier::Balanced),
        model_id: row.get(5)?,
        model_display_name: row.get(6)?,
        effort: row.get(7)?,
        baseline_model_id: row.get(8)?,
        baseline_model_display_name: row.get(9)?,
        reasons: serde_json::from_str(&reasons).unwrap_or_default(),
        routing_available: row.get(11)?,
        rerouted_from_model_id: row.get(12)?,
        rerouted_to_model_id: row.get(13)?,
        reroute_reason: row.get(14)?,
        catalog_revision: row.get(15)?,
        created_at: row.get(16)?,
    })
}

fn parse_routing_tier(value: &str) -> Option<RoutingTier> {
    match value {
        "economy" => Some(RoutingTier::Economy),
        "balanced" => Some(RoutingTier::Balanced),
        "deep" => Some(RoutingTier::Deep),
        _ => None,
    }
}

const USAGE_SELECT: &str =
    "u.run_id, u.input_tokens, u.output_tokens, u.cached_tokens, u.cache_write_tokens,
     u.reasoning_output_tokens, u.total_tokens, u.context_tokens, u.tool_calls,
     u.accounting_scope, u.accounting_version, u.calculated_cost_usd_micros,
     u.provider_cost_usd_micros, u.provider_credits_micros,
     u.routing_savings_usd_micros, u.cache_savings_usd_micros, u.cost_source,
     u.rate_card_version, u.finalization_state, u.updated_at, u.metadata";

fn run_efficiency_receipt(
    connection: &Connection,
    run_id: &str,
) -> Result<EfficiencyReceipt, String> {
    let usage = connection
        .query_row(
            &format!("SELECT {USAGE_SELECT} FROM usage_records u WHERE u.run_id = ?1"),
            [run_id],
            usage_from_row,
        )
        .optional()
        .map_err(db_error)?;
    let routing = connection
        .query_row(
            "SELECT run_id, policy_version, requested_override, recommended_tier,
                    resolved_tier, model_id, model_display_name, effort, baseline_model_id,
                    baseline_model_display_name, reasons_json, routing_available,
                    rerouted_from_model_id, rerouted_to_model_id, reroute_reason,
                    catalog_revision, created_at
             FROM routing_decisions WHERE run_id = ?1",
            [run_id],
            routing_decision_from_row,
        )
        .optional()
        .map_err(db_error)?;
    let context = connection
        .query_row(
            "SELECT id, run_id, project_id, selection_json, created_at
             FROM context_audits WHERE run_id = ?1",
            [run_id],
            context_audit_from_row,
        )
        .optional()
        .map_err(db_error)?;
    let Some(usage) = usage else {
        return Ok(empty_efficiency_receipt("run", "unavailable", 1));
    };
    let covered = i64::from(usage.accounting_scope != "legacy" && usage.total_tokens.is_some());
    let context_reduction_percent = context
        .as_ref()
        .map(|audit| audit.selection.reduction_percent);
    let context_potential_tokens_avoided = context.as_ref().map(|audit| {
        efficiency::potential_tokens_avoided(
            audit.selection.candidate_bytes,
            audit.selection.selected_bytes,
        )
    });
    let cost_source = cost_source(&usage.cost_source);
    Ok(EfficiencyReceipt {
        scope: "run".to_string(),
        state: if usage.accounting_scope == "legacy" {
            "legacy".to_string()
        } else {
            usage.finalization_state.clone()
        },
        estimated_cost_usd_micros: usage
            .provider_cost_usd_micros
            .or(usage.calculated_cost_usd_micros),
        routing_savings_usd_micros: usage.routing_savings_usd_micros,
        cache_savings_usd_micros: usage.cache_savings_usd_micros,
        headline_savings_usd_micros: combine_savings(&usage),
        provider_credits_micros: usage.provider_credits_micros,
        input_tokens: usage.input_tokens,
        cached_input_tokens: usage.cached_tokens,
        cache_write_input_tokens: usage.cache_write_tokens,
        output_tokens: usage.output_tokens,
        reasoning_output_tokens: usage.reasoning_output_tokens,
        total_tokens: usage.total_tokens,
        routing_decision: routing,
        context_reduction_percent,
        context_potential_tokens_avoided,
        cost_source,
        rate_card_version: usage.rate_card_version,
        covered_run_count: covered,
        total_run_count: 1,
        updated_at: usage.updated_at,
    })
}

fn aggregate_efficiency_receipt(
    connection: &Connection,
    scope: &str,
    id: &str,
    _unused: Option<&str>,
) -> Result<EfficiencyReceipt, String> {
    let condition = if scope == "session" {
        "r.session_id = ?1"
    } else {
        "s.project_id = ?1"
    };
    let total_run_count: i64 = connection
        .query_row(
            &format!(
                "SELECT COUNT(*) FROM task_runs r
                 JOIN agent_sessions s ON s.id = r.session_id
                 WHERE {condition} AND r.run_purpose != 'branched-history'"
            ),
            [id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    let records = {
        let mut statement = connection
            .prepare(&format!(
                "SELECT {USAGE_SELECT}, r.session_id FROM usage_records u
                 JOIN task_runs r ON r.id = u.run_id
                 JOIN agent_sessions s ON s.id = r.session_id
                 WHERE {condition} AND r.run_purpose != 'branched-history'
                 ORDER BY r.started_at"
            ))
            .map_err(db_error)?;
        statement
            .query_map([id], |row| {
                Ok((usage_from_row(row)?, row.get::<_, String>(21)?))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?
    };
    let covered_records = records
        .iter()
        .filter(|(usage, _)| usage.accounting_scope != "legacy" && usage.total_tokens.is_some())
        .collect::<Vec<_>>();
    let covered_run_count = covered_records.len().try_into().unwrap_or(i64::MAX);

    let mut input = 0_i64;
    let mut cached = 0_i64;
    let mut cache_write = 0_i64;
    let mut output = 0_i64;
    let mut reasoning = 0_i64;
    let mut total = 0_i64;
    let mut routing_savings = 0_i64;
    let mut cache_savings = 0_i64;
    let mut has_savings = false;
    let mut credits = 0_i64;
    let mut has_credits = false;
    let mut updated_at: Option<String> = None;
    let mut fallback_cost_by_session: HashMap<String, i64> = HashMap::new();
    for (usage, session_id) in &covered_records {
        input += usage.input_tokens.unwrap_or(0);
        cached += usage.cached_tokens.unwrap_or(0);
        cache_write += usage.cache_write_tokens.unwrap_or(0);
        output += usage.output_tokens.unwrap_or(0);
        reasoning += usage.reasoning_output_tokens.unwrap_or(0);
        total += usage.total_tokens.unwrap_or(0);
        if let Some(value) = usage.routing_savings_usd_micros {
            routing_savings += value;
            has_savings = true;
        }
        if let Some(value) = usage.cache_savings_usd_micros {
            cache_savings += value;
            has_savings = true;
        }
        if let Some(value) = usage
            .provider_cost_usd_micros
            .or(usage.calculated_cost_usd_micros)
        {
            *fallback_cost_by_session
                .entry(session_id.clone())
                .or_default() += value;
        }
        if usage.updated_at > updated_at {
            updated_at = usage.updated_at.clone();
        }
    }

    let session_ids = if scope == "session" {
        vec![id.to_string()]
    } else {
        let mut statement = connection
            .prepare("SELECT id FROM agent_sessions WHERE project_id = ?1")
            .map_err(db_error)?;
        statement
            .query_map([id], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?
    };
    let mut estimated_cost = 0_i64;
    let mut has_cost = false;
    let mut used_provider = false;
    let mut used_catalog = false;
    for session_id in session_ids {
        let snapshot = connection
            .query_row(
                "SELECT estimated_usd_micros, estimated_credits_micros, updated_at
                 FROM session_usage_snapshots WHERE session_id = ?1",
                [&session_id],
                |row| {
                    Ok((
                        row.get::<_, Option<i64>>(0)?,
                        row.get::<_, Option<i64>>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?;
        if let Some((Some(provider_cost), provider_credits, snapshot_updated)) = snapshot {
            estimated_cost += provider_cost;
            has_cost = true;
            used_provider = true;
            if let Some(provider_credits) = provider_credits {
                credits += provider_credits;
                has_credits = true;
            }
            if updated_at
                .as_ref()
                .is_none_or(|current| snapshot_updated > *current)
            {
                updated_at = Some(snapshot_updated);
            }
        } else if let Some(fallback) = fallback_cost_by_session.get(&session_id) {
            estimated_cost += fallback;
            has_cost = true;
            used_catalog = true;
        }
    }

    let state = if total_run_count == 0 {
        "no-task"
    } else if covered_run_count == 0 {
        "legacy"
    } else if covered_run_count < total_run_count {
        "partial"
    } else {
        "finalized"
    };
    Ok(EfficiencyReceipt {
        scope: scope.to_string(),
        state: state.to_string(),
        estimated_cost_usd_micros: has_cost.then_some(estimated_cost),
        routing_savings_usd_micros: has_savings.then_some(routing_savings),
        cache_savings_usd_micros: has_savings.then_some(cache_savings),
        headline_savings_usd_micros: has_savings.then_some(routing_savings + cache_savings),
        provider_credits_micros: has_credits.then_some(credits),
        input_tokens: (covered_run_count > 0).then_some(input),
        cached_input_tokens: (covered_run_count > 0).then_some(cached),
        cache_write_input_tokens: (covered_run_count > 0).then_some(cache_write),
        output_tokens: (covered_run_count > 0).then_some(output),
        reasoning_output_tokens: (covered_run_count > 0).then_some(reasoning),
        total_tokens: (covered_run_count > 0).then_some(total),
        routing_decision: None,
        context_reduction_percent: None,
        context_potential_tokens_avoided: None,
        cost_source: if used_provider && used_catalog {
            CostSource::MixedEstimate
        } else if used_provider {
            CostSource::ProviderEstimate
        } else if has_cost {
            CostSource::CatalogEstimate
        } else if state == "legacy" {
            CostSource::Legacy
        } else {
            CostSource::Unavailable
        },
        rate_card_version: has_cost.then(|| efficiency::RATE_CARD_VERSION.to_string()),
        covered_run_count,
        total_run_count,
        updated_at,
    })
}

fn empty_efficiency_receipt(scope: &str, state: &str, total_run_count: i64) -> EfficiencyReceipt {
    EfficiencyReceipt {
        scope: scope.to_string(),
        state: state.to_string(),
        estimated_cost_usd_micros: None,
        routing_savings_usd_micros: None,
        cache_savings_usd_micros: None,
        headline_savings_usd_micros: None,
        provider_credits_micros: None,
        input_tokens: None,
        cached_input_tokens: None,
        cache_write_input_tokens: None,
        output_tokens: None,
        reasoning_output_tokens: None,
        total_tokens: None,
        routing_decision: None,
        context_reduction_percent: None,
        context_potential_tokens_avoided: None,
        cost_source: CostSource::Unavailable,
        rate_card_version: None,
        covered_run_count: 0,
        total_run_count,
        updated_at: None,
    }
}

fn combine_savings(usage: &UsageRecord) -> Option<i64> {
    match (
        usage.routing_savings_usd_micros,
        usage.cache_savings_usd_micros,
    ) {
        (None, None) => None,
        (routing, cache) => Some(routing.unwrap_or(0) + cache.unwrap_or(0)),
    }
}

fn cost_source(value: &str) -> CostSource {
    match value {
        "provider-estimate" => CostSource::ProviderEstimate,
        "catalog-estimate" => CostSource::CatalogEstimate,
        "mixed-estimate" => CostSource::MixedEstimate,
        "legacy" => CostSource::Legacy,
        _ => CostSource::Unavailable,
    }
}

fn context_index_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ContextIndex> {
    let files_json: String = row.get(6)?;
    let files = serde_json::from_str(&files_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(ContextIndex {
        project_id: row.get(0)?,
        revision: row.get(1)?,
        indexed_at: row.get(2)?,
        total_files: row.get(3)?,
        total_bytes: row.get(4)?,
        truncated: row.get(5)?,
        files,
    })
}

fn context_audit_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ContextAudit> {
    let selection_json: String = row.get(3)?;
    let selection = serde_json::from_str(&selection_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(ContextAudit {
        id: row.get(0)?,
        run_id: row.get(1)?,
        project_id: row.get(2)?,
        selection,
        created_at: row.get(4)?,
    })
}

fn request_id_text(value: &Value) -> String {
    format!("json:{value}")
}

pub(crate) fn provider_request_value(value: &str) -> Result<Value, String> {
    let Some(encoded) = value.strip_prefix("json:") else {
        return Err(
            "This approval uses an ambiguous legacy request identifier and cannot be answered safely."
                .to_string(),
        );
    };
    serde_json::from_str(encoded)
        .map_err(|_| "The stored approval request identifier is invalid.".to_string())
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn discussion_title(requested: &str, objective: &str) -> Result<String, String> {
    let candidate = if requested.trim().is_empty() {
        objective
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("Discussion")
    } else {
        requested.trim()
    };
    if candidate.chars().any(char::is_control) {
        return Err("Discussion names cannot contain control characters.".to_string());
    }
    let title = candidate.chars().take(80).collect::<String>();
    if title.trim().is_empty() {
        return Err("Add a Discussion name.".to_string());
    }
    Ok(title)
}

fn creator_prompt_key(project_id: &str, kind: &str) -> String {
    format!("creator_prompt:{project_id}:{kind}")
}

fn project_storage_summary(
    connection: &Connection,
    project_id: &str,
) -> Result<ProjectStorageSummary, String> {
    let (project, detached_at) = connection
        .query_row(
            "SELECT id, name, workspace_path, workspace_kind, branch, is_dirty, created_at,
                    updated_at, default_provider_id, setup_state, primary_agent_group_id,
                    applied_agent_group_revision, applied_agent_group_snapshot, skill_scope_mode,
                    detached_at
             FROM projects WHERE id = ?1",
            [project_id],
            |row| Ok((project_from_row(row)?, row.get::<_, Option<String>>(14)?)),
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "The selected project is no longer available.".to_string())?;
    let session_count = connection
        .query_row(
            "SELECT COUNT(*) FROM agent_sessions WHERE project_id = ?1",
            [project_id],
            |row| row.get::<_, i64>(0).map(|count| count.max(0) as u64),
        )
        .map_err(db_error)?;
    let run_count = connection
        .query_row(
            "SELECT COUNT(*) FROM task_runs tr
             JOIN agent_sessions s ON s.id = tr.session_id
             WHERE s.project_id = ?1 AND tr.run_purpose != 'branched-history'",
            [project_id],
            |row| row.get::<_, i64>(0).map(|count| count.max(0) as u64),
        )
        .map_err(db_error)?;
    let decision_count = connection
        .query_row(
            "SELECT COUNT(*) FROM project_decisions WHERE project_id = ?1",
            [project_id],
            |row| row.get::<_, i64>(0).map(|count| count.max(0) as u64),
        )
        .map_err(db_error)?;
    let active_schedule_count = connection
        .query_row(
            "SELECT COUNT(*) FROM scheduled_workflows
             WHERE project_id = ?1 AND state = ?2",
            params![project_id, scheduler::ACTIVE],
            |row| row.get::<_, i64>(0).map(|count| count.max(0) as u64),
        )
        .map_err(db_error)?;
    let archive = build_project_archive(connection, project_id)?;
    let archive_bytes = serde_json::to_vec(&archive)
        .map_err(|error| format!("Project storage could not be measured: {error}"))?
        .len() as u64;
    let derived_bytes = connection
        .query_row(
            "SELECT
                COALESCE((SELECT SUM(LENGTH(files_json)) FROM project_indexes WHERE project_id = ?1), 0)
                + COALESCE((SELECT SUM(LENGTH(inspection_json) + LENGTH(quarantine_path))
                            FROM remote_sources WHERE project_id = ?1), 0)",
            [project_id],
            |row| row.get::<_, i64>(0).map(|count| count.max(0) as u64),
        )
        .map_err(db_error)?;
    Ok(ProjectStorageSummary {
        project,
        detached_at,
        session_count,
        run_count,
        decision_count,
        active_schedule_count,
        estimated_storage_bytes: archive_bytes.saturating_add(derived_bytes),
    })
}

fn move_session_history(
    tx: &rusqlite::Transaction<'_>,
    session_id: &str,
    project_id: &str,
    environment_id: &str,
) -> Result<(), String> {
    let bound: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM definition_qualifications WHERE task_id IN (SELECT id FROM quality_tasks WHERE session_id=?1))
         OR EXISTS(SELECT 1 FROM quality_stage_sessions WHERE session_id=?1)
         OR EXISTS(SELECT 1 FROM workflow_steps WHERE session_id=?1 OR run_id IN (SELECT id FROM task_runs WHERE session_id=?1))
         OR EXISTS(SELECT 1 FROM workflow_step_attempts WHERE session_id=?1 OR run_id IN (SELECT id FROM task_runs WHERE session_id=?1))",
        [session_id],
        |row| row.get(0),
    ).map_err(db_error)?;
    if bound {
        return Err("This session contains project-specific workflow or qualification evidence and cannot move.".into());
    }
    tx.execute(
        "UPDATE agent_sessions SET project_id=?2, environment_id=?3 WHERE id=?1",
        params![session_id, project_id, environment_id],
    )
    .map_err(db_error)?;
    tx.execute(
        "UPDATE context_audits SET project_id=?2 WHERE run_id IN (SELECT id FROM task_runs WHERE session_id=?1)",
        params![session_id, project_id],
    )
    .map_err(db_error)?;
    tx.execute(
        "UPDATE quality_tasks SET project_id=?2, document=json_set(document, '$.projectId', ?2, '$.environmentId', ?3) WHERE session_id=?1",
        params![session_id, project_id, environment_id],
    )
    .map_err(db_error)?;
    Ok(())
}

fn build_project_archive(
    connection: &Connection,
    project_id: &str,
) -> Result<ProjectHistoryArchive, String> {
    let project = connection
        .query_row(
            "SELECT id, name, workspace_path, workspace_kind, branch, is_dirty, created_at,
                    updated_at, default_provider_id, setup_state, primary_agent_group_id,
                    applied_agent_group_revision, applied_agent_group_snapshot, skill_scope_mode
             FROM projects WHERE id = ?1",
            [project_id],
            project_from_row,
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "The selected project is no longer available.".to_string())?;
    let mut tables = BTreeMap::new();
    for (table, condition) in PROJECT_ARCHIVE_TABLES {
        if *table == "client_onboarding_runs" && !onboarding::table_exists(connection)? {
            continue;
        }
        let rows = query_archive_rows(connection, table, condition, project_id)?;
        if *table == "client_onboarding_runs" && rows.is_empty() {
            continue;
        }
        tables.insert((*table).to_string(), rows);
    }
    let creator_prompt_pattern = format!("creator_prompt:{project_id}:");
    tables.insert(
        "settings".to_string(),
        query_archive_rows(
            connection,
            "settings",
            "substr(key,1,length(?1)) = ?1",
            &creator_prompt_pattern,
        )?,
    );
    Ok(ProjectHistoryArchive {
        format: PROJECT_ARCHIVE_FORMAT.to_string(),
        version: PROJECT_ARCHIVE_VERSION,
        exported_at: now(),
        project,
        tables,
    })
}

fn query_archive_rows(
    connection: &Connection,
    table: &str,
    condition: &str,
    parameter: &str,
) -> Result<Vec<ArchiveRow>, String> {
    let sql = format!("SELECT * FROM {table} WHERE {condition}");
    let mut statement = connection.prepare(&sql).map_err(db_error)?;
    let column_names = statement
        .column_names()
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut query = statement.query([parameter]).map_err(db_error)?;
    let mut archived = Vec::new();
    while let Some(row) = query.next().map_err(db_error)? {
        let mut record = ArchiveRow::new();
        for (index, column) in column_names.iter().enumerate() {
            let value = match row.get_ref(index).map_err(db_error)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(value) => Value::from(value),
                ValueRef::Real(value) => Value::from(value),
                ValueRef::Text(value) => Value::String(String::from_utf8_lossy(value).into_owned()),
                ValueRef::Blob(_) => {
                    return Err(format!(
                        "Project history in {table}.{column} contains unsupported binary data."
                    ));
                }
            };
            record.insert(column.clone(), value);
        }
        archived.push(record);
    }
    Ok(archived)
}

fn insert_archive_row(
    transaction: &rusqlite::Transaction<'_>,
    table: &str,
    row: &ArchiveRow,
) -> Result<(), String> {
    if !PROJECT_ARCHIVE_IMPORT_ORDER.contains(&table) {
        return Err("The archive contains an unsupported project-history table.".to_string());
    }
    if row.is_empty() {
        return Ok(());
    }
    let available_columns = table_columns(transaction, table)?;
    if row
        .keys()
        .any(|column| !available_columns.iter().any(|known| known == column))
    {
        return Err(format!(
            "The archive contains fields that this CNERD version cannot import into {table}."
        ));
    }
    let columns = row.keys().cloned().collect::<Vec<_>>();
    let placeholders = (1..=columns.len())
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let column_list = columns
        .iter()
        .map(|column| format!("\"{}\"", column.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(", ");
    let values = columns
        .iter()
        .map(|column| json_to_sql_value(&row[column]))
        .collect::<Result<Vec<_>, _>>()?;
    transaction
        .execute(
            &format!("INSERT INTO {table} ({column_list}) VALUES ({placeholders})"),
            params_from_iter(values),
        )
        .map_err(db_error)?;
    Ok(())
}

fn json_to_sql_value(value: &Value) -> Result<SqlValue, String> {
    match value {
        Value::Null => Ok(SqlValue::Null),
        Value::Bool(value) => Ok(SqlValue::Integer(i64::from(*value))),
        Value::Number(value) => value
            .as_i64()
            .map(SqlValue::Integer)
            .or_else(|| value.as_f64().map(SqlValue::Real))
            .ok_or_else(|| "The archive contains a number SQLite cannot represent.".to_string()),
        Value::String(value) => Ok(SqlValue::Text(value.clone())),
        Value::Array(_) | Value::Object(_) => {
            Err("The archive contains a nested value SQLite cannot import.".to_string())
        }
    }
}

fn repair_selected_project(
    transaction: &rusqlite::Transaction<'_>,
    unavailable_project_id: &str,
) -> Result<(), String> {
    let selected = transaction
        .query_row(
            "SELECT value FROM settings WHERE key = 'selected_project_id'",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(db_error)?;
    if selected.as_deref() != Some(unavailable_project_id) {
        return Ok(());
    }
    let replacement = transaction
        .query_row(
            "SELECT id FROM projects
             WHERE detached_at IS NULL AND id != ?1
             ORDER BY updated_at DESC LIMIT 1",
            [unavailable_project_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(db_error)?;
    if let Some(replacement) = replacement {
        transaction
            .execute(
                "UPDATE settings SET value = ?1 WHERE key = 'selected_project_id'",
                [replacement],
            )
            .map_err(db_error)?;
    } else {
        transaction
            .execute("DELETE FROM settings WHERE key = 'selected_project_id'", [])
            .map_err(db_error)?;
    }
    Ok(())
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Local project history could not be updated: {error}")
}

#[derive(Debug)]
struct LegacyAskCodexRecord {
    proposal_id: String,
    project_id: String,
    project_name: String,
    target_kind: String,
    target_id: Option<String>,
    draft_fingerprint: String,
    proposed_name: String,
    proposed_description: String,
    proposed_instructions: String,
    rationale: String,
    run_id: String,
    state: String,
    created_at: String,
    updated_at: String,
    prompt: String,
    session_id: String,
}

fn backfill_ask_codex_history(connection: &Connection) -> Result<(), String> {
    let proposals = {
        let mut statement = connection
            .prepare(
                "SELECT d.id, d.project_id, p.name, d.target_kind, d.target_id,
                        d.draft_fingerprint, d.proposed_name, d.proposed_description,
                        d.proposed_instructions, d.rationale, d.run_id, d.state,
                        d.created_at, d.updated_at, r.prompt, r.session_id
                 FROM definition_proposals d
                 JOIN projects p ON p.id = d.project_id
                 JOIN task_runs r ON r.id = d.run_id
                 WHERE NOT EXISTS (
                    SELECT 1 FROM ask_codex_history h WHERE h.proposal_id = d.id
                 )",
            )
            .map_err(db_error)?;
        statement
            .query_map([], |row| {
                Ok(LegacyAskCodexRecord {
                    proposal_id: row.get(0)?,
                    project_id: row.get(1)?,
                    project_name: row.get(2)?,
                    target_kind: row.get(3)?,
                    target_id: row.get(4)?,
                    draft_fingerprint: row.get(5)?,
                    proposed_name: row.get(6)?,
                    proposed_description: row.get(7)?,
                    proposed_instructions: row.get(8)?,
                    rationale: row.get(9)?,
                    run_id: row.get(10)?,
                    state: row.get(11)?,
                    created_at: row.get(12)?,
                    updated_at: row.get(13)?,
                    prompt: row.get(14)?,
                    session_id: row.get(15)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?
    };
    for proposal in proposals {
        let Some(question) = extract_ask_codex_question(&proposal.prompt) else {
            continue;
        };
        let (base_name, base_description, base_instructions) =
            extract_ask_codex_base(&proposal.prompt, &proposal.target_kind);
        let target_path = proposal
            .target_kind
            .starts_with("project-")
            .then(|| proposal.target_id.clone())
            .flatten();
        let target_name = if !base_name.trim().is_empty() {
            base_name.clone()
        } else if let Some(path) = target_path.as_deref() {
            definition_name_from_path(path)
        } else {
            proposal.proposed_name.clone()
        };
        connection
            .execute(
                "INSERT OR IGNORE INTO ask_codex_history(
                    id, project_id, project_name, target_kind, target_id, target_name,
                    target_path, question, base_name, base_description, base_instructions,
                    draft_fingerprint, proposed_name, proposed_description,
                    proposed_instructions, rationale, session_id, run_id, proposal_id,
                    state, error_summary, created_at, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                          ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, NULL, ?21, ?22)",
                params![
                    format!("legacy-proposal-{}", proposal.proposal_id),
                    proposal.project_id,
                    proposal.project_name,
                    proposal.target_kind,
                    proposal.target_id,
                    target_name,
                    target_path,
                    question,
                    base_name,
                    base_description,
                    base_instructions,
                    proposal.draft_fingerprint,
                    proposal.proposed_name,
                    proposal.proposed_description,
                    proposal.proposed_instructions,
                    proposal.rationale,
                    proposal.session_id,
                    proposal.run_id,
                    proposal.proposal_id,
                    proposal.state,
                    proposal.created_at,
                    proposal.updated_at
                ],
            )
            .map_err(db_error)?;
    }

    let orphaned_runs = {
        let mut statement = connection
            .prepare(
                "SELECT r.id, r.session_id, s.project_id, p.name, r.prompt, r.state,
                        r.error_summary, r.started_at, COALESCE(r.ended_at, r.started_at)
                 FROM task_runs r
                 JOIN agent_sessions s ON s.id = r.session_id
                 JOIN projects p ON p.id = s.project_id
                 WHERE s.agent_profile_name = 'Builder · definition proposal'
                   AND NOT EXISTS (SELECT 1 FROM definition_proposals d WHERE d.run_id = r.id)
                   AND NOT EXISTS (
                        SELECT 1 FROM ask_codex_history h
                        WHERE h.run_id = r.id OR h.session_id = r.session_id
                   )",
            )
            .map_err(db_error)?;
        statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                ))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?
    };
    for (run_id, session_id, project_id, project_name, prompt, _run_state, error, start, end) in
        orphaned_runs
    {
        let Some(question) = extract_ask_codex_question(&prompt) else {
            continue;
        };
        let (target_kind, target_path) = legacy_target_from_prompt(&prompt);
        let (base_name, base_description, base_instructions) =
            extract_ask_codex_base(&prompt, &target_kind);
        let target_name = if !base_name.trim().is_empty() {
            base_name.clone()
        } else if let Some(path) = target_path.as_deref() {
            definition_name_from_path(path)
        } else {
            "Project profile".to_string()
        };
        connection
            .execute(
                "INSERT OR IGNORE INTO ask_codex_history(
                    id, project_id, project_name, target_kind, target_id, target_name,
                    target_path, question, base_name, base_description, base_instructions,
                    draft_fingerprint, session_id, run_id, state, error_summary,
                    created_at, updated_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, '',
                          ?12, ?13, 'failed', ?14, ?15, ?16)",
                params![
                    format!("legacy-run-{run_id}"),
                    project_id,
                    project_name,
                    target_kind,
                    target_path,
                    target_name,
                    target_path,
                    question,
                    base_name,
                    base_description,
                    base_instructions,
                    session_id,
                    run_id,
                    error.or_else(|| Some("The proposal did not complete.".to_string())),
                    start,
                    end
                ],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn extract_ask_codex_question(prompt: &str) -> Option<String> {
    if let Some(question) = prompt
        .split_once("Requested change:\n")
        .map(|(_, value)| value)
    {
        return question
            .split_once("\n\nCurrent draft")
            .map(|(value, _)| value.trim().to_string())
            .filter(|value| !value.is_empty());
    }
    prompt
        .split_once("USER'S AGENT BRIEF\n\n")
        .map(|(_, value)| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn extract_ask_codex_base(prompt: &str, target_kind: &str) -> (String, String, String) {
    let Some((_, draft)) = prompt.split_once("\n\nCurrent draft") else {
        return (String::new(), String::new(), String::new());
    };
    let Some((_, draft)) = draft.split_once(':') else {
        return (String::new(), String::new(), String::new());
    };
    let draft = draft.trim_start_matches('\n');
    if target_kind != "session-profile" {
        return (String::new(), String::new(), draft.to_string());
    }
    let Some(profile) = draft.strip_prefix("Name: ") else {
        return (String::new(), String::new(), draft.to_string());
    };
    let Some((name, remainder)) = profile.split_once("\nDescription: ") else {
        return (String::new(), String::new(), draft.to_string());
    };
    let Some((description, instructions)) = remainder.split_once("\nInstructions:\n") else {
        return (
            name.trim().to_string(),
            String::new(),
            remainder.to_string(),
        );
    };
    (
        name.trim().to_string(),
        description.trim().to_string(),
        instructions.to_string(),
    )
}

fn legacy_target_from_prompt(prompt: &str) -> (String, Option<String>) {
    let Some((_, definition)) = prompt.split_once("\nDefinition: ") else {
        return ("session-profile".to_string(), None);
    };
    let definition = definition.lines().next().unwrap_or_default();
    let Some((kind, path)) = definition.split_once(" at ") else {
        return ("session-profile".to_string(), None);
    };
    (
        format!("project-{}", kind.trim()),
        Some(path.trim().to_string()),
    )
}

fn definition_name_from_path(path: &str) -> String {
    let path = Path::new(path);
    if path.file_stem().and_then(|value| value.to_str()) == Some("SKILL") {
        return path
            .parent()
            .and_then(Path::file_name)
            .and_then(|value| value.to_str())
            .unwrap_or("Skill")
            .to_string();
    }
    path.file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Definition")
        .to_string()
}

fn slugify(value: &str) -> String {
    let slug = value
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    let slug = slug
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        "agent-group".to_string()
    } else {
        slug
    }
}

fn unique_agent_group_slug(
    connection: &Connection,
    base: &str,
    excluding_id: Option<&str>,
) -> Result<String, String> {
    for suffix in 1..10_000 {
        let candidate = if suffix == 1 {
            base.to_string()
        } else {
            format!("{base}-{suffix}")
        };
        let exists = connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM agent_groups WHERE slug = ?1 AND (?2 IS NULL OR id != ?2)
                 )",
                params![candidate, excluding_id],
                |row| row.get::<_, bool>(0),
            )
            .map_err(db_error)?;
        if !exists {
            return Ok(candidate);
        }
    }
    Err("A unique Agent Team name could not be generated.".to_string())
}

fn validate_agent_group_draft(draft: &AgentGroupDraft) -> Result<(), String> {
    if draft.agents.len() > 32 {
        return Err("Agent Teams can contain at most 32 members.".to_string());
    }
    if draft.skill_ids.len() > 64 {
        return Err("Agent Teams can contain at most 64 shared skills.".to_string());
    }
    if draft.name.trim().is_empty() {
        return Err("Agent Teams need a name.".to_string());
    }
    if draft.name.trim().chars().count() > 80 {
        return Err("Keep the Agent Team name under 80 characters.".to_string());
    }
    if draft.description.trim().is_empty() {
        return Err("Agent Teams need a purpose.".to_string());
    }
    if draft.description.trim().chars().count() > 500 {
        return Err("Keep the Agent Team purpose under 500 characters.".to_string());
    }
    let defaults = draft.agents.iter().filter(|agent| agent.is_default).count();
    if defaults > 1 {
        return Err("Choose only one default agent for the team.".to_string());
    }
    if !draft.agents.is_empty() && defaults == 0 {
        return Err("Choose a default agent, or save an empty draft team.".to_string());
    }
    let mut agents = HashSet::new();
    for agent in &draft.agents {
        if !matches!(agent.source_kind.as_str(), "builtin-role" | "library") {
            return Err(
                "Agent Team members must reference a protected role or a library agent."
                    .to_string(),
            );
        }
        if !agents.insert((agent.source_kind.as_str(), agent.source_id.as_str())) {
            return Err("An agent can appear only once in a team.".to_string());
        }
    }
    let unique_skills = draft.skill_ids.iter().collect::<HashSet<_>>();
    if unique_skills.len() != draft.skill_ids.len() {
        return Err("A skill can appear only once in a team.".to_string());
    }
    Ok(())
}

fn replace_agent_group_members(
    connection: &Connection,
    group_id: &str,
    draft: &AgentGroupDraft,
) -> Result<(), String> {
    connection
        .execute(
            "DELETE FROM agent_group_agents WHERE group_id = ?1",
            [group_id],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "DELETE FROM agent_group_skills WHERE group_id = ?1",
            [group_id],
        )
        .map_err(db_error)?;
    for (position, agent) in draft.agents.iter().enumerate() {
        connection
            .execute(
                "INSERT INTO agent_group_agents(
                    group_id, source_kind, source_id, position, is_default
                 ) VALUES(?1, ?2, ?3, ?4, ?5)",
                params![
                    group_id,
                    agent.source_kind,
                    agent.source_id,
                    position as i64,
                    agent.is_default
                ],
            )
            .map_err(db_error)?;
    }
    for (position, skill_id) in draft.skill_ids.iter().enumerate() {
        connection
            .execute(
                "INSERT INTO agent_group_skills(group_id, skill_id, position)
                 VALUES(?1, ?2, ?3)",
                params![group_id, skill_id, position as i64],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn validate_agent_group_sources(
    connection: &Connection,
    draft: &AgentGroupDraft,
) -> Result<(), String> {
    for agent in &draft.agents {
        let available = if agent.source_kind == "builtin-role" {
            agent_profiles::default_for_role(&agent.source_id).is_some()
        } else {
            connection
                .query_row(
                    "SELECT EXISTS(
                        SELECT 1 FROM agent_profile_library WHERE id = ?1 AND state = 'active'
                     )",
                    [&agent.source_id],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(db_error)?
        };
        if !available {
            return Err("One of this team's agents is unavailable or archived.".to_string());
        }
    }
    Ok(())
}

fn agent_group_from_connection(
    connection: &Connection,
    group_id: &str,
) -> Result<AgentGroup, String> {
    let mut group = connection
        .query_row(
            "SELECT id, slug, name, description, kind, state, revision, category, portable_pack_id,
                    pack_version, software_delivery,
                    created_at, updated_at,
                    (SELECT COUNT(*) FROM projects WHERE primary_agent_group_id = agent_groups.id)
             FROM agent_groups WHERE id = ?1",
            [group_id],
            |row| {
                Ok(AgentGroup {
                    id: row.get(0)?,
                    slug: row.get(1)?,
                    name: row.get(2)?,
                    description: row.get(3)?,
                    kind: row.get(4)?,
                    state: row.get(5)?,
                    revision: row.get(6)?,
                    agents: Vec::new(),
                    skills: Vec::new(),
                    valid: false,
                    category: row.get(7)?,
                    portable_pack_id: row.get(8)?,
                    pack_version: row.get(9)?,
                    software_delivery: row.get(10)?,
                    created_at: row.get(11)?,
                    updated_at: row.get(12)?,
                    project_count: row.get(13)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "The selected Agent Team is no longer available.".to_string())?;
    let mut agent_statement = connection
        .prepare(
            "SELECT source_kind, source_id, position, is_default
             FROM agent_group_agents WHERE group_id = ?1 ORDER BY position",
        )
        .map_err(db_error)?;
    group.agents = agent_statement
        .query_map([group_id], |row| {
            let source_kind: String = row.get(0)?;
            let source_id: String = row.get(1)?;
            let (name, description, available) = if source_kind == "builtin-role" {
                agent_profiles::default_for_role(&source_id)
                    .map(|profile| {
                        (
                            profile.name.to_string(),
                            profile.description.to_string(),
                            true,
                        )
                    })
                    .unwrap_or_else(|| (source_id.clone(), String::new(), false))
            } else {
                connection
                    .query_row(
                        "SELECT name, description, state = 'active'
                         FROM agent_profile_library WHERE id = ?1",
                        [&source_id],
                        |profile_row| {
                            Ok((
                                profile_row.get(0)?,
                                profile_row.get(1)?,
                                profile_row.get(2)?,
                            ))
                        },
                    )
                    .optional()?
                    .unwrap_or_else(|| ("Missing agent".to_string(), String::new(), false))
            };
            Ok(AgentGroupAgent {
                source_kind,
                source_id,
                name,
                description,
                position: row.get(2)?,
                is_default: row.get(3)?,
                available,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    let mut skill_statement = connection
        .prepare(
            "SELECT skill_id, position FROM agent_group_skills
             WHERE group_id = ?1 ORDER BY position",
        )
        .map_err(db_error)?;
    group.skills = skill_statement
        .query_map([group_id], |row| {
            let skill_id: String = row.get(0)?;
            let name = match skill_id.as_str() {
                "cnerd:skill:common-sense-ui" => "Common Sense UI".to_string(),
                "cnerd:skill:loopy" => "Loopy".to_string(),
                "cnerd:skill:understand-first" => "Understand First".to_string(),
                "cnerd:skill:operation-integrity" | "cnerd:skill:operational-integrity" => {
                    "Operational Integrity".to_string()
                }
                _ => skill_id
                    .strip_prefix("managed:")
                    .unwrap_or(&skill_id)
                    .to_string(),
            };
            Ok(AgentGroupSkill {
                skill_id,
                name,
                description: String::new(),
                source_kind: "catalog".to_string(),
                position: row.get(1)?,
                available: true,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    group.valid = !group.agents.is_empty()
        && group
            .agents
            .iter()
            .any(|agent| agent.is_default && agent.available)
        && group.agents.iter().all(|agent| agent.available);
    Ok(group)
}

fn self_snapshot_from_transaction(
    connection: &Connection,
    project_id: &str,
) -> Result<Option<Value>, String> {
    let snapshot: Option<String> = connection
        .query_row(
            "SELECT applied_agent_group_snapshot FROM projects WHERE id = ?1",
            [project_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    Ok(snapshot.and_then(|snapshot| serde_json::from_str(&snapshot).ok()))
}

fn project_has_active_work(connection: &Connection, project_id: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT
                EXISTS(SELECT 1 FROM agent_sessions
                       WHERE project_id = ?1 AND ended_at IS NULL AND state IN ('ready', 'active'))
                OR EXISTS(SELECT 1 FROM delivery_workflows
                          WHERE project_id = ?1 AND state IN ('active', 'waiting-approval'))
                OR EXISTS(SELECT 1 FROM scheduled_workflows
                          WHERE project_id = ?1 AND state = 'active')",
            [project_id],
            |row| row.get(0),
        )
        .map_err(db_error)
}

fn restore_imported_group_agents(
    connection: &Connection,
    project_id: &str,
    group_id: &str,
) -> Result<(), String> {
    let agents = agent_group_from_connection(connection, group_id)?.agents;
    if agents
        .iter()
        .any(|agent| agent.source_kind == "builtin-role")
    {
        ensure_default_agent_profiles(connection, project_id)?;
    }
    connection
        .execute(
            "UPDATE agent_profiles SET is_default = 0 WHERE project_id = ?1",
            [project_id],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "UPDATE project_agent_profile_links SET is_default = 0 WHERE project_id = ?1",
            [project_id],
        )
        .map_err(db_error)?;
    for agent in agents {
        if agent.source_kind == "library" {
            connection
                .execute(
                    "INSERT INTO project_agent_profile_links(
                        project_id, profile_id, is_default, source_group_id, created_at
                     ) VALUES(?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(project_id, profile_id) DO UPDATE SET
                        is_default = excluded.is_default",
                    params![
                        project_id,
                        agent.source_id,
                        agent.is_default,
                        group_id,
                        now()
                    ],
                )
                .map_err(db_error)?;
        } else if agent.is_default {
            connection
                .execute(
                    "UPDATE agent_profiles SET is_default = 1 WHERE project_id = ?1 AND role = ?2",
                    params![project_id, agent.source_id],
                )
                .map_err(db_error)?;
        }
    }
    Ok(())
}

fn ensure_project_workspace_kind(connection: &Connection) -> Result<(), String> {
    let mut statement = connection
        .prepare("PRAGMA table_info(projects)")
        .map_err(db_error)?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    drop(statement);
    if !columns.iter().any(|column| column == "workspace_kind") {
        connection
            .execute(
                "ALTER TABLE projects ADD COLUMN workspace_kind TEXT NOT NULL DEFAULT 'git'",
                [],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_project_detached_column(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "projects")?;
    if !columns.iter().any(|column| column == "detached_at") {
        connection
            .execute("ALTER TABLE projects ADD COLUMN detached_at TEXT", [])
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_portable_memory_schema(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS project_memory_settings (
                project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
                enabled INTEGER NOT NULL DEFAULT 0,
                relative_path TEXT NOT NULL DEFAULT 'CNERD Analysis',
                state TEXT NOT NULL DEFAULT 'disabled',
                last_synced_at TEXT,
                error TEXT,
                manifest_sha256 TEXT
             );",
        )
        .map_err(db_error)?;
    let columns = table_columns(connection, "collaboration_runs")?;
    let settings_columns = table_columns(connection, "project_memory_settings")?;
    if !settings_columns
        .iter()
        .any(|column| column == "manifest_sha256")
    {
        connection
            .execute(
                "ALTER TABLE project_memory_settings ADD COLUMN manifest_sha256 TEXT",
                [],
            )
            .map_err(db_error)?;
    }
    let additions = [
        ("title", "TEXT NOT NULL DEFAULT ''"),
        (
            "parent_run_id",
            "TEXT REFERENCES collaboration_runs(id) ON DELETE SET NULL",
        ),
        ("continuation_brief", "TEXT"),
        ("portable_state", "TEXT NOT NULL DEFAULT 'disabled'"),
        ("portable_relative_path", "TEXT"),
        ("portable_content_sha256", "TEXT"),
        ("portable_synced_at", "TEXT"),
        ("portable_error", "TEXT"),
    ];
    for (name, definition) in additions {
        if !columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE collaboration_runs ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    connection
        .execute(
            "UPDATE collaboration_runs
             SET title = CASE
                WHEN TRIM(title) = '' THEN SUBSTR(REPLACE(objective, CHAR(10), ' '), 1, 80)
                ELSE title
             END",
            [],
        )
        .map_err(db_error)?;
    Ok(())
}

fn ensure_environment_schema(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS environments (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                workspace_path TEXT NOT NULL UNIQUE,
                base_commit TEXT,
                branch TEXT,
                state TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                archived_at TEXT,
                removed_at TEXT,
                last_error TEXT,
                UNIQUE(project_id, name)
             );
             CREATE INDEX IF NOT EXISTS environments_project_idx
                ON environments(project_id, state, created_at);
             CREATE UNIQUE INDEX IF NOT EXISTS environments_primary_project_idx
                ON environments(project_id) WHERE kind = 'primary';",
        )
        .map_err(db_error)?;
    let timestamp = now();
    connection
        .execute(
            "INSERT OR IGNORE INTO environments(
                id, project_id, name, kind, workspace_path, branch, state, created_at, updated_at
             )
             SELECT 'primary:' || id, id, 'Primary checkout', 'primary', workspace_path,
                    branch, 'ready', ?1, ?1
             FROM projects",
            [&timestamp],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "UPDATE environments
             SET workspace_path = (
                    SELECT workspace_path FROM projects WHERE projects.id = environments.project_id
                 ),
                 branch = (
                    SELECT branch FROM projects WHERE projects.id = environments.project_id
                 ),
                 updated_at = ?1,
                 state = CASE WHEN state = 'removed' THEN state ELSE 'ready' END
             WHERE kind = 'primary'",
            [&timestamp],
        )
        .map_err(db_error)?;
    Ok(())
}

fn backfill_primary_environment_indexes(connection: &Connection) -> Result<(), String> {
    connection
        .execute(
            "INSERT OR IGNORE INTO environment_indexes(
                environment_id, project_id, revision, indexed_at, total_files, total_bytes,
                truncated, files_json
             )
             SELECT e.id, p.project_id, p.revision, p.indexed_at, p.total_files, p.total_bytes,
                    p.truncated, p.files_json
             FROM project_indexes p
             JOIN environments e ON e.project_id = p.project_id AND e.kind = 'primary'",
            [],
        )
        .map_err(db_error)?;
    Ok(())
}

fn ensure_agent_group_schema(connection: &Connection) -> Result<(), String> {
    let group_columns = table_columns(connection, "agent_groups")?;
    for (name, definition) in [
        ("category", "TEXT NOT NULL DEFAULT 'Custom'"),
        ("portable_pack_id", "TEXT"),
        ("pack_version", "TEXT NOT NULL DEFAULT '1.0.0'"),
    ] {
        if !group_columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE agent_groups ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    let project_columns = table_columns(connection, "projects")?;
    let project_additions = [
        ("setup_state", "TEXT NOT NULL DEFAULT 'ready'"),
        ("primary_agent_group_id", "TEXT"),
        ("applied_agent_group_revision", "INTEGER"),
        ("applied_agent_group_snapshot", "TEXT"),
        ("skill_scope_mode", "TEXT NOT NULL DEFAULT 'legacy'"),
    ];
    for (name, definition) in project_additions {
        if !project_columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE projects ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    let link_columns = table_columns(connection, "project_agent_profile_links")?;
    for (name, definition) in [
        ("source_group_id", "TEXT"),
        ("attachment_mode", "TEXT NOT NULL DEFAULT 'link'"),
        ("destination_path", "TEXT"),
        ("source_fingerprint", "TEXT"),
    ] {
        if !link_columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!(
                        "ALTER TABLE project_agent_profile_links ADD COLUMN {name} {definition}"
                    ),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    Ok(())
}

fn seed_software_development_group(connection: &Connection) -> Result<(), String> {
    let timestamp = now();
    connection
        .execute(
            "INSERT OR IGNORE INTO agent_groups(
                id, slug, name, description, kind, state, revision, software_delivery,
                created_at, updated_at
             ) VALUES(?1, 'software-development', 'Software Development',
                'Plan, build, review, and test software with the protected CNERD team.',
                'builtin', 'active', 1, 1, ?2, ?2)",
            params![SOFTWARE_DEVELOPMENT_GROUP_ID, timestamp],
        )
        .map_err(db_error)?;
    for (position, role) in ["architect", "builder", "reviewer", "tester"]
        .into_iter()
        .enumerate()
    {
        connection
            .execute(
                "INSERT OR IGNORE INTO agent_group_agents(
                    group_id, source_kind, source_id, position, is_default
                 ) VALUES(?1, 'builtin-role', ?2, ?3, ?4)",
                params![
                    SOFTWARE_DEVELOPMENT_GROUP_ID,
                    role,
                    position as i64,
                    role == "builder"
                ],
            )
            .map_err(db_error)?;
    }
    connection
        .execute(
            "INSERT OR IGNORE INTO agent_group_skills(group_id, skill_id, position)
             VALUES(?1, 'cnerd:skill:common-sense-ui', 0)",
            [SOFTWARE_DEVELOPMENT_GROUP_ID],
        )
        .map_err(db_error)?;
    Ok(())
}

fn migrate_existing_projects_to_software_group(connection: &Connection) -> Result<(), String> {
    let project_ids = {
        let mut statement = connection
            .prepare(
                "SELECT id FROM projects
                 WHERE primary_agent_group_id IS NULL AND setup_state = 'ready'
                   AND skill_scope_mode = 'legacy'",
            )
            .map_err(db_error)?;
        statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?
    };
    for project_id in project_ids {
        ensure_default_agent_profiles(connection, &project_id)?;
        connection
            .execute(
                "UPDATE projects
                 SET primary_agent_group_id = ?2, applied_agent_group_revision = 1,
                     applied_agent_group_snapshot = ?3, skill_scope_mode = 'legacy'
                 WHERE id = ?1",
                params![
                    project_id,
                    SOFTWARE_DEVELOPMENT_GROUP_ID,
                    r#"{"groupId":"cnerd:agent-group:software-development","revision":1,"legacy":true}"#
                ],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_agent_profile_management_columns(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "agent_profiles")?;
    let additions = [
        ("kind", "TEXT NOT NULL DEFAULT 'builtin'"),
        ("state", "TEXT NOT NULL DEFAULT 'active'"),
        ("base_role", "TEXT"),
        ("base_instructions", "TEXT NOT NULL DEFAULT ''"),
        ("additional_instructions", "TEXT NOT NULL DEFAULT ''"),
        ("revision", "INTEGER NOT NULL DEFAULT 1"),
    ];
    for (name, definition) in additions {
        if !columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE agent_profiles ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    connection
        .execute(
            "UPDATE agent_profiles
             SET kind = 'builtin', state = 'active', base_role = role,
                 base_instructions = CASE WHEN base_instructions = '' THEN instructions ELSE base_instructions END,
                 additional_instructions = COALESCE(additional_instructions, ''),
                 revision = CASE WHEN revision < 1 THEN 1 ELSE revision END
             WHERE role IN ('architect', 'builder', 'reviewer', 'tester')",
            [],
        )
        .map_err(db_error)?;
    Ok(())
}

fn ensure_agent_execution_target_columns(connection: &Connection) -> Result<(), String> {
    let default_target = serde_json::to_string(&AgentExecutionTarget::default())
        .map_err(|error| format!("Default execution target could not be encoded: {error}"))?;
    for table in ["agent_profiles", "agent_profile_library"] {
        let columns = table_columns(connection, table)?;
        if !columns
            .iter()
            .any(|column| column == "default_execution_target_json")
        {
            connection
                .execute(
                    &format!(
                        "ALTER TABLE {table} ADD COLUMN default_execution_target_json TEXT NOT NULL DEFAULT '{{}}'"
                    ),
                    [],
                )
                .map_err(db_error)?;
        }
        connection
            .execute(
                &format!(
                    "UPDATE {table} SET default_execution_target_json = ?1
                     WHERE default_execution_target_json IS NULL
                        OR default_execution_target_json = ''
                        OR default_execution_target_json = '{{}}'"
                ),
                [&default_target],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn migrate_custom_profiles_to_library(connection: &Connection) -> Result<(), String> {
    type LegacyCustomProfile = (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        i64,
        i64,
        i64,
        i64,
        bool,
        i64,
        String,
        String,
    );

    let profiles = {
        let mut statement = connection
            .prepare(
                "SELECT id, project_id, role, state, name, description, instructions,
                        sandbox_mode, context_file_limit, context_token_budget, run_seconds,
                        tool_call_limit, is_default, revision, created_at, updated_at
                 FROM agent_profiles WHERE kind = 'custom'",
            )
            .map_err(db_error)?;
        statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                    row.get(11)?,
                    row.get(12)?,
                    row.get(13)?,
                    row.get(14)?,
                    row.get(15)?,
                ))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<LegacyCustomProfile>, _>>()
            .map_err(db_error)?
    };

    for profile in profiles {
        connection
            .execute(
                "INSERT OR IGNORE INTO agent_profile_library(
                    id, role, state, name, description, instructions, sandbox_mode,
                    context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                    revision, created_at, updated_at
                 ) VALUES(?1, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?14, ?15, ?16)",
                params![
                    profile.0, profile.1, profile.2, profile.3, profile.4, profile.5, profile.6,
                    profile.7, profile.8, profile.9, profile.10, profile.11, profile.12,
                    profile.13, profile.14, profile.15,
                ],
            )
            .map_err(db_error)?;
        connection
            .execute(
                "INSERT OR IGNORE INTO project_agent_profile_links(
                    project_id, profile_id, is_default, created_at
                 ) VALUES(?1, ?2, ?3, ?4)",
                params![profile.1, profile.0, profile.12, profile.14],
            )
            .map_err(db_error)?;
    }
    connection
        .execute("DELETE FROM agent_profiles WHERE kind = 'custom'", [])
        .map_err(db_error)?;
    Ok(())
}

fn ensure_agent_session_profile_columns(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "agent_sessions")?;
    let additions = [
        ("agent_profile_id", "TEXT"),
        ("agent_profile_name", "TEXT NOT NULL DEFAULT 'General'"),
        ("agent_profile_role", "TEXT NOT NULL DEFAULT 'general'"),
        ("agent_profile_description", "TEXT NOT NULL DEFAULT ''"),
        ("agent_profile_instructions", "TEXT NOT NULL DEFAULT ''"),
        ("available_skills_json", "TEXT NOT NULL DEFAULT '[]'"),
        ("routing_lock_json", "TEXT"),
        ("sandbox_mode", "TEXT NOT NULL DEFAULT 'workspace-write'"),
        ("context_file_limit", "INTEGER NOT NULL DEFAULT 8"),
        ("context_token_budget", "INTEGER NOT NULL DEFAULT 24000"),
        ("run_seconds", "INTEGER NOT NULL DEFAULT 1800"),
        ("tool_call_limit", "INTEGER NOT NULL DEFAULT 50"),
    ];
    for (name, definition) in additions {
        if !columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE agent_sessions ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    Ok(())
}

fn ensure_agent_session_execution_columns(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "agent_sessions")?;
    let additions = [
        ("execution_target_json", "TEXT NOT NULL DEFAULT '{}'"),
        ("workflow_run_id", "TEXT"),
        ("workflow_participant_id", "TEXT"),
    ];
    for (name, definition) in additions {
        if !columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE agent_sessions ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    let default_target = serde_json::to_string(&AgentExecutionTarget::default())
        .map_err(|error| format!("Default execution target could not be encoded: {error}"))?;
    connection
        .execute(
            "UPDATE agent_sessions SET execution_target_json = ?1
             WHERE execution_target_json IS NULL OR execution_target_json = '' OR execution_target_json = '{}'",
            [&default_target],
        )
        .map_err(db_error)?;
    Ok(())
}

fn ensure_agent_session_permission_columns(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "agent_sessions")?;
    let additions = [
        ("environment_id", "TEXT NOT NULL DEFAULT ''"),
        (
            "requested_sandbox_mode",
            "TEXT NOT NULL DEFAULT 'workspace-write'",
        ),
        (
            "machine_permission_ceiling",
            "TEXT NOT NULL DEFAULT 'workspace-write'",
        ),
        ("approval_mode", "TEXT NOT NULL DEFAULT 'manual'"),
        ("escalation_policy", "TEXT NOT NULL DEFAULT 'ask'"),
        ("permission_clamp_reason", "TEXT"),
    ];
    for (name, definition) in additions {
        if !columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE agent_sessions ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    connection
        .execute(
            "UPDATE agent_sessions
             SET environment_id = 'primary:' || project_id
             WHERE environment_id IS NULL OR environment_id = ''",
            [],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "UPDATE agent_sessions
             SET requested_sandbox_mode = sandbox_mode
             WHERE requested_sandbox_mode IS NULL OR requested_sandbox_mode = ''",
            [],
        )
        .map_err(db_error)?;
    Ok(())
}

fn ensure_execution_environment_columns(connection: &Connection) -> Result<(), String> {
    for table in [
        "delivery_workflows",
        "collaboration_runs",
        "scheduled_workflows",
        "scheduled_workflow_runs",
    ] {
        let columns = table_columns(connection, table)?;
        if !columns.iter().any(|column| column == "environment_id") {
            connection
                .execute(
                    &format!(
                        "ALTER TABLE {table} ADD COLUMN environment_id TEXT NOT NULL DEFAULT ''"
                    ),
                    [],
                )
                .map_err(db_error)?;
        }
        connection
            .execute(
                &format!(
                    "UPDATE {table} SET environment_id = 'primary:' || project_id
                     WHERE environment_id IS NULL OR environment_id = ''"
                ),
                [],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_approval_resolution_columns(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "approvals")?;
    for (name, definition) in [
        ("resolution_source", "TEXT"),
        ("resolution_rule", "TEXT"),
        ("resolution_reason", "TEXT"),
        ("session_id", "TEXT NOT NULL DEFAULT ''"),
        ("effective_sandbox_mode", "TEXT NOT NULL DEFAULT ''"),
    ] {
        if !columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE approvals ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    connection
        .execute(
            "UPDATE approvals
             SET session_id = COALESCE(
                 (SELECT tr.session_id FROM task_runs tr WHERE tr.id = approvals.run_id),
                 session_id
             )
             WHERE session_id IS NULL OR session_id = ''",
            [],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "UPDATE approvals
             SET effective_sandbox_mode = COALESCE(
                 (SELECT s.sandbox_mode FROM task_runs tr
                  JOIN agent_sessions s ON s.id = tr.session_id
                  WHERE tr.id = approvals.run_id),
                 'read-only'
             )
             WHERE effective_sandbox_mode IS NULL OR effective_sandbox_mode = ''",
            [],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "UPDATE approvals
             SET state = 'cancelled', resolved_at = COALESCE(resolved_at, ?1),
                 resolution_rule = COALESCE(resolution_rule, 'legacy_request_identity'),
                 resolution_reason = COALESCE(
                    resolution_reason,
                    'This pending approval used an ambiguous legacy request identifier and was made non-actionable.'
                 )
             WHERE state = 'pending' AND provider_request_id NOT LIKE 'json:%'",
            [now()],
        )
        .map_err(db_error)?;
    Ok(())
}

fn ensure_prompt_intelligence_columns(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "task_runs")?;
    let additions = [
        ("assembled_prompt", "TEXT"),
        ("applied_skills_json", "TEXT NOT NULL DEFAULT '[]'"),
        ("skill_check_enabled", "INTEGER NOT NULL DEFAULT 1"),
    ];
    for (name, definition) in additions {
        if !columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE task_runs ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    Ok(())
}

fn ensure_task_run_web_research_column(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "task_runs")?;
    if !columns.iter().any(|column| column == "web_research_mode") {
        connection
            .execute(
                "ALTER TABLE task_runs ADD COLUMN web_research_mode TEXT NOT NULL DEFAULT 'disabled'",
                [],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_agent_session_archive_column(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "agent_sessions")?;
    if !columns.iter().any(|column| column == "archived_at") {
        connection
            .execute("ALTER TABLE agent_sessions ADD COLUMN archived_at TEXT", [])
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_task_run_attachment_column(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "task_runs")?;
    if !columns.iter().any(|column| column == "attachments_json") {
        connection
            .execute(
                "ALTER TABLE task_runs ADD COLUMN attachments_json TEXT NOT NULL DEFAULT '[]'",
                [],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_task_run_purpose_column(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "task_runs")?;
    if !columns.iter().any(|column| column == "run_purpose") {
        connection
            .execute(
                "ALTER TABLE task_runs ADD COLUMN run_purpose TEXT NOT NULL DEFAULT 'standard'",
                [],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_workflow_step_auto_continue_column(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "workflow_steps")?;
    if !columns.iter().any(|column| column == "auto_continue") {
        connection
            .execute(
                "ALTER TABLE workflow_steps ADD COLUMN auto_continue INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn ensure_scheduled_workflow_approval_policy(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "scheduled_workflows")?;
    if !columns.iter().any(|column| column == "approval_policy") {
        connection
            .execute(
                "ALTER TABLE scheduled_workflows ADD COLUMN approval_policy TEXT NOT NULL DEFAULT 'manual'",
                [],
            )
            .map_err(db_error)?;
    }
    connection
        .execute(
            "UPDATE scheduled_workflows SET approval_policy = 'manual'
             WHERE approval_policy NOT IN ('manual', 'yolo')",
            [],
        )
        .map_err(db_error)?;
    Ok(())
}

fn ensure_usage_accounting_columns(connection: &Connection) -> Result<(), String> {
    let columns = table_columns(connection, "usage_records")?;
    let additions = [
        ("cache_write_tokens", "INTEGER"),
        ("reasoning_output_tokens", "INTEGER"),
        ("total_tokens", "INTEGER"),
        ("accounting_scope", "TEXT NOT NULL DEFAULT 'legacy'"),
        ("accounting_version", "TEXT NOT NULL DEFAULT '1'"),
        ("calculated_cost_usd_micros", "INTEGER"),
        ("provider_cost_usd_micros", "INTEGER"),
        ("provider_credits_micros", "INTEGER"),
        ("routing_savings_usd_micros", "INTEGER"),
        ("cache_savings_usd_micros", "INTEGER"),
        ("cost_source", "TEXT NOT NULL DEFAULT 'legacy'"),
        ("rate_card_version", "TEXT"),
        ("finalization_state", "TEXT NOT NULL DEFAULT 'legacy'"),
        ("updated_at", "TEXT"),
    ];
    for (name, definition) in additions {
        if !columns.iter().any(|column| column == name) {
            connection
                .execute(
                    &format!("ALTER TABLE usage_records ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(db_error)?;
        }
    }
    Ok(())
}

fn backfill_last_turn_usage(connection: &Connection) -> Result<(), String> {
    let records = {
        let mut statement = connection
            .prepare(
                "SELECT run_id, metadata FROM usage_records
                 WHERE accounting_scope = 'legacy' AND metadata <> '{}'",
            )
            .map_err(db_error)?;
        statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?
    };
    for (run_id, metadata) in records {
        let Ok(metadata) = serde_json::from_str::<Value>(&metadata) else {
            continue;
        };
        let Some(last) = metadata.get("last") else {
            continue;
        };
        let input_tokens = last.get("inputTokens").and_then(Value::as_i64);
        let output_tokens = last.get("outputTokens").and_then(Value::as_i64);
        let total_tokens = last
            .get("totalTokens")
            .and_then(Value::as_i64)
            .or_else(|| Some(input_tokens?.saturating_add(output_tokens?)));
        connection
            .execute(
                "UPDATE usage_records
                 SET input_tokens = ?2, output_tokens = ?3, cached_tokens = ?4,
                     cache_write_tokens = ?5, reasoning_output_tokens = ?6,
                     total_tokens = ?7, accounting_scope = 'turn-last',
                     accounting_version = '1', cost_source = 'unavailable',
                     finalization_state = 'historical', updated_at = ?8
                 WHERE run_id = ?1",
                params![
                    run_id,
                    input_tokens,
                    output_tokens,
                    last.get("cachedInputTokens").and_then(Value::as_i64),
                    last.get("cacheWriteInputTokens").and_then(Value::as_i64),
                    last.get("reasoningOutputTokens").and_then(Value::as_i64),
                    total_tokens,
                    now()
                ],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

fn table_columns(connection: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(db_error)?;
    statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)
}

fn ensure_default_agent_profiles(connection: &Connection, project_id: &str) -> Result<(), String> {
    let timestamp = now();
    for profile in agent_profiles::defaults() {
        connection
            .execute(
                "INSERT INTO agent_profiles(
                    id, project_id, role, kind, state, base_role, name, description,
                    base_instructions, additional_instructions, instructions, sandbox_mode,
                    context_file_limit, context_token_budget, run_seconds, tool_call_limit,
                    is_default, revision, created_at, updated_at
                 ) VALUES(?1, ?2, ?3, 'builtin', 'active', ?3, ?4, ?5, ?6, '', ?6,
                          ?7, ?8, ?9, ?10, ?11, ?12, 1, ?13, ?13)
                 ON CONFLICT(project_id, role) DO NOTHING",
                params![
                    Uuid::new_v4().to_string(),
                    project_id,
                    profile.role,
                    profile.name,
                    profile.description,
                    profile.instructions,
                    profile.sandbox_mode,
                    profile.context_file_limit,
                    profile.context_token_budget,
                    profile.run_seconds,
                    profile.tool_call_limit,
                    profile.is_default,
                    timestamp
                ],
            )
            .map_err(db_error)?;

        if let (Some(legacy_instructions), Some(legacy_description)) = (
            agent_profiles::legacy_base_instructions_for_role(profile.role),
            agent_profiles::legacy_description_for_role(profile.role),
        ) {
            connection
                .execute(
                    "UPDATE agent_profiles
                     SET description = CASE WHEN description = ?4 THEN ?5 ELSE description END,
                         base_instructions = ?6,
                         instructions = ?6 || CASE
                            WHEN trim(additional_instructions) = '' THEN ''
                            ELSE '\n\nProject customization:\n' || trim(additional_instructions)
                         END,
                         revision = revision + 1,
                         updated_at = ?7
                     WHERE project_id = ?1 AND role = ?2 AND kind = 'builtin'
                       AND base_instructions = ?3",
                    params![
                        project_id,
                        profile.role,
                        legacy_instructions,
                        legacy_description,
                        profile.description,
                        profile.instructions,
                        timestamp
                    ],
                )
                .map_err(db_error)?;
        }
    }
    let default_count: i64 = connection
        .query_row(
            "SELECT
                (SELECT COUNT(*) FROM agent_profiles
                 WHERE project_id = ?1 AND is_default = 1) +
                (SELECT COUNT(*) FROM project_agent_profile_links
                 WHERE project_id = ?1 AND is_default = 1)",
            [project_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if default_count == 0 {
        connection
            .execute(
                "UPDATE agent_profiles SET is_default = 1, updated_at = ?2
                 WHERE project_id = ?1 AND role = 'builder'",
                params![project_id, timestamp],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

/// A database holding one running run, for tests of recorded runtime events.
#[cfg(test)]
pub(crate) fn running_run_fixture(
    provider_id: &str,
) -> (std::path::PathBuf, Database, AgentSession, String) {
    let root = std::env::temp_dir().join(format!("cnerd-runtime-events-{}", Uuid::new_v4()));
    let workspace = root.join("workspace");
    fs::create_dir_all(&workspace).expect("create runtime event fixture");
    let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
    let project = database
        .upsert_project(&WorkspaceStatus {
            name: "Runtime event fixture".into(),
            workspace_path: workspace.to_string_lossy().into(),
            workspace_kind: "folder".into(),
            branch: "local".into(),
            is_dirty: false,
        })
        .expect("create project");
    let now = now();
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
        updated_at: now.clone(),
    };
    let session = database
        .create_session(&project.id, provider_id, "thread-fixture", &profile, &[])
        .expect("create session");
    let run_id = Uuid::new_v4().to_string();
    database
        .lock()
        .expect("lock database")
        .execute(
            "INSERT INTO task_runs(id, session_id, prompt, state, started_at)
             VALUES(?1, ?2, 'Fixture task', 'running', ?3)",
            params![run_id, session.id, now],
        )
        .expect("create run");
    (root, database, session, run_id)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::core::CollaborationParticipantInput;

    fn use_software_group(database: &Database, project_id: &str) {
        let preview = database
            .preview_agent_group_application(project_id, SOFTWARE_DEVELOPMENT_GROUP_ID)
            .expect("preview Software Development group");
        database
            .commit_agent_group_application(
                project_id,
                SOFTWARE_DEVELOPMENT_GROUP_ID,
                &preview.preview_fingerprint,
                r#"{"groupId":"cnerd:agent-group:software-development","revision":1}"#,
                &[],
                &[],
            )
            .expect("apply Software Development group");
    }

    #[test]
    fn context_indexes_are_isolated_by_environment() {
        let root = std::env::temp_dir().join(format!("cnerd-indexes-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create index fixture");
        let primary_path = root.join("primary");
        let managed_path = root.join("managed");
        fs::create_dir_all(&primary_path).expect("create primary path");
        fs::create_dir_all(&managed_path).expect("create managed path");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: primary_path.to_string_lossy().to_string(),
                workspace_kind: "git".to_string(),
                branch: "main".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        let primary = database
            .primary_environment(&project.id)
            .expect("load primary environment");
        let timestamp = now();
        let managed = Environment {
            id: format!("managed:{}", Uuid::new_v4()),
            project_id: project.id.clone(),
            name: "Managed".to_string(),
            kind: EnvironmentKind::ManagedWorktree,
            workspace_path: managed_path.to_string_lossy().to_string(),
            base_commit: Some("0123456789abcdef".to_string()),
            branch: Some("cnerd/managed".to_string()),
            state: EnvironmentState::Ready,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            archived_at: None,
            removed_at: None,
            last_error: None,
        };
        database
            .insert_environment(&managed)
            .expect("insert managed environment");

        for (environment_id, revision) in [
            (primary.id.as_str(), "primary-revision"),
            (managed.id.as_str(), "managed-revision"),
        ] {
            database
                .save_context_index(
                    environment_id,
                    &ContextIndex {
                        project_id: project.id.clone(),
                        revision: revision.to_string(),
                        indexed_at: "2026-09-02T00:00:00Z".to_string(),
                        total_files: 0,
                        total_bytes: 0,
                        truncated: false,
                        files: Vec::new(),
                    },
                )
                .expect("save environment index");
        }
        assert_eq!(
            database
                .context_index(&primary.id)
                .expect("load primary index")
                .expect("primary index")
                .revision,
            "primary-revision"
        );
        assert_eq!(
            database
                .context_index(&managed.id)
                .expect("load managed index")
                .expect("managed index")
                .revision,
            "managed-revision"
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove index fixture");
    }

    #[test]
    fn approval_resolution_is_single_winner_and_records_session_policy() {
        let root = std::env::temp_dir().join(format!("cnerd-approval-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create approval fixture");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("profile");
        let session = database
            .create_session_with_environment_target(
                &project.id,
                "codex",
                "thread-approval",
                &profile,
                &[],
                &profile.default_execution_target,
                None,
                None,
                None,
                ApprovalMode::AutoSafe,
                None,
            )
            .expect("create approval session");
        let run_id = Uuid::new_v4().to_string();
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "INSERT INTO task_runs(id, session_id, prompt, state, started_at)
                     VALUES(?1, ?2, 'Inspect', 'running', ?3)",
                    params![run_id, session.id, now()],
                )
                .expect("create run");
        }
        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "id": 17,
                    "method": "item/commandExecution/requestApproval",
                    "params": { "command": "git status", "cwd": root }
                }),
            )
            .expect("record approval request");
        let pending = database
            .run_history(&run_id)
            .expect("pending history")
            .approvals;
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].session_id, session.id);
        assert_eq!(pending[0].effective_sandbox_mode, session.sandbox_mode);
        database
            .resolve_approval_with_metadata(
                &run_id,
                &json!(17),
                "approved",
                ApprovalResolutionSource::AutoSafe,
                Some("read_only_git"),
                Some("Verified by native policy."),
            )
            .expect("first resolver wins");
        assert!(
            database
                .resolve_approval_with_metadata(
                    &run_id,
                    &json!(17),
                    "rejected",
                    ApprovalResolutionSource::ManualCli,
                    Some("human_cli"),
                    Some("late response"),
                )
                .is_err(),
            "a second resolver must not overwrite the first decision"
        );
        let resolved = database
            .run_history(&run_id)
            .expect("resolved history")
            .approvals;
        assert_eq!(resolved[0].state, "approved");
        assert_eq!(
            resolved[0].resolution_source,
            Some(ApprovalResolutionSource::AutoSafe)
        );
        assert_eq!(
            resolved[0].resolution_rule.as_deref(),
            Some("read_only_git")
        );

        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "id": 17,
                    "method": "item/commandExecution/requestApproval",
                    "params": { "command": "git status --short", "cwd": root }
                }),
            )
            .expect("record duplicate resolved request");
        let duplicate = database
            .run_history(&run_id)
            .expect("history after duplicate request")
            .approvals;
        assert_eq!(duplicate.len(), 1);
        assert_eq!(duplicate[0].state, "approved");
        assert_eq!(duplicate[0].provider_request_id, "json:17");

        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "id": "17",
                    "method": "item/fileChange/requestApproval",
                    "params": { "reason": "Edit fixture", "grantRoot": root }
                }),
            )
            .expect("record text request id separately");
        let typed = database
            .run_history(&run_id)
            .expect("typed request history")
            .approvals;
        assert_eq!(typed.len(), 2);
        assert!(typed.iter().any(|approval| {
            approval.provider_request_id == "json:\"17\"" && approval.state == "pending"
        }));
        database
            .resolve_approval_with_metadata(
                &run_id,
                &json!("17"),
                "rejected",
                ApprovalResolutionSource::ManualUi,
                Some("human_ui"),
                Some("separate text identifier"),
            )
            .expect("resolve text request independently");
        assert_eq!(
            provider_request_value("json:\"17\"").expect("decode typed request"),
            json!("17")
        );
        assert!(provider_request_value("17").is_err());
        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "method": "serverRequest/resolved",
                    "params": { "threadId": "thread-approval", "requestId": 17 }
                }),
            )
            .expect("record provider resolution for known decision");
        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "id": 19,
                    "method": "item/commandExecution/requestApproval",
                    "params": { "command": "git status --short", "cwd": root }
                }),
            )
            .expect("record provider-resolved pending request");
        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "method": "serverRequest/resolved",
                    "params": { "threadId": "thread-approval", "requestId": 19 }
                }),
            )
            .expect("resolve without inventing verdict");
        let provider_resolved = database
            .run_history(&run_id)
            .expect("provider resolution history")
            .approvals;
        assert!(provider_resolved.iter().any(|approval| {
            approval.provider_request_id == "json:17" && approval.state == "approved"
        }));
        assert!(provider_resolved.iter().any(|approval| {
            approval.provider_request_id == "json:19"
                && approval.state == "cancelled"
                && approval.resolution_rule.as_deref() == Some("provider_resolved")
        }));

        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "id": 23,
                    "method": "item/commandExecution/requestApproval",
                    "params": { "command": "git status", "cwd": root }
                }),
            )
            .expect("record approval to emulate a legacy identifier");
        {
            let connection = database.lock().expect("lock approval migration fixture");
            connection
                .execute(
                    "UPDATE approvals SET provider_request_id = '23'
                     WHERE run_id = ?1 AND provider_request_id = 'json:23'",
                    [&run_id],
                )
                .expect("replace typed identity with legacy value");
            ensure_approval_resolution_columns(&connection)
                .expect("migrate ambiguous legacy approval");
        }
        let migrated_legacy = database
            .run_history(&run_id)
            .expect("history after legacy migration")
            .approvals;
        assert!(migrated_legacy.iter().any(|approval| {
            approval.provider_request_id == "23"
                && approval.state == "cancelled"
                && approval.resolution_rule.as_deref() == Some("legacy_request_identity")
        }));

        database
            .mark_approval_delivery_uncertain(
                &run_id,
                &json!(17),
                "Provider delivery could not be confirmed.",
            )
            .expect("record uncertain provider delivery");
        let uncertain = database
            .run_history(&run_id)
            .expect("uncertain history")
            .approvals;
        let uncertain_numeric = uncertain
            .iter()
            .find(|approval| approval.provider_request_id == "json:17")
            .expect("numeric request retained");
        assert_eq!(uncertain_numeric.state, "delivery_uncertain");
        assert_eq!(
            uncertain_numeric.resolution_reason.as_deref(),
            Some("Provider delivery could not be confirmed.")
        );

        let cancelled_run_id = Uuid::new_v4().to_string();
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "INSERT INTO task_runs(id, session_id, prompt, state, started_at)
                     VALUES(?1, ?2, 'Cancel', 'running', ?3)",
                    params![cancelled_run_id, session.id, now()],
                )
                .expect("create cancellable run");
        }
        database
            .record_runtime_message(
                &cancelled_run_id,
                &json!({
                    "id": 18,
                    "method": "item/commandExecution/requestApproval",
                    "params": { "command": "sleep 30", "cwd": root }
                }),
            )
            .expect("record pending approval");
        database
            .mark_run_cancelled(&cancelled_run_id, "Cancelled in test.")
            .expect("cancel run");
        let cancelled = database
            .run_history(&cancelled_run_id)
            .expect("cancelled history");
        assert_eq!(cancelled.run.state, "cancelled");
        assert_eq!(cancelled.approvals[0].state, "cancelled");
        assert_eq!(
            cancelled.approvals[0].resolution_rule.as_deref(),
            Some("run_terminal")
        );
        assert!(
            database
                .resolve_approval_with_metadata(
                    &cancelled_run_id,
                    &json!(18),
                    "approved",
                    ApprovalResolutionSource::ManualCli,
                    Some("human_cli"),
                    Some("late approval"),
                )
                .is_err(),
            "a cancelled run must not leave an actionable approval"
        );
        database
            .record_runtime_message(
                &cancelled_run_id,
                &json!({
                    "id": 19,
                    "method": "item/commandExecution/requestApproval",
                    "params": { "command": "git status", "cwd": root }
                }),
            )
            .expect("record late provider event");
        assert_eq!(
            database
                .run_history(&cancelled_run_id)
                .expect("history after late provider event")
                .approvals
                .len(),
            1,
            "terminal runs must not create new pending approvals"
        );

        let legacy_failed_run_id = Uuid::new_v4().to_string();
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "INSERT INTO task_runs(id, session_id, prompt, state, started_at)
                     VALUES(?1, ?2, 'Legacy failure', 'running', ?3)",
                    params![legacy_failed_run_id, session.id, now()],
                )
                .expect("create legacy failed run");
        }
        database
            .record_runtime_message(
                &legacy_failed_run_id,
                &json!({
                    "id": 20,
                    "method": "item/commandExecution/requestApproval",
                    "params": { "command": "git status", "cwd": root }
                }),
            )
            .expect("record legacy pending approval");
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "UPDATE task_runs SET state = 'failed' WHERE id = ?1",
                    [&legacy_failed_run_id],
                )
                .expect("simulate legacy terminal-state mismatch");
        }
        database
            .recover_abandoned_runtimes()
            .expect("repair terminal approvals");
        assert_eq!(
            database
                .run_history(&legacy_failed_run_id)
                .expect("load repaired legacy approval")
                .approvals[0]
                .state,
            "cancelled"
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove approval fixture");
    }

    #[test]
    fn live_project_limit_defaults_validates_and_persists() {
        let root = std::env::temp_dir().join(format!("cnerd-live-limit-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database_path = root.join("history.sqlite3");
        let database = Database::open(&database_path).expect("open fixture database");

        assert_eq!(
            database.max_live_sessions().expect("load default limit"),
            DEFAULT_MAX_LIVE_SESSIONS
        );
        assert!(database.set_max_live_sessions(0).is_err());
        assert!(database.set_max_live_sessions(6).is_err());
        database
            .set_max_live_sessions(5)
            .expect("save valid live-project limit");
        drop(database);

        let reopened = Database::open(&database_path).expect("reopen fixture database");
        assert_eq!(reopened.max_live_sessions().expect("load saved limit"), 5);
        {
            let connection = reopened.lock().expect("lock fixture database");
            connection
                .execute(
                    "UPDATE settings SET value = 'invalid' WHERE key = ?1",
                    [MAX_LIVE_SESSIONS_SETTING],
                )
                .expect("corrupt fixture setting");
        }
        assert_eq!(
            reopened.max_live_sessions().expect("recover invalid limit"),
            DEFAULT_MAX_LIVE_SESSIONS
        );

        drop(reopened);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn session_permission_snapshots_clamp_and_never_broaden_retroactively() {
        let root = std::env::temp_dir().join(format!("cnerd-permission-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create permission fixture");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Permission fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load writer profile");
        assert_eq!(profile.sandbox_mode, agent_profiles::WORKSPACE_WRITE);

        database
            .set_machine_permission_ceiling(SandboxLevel::ReadOnly)
            .expect("lower machine ceiling");
        let clamped = database
            .create_session_with_environment_target(
                &project.id,
                "codex",
                "thread-clamped",
                &profile,
                &[],
                &profile.default_execution_target,
                None,
                None,
                None,
                ApprovalMode::AutoSafe,
                None,
            )
            .expect("create clamped session");
        assert_eq!(clamped.requested_sandbox_mode, SandboxLevel::WorkspaceWrite);
        assert_eq!(clamped.machine_permission_ceiling, SandboxLevel::ReadOnly);
        assert_eq!(clamped.sandbox_mode, agent_profiles::READ_ONLY);
        assert!(clamped.permission_clamp_reason.is_some());

        database
            .set_machine_permission_ceiling(SandboxLevel::WorkspaceWrite)
            .expect("raise ceiling for future sessions");
        let broader = database
            .create_session_with_environment_target(
                &project.id,
                "codex",
                "thread-write",
                &profile,
                &[],
                &profile.default_execution_target,
                None,
                None,
                None,
                ApprovalMode::Manual,
                None,
            )
            .expect("create future workspace-write session");
        assert_eq!(broader.sandbox_mode, agent_profiles::WORKSPACE_WRITE);
        let local_target =
            providers::default_execution_target(providers::OPENAI_COMPATIBLE_PROVIDER_ID)
                .expect("build compatible target");
        let local = database
            .create_session_with_environment_target(
                &project.id,
                providers::OPENAI_COMPATIBLE_PROVIDER_ID,
                "thread-local",
                &profile,
                &[],
                &local_target,
                None,
                None,
                None,
                ApprovalMode::Manual,
                None,
            )
            .expect("create local-model session");
        assert_eq!(local.requested_sandbox_mode, SandboxLevel::WorkspaceWrite);
        assert_eq!(
            local.machine_permission_ceiling,
            SandboxLevel::WorkspaceWrite
        );
        assert_eq!(local.sandbox_mode, agent_profiles::READ_ONLY);
        assert!(
            local
                .permission_clamp_reason
                .as_deref()
                .is_some_and(|reason| reason.contains("OpenAI-compatible adapter"))
        );
        let updated = database
            .set_session_approval_mode(&broader.id, ApprovalMode::AutoSafe)
            .expect("enable auto-safe for the saved session");
        assert_eq!(updated.approval_mode, ApprovalMode::AutoSafe);
        assert_eq!(
            database
                .get_session(&clamped.id)
                .expect("reload clamped session")
                .sandbox_mode,
            agent_profiles::READ_ONLY,
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove permission fixture");
    }

    #[test]
    fn openai_compatible_connection_settings_survive_restart() {
        let root =
            std::env::temp_dir().join(format!("cnerd-compatible-provider-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create provider fixture");
        let database_path = root.join("history.sqlite3");
        let database = Database::open(&database_path).expect("open fixture database");
        assert_eq!(
            database
                .openai_compatible_connections()
                .expect("load empty connection"),
            Vec::new()
        );
        let saved = database
            .save_openai_compatible_connection(
                None,
                "ASUS GX10 · SparkInfer",
                "http://192.168.4.50:8000/v1",
            )
            .expect("save compatible connection");
        drop(database);

        let reopened = Database::open(&database_path).expect("reopen fixture database");
        assert_eq!(
            reopened
                .openai_compatible_connections()
                .expect("load compatible connection"),
            vec![saved.clone()]
        );
        let second = reopened
            .save_openai_compatible_connection(
                Some("openai-compatible-quinn"),
                "GX10 Quinn",
                "http://192.168.4.50:9000/v1",
            )
            .expect("save second compatible connection");
        assert_eq!(
            reopened
                .openai_compatible_connections()
                .expect("load multiple compatible connections"),
            vec![saved, second]
        );

        drop(reopened);
        fs::remove_dir_all(root).expect("remove provider fixture");
    }

    #[test]
    fn skill_library_roots_survive_restart_and_bootstrap() {
        let root =
            std::env::temp_dir().join(format!("cnerd-skill-library-roots-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database_path = root.join("history.sqlite3");
        let database = Database::open(&database_path).expect("open fixture database");
        database
            .save_skill_library_roots(&[
                "/tmp/shared-skills".to_string(),
                " /tmp/codex-skills ".to_string(),
                "/tmp/shared-skills".to_string(),
            ])
            .expect("save skill roots");
        drop(database);

        let reopened = Database::open(&database_path).expect("reopen fixture database");
        assert_eq!(
            reopened
                .bootstrap()
                .expect("bootstrap with roots")
                .skill_library_roots,
            vec![
                "/tmp/codex-skills".to_string(),
                "/tmp/shared-skills".to_string(),
            ]
        );

        drop(reopened);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn new_projects_remain_pending_without_software_profiles() {
        let root = std::env::temp_dir().join(format!("cnerd-pending-project-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Research workspace".into(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".into(),
                branch: "local".into(),
                is_dirty: false,
            })
            .expect("create pending project");
        assert_eq!(
            database
                .create_agent_group(&AgentGroupDraft {
                    name: "Incomplete legal group".into(),
                    description: "".into(),
                    agents: Vec::new(),
                    skill_ids: Vec::new(),
                    category: "Custom".into(),
                    pack_version: "1.0.0".into(),
                })
                .expect_err("purpose is required"),
            "Agent Teams need a purpose."
        );

        assert_eq!(project.setup_state, "setup-needed");
        assert_eq!(project.primary_agent_group_id, None);
        assert!(
            database
                .list_agent_profiles(&project.id)
                .expect("list profiles")
                .is_empty()
        );
        let architect = database
            .builtin_agent_profile_for_application(&project.id, agent_profiles::ARCHITECT)
            .expect("resolve pending built-in template");
        assert_eq!(architect.name, "Architect");
        assert_eq!(architect.project_id, project.id);
        assert!(
            database
                .list_agent_profiles(&project.id)
                .expect("template lookup remains non-mutating")
                .is_empty()
        );
        assert!(
            !database
                .project_supports_software_delivery(&project.id)
                .expect("check workflow capability")
        );
        assert!(
            database
                .create_delivery_workflow(&project.id, "Build it", 1)
                .is_err()
        );

        let software = database
            .get_agent_group(SOFTWARE_DEVELOPMENT_GROUP_ID)
            .expect("load built-in group");
        assert_eq!(software.kind, "builtin");
        assert_eq!(software.agents.len(), 4);
        assert_eq!(
            software
                .agents
                .iter()
                .find(|agent| agent.is_default)
                .map(|agent| agent.source_id.as_str()),
            Some("builder")
        );
        assert_eq!(
            software
                .skills
                .iter()
                .map(|skill| skill.skill_id.as_str())
                .collect::<Vec<_>>(),
            vec!["cnerd:skill:common-sense-ui"]
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn pending_project_can_continue_without_an_agent_team() {
        let root = std::env::temp_dir().join(format!("cnerd-teamless-project-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Plain chat workspace".into(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".into(),
                branch: "local".into(),
                is_dirty: false,
            })
            .expect("create pending project");

        let ready = database
            .continue_without_agent_group(&project.id)
            .expect("continue without a team");

        assert_eq!(ready.setup_state, "ready");
        assert_eq!(ready.primary_agent_group_id, None);
        assert_eq!(ready.applied_agent_group_revision, None);
        assert!(
            database
                .list_agent_profiles(&project.id)
                .expect("list profiles")
                .is_empty()
        );
        drop(database);
        let reopened = Database::open(&root.join("history.sqlite3")).expect("reopen fixture db");
        let preserved = reopened.get_project(&project.id).unwrap();
        assert!(preserved.primary_agent_group_id.is_none());
        assert_eq!(preserved.skill_scope_mode, "group");
        assert!(
            reopened
                .list_agent_profiles(&project.id)
                .unwrap()
                .is_empty()
        );
        drop(reopened);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn custom_group_revision_apply_and_manual_agent_preservation_are_bounded() {
        let root = std::env::temp_dir().join(format!("cnerd-custom-group-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Legal workspace".into(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".into(),
                branch: "local".into(),
                is_dirty: false,
            })
            .expect("create pending project");
        let lead = database
            .create_agent_profile(
                &project.id,
                "Legal Research Lead",
                "Coordinates legal research.",
                "Research the issue and separate sources from conclusions.",
                agent_profiles::READ_ONLY,
                6,
                12_000,
                600,
                20,
                &AgentExecutionTarget::default(),
            )
            .expect("create lead");
        let manual = database
            .create_agent_profile(
                &project.id,
                "Manual Specialist",
                "A manually linked specialist.",
                "Review the supplied evidence.",
                agent_profiles::READ_ONLY,
                4,
                8_000,
                600,
                12,
                &AgentExecutionTarget::default(),
            )
            .expect("create manual specialist");
        database
            .set_agent_profile_link(&project.id, &manual.id, true)
            .expect("link manual specialist");
        let draft = AgentGroupDraft {
            name: "Legal Research".into(),
            description: "A reusable legal research team.".into(),
            agents: vec![crate::core::AgentGroupDraftAgent {
                source_kind: "library".into(),
                source_id: lead.id.clone(),
                is_default: true,
            }],
            skill_ids: Vec::new(),
            category: "Custom".into(),
            pack_version: "1.0.0".into(),
        };
        let group = database.create_agent_group(&draft).expect("create group");
        assert!(group.valid);
        let stale = database
            .preview_agent_group_application(&project.id, &group.id)
            .expect("preview group");
        let revised = database
            .update_agent_group(&group.id, group.revision, &draft)
            .expect("revise group");
        assert_eq!(revised.revision, group.revision + 1);
        assert!(
            database
                .commit_agent_group_application(
                    &project.id,
                    &group.id,
                    &stale.preview_fingerprint,
                    "{}",
                    &[],
                    &[]
                )
                .is_err()
        );
        let preview = database
            .preview_agent_group_application(&project.id, &group.id)
            .expect("refresh preview");
        let ready = database
            .commit_agent_group_application(
                &project.id,
                &group.id,
                &preview.preview_fingerprint,
                "{}",
                &[],
                &[],
            )
            .expect("apply group");
        assert_eq!(ready.setup_state, "ready");
        let profiles = database
            .list_agent_profiles(&project.id)
            .expect("list applied profiles");
        assert!(
            profiles
                .iter()
                .any(|profile| profile.id == lead.id && profile.is_default)
        );
        assert!(profiles.iter().any(|profile| profile.id == manual.id));
        assert!(
            !database
                .project_supports_software_delivery(&project.id)
                .expect("check workflow capability")
        );
        assert!(
            database
                .archive_agent_group(SOFTWARE_DEVELOPMENT_GROUP_ID)
                .is_err()
        );
        assert!(database.delete_agent_group(&group.id).is_err());

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn existing_project_database_adds_workspace_kind_without_data_loss() {
        let root = std::env::temp_dir().join(format!("cnerd-migration-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database_path = root.join("history.sqlite3");
        let connection = Connection::open(&database_path).expect("open legacy fixture");
        connection
            .execute_batch(
                "CREATE TABLE projects (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    workspace_path TEXT NOT NULL UNIQUE,
                    branch TEXT NOT NULL,
                    is_dirty INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    default_provider_id TEXT NOT NULL
                 );
                 INSERT INTO projects VALUES (
                    'legacy', 'Legacy', '/tmp/legacy', 'main', 0,
                    '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'codex'
                 );
                 CREATE TABLE agent_sessions (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    provider_id TEXT NOT NULL,
                    provider_session_ref TEXT NOT NULL,
                    state TEXT NOT NULL,
                    started_at TEXT NOT NULL,
                    ended_at TEXT
                 );
                 INSERT INTO agent_sessions VALUES (
                    'legacy-session', 'legacy', 'codex', 'thread-legacy', 'ready',
                    '2026-01-01T00:00:00Z', NULL
                 );
                 CREATE TABLE project_indexes (
                    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
                    revision TEXT NOT NULL, indexed_at TEXT NOT NULL,
                    total_files INTEGER NOT NULL, total_bytes INTEGER NOT NULL,
                    truncated INTEGER NOT NULL DEFAULT 0, files_json TEXT NOT NULL
                 );
                 INSERT INTO project_indexes VALUES(
                    'legacy', 'legacy-index', '2026-01-01T00:00:00Z', 0, 0, 0, '[]'
                 );",
            )
            .expect("create legacy project schema");
        drop(connection);

        let database = Database::open(&database_path).expect("migrate legacy database");
        let project = database
            .get_project("legacy")
            .expect("restore legacy project");
        assert_eq!(project.workspace_kind, "git");
        assert_eq!(project.name, "Legacy");
        let sessions = database.list_sessions("legacy").expect("restore sessions");
        assert_eq!(sessions[0].agent_profile_name, "General");
        assert_eq!(sessions[0].sandbox_mode, "workspace-write");
        assert_eq!(
            sessions[0].requested_sandbox_mode,
            SandboxLevel::WorkspaceWrite
        );
        assert_eq!(
            sessions[0].machine_permission_ceiling,
            SandboxLevel::WorkspaceWrite
        );
        let environments = database
            .list_environments("legacy")
            .expect("backfill primary environment");
        assert_eq!(environments.len(), 1);
        assert_eq!(environments[0].kind, EnvironmentKind::Primary);
        assert_eq!(environments[0].workspace_path, "/tmp/legacy");
        assert_eq!(sessions[0].environment_id, environments[0].id);
        assert_eq!(
            database
                .context_index(&environments[0].id)
                .expect("load migrated index")
                .expect("migrated primary index")
                .revision,
            "legacy-index"
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn provider_identity_and_project_default_are_provider_neutral() {
        let root = std::env::temp_dir().join(format!("cnerd-provider-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let project = database
            .set_project_default_provider(&project.id, "fixture-adapter")
            .expect("set provider default");
        assert_eq!(project.default_provider_id, "fixture-adapter");

        let profile = database
            .default_agent_profile(&project.id)
            .expect("load default profile");
        let session = database
            .create_session(
                &project.id,
                "fixture-adapter",
                "provider-session",
                &profile,
                &[],
            )
            .expect("create provider-neutral session");
        assert_eq!(session.provider_id, "fixture-adapter");
        assert_eq!(session.provider_session_ref, "provider-session");

        let restored = database
            .list_sessions(&project.id)
            .expect("restore sessions");
        assert_eq!(restored[0].provider_id, "fixture-adapter");

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn collaboration_accepts_same_agent_across_providers_and_rejects_exact_duplicates() {
        let root = std::env::temp_dir().join(format!("cnerd-collaboration-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let codex_target = AgentExecutionTarget::default();
        let claude_target = AgentExecutionTarget {
            provider_id: "anthropic".to_string(),
            connection_id: "claude-cli".to_string(),
            model_policy: "auto".to_string(),
            model_id: None,
            reasoning_effort: None,
        };
        let request = crate::core::StartCollaborationRequest {
            project_id: project.id.clone(),
            environment_id: None,
            template_slug: "model-collaboration".to_string(),
            title: "Compare both results".to_string(),
            objective: "Compare both results".to_string(),
            parent_run_id: None,
            continuation_brief: None,
            attachment_paths: Vec::new(),
            participants: vec![
                CollaborationParticipantInput {
                    participant_id: "one".to_string(),
                    agent_profile_id: profile.id.clone(),
                    execution_target: codex_target.clone(),
                },
                CollaborationParticipantInput {
                    participant_id: "two".to_string(),
                    agent_profile_id: profile.id.clone(),
                    execution_target: claude_target,
                },
            ],
            finalizer_participant_id: None,
            review_rounds: 1,
            approval_policy: "manual".to_string(),
        };
        let run = database
            .create_collaboration_run(&request, "{}", "[]")
            .expect("create cross-provider collaboration");
        assert_eq!(run.participants.len(), 2);
        let legacy_session = database
            .create_session(
                &project.id,
                "codex",
                "legacy-workflow-session",
                &profile,
                &[],
            )
            .expect("create session without collaboration metadata");
        assert!(!database.is_workflow_session(&legacy_session.id).unwrap());
        database
            .update_collaboration_participant(
                &run.participants[0].id,
                "ready",
                Some(&legacy_session.id),
                None,
                0,
                None,
                false,
            )
            .expect("attach legacy participant session");
        assert!(database.is_workflow_session(&legacy_session.id).unwrap());
        assert!(
            matches!(crate::product_mode::guard_workflow_session(&database, &legacy_session.id),
            Err(error) if error == crate::product_mode::ADVANCED_REQUIRED)
        );
        assert_eq!(run.finalizer_participant_id.as_deref(), Some("one"));
        assert_eq!(run.timeline[0].event_type, "run-started");
        assert!(
            run.timeline
                .windows(2)
                .all(|events| events[0].sequence < events[1].sequence)
        );
        assert!(
            run.participants
                .iter()
                .all(|participant| participant.effective_sandbox_mode == "read-only")
        );
        let explicitly_selected = crate::core::StartCollaborationRequest {
            participants: vec![
                CollaborationParticipantInput {
                    participant_id: "selected-one".to_string(),
                    agent_profile_id: profile.id.clone(),
                    execution_target: codex_target.clone(),
                },
                CollaborationParticipantInput {
                    participant_id: "selected-two".to_string(),
                    agent_profile_id: profile.id.clone(),
                    execution_target: AgentExecutionTarget {
                        provider_id: "anthropic".to_string(),
                        connection_id: "claude-cli".to_string(),
                        model_policy: "auto".to_string(),
                        model_id: None,
                        reasoning_effort: None,
                    },
                },
            ],
            finalizer_participant_id: Some("selected-two".to_string()),
            ..request.clone()
        };
        let selected_run = database
            .create_collaboration_run(&explicitly_selected, "{}", "[]")
            .expect("create collaboration with explicit finalizer");
        assert_eq!(
            selected_run.finalizer_participant_id.as_deref(),
            Some("selected-two")
        );
        let invalid_finalizer = crate::core::StartCollaborationRequest {
            finalizer_participant_id: Some("not-a-participant".to_string()),
            ..request.clone()
        };
        assert!(
            database
                .create_collaboration_run(&invalid_finalizer, "{}", "[]")
                .expect_err("reject a finalizer outside the run")
                .contains("final synthesizer")
        );

        let two_models = crate::core::StartCollaborationRequest {
            participants: vec![
                CollaborationParticipantInput {
                    participant_id: "model-one".to_string(),
                    agent_profile_id: profile.id.clone(),
                    execution_target: AgentExecutionTarget {
                        model_policy: "pinned".to_string(),
                        model_id: Some("gpt-5.6".to_string()),
                        ..codex_target.clone()
                    },
                },
                CollaborationParticipantInput {
                    participant_id: "model-two".to_string(),
                    agent_profile_id: profile.id.clone(),
                    execution_target: AgentExecutionTarget {
                        model_policy: "pinned".to_string(),
                        model_id: Some("gpt-5.4".to_string()),
                        ..codex_target.clone()
                    },
                },
            ],
            ..request.clone()
        };
        database
            .create_collaboration_run(&two_models, "{}", "[]")
            .expect("allow two models from one provider");

        let builder = database
            .list_agent_profiles(&project.id)
            .expect("list built-in profiles")
            .into_iter()
            .find(|candidate| candidate.role == "builder")
            .expect("find a different agent role");
        let different_agents = crate::core::StartCollaborationRequest {
            participants: vec![
                CollaborationParticipantInput {
                    participant_id: "architect-openai".to_string(),
                    agent_profile_id: profile.id.clone(),
                    execution_target: codex_target.clone(),
                },
                CollaborationParticipantInput {
                    participant_id: "builder-claude".to_string(),
                    agent_profile_id: builder.id,
                    execution_target: AgentExecutionTarget {
                        provider_id: "anthropic".to_string(),
                        connection_id: "claude-cli".to_string(),
                        model_policy: "pinned".to_string(),
                        model_id: Some("opus".to_string()),
                        reasoning_effort: Some("high".to_string()),
                    },
                },
            ],
            ..request.clone()
        };
        database
            .create_collaboration_run(&different_agents, "{}", "[]")
            .expect("allow different agents across providers");

        let excessive_rounds = crate::core::StartCollaborationRequest {
            review_rounds: 4,
            ..request.clone()
        };
        assert!(
            database
                .create_collaboration_run(&excessive_rounds, "{}", "[]")
                .expect_err("bound peer rounds")
                .contains("one to three")
        );

        let duplicate = crate::core::StartCollaborationRequest {
            participants: vec![
                CollaborationParticipantInput {
                    participant_id: "duplicate-one".to_string(),
                    agent_profile_id: profile.id.clone(),
                    execution_target: codex_target.clone(),
                },
                CollaborationParticipantInput {
                    participant_id: "duplicate-two".to_string(),
                    agent_profile_id: profile.id,
                    execution_target: codex_target,
                },
            ],
            ..request
        };
        assert!(
            database
                .create_collaboration_run(&duplicate, "{}", "[]")
                .expect_err("reject exact duplicate")
                .contains("exact same agent")
        );

        database
            .update_collaboration_participant(
                "one",
                "failed",
                None,
                None,
                0,
                Some("provider unavailable"),
                true,
            )
            .expect("mark participant failed");
        database
            .reset_collaboration_participant_for_retry(&run.id, "one")
            .expect("queue only the failed participant");
        let retried = database
            .get_collaboration_run(&run.id)
            .expect("restore retried run");
        let lane = retried
            .participants
            .iter()
            .find(|participant| participant.id == "one")
            .expect("restore retried participant");
        assert_eq!(lane.state, "queued");
        assert!(lane.error_summary.is_none());
        assert_eq!(retried.current_phase, "retrying-participant");

        assert!(
            database
                .set_collaboration_finalizer(&run.id, "two")
                .expect_err("keep the launch-time finalizer selection")
                .contains("not waiting")
        );
        database
            .set_collaboration_phase(&run.id, "waiting", "awaiting-writer", None)
            .expect("wait for writer");
        assert!(
            database
                .set_collaboration_writer(&run.id, "one")
                .expect_err("Unassessed inputs cannot advance")
                .contains("Quality gate")
        );
        assert!(database.set_collaboration_writer(&run.id, "two").is_err());

        let artifact = database
            .create_workflow_artifact(&run.id, Some("one"), "initial", 0, "Saved answer", None)
            .expect("save immutable artifact");
        assert_eq!(
            artifact.content_sha256,
            format!("{:x}", Sha256::digest(b"Saved answer"))
        );
        database
            .record_collaboration_event(
                &run.id,
                "artifact-saved",
                "independent",
                0,
                Some("one"),
                None,
                None,
                Some(&artifact.id),
                None,
                "Architect saved independent analysis.",
            )
            .expect("record artifact event");
        let ordered = database
            .get_collaboration_run(&run.id)
            .expect("reload ordered event timeline");
        assert!(
            ordered
                .timeline
                .windows(2)
                .all(|events| events[0].sequence < events[1].sequence)
        );

        {
            let connection = database.lock().expect("lock collaboration fixture");
            connection
                .execute(
                    "DELETE FROM collaboration_events WHERE workflow_run_id = ?1",
                    [&run.id],
                )
                .expect("simulate legacy collaboration history");
        }
        let legacy = database
            .get_collaboration_run(&run.id)
            .expect("load legacy collaboration");
        assert_eq!(legacy.timeline[0].event_type, "history-reconstructed");
        assert!(
            legacy
                .timeline
                .iter()
                .any(|event| event.artifact_id.as_deref() == Some(artifact.id.as_str()))
        );

        {
            let connection = database.lock().expect("lock cascade fixture");
            connection
                .execute(
                    "DELETE FROM collaboration_runs WHERE id = ?1",
                    [&selected_run.id],
                )
                .expect("delete collaboration run");
            let remaining: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM collaboration_events WHERE workflow_run_id = ?1",
                    [&selected_run.id],
                    |row| row.get(0),
                )
                .expect("count cascaded events");
            assert_eq!(remaining, 0);
        }

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn execution_defaults_and_one_run_overrides_remain_separate() {
        let root = std::env::temp_dir().join(format!("cnerd-targets-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let saved_target = AgentExecutionTarget {
            provider_id: "codex".to_string(),
            connection_id: "codex-cli".to_string(),
            model_policy: "pinned".to_string(),
            model_id: Some("gpt-5.6".to_string()),
            reasoning_effort: Some("high".to_string()),
        };
        let profile = database
            .set_agent_execution_target(&profile.id, &saved_target)
            .expect("save profile target");
        let default_session = database
            .create_session(&project.id, "codex", "default-target", &profile, &[])
            .expect("create session from saved default");
        assert_eq!(default_session.execution_target, saved_target);

        let override_target = AgentExecutionTarget {
            model_id: Some("gpt-5.4".to_string()),
            reasoning_effort: Some("medium".to_string()),
            ..saved_target.clone()
        };
        let override_session = database
            .create_session_with_target(
                &project.id,
                "codex",
                "one-run-override",
                &profile,
                &[],
                &override_target,
                None,
                None,
            )
            .expect("create overridden session");
        assert_eq!(override_session.execution_target, override_target);
        assert_eq!(
            database
                .get_agent_profile(&profile.id)
                .expect("reload profile")
                .default_execution_target,
            saved_target
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn sessions_can_be_archived_restored_and_permanently_deleted() {
        let root = std::env::temp_dir().join(format!("cnerd-sessions-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let session = database
            .create_session(&project.id, "codex", "thread-session", &profile, &[])
            .expect("create session");

        database
            .mark_runtime_closed(&session.id)
            .expect("close session runtime");
        let archived = database
            .set_session_archived(&session.id, true)
            .expect("archive session");
        assert!(archived.archived_at.is_some());
        assert!(archived.ended_at.is_some());
        let stored = database.get_session(&session.id).expect("load session");
        assert_eq!(stored.provider_session_ref, "thread-session");

        database
            .replace_empty_session_provider_ref(
                &session.id,
                "thread-session",
                "thread-session-replacement",
            )
            .expect("replace an empty provider thread");
        assert_eq!(
            database
                .get_session(&session.id)
                .expect("load rebound session")
                .provider_session_ref,
            "thread-session-replacement"
        );
        {
            let connection = database.lock().expect("lock session fixture");
            connection
                .execute(
                    "INSERT INTO task_runs(
                        id, session_id, prompt, state, started_at, ended_at
                     ) VALUES('run-session', ?1, 'saved prompt', 'completed', ?2, ?2)",
                    params![session.id, "2099-01-02T03:04:05Z"],
                )
                .expect("insert saved task");
        }
        let activity_sorted = database
            .list_sessions(&project.id)
            .expect("list activity-sorted sessions");
        assert_eq!(activity_sorted[0].last_activity_at, "2099-01-02T03:04:05Z");
        assert_eq!(
            database.list_projects().expect("list recent projects")[0].updated_at,
            "2099-01-02T03:04:05Z"
        );
        let protected_history = database
            .replace_empty_session_provider_ref(
                &session.id,
                "thread-session-replacement",
                "thread-session-unsafe",
            )
            .expect_err("task history must block provider thread replacement");
        assert!(protected_history.contains("will not replace"));

        let resumed = database
            .mark_session_resumed(&session.id)
            .expect("resume session");
        assert_eq!(resumed.state, "ready");
        assert!(resumed.ended_at.is_none());
        assert!(resumed.archived_at.is_none());

        database
            .set_session_archived(&session.id, true)
            .expect("archive session again");
        let restored = database
            .set_session_archived(&session.id, false)
            .expect("restore session");
        assert!(restored.archived_at.is_none());

        database
            .delete_session(&session.id)
            .expect("delete session");
        assert!(
            database
                .list_sessions(&project.id)
                .expect("list sessions")
                .is_empty()
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn conversation_branch_clones_history_through_the_selected_response() {
        let root = std::env::temp_dir().join(format!("cnerd-branch-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let source = database
            .create_session(&project.id, "codex", "thread-source", &profile, &[])
            .expect("create source session");
        let target = database
            .create_session(&project.id, "codex", "thread-target", &profile, &[])
            .expect("create target session");
        {
            let connection = database.lock().expect("lock database");
            for (run_id, prompt, started_at, turn_id) in [
                ("run-1", "first prompt", "2026-08-31T10:00:00Z", "turn-1"),
                ("run-2", "second prompt", "2026-08-31T11:00:00Z", "turn-2"),
            ] {
                connection
                    .execute(
                        "INSERT INTO task_runs(
                            id, session_id, prompt, state, started_at, ended_at
                         ) VALUES(?1, ?2, ?3, 'completed', ?4, ?4)",
                        params![run_id, source.id, prompt, started_at],
                    )
                    .expect("insert source run");
                connection
                    .execute(
                        "INSERT INTO agent_events(
                            id, run_id, sequence, event_type, payload, created_at
                         ) VALUES(?1, ?2, 1, 'turn/started', ?3, ?4)",
                        params![
                            Uuid::new_v4().to_string(),
                            run_id,
                            json!({
                                "method": "turn/started",
                                "params": {
                                    "threadId": "thread-source",
                                    "turn": { "id": turn_id }
                                }
                            })
                            .to_string(),
                            started_at
                        ],
                    )
                    .expect("insert source event");
            }
        }

        database
            .clone_session_history(&source.id, &target.id, "run-1")
            .expect("clone selected history");
        let page = database
            .session_history_page(&target.id, None, 20)
            .expect("load branched history");
        assert_eq!(page.runs.len(), 1);
        assert_eq!(page.runs[0].run.prompt, "first prompt");
        assert_eq!(page.runs[0].run.run_purpose, "branched-history");
        assert_eq!(
            page.runs[0].events[0]
                .payload
                .pointer("/params/threadId")
                .and_then(Value::as_str),
            Some("thread-target")
        );
        assert_eq!(
            database
                .get_efficiency_receipts(&project.id, &target.id, None)
                .expect("load branch efficiency")
                .session
                .total_run_count,
            0
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn detached_projects_remain_visible_with_history_and_can_move() {
        let root = std::env::temp_dir().join(format!("cnerd-detach-{}", Uuid::new_v4()));
        let original = root.join("original");
        let moved = root.join("moved");
        fs::create_dir_all(&original).expect("create original project");
        fs::create_dir_all(&moved).expect("create moved project");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: original.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let session = database
            .create_session(&project.id, "codex", "thread-detach", &profile, &[])
            .expect("create session");
        database
            .mark_runtime_closed(&session.id)
            .expect("close session");
        database
            .create_project_decision(&project.id, "constraint", "Keep history visible.")
            .expect("create decision");
        database
            .create_scheduled_workflow(
                &project.id,
                "Periodic review",
                "Review the retained history and report changes.",
                0,
                scheduler::INTERVAL,
                None,
                Some(60),
                None,
            )
            .expect("create schedule");

        database
            .detach_project(&project.id)
            .expect("detach project");
        assert!(
            database
                .list_projects()
                .expect("active projects")
                .is_empty()
        );
        let detached = database
            .list_detached_projects()
            .expect("detached projects");
        assert_eq!(detached.len(), 1);
        assert_eq!(detached[0].session_count, 1);
        assert_eq!(detached[0].decision_count, 1);
        assert!(detached[0].estimated_storage_bytes > 0);
        assert_eq!(
            database
                .list_scheduled_workflows(&project.id)
                .expect("detached schedules")[0]
                .state,
            scheduler::PAUSED
        );

        let restored = database
            .reattach_project(
                &project.id,
                &WorkspaceStatus {
                    name: "Moved Fixture".to_string(),
                    workspace_path: moved.to_string_lossy().to_string(),
                    workspace_kind: "folder".to_string(),
                    branch: "local".to_string(),
                    is_dirty: false,
                },
            )
            .expect("reattach moved project");
        assert_eq!(restored.id, project.id);
        assert_eq!(restored.workspace_path, moved.to_string_lossy());
        let restored_primary = database
            .primary_environment(&project.id)
            .expect("load restored primary environment");
        assert_eq!(restored_primary.workspace_path, moved.to_string_lossy());
        assert_eq!(restored_primary.state, EnvironmentState::Ready);
        assert_eq!(
            database.list_sessions(&project.id).expect("saved sessions")[0].provider_session_ref,
            "thread-detach"
        );
        assert_eq!(
            database.list_sessions(&project.id).expect("saved sessions")[0].environment_id,
            restored_primary.id
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn project_history_archive_round_trips_after_permanent_deletion() {
        let root = std::env::temp_dir().join(format!("cnerd-archive-{}", Uuid::new_v4()));
        let original = root.join("original");
        let restored_path = root.join("restored");
        fs::create_dir_all(&original).expect("create original project");
        fs::create_dir_all(&restored_path).expect("create restored project");
        let archive_path = root.join("fixture.cnerd-project.json");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: original.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let recommendation_preferences = ProjectRecommendationPreferences {
            purpose: "Analyze veterinary radiographs".to_string(),
            domain: "veterinary-imaging".to_string(),
            required_capabilities: vec!["radiograph-review".to_string()],
            ..ProjectRecommendationPreferences::default()
        };
        database
            .save_project_recommendation_preferences(&project.id, &recommendation_preferences)
            .expect("save recommendation preferences");
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let session = database
            .create_session(&project.id, "codex", "thread-exported", &profile, &[])
            .expect("create session");
        database
            .mark_runtime_closed(&session.id)
            .expect("close session");
        database
            .lock()
            .unwrap()
            .execute(
                "UPDATE agent_sessions SET approval_mode='auto_safe' WHERE id=?1",
                [&session.id],
            )
            .unwrap();
        database.initialize_onboarding().unwrap();
        let onboarding_run = crate::onboarding::Run {
            id: "onboarding-archive-fixture".into(),
            project_id: project.id.clone(),
            state: "running".into(),
            phase: "Plan".into(),
            created_at: now(),
            directory: original.to_string_lossy().into_owned(),
            input_hash: "fixture".into(),
            calls: 2,
            observed_tokens: 100,
            decision: String::new(),
            error: None,
            artifacts: vec!["plan.md".into()],
        };
        database.save_onboarding(&onboarding_run, true).unwrap();
        let exported = database
            .export_and_delete_project(&project.id, &archive_path)
            .expect("export history");
        assert!(exported.bytes_written > 0);

        assert!(database.get_project(&project.id).is_err());
        let imported = database
            .import_project_archive(
                &archive_path,
                &WorkspaceStatus {
                    name: "Restored Fixture".to_string(),
                    workspace_path: restored_path.to_string_lossy().to_string(),
                    workspace_kind: "folder".to_string(),
                    branch: "local".to_string(),
                    is_dirty: false,
                },
            )
            .expect("import history");
        assert_eq!(imported.id, project.id);
        let restored_onboarding = database.latest_onboarding(&project.id).unwrap().unwrap();
        assert_eq!(restored_onboarding.id, onboarding_run.id);
        assert_eq!(restored_onboarding.state, "interrupted");
        assert_eq!(restored_onboarding.artifacts, onboarding_run.artifacts);
        assert_eq!(
            restored_onboarding.observed_tokens,
            onboarding_run.observed_tokens
        );
        assert_eq!(
            database.get_session(&session.id).unwrap().approval_mode,
            ApprovalMode::Manual
        );
        let imported_sessions = database
            .list_sessions(&project.id)
            .expect("imported sessions");
        assert_eq!(imported_sessions[0].provider_session_ref, "thread-exported");
        let imported_environments = database
            .list_environments(&project.id)
            .expect("imported environments");
        let primary = imported_environments
            .iter()
            .find(|environment| environment.kind == EnvironmentKind::Primary)
            .expect("imported primary environment");
        assert_eq!(primary.workspace_path, restored_path.to_string_lossy());
        assert_eq!(imported_sessions[0].environment_id, primary.id);
        assert_eq!(
            database
                .project_recommendation_preferences(&project.id)
                .expect("load imported recommendation preferences"),
            Some(recommendation_preferences)
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn recommendation_preferences_survive_restart_and_delete_with_the_project() {
        let root = std::env::temp_dir().join(format!(
            "cnerd-recommendation-preferences-{}",
            Uuid::new_v4()
        ));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database_path = root.join("history.sqlite3");
        let project_id = {
            let database = Database::open(&database_path).expect("open fixture db");
            let project = database
                .upsert_project(&WorkspaceStatus {
                    name: "Fixture".to_string(),
                    workspace_path: root.to_string_lossy().to_string(),
                    workspace_kind: "folder".to_string(),
                    branch: "local".to_string(),
                    is_dirty: false,
                })
                .expect("create project");
            database
                .save_project_recommendation_preferences(
                    &project.id,
                    &ProjectRecommendationPreferences {
                        purpose: "Create a PDF report".to_string(),
                        requested_outputs: vec!["PDF report".to_string()],
                        ..ProjectRecommendationPreferences::default()
                    },
                )
                .expect("save preferences");
            project.id
        };
        let database = Database::open(&database_path).expect("reopen fixture db");
        assert_eq!(
            database
                .project_recommendation_preferences(&project_id)
                .expect("load preferences after restart")
                .expect("preferences exist")
                .requested_outputs,
            vec!["PDF report"]
        );
        database
            .delete_project_permanently(&project_id)
            .expect("delete project");
        let remaining: i64 = database
            .lock()
            .expect("lock database")
            .query_row(
                "SELECT COUNT(*) FROM project_recommendation_preferences WHERE project_id = ?1",
                [&project_id],
                |row| row.get(0),
            )
            .expect("count deleted preferences");
        assert_eq!(remaining, 0);
        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn recommendation_preferences_reject_unknown_schema_versions() {
        let preferences = ProjectRecommendationPreferences {
            schema_version: 2,
            ..ProjectRecommendationPreferences::default()
        };
        assert!(
            validate_project_recommendation_preferences(&preferences)
                .expect_err("reject unsupported schema")
                .contains("schema")
        );
    }

    #[test]
    fn moving_session_preserves_identity_and_rejects_invalid_or_live_moves() {
        let root = std::env::temp_dir().join(format!("cnerd-session-move-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let database = Database::open(&root.join("test.sqlite3")).unwrap();
        let make_project = |name: &str| {
            let path = root.join(name);
            fs::create_dir_all(&path).unwrap();
            database
                .upsert_project(&WorkspaceStatus {
                    name: name.into(),
                    workspace_path: path.to_string_lossy().into(),
                    workspace_kind: "folder".into(),
                    branch: "local".into(),
                    is_dirty: false,
                })
                .unwrap()
        };
        let source = make_project("Source");
        let destination = make_project("Destination");
        use_software_group(&database, &source.id);
        let profile = database.default_agent_profile(&source.id).unwrap();
        let session = database
            .create_session(&source.id, "codex", "preserved-thread", &profile, &[])
            .unwrap();
        assert!(
            database
                .move_session(&session.id, &source.id, &destination.id)
                .is_err()
        );
        let run_id = "moving-session-run";
        {
            let connection = database.lock().unwrap();
            connection
                .execute(
                    "INSERT INTO task_runs(id,session_id,prompt,state,started_at)
                 VALUES(?1,?2,'Explain the fixture','completed',?3)",
                    params![run_id, session.id, now()],
                )
                .unwrap();
            connection.execute(
                "INSERT INTO context_audits(id,run_id,project_id,index_revision,strategy,selection_json,created_at)
                 VALUES('moving-audit',?1,?2,'fixture','fixture','{}',?3)",
                params![run_id, source.id, now()],
            ).unwrap();
        }
        database.quality_fixture_register_run(run_id);
        database.mark_runtime_closed(&session.id).unwrap();
        let before = database.get_session(&session.id).unwrap();
        for (expected, target) in [
            ("stale-source", destination.id.as_str()),
            (source.id.as_str(), "missing"),
            (source.id.as_str(), source.id.as_str()),
        ] {
            assert!(
                database
                    .move_session(&session.id, expected, target)
                    .is_err()
            );
            assert_eq!(
                database.get_session(&session.id).unwrap().project_id,
                source.id
            );
        }
        database.lock().unwrap().execute_batch(
            "CREATE TRIGGER reject_session_move BEFORE UPDATE OF project_id ON agent_sessions BEGIN SELECT RAISE(ABORT, 'fixture rollback'); END;"
        ).unwrap();
        assert!(
            database
                .move_session(&session.id, &source.id, &destination.id)
                .is_err()
        );
        assert_eq!(
            database.get_session(&session.id).unwrap().environment_id,
            before.environment_id
        );
        database
            .lock()
            .unwrap()
            .execute_batch("DROP TRIGGER reject_session_move")
            .unwrap();
        let moved = database
            .move_session(&session.id, &source.id, &destination.id)
            .unwrap();
        let mut expected = serde_json::to_value(&before).unwrap();
        expected["projectId"] = serde_json::json!(destination.id);
        expected["environmentId"] =
            serde_json::json!(database.primary_environment(&destination.id).unwrap().id);
        assert_eq!(serde_json::to_value(&moved).unwrap(), expected);
        assert!(database.list_sessions(&source.id).unwrap().is_empty());
        assert_eq!(database.list_sessions(&destination.id).unwrap().len(), 1);
        database
            .export_project_archive(&source.id, &root.join("source.json"))
            .unwrap();
        database
            .export_project_archive(&destination.id, &root.join("destination.json"))
            .unwrap();
        let exported = archive::read(&root.join("destination.json")).unwrap();
        assert_eq!(exported.tables["context_audits"][0]["run_id"], run_id);
        assert_eq!(exported.tables["quality_runs"][0]["run_id"], run_id);
        let task = database.quality_for_run(run_id).unwrap().unwrap();
        assert_eq!(task.project_id, destination.id);
        assert_eq!(task.environment_id, moved.environment_id);
        database
            .move_session(&session.id, &destination.id, &source.id)
            .unwrap();
        database
            .lock()
            .unwrap()
            .execute(
                "UPDATE agent_sessions SET workflow_run_id = 'owned' WHERE id = ?1",
                [&session.id],
            )
            .unwrap();
        assert!(
            database
                .move_session(&session.id, &source.id, &destination.id)
                .is_err()
        );
        database
            .lock()
            .unwrap()
            .execute(
                "UPDATE agent_sessions SET workflow_run_id=NULL WHERE id=?1",
                [&session.id],
            )
            .unwrap();
        database
            .move_session(&session.id, &source.id, &destination.id)
            .unwrap();
        database.delete_project_permanently(&source.id).unwrap();
        database
            .export_project_archive(&destination.id, &root.join("after-deletion.json"))
            .unwrap();
        let exported = archive::read(&root.join("after-deletion.json")).unwrap();
        assert_eq!(exported.tables["context_audits"].len(), 1);
        assert_eq!(exported.tables["quality_tasks"].len(), 1);
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn moving_team_history_preserves_details_and_rejects_unsafe_moves() {
        let root = std::env::temp_dir().join(format!("cnerd-history-move-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let database = Database::open(&root.join("test.sqlite3")).unwrap();
        let make_project = |name: &str| {
            let path = root.join(name);
            fs::create_dir_all(&path).unwrap();
            database
                .upsert_project(&WorkspaceStatus {
                    name: name.into(),
                    workspace_path: path.to_string_lossy().into(),
                    workspace_kind: "folder".into(),
                    branch: "local".into(),
                    is_dirty: false,
                })
                .unwrap()
        };
        let source = make_project("Source");
        let destination = make_project("Destination");
        use_software_group(&database, &source.id);
        let profile = database.default_agent_profile(&source.id).unwrap();
        let session = database
            .create_session(
                &source.id,
                "codex",
                "original-provider-thread",
                &profile,
                &[],
            )
            .unwrap();
        let entry = database
            .create_ask_codex_history(
                &source.id,
                &source.name,
                "agent-team-pack",
                None,
                "Agent Team Pack",
                None,
                "My exact team request",
                "",
                "",
                "",
                "fingerprint",
            )
            .unwrap();
        database
            .attach_ask_codex_history_session(&entry.id, &session.id)
            .unwrap();
        assert!(
            database
                .move_ask_codex_history(&entry.id, &source.id, &destination.id)
                .is_err()
        );
        database
            .mark_ask_codex_history_failed(&entry.id, "invalid_json_schema")
            .unwrap();
        assert!(
            database
                .move_ask_codex_history(&entry.id, &source.id, &destination.id)
                .is_err()
        );
        database.mark_runtime_closed(&session.id).unwrap();
        let original = database.get_ask_codex_history(&entry.id).unwrap();
        assert!(
            database
                .move_ask_codex_history(&entry.id, &source.id, "missing-project")
                .is_err()
        );
        assert_eq!(
            database.get_session(&session.id).unwrap().project_id,
            source.id
        );
        // A failure after the session update must roll the entire move back.
        database.lock().unwrap().execute_batch(
            "CREATE TRIGGER reject_history_move BEFORE UPDATE OF project_id ON ask_codex_history
             BEGIN SELECT RAISE(ABORT, 'fixture rollback'); END;"
        ).unwrap();
        assert!(
            database
                .move_ask_codex_history(&entry.id, &source.id, &destination.id)
                .is_err()
        );
        assert_eq!(
            database.get_session(&session.id).unwrap().project_id,
            source.id
        );
        assert_eq!(
            database
                .get_ask_codex_history(&entry.id)
                .unwrap()
                .project_id,
            source.id
        );
        database
            .lock()
            .unwrap()
            .execute_batch("DROP TRIGGER reject_history_move")
            .unwrap();
        let moved = database
            .move_ask_codex_history(&entry.id, &source.id, &destination.id)
            .unwrap();
        assert_eq!(moved.project_id, destination.id);
        assert_eq!(moved.project_name, destination.name);
        assert_eq!(moved.question, original.question);
        assert_eq!(moved.error_summary, original.error_summary);
        assert_eq!(moved.created_at, original.created_at);
        assert_eq!(moved.updated_at, original.updated_at);
        assert_eq!(moved.session_id, original.session_id);
        let moved_session = database.get_session(&session.id).unwrap();
        assert_eq!(moved_session.project_id, destination.id);
        assert_eq!(
            moved_session.environment_id,
            database.primary_environment(&destination.id).unwrap().id
        );
        assert_eq!(
            moved_session.provider_session_ref,
            "original-provider-thread"
        );
        assert!(
            database
                .move_ask_codex_history(&entry.id, &source.id, &destination.id)
                .is_err()
        );
        database
            .move_ask_codex_history(&entry.id, &destination.id, &source.id)
            .unwrap();
        let other = database
            .create_ask_codex_history(
                &source.id,
                &source.name,
                "agent-team-pack",
                None,
                "Another",
                None,
                "Other question",
                "",
                "",
                "",
                "other",
            )
            .unwrap();
        database
            .attach_ask_codex_history_session(&other.id, &session.id)
            .unwrap();
        assert!(
            database
                .move_ask_codex_history(&entry.id, &source.id, &destination.id)
                .is_err()
        );
        assert_eq!(
            database.get_session(&session.id).unwrap().project_id,
            source.id
        );
        assert_eq!(
            database
                .get_ask_codex_history(&entry.id)
                .unwrap()
                .project_id,
            source.id
        );
    }

    #[test]
    fn ask_codex_history_preserves_exact_questions_after_session_deletion() {
        let root = std::env::temp_dir().join(format!("cnerd-ask-history-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let session = database
            .create_session(&project.id, "codex", "thread-history", &profile, &[])
            .expect("create session");
        let history = database
            .create_ask_codex_history(
                &project.id,
                &project.name,
                "project-skill",
                Some(".agents/skills/common-sense-ui/SKILL.md"),
                "common-sense-ui",
                Some(".agents/skills/common-sense-ui/SKILL.md"),
                "Make Common Sense UI verify compact layouts.",
                "common-sense-ui",
                "",
                "Check desktop layouts.",
                "fingerprint",
            )
            .expect("save exact question");
        database
            .attach_ask_codex_history_session(&history.id, &session.id)
            .expect("attach session");
        let selection = ContextSelection {
            strategy: "definition-proposal".to_string(),
            index_revision: "definition-only".to_string(),
            indexed_at: now(),
            candidate_files: 0,
            candidate_bytes: 0,
            candidate_decisions: 0,
            selected_files: vec![],
            selected_decisions: vec![],
            selected_bytes: 0,
            decision_characters: 0,
            estimated_tokens: 10,
            file_limit: 0,
            token_budget: 24_000,
            budget_limited: false,
            reduction_percent: 100.0,
            truncated: false,
            manifest: "Definition proposal".to_string(),
        };
        let dispatch = database
            .create_run(
                &session.id,
                "assembled prompt",
                &[],
                &selection,
                "assembled prompt",
                &[],
                false,
                WebResearchMode::Disabled,
            )
            .expect("create proposal run");
        let proposal = database
            .save_definition_proposal(
                &project.id,
                "project-skill",
                Some(".agents/skills/common-sense-ui/SKILL.md"),
                None,
                "fingerprint",
                "common-sense-ui",
                "Responsive UI checks",
                "Check desktop and compact layouts.",
                "Adds a compact-layout gate.",
                &dispatch.run.id,
                &session.id,
                &history.id,
            )
            .expect("save proposal and history");
        database
            .set_definition_proposal_state(&proposal.id, "used")
            .expect("mark proposal used");

        let saved = database
            .get_ask_codex_history(&history.id)
            .expect("load history detail");
        assert_eq!(
            saved.question,
            "Make Common Sense UI verify compact layouts."
        );
        assert_eq!(saved.state, "used");
        assert_eq!(
            saved.proposed_instructions.as_deref(),
            Some("Check desktop and compact layouts.")
        );

        database
            .mark_run_failed(&dispatch.run.id, "fixture complete")
            .expect("stop fixture run");
        database
            .mark_runtime_closed(&session.id)
            .expect("close fixture session");
        database
            .delete_session(&session.id)
            .expect("delete original session");
        let preserved = database
            .get_ask_codex_history(&history.id)
            .expect("history survives session deletion");
        assert_eq!(preserved.question, saved.question);
        assert_eq!(preserved.proposal_id, Some(proposal.id));
        let archive_path = root.join("retained-history.json");
        database
            .export_project_archive(&project.id, &archive_path)
            .unwrap();
        let exported = archive::read(&archive_path).unwrap();
        assert_eq!(
            exported.tables["ask_codex_history"][0]["question"],
            saved.question
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn conversation_compression_lifecycle_is_persisted_per_session() {
        let root = std::env::temp_dir().join(format!("cnerd-compression-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "git".to_string(),
                branch: "main".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load default profile");
        let session = database
            .create_session(&project.id, "codex", "thread-fixture", &profile, &[])
            .expect("create session");

        let compression = database
            .create_conversation_compression(&session.id)
            .expect("create compression");
        assert_eq!(compression.state, "requested");
        database
            .mark_compression_started(&compression.id, Some("compact-item"))
            .expect("start compression");
        database
            .mark_compression_completed(&compression.id)
            .expect("complete compression");

        let restored = database
            .list_session_compressions(&session.id)
            .expect("list compressions");
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].state, "completed");
        assert_eq!(
            restored[0].provider_item_ref.as_deref(),
            Some("compact-item")
        );
        assert!(restored[0].started_at.is_some());
        assert!(restored[0].completed_at.is_some());

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn agent_profiles_are_seeded_updated_and_snapshotted_per_session() {
        let root = std::env::temp_dir().join(format!("cnerd-profiles-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: String::new(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);

        let profiles = database
            .list_agent_profiles(&project.id)
            .expect("seed profiles");
        assert_eq!(profiles.len(), 4);
        let reviewer = profiles
            .iter()
            .find(|profile| profile.role == "reviewer")
            .expect("reviewer profile");
        let reviewer = database
            .update_agent_profile(
                &reviewer.id,
                &reviewer.name,
                &reviewer.description,
                &reviewer.instructions,
                &reviewer.additional_instructions,
                "read-only",
                12,
                30_000,
                600,
                25,
                &reviewer.default_execution_target,
            )
            .expect("update reviewer");
        database
            .set_default_agent_profile(&project.id, &reviewer.id)
            .expect("select reviewer");
        let session = database
            .create_session(&project.id, "codex", "thread-review", &reviewer, &[])
            .expect("create profiled session");

        assert_eq!(session.agent_profile_name, "Reviewer");
        assert_eq!(session.context_file_limit, 12);
        assert_eq!(session.tool_call_limit, 25);
        assert_eq!(
            database
                .default_agent_profile(&project.id)
                .expect("restore default")
                .role,
            "reviewer"
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn project_decision_lifecycle_is_recoverable_and_filters_active_records() {
        let root = std::env::temp_dir().join(format!("cnerd-decisions-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "git".to_string(),
                branch: "main".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);

        let created = database
            .create_project_decision(
                &project.id,
                "architecture",
                "Keep provider payloads inside adapter boundaries.",
            )
            .expect("create decision");
        let updated = database
            .update_project_decision(
                &created.id,
                "constraint",
                "Never expose provider payloads outside adapter boundaries.",
            )
            .expect("update decision");
        assert_eq!(updated.category, "constraint");
        assert_eq!(
            database
                .active_project_decisions(&project.id)
                .expect("list active")
                .len(),
            1
        );

        database
            .set_project_decision_state(&created.id, "archived")
            .expect("archive decision");
        assert!(
            database
                .active_project_decisions(&project.id)
                .expect("list after archive")
                .is_empty()
        );
        let restored = database
            .set_project_decision_state(&created.id, "active")
            .expect("restore decision");
        assert_eq!(restored.state, "active");

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn delivery_workflow_requires_a_checkpoint_before_the_next_stage() {
        let root = std::env::temp_dir().join(format!("cnerd-workflow-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: String::new(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let workflow = database
            .create_delivery_workflow(&project.id, "Ship a bounded workflow", 1)
            .expect("create workflow");
        assert_eq!(workflow.steps.len(), 6);
        assert_eq!(workflow.steps[0].state, workflows::READY);
        assert_eq!(workflow.steps[1].state, workflows::BLOCKED);
        assert!(
            database
                .create_delivery_workflow(&project.id, "Start another workflow", 1)
                .is_err()
        );

        let architect = database
            .list_agent_profiles(&project.id)
            .expect("load profiles")
            .into_iter()
            .find(|profile| profile.role == "architect")
            .expect("architect profile");
        let launch = database
            .prepare_workflow_step(&workflow.steps[0].id)
            .expect("prepare architect");
        assert_eq!(launch.profile_id, architect.id);
        assert!(launch.prompt.contains("Specification"));
        let session = database
            .create_session(&project.id, "codex", "thread-architect", &architect, &[])
            .expect("create session");
        let run_id = Uuid::new_v4().to_string();
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "INSERT INTO task_runs(id, session_id, prompt, state, started_at)
                     VALUES(?1, ?2, ?3, 'running', ?4)",
                    params![run_id, session.id, launch.prompt, now()],
                )
                .expect("create run");
        }
        let attached = database
            .attach_workflow_run(&workflow.steps[0].id, &run_id)
            .expect("attach workflow run");
        database.quality_fixture_register_run(&run_id);
        assert_eq!(attached.steps[0].state, workflows::RUNNING);
        assert_eq!(attached.steps[0].attempts.len(), 1);
        assert!(database.cancel_delivery_workflow(&workflow.id).is_err());
        assert!(database.delete_delivery_workflow(&workflow.id).is_err());

        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "method": "turn/completed",
                    "params": { "turn": { "status": "completed" } }
                }),
            )
            .expect("complete run");
        let awaiting = database
            .list_delivery_workflows(&project.id)
            .expect("restore workflow")
            .remove(0);
        assert_eq!(awaiting.steps[0].state, workflows::AWAITING_CHECKPOINT);
        assert_eq!(awaiting.steps[1].state, workflows::BLOCKED);

        let handoff = "Architecture approved; keep the workflow local and sequential.";
        assert!(
            database
                .approve_workflow_checkpoint(&workflow.steps[0].id, handoff)
                .is_err()
        );
        database.quality_fixture_verify(&run_id);
        let approved = database
            .approve_workflow_checkpoint(&workflow.steps[0].id, handoff)
            .expect("approve checkpoint");
        assert_eq!(approved.steps[0].state, workflows::STEP_COMPLETED);
        assert_eq!(approved.steps[1].state, workflows::READY);
        let builder_launch = database
            .prepare_workflow_step(&approved.steps[1].id)
            .expect("prepare builder");
        assert!(builder_launch.prompt.contains(handoff));
        assert!(!builder_launch.prompt.contains("thread-architect"));

        let cancelled = database
            .cancel_delivery_workflow(&workflow.id)
            .expect("cancel workflow");
        assert_eq!(cancelled.state, workflows::ENDED);
        assert_eq!(cancelled.steps[0].state, workflows::STEP_COMPLETED);
        assert_eq!(cancelled.steps[1].state, workflows::STEP_ENDED);
        database
            .delete_delivery_workflow(&workflow.id)
            .expect("delete workflow");
        assert!(
            database
                .list_delivery_workflows(&project.id)
                .expect("list after deletion")
                .is_empty()
        );
        assert_eq!(
            database
                .get_session(&session.id)
                .expect("preserve separate session")
                .id,
            session.id
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn opted_in_workflow_requires_evidence_and_qualified_next_agent() {
        let root = std::env::temp_dir().join(format!("cnerd-auto-workflow-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: String::new(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let workflow = database
            .create_delivery_workflow(&project.id, "Continue a bounded workflow", 1)
            .expect("create workflow");
        assert!(!workflow.steps[0].auto_continue);
        assert!(
            database
                .set_workflow_step_auto_continue(&workflow.steps[5].id, true)
                .is_err()
        );
        let configured = database
            .set_workflow_step_auto_continue(&workflow.steps[0].id, true)
            .expect("enable automatic handoff");
        assert!(configured.steps[0].auto_continue);

        let architect = database
            .list_agent_profiles(&project.id)
            .expect("load profiles")
            .into_iter()
            .find(|profile| profile.role == "architect")
            .expect("architect profile");
        let session = database
            .create_session(&project.id, "codex", "thread-auto", &architect, &[])
            .expect("create session");
        let run_id = Uuid::new_v4().to_string();
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "INSERT INTO task_runs(id, session_id, prompt, state, started_at)
                     VALUES(?1, ?2, 'Architect task', 'running', ?3)",
                    params![run_id, session.id, now()],
                )
                .expect("create run");
        }
        database
            .attach_workflow_run(&workflow.steps[0].id, &run_id)
            .expect("attach workflow run");
        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "method": "item/agentMessage/delta",
                    "params": {
                        "delta": "Use SQLite and preserve the existing provider boundary."
                    }
                }),
            )
            .expect("record handoff result");
        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "method": "turn/completed",
                    "params": { "turn": { "status": "completed" } }
                }),
            )
            .expect("complete run");

        let error = database
            .auto_continue_workflow_session(&session.id)
            .expect_err("An opted-in flag cannot qualify a draft agent");
        assert!(error.contains("supervised trial"));
        let unchanged = database
            .list_delivery_workflows(&project.id)
            .unwrap()
            .remove(0);
        assert_eq!(unchanged.steps[0].state, workflows::AWAITING_CHECKPOINT);
        assert_eq!(unchanged.steps[1].state, workflows::BLOCKED);
        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn failed_workflow_stage_has_a_bounded_explicit_retry() {
        let root = std::env::temp_dir().join(format!("cnerd-retry-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: String::new(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let workflow = database
            .create_delivery_workflow(&project.id, "Exercise retry limits", 1)
            .expect("create workflow");
        let architect = database
            .list_agent_profiles(&project.id)
            .expect("load profiles")
            .into_iter()
            .find(|profile| profile.role == "architect")
            .expect("architect profile");
        let session = database
            .create_session(&project.id, "codex", "thread-retry", &architect, &[])
            .expect("create session");
        let run_id = Uuid::new_v4().to_string();
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "INSERT INTO task_runs(id, session_id, prompt, state, started_at)
                     VALUES(?1, ?2, 'retry', 'running', ?3)",
                    params![run_id, session.id, now()],
                )
                .expect("create run");
        }
        database
            .attach_workflow_run(&workflow.steps[0].id, &run_id)
            .expect("attach workflow run");
        database
            .mark_run_failed(&run_id, "fixture failure")
            .expect("fail workflow run");
        let retried = database
            .retry_workflow_step(&workflow.steps[0].id)
            .expect("prepare retry");
        assert_eq!(retried.steps[0].state, workflows::READY);
        assert_eq!(retried.steps[0].retry_count, 1);
        assert!(database.retry_workflow_step(&workflow.steps[0].id).is_err());

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn restart_recovery_reconciles_runs_workflows_approvals_and_compactions_once() {
        let root = std::env::temp_dir().join(format!("cnerd-recovery-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Recovery fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: String::new(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .list_agent_profiles(&project.id)
            .expect("load profiles")
            .into_iter()
            .find(|profile| profile.role == "architect")
            .expect("load architect profile");
        let workflow = database
            .create_delivery_workflow(&project.id, "Recover interrupted workflow", 1)
            .expect("create workflow");
        let run_session = database
            .create_session(&project.id, "codex", "thread-recovery-run", &profile, &[])
            .expect("create run session");
        let run_id = Uuid::new_v4().to_string();
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "INSERT INTO task_runs(id, session_id, prompt, state, started_at)
                     VALUES(?1, ?2, 'recover', 'running', ?3)",
                    params![run_id, run_session.id, now()],
                )
                .expect("create interrupted run");
        }
        database
            .attach_workflow_run(&workflow.steps[0].id, &run_id)
            .expect("attach workflow run");
        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "id": 91,
                    "method": "item/commandExecution/requestApproval",
                    "params": { "command": "git status --short", "cwd": root }
                }),
            )
            .expect("record pending approval");

        let compression_session = database
            .create_session(
                &project.id,
                "codex",
                "thread-recovery-compression",
                &profile,
                &[],
            )
            .expect("create compression session");
        let completed_compression = database
            .create_conversation_compression(&compression_session.id)
            .expect("create completed compression");
        database
            .mark_compression_completed(&completed_compression.id)
            .expect("complete first compression");
        let interrupted_compression = database
            .create_conversation_compression(&compression_session.id)
            .expect("create interrupted compression");

        database
            .recover_abandoned_runtimes()
            .expect("recover interrupted state");
        let recovered = database.run_history(&run_id).expect("load recovered run");
        assert_eq!(recovered.run.state, "cancelled");
        assert_eq!(recovered.approvals[0].state, "cancelled");
        let recovered_workflow = database
            .list_delivery_workflows(&project.id)
            .expect("load recovered workflow")
            .into_iter()
            .find(|candidate| candidate.id == workflow.id)
            .expect("recovered workflow");
        assert_eq!(recovered_workflow.steps[0].state, workflows::FAILED);
        assert_eq!(
            recovered_workflow.steps[0].attempts[0].state,
            workflows::FAILED
        );
        assert!(
            recovered_workflow.steps[1..]
                .iter()
                .all(|step| step.state == workflows::BLOCKED)
        );
        let compressions = database
            .list_session_compressions(&compression_session.id)
            .expect("load recovered compressions");
        let completed = compressions
            .iter()
            .find(|compression| compression.id == completed_compression.id)
            .expect("completed compression retained");
        let interrupted = compressions
            .iter()
            .find(|compression| compression.id == interrupted_compression.id)
            .expect("interrupted compression retained");
        assert_eq!(completed.state, "completed");
        assert_eq!(interrupted.state, "failed");
        assert!(interrupted.completed_at.is_some());
        let first_ended_at = recovered.run.ended_at.clone();
        let first_compression_ended_at = interrupted.completed_at.clone();

        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "UPDATE workflow_steps SET state = ?2 WHERE id = ?1",
                    params![workflow.steps[0].id, workflows::RUNNING],
                )
                .expect("damage workflow step state");
            connection
                .execute(
                    "UPDATE workflow_step_attempts SET state = ?2, ended_at = NULL
                     WHERE run_id = ?1",
                    params![run_id, workflows::RUNNING],
                )
                .expect("damage workflow attempt state");
        }
        database
            .recover_abandoned_runtimes()
            .expect("repair legacy terminal workflow mismatch");
        let repaired_legacy = database
            .list_delivery_workflows(&project.id)
            .expect("load repaired legacy workflow")
            .into_iter()
            .find(|candidate| candidate.id == workflow.id)
            .expect("legacy workflow retained");
        assert_eq!(repaired_legacy.steps[0].state, workflows::FAILED);
        assert_eq!(
            repaired_legacy.steps[0].attempts[0].state,
            workflows::FAILED
        );
        database
            .recover_abandoned_runtimes()
            .expect("repeat recovery idempotently");
        database
            .record_runtime_message(
                &run_id,
                &json!({
                    "method": "turn/completed",
                    "params": { "turn": { "status": "completed" } }
                }),
            )
            .expect("record stale completion safely");
        let repeated = database.run_history(&run_id).expect("reload recovered run");
        assert_eq!(repeated.run.state, "cancelled");
        assert_eq!(repeated.run.ended_at, first_ended_at);
        let repeated_compression = database
            .list_session_compressions(&compression_session.id)
            .expect("reload compressions")
            .into_iter()
            .find(|compression| compression.id == interrupted_compression.id)
            .expect("recovered compression remains");
        assert_eq!(
            repeated_compression.completed_at,
            first_compression_ended_at
        );
        let retry = database
            .retry_workflow_step(&workflow.steps[0].id)
            .expect("recovered workflow is explicitly retryable");
        assert_eq!(retry.steps[0].state, workflows::READY);

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn scheduled_request_stops_for_dispatch_and_preserves_workflow_gates() {
        let root = std::env::temp_dir().join(format!("cnerd-schedule-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: String::new(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let schedule = database
            .create_scheduled_workflow(
                &project.id,
                "Review delivery",
                "Review the current delivery without taking autonomous action",
                1,
                scheduler::INTERVAL,
                None,
                Some(60),
                None,
            )
            .expect("create schedule");
        let queued = database
            .enqueue_scheduled_workflow_now(&schedule.id)
            .expect("queue request");
        assert_eq!(queued.runs.len(), 1);
        assert_eq!(queued.runs[0].state, scheduler::PENDING);
        assert!(
            database
                .list_delivery_workflows(&project.id)
                .expect("list workflows before approval")
                .is_empty()
        );

        let dispatched = database
            .dispatch_scheduled_workflow_run(&queued.runs[0].id)
            .expect("approve queue item");
        assert_eq!(dispatched.scheduled_run.state, scheduler::DISPATCHED);
        assert_eq!(dispatched.workflow.steps.len(), 6);
        assert_eq!(dispatched.workflow.steps[0].state, workflows::READY);
        assert_eq!(dispatched.workflow.steps[1].state, workflows::BLOCKED);

        let second = database
            .enqueue_scheduled_workflow_now(&schedule.id)
            .expect("preserve second request");
        let second_run = second
            .runs
            .iter()
            .find(|run| run.state == scheduler::PENDING)
            .expect("second pending request");
        assert!(
            database
                .dispatch_scheduled_workflow_run(&second_run.id)
                .is_err()
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn yolo_schedule_blocks_unqualified_agents_without_losing_request() {
        let root = std::env::temp_dir().join(format!("cnerd-yolo-schedule-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: String::new(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let schedule = database
            .create_scheduled_workflow_with_policy(
                &project.id,
                "YOLO review",
                "Review the current delivery",
                1,
                "yolo",
                scheduler::INTERVAL,
                None,
                Some(60),
                None,
            )
            .expect("create YOLO schedule");
        database
            .enqueue_scheduled_workflow_now(&schedule.id)
            .expect("queue YOLO request");
        assert!(
            !database
                .dispatch_yolo_scheduled_runs()
                .expect("auto dispatch YOLO request")
        );
        let refreshed = database
            .list_scheduled_workflows(&project.id)
            .expect("reload schedule")
            .remove(0);
        assert_eq!(refreshed.approval_policy, "yolo");
        assert_eq!(refreshed.runs[0].state, scheduler::PENDING);
        assert!(
            refreshed.runs[0]
                .status_note
                .as_deref()
                .unwrap()
                .contains("supervised trial")
        );
        assert!(
            database
                .list_delivery_workflows(&project.id)
                .unwrap()
                .is_empty()
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn automatic_dispatch_respects_pause_and_detachment_and_keeps_queue_notes() {
        let database = Database::open(Path::new(":memory:")).unwrap();
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".into(),
                workspace_path: std::env::temp_dir().to_string_lossy().into_owned(),
                workspace_kind: "folder".into(),
                branch: String::new(),
                is_dirty: false,
            })
            .unwrap();
        use_software_group(&database, &project.id);
        let schedule = database
            .create_scheduled_workflow_with_policy(
                &project.id,
                "YOLO review",
                "Review delivery",
                1,
                "yolo",
                scheduler::ONCE,
                Some("2100-01-02T00:00:00Z"),
                None,
                None,
            )
            .unwrap();
        let run = database
            .enqueue_scheduled_workflow_now(&schedule.id)
            .unwrap()
            .runs
            .remove(0);
        let queue_note = || {
            database
                .lock()
                .unwrap()
                .query_row(
                    "SELECT status_note FROM scheduled_workflow_runs WHERE id=?1",
                    [&run.id],
                    |row| row.get::<_, Option<String>>(0),
                )
                .unwrap()
        };
        let initial_note = queue_note();
        database
            .set_scheduled_workflow_state(&schedule.id, scheduler::PAUSED)
            .unwrap();
        assert!(database.dispatch_scheduled_run(&run.id, true).is_err());
        assert!(!database.dispatch_yolo_scheduled_runs().unwrap());
        assert_eq!(queue_note(), initial_note);
        database
            .set_scheduled_workflow_state(&schedule.id, scheduler::ACTIVE)
            .unwrap();
        database.evaluate_schedules("2100-01-02T00:01:00Z").unwrap();
        let workflow = database
            .create_delivery_workflow(&project.id, "Active delivery", 1)
            .unwrap();
        assert_eq!(
            database
                .dispatch_scheduled_run(&run.id, true)
                .err()
                .as_deref(),
            Some(ACTIVE_DELIVERY_WORKFLOW)
        );
        assert!(!database.dispatch_yolo_scheduled_runs().unwrap());
        assert_eq!(queue_note(), initial_note);
        database.cancel_delivery_workflow(&workflow.id).unwrap();
        // A finished one-time trigger may dispatch its existing queue item.
        assert!(
            database
                .dispatch_scheduled_run(&run.id, true)
                .err()
                .unwrap()
                .contains("supervised trial")
        );
        database.detach_project(&project.id).unwrap();
        assert!(database.dispatch_scheduled_run(&run.id, true).is_err());
        assert!(!database.dispatch_yolo_scheduled_runs().unwrap());
        assert_eq!(queue_note(), initial_note);
    }

    #[test]
    fn workflow_completion_schedule_does_not_requeue_its_own_workflow() {
        let database = Database::open(Path::new(":memory:")).unwrap();
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".into(),
                workspace_path: std::env::temp_dir().to_string_lossy().into_owned(),
                workspace_kind: "folder".into(),
                branch: String::new(),
                is_dirty: false,
            })
            .unwrap();
        use_software_group(&database, &project.id);
        let schedule = database
            .create_scheduled_workflow(
                &project.id,
                "Completion review",
                "Review completed delivery",
                0,
                scheduler::WORKFLOW_COMPLETED,
                None,
                None,
                None,
            )
            .unwrap();
        let request = database
            .enqueue_scheduled_workflow_now(&schedule.id)
            .unwrap()
            .runs
            .remove(0);
        let dispatch = database
            .dispatch_scheduled_workflow_run(&request.id)
            .unwrap();
        let profile = database.default_agent_profile(&project.id).unwrap();
        let session = database
            .create_session(&project.id, "codex", "completion-fixture", &profile, &[])
            .unwrap();
        let run_id = "completed-workflow-run";
        {
            let connection = database.lock().unwrap();
            connection
                .execute(
                    "INSERT INTO task_runs(id,session_id,prompt,state,started_at)
                 VALUES(?1,?2,'Explain the fixture','completed',?3)",
                    params![run_id, session.id, now()],
                )
                .unwrap();
            let final_step = &dispatch.workflow.steps.last().unwrap().id;
            connection
                .execute(
                    "DELETE FROM workflow_steps WHERE workflow_id=?1 AND id!=?2",
                    params![dispatch.workflow.id, final_step],
                )
                .unwrap();
            connection.execute(
                "UPDATE workflow_steps SET run_id=?2,session_id=?3,state='completed' WHERE id=?1",
                params![final_step, run_id, session.id],
            ).unwrap();
            connection.execute(
                "UPDATE delivery_workflows SET state='completed',completed_at='2100-01-01T00:00:00Z' WHERE id=?1",
                [&dispatch.workflow.id],
            ).unwrap();
        }
        database.quality_fixture_register_run(run_id);
        {
            let connection = database.lock().unwrap();
            // Seed accepted quality evidence so the quality gate cannot mask a self-trigger.
            connection.execute(
                "UPDATE quality_tasks SET document=json_set(document,'$.requirements',json('[]'),'$.acceptedRevision',json_extract(document,'$.revision')) WHERE session_id=?1",
                [&session.id],
            ).unwrap();
            quality::require_run(&connection, run_id, true).unwrap();
        }
        database.evaluate_schedules("2100-01-02T00:00:00Z").unwrap();
        let refreshed = database
            .list_scheduled_workflows(&project.id)
            .unwrap()
            .remove(0);
        assert_eq!(refreshed.runs.len(), 1);
        assert_eq!(refreshed.runs[0].state, scheduler::RUN_COMPLETED);
    }

    #[test]
    fn project_delete_succeeds_when_vacuum_fails() {
        use rusqlite::ffi;
        unsafe extern "C" fn deny_attach(
            _: *mut std::ffi::c_void,
            action: std::ffi::c_int,
            _: *const std::ffi::c_char,
            _: *const std::ffi::c_char,
            _: *const std::ffi::c_char,
            _: *const std::ffi::c_char,
        ) -> std::ffi::c_int {
            if action == ffi::SQLITE_ATTACH {
                ffi::SQLITE_DENY
            } else {
                ffi::SQLITE_OK
            }
        }
        let database = Database::open(Path::new(":memory:")).unwrap();
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".into(),
                workspace_path: std::env::temp_dir().to_string_lossy().into_owned(),
                workspace_kind: "folder".into(),
                branch: String::new(),
                is_dirty: false,
            })
            .unwrap();
        {
            let connection = database.lock().unwrap();
            // SQLite issues an internal ATTACH when it runs VACUUM.
            unsafe {
                ffi::sqlite3_set_authorizer(
                    connection.handle(),
                    Some(deny_attach),
                    std::ptr::null_mut(),
                )
            };
            assert!(connection.execute_batch("VACUUM").is_err());
        }
        database.delete_project_permanently(&project.id).unwrap();
        assert!(database.get_project(&project.id).is_err());
    }

    #[test]
    fn interval_scheduler_catches_up_once_without_flooding_the_queue() {
        let root = std::env::temp_dir().join(format!("cnerd-interval-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: String::new(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let schedule = database
            .create_scheduled_workflow(
                &project.id,
                "Hourly check",
                "Inspect a bounded delivery checkpoint",
                0,
                scheduler::INTERVAL,
                None,
                Some(60),
                None,
            )
            .expect("create interval schedule");
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "UPDATE scheduled_workflows SET next_run_at = ?2 WHERE id = ?1",
                    params![schedule.id, "2026-08-25T12:00:00Z"],
                )
                .expect("make schedule overdue");
        }

        let evaluation = "2026-08-25T15:05:00Z";
        assert!(database.evaluate_schedules(evaluation).expect("catch up"));
        assert!(!database.evaluate_schedules(evaluation).expect("recheck"));
        let restored = database
            .list_scheduled_workflows(&project.id)
            .expect("restore interval")
            .remove(0);
        assert_eq!(restored.runs.len(), 1);
        assert_eq!(restored.runs[0].state, scheduler::PENDING);
        assert_eq!(
            restored.next_run_at.as_deref(),
            Some("2026-08-25T16:00:00+00:00")
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn git_schedule_queues_only_clean_to_dirty_edges() {
        let root = std::env::temp_dir().join(format!("cnerd-git-edge-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "git".to_string(),
                branch: "main".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let schedule = database
            .create_scheduled_workflow(
                &project.id,
                "Review Git changes",
                "Review the new local Git changes",
                1,
                scheduler::GIT_DIRTY,
                None,
                None,
                None,
            )
            .expect("create Git schedule");

        assert!(
            database
                .record_git_condition(&schedule.id, true, "2026-08-25T12:00:00Z")
                .expect("record dirty edge")
        );
        assert!(
            !database
                .record_git_condition(&schedule.id, true, "2026-08-25T12:01:00Z")
                .expect("ignore repeated dirty state")
        );
        database
            .record_git_condition(&schedule.id, false, "2026-08-25T12:02:00Z")
            .expect("rearm when clean");
        assert!(
            database
                .record_git_condition(&schedule.id, true, "2026-08-25T12:03:00Z")
                .expect("record next edge")
        );
        let restored = database
            .list_scheduled_workflows(&project.id)
            .expect("restore Git schedule")
            .remove(0);
        assert_eq!(restored.runs.len(), 2);

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn git_schedules_resolve_their_pinned_environment_and_pause_when_it_is_unhealthy() {
        let root = std::env::temp_dir().join(format!("cnerd-git-environment-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "git".to_string(),
                branch: "main".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let timestamp = now();
        let managed_path = root.join("managed-worktree");
        fs::create_dir_all(&managed_path).expect("create managed fixture path");
        let managed = Environment {
            id: Uuid::new_v4().to_string(),
            project_id: project.id.clone(),
            name: "Managed review".to_string(),
            kind: EnvironmentKind::ManagedWorktree,
            workspace_path: managed_path.to_string_lossy().to_string(),
            base_commit: Some("0123456789012345678901234567890123456789".to_string()),
            branch: Some("cnerd/managed-review".to_string()),
            state: EnvironmentState::Ready,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            archived_at: None,
            removed_at: None,
            last_error: None,
        };
        database
            .insert_environment(&managed)
            .expect("insert managed environment");
        let schedule = database
            .create_scheduled_workflow_with_environment_policy(
                &project.id,
                "Managed Git review",
                "Review changes in the managed environment",
                1,
                "manual",
                scheduler::GIT_DIRTY,
                None,
                None,
                None,
                Some(&managed.id),
            )
            .expect("create managed Git schedule");

        let scheduled = database
            .git_condition_schedules()
            .expect("resolve Git schedules");
        assert_eq!(scheduled.len(), 1);
        assert_eq!(scheduled[0].0, schedule.id);
        assert_eq!(scheduled[0].1.id, managed.id);
        assert_eq!(scheduled[0].1.workspace_path, managed.workspace_path);

        database
            .save_workspace_mode(crate::product_mode::WorkspaceMode::Advanced)
            .unwrap();
        let read_schedule = || {
            database
                .list_scheduled_workflows(&project.id)
                .unwrap()
                .remove(0)
        };
        fs::remove_dir(&managed_path).unwrap();
        assert!(scheduler::tick_at(&database, "2026-09-02T14:00:00Z").unwrap());
        assert_eq!(read_schedule().state, scheduler::ACTIVE);
        assert!(read_schedule().last_error.unwrap().contains("failure 1"));
        fs::create_dir(&managed_path).unwrap();
        assert!(scheduler::tick_at(&database, "2026-09-02T14:01:00Z").unwrap());
        assert!(read_schedule().last_error.is_none());
        fs::remove_dir(&managed_path).unwrap();
        for minute in 2..=4 {
            assert!(
                scheduler::tick_at(&database, &format!("2026-09-02T14:0{minute}:00Z")).unwrap()
            );
            assert_eq!(
                read_schedule().state,
                if minute == 4 {
                    scheduler::PAUSED
                } else {
                    scheduler::ACTIVE
                }
            );
        }
        database
            .set_scheduled_workflow_state(&schedule.id, scheduler::ACTIVE)
            .unwrap();

        database
            .set_environment_state(&managed.id, EnvironmentState::Archived, None)
            .expect("archive managed fixture");
        assert!(
            database
                .evaluate_schedules("2026-09-02T15:00:00Z")
                .expect("pause unhealthy schedule")
        );
        let paused = database
            .list_scheduled_workflows(&project.id)
            .expect("reload schedule")
            .remove(0);
        assert_eq!(paused.state, scheduler::PAUSED);
        assert!(
            paused
                .last_error
                .as_deref()
                .is_some_and(|error| { error.contains("environment is not ready") })
        );
        assert!(
            database
                .set_scheduled_workflow_state(&schedule.id, scheduler::ACTIVE)
                .is_err()
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn legacy_fixed_profiles_migrate_without_changing_identity() {
        let root = std::env::temp_dir().join(format!("cnerd-profile-migration-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database_path = root.join("history.sqlite3");
        let connection = Connection::open(&database_path).expect("open legacy database");
        connection
            .execute_batch(
                "CREATE TABLE projects (
                    id TEXT PRIMARY KEY, name TEXT NOT NULL, workspace_path TEXT NOT NULL UNIQUE,
                    workspace_kind TEXT NOT NULL DEFAULT 'folder', branch TEXT NOT NULL,
                    is_dirty INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL, default_provider_id TEXT NOT NULL
                 );
                 INSERT INTO projects VALUES(
                    'project', 'Fixture', '/tmp/profile-migration', 'folder', 'local', 0,
                    '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'codex'
                 );
                 CREATE TABLE agent_profiles (
                    id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id),
                    role TEXT NOT NULL, name TEXT NOT NULL, description TEXT NOT NULL,
                    instructions TEXT NOT NULL, sandbox_mode TEXT NOT NULL,
                    context_file_limit INTEGER NOT NULL, context_token_budget INTEGER NOT NULL,
                    run_seconds INTEGER NOT NULL, tool_call_limit INTEGER NOT NULL,
                    is_default INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL, UNIQUE(project_id, role)
                 );
                 INSERT INTO agent_profiles VALUES(
                    'legacy-builder', 'project', 'builder', 'Legacy Builder', 'Existing description',
                    'Preserved contract', 'workspace-write', 7, 21000, 1200, 44, 1,
                    '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'
                 );",
            )
            .expect("create legacy profile schema");
        drop(connection);

        let database = Database::open(&database_path).expect("migrate database");
        let profile = database
            .get_agent_profile("legacy-builder")
            .expect("preserve profile id");
        assert_eq!(profile.id, "legacy-builder");
        assert_eq!(profile.kind, agent_profiles::BUILTIN);
        assert_eq!(profile.base_role.as_deref(), Some(agent_profiles::BUILDER));
        assert_eq!(profile.base_instructions, "Preserved contract");
        assert_eq!(profile.revision, 1);

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn legacy_default_contracts_upgrade_without_losing_project_customization() {
        let root = std::env::temp_dir().join(format!("cnerd-contract-upgrade-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database =
            Database::open(&root.join("history.sqlite3")).expect("open fixture database");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        database
            .list_agent_profiles(&project.id)
            .expect("create protected profiles");

        {
            let connection = database.lock().expect("lock database");
            for profile in agent_profiles::defaults() {
                let legacy_instructions =
                    agent_profiles::legacy_base_instructions_for_role(profile.role)
                        .expect("legacy instructions");
                let legacy_description = agent_profiles::legacy_description_for_role(profile.role)
                    .expect("legacy description");
                let project_addition = format!("Project rule for {}.", profile.role);
                let legacy_effective =
                    agent_profiles::effective_instructions(legacy_instructions, &project_addition);
                connection
                    .execute(
                        "UPDATE agent_profiles
                         SET description = ?3, base_instructions = ?4,
                             additional_instructions = ?5, instructions = ?6
                         WHERE project_id = ?1 AND role = ?2",
                        params![
                            project.id,
                            profile.role,
                            legacy_description,
                            legacy_instructions,
                            project_addition,
                            legacy_effective
                        ],
                    )
                    .expect("restore legacy contract");
            }
            connection
                .execute(
                    "UPDATE agent_profiles
                     SET name = 'Project Builder', context_file_limit = 7
                     WHERE project_id = ?1 AND role = 'builder'",
                    [&project.id],
                )
                .expect("customize builder settings");
        }

        use_software_group(&database, &project.id);
        let upgraded = database
            .list_agent_profiles(&project.id)
            .expect("upgrade protected contracts");
        for profile in upgraded.iter().filter(|profile| profile.kind == "builtin") {
            let expected = agent_profiles::default_for_role(&profile.role).expect("new default");
            let project_addition = format!("Project rule for {}.", profile.role);
            assert_eq!(profile.base_instructions, expected.instructions);
            assert_eq!(profile.description, expected.description);
            assert_eq!(profile.additional_instructions, project_addition);
            assert_eq!(
                profile.instructions,
                agent_profiles::effective_instructions(expected.instructions, &project_addition)
            );
            assert_eq!(profile.revision, 2);
        }
        let builder = upgraded
            .iter()
            .find(|profile| profile.role == agent_profiles::BUILDER)
            .expect("upgraded builder");
        assert_eq!(builder.name, "Project Builder");
        assert_eq!(builder.context_file_limit, 7);

        let unchanged = database
            .list_agent_profiles(&project.id)
            .expect("reload upgraded contracts");
        assert!(
            unchanged
                .iter()
                .filter(|profile| profile.kind == "builtin")
                .all(|profile| profile.revision == 2)
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn custom_profile_lifecycle_and_session_snapshots_are_immutable() {
        let root = std::env::temp_dir().join(format!("cnerd-profile-lifecycle-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database =
            Database::open(&root.join("history.sqlite3")).expect("open fixture database");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".to_string(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let custom = database
            .create_agent_profile(
                &project.id,
                "Accessibility Guide",
                "Checks product accessibility",
                "Review semantics, keyboard access, and readable feedback.",
                agent_profiles::READ_ONLY,
                6,
                18_000,
                900,
                24,
                &AgentExecutionTarget::default(),
            )
            .expect("create custom profile");
        assert_eq!(custom.kind, agent_profiles::CUSTOM);
        assert!(custom.project_id.is_empty());
        assert!(
            database
                .list_agent_profiles(&project.id)
                .expect("list initially unlinked profiles")
                .iter()
                .all(|profile| profile.id != custom.id)
        );
        let local_library = database
            .list_agent_library(&project.id)
            .expect("list local library");
        assert_eq!(local_library.len(), 1);
        assert!(!local_library[0].linked);
        assert!(
            database
                .create_agent_profile(
                    &project.id,
                    "accessibility guide",
                    "Duplicate",
                    "Duplicate instructions",
                    agent_profiles::READ_ONLY,
                    6,
                    18_000,
                    900,
                    24,
                    &AgentExecutionTarget::default(),
                )
                .is_err()
        );
        let second_root = root.join("second-project");
        fs::create_dir_all(&second_root).expect("create second project folder");
        let second_project = database
            .upsert_project(&WorkspaceStatus {
                name: "Second fixture".to_string(),
                workspace_path: second_root.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create second project");
        let library = database
            .list_agent_library(&second_project.id)
            .expect("list central library");
        assert_eq!(library.len(), 1);
        assert!(!library[0].linked);
        assert!(
            database
                .list_agent_profiles(&second_project.id)
                .expect("list unlinked second-project profiles")
                .iter()
                .all(|profile| profile.id != custom.id)
        );
        database
            .set_agent_profile_link(&second_project.id, &custom.id, true)
            .expect("link central agent to second project");
        assert!(
            database
                .list_agent_profiles(&second_project.id)
                .expect("list linked second-project profiles")
                .iter()
                .any(|profile| profile.id == custom.id)
        );
        database
            .set_agent_profile_link(&second_project.id, &custom.id, false)
            .expect("unlink central agent from second project");

        database
            .set_agent_profile_link(&project.id, &custom.id, true)
            .expect("link central agent to its creating project");
        let custom = database
            .get_agent_profile_for_project(&project.id, &custom.id)
            .expect("load linked custom profile for the project");

        database
            .set_default_agent_profile(&project.id, &custom.id)
            .expect("set custom default");
        assert!(
            database
                .set_agent_profile_state(&custom.id, "archived")
                .is_err()
        );
        assert!(
            database
                .set_agent_profile_link(&project.id, &custom.id, false)
                .is_err()
        );
        assert!(database.delete_agent_profile(&custom.id).is_err());
        let builder = database
            .list_agent_profiles(&project.id)
            .expect("list profiles")
            .into_iter()
            .find(|profile| profile.role == agent_profiles::BUILDER)
            .expect("builder profile");
        database
            .set_default_agent_profile(&project.id, &builder.id)
            .expect("reassign default");

        let skills = vec![AvailableSkillSnapshot {
            name: "common-sense-ui".to_string(),
            description: "UI guidance".to_string(),
            version: "1.0.0".to_string(),
            fingerprint: "abc123".to_string(),
            source: "CNERD".to_string(),
        }];
        let session = database
            .create_session(&project.id, "codex", "thread-custom", &custom, &skills)
            .expect("start custom session");
        assert!(
            database
                .set_agent_profile_state(&custom.id, "archived")
                .is_err()
        );
        assert!(
            database
                .set_agent_profile_link(&project.id, &custom.id, false)
                .is_err()
        );
        assert!(database.delete_agent_profile(&custom.id).is_err());
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "UPDATE agent_sessions SET state = 'ended', ended_at = ?2 WHERE id = ?1",
                    params![session.id, now()],
                )
                .expect("end fixture session");
        }
        database
            .set_agent_profile_state(&custom.id, "archived")
            .expect("archive custom profile");
        database
            .set_agent_profile_state(&custom.id, "active")
            .expect("restore custom profile");
        let updated_target = AgentExecutionTarget {
            provider_id: crate::providers::ANTHROPIC_PROVIDER_ID.to_string(),
            connection_id: crate::providers::CLAUDE_CLI_CONNECTION_ID.to_string(),
            model_policy: "pinned".to_string(),
            model_id: Some("sonnet".to_string()),
            reasoning_effort: None,
        };
        let updated_profile = database
            .update_agent_profile(
                &custom.id,
                "Accessibility Guide",
                "Updated description",
                "Updated future instructions",
                "",
                agent_profiles::READ_ONLY,
                6,
                18_000,
                900,
                24,
                &updated_target,
            )
            .expect("update future profile");
        assert_eq!(updated_profile.description, "Updated description");
        assert_eq!(updated_profile.default_execution_target, updated_target);

        let restored_session = database
            .list_sessions(&project.id)
            .expect("list sessions")
            .into_iter()
            .find(|candidate| candidate.id == session.id)
            .expect("historical session");
        assert_eq!(
            restored_session.agent_profile_instructions,
            "Review semantics, keyboard access, and readable feedback."
        );
        assert_eq!(restored_session.available_skills, skills);
        assert!(database.delete_agent_profile(&builder.id).is_err());
        database
            .delete_agent_profile(&custom.id)
            .expect("delete custom profile after its session ends");
        assert!(database.get_agent_profile(&custom.id).is_err());
        let preserved_session = database
            .list_sessions(&project.id)
            .expect("list sessions after deleting profile")
            .into_iter()
            .find(|candidate| candidate.id == session.id)
            .expect("keep historical session snapshot");
        assert_eq!(preserved_session.agent_profile_name, "Accessibility Guide");

        let disposable = database
            .create_agent_profile(
                &project.id,
                "Disposable Guide",
                "Validates an unlinked master lifecycle",
                "Review the requested work and report a concise result.",
                agent_profiles::READ_ONLY,
                4,
                12_000,
                600,
                12,
                &AgentExecutionTarget::default(),
            )
            .expect("create disposable unlinked master");
        database
            .update_agent_profile(
                &disposable.id,
                "Disposable Guide",
                "Updated while still unlinked",
                "Review the requested work and report a concise verified result.",
                "",
                agent_profiles::READ_ONLY,
                4,
                12_000,
                600,
                12,
                &disposable.default_execution_target,
            )
            .expect("edit unlinked master");
        assert_eq!(
            database
                .get_agent_profile(&disposable.id)
                .expect("load unlinked master")
                .description,
            "Updated while still unlinked"
        );
        database
            .delete_agent_profile(&disposable.id)
            .expect("delete unlinked master");
        assert!(database.get_agent_profile(&disposable.id).is_err());

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn efficiency_receipts_use_last_turn_provider_totals_and_partial_coverage() {
        let root = std::env::temp_dir().join(format!("cnerd-efficiency-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database =
            Database::open(&root.join("history.sqlite3")).expect("open fixture database");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Fixture".into(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".into(),
                branch: "local".into(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let session = database
            .create_session(&project.id, "codex", "thread-efficiency", &profile, &[])
            .expect("create session");
        let selection = ContextSelection {
            strategy: "test".into(),
            index_revision: "1".into(),
            indexed_at: now(),
            candidate_files: 10,
            candidate_bytes: 100_000,
            candidate_decisions: 0,
            selected_files: vec![],
            selected_decisions: vec![],
            selected_bytes: 4_000,
            decision_characters: 0,
            estimated_tokens: 1_000,
            file_limit: 8,
            token_budget: 24_000,
            budget_limited: false,
            reduction_percent: 96.0,
            truncated: false,
            manifest: String::new(),
        };
        let mut dispatch = database
            .create_run(
                &session.id,
                "Fix README typo",
                &[],
                &selection,
                "Fix README typo",
                &[],
                true,
                WebResearchMode::Disabled,
            )
            .expect("create run");
        let decision = RoutingDecision {
            run_id: None,
            policy_version: "test".into(),
            requested_override: None,
            recommended_tier: RoutingTier::Economy,
            resolved_tier: RoutingTier::Economy,
            model_id: Some("gpt-5.6-luna".into()),
            model_display_name: "GPT-5.6 Luna".into(),
            effort: Some("low".into()),
            baseline_model_id: Some("gpt-5.6-terra".into()),
            baseline_model_display_name: Some("GPT-5.6 Terra".into()),
            reasons: vec!["Small documentation task".into()],
            routing_available: true,
            rerouted_from_model_id: None,
            rerouted_to_model_id: None,
            reroute_reason: None,
            catalog_revision: "test".into(),
            created_at: now(),
        };
        dispatch.routing_decision = Some(
            database
                .save_routing_decision(&dispatch.run.id, &decision)
                .expect("save routing"),
        );
        database
            .record_runtime_message(
                &dispatch.run.id,
                &json!({
                    "method": "thread/tokenUsage/updated",
                    "params": { "tokenUsage": {
                        "last": {
                            "inputTokens": 100,
                            "cachedInputTokens": 40,
                            "cacheWriteInputTokens": 10,
                            "outputTokens": 20,
                            "reasoningOutputTokens": 5,
                            "totalTokens": 120
                        },
                        "total": { "inputTokens": 9999, "outputTokens": 9999 },
                        "modelContextWindow": 400000
                    }}
                }),
            )
            .expect("record usage");
        database
            .record_runtime_message(
                &dispatch.run.id,
                &json!({ "method": "turn/completed", "params": { "turn": { "status": "completed" }}}),
            )
            .expect("complete run");

        let legacy = database
            .create_run(
                &session.id,
                "Old task",
                &[],
                &selection,
                "Old task",
                &[],
                true,
                WebResearchMode::Disabled,
            )
            .expect("create legacy run");
        database
            .mark_run_failed(&legacy.run.id, "legacy fixture complete")
            .expect("finish legacy fixture before the next run");
        let recoverable = database
            .create_run(
                &session.id,
                "Recoverable task",
                &[],
                &selection,
                "Recoverable task",
                &[],
                true,
                WebResearchMode::Disabled,
            )
            .expect("create recoverable run");
        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "UPDATE usage_records
                     SET accounting_scope = 'legacy', cost_source = 'legacy',
                         finalization_state = 'legacy', metadata = ?2
                     WHERE run_id = ?1",
                    params![
                        legacy.run.id,
                        json!({ "total": { "inputTokens": 5000 }}).to_string()
                    ],
                )
                .expect("mark legacy");
            connection
                .execute(
                    "UPDATE usage_records
                     SET accounting_scope = 'legacy', cost_source = 'legacy',
                         finalization_state = 'legacy', metadata = ?2
                     WHERE run_id = ?1",
                    params![
                        recoverable.run.id,
                        json!({ "last": {
                            "inputTokens": 30,
                            "cachedInputTokens": 0,
                            "cacheWriteInputTokens": 0,
                            "outputTokens": 10,
                            "reasoningOutputTokens": 0,
                            "totalTokens": 40
                        }})
                        .to_string()
                    ],
                )
                .expect("mark recoverable legacy");
            backfill_last_turn_usage(&connection).expect("backfill last-turn usage");
        }

        let receipts = database
            .get_efficiency_receipts(&project.id, &session.id, Some(&dispatch.run.id))
            .expect("load receipts");
        assert_eq!(
            receipts.run.as_ref().and_then(|run| run.input_tokens),
            Some(100)
        );
        assert_eq!(receipts.session.covered_run_count, 2);
        assert_eq!(receipts.session.total_run_count, 3);
        assert_eq!(receipts.session.state, "partial");

        database
            .save_session_usage_snapshot(&session.id, Some(777), Some(123), &json!({}))
            .expect("save provider total");
        let provider_receipts = database
            .get_efficiency_receipts(&project.id, &session.id, Some(&dispatch.run.id))
            .expect("load provider receipt");
        assert_eq!(
            provider_receipts.session.estimated_cost_usd_micros,
            Some(777)
        );
        assert_eq!(
            provider_receipts.project.estimated_cost_usd_micros,
            Some(777)
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn claude_history_paging_repair_and_restart_recovery_are_idempotent() {
        let root = std::env::temp_dir().join(format!("cnerd-claude-history-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");
        let database = Database::open(&root.join("history.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Claude fixture".into(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".into(),
                branch: "local".into(),
                is_dirty: false,
            })
            .expect("create project");
        use_software_group(&database, &project.id);
        let profile = database
            .default_agent_profile(&project.id)
            .expect("load profile");
        let target = AgentExecutionTarget {
            provider_id: providers::ANTHROPIC_PROVIDER_ID.into(),
            connection_id: providers::CLAUDE_CLI_CONNECTION_ID.into(),
            model_policy: "auto".into(),
            model_id: None,
            reasoning_effort: None,
        };
        let session = database
            .create_session_with_target(
                &project.id,
                providers::ANTHROPIC_PROVIDER_ID,
                "claude-session",
                &profile,
                &[],
                &target,
                None,
                None,
            )
            .expect("create Claude session");
        let selection = ContextSelection {
            strategy: "test".into(),
            index_revision: "1".into(),
            indexed_at: now(),
            candidate_files: 0,
            candidate_bytes: 0,
            candidate_decisions: 0,
            selected_files: vec![],
            selected_decisions: vec![],
            selected_bytes: 0,
            decision_characters: 0,
            estimated_tokens: 0,
            file_limit: 8,
            token_budget: 24_000,
            budget_limited: false,
            reduction_percent: 100.0,
            truncated: false,
            manifest: String::new(),
        };
        let routing = || RoutingDecision {
            run_id: None,
            policy_version: "claude-target-v1".into(),
            requested_override: None,
            recommended_tier: RoutingTier::Balanced,
            resolved_tier: RoutingTier::Balanced,
            model_id: Some("default".into()),
            model_display_name: "Claude default".into(),
            effort: None,
            baseline_model_id: None,
            baseline_model_display_name: None,
            reasons: vec!["fixture".into()],
            routing_available: true,
            rerouted_from_model_id: None,
            rerouted_to_model_id: None,
            reroute_reason: None,
            catalog_revision: "fixture".into(),
            created_at: now(),
        };
        let mut completed_runs = Vec::new();
        for prompt in ["first turn", "second turn"] {
            let run = database
                .create_run(
                    &session.id,
                    prompt,
                    &[],
                    &selection,
                    prompt,
                    &[],
                    false,
                    WebResearchMode::Disabled,
                )
                .expect("create run");
            database
                .save_routing_decision(&run.run.id, &routing())
                .expect("save routing");
            database
                .record_runtime_message(
                    &run.run.id,
                    &json!({
                        "type": "system", "subtype": "init",
                        "model": "claude-sonnet-5"
                    }),
                )
                .expect("record model");
            database
                .record_runtime_message(
                    &run.run.id,
                    &json!({
                        "type": "result",
                        "usage": {
                            "input_tokens": 100,
                            "cache_read_input_tokens": 400,
                            "cache_creation_input_tokens": 50,
                            "output_tokens": 25
                        }
                    }),
                )
                .expect("record usage");
            database
                .mark_run_completed(&run.run.id)
                .expect("complete run");
            completed_runs.push(run.run.id);
        }

        let newest = database
            .session_history_page(&session.id, None, 1)
            .expect("load newest history page");
        assert_eq!(newest.runs.len(), 1);
        assert!(newest.has_more);
        assert_eq!(newest.runs[0].run.prompt, "second turn");
        let earlier = database
            .session_history_page(&session.id, Some(&newest.runs[0].run.id), 1)
            .expect("load earlier history page");
        assert_eq!(earlier.runs[0].run.prompt, "first turn");
        assert!(!earlier.has_more);

        {
            let connection = database.lock().expect("lock database");
            connection
                .execute(
                    "UPDATE routing_decisions SET model_id = 'default',
                         model_display_name = 'Claude default' WHERE run_id = ?1",
                    [&completed_runs[0]],
                )
                .expect("damage model metadata");
            connection
                .execute(
                    "UPDATE usage_records SET total_tokens = 0,
                         finalization_state = 'running' WHERE run_id = ?1",
                    [&completed_runs[0]],
                )
                .expect("damage usage metadata");
        }
        database
            .repair_claude_telemetry()
            .expect("repair telemetry");
        database
            .repair_claude_telemetry()
            .expect("repeat telemetry repair");
        let repaired = database
            .run_history(&completed_runs[0])
            .expect("load repaired run");
        assert_eq!(
            repaired
                .routing_decision
                .and_then(|decision| decision.model_id),
            Some("claude-sonnet-5".into())
        );
        assert_eq!(
            repaired.usage.as_ref().and_then(|usage| usage.input_tokens),
            Some(550)
        );
        assert_eq!(
            repaired.usage.as_ref().and_then(|usage| usage.total_tokens),
            Some(575)
        );
        assert_eq!(
            repaired.usage.map(|usage| usage.finalization_state),
            Some("unavailable".into())
        );

        let interrupted = database
            .create_run(
                &session.id,
                "interrupted turn",
                &[],
                &selection,
                "interrupted turn",
                &[],
                false,
                WebResearchMode::Disabled,
            )
            .expect("create interrupted run");
        database
            .recover_abandoned_runtimes()
            .expect("recover abandoned runtime");
        let recovered = database
            .run_history(&interrupted.run.id)
            .expect("load recovered run");
        assert_eq!(recovered.run.state, "cancelled");
        assert!(
            recovered
                .run
                .error_summary
                .as_deref()
                .is_some_and(|reason| reason.contains("restarted"))
        );
        assert!(
            database
                .get_session(&session.id)
                .expect("load session")
                .ended_at
                .is_some()
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn recorded_runtime_events_are_emitted_with_their_persisted_sequence_in_order() {
        let (root, database, session, run_id) = running_run_fixture("codex");
        let database = std::sync::Arc::new(database);
        let emitted = std::sync::Arc::new(Mutex::new(Vec::<(i64, String)>::new()));
        let writers = (0..4)
            .map(|writer| {
                let database = database.clone();
                let emitted = emitted.clone();
                let run_id = run_id.clone();
                std::thread::spawn(move || {
                    for index in 0..25 {
                        let message = json!({
                            "method": "item/agentMessage/delta",
                            "params": { "delta": format!("{writer}-{index}") }
                        });
                        let returned = database
                            .record_runtime_message_then(&run_id, &message, |sequence| {
                                emitted.lock().unwrap().push((
                                    sequence,
                                    message["params"]["delta"].as_str().unwrap().to_string(),
                                ));
                            })
                            .expect("record event");
                        assert!(returned > 0);
                    }
                })
            })
            .collect::<Vec<_>>();
        for writer in writers {
            writer.join().expect("writer thread");
        }
        let emitted = emitted.lock().unwrap().clone();
        // Concurrent writers still emit in persisted-sequence order, each once.
        assert_eq!(
            emitted
                .iter()
                .map(|(sequence, _)| *sequence)
                .collect::<Vec<_>>(),
            (1..=100).collect::<Vec<_>>()
        );
        let history = database.run_history(&run_id).expect("history");
        let persisted = history
            .events
            .iter()
            .map(|event| {
                (
                    event.sequence,
                    event.payload["params"]["delta"]
                        .as_str()
                        .unwrap()
                        .to_string(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(emitted, persisted);
        assert_eq!(history.last_sequence, Some(100));

        let page = database
            .session_history_page(&session.id, None, 20)
            .expect("history page");
        assert_eq!(page.runs.len(), 1);
        assert_eq!(page.runs[0].last_sequence, Some(100));
        drop(database);
        fs::remove_dir_all(root).expect("remove runtime event fixture");
    }

    #[test]
    fn history_reports_no_sequence_for_a_run_without_events() {
        let (root, database, session, run_id) = running_run_fixture("codex");
        assert_eq!(database.run_history(&run_id).unwrap().last_sequence, None);
        let page = database
            .session_history_page(&session.id, None, 20)
            .unwrap();
        assert_eq!(page.runs[0].last_sequence, None);
        // A failed record emits nothing.
        let mut emitted = false;
        assert!(
            database
                .record_runtime_message_then("missing-run", &json!({"type": "x"}), |_| {
                    emitted = true
                })
                .is_err()
        );
        assert!(!emitted);
        drop(database);
        fs::remove_dir_all(root).expect("remove runtime event fixture");
    }
}
