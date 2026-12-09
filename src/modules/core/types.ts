import type {
  ApprovalMode,
  ApprovalResolutionSource,
  CapabilitySupport,
  EnvironmentKind,
  EnvironmentState,
  EscalationPolicy,
  SandboxLevel,
} from "./application-contract";

export type {
  ApprovalMode,
  ApprovalResolutionSource,
  CapabilitySupport,
  CliInstallStatus,
  EnvironmentKind,
  EnvironmentState,
  EscalationPolicy,
  MachinePermissionState,
  SandboxLevel,
} from "./application-contract";

export interface Project {
  id: string;
  name: string;
  workspacePath: string;
  workspaceKind: "git" | "folder" | string;
  branch: string;
  isDirty: boolean;
  createdAt: string;
  updatedAt: string;
  defaultProviderId: string;
  setupState?: "setup-needed" | "ready" | string;
  primaryAgentGroupId?: string | null;
  appliedAgentGroupRevision?: number | null;
  appliedAgentGroupSnapshot?: string | null;
  skillScopeMode?: "legacy" | "group" | string;
}

export interface Environment {
  id: string;
  projectId: string;
  name: string;
  kind: EnvironmentKind;
  workspacePath: string;
  baseCommit: string | null;
  branch: string | null;
  state: EnvironmentState;
  createdAt: string;
  updatedAt: string;
  archivedAt: string | null;
  removedAt: string | null;
  lastError: string | null;
}

export interface AgentGroupAgent {
  sourceKind: "builtin-role" | "library-agent" | string;
  sourceId: string;
  name: string;
  description: string;
  position: number;
  isDefault: boolean;
  available: boolean;
}

export interface AgentGroupSkill {
  skillId: string;
  name: string;
  description: string;
  sourceKind: "bundled" | "managed" | string;
  position: number;
  available: boolean;
}

export interface AgentGroup {
  id: string;
  slug: string;
  name: string;
  description: string;
  kind: "builtin" | "custom" | string;
  state: "draft" | "active" | "archived" | string;
  revision: number;
  agents: AgentGroupAgent[];
  skills: AgentGroupSkill[];
  valid: boolean;
  projectCount: number;
  softwareDelivery: boolean;
  category?: string;
  portablePackId?: string | null;
  packVersion?: string;
  createdAt: string;
  updatedAt: string;
}

export interface AgentGroupDraftAgent {
  sourceKind: "builtin-role" | "library-agent" | string;
  sourceId: string;
  isDefault: boolean;
}

export interface AgentGroupDraft {
  name: string;
  description: string;
  agents: AgentGroupDraftAgent[];
  skillIds: string[];
  category?: string;
  packVersion?: string;
}

export interface TeamPackFile {
  path: string;
  encoding: "utf8" | "base64";
  contents: string;
  bytes: number;
  sha256: string;
}

export interface TeamPackAgent {
  key: string;
  name: string;
  description: string;
  instructions: string;
  sandboxMode: "read-only" | "workspace-write" | string;
  contextFileLimit: number;
  contextTokenBudget: number;
  runSeconds: number;
  toolCallLimit: number;
}

export interface TeamPackSkill {
  key: string;
  name: string;
  description: string;
  files: TeamPackFile[];
  bundledSkillId?: string | null;
}

export interface TeamPackMember {
  key: string;
  sourceKind: "embedded-agent" | "builtin-role" | string;
  sourceId: string;
  agentKey?: string | null;
  name: string;
  isLead: boolean;
  included: boolean;
}

export interface AgentTeamPackDraft {
  format: "cnerd-agent-team-pack" | string;
  formatVersion: number;
  packId: string;
  packVersion: string;
  category: string;
  team: {
    name: string;
    purpose: string;
    leadMemberKey: string;
    members: TeamPackMember[];
    sharedSkillKeys: string[];
    bundledSkillIds: string[];
  };
  agents: TeamPackAgent[];
  skills: TeamPackSkill[];
}

export interface AgentTeamPackTemplateSummary {
  packId: string;
  packVersion: string;
  category: string;
  name: string;
  purpose: string;
  memberCount: number;
  skillCount: number;
}

export interface AgentTeamPackInspection {
  pack: AgentTeamPackDraft;
  fingerprint: string;
  warnings: string[];
  blockers: string[];
  source: "starter" | "import" | "generated" | string;
}

export interface AgentTeamPackInstallResult {
  team: AgentGroup;
  createdAgentIds: string[];
  createdSkillIds: string[];
  reusedAgentIds: string[];
  reusedSkillIds: string[];
  warnings: string[];
}

export interface SkillCatalogEntry {
  id: string;
  name: string;
  displayName: string;
  description: string;
  sourceKind: "bundled" | "managed" | string;
  sourcePath: string;
  fingerprint: string;
  version: string;
  core: boolean;
  state: "active" | "missing" | "archived" | string;
}

export interface AgentGroupApplicationItem {
  kind: "agent" | "skill" | string;
  name: string;
  action: string;
  detail: string;
}

export interface AgentGroupApplicationPreview {
  projectId: string;
  groupId: string;
  groupRevision: number;
  previewFingerprint: string;
  switching: boolean;
  items: AgentGroupApplicationItem[];
  warnings: string[];
  blockers: string[];
}

export interface ProjectStorageSummary {
  project: Project;
  detachedAt: string | null;
  sessionCount: number;
  runCount: number;
  decisionCount: number;
  activeScheduleCount: number;
  estimatedStorageBytes: number;
}

export interface ProjectArchiveExport {
  path: string;
  bytesWritten: number;
}

