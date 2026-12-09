use serde::{Deserialize, Serialize};

use crate::application_contract::{
    ApprovalMode, ApprovalResolutionSource, CapabilitySupport, EffectivePermissionPolicy,
    EnvironmentKind, EnvironmentState, EscalationPolicy, SandboxLevel,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub workspace_path: String,
    pub workspace_kind: String,
    pub branch: String,
    pub is_dirty: bool,
    pub created_at: String,
    pub updated_at: String,
    pub default_provider_id: String,
    #[serde(default = "default_project_setup_state")]
    pub setup_state: String,
    #[serde(default)]
    pub primary_agent_group_id: Option<String>,
    #[serde(default)]
    pub applied_agent_group_revision: Option<i64>,
    #[serde(default)]
    pub applied_agent_group_snapshot: Option<String>,
    #[serde(default = "default_skill_scope_mode")]
    pub skill_scope_mode: String,
}

fn default_project_setup_state() -> String {
    "ready".to_string()
}

fn default_skill_scope_mode() -> String {
    "legacy".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStorageSummary {
    pub project: Project,
    pub detached_at: Option<String>,
    pub session_count: u64,
    pub run_count: u64,
    pub decision_count: u64,
    pub active_schedule_count: u64,
    pub estimated_storage_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub kind: EnvironmentKind,
    pub workspace_path: String,
    pub base_commit: Option<String>,
    pub branch: Option<String>,
    pub state: EnvironmentState,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub removed_at: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectArchiveExport {
    pub path: String,
    pub bytes_written: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryChange {
    pub path: String,
    pub status: String,
    pub staged: bool,
    pub unstaged: bool,
    pub untracked: bool,
    pub conflicted: bool,
    pub additions: u64,
    pub deletions: u64,
    pub binary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryStatus {
    pub project_id: String,
    pub workspace_kind: String,
    pub branch: String,
    pub detached: bool,
    pub dirty: bool,
    pub changed_file_count: usize,
    pub staged_file_count: usize,
    pub untracked_file_count: usize,
    pub conflicted_file_count: usize,
    pub additions: u64,
    pub deletions: u64,
    pub upstream: Option<String>,
    pub remote_name: Option<String>,
    pub push_snapshot: Option<RepositoryPushSnapshot>,
    pub ahead: u64,
    pub behind: u64,
    pub can_commit: bool,
    pub can_pull: bool,
    pub can_push: bool,
    pub changes: Vec<RepositoryChange>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryPushSnapshot {
    pub branch: String,
    pub upstream: String,
    pub head_oid: String,
    pub upstream_oid: String,
    pub upstream_ref: String,
    pub remote_name: String,
    pub remote_identity: String,
    pub destination_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryDiff {
    pub path: String,
    pub diff: String,
    pub binary: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryOperationResult {
    pub summary: String,
    pub status: RepositoryStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatorPrompts {
    pub agent: String,
    pub skill: String,
    pub product_review: String,
    pub team: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeProvider {
    pub id: String,
    pub name: String,
    pub description: String,
    pub availability: String,
    pub runtime_kind: String,
    pub setup_summary: String,
    pub capabilities: Vec<CapabilitySupport>,
    pub recommended: bool,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConnection {
    pub id: String,
    pub provider_id: String,
    pub name: String,
    pub connection_kind: String,
    pub base_url: Option<String>,
    pub available: bool,
    pub authenticated: bool,
    pub last_test_succeeded: Option<bool>,
    pub is_default: bool,
    pub setup_summary: String,
    pub status_detail: Option<String>,
}

/// Persisted destination for an OpenAI-compatible model server.
///
/// This is deliberately separate from `ProviderConnection`, which is the
/// runtime-facing status view returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenAICompatibleConnectionRecord {
    pub id: String,
    pub name: String,
    pub base_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentExecutionTarget {
    pub provider_id: String,
    pub connection_id: String,
    pub model_policy: String,
    pub model_id: Option<String>,
    pub reasoning_effort: Option<String>,
}

impl Default for AgentExecutionTarget {
    fn default() -> Self {
        Self {
            provider_id: crate::providers::CODEX_PROVIDER_ID.to_string(),
            connection_id: crate::providers::CODEX_CLI_CONNECTION_ID.to_string(),
            model_policy: "auto".to_string(),
            model_id: None,
            reasoning_effort: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSetupFile {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub content_preview: String,
    pub preview_truncated: bool,
    pub valid: bool,
    pub metadata: Vec<String>,
    pub scope: String,
    pub editable: bool,
    pub linked_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSetupInventory {
    pub project_id: String,
    pub scanned_at: String,
    pub guidance: Vec<ProjectSetupFile>,
    pub agents: Vec<ProjectSetupFile>,
    pub skills: Vec<ProjectSetupFile>,
    pub warnings: Vec<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySourceLocation {
    pub path: String,
    pub scope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryBundleFile {
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryProjectUsage {
    pub project_id: String,
    pub project_name: String,
    pub workspace_path: String,
    pub skill_path: String,
    pub relationship: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub id: String,
    pub kind: String,
    pub provider: String,
    pub name: String,
    pub description: String,
    pub fingerprint: String,
    pub source_path: String,
    pub source_locations: Vec<LibrarySourceLocation>,
    pub scope: String,
    pub destination_path: String,
    pub project_state: String,
    pub content_preview: String,
    pub preview_truncated: bool,
    pub valid: bool,
    pub file_count: usize,
    pub size_bytes: u64,
    pub variant_count: usize,
    pub bundle_files: Vec<LibraryBundleFile>,
    pub project_usages: Vec<LibraryProjectUsage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryInventory {
    pub project_id: String,
    pub scan_roots: Vec<String>,
    pub managed_root: Option<String>,
    pub scanned_at: String,
    pub items: Vec<LibraryItem>,
    pub exact_copy_count: usize,
    pub variant_group_count: usize,
    pub warnings: Vec<String>,
    pub truncated: bool,
    pub scan_root_results: Vec<LibraryScanRootResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryScanRootResult {
    pub root: String,
    pub status: String,
    pub scanned_directories: usize,
    pub candidate_count: usize,
    pub truncated: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillLocation {
    pub id: String,
    pub scope: String,
    pub origin: String,
    pub provider: String,
    pub path: Option<String>,
    pub plugin_id: Option<String>,
    pub plugin_name: Option<String>,
    pub enabled: bool,
    pub editable: bool,
    pub fingerprint: Option<String>,
    pub version: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub file_modified_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillInventoryItem {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub status: String,
    pub providers: Vec<String>,
    pub version: Option<String>,
    pub conflict_state: String,
    pub locations: Vec<SkillLocation>,
    pub content_preview: Option<String>,
    pub preview_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCatalogIssue {
    pub source: String,
    pub severity: String,
    pub message: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillInventory {
    pub project_id: String,
    pub scanned_at: String,
    pub items: Vec<SkillInventoryItem>,
    pub issues: Vec<SkillCatalogIssue>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PluginCatalogItem {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub short_description: String,
    pub publisher: Option<String>,
    pub category: Option<String>,
    pub capabilities: Vec<String>,
    pub version: Option<String>,
    pub installed: bool,
    pub enabled: bool,
    pub availability: String,
    pub disabled_reason: Option<String>,
    pub marketplace_name: Option<String>,
    pub marketplace_path: Option<String>,
    pub keywords: Vec<String>,
    pub auth_policy: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSearchPage {
    pub query: String,
    pub items: Vec<PluginCatalogItem>,
    pub next_cursor: Option<String>,
    pub issues: Vec<SkillCatalogIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSkillSummary {
    pub name: String,
    pub display_name: Option<String>,
    pub description: String,
    pub short_description: Option<String>,
    pub enabled: bool,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginAppSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub install_url: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginHookSummary {
    pub key: String,
    pub event_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDetail {
    pub summary: PluginCatalogItem,
    pub skills: Vec<PluginSkillSummary>,
    pub mcp_servers: Vec<String>,
    pub apps: Vec<PluginAppSummary>,
    pub hooks: Vec<PluginHookSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInstallResult {
    pub installed: bool,
    pub auth_policy: Option<String>,
    pub apps_needing_auth: Vec<PluginAppSummary>,
    pub new_session_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryImportResult {
    pub target_path: String,
    pub fingerprint: String,
    pub replaced: bool,
    pub backup_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDefinitionMutationResult {
    pub action: String,
    pub source_path: String,
    pub fingerprint: String,
    pub backup_path: Option<String>,
    pub catalog_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSkillMutationResult {
    pub action: String,
    pub project_path: String,
    pub global_path: Option<String>,
    pub backup_path: Option<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAssetRecommendation {
    pub id: String,
    pub kind: String,
    pub candidate_id: String,
    pub name: String,
    pub description: String,
    pub source_kind: String,
    pub source_path: Option<String>,
    pub fingerprint: Option<String>,
    pub score: i32,
    pub match_class: String,
    pub capability: String,
    pub reason: String,
    pub evidence: Vec<String>,
    pub rule_id: String,
    pub source_revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecommendationPreferences {
    #[serde(default = "default_recommendation_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub purpose: String,
    #[serde(default)]
    pub activity: String,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub requested_outputs: Vec<String>,
    #[serde(default)]
    pub excluded_capabilities: Vec<String>,
}

impl Default for ProjectRecommendationPreferences {
    fn default() -> Self {
        Self {
            schema_version: default_recommendation_schema_version(),
            purpose: String::new(),
            activity: String::new(),
            domain: String::new(),
            required_capabilities: Vec::new(),
            requested_outputs: Vec::new(),
            excluded_capabilities: Vec::new(),
        }
    }
}

fn default_recommendation_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecommendationContext {
    pub purpose: String,
    pub activity: String,
    pub domain: String,
    pub capabilities: Vec<String>,
    pub requested_outputs: Vec<String>,
    pub excluded_capabilities: Vec<String>,
    pub provenance: String,
    pub status: String,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecommendationExclusion {
    pub kind: String,
    pub candidate_id: String,
    pub name: String,
    pub reason_code: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecommendationVariant {
    pub source_path: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecommendationConflict {
    pub name: String,
    pub variants: Vec<ProjectRecommendationVariant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecommendationReport {
    pub report_id: String,
    pub project_id: String,
    pub scanned_at: String,
    pub project_fingerprint: String,
    pub scan_roots: Vec<String>,
    pub skills: Vec<ProjectAssetRecommendation>,
    pub agents: Vec<ProjectAssetRecommendation>,
    pub general_practices: Vec<ProjectAssetRecommendation>,
    pub excluded: Vec<ProjectRecommendationExclusion>,
    pub context: ProjectRecommendationContext,
    pub status: String,
    pub rule_version: String,
    pub warnings: Vec<String>,
    pub truncated: bool,
    pub conflicts: Vec<ProjectRecommendationConflict>,
    pub scan_root_results: Vec<LibraryScanRootResult>,
    pub library_scan_truncated: bool,
    pub project_scan_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCreationResult {
    pub library_path: String,
    pub project_path: Option<String>,
    pub fingerprint: String,
    pub catalog_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFinding {
    pub severity: String,
    pub category: String,
    pub summary: String,
    pub affected_files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubSourceItem {
    pub id: String,
    pub kind: String,
    pub provider: String,
    pub name: String,
    pub source_path: String,
    pub destination_path: String,
    pub fingerprint: String,
    pub file_count: usize,
    pub size_bytes: u64,
    pub project_state: String,
    pub review_status: String,
    pub findings: Vec<SourceFinding>,
    pub structurally_blocked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubSourceDocument {
    pub label: String,
    pub path: String,
    pub contents: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubSourceBundleFile {
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubSourceItemDetail {
    pub source_id: String,
    pub item_id: String,
    pub fingerprint: String,
    pub documents: Vec<GitHubSourceDocument>,
    pub files: Vec<GitHubSourceBundleFile>,
    pub files_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubSourceInspection {
    pub id: String,
    pub project_id: String,
    pub repository_url: String,
    pub owner: String,
    pub repository: String,
    pub requested_ref: String,
    pub resolved_commit: String,
    pub selected_path: String,
    pub license: String,
    pub signature_status: String,
    pub state: String,
    pub findings: Vec<SourceFinding>,
    pub items: Vec<GitHubSourceItem>,
    pub inspected_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct ManagedDefinition {
    pub id: String,
    pub kind: String,
    pub provider: String,
    pub scope: String,
    pub path: Option<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code)]
pub enum RunPurpose {
    Standard,
    DefinitionProposal,
    SourceReview,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentProfile {
    pub id: String,
    pub project_id: String,
    pub role: String,
    pub kind: String,
    pub state: String,
    pub base_role: Option<String>,
    pub name: String,
    pub description: String,
    pub base_instructions: String,
    pub additional_instructions: String,
    pub instructions: String,
    pub sandbox_mode: String,
    pub context_file_limit: i64,
    pub context_token_budget: i64,
    pub run_seconds: i64,
    pub tool_call_limit: i64,
    #[serde(default)]
    pub default_execution_target: AgentExecutionTarget,
    pub is_default: bool,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentLibraryEntry {
    pub profile: AgentProfile,
    pub linked: bool,
    #[serde(default = "missing_project_attachment_state")]
    pub project_state: String,
    #[serde(default)]
    pub project_path: Option<String>,
    #[serde(default)]
    pub source_fingerprint: Option<String>,
}

fn missing_project_attachment_state() -> String {
    "missing".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentGroupAgent {
    pub source_kind: String,
    pub source_id: String,
    pub name: String,
    pub description: String,
    pub position: i64,
    pub is_default: bool,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentGroupSkill {
    pub skill_id: String,
    pub name: String,
    pub description: String,
    pub source_kind: String,
    pub position: i64,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentGroup {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub state: String,
    pub revision: i64,
    pub agents: Vec<AgentGroupAgent>,
    pub skills: Vec<AgentGroupSkill>,
    pub valid: bool,
    pub project_count: i64,
    pub software_delivery: bool,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub portable_pack_id: Option<String>,
    #[serde(default)]
    pub pack_version: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentGroupDraftAgent {
    pub source_kind: String,
    pub source_id: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentGroupDraft {
    pub name: String,
    pub description: String,
    pub agents: Vec<AgentGroupDraftAgent>,
    pub skill_ids: Vec<String>,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub pack_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPackFile {
    pub path: String,
    pub encoding: String,
    pub contents: String,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPackAgent {
    pub key: String,
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub sandbox_mode: String,
    pub context_file_limit: u32,
    pub context_token_budget: u32,
    pub run_seconds: u32,
    pub tool_call_limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPackSkill {
    pub key: String,
    pub name: String,
    pub description: String,
    pub files: Vec<TeamPackFile>,
    #[serde(default)]
    pub bundled_skill_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPackMember {
    pub key: String,
    pub source_kind: String,
    pub source_id: String,
    #[serde(default)]
    pub agent_key: Option<String>,
    pub name: String,
    pub is_lead: bool,
    #[serde(default = "default_true")]
    pub included: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentTeamPackTeam {
    pub name: String,
    pub purpose: String,
    pub lead_member_key: String,
    pub members: Vec<TeamPackMember>,
    #[serde(default)]
    pub shared_skill_keys: Vec<String>,
    #[serde(default)]
    pub bundled_skill_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentTeamPackDraft {
    pub format: String,
    pub format_version: u32,
    pub pack_id: String,
    pub pack_version: String,
    pub category: String,
    pub team: AgentTeamPackTeam,
    #[serde(default)]
    pub agents: Vec<TeamPackAgent>,
    #[serde(default)]
    pub skills: Vec<TeamPackSkill>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTeamPackTemplateSummary {
    pub pack_id: String,
    pub pack_version: String,
    pub category: String,
    pub name: String,
    pub purpose: String,
    pub member_count: usize,
    pub skill_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTeamPackInspection {
    pub pack: AgentTeamPackDraft,
    pub fingerprint: String,
    pub warnings: Vec<String>,
    pub blockers: Vec<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTeamPackInstallResult {
    pub team: AgentGroup,
    pub created_agent_ids: Vec<String>,
    pub created_skill_ids: Vec<String>,
    pub reused_agent_ids: Vec<String>,
    pub reused_skill_ids: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCatalogEntry {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub source_kind: String,
    pub source_path: String,
    pub fingerprint: String,
    pub version: String,
    pub core: bool,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentGroupApplicationItem {
    pub kind: String,
    pub name: String,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentGroupApplicationPreview {
    pub project_id: String,
    pub group_id: String,
    pub group_revision: i64,
    pub preview_fingerprint: String,
    pub switching: bool,
    pub items: Vec<AgentGroupApplicationItem>,
    pub warnings: Vec<String>,
    pub blockers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSession {
    pub id: String,
    pub project_id: String,
    pub provider_id: String,
    pub provider_session_ref: String,
    #[serde(default)]
    pub execution_target: AgentExecutionTarget,
    pub workflow_run_id: Option<String>,
    pub workflow_participant_id: Option<String>,
    pub environment_id: String,
    pub agent_profile_id: Option<String>,
    pub agent_profile_name: String,
    pub agent_profile_role: String,
    pub agent_profile_description: String,
    pub agent_profile_instructions: String,
    pub available_skills: Vec<AvailableSkillSnapshot>,
    pub routing_lock: Option<SessionRoutingLock>,
    pub sandbox_mode: String,
    pub requested_sandbox_mode: SandboxLevel,
    pub machine_permission_ceiling: SandboxLevel,
    pub approval_mode: ApprovalMode,
    pub escalation_policy: EscalationPolicy,
    pub permission_clamp_reason: Option<String>,
    pub context_file_limit: i64,
    pub context_token_budget: i64,
    pub run_seconds: i64,
    pub tool_call_limit: i64,
    pub state: String,
    pub started_at: String,
    pub last_activity_at: String,
    pub ended_at: Option<String>,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableSkillSnapshot {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
    pub fingerprint: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRoutingLock {
    pub tier: RoutingTier,
    pub model_id: Option<String>,
    pub model_display_name: String,
    pub effort: Option<String>,
    pub source: String,
    pub reason: String,
    pub locked_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSuggestion {
    pub name: String,
    pub description: String,
    pub source: String,
    pub automatic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundledSkill {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub version: String,
    pub core: bool,
    #[serde(default)]
    pub opt_in_only: bool,
    pub fingerprint: String,
    pub license: String,
    pub source: String,
    pub installed_state: String,
    pub destination_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionProposal {
    pub id: String,
    pub project_id: String,
    pub target_kind: String,
    pub target_id: Option<String>,
    pub base_revision: Option<i64>,
    pub draft_fingerprint: String,
    pub proposed_name: String,
    pub proposed_description: String,
    pub proposed_instructions: String,
    pub rationale: String,
    pub run_id: String,
    pub state: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskCodexHistorySummary {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub target_kind: String,
    pub target_id: Option<String>,
    pub target_name: String,
    pub target_path: Option<String>,
    pub question: String,
    pub state: String,
    pub has_proposal: bool,
    pub session_id: Option<String>,
    pub run_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskCodexHistoryEntry {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub target_kind: String,
    pub target_id: Option<String>,
    pub target_name: String,
    pub target_path: Option<String>,
    pub question: String,
    pub base_name: String,
    pub base_description: String,
    pub base_instructions: String,
    pub draft_fingerprint: String,
    pub proposed_name: Option<String>,
    pub proposed_description: Option<String>,
    pub proposed_instructions: Option<String>,
    pub rationale: Option<String>,
    pub session_id: Option<String>,
    pub run_id: Option<String>,
    pub proposal_id: Option<String>,
    pub state: String,
    pub error_summary: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStep {
    pub id: String,
    pub workflow_id: String,
    pub position: i64,
    pub role: String,
    pub name: String,
    pub instructions: String,
    pub state: String,
    pub session_id: Option<String>,
    pub run_id: Option<String>,
    pub retry_count: i64,
    pub auto_continue: bool,
    pub handoff_note: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub attempts: Vec<WorkflowStepAttempt>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStepAttempt {
    pub id: String,
    pub step_id: String,
    pub attempt: i64,
    pub session_id: String,
    pub run_id: String,
    pub state: String,
    pub started_at: String,
    pub ended_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryWorkflow {
    pub id: String,
    pub project_id: String,
    pub environment_id: String,
    pub name: String,
    pub objective: String,
    pub state: String,
    pub retry_limit: i64,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub steps: Vec<WorkflowStep>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStepLaunch {
    pub workflow_id: String,
    pub step_id: String,
    pub environment_id: String,
    pub profile_id: String,
    pub prompt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTemplatePhase {
    pub id: String,
    pub position: i64,
    pub phase_kind: String,
    pub name: String,
    pub instructions: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTemplate {
    pub id: String,
    pub project_id: Option<String>,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub state: String,
    pub revision: i64,
    pub phases: Vec<WorkflowTemplatePhase>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollaborationParticipantInput {
    pub participant_id: String,
    pub agent_profile_id: String,
    pub execution_target: AgentExecutionTarget,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartCollaborationRequest {
    pub project_id: String,
    #[serde(default)]
    pub environment_id: Option<String>,
    pub template_slug: String,
    #[serde(default)]
    pub title: String,
    pub objective: String,
    #[serde(default)]
    pub parent_run_id: Option<String>,
    #[serde(default)]
    pub continuation_brief: Option<String>,
    #[serde(default)]
    pub attachment_paths: Vec<String>,
    pub participants: Vec<CollaborationParticipantInput>,
    #[serde(default)]
    pub finalizer_participant_id: Option<String>,
    pub review_rounds: i64,
    pub approval_policy: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollaborationParticipant {
    pub id: String,
    pub workflow_run_id: String,
    pub position: i64,
    pub agent_profile_id: String,
    pub agent_name: String,
    pub agent_role: String,
    pub agent_revision: i64,
    pub execution_target: AgentExecutionTarget,
    pub effective_sandbox_mode: String,
    pub state: String,
    pub session_id: Option<String>,
    pub active_run_id: Option<String>,
    pub completed_rounds: i64,
    pub error_summary: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowArtifact {
    pub id: String,
    pub workflow_run_id: String,
    pub participant_id: Option<String>,
    pub artifact_kind: String,
    pub round: i64,
    pub content: String,
    pub content_sha256: String,
    pub source_run_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollaborationTimelineEvent {
    pub id: String,
    pub workflow_run_id: String,
    pub sequence: i64,
    pub event_type: String,
    pub phase: String,
    pub round: i64,
    pub participant_id: Option<String>,
    pub source_participant_id: Option<String>,
    pub target_participant_id: Option<String>,
    pub artifact_id: Option<String>,
    pub source_run_id: Option<String>,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollaborationRun {
    pub id: String,
    pub project_id: String,
    pub environment_id: String,
    pub template_slug: String,
    pub template_revision: i64,
    pub title: String,
    pub objective: String,
    pub parent_run_id: Option<String>,
    pub continuation_brief: Option<String>,
    pub state: String,
    pub current_phase: String,
    pub review_rounds: i64,
    pub approval_policy: String,
    pub finalizer_participant_id: Option<String>,
    pub writer_participant_id: Option<String>,
    pub context_snapshot_json: String,
    pub input_snapshot_json: String,
    pub error_summary: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub portable_state: String,
    pub portable_relative_path: Option<String>,
    pub portable_content_sha256: Option<String>,
    pub portable_synced_at: Option<String>,
    pub portable_error: Option<String>,
    pub participants: Vec<CollaborationParticipant>,
    pub artifacts: Vec<WorkflowArtifact>,
    pub timeline: Vec<CollaborationTimelineEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscussionParticipantSummary {
    pub id: String,
    pub position: i64,
    pub agent_name: String,
    pub provider_id: String,
    pub model_id: Option<String>,
    pub state: String,
    pub session_id: Option<String>,
    pub analysis_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscussionSummary {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub objective: String,
    pub parent_run_id: Option<String>,
    pub state: String,
    pub current_phase: String,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub result_available: bool,
    pub continuation_brief: Option<String>,
    pub portable_state: String,
    pub portable_relative_path: Option<String>,
    pub portable_error: Option<String>,
    pub participants: Vec<DiscussionParticipantSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMemoryStatus {
    pub project_id: String,
    pub enabled: bool,
    pub relative_path: String,
    pub state: String,
    pub last_synced_at: Option<String>,
    pub error: Option<String>,
    pub eligible_backfill_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableProjectPreview {
    pub found: bool,
    pub valid: bool,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub relative_path: String,
    pub discussion_count: i64,
    pub session_count: i64,
    pub last_discussion_at: Option<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableBackfillResult {
    pub attempted: i64,
    pub synced: i64,
    pub failed_run_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpInputCandidate {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub size_bytes: i64,
    pub change_kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledWorkflowRun {
    pub id: String,
    pub schedule_id: String,
    pub project_id: String,
    pub environment_id: String,
    pub state: String,
    pub trigger_kind: String,
    pub trigger_ref: String,
    pub queued_at: String,
    pub dispatched_at: Option<String>,
    pub workflow_id: Option<String>,
    pub completed_at: Option<String>,
    pub status_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledWorkflow {
    pub id: String,
    pub project_id: String,
    pub environment_id: String,
    pub name: String,
    pub objective: String,
    pub retry_limit: i64,
    pub approval_policy: String,
    pub trigger_kind: String,
    pub scheduled_at: Option<String>,
    pub interval_minutes: Option<i64>,
    pub depends_on_schedule_id: Option<String>,
    pub dependency_satisfied: bool,
    pub state: String,
    pub next_run_at: Option<String>,
    pub last_evaluated_at: Option<String>,
    pub last_trigger_ref: Option<String>,
    pub last_condition_met: bool,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub runs: Vec<ScheduledWorkflowRun>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulerDispatch {
    pub scheduled_run: ScheduledWorkflowRun,
    pub workflow: DeliveryWorkflow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationCompression {
    pub id: String,
    pub session_id: String,
    pub trigger: String,
    pub state: String,
    pub provider_item_ref: Option<String>,
    pub requested_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub error_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskAttachment {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub size_bytes: i64,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebResearchMode {
    #[default]
    Disabled,
    Live,
}

impl WebResearchMode {
    pub fn as_storage_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Live => "live",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRun {
    pub id: String,
    pub session_id: String,
    pub prompt: String,
    pub assembled_prompt: Option<String>,
    pub applied_skills: Vec<String>,
    pub skill_check_enabled: bool,
    pub web_research_mode: WebResearchMode,
    pub attachments: Vec<TaskAttachment>,
    pub run_purpose: String,
    pub state: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub error_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexedFile {
    pub path: String,
    pub language: String,
    pub size_bytes: i64,
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDecision {
    pub id: String,
    pub project_id: String,
    pub category: String,
    pub summary: String,
    pub state: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextIndex {
    pub project_id: String,
    pub revision: String,
    pub indexed_at: String,
    pub total_files: i64,
    pub total_bytes: i64,
    pub truncated: bool,
    pub files: Vec<IndexedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextFileSelection {
    pub path: String,
    pub language: String,
    pub size_bytes: i64,
    pub score: i64,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextDecisionSelection {
    pub id: String,
    pub category: String,
    pub summary: String,
    pub score: i64,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextSelection {
    pub strategy: String,
    pub index_revision: String,
    pub indexed_at: String,
    pub candidate_files: i64,
    pub candidate_bytes: i64,
    #[serde(default)]
    pub candidate_decisions: i64,
    pub selected_files: Vec<ContextFileSelection>,
    #[serde(default)]
    pub selected_decisions: Vec<ContextDecisionSelection>,
    pub selected_bytes: i64,
    #[serde(default)]
    pub decision_characters: i64,
    pub estimated_tokens: i64,
    #[serde(default)]
    pub file_limit: i64,
    #[serde(default)]
    pub token_budget: i64,
    #[serde(default)]
    pub budget_limited: bool,
    pub reduction_percent: f64,
    pub truncated: bool,
    pub manifest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextAudit {
    pub id: String,
    pub run_id: String,
    pub project_id: String,
    pub selection: ContextSelection,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoutingTier {
    Economy,
    Balanced,
    Deep,
}

impl RoutingTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Economy => "economy",
            Self::Balanced => "balanced",
            Self::Deep => "deep",
        }
    }
}

pub type RoutingOverride = Option<RoutingTier>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeModel {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub is_default: bool,
    pub input_modalities: Vec<String>,
    pub supported_efforts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingDecision {
    pub run_id: Option<String>,
    pub policy_version: String,
    pub requested_override: RoutingOverride,
    pub recommended_tier: RoutingTier,
    pub resolved_tier: RoutingTier,
    pub model_id: Option<String>,
    pub model_display_name: String,
    pub effort: Option<String>,
    pub baseline_model_id: Option<String>,
    pub baseline_model_display_name: Option<String>,
    pub reasons: Vec<String>,
    pub routing_available: bool,
    pub rerouted_from_model_id: Option<String>,
    pub rerouted_to_model_id: Option<String>,
    pub reroute_reason: Option<String>,
    pub catalog_revision: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunPlanPreview {
    pub context_selection: ContextSelection,
    pub routing_decision: RoutingDecision,
    pub routing_options: Vec<RoutingDecision>,
    pub skill_suggestions: Vec<SkillSuggestion>,
    pub routing_locked: bool,
    pub risk_escalation_recommended: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CostSource {
    ProviderEstimate,
    CatalogEstimate,
    MixedEstimate,
    Unavailable,
    Legacy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EfficiencyReceipt {
    pub scope: String,
    pub state: String,
    pub estimated_cost_usd_micros: Option<i64>,
    pub routing_savings_usd_micros: Option<i64>,
    pub cache_savings_usd_micros: Option<i64>,
    pub headline_savings_usd_micros: Option<i64>,
    pub provider_credits_micros: Option<i64>,
    pub input_tokens: Option<i64>,
    pub cached_input_tokens: Option<i64>,
    pub cache_write_input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub reasoning_output_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub routing_decision: Option<RoutingDecision>,
    pub context_reduction_percent: Option<f64>,
    pub context_potential_tokens_avoided: Option<i64>,
    pub cost_source: CostSource,
    pub rate_card_version: Option<String>,
    pub covered_run_count: i64,
    pub total_run_count: i64,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EfficiencyReceipts {
    pub run: Option<EfficiencyReceipt>,
    pub session: EfficiencyReceipt,
    pub project: EfficiencyReceipt,
}

#[allow(dead_code)]
pub type EfficiencyTotals = EfficiencyReceipt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDispatch {
    pub run: TaskRun,
    pub context_audit: ContextAudit,
    pub routing_decision: Option<RoutingDecision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentEvent {
    pub id: String,
    pub run_id: String,
    pub sequence: i64,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub id: String,
    pub session_id: String,
    pub run_id: String,
    pub event_id: String,
    pub provider_request_id: String,
    pub action_type: String,
    pub summary: String,
    pub state: String,
    pub requested_at: String,
    pub resolved_at: Option<String>,
    pub resolution_source: Option<ApprovalResolutionSource>,
    pub resolution_rule: Option<String>,
    pub resolution_reason: Option<String>,
    pub effective_sandbox_mode: String,
}

impl AgentSession {
    pub fn permission_policy(&self) -> EffectivePermissionPolicy {
        EffectivePermissionPolicy {
            requested: self.requested_sandbox_mode,
            machine_ceiling: self.machine_permission_ceiling,
            effective: SandboxLevel::from_storage(&self.sandbox_mode)
                .unwrap_or(SandboxLevel::ReadOnly),
            approval_mode: self.approval_mode,
            escalation_policy: self.escalation_policy,
            clamp_reason: self.permission_clamp_reason.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRecord {
    pub run_id: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cached_tokens: Option<i64>,
    pub cache_write_tokens: Option<i64>,
    pub reasoning_output_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub context_tokens: Option<i64>,
    pub tool_calls: i64,
    pub accounting_scope: String,
    pub accounting_version: String,
    pub calculated_cost_usd_micros: Option<i64>,
    pub provider_cost_usd_micros: Option<i64>,
    pub provider_credits_micros: Option<i64>,
    pub routing_savings_usd_micros: Option<i64>,
    pub cache_savings_usd_micros: Option<i64>,
    pub cost_source: String,
    pub rate_card_version: Option<String>,
    pub finalization_state: String,
    pub updated_at: Option<String>,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapState {
    pub projects: Vec<Project>,
    pub selected_project_id: Option<String>,
    pub skill_library_roots: Vec<String>,
}

/// Builds the envelope every runtime adapter emits to the UI.
///
/// A persisted event carries its run and the `sequence` that
/// `Database::record_runtime_message_then` assigned to it, and is emitted in
/// that order. An event that is not persisted (lifecycle markers, warnings,
/// routing and efficiency updates) carries `sequence: null`: no history
/// snapshot can contain it, so the UI applies it once, in arrival order.
pub fn runtime_event_envelope(
    session_id: &str,
    project_id: &str,
    provider_id: &str,
    run_id: Option<&str>,
    sequence: Option<i64>,
    payload: &serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "sessionId": session_id,
        "projectId": project_id,
        "providerId": provider_id,
        "runId": run_id,
        "sequence": sequence,
        "payload": payload,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunHistory {
    pub run: TaskRun,
    pub events: Vec<AgentEvent>,
    /// Highest `sequence` among `events`: the live-event position this
    /// snapshot includes. `None` when the run has no persisted events yet.
    pub last_sequence: Option<i64>,
    pub approvals: Vec<Approval>,
    pub usage: Option<UsageRecord>,
    pub context_audit: Option<ContextAudit>,
    pub routing_decision: Option<RoutingDecision>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionHistoryPage {
    pub runs: Vec<RunHistory>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSession {
    pub session_id: String,
    pub project_id: String,
    pub provider_id: String,
    pub provider_session_ref: String,
    pub execution_target: AgentExecutionTarget,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeCapacity {
    #[serde(alias = "maxLiveProjects")]
    pub max_live_sessions: u8,
    pub live_sessions: Vec<LiveRuntimeSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveRuntimeSummary {
    pub session_id: String,
    pub project_id: String,
    pub provider_id: String,
    pub state: String,
    pub active_run_id: Option<String>,
    pub last_activity_at: String,
}