export interface RepositoryChange {
  path: string;
  status: string;
  staged: boolean;
  unstaged: boolean;
  untracked: boolean;
  conflicted: boolean;
  additions: number;
  deletions: number;
  binary: boolean;
}

export interface RepositoryPushSnapshot {
  branch: string;
  upstream: string;
  headOid: string;
  upstreamOid: string;
  upstreamRef: string;
  remoteName: string;
  remoteIdentity: string;
  destinationRef: string;
}

export interface RepositoryStatus {
  projectId: string;
  workspaceKind: "git" | "folder" | string;
  branch: string;
  detached: boolean;
  dirty: boolean;
  changedFileCount: number;
  stagedFileCount: number;
  untrackedFileCount: number;
  conflictedFileCount: number;
  additions: number;
  deletions: number;
  upstream: string | null;
  remoteName: string | null;
  pushSnapshot?: RepositoryPushSnapshot | null;
  ahead: number;
  behind: number;
  canCommit: boolean;
  canPull: boolean;
  canPush: boolean;
  changes: RepositoryChange[];
  truncated: boolean;
}

export interface RepositoryDiff {
  path: string;
  diff: string;
  binary: boolean;
  truncated: boolean;
}

export interface RepositoryOperationResult {
  summary: string;
  status: RepositoryStatus;
}

export type RepositoryStatusDensity = "detailed" | "compact" | "hidden";

export interface AppearancePreferences {
  repositoryStatusDensity: RepositoryStatusDensity;
  showRepositoryLineTotals: boolean;
  showSidebarRepositoryStatus: boolean;
}

export type RuntimeProviderAvailability = "available" | "planned";

export interface RuntimeProvider {
  id: string;
  name: string;
  description: string;
  availability: RuntimeProviderAvailability | string;
  runtimeKind:
    "local_process" | "remote_api" | "configurable_endpoint" | string;
  setupSummary: string;
  capabilities: CapabilitySupport[];
  recommended: boolean;
  unavailableReason: string | null;
}

export interface ProviderConnection {
  id: string;
  providerId: string;
  name: string;
  connectionKind: "local_cli" | "platform" | string;
  baseUrl?: string | null;
  available: boolean;
  authenticated: boolean;
  lastTestSucceeded?: boolean | null;
  isDefault: boolean;
  setupSummary: string;
  statusDetail: string | null;
}

export interface AgentExecutionTarget {
  providerId: string;
  connectionId: string;
  modelPolicy: "auto" | "pinned" | string;
  modelId: string | null;
  reasoningEffort: string | null;
}

export const DEFAULT_CODEX_EXECUTION_TARGET: AgentExecutionTarget = {
  providerId: "codex",
  connectionId: "codex-cli",
  modelPolicy: "auto",
  modelId: null,
  reasoningEffort: null,
};

export const DEFAULT_CLAUDE_EXECUTION_TARGET: AgentExecutionTarget = {
  providerId: "anthropic",
  connectionId: "claude-cli",
  modelPolicy: "auto",
  modelId: null,
  reasoningEffort: null,
};

export const DEFAULT_OPENAI_COMPATIBLE_EXECUTION_TARGET: AgentExecutionTarget =
  {
    providerId: "openai-compatible",
    connectionId: "openai-compatible-endpoint",
    modelPolicy: "auto",
    modelId: null,
    reasoningEffort: null,
  };

export type ProjectSetupKind = "guidance" | "agent" | "skill";

export interface ProjectSetupFile {
  id: string;
  kind: ProjectSetupKind | string;
  name: string;
  description: string;
  path: string;
  contentPreview: string;
  previewTruncated: boolean;
  valid: boolean;
  metadata: string[];
  scope: "project" | "linked" | string;
  editable: boolean;
  linkedSource: string | null;
}

export interface ProjectSetupInventory {
  projectId: string;
  scannedAt: string;
  guidance: ProjectSetupFile[];
  agents: ProjectSetupFile[];
  skills: ProjectSetupFile[];
  warnings: string[];
  truncated: boolean;
}

export type LibraryItemKind = "skill" | "agent";
export type LibraryProvider = "shared" | "codex" | "claude";
export type LibraryProjectState =
  "missing" | "linked" | "exact" | "modified" | "update-available";

export interface LibrarySourceLocation {
  path: string;
  scope: "project" | "global" | string;
}

export interface LibraryBundleFile {
  path: string;
  sizeBytes: number;
}

export interface LibraryProjectUsage {
  projectId: string;
  projectName: string;
  workspacePath: string;
  skillPath: string;
  relationship: "linked" | "copy" | string;
}

export interface LibraryItem {
  id: string;
  kind: LibraryItemKind | string;
  provider: LibraryProvider | string;
  name: string;
  description: string;
  fingerprint: string;
  sourcePath: string;
  sourceLocations: LibrarySourceLocation[];
  scope: "project" | "global" | string;
  destinationPath: string;
  projectState: LibraryProjectState | string;
  contentPreview: string;
  previewTruncated: boolean;
  valid: boolean;
  fileCount: number;
  sizeBytes: number;
  variantCount: number;
  bundleFiles: LibraryBundleFile[];
  projectUsages: LibraryProjectUsage[];
}

export interface LibraryInventory {
  projectId: string;
  scanRoots: string[];
  managedRoot: string | null;
  scannedAt: string;
  items: LibraryItem[];
  exactCopyCount: number;
  variantGroupCount: number;
  warnings: string[];
  truncated: boolean;
  scanRootResults?: LibraryScanRootResult[];
}

export interface LibraryScanRootResult {
  root: string;
  status: string;
  scannedDirectories: number;
  candidateCount: number;
  truncated: boolean;
  warnings: string[];
}

export interface SkillLocation {
  id: string;
  scope: string;
  origin: string;
  provider: string;
  path: string | null;
  pluginId: string | null;
  pluginName: string | null;
  enabled: boolean;
  editable: boolean;
  fingerprint: string | null;
  version: string | null;
  updatedAt?: string | null;
  fileModifiedAt?: string | null;
  /** Present for project-file observations that were validated locally. */
  valid?: boolean;
}

export interface SkillInventoryItem {
  id: string;
  name: string;
  displayName: string;
  description: string;
  status: string;
  providers: string[];
  version: string | null;
  conflictState: "none" | "identical-copies" | "different-content" | string;
  locations: SkillLocation[];
  contentPreview: string | null;
  previewTruncated: boolean;
}

export interface SkillCatalogIssue {
  source: string;
  severity: "info" | "warning" | "error" | string;
  message: string;
  path: string | null;
}

export interface SkillInventory {
  projectId: string;
  scannedAt: string;
  items: SkillInventoryItem[];
  issues: SkillCatalogIssue[];
  truncated: boolean;
}

export interface PluginCatalogItem {
  id: string;
  name: string;
  displayName: string;
  description: string;
  shortDescription: string;
  publisher: string | null;
  category: string | null;
  capabilities: string[];
  version: string | null;
  installed: boolean;
  enabled: boolean;
  availability: string;
  disabledReason: string | null;
  marketplaceName: string | null;
  marketplacePath: string | null;
  keywords: string[];
  authPolicy: string | null;
}

export interface PluginSearchPage {
  query: string;
  items: PluginCatalogItem[];
  nextCursor: string | null;
  issues: SkillCatalogIssue[];
}

export interface PluginSkillSummary {
  name: string;
  displayName: string | null;
  description: string;
  shortDescription: string | null;
  enabled: boolean;
  path: string | null;
}

export interface PluginAppSummary {
  id: string;
  name: string;
  description: string | null;
  installUrl: string | null;
  category: string | null;
}

export interface PluginHookSummary {
  key: string;
  eventName: string | null;
}

export interface PluginDetail {
  summary: PluginCatalogItem;
  skills: PluginSkillSummary[];
  mcpServers: string[];
  apps: PluginAppSummary[];
  hooks: PluginHookSummary[];
}

export interface PluginInstallResult {
  installed: boolean;
  authPolicy: string | null;
  appsNeedingAuth: PluginAppSummary[];
  newSessionRequired: boolean;
}

export interface LibraryImportResult {
  targetPath: string;
  fingerprint: string;
  replaced: boolean;
  backupPath: string | null;
}

export interface LibraryDefinitionMutationResult {
  action: "copied" | "saved" | string;
  sourcePath: string;
  fingerprint: string;
  backupPath: string | null;
  catalogId: string | null;
}

export interface SkillCreationResult {
  libraryPath: string;
  projectPath: string | null;
  fingerprint: string;
  catalogId: string;
}

export interface ProjectSkillMutationResult {
  action: "created" | "saved" | "deleted" | "moved" | "materialized" | string;
  projectPath: string;
  globalPath: string | null;
  backupPath: string | null;
  fingerprint: string;
}

export interface ProjectAssetRecommendation {
  id: string;
  kind: "skill" | "agent" | string;
  candidateId: string;
  name: string;
  description: string;
  sourceKind: "bundled" | "library" | string;
  sourcePath: string | null;
  fingerprint: string | null;
  score: number;
  matchClass?: "direct" | "supported" | "baseline" | string;
  capability?: string;
  reason: string;
  evidence: string[];
  ruleId?: string;
  sourceRevision?: number | null;
}

export interface ProjectRecommendationPreferences {
  schemaVersion: number;
  purpose: string;
  activity: string;
  domain: string;
  requiredCapabilities: string[];
  requestedOutputs: string[];
  excludedCapabilities: string[];
}

export interface ProjectRecommendationContext {
  purpose: string;
  activity: string;
  domain: string;
  capabilities: string[];
  requestedOutputs: string[];
  excludedCapabilities: string[];
  provenance:
    "user-confirmed" | "applied-team" | "workspace" | "unknown" | string;
  status: "ready" | "insufficient-context" | "conflicting" | string;
  evidence: string[];
}

export interface ProjectRecommendationExclusion {
  kind: "skill" | "agent" | string;
  candidateId: string;
  name: string;
  reasonCode: string;
  reason: string;
}

export interface ProjectRecommendationVariant {
  sourcePath: string;
  fingerprint: string;
}

export interface ProjectRecommendationConflict {
  name: string;
  variants: ProjectRecommendationVariant[];
}

export interface ProjectRecommendationReport {
  reportId?: string;
  projectId: string;
  scannedAt: string;
  projectFingerprint: string;
  scanRoots: string[];
  skills: ProjectAssetRecommendation[];
  agents: ProjectAssetRecommendation[];
  generalPractices?: ProjectAssetRecommendation[];
  excluded?: ProjectRecommendationExclusion[];
  context?: ProjectRecommendationContext;
  status?: "ready" | "ready-with-warnings" | "insufficient-context" | string;
  ruleVersion?: string;
  warnings: string[];
  truncated: boolean;
  conflicts?: ProjectRecommendationConflict[];
  scanRootResults?: LibraryScanRootResult[];
  libraryScanTruncated?: boolean;
  projectScanTruncated?: boolean;
}

export interface ProjectDefinitionDraft {
  kind: "agent" | "skill";
  provider: "shared" | "codex" | "claude";
  name: string;
  description: string;
}

export interface CreatorPrompts {
  agent: string;
  skill: string;
  productReview: string;
  team?: string;
}

export interface AgentSession {
  id: string;
  projectId: string;
  providerId: string;
  providerSessionRef: string;
  executionTarget?: AgentExecutionTarget;
  workflowRunId?: string | null;
  workflowParticipantId?: string | null;
  environmentId?: string;
  agentProfileId: string | null;
  agentProfileName: string;
  agentProfileRole: string;
  agentProfileDescription: string;
  agentProfileInstructions: string;
  availableSkills: AvailableSkillSnapshot[];
  routingLock?: SessionRoutingLock | null;
  sandboxMode: "read-only" | "workspace-write" | string;
  requestedSandboxMode?: SandboxLevel;
  machinePermissionCeiling?: SandboxLevel;
  approvalMode?: ApprovalMode;
  escalationPolicy?: EscalationPolicy;
  permissionClampReason?: string | null;
  contextFileLimit: number;
  contextTokenBudget: number;
  runSeconds: number;
  toolCallLimit: number;
  state: "ready" | "active" | "failed" | string;
  startedAt: string;
  lastActivityAt: string;
  endedAt: string | null;
  archivedAt: string | null;
}

export type WorkflowState = "active" | "completed" | "ended";
export type WorkflowStepState =
  | "blocked"
  | "ready"
  | "running"
  | "awaiting_checkpoint"
  | "completed"
  | "failed"
  | "ended";

export interface WorkflowStepAttempt {
  id: string;
  stepId: string;
  attempt: number;
  sessionId: string;
  runId: string;
  state: WorkflowStepState | string;
  startedAt: string;
  endedAt: string | null;
}

export interface WorkflowStep {
  id: string;
  workflowId: string;
  position: number;
  role: "architect" | "builder" | "reviewer" | "tester" | string;
  name: string;
  instructions: string;
  state: WorkflowStepState | string;
  sessionId: string | null;
  runId: string | null;
  retryCount: number;
  autoContinue: boolean;
  handoffNote: string | null;
  startedAt: string | null;
  completedAt: string | null;
  attempts: WorkflowStepAttempt[];
}

export interface DeliveryWorkflow {
  id: string;
  projectId: string;
  environmentId?: string;
  name: string;
  objective: string;
  state: WorkflowState | string;
  retryLimit: number;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
  steps: WorkflowStep[];
}

export interface WorkflowStepLaunch {
  workflowId: string;
  stepId: string;
  environmentId?: string;
  profileId: string;
  prompt: string;
}

export type WorkflowPhaseKind =
  | "single-agent"
  | "parallel-independent"
  | "peer-conversation"
  | "user-selected-synthesis"
  | "single-writer-apply"
  | "verification";

export interface WorkflowTemplatePhase {
  id: string;
  position: number;
  phaseKind: WorkflowPhaseKind | string;
  name: string;
  instructions: string;
}

export interface WorkflowTemplate {
  id: string;
  projectId: string | null;
  slug: string;
  name: string;
  description: string;
  kind: "builtin" | "custom" | string;
  state: "active" | "archived" | string;
  revision: number;
  phases: WorkflowTemplatePhase[];
  createdAt: string;
  updatedAt: string;
}

export interface CollaborationParticipantInput {
  participantId: string;
  agentProfileId: string;
  executionTarget: AgentExecutionTarget;
}

export interface StartCollaborationRequest {
  projectId: string;
  environmentId?: string | null;
  templateSlug: string;
  title: string;
  objective: string;
  parentRunId?: string | null;
  continuationBrief?: string | null;
  attachmentPaths: string[];
  participants: CollaborationParticipantInput[];
  finalizerParticipantId: string;
  reviewRounds: number;
  approvalPolicy: "manual" | "yolo" | string;
}

export interface CollaborationParticipant {
  id: string;
  workflowRunId: string;
  position: number;
  agentProfileId: string;
  agentName: string;
  agentRole: string;
  agentRevision: number;
  executionTarget: AgentExecutionTarget;
  effectiveSandboxMode: string;
  state: string;
  sessionId: string | null;
  activeRunId: string | null;
  completedRounds: number;
  errorSummary: string | null;
  startedAt: string | null;
  completedAt: string | null;
}

export interface WorkflowArtifact {
  id: string;
  workflowRunId: string;
  participantId: string | null;
  artifactKind: string;
  round: number;
  content: string;
  contentSha256: string;
  sourceRunId: string | null;
  createdAt: string;
}

export interface CollaborationTimelineEvent {
  id: string;
  workflowRunId: string;
  sequence: number;
  eventType: string;
  phase: string;
  round: number;
  participantId: string | null;
  sourceParticipantId: string | null;
  targetParticipantId: string | null;
  artifactId: string | null;
  sourceRunId: string | null;
  summary: string;
  createdAt: string;
}

export interface CollaborationRun {
  id: string;
  projectId: string;
  environmentId?: string;
  templateSlug: string;
  templateRevision: number;
  title: string;
  objective: string;
  parentRunId: string | null;
  continuationBrief: string | null;
  state: string;
  currentPhase: string;
  reviewRounds: number;
  approvalPolicy: string;
  finalizerParticipantId: string | null;
  writerParticipantId: string | null;
  contextSnapshotJson: string;
  inputSnapshotJson: string;
  errorSummary: string | null;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
  portableState: string;
  portableRelativePath: string | null;
  portableContentSha256: string | null;
  portableSyncedAt: string | null;
  portableError: string | null;
  participants: CollaborationParticipant[];
  artifacts: WorkflowArtifact[];
  timeline: CollaborationTimelineEvent[];
}

export interface DiscussionParticipantSummary {
  id: string;
  position: number;
  agentName: string;
  providerId: string;
  modelId: string | null;
  state: string;
  sessionId: string | null;
  analysisAvailable: boolean;
}

export interface DiscussionSummary {
  id: string;
  projectId: string;
  title: string;
  objective: string;
  parentRunId: string | null;
  state: string;
  currentPhase: string;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
  resultAvailable: boolean;
  continuationBrief: string | null;
  portableState: string;
  portableRelativePath: string | null;
  portableError: string | null;
  participants: DiscussionParticipantSummary[];
}

export interface ProjectMemoryStatus {
  projectId: string;
  enabled: boolean;
  relativePath: string;
  state: string;
  lastSyncedAt: string | null;
  error: string | null;
  eligibleBackfillCount: number;
}

export interface PortableProjectPreview {
  found: boolean;
  valid: boolean;
  projectId: string | null;
  projectName: string | null;
  relativePath: string;
  discussionCount: number;
  sessionCount: number;
  lastDiscussionAt: string | null;
  issues: string[];
}

export interface PortableBackfillResult {
  attempted: number;
  synced: number;
  failedRunIds: string[];
}

export interface OpenInMeReaderResult {
  status: "opened" | "notInstalled" | "failed";
  reason: string | null;
}

export interface FollowUpInputCandidate {
  path: string;
  name: string;
  kind: string;
  sizeBytes: number;
  changeKind: "new" | "changed" | string;
}

export type ScheduleTriggerKind =
  "once" | "interval" | "workflow_completed" | "git_dirty";

export type ScheduleState = "active" | "paused" | "completed";
export type ScheduledRunState =
  "pending" | "dispatched" | "completed" | "ended" | "skipped";

export interface ScheduledWorkflowRun {
  id: string;
  scheduleId: string;
  projectId: string;
  environmentId?: string;
  state: ScheduledRunState | string;
  triggerKind: ScheduleTriggerKind | string;
  triggerRef: string;
  queuedAt: string;
  dispatchedAt: string | null;
  workflowId: string | null;
  completedAt: string | null;
  statusNote: string | null;
}

export interface ScheduledWorkflow {
  id: string;
  projectId: string;
  environmentId?: string;
  name: string;
  objective: string;
  retryLimit: number;
  approvalPolicy?: "manual" | "yolo" | string;
  triggerKind: ScheduleTriggerKind | string;
  scheduledAt: string | null;
  intervalMinutes: number | null;
  dependsOnScheduleId: string | null;
  dependencySatisfied: boolean;
  state: ScheduleState | string;
  nextRunAt: string | null;
  lastEvaluatedAt: string | null;
  lastTriggerRef: string | null;
  lastConditionMet: boolean;
  lastError: string | null;
  createdAt: string;
  updatedAt: string;
  runs: ScheduledWorkflowRun[];
}

export interface SchedulerDispatch {
  scheduledRun: ScheduledWorkflowRun;
  workflow: DeliveryWorkflow;
}

export interface AgentProfile {
  id: string;
  projectId: string;
  role: "architect" | "builder" | "reviewer" | "tester" | string;
  kind: "builtin" | "custom" | string;
  state: "active" | "archived" | string;
  baseRole: string | null;
  name: string;
  description: string;
  baseInstructions: string;
  additionalInstructions: string;
  instructions: string;
  sandboxMode: "read-only" | "workspace-write" | string;
  contextFileLimit: number;
  contextTokenBudget: number;
  runSeconds: number;
  toolCallLimit: number;
  defaultExecutionTarget?: AgentExecutionTarget;
  isDefault: boolean;
  revision: number;
  createdAt: string;
  updatedAt: string;
}

export interface AgentLibraryEntry {
  profile: AgentProfile;
  linked: boolean;
  projectState?: "missing" | "linked" | "exact" | "modified" | string;
  projectPath?: string | null;
  sourceFingerprint?: string | null;
}

export interface AvailableSkillSnapshot {
  name: string;
  description: string;
  version: string;
  fingerprint: string;
  source: string;
}

export interface SessionRoutingLock {
  tier: RoutingTier;
  modelId: string | null;
  modelDisplayName: string;
  effort: string | null;
  source: "Auto" | "manual" | string;
  reason: string;
  lockedAt: string;
}

export interface SkillSuggestion {
  name: string;
  description: string;
  source: string;
  automatic: boolean;
}

export interface BundledSkill {
  optInOnly?: boolean;
  name: string;
  displayName: string;
  description: string;
  version: string;
  core: boolean;
  fingerprint: string;
  license: string;
  source: string;
  installedState: "missing" | "exact" | "modified" | string;
  destinationPath: string;
}

export interface DefinitionProposal {
  id: string;
  projectId: string;
  targetKind: "session-profile" | string;
  targetId: string | null;
  baseRevision: number | null;
  draftFingerprint: string;
  proposedName: string;
  proposedDescription: string;
  proposedInstructions: string;
  rationale: string;
  runId: string;
  state: "proposed" | "used" | "rejected" | string;
  createdAt: string;
  updatedAt: string;
}

export interface AskCodexHistorySummary {
  id: string;
  projectId: string;
  projectName: string;
  targetKind: "session-profile" | "project-agent" | "project-skill" | string;
  targetId: string | null;
  targetName: string;
  targetPath: string | null;
  question: string;
  state:
    | "running"
    | "proposed"
    | "used"
    | "rejected"
    | "failed"
    | "cancelled"
    | string;
  hasProposal: boolean;
  sessionId: string | null;
  runId: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface AskCodexHistoryEntry extends AskCodexHistorySummary {
  baseName: string;
  baseDescription: string;
  baseInstructions: string;
  draftFingerprint: string;
  proposedName: string | null;
  proposedDescription: string | null;
  proposedInstructions: string | null;
  rationale: string | null;
  proposalId: string | null;
  errorSummary: string | null;
}

export interface SourceFinding {
  severity:
    "informational" | "warning" | "high-risk" | "structurally-blocked" | string;
  category: string;
  summary: string;
  affectedFiles: string[];
}

export interface GitHubSourceItem {
  id: string;
  kind: "agent" | "skill" | string;
  provider: string;
  name: string;
  sourcePath: string;
  destinationPath: string;
  fingerprint: string;
  fileCount: number;
  sizeBytes: number;
  projectState: "missing" | "exact" | "modified" | string;
  reviewStatus:
    "unreviewed" | "findings" | "reviewed" | "changed" | "blocked" | string;
  findings: SourceFinding[];
  structurallyBlocked: boolean;
}

export interface GitHubSourceDocument {
  label: string;
  path: string;
  contents: string;
  truncated: boolean;
}

export interface GitHubSourceBundleFile {
  path: string;
  sizeBytes: number;
}

export interface GitHubSourceItemDetail {
  sourceId: string;
  itemId: string;
  fingerprint: string;
  documents: GitHubSourceDocument[];
  files: GitHubSourceBundleFile[];
  filesTruncated: boolean;
}

export interface GitHubSourceInspection {
  id: string;
  projectId: string;
  repositoryUrl: string;
  owner: string;
  repository: string;
  requestedRef: string;
  resolvedCommit: string;
  selectedPath: string;
  license: string;
  signatureStatus: string;
  state: "unreviewed" | "findings" | "reviewed" | "changed" | string;
  findings: SourceFinding[];
  items: GitHubSourceItem[];
  inspectedAt: string;
}

export type ConversationCompressionState =
  "requested" | "running" | "completed" | "failed";

export interface ConversationCompression {
  id: string;
  sessionId: string;
  trigger: "manual" | string;
  state: ConversationCompressionState | string;
  providerItemRef: string | null;
  requestedAt: string;
  startedAt: string | null;
  completedAt: string | null;
  errorSummary: string | null;
}

export interface TaskAttachment {
  path: string;
  name: string;
  kind: "image" | "file" | string;
  sizeBytes: number;
  sha256?: string;
}

export interface GeneratedImage {
  id: string;
  dataUrl: string;
  savedPath: string | null;
  revisedPrompt: string | null;
  transparentBackground: boolean;
}

export interface TaskRun {
  id: string;
  sessionId: string;
  prompt: string;
  assembledPrompt: string | null;
  appliedSkills: string[];
  skillCheckEnabled: boolean;
  webResearchMode: WebResearchMode;
  attachments: TaskAttachment[];
  runPurpose: "standard" | "definition-proposal" | "source-review" | string;
  state: RunState;
  startedAt: string;
  endedAt: string | null;
  errorSummary: string | null;
  runMode?: "single" | "team" | string;
  teamTemplate?: string | null;
}

export type WebResearchMode = "disabled" | "live";

export interface ResearchSource {
  title?: string;
  url: string;
}

export type TeamRunTemplateId = "build" | "debug" | "review" | "research";

export interface TeamRunBudget {
  maxConcurrentAgents: number;
  maxSpawnedAgents: number;
  maxDepth: number;
  maxTokens: number;
  workerTokenLimit: number;
  maxToolCalls: number;
  maxDurationSeconds: number;
  maxRevisionLoops: number;
  maxFollowUpsPerAgent: number;
}

export const DEFAULT_TEAM_RUN_BUDGET: TeamRunBudget = {
  maxConcurrentAgents: 2,
  maxSpawnedAgents: 4,
  maxDepth: 1,
  maxTokens: 80_000,
  workerTokenLimit: 72_000,
  maxToolCalls: 60,
  maxDurationSeconds: 20 * 60,
  maxRevisionLoops: 1,
  maxFollowUpsPerAgent: 1,
};

export interface TeamAgentAssignment {
  agentName: string;
  role: string;
  readOnly: boolean;
  enabled: boolean;
}

export interface TeamRunConfig {
  templateId: TeamRunTemplateId;
  assignments: TeamAgentAssignment[];
  budget: TeamRunBudget;
}

export type TeamAgentStatus =
  | "queued"
  | "running"
  | "waiting"
  | "completed"
  | "interrupted"
  | "errored"
  | "shutdown"
  | "not_found";

export interface AgentNode {
  id: string;
  threadId: string;
  parentThreadId: string | null;
  name: string;
  role: string;
  status: TeamAgentStatus;
  readOnly: boolean;
  model: string | null;
  reasoningEffort: string | null;
  prompt: string | null;
  startedAt: string | null;
  endedAt: string | null;
  lastMessage: string | null;
}

export interface HandoffEnvelope {
  id: string;
  runId: string;
  fromAgentId: string;
  toAgentId: string;
  purpose: "assignment" | "finding" | "question" | "revision" | "result";
  summary: string;
  evidenceReferences: string[];
  openQuestions: string[];
  createdAt: string;
}

export interface AgentUsageRecord {
  agentId: string;
  inputTokens: number;
  outputTokens: number;
  cachedTokens: number;
  reasoningOutputTokens: number;
  totalTokens: number;
  toolCalls: number;
}

export type TeamRunStopReason =
  | "completed"
  | "cancelled"
  | "budget_exhausted"
  | "time_limit"
  | "provider_error"
  | "policy_violation"
  | string;

export interface TeamRunSummary {
  runId: string;
  templateId: TeamRunTemplateId;
  rootThreadId: string | null;
  agents: AgentNode[];
  handoffs: HandoffEnvelope[];
  usage: AgentUsageRecord[];
  stopReason: TeamRunStopReason | null;
}

export type DecisionCategory =
  "constraint" | "architecture" | "convention" | "preference";

export interface ProjectDecision {
  id: string;
  projectId: string;
  category: DecisionCategory;
  summary: string;
  state: "active" | "archived" | string;
  createdAt: string;
  updatedAt: string;
}

export interface ContextFileSelection {
  path: string;
  language: string;
  sizeBytes: number;
  score: number;
  reasons: string[];
}

export interface ContextDecisionSelection {
  id: string;
  category: DecisionCategory;
  summary: string;
  score: number;
  reasons: string[];
}

export interface ContextSelection {
  strategy: string;
  indexRevision: string;
  indexedAt: string;
  candidateFiles: number;
  candidateBytes: number;
  candidateDecisions: number;
  selectedFiles: ContextFileSelection[];
  selectedDecisions: ContextDecisionSelection[];
  selectedBytes: number;
  decisionCharacters: number;
  estimatedTokens: number;
  fileLimit: number;
  tokenBudget: number;
  budgetLimited: boolean;
  reductionPercent: number;
  truncated: boolean;
  manifest: string;
}

export interface ContextAudit {
  id: string;
  runId: string;
  projectId: string;
  selection: ContextSelection;
  createdAt: string;
}

export type RoutingTier = "economy" | "balanced" | "deep";
export type RoutingOverride = RoutingTier | null;

export interface RuntimeModel {
  id: string;
  displayName: string;
  description: string;
  isDefault: boolean;
  inputModalities: string[];
  supportedEfforts: string[];
}

export interface RoutingDecision {
  runId: string | null;
  policyVersion: string;
  requestedOverride: RoutingTier | null;
  recommendedTier: RoutingTier;
  resolvedTier: RoutingTier;
  modelId: string | null;
  modelDisplayName: string;
  effort: string | null;
  baselineModelId: string | null;
  baselineModelDisplayName: string | null;
  reasons: string[];
  routingAvailable: boolean;
  reroutedFromModelId: string | null;
  reroutedToModelId: string | null;
  rerouteReason: string | null;
  catalogRevision: string;
  createdAt: string;
}

export interface RunPlanPreview {
  contextSelection: ContextSelection;
  routingDecision: RoutingDecision;
  routingOptions: RoutingDecision[];
  skillSuggestions: SkillSuggestion[];
  routingLocked: boolean;
  riskEscalationRecommended: boolean;
}

export type CostSource =
  | "provider-estimate"
  | "catalog-estimate"
  | "mixed-estimate"
  | "unavailable"
  | "legacy";

export interface EfficiencyReceipt {
  scope: "run" | "session" | "project" | string;
  state: string;
  estimatedCostUsdMicros: number | null;
  routingSavingsUsdMicros: number | null;
  cacheSavingsUsdMicros: number | null;
  headlineSavingsUsdMicros: number | null;
  providerCreditsMicros: number | null;
  inputTokens: number | null;
  cachedInputTokens: number | null;
  cacheWriteInputTokens: number | null;
  outputTokens: number | null;
  reasoningOutputTokens: number | null;
  totalTokens: number | null;
  routingDecision: RoutingDecision | null;
  contextReductionPercent: number | null;
  contextPotentialTokensAvoided: number | null;
  costSource: CostSource;
  rateCardVersion: string | null;
  coveredRunCount: number;
  totalRunCount: number;
  updatedAt: string | null;
}

export interface EfficiencyReceipts {
  run: EfficiencyReceipt | null;
  session: EfficiencyReceipt;
  project: EfficiencyReceipt;
}

export type EfficiencyTotals = EfficiencyReceipt;

export interface TaskDispatch {
  run: TaskRun;
  contextAudit: ContextAudit;
  routingDecision: RoutingDecision | null;
}

export interface PersistedAgentEvent {
  id: string;
  runId: string;
  sequence: number;
  eventType: string;
  payload: unknown;
  createdAt: string;
}

export interface ApprovalRecord {
  id: string;
  sessionId: string;
  runId: string;
  eventId: string;
  providerRequestId: string;
  actionType: string;
  summary: string;
  state: "pending" | "approved" | "rejected" | string;
  requestedAt: string;
  resolvedAt: string | null;
  resolutionSource: ApprovalResolutionSource | null;
  resolutionRule: string | null;
  resolutionReason: string | null;
  effectiveSandboxMode: string;
}

export interface UsageRecord {
  runId: string;
  inputTokens: number | null;
  outputTokens: number | null;
  cachedTokens: number | null;
  cacheWriteTokens: number | null;
  reasoningOutputTokens: number | null;
  totalTokens: number | null;
  contextTokens: number | null;
  toolCalls: number;
  accountingScope: string;
  accountingVersion: string;
  calculatedCostUsdMicros: number | null;
  providerCostUsdMicros: number | null;
  providerCreditsMicros: number | null;
  routingSavingsUsdMicros: number | null;
  cacheSavingsUsdMicros: number | null;
  costSource: string;
  rateCardVersion: string | null;
  finalizationState: string;
  updatedAt: string | null;
  metadata: unknown;
}

export interface RunHistory {
  run: TaskRun;
  events: PersistedAgentEvent[];
  /** Highest `sequence` among `events`; null when there are none. */
  lastSequence?: number | null;
  approvals: ApprovalRecord[];
  usage: UsageRecord | null;
  contextAudit: ContextAudit | null;
  routingDecision: RoutingDecision | null;
}

export interface SessionHistoryPage {
  runs: RunHistory[];
  hasMore: boolean;
}

export interface BootstrapState {
  projects: Project[];
  selectedProjectId: string | null;
  skillLibraryRoots: string[];
}

export interface RuntimeSession {
  sessionId: string;
  projectId: string;
  providerId: string;
  providerSessionRef: string;
  executionTarget: AgentExecutionTarget;
}

export type LiveRuntimeState =
  "ready" | "working" | "awaiting_approval" | "compacting" | "failed";

export interface LiveRuntimeSummary {
  sessionId: string;
  projectId: string;
  providerId: string;
  state: LiveRuntimeState | string;
  activeRunId: string | null;
  lastActivityAt: string;
}

export interface RuntimeCapacity {
  maxLiveSessions: number;
  liveSessions: LiveRuntimeSummary[];
}

export interface RuntimeEventEnvelope<T = unknown> {
  sessionId: string;
  projectId: string;
  providerId: string;
  /** The run the event belongs to, when the backend knows it. */
  runId?: string | null;
  /**
   * The event's persisted per-run sequence (`PersistedAgentEvent.sequence`).
   * Null for an event that is not persisted; no history snapshot contains it.
   */
  sequence?: number | null;
  payload: T;
}

export interface RoutedAgentEvents {
  sessionId: string;
  projectId: string;
  providerId: string;
  /** See `RuntimeEventEnvelope`; every event in `events` shares them. */
  runId?: string | null;
  sequence?: number | null;
  events: NormalizedAgentEvent[];
}

export interface TerminalSessionInfo {
  id: string;
  projectId: string;
  workingDirectory: string;
}

export type RunState =
  "idle" | "running" | "completed" | "cancelled" | "failed";

export type ApprovalRequestId = string | number;

export interface PendingApproval {
  requestId: ApprovalRequestId;
  actionType: "command" | "file_change";
  title: string;
  summary: string;
  command?: string;
  cwd?: string;
  threadId?: string;
  agentName?: string;
  /** Why automatic approval left this request for a person, when known. */
  autoApprovalRefusal?: string;
}

export interface TokenUsage {
  inputTokens: number;
  outputTokens: number;
  cachedTokens: number;
  cacheWriteTokens: number;
  reasoningOutputTokens: number;
  totalTokens: number;
  contextWindow: number | null;
  toolCalls?: number;
}

export type NormalizedAgentEvent = {
  threadId?: string;
  agentName?: string;
} & (
  | { type: "message.delta"; itemId: string; text: string }
  | { type: "message.completed"; itemId: string; text: string }
  | { type: "image.started"; itemId: string }
  | { type: "image.completed"; image: GeneratedImage }
  | {
      type: "command.started";
      itemId: string;
      command: string;
      cwd?: string;
    }
  | { type: "command.output"; itemId: string; output: string }
  | {
      type: "command.completed";
      itemId: string;
      command: string;
      status: string;
      output?: string;
      exitCode?: number;
    }
  | {
      type: "tool.started";
      itemId: string;
      toolName: string;
      summary: string;
    }
  | {
      type: "tool.completed";
      itemId: string;
      toolName?: string;
      status: "completed" | "failed";
      summary?: string;
    }
  | {
      type: "research.started";
      itemId: string;
      action: "search" | "open" | "find";
      query?: string;
      url?: string;
    }
  | {
      type: "research.completed";
      itemId: string;
      action: "search" | "open" | "find";
      query?: string;
      url?: string;
      sources: ResearchSource[];
      status: "completed" | "failed";
    }
  | { type: "file.diff"; diff: string }
  | { type: "approval.required"; approval: PendingApproval }
  | {
      type: "approval.resolved";
      requestId: ApprovalRequestId;
      decision: "accept" | "decline";
      /** Decided by a Forge policy rather than a person. */
      automatic?: boolean;
      /** Why it was decided this way, when the decision records it. */
      reason?: string;
    }
  | {
      /** Automatic approval declined to decide; a person must review. */
      type: "approval.auto_refused";
      requestId: ApprovalRequestId;
      reason?: string;
    }
  | { type: "usage.updated"; usage: TokenUsage }
  | { type: "routing.updated"; runId: string; decision: RoutingDecision }
  | { type: "efficiency.updated"; runId: string; receipts: EfficiencyReceipts }
  | { type: "compression.started"; itemId: string }
  | { type: "compression.completed"; itemId: string }
  | { type: "compression.failed"; compressionId: string; message: string }
  | { type: "run.started"; turnId?: string }
  | { type: "run.completed"; state: Exclude<RunState, "idle" | "running"> }
  | { type: "run.failed"; message: string }
  | { type: "system.warning"; message: string; code?: string }
  | {
      type: "collaboration.event";
      eventId: string;
      eventType: string;
      phase: string;
      round: number;
      summary: string;
      status: "running" | "completed" | "failed" | "neutral";
    }
  | {
      type: "agent.updated";
      agentId: string;
      parentAgentId?: string;
      name?: string;
      role?: string;
      status: TeamAgentStatus;
      model?: string | null;
      reasoningEffort?: string | null;
      prompt?: string | null;
    }
  | {
      type: "agent.handoff";
      fromAgentId: string;
      toAgentId: string;
      purpose: HandoffEnvelope["purpose"];
      summary: string;
    }
);

export interface ActivityEntry {
  id: string;
  event: NormalizedAgentEvent;
  timestamp: string;
}
