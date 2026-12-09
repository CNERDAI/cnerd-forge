import { confirmAction } from "./modules/core/confirm";
import { profileStorage } from "./modules/core/profile-storage";
import { DEFAULT_CODEX_EXECUTION_TARGET } from "./modules/core/types";
import { DefinitionQualityScope } from "./components/DefinitionQuality";
import { createCoalescedRefresh } from "./modules/core/coalesced-refresh";
import { appliedProjectTeam } from "./modules/core/project-assets";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type CSSProperties,
  type RefObject,
} from "react";
import {
  open as openDialog,
  save as saveDialog,
} from "@tauri-apps/plugin-dialog";
import { AlertCircle, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import "./App.css";
import "./components/ManagerWorkspace.css";
import { ManagerProjects } from "./components/ManagerProjects";
import { SimpleWorkspace } from "./components/SimpleWorkspace";
import {
  isWorkspaceMode,
  managerCommands,
  type ManagerView,
  type WorkspaceMode,
} from "./modules/core/workspace-mode";
import type { EditableProfileConfiguration } from "./components/AgentProfileManager";
import { Conversation } from "./components/Conversation";
import { CommandPalette } from "./components/CommandPalette";
import { DecisionManager } from "./components/DecisionManager";
import { Inspector, type InspectorMode } from "./components/Inspector";
import { PaneResizeHandle } from "./components/PaneResizeHandle";
import { ProjectSetupDialog } from "./components/ProjectSetupDialog";
import { ProjectOnboarding } from "./components/ProjectOnboarding";
import { ProjectAttachmentDialog } from "./components/ProjectAttachmentDialog";
import { ProjectRemovalDialog } from "./components/ProjectRemovalDialog";
import { RuntimeCapacityDialog } from "./components/RuntimeCapacityDialog";
import type { RepositoryActionRequest } from "./components/RepositoryPanel";
import {
  SettingsWorkspace,
  type SettingsView,
} from "./components/SettingsWorkspace";
import { AgentLaunchDialog } from "./components/AgentLaunchDialog";
import { TeamRunDialog } from "./components/TeamRunDialog";
import {
  SchedulerDialog,
  type ScheduleCreateInput,
} from "./components/SchedulerDialog";
import { Sidebar } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { WorkspaceHeader } from "./components/WorkspaceHeader";
import { WorkflowDialog } from "./components/WorkflowDialog";
import { codexProvider } from "./modules/codex-adapter/provider";
import { normalizeCodexEnvelope } from "./modules/codex-adapter/normalize";
import { normalizeClaudeEnvelope } from "./modules/claude-adapter/normalize";
import { normalizeOpenAICompatibleEnvelope } from "./modules/openai-compatible/normalize";
import { schedulerProvider } from "./modules/scheduler/provider";
import {
  applyLiveBatches,
  initialRunViewState,
  isTerminalRunState,
  runViewReducer,
  withAppliedSequence,
  type LiveEventBatch,
  type RunViewState,
} from "./modules/core/run-state";
import { ownsRecommendationRequest } from "./modules/core/recommendation-lifecycle";
import {
  routeLiveEvent,
  seedRunView,
  type PendingRunRoute,
} from "./modules/core/live-routing";
import { routingOverrideReducer } from "./modules/core/routing-override";
import type { CommandPaletteItem } from "./modules/core/command-palette";
import {
  resolveLaunchProfileId,
  type AgentCatalogStatus,
  type ProfileSelectionPreference,
} from "./modules/core/agent-selection";
import {
  buildCollaborationMarkdown,
  buildConversationMarkdown,
  loadCompleteSessionHistory,
  responseMarkdown,
} from "./modules/core/conversation-export";
import {
  loadProjectDraft,
  storeProjectDraft,
  type ProjectComposerDraft,
} from "./modules/core/project-drafts";
import {
  initialWorkspaceNavigationState,
  pushWorkspaceNavigationEntry,
  sameWorkspaceNavigationEntry,
  toggleWorkspaceDestination,
  type WorkspaceNavigationEntry,
  type WorkspaceScreen,
} from "./modules/core/workspace-navigation";
import type {
  AgentGroup,
  AgentProfile,
  AgentExecutionTarget,
  AgentLibraryEntry,
  AgentSession,
  AppearancePreferences,
  AskCodexHistoryEntry,
  AskCodexHistorySummary,
  BundledSkill,
  ContextAudit,
  ContextSelection,
  ConversationCompression,
  CollaborationRun,
  CreatorPrompts,
  DefinitionProposal,
  DecisionCategory,
  DeliveryWorkflow,
  DiscussionSummary,
  Environment,
  EfficiencyReceipts,
  GitHubSourceInspection,
  GitHubSourceItem,
  GitHubSourceItemDetail,
  LibraryDefinitionMutationResult,
  LibraryImportResult,
  LibraryInventory,
  LibraryItem,
  ProjectAssetRecommendation,
  ProjectRecommendationPreferences,
  ProjectRecommendationReport,
  SkillInventory,
  LiveRuntimeSummary,
  Project,
  ProjectMemoryStatus,
  PortableProjectPreview,
  ProjectDecision,
  ProjectDefinitionDraft,
  ProjectSetupFile,
  ProjectSetupInventory,
  ProviderConnection,
  ProjectSkillMutationResult,
  SkillCreationResult,
  ProjectStorageSummary,
  RepositoryDiff,
  RepositoryStatus,
  RepositoryPushSnapshot,
  RuntimeProvider,
  RuntimeModel,
  RuntimeCapacity,
  RuntimeSession,
  CliInstallStatus,
  MachinePermissionState,
  SandboxLevel,
  RoutingTier,
  RunHistory,
  RunPlanPreview,
  ScheduledWorkflow,
  ScheduledWorkflowRun,
  TaskAttachment,
  TeamRunTemplateId,
  StartCollaborationRequest,
  WorkflowTemplate,
  WorkflowStep,
  FollowUpInputCandidate,
} from "./modules/core/types";
import { backend, errorMessage } from "./modules/persistence/backend";
import { shortDate } from "./modules/core/format";
import {
  loadAppearancePreferences,
  saveAppearancePreferences,
} from "./modules/preferences/appearance";
import { reviewSkillLibraryRoot } from "./modules/core/skill-library-roots";
import {
  guardAllows,
  whenGuardAllows,
  type NavigationGuard,
} from "./modules/core/navigation-guard";
import {
  buildFirstTaskSnapshot,
  isUncertainLaunchError,
  summarizeAccess,
  type FirstTaskIntent,
  type FirstTaskProgress,
  type FirstTaskSnapshot,
  type SessionStartOutcome,
  type TaskSubmitOutcome,
} from "./modules/core/first-task-launch";

const DEFAULT_LEFT_PANE_WIDTH = 236;
const DEFAULT_RIGHT_PANE_WIDTH = 340;
const MIN_LEFT_PANE_WIDTH = 180;
const MAX_LEFT_PANE_WIDTH = 560;
const MIN_RIGHT_PANE_WIDTH = 260;
const MAX_RIGHT_PANE_WIDTH = 480;
const MIN_CENTER_WIDTH = 320;
const RESIZER_WIDTH = 6;
const NARROW_WORKSPACE_WIDTH = 900;
const DEFAULT_RUNTIME_CAPACITY: RuntimeCapacity = {
  maxLiveSessions: 2,
  liveSessions: [],
};

interface HistoryLoadEventBuffer {
  requestId: number;
  batches: LiveEventBatch[];
}

/**
 * A task sent to a session whose run id the UI has not been told yet. Live
 * events of its run accumulate in `view` until dispatch returns the run id.
 */
interface PendingSubmission extends PendingRunRoute {
  view: RunViewState;
  startedView: RunViewState;
  /** The run ended before dispatch returned. */
  finished: boolean;
}

// Runs this UI saw end, so a late event never makes one live again.
const MAX_ENDED_RUN_IDS = 200;

function rememberEndedRun(endedRunIds: Set<string>, runId: string) {
  endedRunIds.delete(runId);
  endedRunIds.add(runId);
  for (const oldest of endedRunIds) {
    if (endedRunIds.size <= MAX_ENDED_RUN_IDS) break;
    endedRunIds.delete(oldest);
  }
}

// Complete views of ended runs kept for reopening sessions; history rebuilds
// any view dropped beyond this.
const MAX_CACHED_RUN_VIEWS = 100;

interface RunViewCaches {
  complete: RefObject<Map<string, RunViewState>>;
  headless: RefObject<Map<string, RunViewState>>;
  runSessions: RefObject<Map<string, string>>;
  liveRunBySession: RefObject<Map<string, string>>;
  bySession: RefObject<Map<string, RunViewState>>;
}

/**
 * Keeps the run-view caches bounded. Views of live runs and of the run on
 * screen are never dropped; a dropped view of an ended run is rebuilt from
 * history when its session is opened again.
 */
function pruneRunViews(
  caches: RunViewCaches,
  ...keepRunIds: (string | null | undefined)[]
) {
  const complete = caches.complete.current;
  const headless = caches.headless.current;
  const keep = new Set(caches.liveRunBySession.current.values());
  for (const runId of keepRunIds) if (runId) keep.add(runId);
  for (const runId of [...headless.keys()]) {
    if (!keep.has(runId)) headless.delete(runId);
  }
  let excess = complete.size - MAX_CACHED_RUN_VIEWS;
  for (const runId of [...complete.keys()]) {
    if (excess <= 0) break;
    if (keep.has(runId)) continue;
    complete.delete(runId);
    excess -= 1;
  }
  for (const runId of [...caches.runSessions.current.keys()]) {
    if (!complete.has(runId) && !headless.has(runId)) {
      caches.runSessions.current.delete(runId);
    }
  }
}

/** Drops every cached view of a deleted session's runs. */
function forgetSessionRunViews(caches: RunViewCaches, sessionId: string) {
  const liveRunId = caches.liveRunBySession.current.get(sessionId);
  for (const [runId, owner] of [...caches.runSessions.current]) {
    if (owner !== sessionId && runId !== liveRunId) continue;
    caches.complete.current.delete(runId);
    caches.headless.current.delete(runId);
    caches.runSessions.current.delete(runId);
  }
  if (liveRunId) {
    caches.complete.current.delete(liveRunId);
    caches.headless.current.delete(liveRunId);
  }
  caches.liveRunBySession.current.delete(sessionId);
  caches.bySession.current.delete(sessionId);
}

interface RepositoryTarget {
  projectId: string;
  environmentId: string | null;
  key: string;
}

interface RepositoryResultOwner {
  targetKey: string;
  generation: number;
}

function repositoryTarget(
  projectId: string,
  environment: Environment | null,
): RepositoryTarget {
  const environmentId =
    environment && environment.kind !== "primary" ? environment.id : null;
  return {
    projectId,
    environmentId,
    key: `${projectId}\u0000${environmentId ?? "primary"}`,
  };
}

interface TranscriptTurn {
  runId: string;
  startedAt: string;
  endedAt: string | null;
  providerTurnId: string | null;
  submittedSkills: string[];
  webResearchEnabled: boolean;
  contextAudit: ContextAudit | null;
  view: RunViewState;
}

interface AgentCatalog {
  profiles: AgentProfile[];
  library: AgentLibraryEntry[];
}

function findAgentInCatalog(catalog: AgentCatalog, profileId: string) {
  return (
    catalog.profiles.find((profile) => profile.id === profileId) ??
    catalog.library.find((entry) => entry.profile.id === profileId)?.profile ??
    null
  );
}

type CapacityRequest =
  | {
      kind: "start";
      projectId: string;
      profileId: string;
      executionTarget?: AgentExecutionTarget;
      approvalPolicy?: "manual" | "yolo";
      environmentId?: string | null;
    }
  | { kind: "resume"; projectId: string; session: AgentSession }
  | {
      kind: "branch";
      projectId: string;
      session: AgentSession;
      runId: string;
      providerTurnId: string;
    }
  | { kind: "workflow"; projectId: string; step: WorkflowStep }
  | { kind: "first-task"; intent: FirstTaskIntent }
  | { kind: "manage" }
  | { kind: "limit"; value: number };

function clamp(value: number, min: number, max: number) {
  return Math.min(Math.max(value, min), max);
}

function storedBoolean(key: string, fallback: boolean) {
  const stored = profileStorage.getItem(key);
  return stored === null ? fallback : stored === "true";
}

function storedNumber(key: string, fallback: number) {
  const stored = Number(profileStorage.getItem(key));
  return Number.isFinite(stored) && stored > 0 ? stored : fallback;
}

function storedStringArray(key: string) {
  try {
    const value = JSON.parse(profileStorage.getItem(key) ?? "[]");
    return Array.isArray(value)
      ? value.filter((item): item is string => typeof item === "string")
      : [];
  } catch {
    return [];
  }
}

function discussionSummaryFromRun(run: CollaborationRun): DiscussionSummary {
  return {
    id: run.id,
    projectId: run.projectId,
    title: run.title || run.objective.slice(0, 80),
    objective: run.objective,
    parentRunId: run.parentRunId,
    state: run.state,
    currentPhase: run.currentPhase,
    createdAt: run.createdAt,
    updatedAt: run.updatedAt,
    completedAt: run.completedAt,
    resultAvailable: run.artifacts.some(
      (artifact) => artifact.artifactKind === "final-synthesis",
    ),
    continuationBrief: run.continuationBrief,
    portableState: run.portableState,
    portableRelativePath: run.portableRelativePath,
    portableError: run.portableError,
    participants: run.participants.map((participant) => ({
      id: participant.id,
      position: participant.position,
      agentName: participant.agentName,
      providerId: participant.executionTarget.providerId,
      modelId: participant.executionTarget.modelId,
      state: participant.state,
      sessionId: participant.sessionId,
      analysisAvailable: run.artifacts.some(
        (artifact) => artifact.participantId === participant.id,
      ),
    })),
  };
}

/**
 * Builds a run's turn from a history snapshot. With `base`, a complete view of
 * the run the UI already holds, only the persisted events newer than `base`
 * are applied to it, so what the live view showed is kept and nothing is
 * applied twice.
 */
function transcriptTurnFromHistory(
  session: AgentSession,
  history: RunHistory,
  base?: RunViewState,
): TranscriptTurn {
  let providerTurnId: string | null = null;
  let view =
    base ??
    runViewReducer(initialRunViewState, {
      type: "load",
      prompt: history.run.prompt,
      attachments: history.run.attachments,
      state: history.run.state,
      rootThreadId: session.providerSessionRef,
      events: [],
      toolCalls: history.usage?.toolCalls,
    });
  for (const persistedEvent of history.events) {
    const normalizedEvents =
      session.providerId === "anthropic"
        ? normalizeClaudeEnvelope(persistedEvent.payload)
        : session.providerId === "openai-compatible"
          ? normalizeOpenAICompatibleEnvelope(persistedEvent.payload)
          : normalizeCodexEnvelope(persistedEvent.payload);
    const started = normalizedEvents.find(
      (event) =>
        event.type === "run.started" &&
        event.turnId &&
        (!event.threadId || event.threadId === session.providerSessionRef),
    );
    if (started?.type === "run.started" && started.turnId) {
      providerTurnId = started.turnId;
    }
    view = runViewReducer(view, {
      type: "events",
      events: normalizedEvents,
      timestamp: persistedEvent.createdAt,
      runId: history.run.id,
      sequence: persistedEvent.sequence,
    });
  }
  // The live view's usage is at least as new as the stored usage row.
  if (history.usage && !base) {
    view = runViewReducer(view, {
      type: "events",
      timestamp:
        history.usage.updatedAt ?? history.run.endedAt ?? history.run.startedAt,
      events: [
        {
          type: "usage.updated",
          usage: {
            inputTokens: history.usage.inputTokens ?? 0,
            outputTokens: history.usage.outputTokens ?? 0,
            cachedTokens: history.usage.cachedTokens ?? 0,
            cacheWriteTokens: history.usage.cacheWriteTokens ?? 0,
            reasoningOutputTokens: history.usage.reasoningOutputTokens ?? 0,
            totalTokens:
              history.usage.totalTokens ??
              (history.usage.inputTokens ?? 0) +
                (history.usage.outputTokens ?? 0),
            contextWindow: history.usage.contextTokens,
            toolCalls: history.usage.toolCalls,
          },
        },
      ],
    });
  }
  // The database's terminal state wins whether or not a cached view was the
  // base: a cached view may have missed the end of the run, and an approval
  // request saved after the run ended is never actionable.
  if (isTerminalRunState(history.run.state)) {
    view = {
      ...view,
      runState: history.run.state,
      pendingApproval: null,
      pendingApprovals: [],
    };
  }
  view = withAppliedSequence(view, history.run.id, history.lastSequence ?? 0);
  return {
    runId: history.run.id,
    startedAt: history.run.startedAt,
    endedAt: history.run.endedAt,
    providerTurnId,
    submittedSkills: history.run.appliedSkills ?? [],
    webResearchEnabled: history.run.webResearchMode === "live",
    contextAudit: history.contextAudit,
    view,
  };
}

/** Why Codex cannot run yet, from the provider connection check; or null. */
function codexConnectionIssue(
  connections: ProviderConnection[],
): string | null {
  const codex =
    connections.find(
      (connection) =>
        connection.providerId === "codex" &&
        connection.connectionKind === "local_cli",
    ) ?? connections.find((connection) => connection.providerId === "codex");
  if (!codex) return "Forge could not find the Codex CLI.";
  if (!codex.available)
    return codex.statusDetail || "Forge could not find the Codex CLI.";
  if (!codex.authenticated)
    return codex.statusDetail || "The Codex CLI is not signed in.";
  return null;
}

type ProviderSetupIssue =
  { kind: "codex"; detail: string } | { kind: "none-ready" };

/**
 * The main-screen setup notice: only when no provider connection is usable.
 * Codex install guidance is given only when Codex is the default provider
 * (the selected project's, or the app's when no project is selected).
 */
function providerSetupIssue(
  connections: ProviderConnection[],
  defaultProviderId: string,
): ProviderSetupIssue | null {
  if (
    connections.some(
      (connection) => connection.available && connection.authenticated,
    )
  ) {
    return null;
  }
  const codexIssue = codexConnectionIssue(connections);
  return defaultProviderId === "codex" && codexIssue
    ? { kind: "codex", detail: codexIssue }
    : { kind: "none-ready" };
}

function App() {
  const [workspaceMode, setWorkspaceMode] = useState<WorkspaceMode>("manager");
  const [workspaceModeBusy, setWorkspaceModeBusy] = useState(false);
  const [workspaceModeError, setWorkspaceModeError] = useState<string | null>(
    null,
  );
  const [workspaceModeReady, setWorkspaceModeReady] = useState(false);
  const [managerView, setManagerView] = useState<ManagerView>("agents");
  const managerNavigationGuard = useRef<NavigationGuard<ManagerView> | null>(
    null,
  );
  const simpleContentChanged = useRef(false);
  const workspaceModeRef = useRef<WorkspaceMode>("manager");
  const [projects, setProjects] = useState<Project[]>([]);
  const [detachedProjects, setDetachedProjects] = useState<
    ProjectStorageSummary[]
  >([]);
  const [detachedProjectsLoading, setDetachedProjectsLoading] = useState(false);
  const [projectStorageActionId, setProjectStorageActionId] = useState<
    string | null
  >(null);
  const [projectStorageError, setProjectStorageError] = useState<string | null>(
    null,
  );
  const [projectStorageNotice, setProjectStorageNotice] = useState<
    string | null
  >(null);
  const [projectRemovalProject, setProjectRemovalProject] =
    useState<Project | null>(null);
  const [projectRemovalSummary, setProjectRemovalSummary] =
    useState<ProjectStorageSummary | null>(null);
  const [projectRemovalLoading, setProjectRemovalLoading] = useState(false);
  const [pendingProjectAttachment, setPendingProjectAttachment] = useState<{
    path: string;
    preview: PortableProjectPreview;
  } | null>(null);
  const [projectAttachmentBusy, setProjectAttachmentBusy] = useState(false);
  const [projectAttachmentError, setProjectAttachmentError] = useState<
    string | null
  >(null);
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(
    null,
  );
  const [deferredSetupProjects, setDeferredSetupProjects] = useState<
    Set<string>
  >(() => new Set());
  const [sessions, setSessions] = useState<AgentSession[]>([]);
  const [sidebarSessionsByProject, setSidebarSessionsByProject] = useState<
    Record<string, AgentSession[]>
  >({});
  const sidebarSessions = useMemo(() => {
    const sessionsById = new Map<string, AgentSession>();
    for (const cachedSessions of Object.values(sidebarSessionsByProject)) {
      for (const cachedSession of cachedSessions) {
        sessionsById.set(cachedSession.id, cachedSession);
      }
    }
    for (const currentSession of sessions) {
      sessionsById.set(currentSession.id, currentSession);
    }
    return Array.from(sessionsById.values());
  }, [sessions, sidebarSessionsByProject]);
  const [runtimeProviders, setRuntimeProviders] = useState<RuntimeProvider[]>(
    [],
  );
  const [providerConnections, setProviderConnections] = useState<
    ProviderConnection[]
  >([]);
  const [modelsByProvider, setModelsByProvider] = useState<
    Record<string, RuntimeModel[]>
  >({});
  const [activeAgentGroupName, setActiveAgentGroupName] = useState<
    string | null
  >(null);
  const [activeAgentGroup, setActiveAgentGroup] = useState<AgentGroup | null>(
    null,
  );
  const [modelCatalogErrors, setModelCatalogErrors] = useState<
    Record<string, string | null>
  >({});
  const [modelCatalogLoading, setModelCatalogLoading] = useState<
    Record<string, boolean>
  >({});
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsInitialView, setSettingsInitialView] =
    useState<SettingsView>("runtime-providers");
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [machinePermissionState, setMachinePermissionState] =
    useState<MachinePermissionState | null>(null);
  const [projectEnvironments, setProjectEnvironments] = useState<Environment[]>(
    [],
  );
  const [cliInstallStatus, setCliInstallStatus] =
    useState<CliInstallStatus | null>(null);
  const [localControlBusy, setLocalControlBusy] = useState(false);
  const [localControlError, setLocalControlError] = useState<string | null>(
    null,
  );
  const [projectMemoryStatus, setProjectMemoryStatus] =
    useState<ProjectMemoryStatus | null>(null);
  const [projectMemoryBusy, setProjectMemoryBusy] = useState(false);
  const [projectMemoryError, setProjectMemoryError] = useState<string | null>(
    null,
  );
  const [providerBusy, setProviderBusy] = useState(false);
  const [providerError, setProviderError] = useState<string | null>(null);
  // The main-screen provider setup notice is derived from the current
  // connections once they have loaded; the user may dismiss it.
  const [providerConnectionsLoaded, setProviderConnectionsLoaded] =
    useState(false);
  const [providerNoticeDismissed, setProviderNoticeDismissed] = useState(false);
  // Startup could not read projects or the workspace mode; nothing else can
  // work until it is retried.
  const [bootError, setBootError] = useState<string | null>(null);
  const [bootAttempt, setBootAttempt] = useState(0);
  const [agentProfiles, setAgentProfiles] = useState<AgentProfile[]>([]);
  const [agentLibrary, setAgentLibrary] = useState<AgentLibraryEntry[]>([]);
  const [profilesProjectId, setProfilesProjectId] = useState<string | null>(
    null,
  );
  const [selectedProfileId, setSelectedProfileId] = useState<string | null>(
    null,
  );
  const [selectedManagedProfileId, setSelectedManagedProfileId] = useState<
    string | null
  >(null);
  const [profileManagerOpen, setProfileManagerOpen] = useState(false);
  const [profileBusy, setProfileBusy] = useState(false);
  const [profileError, setProfileError] = useState<string | null>(null);
  const [profileCatalogError, setProfileCatalogError] = useState<string | null>(
    null,
  );
  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(
    null,
  );
  const [runtimeCapacity, setRuntimeCapacity] = useState<RuntimeCapacity>(
    DEFAULT_RUNTIME_CAPACITY,
  );
  const [capacityRequest, setCapacityRequest] =
    useState<CapacityRequest | null>(null);
  const [capacityBusySessionId, setCapacityBusySessionId] = useState<
    string | null
  >(null);
  const [capacityBusy, setCapacityBusy] = useState(false);
  const [capacityError, setCapacityError] = useState<string | null>(null);
  const [sessionActionId, setSessionActionId] = useState<string | null>(null);
  const [terminalRequest, setTerminalRequest] = useState(0);
  const [activeRunId, setActiveRunId] = useState<string | null>(null);
  const [transcriptTurns, setTranscriptTurns] = useState<TranscriptTurn[]>([]);
  const [historyHasMore, setHistoryHasMore] = useState(false);
  const [historyBusy, setHistoryBusy] = useState(false);
  const [conversationExportBusy, setConversationExportBusy] = useState(false);
  const [latestCompression, setLatestCompression] =
    useState<ConversationCompression | null>(null);
  const [compactionPending, setCompactionPending] = useState(false);
  const [composerValue, setComposerValue] = useState("");
  const [, setComposerRevision] = useState(0);
  const [composerAttachments, setComposerAttachments] = useState<
    TaskAttachment[]
  >([]);
  const [checkSkills, setCheckSkills] = useState(true);
  const [webResearchEnabled, setWebResearchEnabled] = useState(false);
  const [firstTaskReview, setFirstTaskReview] = useState(false);
  const [firstTaskProgress, setFirstTaskProgress] =
    useState<FirstTaskProgress>("idle");
  const [firstTaskRetryIntent, setFirstTaskRetryIntent] = useState<{
    intent: FirstTaskIntent;
    runtime: RuntimeSession;
  } | null>(null);
  const [firstTaskReviewSnapshot, setFirstTaskReviewSnapshot] =
    useState<FirstTaskSnapshot | null>(null);
  const [excludedSkillNames, setExcludedSkillNames] = useState<string[]>([]);
  const [submittedSkills, setSubmittedSkills] = useState<string[]>([]);
  const [submittedWebResearchEnabled, setSubmittedWebResearchEnabled] =
    useState(false);
  const [attachmentBusy, setAttachmentBusy] = useState(false);
  const [booting, setBooting] = useState(true);
  const [working, setWorking] = useState(false);
  const [startingSession, setStartingSession] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [appearancePreferences, setAppearancePreferences] =
    useState<AppearancePreferences>(() => loadAppearancePreferences());
  const [inspectorMode, setInspectorMode] = useState<InspectorMode>("run");
  const [repositoryStatus, setRepositoryStatus] =
    useState<RepositoryStatus | null>(null);
  const [repositoryDiff, setRepositoryDiff] = useState<RepositoryDiff | null>(
    null,
  );
  const [repositorySelectedPath, setRepositorySelectedPath] = useState<
    string | null
  >(null);
  const [repositoryStatusLoading, setRepositoryStatusLoading] = useState(false);
  const [repositoryDiffLoading, setRepositoryDiffLoading] = useState(false);
  const [repositoryBusy, setRepositoryBusy] = useState(false);
  const [repositoryError, setRepositoryError] = useState<string | null>(null);
  const [repositoryNotice, setRepositoryNotice] = useState<string | null>(null);
  const [repositoryActionRequest, setRepositoryActionRequest] =
    useState<RepositoryActionRequest | null>(null);
  const [approvalBusy, setApprovalBusy] = useState(false);
  const approvalInFlightRef = useRef(false);
  const [approvalModeBusy, setApprovalModeBusy] = useState(false);
  const [approvalFocusRequest, setApprovalFocusRequest] = useState(0);
  const [contextPreview, setContextPreview] = useState<ContextSelection | null>(
    null,
  );
  const [runPlanPreview, setRunPlanPreview] = useState<RunPlanPreview | null>(
    null,
  );
  const [routingOverride, dispatchRoutingOverride] = useReducer(
    routingOverrideReducer,
    null,
  );
  const [efficiencyReceipts, setEfficiencyReceipts] =
    useState<EfficiencyReceipts | null>(null);
  const [indexedProjectId, setIndexedProjectId] = useState<string | null>(null);
  const [activeContextAudit, setActiveContextAudit] =
    useState<ContextAudit | null>(null);
  const [contextBusy, setContextBusy] = useState(false);
  const [contextError, setContextError] = useState<string | null>(null);
  const [projectDecisions, setProjectDecisions] = useState<ProjectDecision[]>(
    [],
  );
  const [decisionManagerOpen, setDecisionManagerOpen] = useState(false);
  const [decisionBusy, setDecisionBusy] = useState(false);
  const [decisionError, setDecisionError] = useState<string | null>(null);
  const [projectSetup, setProjectSetup] =
    useState<ProjectSetupInventory | null>(null);
  const [creatorPrompts, setCreatorPrompts] = useState<CreatorPrompts | null>(
    null,
  );
  const [projectSetupOpen, setProjectSetupOpen] = useState(false);
  const [projectSetupBusy, setProjectSetupBusy] = useState(false);
  const [projectSetupError, setProjectSetupError] = useState<string | null>(
    null,
  );
  const [askCodexHistory, setAskCodexHistory] = useState<
    AskCodexHistorySummary[]
  >([]);
  const [askCodexHistoryBusy, setAskCodexHistoryBusy] = useState(false);
  const [askCodexHistoryError, setAskCodexHistoryError] = useState<
    string | null
  >(null);
  const [askCodexReplay, setAskCodexReplay] =
    useState<AskCodexHistoryEntry | null>(null);
  const [skillLibrary, setSkillLibrary] = useState<LibraryInventory | null>(
    null,
  );
  const [skillInventory, setSkillInventory] = useState<SkillInventory | null>(
    null,
  );
  const [skillInventoryBusy, setSkillInventoryBusy] = useState(false);
  const [skillInventoryError, setSkillInventoryError] = useState<string | null>(
    null,
  );
  const [projectRecommendations, setProjectRecommendations] =
    useState<ProjectRecommendationReport | null>(null);
  const [projectRecommendationsBusy, setProjectRecommendationsBusy] =
    useState(false);
  const [projectRecommendationsError, setProjectRecommendationsError] =
    useState<string | null>(null);
  const [bundledSkills, setBundledSkills] = useState<BundledSkill[]>([]);
  const [githubSources, setGithubSources] = useState<GitHubSourceInspection[]>(
    [],
  );
  const [githubSourceBusy, setGithubSourceBusy] = useState(false);
  const [githubSourceError, setGithubSourceError] = useState<string | null>(
    null,
  );
  const [skillLibraryRoots, setSkillLibraryRoots] = useState<string[]>(() =>
    storedStringArray("cnerd:library-scan-roots"),
  );
  const [skillLibraryBusy, setSkillLibraryBusy] = useState(false);
  const [skillLibraryError, setSkillLibraryError] = useState<string | null>(
    null,
  );
  const [deliveryWorkflows, setDeliveryWorkflows] = useState<
    DeliveryWorkflow[]
  >([]);
  const [workflowTemplates, setWorkflowTemplates] = useState<
    WorkflowTemplate[]
  >([]);
  const [collaborationRuns, setCollaborationRuns] = useState<
    CollaborationRun[]
  >([]);
  const [discussionSummaries, setDiscussionSummaries] = useState<
    DiscussionSummary[]
  >([]);
  const [discussionCatalogStatus, setDiscussionCatalogStatus] = useState<
    "loading" | "ready" | "error"
  >("ready");
  const [discussionCatalogError, setDiscussionCatalogError] = useState<
    string | null
  >(null);
  const [focusedDiscussionId, setFocusedDiscussionId] = useState<string | null>(
    null,
  );
  const [focusedDiscussionArtifactId, setFocusedDiscussionArtifactId] =
    useState<string | null>(null);
  const [discussionInitialView, setDiscussionInitialView] = useState<
    "analysis" | "details"
  >("analysis");
  const [followUpDiscussion, setFollowUpDiscussion] = useState<{
    parentRunId: string;
    title: string;
    brief: string;
    candidates: FollowUpInputCandidate[];
  } | null>(null);
  const [workflowDialogOpen, setWorkflowDialogOpen] = useState(false);
  const [workflowBusy, setWorkflowBusy] = useState(false);
  const [workflowError, setWorkflowError] = useState<string | null>(null);
  const [teamRunDialogOpen, setTeamRunDialogOpen] = useState(false);
  const [leadSpecialistsDialogOpen, setLeadSpecialistsDialogOpen] =
    useState(false);
  const [teamRunBusy, setTeamRunBusy] = useState(false);
  const [teamRunError, setTeamRunError] = useState<string | null>(null);
  const [launchInitialMode, setLaunchInitialMode] = useState<
    "single" | "collaborate"
  >("single");
  const [scheduledWorkflows, setScheduledWorkflows] = useState<
    ScheduledWorkflow[]
  >([]);
  const [schedulerDialogOpen, setSchedulerDialogOpen] = useState(false);
  const [schedulerBusy, setSchedulerBusy] = useState(false);
  const [schedulerRefreshing, setSchedulerRefreshing] = useState(false);
  const [schedulerError, setSchedulerError] = useState<string | null>(null);
  const [appError, setAppError] = useState<string | null>(null);
  const [leftPaneOpen, setLeftPaneOpen] = useState(() =>
    storedBoolean("cnerd:left-pane-open", true),
  );
  const [rightPaneOpen, setRightPaneOpen] = useState(() =>
    storedBoolean("cnerd:right-pane-open", true),
  );
  const [compactPane, setCompactPane] = useState<"left" | "right" | null>(null);
  const [leftPaneWidth, setLeftPaneWidth] = useState(() =>
    storedNumber("cnerd:left-pane-width", DEFAULT_LEFT_PANE_WIDTH),
  );
  const [rightPaneWidth, setRightPaneWidth] = useState(() =>
    storedNumber("cnerd:right-pane-width", DEFAULT_RIGHT_PANE_WIDTH),
  );
  const [viewportWidth, setViewportWidth] = useState(window.innerWidth);
  const [runView, dispatchRunView] = useReducer(
    runViewReducer,
    initialRunViewState,
  );
  const [workspaceNavigation, setWorkspaceNavigation] = useState(
    initialWorkspaceNavigationState,
  );
  const [navigationTransitioning, setNavigationTransitioning] = useState(false);
  const [navigationRevision, refreshNavigation] = useReducer(
    (revision) => revision + 1,
    0,
  );
  const selectedProjectIdRef = useRef(selectedProjectId);
  const selectedSessionIdRef = useRef(selectedSessionId);
  const activeRunIdRef = useRef(activeRunId);
  const sessionHistoryRequestRef = useRef(0);
  const agentCatalogRequestRef = useRef(0);
  const skillInventoryRequestRef = useRef(0);
  const skillLibraryRequestRef = useRef(0);
  const projectSetupRefreshRequestRef = useRef(0);
  const projectRecommendationRequestRef = useRef(0);
  const repositoryTargetRef = useRef<RepositoryTarget | null>(null);
  const repositoryTargetKeyRef = useRef<string | null>(null);
  const repositoryStatusRequestRef = useRef(0);
  const repositoryDiffRequestRef = useRef(0);
  const repositoryMutationRef = useRef(0);
  const repositorySelectedPathRef = useRef<string | null>(null);
  const repositoryStatusOwnerRef = useRef<RepositoryResultOwner | null>(null);
  const repositoryDiffOwnerRef = useRef<
    (RepositoryResultOwner & { path: string }) | null
  >(null);
  const runViewsBySessionRef = useRef(new Map<string, RunViewState>());
  // Complete run views: built by a submission or a history load, then
  // extended by live events.
  const runViewsByRunRef = useRef(new Map<string, RunViewState>());
  // Views the event subscriber starts for a live run with no complete view
  // (a run this UI did not submit or has not loaded). They lack the prompt
  // and earlier output, so they are shown only until history loads.
  const headlessRunViewsRef = useRef(new Map<string, RunViewState>());
  // The session of every run with a cached view, so deleting a session can
  // drop its views.
  const runSessionRef = useRef(new Map<string, string>());
  // The run each session is running now: set by dispatch, the runtime
  // capacity read, a history page or the first event of a run started
  // elsewhere; cleared when that run ends.
  const liveRunBySessionRef = useRef(new Map<string, string>());
  const endedRunIdsRef = useRef(new Set<string>());
  // Opens the selected session again when a run started elsewhere goes live
  // in it, so its view is built from history plus live events.
  const reloadSessionHistoryRef = useRef<(sessionId: string) => void>(
    () => undefined,
  );
  const runViewCachesRef = useRef<RunViewCaches>({
    complete: runViewsByRunRef,
    headless: headlessRunViewsRef,
    runSessions: runSessionRef,
    liveRunBySession: liveRunBySessionRef,
    bySession: runViewsBySessionRef,
  });
  // Event batches for a session that arrive while showSessionHistory is
  // reading a database snapshot of it; merged by sequence afterwards.
  const historyLoadEventsRef = useRef(
    new Map<string, HistoryLoadEventBuffer>(),
  );
  // Counts task submissions per session so a history read that started
  // before a submission cannot replace the submitted run afterwards.
  const taskSubmissionsBySessionRef = useRef(new Map<string, number>());
  const runOwnershipGenerationRef = useRef(0);
  const capacityRequestRef = useRef(0);
  const appliedCapacityRequestRef = useRef(0);
  const pendingSubmissionBySessionRef = useRef(
    new Map<string, PendingSubmission>(),
  );
  // Capacity is an asynchronous observation, not authority to roll back a
  // newer submission. Apply identity and UI state together at the read boundary.
  const refreshRuntimeCapacity = useCallback(
    async (
      read: () => Promise<RuntimeCapacity> = () => backend.getRuntimeCapacity(),
    ) => {
      const generation = runOwnershipGenerationRef.current;
      const request = ++capacityRequestRef.current;
      const capacity = await read();
      if (
        generation === runOwnershipGenerationRef.current &&
        request > appliedCapacityRequestRef.current
      ) {
        appliedCapacityRequestRef.current = request;
        for (const runtime of capacity.liveSessions) {
          if (
            runtime.activeRunId &&
            !pendingSubmissionBySessionRef.current.has(runtime.sessionId) &&
            !endedRunIdsRef.current.has(runtime.activeRunId)
          ) {
            liveRunBySessionRef.current.set(
              runtime.sessionId,
              runtime.activeRunId,
            );
          }
        }
        setRuntimeCapacity(capacity);
      }
      return capacity;
    },
    [],
  );
  const projectDraftsRef = useRef(new Map<string, ProjectComposerDraft>());
  const composerRevisionRef = useRef(0);
  const attachmentRequestRef = useRef(0);
  const firstTaskOperationRef = useRef<{
    intentId: string;
    sessionId: string | null;
  } | null>(null);
  const navigationRecordingPausedRef = useRef(false);
  const navigationRestoreTargetRef = useRef<WorkspaceNavigationEntry | null>(
    null,
  );
  const autoContinuingWorkflowSessionsRef = useRef(new Set<string>());
  const autoContinueFailedSessionsRef = useRef(new Set<string>());
  const startWorkflowStepWithCleanupRef = useRef<
    (
      step: WorkflowStep,
      projectId: string,
      workflow?: DeliveryWorkflow,
    ) => Promise<void>
  >(async () => undefined);

  const selectedProject = useMemo(
    () => projects.find((project) => project.id === selectedProjectId) ?? null,
    [projects, selectedProjectId],
  );
  useEffect(() => {
    let disposed = false;
    if (!selectedProject?.primaryAgentGroupId) {
      setActiveAgentGroupName(null);
      setActiveAgentGroup(null);
      return;
    }
    const savedTeam = appliedProjectTeam(selectedProject, []);
    if (savedTeam) {
      setActiveAgentGroup(savedTeam);
      setActiveAgentGroupName(savedTeam.name);
      return;
    }
    void backend
      .listAgentGroups(false)
      .then((groups) => {
        if (disposed) return;
        const activeGroup = appliedProjectTeam(selectedProject, groups);
        setActiveAgentGroup(activeGroup);
        setActiveAgentGroupName(activeGroup?.name ?? null);
      })
      .catch(() => {
        if (!disposed) {
          setActiveAgentGroup(null);
          setActiveAgentGroupName(null);
        }
      });
    return () => {
      disposed = true;
    };
  }, [selectedProject]);
  const onboardingVisible = Boolean(
    selectedProject &&
    (selectedProject.setupState ?? "ready") !== "ready" &&
    !deferredSetupProjects.has(selectedProject.id) &&
    !projectSetupOpen,
  );
  const selectedLiveRuntime = useMemo(
    () =>
      runtimeCapacity.liveSessions.find(
        (runtime) => runtime.sessionId === selectedSessionId,
      ) ?? null,
    [runtimeCapacity.liveSessions, selectedSessionId],
  );
  const liveSessionId = selectedLiveRuntime?.sessionId ?? null;
  const backgroundApproval = useMemo(
    () =>
      runtimeCapacity.liveSessions.find(
        (runtime) =>
          runtime.state === "awaiting_approval" &&
          runtime.sessionId !== selectedSessionId,
      ) ?? null,
    [runtimeCapacity.liveSessions, selectedSessionId],
  );
  const selectedSession = useMemo(
    () => sessions.find((session) => session.id === selectedSessionId) ?? null,
    [sessions, selectedSessionId],
  );
  const repositoryEnvironment = useMemo(
    () =>
      projectEnvironments.find(
        (environment) => environment.id === selectedSession?.environmentId,
      ) ??
      projectEnvironments.find(
        (environment) => environment.kind === "primary",
      ) ??
      null,
    [projectEnvironments, selectedSession?.environmentId],
  );
  const activeRepositoryTarget = useMemo(
    () =>
      selectedProjectId
        ? repositoryTarget(selectedProjectId, repositoryEnvironment)
        : null,
    [repositoryEnvironment, selectedProjectId],
  );
  const repositoryLoading = repositoryStatusLoading || repositoryDiffLoading;

  useLayoutEffect(() => {
    repositoryTargetRef.current = activeRepositoryTarget;
    const nextKey = activeRepositoryTarget?.key ?? null;
    if (repositoryTargetKeyRef.current === nextKey) return;
    repositoryTargetKeyRef.current = nextKey;
    repositoryStatusRequestRef.current += 1;
    repositoryDiffRequestRef.current += 1;
    repositoryStatusOwnerRef.current = null;
    repositoryDiffOwnerRef.current = null;
    repositorySelectedPathRef.current = null;
    setRepositoryStatus(null);
    setRepositoryDiff(null);
    setRepositorySelectedPath(null);
    setRepositoryStatusLoading(false);
    setRepositoryDiffLoading(false);
    setRepositoryError(null);
    setRepositoryNotice(null);
    setRepositoryActionRequest(null);
  }, [activeRepositoryTarget]);
  const selectedProfile = useMemo(
    () =>
      agentProfiles.find((profile) => profile.id === selectedProfileId) ?? null,
    [agentProfiles, selectedProfileId],
  );
  const selectedAccessSummary = useMemo(
    () => summarizeAccess(selectedProfile, machinePermissionState),
    [machinePermissionState, selectedProfile],
  );
  const agentCatalogStatus: AgentCatalogStatus = !selectedProject
    ? "ready"
    : profilesProjectId === selectedProject.id
      ? "ready"
      : profileCatalogError
        ? "error"
        : "loading";
  const activeDecisionCount = useMemo(
    () =>
      projectDecisions.filter((decision) => decision.state === "active").length,
    [projectDecisions],
  );
  const activeWorkflow = useMemo(
    () =>
      deliveryWorkflows.find((workflow) => workflow.state === "active") ?? null,
    [deliveryWorkflows],
  );
  const pendingScheduleCount = useMemo(
    () =>
      scheduledWorkflows.reduce(
        (count, schedule) =>
          count + schedule.runs.filter((run) => run.state === "pending").length,
        0,
      ),
    [scheduledWorkflows],
  );
  const hasLiveSession = selectedLiveRuntime !== null;
  const parallelWorkingCount = runtimeCapacity.liveSessions.filter(
    (runtime) =>
      runtime.projectId === selectedProjectId &&
      ["working", "awaiting_approval", "compacting"].includes(runtime.state),
  ).length;
  const collaborationWorkingCount = discussionSummaries
    .filter((run) => run.state === "running")
    .reduce((count, run) => count + run.participants.length, 0);
  const selectedSessionCollaboration = useMemo(
    () =>
      collaborationRuns.find(
        (run) => run.id === selectedSession?.workflowRunId,
      ) ?? null,
    [collaborationRuns, selectedSession?.workflowRunId],
  );
  const visibleActivities = useMemo(() => {
    const participantId = selectedSession?.workflowParticipantId;
    if (!selectedSessionCollaboration || !participantId) {
      return runView.activities;
    }
    const collaborationActivities = selectedSessionCollaboration.timeline
      .filter(
        (event) =>
          event.participantId === participantId ||
          event.sourceParticipantId === participantId ||
          event.targetParticipantId === participantId,
      )
      .map((event) => ({
        id: `collaboration:${event.id}`,
        timestamp: event.createdAt,
        event: {
          type: "collaboration.event" as const,
          eventId: event.id,
          eventType: event.eventType,
          phase: event.phase,
          round: event.round,
          summary: event.summary,
          status: event.eventType.includes("failed")
            ? ("failed" as const)
            : event.eventType.includes("completed") ||
                event.eventType === "artifact-saved"
              ? ("completed" as const)
              : event.eventType.includes("started") ||
                  event.eventType.includes("dispatched") ||
                  event.eventType === "handoff-delivered"
                ? ("running" as const)
                : ("neutral" as const),
        },
      }));
    return [...runView.activities, ...collaborationActivities].sort((a, b) =>
      a.timestamp.localeCompare(b.timestamp),
    );
  }, [
    runView.activities,
    selectedSessionCollaboration,
    selectedSession?.workflowParticipantId,
  ]);
  const compressionActive =
    compactionPending ||
    latestCompression?.state === "requested" ||
    latestCompression?.state === "running";
  const activeWorkspaceScreen: WorkspaceScreen =
    workspaceMode === "manager"
      ? settingsOpen
        ? "settings"
        : managerView === "projects" && selectedProject
          ? "project-setup"
          : "workspace"
      : projectSetupOpen
        ? "project-setup"
        : settingsOpen
          ? "settings"
          : workflowDialogOpen
            ? "workflow"
            : schedulerDialogOpen
              ? "scheduler"
              : "workspace";
  const navigationSnapshot = useMemo<WorkspaceNavigationEntry>(
    () => ({
      projectId: selectedProjectId,
      sessionId: selectedSessionId,
      screen: activeWorkspaceScreen,
    }),
    [activeWorkspaceScreen, selectedProjectId, selectedSessionId],
  );
  const previousNavigationEntry =
    workspaceNavigation.entries[workspaceNavigation.index - 1] ?? null;
  const nextNavigationEntry =
    workspaceNavigation.entries[workspaceNavigation.index + 1] ?? null;
  const canNavigateToEntry = (entry: WorkspaceNavigationEntry | null) =>
    Boolean(entry && (entry.projectId !== null || selectedProjectId === null));
  const canNavigateBack =
    !navigationTransitioning && canNavigateToEntry(previousNavigationEntry);
  const canNavigateForward =
    !navigationTransitioning && canNavigateToEntry(nextNavigationEntry);
  const narrowWorkspace = viewportWidth <= NARROW_WORKSPACE_WIDTH;
  const leftPaneVisible =
    workspaceMode === "advanced" &&
    (narrowWorkspace ? compactPane === "left" : leftPaneOpen);
  const rightPaneVisible =
    workspaceMode === "advanced" &&
    (narrowWorkspace ? compactPane === "right" : rightPaneOpen);

  const paneLayout = useMemo(() => {
    const visibleResizers = Number(leftPaneVisible) + Number(rightPaneVisible);
    const paneAllowance = Math.max(
      0,
      viewportWidth - MIN_CENTER_WIDTH - visibleResizers * RESIZER_WIDTH,
    );
    let left = leftPaneVisible
      ? clamp(leftPaneWidth, MIN_LEFT_PANE_WIDTH, MAX_LEFT_PANE_WIDTH)
      : 0;
    let right = rightPaneVisible
      ? clamp(rightPaneWidth, MIN_RIGHT_PANE_WIDTH, MAX_RIGHT_PANE_WIDTH)
      : 0;
    let overflow = Math.max(0, left + right - paneAllowance);

    if (rightPaneVisible && overflow > 0) {
      const reduction = Math.min(overflow, right - MIN_RIGHT_PANE_WIDTH);
      right -= reduction;
      overflow -= reduction;
    }
    if (leftPaneVisible && overflow > 0) {
      const reduction = Math.min(overflow, left - MIN_LEFT_PANE_WIDTH);
      left -= reduction;
      overflow -= reduction;
    }

    if (overflow > 0) {
      const total = Math.max(1, left + right);
      left = Math.max(0, left - overflow * (left / total));
      right = Math.max(0, right - overflow * (right / total));
    }

    return {
      left,
      right,
      leftMax: Math.max(
        MIN_LEFT_PANE_WIDTH,
        Math.min(
          MAX_LEFT_PANE_WIDTH,
          paneAllowance - (rightPaneVisible ? right : 0),
        ),
      ),
      rightMax: Math.max(
        MIN_RIGHT_PANE_WIDTH,
        Math.min(
          MAX_RIGHT_PANE_WIDTH,
          paneAllowance - (leftPaneVisible ? left : 0),
        ),
      ),
    };
  }, [
    leftPaneVisible,
    leftPaneWidth,
    rightPaneVisible,
    rightPaneWidth,
    viewportWidth,
  ]);

  const shellStyle = {
    "--sidebar-width": `${paneLayout.left}px`,
    "--inspector-width": `${paneLayout.right}px`,
  } as CSSProperties;

  useEffect(() => {
    const handleResize = () => {
      setViewportWidth(window.innerWidth);
      if (window.innerWidth > NARROW_WORKSPACE_WIDTH) setCompactPane(null);
    };
    window.addEventListener("resize", handleResize);
    return () => window.removeEventListener("resize", handleResize);
  }, []);

  useEffect(() => {
    profileStorage.setItem("cnerd:left-pane-open", String(leftPaneOpen));
    profileStorage.setItem("cnerd:right-pane-open", String(rightPaneOpen));
    profileStorage.setItem("cnerd:left-pane-width", String(leftPaneWidth));
    profileStorage.setItem("cnerd:right-pane-width", String(rightPaneWidth));
  }, [leftPaneOpen, leftPaneWidth, rightPaneOpen, rightPaneWidth]);

  useEffect(() => {
    profileStorage.setItem(
      "cnerd:library-scan-roots",
      JSON.stringify(skillLibraryRoots),
    );
  }, [skillLibraryRoots]);

  useEffect(() => {
    selectedProjectIdRef.current = selectedProjectId;
  }, [selectedProjectId]);

  useEffect(() => {
    selectedSessionIdRef.current = selectedSessionId;
  }, [selectedSessionId]);

  useEffect(() => {
    if (!selectedProjectId) return;
    if (sessions.some((session) => session.projectId !== selectedProjectId)) {
      return;
    }
    setSidebarSessionsByProject((current) => ({
      ...current,
      [selectedProjectId]: sessions,
    }));
  }, [selectedProjectId, sessions]);

  useEffect(() => {
    activeRunIdRef.current = activeRunId;
  }, [activeRunId]);

  useEffect(() => {
    const sessionId = selectedSessionIdRef.current;
    if (sessionId) {
      runViewsBySessionRef.current.set(sessionId, runView);
    }
    // The run caches are the only writer of event-driven updates; the view
    // on screen is a copy of a cached view. Writing it back could replace a
    // newer cached view (one the subscriber stored after this render) and
    // lose events, so it only seeds a run that has no cached view. A headless
    // view shown while history loads must not become complete.
    if (
      activeRunIdRef.current &&
      !pendingSubmissionBySessionRef.current.has(sessionId ?? "") &&
      !headlessRunViewsRef.current.has(activeRunIdRef.current) &&
      seedRunView(runViewsByRunRef.current, activeRunIdRef.current, runView)
    ) {
      if (sessionId) {
        runSessionRef.current.set(activeRunIdRef.current, sessionId);
      }
    }
  }, [runView]);

  useEffect(() => {
    if (booting || navigationRecordingPausedRef.current) return;
    const restoreTarget = navigationRestoreTargetRef.current;
    if (restoreTarget) {
      if (sameWorkspaceNavigationEntry(navigationSnapshot, restoreTarget)) {
        navigationRestoreTargetRef.current = null;
      }
      return;
    }
    setWorkspaceNavigation((current) =>
      pushWorkspaceNavigationEntry(current, navigationSnapshot),
    );
  }, [booting, navigationRevision, navigationSnapshot]);

  useEffect(() => {
    setRunPlanPreview(null);
    setEfficiencyReceipts(null);
  }, [selectedProjectId]);

  useEffect(() => {
    setRunPlanPreview(null);
    setEfficiencyReceipts(null);
  }, [selectedSessionId]);

  const reloadWorkflows = useCallback(async (projectId: string) => {
    const workflows = await backend.listDeliveryWorkflows(projectId);
    if (selectedProjectIdRef.current === projectId) {
      setDeliveryWorkflows(workflows);
    }
  }, []);

  const loadCollaborationDetails = useCallback(async (projectId: string) => {
    const runs = await backend.listCollaborationRuns(projectId);
    if (selectedProjectIdRef.current === projectId) {
      setCollaborationRuns(runs);
    }
    return runs;
  }, []);

  const reloadDiscussionSummaries = useCallback(async (projectId: string) => {
    setDiscussionCatalogStatus("loading");
    setDiscussionCatalogError(null);
    try {
      const discussions = await backend.listDiscussionSummaries(projectId);
      if (selectedProjectIdRef.current === projectId) {
        setDiscussionSummaries(discussions);
        setDiscussionCatalogStatus("ready");
      }
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setDiscussionCatalogStatus("error");
        setDiscussionCatalogError(errorMessage(error));
      }
    }
  }, []);

  const reloadSchedules = useCallback(async (projectId: string) => {
    const schedules = await backend.listScheduledWorkflows(projectId);
    if (selectedProjectIdRef.current === projectId) {
      setScheduledWorkflows(schedules);
    }
  }, []);

  const reloadRepositoryStatus = useCallback(
    async (target: RepositoryTarget) => {
      const generation = ++repositoryStatusRequestRef.current;
      const isCurrent = () =>
        repositoryTargetRef.current?.key === target.key &&
        repositoryStatusRequestRef.current === generation;
      if (repositoryTargetRef.current?.key !== target.key) return null;
      setRepositoryStatusLoading(true);
      setRepositoryError(null);
      try {
        const status = await backend.getRepositoryStatus(
          target.projectId,
          target.environmentId,
        );
        if (status.projectId !== target.projectId) {
          throw new Error(
            "Repository details did not match the requested project. Refresh before continuing.",
          );
        }
        if (!isCurrent()) return null;
        repositoryStatusOwnerRef.current = {
          targetKey: target.key,
          generation,
        };
        setRepositoryStatus(status);
        if (!target.environmentId) {
          setProjects((current) =>
            current.map((project) =>
              project.id === target.projectId
                ? {
                    ...project,
                    branch: status.branch || project.branch,
                    isDirty: status.dirty,
                  }
                : project,
            ),
          );
        }
        setRepositorySelectedPath((current) => {
          const retained =
            current && status.changes.some((change) => change.path === current)
              ? current
              : null;
          repositorySelectedPathRef.current = retained;
          return retained;
        });
        setRepositoryDiff((current) => {
          const retained =
            current &&
            repositoryDiffOwnerRef.current?.targetKey === target.key &&
            status.changes.some((change) => change.path === current.path)
              ? current
              : null;
          if (!retained) repositoryDiffOwnerRef.current = null;
          return retained;
        });
        return status;
      } catch (error) {
        if (isCurrent()) {
          repositoryStatusOwnerRef.current = null;
          repositoryDiffOwnerRef.current = null;
          setRepositoryStatus(null);
          setRepositoryDiff(null);
          setRepositoryError(errorMessage(error));
        }
        throw error;
      } finally {
        if (isCurrent()) setRepositoryStatusLoading(false);
      }
    },
    [],
  );

  const loadRepositoryDiff = useCallback(
    async (target: RepositoryTarget, path: string) => {
      const generation = ++repositoryDiffRequestRef.current;
      const isCurrent = () =>
        repositoryTargetRef.current?.key === target.key &&
        repositoryDiffRequestRef.current === generation &&
        repositorySelectedPathRef.current === path;
      if (repositoryTargetRef.current?.key !== target.key) return;
      repositorySelectedPathRef.current = path;
      setRepositorySelectedPath(path);
      setRepositoryDiff(null);
      repositoryDiffOwnerRef.current = null;
      setRepositoryDiffLoading(true);
      setRepositoryError(null);
      try {
        const diff = await backend.getRepositoryDiff(
          target.projectId,
          target.environmentId,
          path,
        );
        if (!isCurrent()) return;
        repositoryDiffOwnerRef.current = {
          targetKey: target.key,
          generation,
          path,
        };
        setRepositoryDiff(diff);
      } catch (error) {
        if (isCurrent()) {
          repositoryDiffOwnerRef.current = null;
          setRepositoryDiff(null);
          setRepositoryError(errorMessage(error));
        }
      } finally {
        if (isCurrent()) setRepositoryDiffLoading(false);
      }
    },
    [],
  );

  useEffect(() => {
    if (!activeRepositoryTarget) return;
    void reloadRepositoryStatus(activeRepositoryTarget).catch(() => undefined);
  }, [activeRepositoryTarget, reloadRepositoryStatus]);

  useEffect(() => {
    const firstPath = repositoryStatus?.changes[0]?.path;
    if (
      inspectorMode !== "repository" ||
      !activeRepositoryTarget ||
      !firstPath ||
      repositorySelectedPath
    ) {
      return;
    }
    void loadRepositoryDiff(activeRepositoryTarget, firstPath);
  }, [
    inspectorMode,
    loadRepositoryDiff,
    repositorySelectedPath,
    repositoryStatus,
    activeRepositoryTarget,
  ]);

  useEffect(() => {
    skillLibraryRequestRef.current += 1;
    projectSetupRefreshRequestRef.current += 1;
    if (!selectedProjectId) {
      skillInventoryRequestRef.current += 1;
      setDeliveryWorkflows([]);
      setWorkflowTemplates([]);
      setCollaborationRuns([]);
      setDiscussionSummaries([]);
      setDiscussionCatalogStatus("ready");
      setDiscussionCatalogError(null);
      setProjectMemoryStatus(null);
      setFocusedDiscussionId(null);
      setWorkflowDialogOpen(false);
      setWorkflowError(null);
      return;
    }
    let disposed = false;
    setCollaborationRuns([]);
    setDiscussionSummaries([]);
    void reloadDiscussionSummaries(selectedProjectId);
    void Promise.all([
      backend.listDeliveryWorkflows(selectedProjectId),
      backend.listWorkflowTemplates(selectedProjectId),
      backend.getProjectMemoryStatus(selectedProjectId),
    ])
      .then(([workflows, templates, memoryStatus]) => {
        if (!disposed) {
          setDeliveryWorkflows(workflows);
          setWorkflowTemplates(templates);
          setProjectMemoryStatus(memoryStatus);
        }
      })
      .catch((error) => {
        if (!disposed) setAppError(errorMessage(error));
      });
    return () => {
      disposed = true;
    };
  }, [reloadDiscussionSummaries, selectedProjectId]);

  useEffect(() => {
    let disposed = false;
    const changed = () => {
      autoContinueFailedSessionsRef.current.clear();
      if (selectedProjectId)
        void backend
          .listDeliveryWorkflows(selectedProjectId)
          .then((value) => {
            if (!disposed) setDeliveryWorkflows(value);
          })
          .catch((error) => {
            if (!disposed) setAppError(errorMessage(error));
          });
    };
    window.addEventListener("forge-quality-changed", changed);
    return () => {
      disposed = true;
      window.removeEventListener("forge-quality-changed", changed);
    };
  }, [selectedProjectId]);

  useEffect(() => {
    if (!workspaceModeReady || workspaceMode !== "advanced") return;
    const workflow = deliveryWorkflows.find(
      (candidate) => candidate.state === "active",
    );
    const step = workflow?.steps.find(
      (candidate) =>
        candidate.state === "awaiting_checkpoint" &&
        candidate.autoContinue &&
        candidate.sessionId,
    );
    const sessionId = step?.sessionId;
    if (
      !workflow ||
      !step ||
      !sessionId ||
      autoContinuingWorkflowSessionsRef.current.has(sessionId) ||
      autoContinueFailedSessionsRef.current.has(sessionId)
    ) {
      return;
    }

    autoContinuingWorkflowSessionsRef.current.add(sessionId);
    void (async () => {
      try {
        setWorkflowBusy(true);
        setWorkflowError(null);
        const continued = await backend.autoContinueWorkflowSession(sessionId);
        if (!continued || workspaceModeRef.current !== "advanced") return;
        setDeliveryWorkflows((current) => [
          continued,
          ...current.filter((candidate) => candidate.id !== continued.id),
        ]);
        const nextStep = continued.steps.find(
          (candidate) =>
            candidate.position === step.position + 1 &&
            candidate.state === "ready",
        );
        if (nextStep) {
          await startWorkflowStepWithCleanupRef.current(
            nextStep,
            continued.projectId,
            continued,
          );
        }
      } catch (error) {
        autoContinueFailedSessionsRef.current.add(sessionId);
        const message = `Auto-continue stopped: ${errorMessage(error)} You can review and approve this handoff manually.`;
        setWorkflowError(message);
        setAppError(message);
      } finally {
        autoContinuingWorkflowSessionsRef.current.delete(sessionId);
        setWorkflowBusy(false);
      }
    })();
  }, [deliveryWorkflows, workspaceMode, workspaceModeReady]);

  useEffect(() => {
    if (!selectedProjectId) {
      setScheduledWorkflows([]);
      setSchedulerDialogOpen(false);
      setSchedulerError(null);
      return;
    }
    let disposed = false;
    void backend
      .listScheduledWorkflows(selectedProjectId)
      .then((schedules) => {
        if (!disposed) setScheduledWorkflows(schedules);
      })
      .catch((error) => {
        if (!disposed) setAppError(errorMessage(error));
      });
    return () => {
      disposed = true;
    };
  }, [selectedProjectId]);

  const showSessionHistory = useCallback(async (session: AgentSession) => {
    const requestId = sessionHistoryRequestRef.current + 1;
    sessionHistoryRequestRef.current = requestId;
    const submissionsAtStart =
      taskSubmissionsBySessionRef.current.get(session.id) ?? 0;
    setSubmittedSkills([]);
    setSubmittedWebResearchEnabled(false);
    setWebResearchEnabled(false);
    setRunPlanPreview(null);
    setSelectedSessionId(session.id);
    selectedSessionIdRef.current = session.id;
    setCompactionPending(false);
    setHistoryBusy(true);
    // The live run's cached view is fed by provider events and is at least as
    // new as any snapshot read below. Show it immediately with its own run id,
    // so an approval on screen is never sent with the previous session's run.
    const startLiveRunId = liveRunBySessionRef.current.get(session.id) ?? null;
    const cachedLiveView = startLiveRunId
      ? (runViewsByRunRef.current.get(startLiveRunId) ??
        headlessRunViewsRef.current.get(startLiveRunId))
      : undefined;
    const provisionalRunId = cachedLiveView ? startLiveRunId : null;
    activeRunIdRef.current = provisionalRunId;
    setActiveRunId(provisionalRunId);
    // Live-run events that arrive during the read. The buffer is tagged with
    // this request so an overlapping load never removes another's buffer.
    const buffer: HistoryLoadEventBuffer = { requestId, batches: [] };
    historyLoadEventsRef.current.set(session.id, buffer);
    dispatchRunView({
      type: "replace",
      state:
        cachedLiveView ??
        runViewsBySessionRef.current.get(session.id) ??
        initialRunViewState,
    });
    const isCurrent = () =>
      sessionHistoryRequestRef.current === requestId &&
      selectedSessionIdRef.current === session.id;
    // A task submitted during the read owns the active run and its view.
    const overtakenBySubmission = () =>
      (taskSubmissionsBySessionRef.current.get(session.id) ?? 0) !==
      submissionsAtStart;
    try {
      const [page, compressions] = await Promise.all([
        backend.getSessionHistoryPage(session.id),
        backend.listSessionCompressions(session.id),
      ]);
      if (!isCurrent()) return;
      setLatestCompression(compressions[0] ?? null);
      // Merge by persisted sequence. A complete cached view keeps what it
      // showed and takes only the snapshot's newer events; otherwise the
      // snapshot is used. Then the events that arrived during the read and
      // are newer than that view are applied once, in sequence order. A
      // headless view is incomplete and is replaced. The merged view is
      // cached as complete, so later events build on it and any event at or
      // below its sequence is ignored.
      //
      // The page itself says which run is live, so a run started elsewhere is
      // routed as live even before the runtime capacity read reports it.
      const pageLiveRun = [...page.runs]
        .reverse()
        .find((history) => history.run.state === "running");
      if (
        pageLiveRun &&
        !overtakenBySubmission() &&
        !pendingSubmissionBySessionRef.current.has(session.id) &&
        !endedRunIdsRef.current.has(pageLiveRun.run.id)
      ) {
        liveRunBySessionRef.current.set(session.id, pageLiveRun.run.id);
      }
      const turns = page.runs.map((history) => {
        const cached = runViewsByRunRef.current.get(history.run.id);
        const turn = transcriptTurnFromHistory(session, history, cached);
        return {
          ...turn,
          view: applyLiveBatches(
            turn.view,
            turn.runId,
            buffer.batches,
            cached !== undefined,
          ),
        };
      });
      // From here on, live events of these runs are applied to these cached
      // views, which the final dispatch reads, so none is lost at any await.
      for (const turn of turns) {
        runViewsByRunRef.current.set(turn.runId, turn.view);
        headlessRunViewsRef.current.delete(turn.runId);
        runSessionRef.current.set(turn.runId, session.id);
      }
      pruneRunViews(
        runViewCachesRef.current,
        activeRunIdRef.current,
        turns[turns.length - 1]?.runId,
      );
      setHistoryHasMore(page.hasMore);
      if (overtakenBySubmission()) {
        // Merge the history in, but keep the submitted turn and leave the
        // active run, its view and receipts to the submission.
        const submittedRunId = liveRunBySessionRef.current.get(session.id);
        const loaded = new Set(turns.map((turn) => turn.runId));
        setTranscriptTurns((current) => [
          ...turns,
          ...current.filter(
            (turn) => turn.runId === submittedRunId && !loaded.has(turn.runId),
          ),
        ]);
        return;
      }
      setTranscriptTurns(turns);
      const latestTurn = turns[turns.length - 1];
      const receipts = await backend.getEfficiencyReceipts(
        session.projectId,
        session.id,
        latestTurn?.runId ?? null,
      );
      if (!isCurrent() || overtakenBySubmission()) return;
      setEfficiencyReceipts(receipts);
      if (!latestTurn) {
        activeRunIdRef.current = null;
        setActiveRunId(null);
        setSubmittedWebResearchEnabled(false);
        setActiveContextAudit(null);
        runViewsBySessionRef.current.set(session.id, initialRunViewState);
        dispatchRunView({ type: "replace", state: initialRunViewState });
        return;
      }
      // Events may have arrived for the run during the receipts read; the
      // subscriber applied them to its cached view.
      const latestView =
        runViewsByRunRef.current.get(latestTurn.runId) ?? latestTurn.view;
      activeRunIdRef.current = latestTurn.runId;
      setActiveRunId(latestTurn.runId);
      setSubmittedSkills(latestTurn.submittedSkills);
      setSubmittedWebResearchEnabled(latestTurn.webResearchEnabled);
      setActiveContextAudit(latestTurn.contextAudit);
      runViewsBySessionRef.current.set(session.id, latestView);
      dispatchRunView({ type: "replace", state: latestView });
    } finally {
      if (historyLoadEventsRef.current.get(session.id) === buffer) {
        historyLoadEventsRef.current.delete(session.id);
      }
      // Only the newest request may re-enable what history loading blocks.
      if (sessionHistoryRequestRef.current === requestId) setHistoryBusy(false);
    }
  }, []);

  useEffect(() => {
    reloadSessionHistoryRef.current = (sessionId) => {
      const session = sessions.find((candidate) => candidate.id === sessionId);
      if (!session) return;
      void showSessionHistory(session).catch((error) =>
        setAppError(errorMessage(error)),
      );
    };
  }, [sessions, showSessionHistory]);

  useEffect(() => {
    if (!activeRunId) return;
    setTranscriptTurns((current) =>
      current.map((turn) =>
        turn.runId === activeRunId
          ? {
              ...turn,
              submittedSkills,
              webResearchEnabled: submittedWebResearchEnabled,
              view: runView,
            }
          : turn,
      ),
    );
  }, [activeRunId, runView, submittedSkills, submittedWebResearchEnabled]);

  async function handleLoadEarlierTurns() {
    if (!selectedSession || !historyHasMore || historyBusy) return;
    const beforeRunId = transcriptTurns[0]?.runId;
    if (!beforeRunId) return;
    try {
      setHistoryBusy(true);
      const page = await backend.getSessionHistoryPage(
        selectedSession.id,
        beforeRunId,
      );
      const earlier = page.runs.map((history) =>
        transcriptTurnFromHistory(
          selectedSession,
          history,
          runViewsByRunRef.current.get(history.run.id),
        ),
      );
      for (const turn of earlier) {
        runViewsByRunRef.current.set(turn.runId, turn.view);
        runSessionRef.current.set(turn.runId, selectedSession.id);
      }
      pruneRunViews(runViewCachesRef.current, activeRunIdRef.current);
      setTranscriptTurns((current) => [...earlier, ...current]);
      setHistoryHasMore(page.hasMore);
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setHistoryBusy(false);
    }
  }

  useEffect(() => {
    const requestId = ++agentCatalogRequestRef.current;
    if (!selectedProjectId) {
      setAgentProfiles([]);
      setAgentLibrary([]);
      setProfilesProjectId(null);
      setSelectedProfileId(null);
      setSelectedManagedProfileId(null);
      setProfileManagerOpen(false);
      setProfileError(null);
      setProfileCatalogError(null);
      return;
    }
    let disposed = false;
    setAgentProfiles([]);
    setAgentLibrary([]);
    setProfilesProjectId(null);
    setSelectedProfileId(null);
    setSelectedManagedProfileId(null);
    setProfileError(null);
    setProfileCatalogError(null);
    void Promise.allSettled([
      backend.listAgentProfiles(selectedProjectId),
      backend.listAgentLibrary(selectedProjectId),
    ]).then(([profilesResult, libraryResult]) => {
      if (disposed || requestId !== agentCatalogRequestRef.current) return;
      const profiles =
        profilesResult.status === "fulfilled" ? profilesResult.value : [];
      const library =
        libraryResult.status === "fulfilled" ? libraryResult.value : [];
      setAgentProfiles(profiles);
      setAgentLibrary(library);
      if (profilesResult.status === "fulfilled") {
        setProfilesProjectId(selectedProjectId);
        setSelectedProfileId(resolveLaunchProfileId(profiles, null, "default"));
        setProfileCatalogError(null);
      } else {
        setProfilesProjectId(null);
        setSelectedProfileId(null);
        setProfileCatalogError(
          `CNERD could not load this project's agents. ${errorMessage(profilesResult.reason)}`,
        );
      }
      setSelectedManagedProfileId(
        library.find((entry) => entry.profile.state === "active")?.profile.id ??
          library[0]?.profile.id ??
          profiles.find(
            (profile) => profile.kind !== "standard-chat" && profile.isDefault,
          )?.id ??
          profiles.find((profile) => profile.kind !== "standard-chat")?.id ??
          null,
      );
      const failures =
        libraryResult.status === "rejected"
          ? [errorMessage(libraryResult.reason)]
          : [];
      setProfileError(
        failures.length > 0
          ? `The CNERD Library could not be loaded. ${failures.join(" ")}`
          : null,
      );
    });
    return () => {
      disposed = true;
    };
  }, [selectedProjectId]);

  useEffect(() => {
    if (
      !selectedProjectId ||
      profilesProjectId !== selectedProjectId ||
      !selectedProfileId
    ) {
      setContextPreview(null);
      setContextError(null);
      setIndexedProjectId(null);
      setProjectDecisions([]);
      setDecisionManagerOpen(false);
      setContextBusy(false);
      return;
    }
    let disposed = false;
    setContextBusy(true);
    void Promise.all([
      backend.refreshContextIndex(
        selectedProjectId,
        "",
        selectedProfileId,
        repositoryEnvironment?.id ?? null,
      ),
      backend.listProjectDecisions(selectedProjectId),
    ])
      .then(([selection, decisions]) => {
        if (!disposed) {
          setContextPreview(selection);
          setProjectDecisions(decisions);
          setContextError(null);
          setIndexedProjectId(selectedProjectId);
        }
      })
      .catch((error) => {
        if (!disposed) setContextError(errorMessage(error));
      })
      .finally(() => {
        if (!disposed) setContextBusy(false);
      });
    return () => {
      disposed = true;
    };
  }, [
    profilesProjectId,
    repositoryEnvironment?.id,
    selectedProfileId,
    selectedProjectId,
  ]);

  useEffect(() => {
    if (!selectedProjectId) {
      setProjectSetup(null);
      setCreatorPrompts(null);
      setProjectSetupOpen(false);
      setProjectSetupBusy(false);
      setProjectSetupError(null);
      setSkillLibrary(null);
      setSkillInventory(null);
      setSkillInventoryBusy(false);
      setSkillInventoryError(null);
      setBundledSkills([]);
      setGithubSources([]);
      setGithubSourceBusy(false);
      setGithubSourceError(null);
      setSkillLibraryBusy(false);
      setSkillLibraryError(null);
      return;
    }
    let disposed = false;
    const skillInventoryRequest = ++skillInventoryRequestRef.current;
    setProjectSetup(null);
    setCreatorPrompts(null);
    setProjectSetupBusy(true);
    setProjectSetupError(null);
    setSkillLibrary(null);
    setSkillLibraryBusy(false);
    setSkillLibraryError(null);
    setSkillInventory(null);
    setSkillInventoryBusy(true);
    setSkillInventoryError(null);
    void Promise.all([
      backend.inspectProjectSetup(selectedProjectId),
      backend.getCreatorPrompts(selectedProjectId),
      backend.listBundledSkills(selectedProjectId),
      backend.listGitHubSources(selectedProjectId),
    ])
      .then(([inventory, prompts, defaults, sources]) => {
        if (!disposed) {
          setProjectSetup(inventory);
          setCreatorPrompts(prompts);
          setBundledSkills(defaults);
          setGithubSources(sources);
        }
      })
      .catch((error) => {
        if (!disposed) setProjectSetupError(errorMessage(error));
      })
      .finally(() => {
        if (!disposed) setProjectSetupBusy(false);
      });
    if (typeof backend.listSkillInventory === "function") {
      void backend
        .listSkillInventory(selectedProjectId)
        .then((inventory) => {
          if (
            !disposed &&
            selectedProjectIdRef.current === selectedProjectId &&
            skillInventoryRequestRef.current === skillInventoryRequest
          ) {
            setSkillInventory(inventory);
          }
        })
        .catch((error) => {
          if (
            !disposed &&
            selectedProjectIdRef.current === selectedProjectId &&
            skillInventoryRequestRef.current === skillInventoryRequest
          ) {
            setSkillInventoryError(errorMessage(error));
          }
        })
        .finally(() => {
          if (
            !disposed &&
            selectedProjectIdRef.current === selectedProjectId &&
            skillInventoryRequestRef.current === skillInventoryRequest
          ) {
            setSkillInventoryBusy(false);
          }
        });
    } else {
      setSkillInventoryBusy(false);
    }
    return () => {
      disposed = true;
    };
  }, [selectedProjectId]);

  useEffect(() => {
    if (
      !selectedProjectId ||
      !selectedProfileId ||
      profilesProjectId !== selectedProjectId ||
      indexedProjectId !== selectedProjectId
    ) {
      return;
    }
    if (!composerValue.trim() && composerAttachments.length === 0) {
      setContextBusy(false);
      setRunPlanPreview(null);
      return;
    }
    let disposed = false;
    setContextBusy(true);
    const timeout = window.setTimeout(() => {
      const preview = liveSessionId
        ? backend.previewRunPlan(
            liveSessionId,
            composerValue.trim(),
            composerAttachments.map((attachment) => attachment.path),
            routingOverride,
            checkSkills,
            excludedSkillNames,
          )
        : backend
            .previewContext(
              selectedProjectId,
              composerValue.trim(),
              selectedProfileId,
              repositoryEnvironment?.id ?? null,
            )
            .then((contextSelection) => ({
              contextSelection,
              routingDecision: null,
              routingOptions: [],
            }));
      void preview
        .then((plan) => {
          if (!disposed) {
            setContextPreview(plan.contextSelection);
            setRunPlanPreview(
              plan.routingDecision ? (plan as RunPlanPreview) : null,
            );
            setContextError(null);
          }
        })
        .catch((error) => {
          if (!disposed) setContextError(errorMessage(error));
        })
        .finally(() => {
          if (!disposed) setContextBusy(false);
        });
    }, 350);
    return () => {
      disposed = true;
      window.clearTimeout(timeout);
    };
  }, [
    composerValue,
    composerAttachments,
    indexedProjectId,
    liveSessionId,
    profilesProjectId,
    routingOverride,
    checkSkills,
    excludedSkillNames,
    repositoryEnvironment?.id,
    selectedProfileId,
    selectedProjectId,
  ]);

  const loadProjectSessions = useCallback(
    async (projectId: string, openLatest: boolean) => {
      const projectSessions = await backend.listSessions(projectId);
      setSidebarSessionsByProject((current) => ({
        ...current,
        [projectId]: projectSessions,
      }));
      // The user may have switched projects during the read.
      if (selectedProjectIdRef.current !== projectId) return projectSessions;
      setSessions(projectSessions);
      const latestVisibleSession = projectSessions.find(
        (session) => !session.archivedAt,
      );
      if (openLatest && latestVisibleSession) {
        await showSessionHistory(latestVisibleSession);
      } else if (openLatest) {
        setSelectedSessionId(null);
        selectedSessionIdRef.current = null;
        setActiveRunId(null);
        setTranscriptTurns([]);
        setHistoryHasMore(false);
        setLatestCompression(null);
        setCompactionPending(false);
        dispatchRunView({ type: "reset" });
      }
      return projectSessions;
    },
    [showSessionHistory],
  );

  const loadAskCodexHistory = useCallback(async () => {
    setAskCodexHistoryBusy(true);
    setAskCodexHistoryError(null);
    try {
      setAskCodexHistory(await backend.listAskCodexHistory());
    } catch (error) {
      setAskCodexHistoryError(errorMessage(error));
    } finally {
      setAskCodexHistoryBusy(false);
    }
  }, []);

  const loadDetachedProjects = useCallback(async () => {
    setDetachedProjectsLoading(true);
    setProjectStorageError(null);
    try {
      setDetachedProjects(await backend.listDetachedProjects());
    } catch (error) {
      setProjectStorageError(errorMessage(error));
    } finally {
      setDetachedProjectsLoading(false);
    }
  }, []);

  const loadLocalControlSettings = useCallback(
    async (projectId: string | null) => {
      setLocalControlError(null);
      try {
        const [permission, cli, environments] = await Promise.all([
          backend.getMachinePermissionState(),
          backend.getCliInstallStatus(),
          projectId
            ? backend.listProjectEnvironments(projectId)
            : Promise.resolve([]),
        ]);
        setMachinePermissionState(permission);
        setCliInstallStatus(cli);
        setProjectEnvironments(environments);
      } catch (error) {
        setLocalControlError(errorMessage(error));
      }
    },
    [],
  );

  const loadAskCodexHistoryEntry = useCallback(
    (historyId: string) => backend.getAskCodexHistory(historyId),
    [],
  );

  const loadModelCatalog = useCallback(
    async (providerId: string, connectionId: string) => {
      const key = `${providerId}:${connectionId}`;
      setModelCatalogLoading((current) => ({ ...current, [key]: true }));
      setModelCatalogErrors((current) => ({ ...current, [key]: null }));
      try {
        const models = await backend.listProviderModels(
          providerId,
          connectionId,
        );
        setModelsByProvider((current) => ({ ...current, [key]: models }));
      } catch (error) {
        setModelsByProvider((current) => ({ ...current, [key]: [] }));
        setModelCatalogErrors((current) => ({
          ...current,
          [key]: errorMessage(error),
        }));
      } finally {
        setModelCatalogLoading((current) => ({ ...current, [key]: false }));
      }
    },
    [],
  );

  useEffect(() => {
    if (projectSetupOpen) void loadAskCodexHistory();
  }, [loadAskCodexHistory, projectSetupOpen]);

  useEffect(() => {
    void backend
      .getMachinePermissionState()
      .then(setMachinePermissionState)
      .catch((error) => setLocalControlError(errorMessage(error)));
  }, []);

  useEffect(() => {
    if (settingsOpen) void loadDetachedProjects();
  }, [loadDetachedProjects, settingsOpen]);

  useEffect(() => {
    function handleCommandShortcut(event: KeyboardEvent) {
      if (!(event.metaKey || event.ctrlKey)) return;
      const key = event.key.toLowerCase();
      const forcePalette = key === "p" && event.shiftKey;
      const regularPalette = key === "k" && !event.shiftKey;
      if (!forcePalette && !regularPalette) return;
      if (
        regularPalette &&
        event.target instanceof Element &&
        event.target.closest(".terminal-panel")
      ) {
        return;
      }
      event.preventDefault();
      setCommandPaletteOpen(true);
    }
    window.addEventListener("keydown", handleCommandShortcut);
    return () => window.removeEventListener("keydown", handleCommandShortcut);
  }, []);

  useEffect(() => {
    if (settingsOpen) void loadLocalControlSettings(selectedProjectId);
  }, [loadLocalControlSettings, selectedProjectId, settingsOpen]);

  useEffect(() => {
    if (!selectedProjectId) {
      setProjectEnvironments([]);
      return;
    }
    let disposed = false;
    void backend
      .listProjectEnvironments(selectedProjectId)
      .then((environments) => {
        if (!disposed) setProjectEnvironments(environments);
      })
      .catch((error) => {
        if (!disposed) setLocalControlError(errorMessage(error));
      });
    return () => {
      disposed = true;
    };
  }, [selectedProjectId]);

  useEffect(() => {
    if (!settingsOpen) return;
    let disposed = false;
    // Codex discovery must not wait for another provider's login or keychain check.
    void loadModelCatalog("codex", "codex-cli");
    void backend
      .listProviderConnections()
      .then((connections) => {
        if (!disposed) {
          setProviderConnections(connections);
          setProviderConnectionsLoaded(true);
          for (const connection of connections) {
            if (connection.providerId !== "codex") {
              void loadModelCatalog(connection.providerId, connection.id);
            }
          }
        }
      })
      .catch((error) => {
        if (!disposed) setProviderError(errorMessage(error));
      });
    return () => {
      disposed = true;
    };
  }, [loadModelCatalog, settingsOpen]);

  useEffect(() => {
    let disposed = false;
    let modeReady = false;
    void Promise.all([backend.bootstrap(), backend.getWorkspaceMode()])
      .then(async ([initial, mode]) => {
        if (!isWorkspaceMode(mode))
          throw new Error(
            "Forge returned an invalid workspace mode. Reopen the app before continuing.",
          );
        if (disposed) return;
        modeReady = true;
        setBootError(null);
        workspaceModeRef.current = mode;
        setWorkspaceMode(mode);
        setWorkspaceModeReady(true);
        setProjects(initial.projects);
        setSkillLibraryRoots((current) => [
          ...new Set([...current, ...(initial.skillLibraryRoots ?? [])]),
        ]);
        const selected =
          initial.selectedProjectId ?? initial.projects[0]?.id ?? null;
        setSelectedProjectId(selected);
        selectedProjectIdRef.current = selected;
        if (selected) await loadProjectSessions(selected, mode === "advanced");
        const diagnostics = await backend.serviceHealth?.();
        if (!disposed && diagnostics?.length)
          setAppError(diagnostics.join("; "));
      })
      .catch((error) => {
        if (disposed) return;
        if (modeReady) setAppError(errorMessage(error));
        else setBootError(errorMessage(error));
      })
      .finally(() => {
        if (!disposed) setBooting(false);
      });
    return () => {
      disposed = true;
    };
  }, [bootAttempt, loadProjectSessions]);

  function retryBootstrap() {
    // Keep the failure screen (with Retry disabled) until a retry succeeds.
    setBooting(true);
    setBootAttempt((attempt) => attempt + 1);
  }

  useEffect(() => {
    let disposed = false;
    void backend
      .listRuntimeProviders()
      .then((providers) => {
        if (!disposed) setRuntimeProviders(providers);
      })
      .catch((error) => {
        if (disposed) return;
        setProviderError(errorMessage(error));
        setAppError(errorMessage(error));
      });
    void loadModelCatalog("codex", "codex-cli");
    void backend
      .listProviderConnections()
      .then((connections) => {
        if (disposed) return;
        setProviderConnections(connections);
        setProviderConnectionsLoaded(true);
        for (const connection of connections) {
          if (connection.providerId !== "codex") {
            void loadModelCatalog(connection.providerId, connection.id);
          }
        }
      })
      .catch((error) => {
        if (disposed) return;
        // A failed read says nothing about which providers are set up.
        setProviderError(errorMessage(error));
        setAppError(errorMessage(error));
      });
    void refreshRuntimeCapacity().catch((error) => {
      if (!disposed) setAppError(errorMessage(error));
    });
    return () => {
      disposed = true;
    };
    // bootAttempt: Retry on the startup failure screen reruns provider
    // discovery as well as the project bootstrap.
  }, [bootAttempt, loadModelCatalog, refreshRuntimeCapacity]);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: (() => void) | undefined;
    const capacityRefresh = createCoalescedRefresh(async () => {
      await refreshRuntimeCapacity();
    });
    void codexProvider
      .subscribe(({ sessionId, projectId, events, ...routed }) => {
        const runId = routed.runId ?? null;
        const sequence = routed.sequence ?? null;
        // Route by the envelope's run id. Before dispatch acknowledges a
        // submission's run id, its run's events go to the submission's view;
        // a late event of an earlier run goes to that run's view. Only an
        // envelope without a run id falls back to the session's live run.
        const pendingSubmission =
          pendingSubmissionBySessionRef.current.get(sessionId);
        const route = routeLiveEvent(
          runId,
          pendingSubmission,
          liveRunBySessionRef.current.get(sessionId) ?? null,
        );
        const pendingTarget =
          route.kind === "pending" ? pendingSubmission : undefined;
        const targetRunId =
          route.kind === "run"
            ? route.runId
            : route.kind === "pending"
              ? route.learnedRunId
              : null;
        if (pendingTarget && route.kind === "pending") {
          pendingTarget.runId = route.learnedRunId;
        }
        const completeView =
          route.kind === "run"
            ? runViewsByRunRef.current.get(route.runId)
            : undefined;
        const headlessView =
          route.kind === "run"
            ? headlessRunViewsRef.current.get(route.runId)
            : undefined;
        // A run with no view yet starts from an empty one, never from another
        // run's view.
        const previous = pendingTarget
          ? pendingTarget.view
          : route.kind === "run"
            ? (completeView ?? headlessView ?? initialRunViewState)
            : (runViewsBySessionRef.current.get(sessionId) ??
              initialRunViewState);
        // An event at or below the view's sequence is already in it.
        const next = runViewReducer(previous, {
          type: "events",
          events,
          runId,
          sequence,
        });
        const started = events.find(
          (event) =>
            event.type === "run.started" &&
            event.turnId &&
            (!event.threadId || event.threadId === previous.rootThreadId),
        );
        const finished = events.some(
          (event) =>
            (event.type === "run.completed" || event.type === "run.failed") &&
            // The backend forwards a completion only for the root thread, so
            // a view that has not learned its root thread yet may trust it.
            // A failure can carry a sub-agent's thread and must match.
            (!event.threadId ||
              (event.type === "run.completed" && !previous.rootThreadId) ||
              event.threadId === previous.rootThreadId),
        );
        historyLoadEventsRef.current.get(sessionId)?.batches.push({
          runId: targetRunId,
          sequence,
          events,
          // A pending view becomes the complete view of its run.
          appliedToRunId: pendingTarget || completeView ? targetRunId : null,
        });
        // Whether a run started elsewhere just became the session's live run.
        let becameLive = false;
        if (pendingTarget) {
          pendingTarget.view = next;
          if (finished) pendingTarget.finished = true;
          runViewsBySessionRef.current.set(sessionId, next);
        } else if (route.kind === "run") {
          const runIdToStore = route.runId;
          // A view started here lacks the prompt, root thread and earlier
          // output, so it never enters the complete cache.
          (completeView ? runViewsByRunRef : headlessRunViewsRef).current.set(
            runIdToStore,
            next,
          );
          runSessionRef.current.set(runIdToStore, sessionId);
          const sessionLiveRunId = liveRunBySessionRef.current.get(sessionId);
          // The first event of a run started elsewhere (CLI, scheduler,
          // workflow) makes it the session's live run; a session runs one
          // task at a time. A run that has ended never becomes live again.
          if (
            !pendingSubmission &&
            sessionLiveRunId !== runIdToStore &&
            !endedRunIdsRef.current.has(runIdToStore) &&
            !isTerminalRunState(previous.runState) &&
            !finished
          ) {
            liveRunBySessionRef.current.set(sessionId, runIdToStore);
            becameLive = true;
          }
          const isLiveRun =
            liveRunBySessionRef.current.get(sessionId) === runIdToStore;
          if (finished) {
            rememberEndedRun(endedRunIdsRef.current, runIdToStore);
            if (isLiveRun) liveRunBySessionRef.current.delete(sessionId);
          }
          if (isLiveRun) runViewsBySessionRef.current.set(sessionId, next);
          if (started || finished) {
            setTranscriptTurns((current) =>
              current.map((turn) =>
                turn.runId === runIdToStore
                  ? {
                      ...turn,
                      providerTurnId:
                        started?.type === "run.started" && started.turnId
                          ? started.turnId
                          : turn.providerTurnId,
                      endedAt: finished
                        ? new Date().toISOString()
                        : turn.endedAt,
                    }
                  : turn,
              ),
            );
          }
          if (finished)
            pruneRunViews(runViewCachesRef.current, activeRunIdRef.current);
        } else {
          runViewsBySessionRef.current.set(sessionId, next);
        }
        const isViewedSession = selectedSessionIdRef.current === sessionId;
        // While a submission is pending, its session shows its view.
        const isViewedRun =
          isViewedSession &&
          (route.kind === "pending" ||
            activeRunIdRef.current ===
              (route.kind === "run" ? route.runId : null));
        if (isViewedRun) {
          dispatchRunView({ type: "replace", state: next });
        } else if (becameLive && isViewedSession) {
          // A run started elsewhere in the open session: show it with its
          // history. Its events are cached meanwhile and merged by sequence.
          reloadSessionHistoryRef.current(sessionId);
        }

        setRuntimeCapacity((current) => ({
          ...current,
          liveSessions: current.liveSessions.map((runtime) => {
            if (runtime.sessionId !== sessionId) return runtime;
            let state = runtime.state;
            for (const event of events) {
              if (event.type === "approval.required") {
                state = "awaiting_approval";
              } else if (event.type === "compression.started") {
                state = "compacting";
              } else if (event.type === "run.started") {
                state = "working";
              } else if (
                event.type === "run.completed" ||
                event.type === "run.failed" ||
                event.type === "compression.completed" ||
                event.type === "compression.failed"
              ) {
                state = "ready";
              }
            }
            return {
              ...runtime,
              state,
              lastActivityAt: new Date().toISOString(),
            };
          }),
        }));

        for (const event of events) {
          if (event.type === "efficiency.updated" && isViewedRun) {
            setEfficiencyReceipts(event.receipts);
          } else if (event.type === "routing.updated" && isViewedRun) {
            setEfficiencyReceipts((current) =>
              current?.run
                ? {
                    ...current,
                    run: { ...current.run, routingDecision: event.decision },
                  }
                : current,
            );
          } else if (event.type === "compression.started" && isViewedSession) {
            setCompactionPending(false);
            setLatestCompression((current) =>
              current
                ? {
                    ...current,
                    state: "running",
                    providerItemRef: event.itemId,
                    startedAt: current.startedAt ?? new Date().toISOString(),
                    errorSummary: null,
                  }
                : current,
            );
          } else if (
            event.type === "compression.completed" &&
            isViewedSession
          ) {
            setCompactionPending(false);
            setLatestCompression((current) =>
              current
                ? {
                    ...current,
                    state: "completed",
                    providerItemRef: event.itemId,
                    startedAt: current.startedAt ?? new Date().toISOString(),
                    completedAt: new Date().toISOString(),
                    errorSummary: null,
                  }
                : current,
            );
          } else if (event.type === "compression.failed" && isViewedSession) {
            setCompactionPending(false);
            setAppError(event.message);
            setLatestCompression((current) =>
              current && current.id === event.compressionId
                ? {
                    ...current,
                    state: "failed",
                    completedAt: new Date().toISOString(),
                    errorSummary: event.message,
                  }
                : current,
            );
          }
          if (event.type === "run.completed" || event.type === "run.failed") {
            if (projectId === selectedProjectIdRef.current) {
              void reloadWorkflows(projectId).catch((error) =>
                setAppError(errorMessage(error)),
              );
              const target = repositoryTargetRef.current;
              if (target?.projectId === projectId) {
                void reloadRepositoryStatus(target).catch(() => undefined);
              }
            } else {
              void backend
                .getRepositoryStatus(projectId)
                .then((status) => {
                  setProjects((current) =>
                    current.map((project) =>
                      project.id === projectId
                        ? {
                            ...project,
                            branch: status.branch || project.branch,
                            isDirty: status.dirty,
                          }
                        : project,
                    ),
                  );
                })
                .catch(() => undefined);
            }
          }
        }
        capacityRefresh.request();
      })
      .then((stop) => {
        if (disposed) stop();
        else unsubscribe = stop;
      })
      .catch((error) => {
        if (!disposed) setAppError(errorMessage(error));
      });
    return () => {
      disposed = true;
      capacityRefresh.dispose();
      unsubscribe?.();
    };
  }, [reloadRepositoryStatus, reloadWorkflows, refreshRuntimeCapacity]);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: (() => void) | undefined;
    void listen<{ run?: CollaborationRun }>(
      "workflow://event",
      ({ payload }) => {
        const run = payload.run;
        if (!run) return;
        setCollaborationRuns((current) => {
          const exists = current.some((candidate) => candidate.id === run.id);
          return exists
            ? current.map((candidate) =>
                candidate.id === run.id ? run : candidate,
              )
            : [run, ...current];
        });
        setDiscussionSummaries((current) => {
          const summary = discussionSummaryFromRun(run);
          const exists = current.some(
            (candidate) => candidate.id === summary.id,
          );
          return exists
            ? current.map((candidate) =>
                candidate.id === summary.id ? summary : candidate,
              )
            : [summary, ...current];
        });
        if (run.projectId === selectedProjectIdRef.current) {
          void loadProjectSessions(run.projectId, false).catch(() => undefined);
        }
      },
    )
      .then((stop) => {
        if (disposed) stop();
        else unsubscribe = stop;
      })
      .catch((error) => {
        if (!disposed) setAppError(errorMessage(error));
      });
    return () => {
      disposed = true;
      unsubscribe?.();
    };
  }, [loadProjectSessions]);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: (() => void) | undefined;
    void listen<WorkspaceMode>("workspace-mode://changed", ({ payload }) => {
      if (!isWorkspaceMode(payload)) return;
      workspaceModeRef.current = payload;
      setWorkspaceMode(payload);
    })
      .then((stop) => {
        if (disposed) stop();
        else unsubscribe = stop;
      })
      .catch((error) => {
        if (!disposed) setAppError(errorMessage(error));
      });
    return () => {
      disposed = true;
      unsubscribe?.();
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: (() => void) | undefined;
    void listen("cnerd://open-settings-about", () => {
      whenGuardAllows(managerNavigationGuard.current?.(), () => {
        setSettingsInitialView("help-about");
        setCommandPaletteOpen(false);
        setDecisionManagerOpen(false);
        setProfileManagerOpen(false);
        setProjectSetupOpen(false);
        setWorkflowDialogOpen(false);
        setSchedulerDialogOpen(false);
        setAskCodexReplay(null);
        setSettingsOpen(true);
      });
    })
      .then((stop) => {
        if (disposed) stop();
        else unsubscribe = stop;
      })
      .catch((error) => {
        if (!disposed) setAppError(errorMessage(error));
      });
    return () => {
      disposed = true;
      unsubscribe?.();
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: (() => void) | undefined;
    void schedulerProvider
      .subscribe((serviceError) => {
        if (serviceError) setAppError(serviceError);
        void backend
          .serviceHealth?.()
          .then((diagnostics) => {
            if (!disposed && diagnostics.length)
              setAppError(diagnostics.join("; "));
          })
          .catch((error) => {
            if (!disposed) setAppError(errorMessage(error));
          });
        const projectId = selectedProjectIdRef.current;
        if (projectId) {
          void reloadSchedules(projectId).catch((error) =>
            setAppError(errorMessage(error)),
          );
        }
      })
      .then((stop) => {
        if (disposed) stop();
        else unsubscribe = stop;
      })
      .catch((error) => {
        if (!disposed) setAppError(errorMessage(error));
      });
    return () => {
      disposed = true;
      unsubscribe?.();
    };
  }, [reloadSchedules]);

  function markComposerDraftChanged() {
    const revision = composerRevisionRef.current + 1;
    composerRevisionRef.current = revision;
    setComposerRevision(revision);
    return revision;
  }

  function handleComposerChange(value: string) {
    setComposerValue(value);
    markComposerDraftChanged();
  }

  function handleCheckSkillsChange(checked: boolean) {
    setCheckSkills(checked);
    markComposerDraftChanged();
  }

  function handleWebResearchChange(checked: boolean) {
    setWebResearchEnabled(checked);
    markComposerDraftChanged();
  }

  function handleRoutingOverrideChange(tier: RoutingTier | null) {
    dispatchRoutingOverride({ type: "select", tier });
    markComposerDraftChanged();
  }

  function saveProjectDraft(projectId: string | null) {
    if (!projectId) return;
    storeProjectDraft(projectDraftsRef.current, projectId, {
      revision: composerRevisionRef.current,
      composerValue,
      attachments: composerAttachments,
      checkSkills,
      excludedSkillNames,
      routingOverride,
      webResearchEnabled,
    });
  }

  function restoreProjectDraft(projectId: string) {
    const draft = loadProjectDraft(projectDraftsRef.current, projectId);
    composerRevisionRef.current = draft.revision;
    setComposerRevision(draft.revision);
    setComposerValue(draft.composerValue);
    setComposerAttachments(draft.attachments);
    setCheckSkills(draft.checkSkills);
    setExcludedSkillNames(draft.excludedSkillNames);
    setWebResearchEnabled(draft.webResearchEnabled);
    dispatchRoutingOverride({ type: "reset", reason: "project" });
    if (draft.routingOverride) {
      dispatchRoutingOverride({ type: "select", tier: draft.routingOverride });
    }
  }

  function clearSubmittedProjectDraft(
    projectId: string,
    submittedRevision: number,
  ) {
    if (selectedProjectIdRef.current === projectId) {
      if (composerRevisionRef.current !== submittedRevision) return;
      const nextRevision = submittedRevision + 1;
      composerRevisionRef.current = nextRevision;
      setComposerRevision(nextRevision);
      setComposerValue("");
      setComposerAttachments([]);
      setExcludedSkillNames([]);
      setWebResearchEnabled(false);
      setRunPlanPreview(null);
      storeProjectDraft(projectDraftsRef.current, projectId, {
        revision: nextRevision,
        composerValue: "",
        attachments: [],
        checkSkills,
        excludedSkillNames: [],
        routingOverride,
        webResearchEnabled: false,
      });
      return;
    }
    const draft = loadProjectDraft(projectDraftsRef.current, projectId);
    if (draft.revision !== submittedRevision) return;
    storeProjectDraft(projectDraftsRef.current, projectId, {
      ...draft,
      revision: submittedRevision + 1,
      composerValue: "",
      attachments: [],
      excludedSkillNames: [],
      webResearchEnabled: false,
    });
  }

  async function handleAddProject() {
    if (!(await guardAllows(managerNavigationGuard.current?.()))) return;
    navigationRecordingPausedRef.current = true;
    try {
      setAppError(null);
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: "Choose a project folder",
      });
      if (typeof selected !== "string") return;
      const projectPath = await backend.resolveProjectDirectory(selected);
      const preview = await backend.inspectPortableProject(projectPath);
      setProjectAttachmentError(null);
      setPendingProjectAttachment({ path: projectPath, preview });
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      navigationRecordingPausedRef.current = false;
      refreshNavigation();
    }
  }

  async function handleConfirmProjectAttachment(
    restore: boolean,
    keepPortableMemory: boolean,
    skills: SkillSetupPreview,
  ) {
    if (!pendingProjectAttachment) return;
    try {
      setProjectAttachmentBusy(true);
      setProjectAttachmentError(null);
      setWorking(true);
      saveProjectDraft(selectedProjectId);
      await backend.applyPortableSkills(
        pendingProjectAttachment.path,
        skills.skills
          .filter((skill) => skill.selected)
          .map((skill) => skill.name),
        skills.fingerprint,
      );
      const project = restore
        ? await backend.restorePortableProject(pendingProjectAttachment.path)
        : await backend.createProject(pendingProjectAttachment.path);
      if (!restore && keepPortableMemory) {
        await backend.enableProjectMemory(project.id);
      }
      setProjects((current) => [
        project,
        ...current.filter((item) => item.id !== project.id),
      ]);
      setDeferredSetupProjects((current) => {
        const next = new Set(current);
        next.delete(project.id);
        return next;
      });
      setSelectedProjectId(project.id);
      selectedProjectIdRef.current = project.id;
      setRightPaneOpen(false);
      restoreProjectDraft(project.id);
      setContextPreview(null);
      setContextError(null);
      setIndexedProjectId(null);
      setProjectDecisions([]);
      setDecisionManagerOpen(false);
      setSettingsOpen(false);
      setProfileManagerOpen(false);
      setProjectSetupOpen(false);
      setWorkflowDialogOpen(false);
      setWorkflowError(null);
      setTeamRunDialogOpen(false);
      setLeadSpecialistsDialogOpen(false);
      setTeamRunError(null);
      setSchedulerDialogOpen(false);
      setSchedulerError(null);
      await loadProjectSessions(project.id, false);
      setSelectedSessionId(null);
      selectedSessionIdRef.current = null;
      setActiveRunId(null);
      setLatestCompression(null);
      setCompactionPending(false);
      setActiveContextAudit(null);
      dispatchRunView({ type: "reset" });
      setPendingProjectAttachment(null);
    } catch (error) {
      setProjectAttachmentError(errorMessage(error));
    } finally {
      setWorking(false);
      setProjectAttachmentBusy(false);
    }
  }

  async function reloadProjectRegistry() {
    const initial = await backend.bootstrap();
    setProjects(initial.projects);
    setSkillLibraryRoots((current) => [
      ...new Set([...current, ...(initial.skillLibraryRoots ?? [])]),
    ]);
    const nextProjectId =
      initial.selectedProjectId ?? initial.projects[0]?.id ?? null;
    setSelectedProjectId(nextProjectId);
    selectedProjectIdRef.current = nextProjectId;
    setSelectedSessionId(null);
    selectedSessionIdRef.current = null;
    setActiveRunId(null);
    setLatestCompression(null);
    setCompactionPending(false);
    setActiveContextAudit(null);
    setContextPreview(null);
    setRepositoryStatus(null);
    setRepositoryDiff(null);
    dispatchRunView({ type: "reset" });
    if (nextProjectId) {
      restoreProjectDraft(nextProjectId);
      await loadProjectSessions(nextProjectId, false);
    } else {
      setSessions([]);
    }
    await loadDetachedProjects();
    refreshNavigation();
  }

  async function handleOpenProjectRemoval(project: Project) {
    setProjectRemovalProject(project);
    setProjectRemovalSummary(null);
    setProjectRemovalLoading(true);
    setProjectStorageError(null);
    setProjectStorageNotice(null);
    try {
      setProjectRemovalSummary(
        await backend.getProjectStorageSummary(project.id),
      );
    } catch (error) {
      setProjectStorageError(errorMessage(error));
    } finally {
      setProjectRemovalLoading(false);
    }
  }

  function handleReviewDetachedProject(summary: ProjectStorageSummary) {
    setProjectRemovalProject(summary.project);
    setProjectRemovalSummary(summary);
    setProjectRemovalLoading(false);
    setProjectStorageError(null);
    setProjectStorageNotice(null);
  }

  function closeProjectRemoval() {
    if (projectStorageActionId) return;
    setProjectRemovalProject(null);
    setProjectRemovalSummary(null);
    setProjectRemovalLoading(false);
    setProjectStorageError(null);
  }

  async function handleDetachProject() {
    const summary = projectRemovalSummary;
    if (!summary) return;
    try {
      setProjectStorageActionId(summary.project.id);
      setProjectStorageError(null);
      await backend.detachProject(summary.project.id);
      await reloadProjectRegistry();
      setProjectRemovalProject(null);
      setProjectRemovalSummary(null);
      setProjectStorageNotice(
        `${summary.project.name} is detached. Its retained history is visible in Settings.`,
      );
    } catch (error) {
      setProjectStorageError(errorMessage(error));
    } finally {
      setProjectStorageActionId(null);
    }
  }

  async function chooseProjectArchiveDestination(projectName: string) {
    const safeName =
      projectName.replace(/[^a-z0-9._-]+/gi, "-").replace(/^-|-$/g, "") ||
      "project";
    return saveDialog({
      title: "Export CNERD project history",
      defaultPath: `${safeName}.cnerd-project.json`,
      filters: [
        {
          name: "CNERD Project History",
          extensions: ["json"],
        },
      ],
    });
  }

  async function handleExportResponse(runId: string, response: string) {
    const turn = transcriptTurns.find((candidate) => candidate.runId === runId);
    const agentName = selectedSession?.agentProfileName || "agent-response";
    const safeName =
      agentName.replace(/[^a-z0-9._-]+/gi, "-").replace(/^-|-$/g, "") ||
      "agent-response";
    const date = new Date(turn?.endedAt ?? turn?.startedAt ?? Date.now())
      .toISOString()
      .slice(0, 10);
    try {
      const destination = await saveDialog({
        title: "Export agent response",
        defaultPath: `${safeName}-${date}.md`,
        filters: [{ name: "Markdown", extensions: ["md"] }],
      });
      if (typeof destination !== "string") return;
      setAppError(null);
      await backend.exportMarkdown(destination, response);
    } catch (error) {
      setAppError(errorMessage(error));
    }
  }

  async function handleExportConversation() {
    const session = selectedSession;
    if (!session || conversationExportBusy) return;

    try {
      setConversationExportBusy(true);
      setAppError(null);
      const histories = await loadCompleteSessionHistory(
        session.id,
        backend.getSessionHistoryPage,
      );
      const turns = histories.map((history) =>
        transcriptTurnFromHistory(session, history),
      );
      const contents = buildConversationMarkdown(
        session.agentProfileName || "Codex",
        turns.map((turn) => ({
          prompt: turn.view.prompt,
          response: responseMarkdown(turn.view.agentText),
        })),
      );
      const safeName =
        (session.agentProfileName || "conversation")
          .replace(/[^a-z0-9._-]+/gi, "-")
          .replace(/^-|-$/g, "") || "conversation";
      const startedAt = new Date(session.startedAt);
      const date = (Number.isNaN(startedAt.getTime()) ? new Date() : startedAt)
        .toISOString()
        .slice(0, 10);
      const destination = await saveDialog({
        title: "Export entire conversation",
        defaultPath: `${safeName}-conversation-${date}.md`,
        filters: [{ name: "Markdown", extensions: ["md"] }],
      });
      if (typeof destination !== "string") return;
      await backend.exportMarkdown(destination, contents);
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setConversationExportBusy(false);
    }
  }

  async function handleExportCollaboration(run: CollaborationRun) {
    const safeObjective =
      run.objective
        .slice(0, 48)
        .replace(/[^a-z0-9._-]+/gi, "-")
        .replace(/^-|-$/g, "") || "model-collaboration";
    try {
      setWorkflowError(null);
      const destination = await saveDialog({
        title: "Export model collaboration",
        defaultPath: `${safeObjective}-${run.createdAt.slice(0, 10)}.md`,
        filters: [{ name: "Markdown", extensions: ["md"] }],
      });
      if (typeof destination !== "string") return;
      await backend.exportMarkdown(
        destination,
        buildCollaborationMarkdown(run),
      );
    } catch (error) {
      setWorkflowError(errorMessage(error));
    }
  }

  async function openDiscussion(
    discussion: DiscussionSummary,
    view: "analysis" | "details",
    participantId?: string,
  ) {
    try {
      setWorkflowError(null);
      let run = collaborationRuns.find(
        (candidate) => candidate.id === discussion.id,
      );
      if (!run) {
        run = await backend.getCollaborationRun(discussion.id);
        setCollaborationRuns((current) => [
          run!,
          ...current.filter((candidate) => candidate.id !== run!.id),
        ]);
      }
      const participantArtifact = participantId
        ? ([...run.artifacts]
            .reverse()
            .find((artifact) => artifact.participantId === participantId)?.id ??
          null)
        : null;
      setFocusedDiscussionArtifactId(participantArtifact);
      setFocusedDiscussionId(run.id);
      setDiscussionInitialView(view);
      setWorkflowDialogOpen(true);
      showWorkspaceScreen("workflow");
    } catch (error) {
      setAppError(errorMessage(error));
    }
  }

  async function handleRenameDiscussion(
    discussion: DiscussionSummary,
    title: string,
  ) {
    try {
      const run = await backend.renameDiscussion(discussion.id, title);
      setCollaborationRuns((current) =>
        current.map((candidate) => (candidate.id === run.id ? run : candidate)),
      );
      setDiscussionSummaries((current) =>
        current.map((candidate) =>
          candidate.id === run.id ? discussionSummaryFromRun(run) : candidate,
        ),
      );
    } catch (error) {
      setAppError(errorMessage(error));
    }
  }

  async function handleRetryDiscussionSave(discussion: DiscussionSummary) {
    try {
      const run = await backend.retryPortableDiscussionSave(
        discussion.id,
        false,
      );
      setCollaborationRuns((current) =>
        current.map((candidate) => (candidate.id === run.id ? run : candidate)),
      );
      setDiscussionSummaries((current) =>
        current.map((candidate) =>
          candidate.id === run.id ? discussionSummaryFromRun(run) : candidate,
        ),
      );
    } catch (error) {
      setAppError(errorMessage(error));
    }
  }

  async function handleRetryPortableRun(
    run: CollaborationRun,
    repair: boolean,
  ) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      const updated = await backend.retryPortableDiscussionSave(run.id, repair);
      setCollaborationRuns((current) =>
        current.map((candidate) =>
          candidate.id === updated.id ? updated : candidate,
        ),
      );
      setDiscussionSummaries((current) =>
        current.map((candidate) =>
          candidate.id === updated.id
            ? discussionSummaryFromRun(updated)
            : candidate,
        ),
      );
    } catch (error) {
      setWorkflowError(errorMessage(error));
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function handleOpenDiscussionInMeReader(
    run: CollaborationRun,
    enablePortableMemory: boolean,
  ) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      if (enablePortableMemory) {
        const status = await backend.enableProjectMemory(run.projectId);
        setProjectMemoryStatus(status);
        const updated = await backend.retryPortableDiscussionSave(
          run.id,
          false,
        );
        setCollaborationRuns((current) =>
          current.map((candidate) =>
            candidate.id === updated.id ? updated : candidate,
          ),
        );
        setDiscussionSummaries((current) =>
          current.map((candidate) =>
            candidate.id === updated.id
              ? discussionSummaryFromRun(updated)
              : candidate,
          ),
        );
      }
      return await backend.openDiscussionInMeReader(run.id);
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function handleStartFollowUpDiscussion(run: CollaborationRun) {
    try {
      const candidates = await backend.listFollowUpInputCandidates(run.id);
      setFollowUpDiscussion({
        parentRunId: run.id,
        title: `Follow-up — ${run.title}`.slice(0, 80),
        brief: run.continuationBrief ?? "",
        candidates,
      });
      setLaunchInitialMode("collaborate");
      setTeamRunDialogOpen(true);
      setWorkflowDialogOpen(false);
    } catch (error) {
      setWorkflowError(errorMessage(error));
    }
  }

  async function handleExportProjectHistory(
    summary: ProjectStorageSummary,
    deleteAfterExport: boolean,
  ) {
    try {
      const destination = await chooseProjectArchiveDestination(
        summary.project.name,
      );
      if (typeof destination !== "string") return;
      setProjectStorageActionId(summary.project.id);
      setProjectStorageError(null);
      setProjectStorageNotice(null);
      const exported = deleteAfterExport
        ? await backend.exportAndDeleteProjectArchive(
            summary.project.id,
            destination,
          )
        : await backend.exportProjectArchive(summary.project.id, destination);
      if (deleteAfterExport) {
        projectDraftsRef.current.delete(summary.project.id);
        await reloadProjectRegistry();
        setProjectRemovalProject(null);
        setProjectRemovalSummary(null);
        setProjectStorageNotice(
          `${summary.project.name} was exported and its local CNERD data was deleted.`,
        );
      } else {
        setProjectStorageNotice(`History exported to ${exported.path}`);
        await loadDetachedProjects();
      }
    } catch (error) {
      setProjectStorageError(errorMessage(error));
    } finally {
      setProjectStorageActionId(null);
    }
  }

  async function handleDeleteProjectData() {
    const summary = projectRemovalSummary;
    if (!summary) return;
    try {
      setProjectStorageActionId(summary.project.id);
      setProjectStorageError(null);
      await backend.deleteProjectPermanently(summary.project.id);
      projectDraftsRef.current.delete(summary.project.id);
      await reloadProjectRegistry();
      setProjectRemovalProject(null);
      setProjectRemovalSummary(null);
      setProjectStorageNotice(
        `${summary.project.name}'s CNERD data was permanently deleted.`,
      );
    } catch (error) {
      setProjectStorageError(errorMessage(error));
    } finally {
      setProjectStorageActionId(null);
    }
  }

  async function handleReattachDetachedProject(summary: ProjectStorageSummary) {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        title: `Choose the folder for ${summary.project.name}`,
      });
      if (typeof selected !== "string") return;
      setProjectStorageActionId(summary.project.id);
      setProjectStorageError(null);
      setProjectStorageNotice(null);
      await backend.reattachProject(summary.project.id, selected);
      await reloadProjectRegistry();
      setProjectStorageNotice(
        `${summary.project.name} was reattached with its saved history. Paused schedules remain paused.`,
      );
    } catch (error) {
      setProjectStorageError(errorMessage(error));
    } finally {
      setProjectStorageActionId(null);
    }
  }

  async function handleImportProjectArchive() {
    try {
      const archive = await openDialog({
        directory: false,
        multiple: false,
        title: "Choose a CNERD project-history archive",
        filters: [{ name: "CNERD Project History", extensions: ["json"] }],
      });
      if (typeof archive !== "string") return;
      const projectPath = await openDialog({
        directory: true,
        multiple: false,
        title: "Choose the project folder for this history",
      });
      if (typeof projectPath !== "string") return;
      setProjectStorageActionId("import");
      setProjectStorageError(null);
      setProjectStorageNotice(null);
      const imported = await backend.importProjectArchive(archive, projectPath);
      await reloadProjectRegistry();
      setProjectStorageNotice(
        `${imported.name}'s history was imported. Imported schedules are paused.`,
      );
    } catch (error) {
      setProjectStorageError(errorMessage(error));
    } finally {
      setProjectStorageActionId(null);
    }
  }

  async function handleSelectProject(
    projectId: string,
    manageNavigation = true,
    openLatestSession = true,
    guardAlreadyAllowed = false,
  ): Promise<boolean> {
    if (
      projectId !== selectedProjectId &&
      !guardAlreadyAllowed &&
      !(await guardAllows(managerNavigationGuard.current?.()))
    )
      return false;
    if (projectId === selectedProjectId) {
      const project = projects.find((candidate) => candidate.id === projectId);
      if (project && (project.setupState ?? "ready") !== "ready") {
        setDeferredSetupProjects((current) => {
          const next = new Set(current);
          next.delete(projectId);
          return next;
        });
      }
      if (selectedSessionIdRef.current) {
        sessionHistoryRequestRef.current += 1;
        setSelectedSessionId(null);
        selectedSessionIdRef.current = null;
        setActiveRunId(null);
        setTranscriptTurns([]);
        setHistoryHasMore(false);
        setHistoryBusy(false);
        setLatestCompression(null);
        setCompactionPending(false);
        setActiveContextAudit(null);
        setSubmittedSkills([]);
        setSubmittedWebResearchEnabled(false);
        dispatchRunView({ type: "reset" });
      }
      return true;
    }
    if (manageNavigation) navigationRecordingPausedRef.current = true;
    try {
      setAppError(null);
      saveProjectDraft(selectedProjectId);
      await backend.selectProject(projectId);
      const selectedAt = new Date().toISOString();
      setProjects((current) =>
        current.map((project) =>
          project.id === projectId
            ? { ...project, updatedAt: selectedAt }
            : project,
        ),
      );
      setSelectedProjectId(projectId);
      selectedProjectIdRef.current = projectId;
      setDeferredSetupProjects((current) => {
        const next = new Set(current);
        next.delete(projectId);
        return next;
      });
      restoreProjectDraft(projectId);
      setContextPreview(null);
      setContextError(null);
      setIndexedProjectId(null);
      setProjectDecisions([]);
      setDecisionManagerOpen(false);
      setSettingsOpen(false);
      setProfileManagerOpen(false);
      setProjectSetupOpen(false);
      setWorkflowDialogOpen(false);
      setWorkflowError(null);
      setTeamRunDialogOpen(false);
      setLeadSpecialistsDialogOpen(false);
      setTeamRunError(null);
      setSchedulerDialogOpen(false);
      setSchedulerError(null);
      setSelectedSessionId(null);
      selectedSessionIdRef.current = null;
      setActiveRunId(null);
      if (!openLatestSession) {
        sessionHistoryRequestRef.current += 1;
        setTranscriptTurns([]);
        setHistoryHasMore(false);
        setHistoryBusy(false);
        setSubmittedSkills([]);
        setSubmittedWebResearchEnabled(false);
      }
      setLatestCompression(null);
      setCompactionPending(false);
      setActiveContextAudit(null);
      dispatchRunView({ type: "reset" });
      const projectSessions = await loadProjectSessions(projectId, false);
      // Another project was chosen while this one loaded: leave it alone.
      if (selectedProjectIdRef.current !== projectId) return false;
      const liveRuntime = runtimeCapacity.liveSessions.find(
        (runtime) => runtime.projectId === projectId,
      );
      const targetSession = liveRuntime
        ? projectSessions.find(
            (session) => session.id === liveRuntime.sessionId,
          )
        : projectSessions.find((session) => !session.archivedAt);
      if (targetSession && openLatestSession) {
        await showSessionHistory(targetSession);
        if (liveRuntime?.activeRunId) setActiveRunId(liveRuntime.activeRunId);
      }
      return true;
    } catch (error) {
      setAppError(errorMessage(error));
      return false;
    } finally {
      if (manageNavigation) {
        navigationRecordingPausedRef.current = false;
        refreshNavigation();
      }
    }
  }

  function showWorkspaceScreen(screen: WorkspaceScreen) {
    whenGuardAllows(managerNavigationGuard.current?.(), () =>
      applyWorkspaceScreen(screen),
    );
  }

  function applyWorkspaceScreen(screen: WorkspaceScreen) {
    if (
      workspaceModeRef.current === "manager" &&
      (screen === "workflow" || screen === "scheduler")
    ) {
      setAppError(
        "Open Advanced to use workflows and schedules. Your saved work is preserved.",
      );
      return;
    }
    if (workspaceModeRef.current === "manager" && screen === "project-setup") {
      setManagerView("projects");
    }
    const projectScreen = screen !== "settings" && screen !== "workspace";
    const resolvedScreen =
      projectScreen && !selectedProjectIdRef.current ? "workspace" : screen;
    setDecisionManagerOpen(false);
    setProfileManagerOpen(false);
    setProjectSetupOpen(resolvedScreen === "project-setup");
    setSettingsOpen(resolvedScreen === "settings");
    setWorkflowDialogOpen(resolvedScreen === "workflow");
    setSchedulerDialogOpen(resolvedScreen === "scheduler");
    if (resolvedScreen !== "project-setup") setAskCodexReplay(null);
  }

  function handleToggleLeftPane() {
    if (workspaceModeRef.current === "manager") {
      openManager("projects");
      return;
    }
    if (activeWorkspaceScreen !== "workspace") {
      showWorkspaceScreen("workspace");
    }
    if (narrowWorkspace) {
      setCompactPane((pane) => (pane === "left" ? null : "left"));
      return;
    }
    setLeftPaneOpen((open) => !open);
  }

  function handleToggleRightPane() {
    if (activeWorkspaceScreen !== "workspace") {
      showWorkspaceScreen("workspace");
    }
    if (narrowWorkspace) {
      setCompactPane((pane) => (pane === "right" ? null : "right"));
      return;
    }
    setRightPaneOpen((open) => !open);
  }

  async function restoreWorkspaceNavigation(
    entry: WorkspaceNavigationEntry,
  ): Promise<boolean> {
    navigationRestoreTargetRef.current = entry;
    navigationRecordingPausedRef.current = true;
    setNavigationTransitioning(true);
    try {
      // Ask about unsaved work once, and wait for the answer, before changing
      // anything; the steps below then apply the entry without asking again.
      if (!(await guardAllows(managerNavigationGuard.current?.()))) {
        navigationRestoreTargetRef.current = null;
        return false;
      }
      if (entry.projectId && entry.projectId !== selectedProjectId) {
        if (!projects.some((project) => project.id === entry.projectId)) {
          throw new Error("That project is no longer available.");
        }
        const selected = await handleSelectProject(
          entry.projectId,
          false,
          true,
          true,
        );
        if (!selected) {
          navigationRestoreTargetRef.current = null;
          return false;
        }
      }

      if (entry.projectId && entry.sessionId !== selectedSessionId) {
        const projectSessions = await backend.listSessions(entry.projectId);
        setSessions(projectSessions);
        if (entry.sessionId) {
          const session = projectSessions.find(
            (candidate) => candidate.id === entry.sessionId,
          );
          if (!session) {
            throw new Error("That session is no longer available.");
          }
          await showSessionHistory(session);
        } else {
          setSelectedSessionId(null);
          selectedSessionIdRef.current = null;
          setActiveRunId(null);
          setLatestCompression(null);
          setCompactionPending(false);
          setActiveContextAudit(null);
          dispatchRunView({ type: "reset" });
        }
      }

      applyWorkspaceScreen(entry.screen);
      if (sameWorkspaceNavigationEntry(navigationSnapshot, entry)) {
        navigationRestoreTargetRef.current = null;
      }
      return true;
    } catch (error) {
      navigationRestoreTargetRef.current = null;
      setAppError(errorMessage(error));
      return false;
    } finally {
      navigationRecordingPausedRef.current = false;
      setNavigationTransitioning(false);
      refreshNavigation();
    }
  }

  async function handleNavigateHistory(offset: -1 | 1) {
    const targetIndex = workspaceNavigation.index + offset;
    const entry = workspaceNavigation.entries[targetIndex];
    if (!entry || !canNavigateToEntry(entry)) return;
    if (await restoreWorkspaceNavigation(entry)) {
      setWorkspaceNavigation((current) => ({
        ...current,
        index: targetIndex,
      }));
    }
  }

  async function handleRevealProject(projectId: string) {
    try {
      setAppError(null);
      await backend.revealProjectFolder(projectId);
    } catch (error) {
      setAppError(errorMessage(error));
    }
  }

  async function handleOpenProjectTerminal(projectId: string) {
    const selected = await handleSelectProject(projectId);
    if (!selected) {
      setAppError(
        "Finish or cancel the active run before opening a terminal for another project.",
      );
      return;
    }
    setTerminalRequest((request) => request + 1);
  }

  async function handleSelectSession(session: AgentSession) {
    if (session.id === selectedSessionId) return;
    navigationRecordingPausedRef.current = true;
    try {
      setAppError(null);
      await showSessionHistory(session);
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      navigationRecordingPausedRef.current = false;
      refreshNavigation();
    }
  }

  async function handleResumeSession(session: AgentSession) {
    if (!selectedProjectId) return;
    if (session.id === liveSessionId) {
      await handleSelectSession(session);
      return;
    }
    const request: CapacityRequest = {
      kind: "resume",
      projectId: selectedProjectId,
      session,
    };
    if (
      runtimeCapacity.liveSessions.length >= runtimeCapacity.maxLiveSessions
    ) {
      setCapacityError(null);
      setCapacityRequest(request);
      return;
    }
    await resumeSessionNow(session);
  }

  async function resumeSessionNow(session: AgentSession) {
    try {
      setWorking(true);
      setSessionActionId(session.id);
      setAppError(null);
      await backend.resumeSession(session.id);
      await refreshRuntimeCapacity();
      await showSessionHistory({
        ...session,
        state: "ready",
        endedAt: null,
        archivedAt: null,
      });
      await loadProjectSessions(session.projectId, false);
    } catch (error) {
      const request: CapacityRequest = {
        kind: "resume",
        projectId: session.projectId,
        session,
      };
      if (!(await showCapacityManagerIfBlocked(request))) {
        setAppError(errorMessage(error));
      }
    } finally {
      setSessionActionId(null);
      setWorking(false);
    }
  }

  async function handleBranchConversation(
    runId: string,
    providerTurnId: string,
  ) {
    if (!selectedSession || !selectedProjectId) return;
    const request: CapacityRequest = {
      kind: "branch",
      projectId: selectedProjectId,
      session: selectedSession,
      runId,
      providerTurnId,
    };
    if (
      runtimeCapacity.liveSessions.length >= runtimeCapacity.maxLiveSessions
    ) {
      setCapacityError(null);
      setCapacityRequest(request);
      return;
    }
    await branchConversationNow(selectedSession, runId, providerTurnId);
  }

  async function branchConversationNow(
    session: AgentSession,
    runId: string,
    providerTurnId: string,
  ) {
    try {
      setWorking(true);
      setSessionActionId(session.id);
      setAppError(null);
      const runtime = await backend.branchConversation(
        session.id,
        runId,
        providerTurnId,
      );
      await refreshRuntimeCapacity();
      const projectSessions = await loadProjectSessions(
        session.projectId,
        false,
      );
      const branchedSession = projectSessions.find(
        (candidate) => candidate.id === runtime.sessionId,
      );
      if (!branchedSession) {
        throw new Error("The new conversation branch could not be loaded.");
      }
      await showSessionHistory(branchedSession);
    } catch (error) {
      const request: CapacityRequest = {
        kind: "branch",
        projectId: session.projectId,
        session,
        runId,
        providerTurnId,
      };
      if (!(await showCapacityManagerIfBlocked(request))) {
        setAppError(errorMessage(error));
      }
    } finally {
      setSessionActionId(null);
      setWorking(false);
    }
  }

  async function handleViewRuntimeSession(
    runtime: LiveRuntimeSummary,
    guardAlreadyAllowed = false,
  ) {
    setCapacityRequest(null);
    setCapacityError(null);
    const selected = await handleSelectProject(
      runtime.projectId,
      true,
      true,
      guardAlreadyAllowed,
    );
    if (!selected) return;
    const projectSessions = await backend.listSessions(runtime.projectId);
    setSessions(projectSessions);
    const session = projectSessions.find(
      (candidate) => candidate.id === runtime.sessionId,
    );
    if (session) {
      await showSessionHistory(session);
      setActiveRunId(runtime.activeRunId);
    }
  }

  async function handleReviewBackgroundApproval(runtime: LiveRuntimeSummary) {
    // Leave Settings, Setup, Workflow or Scheduler so the session the banner
    // names is actually shown, but only if unsaved work there may be left.
    if (fullScreenViewOpen) {
      if (!(await guardAllows(managerNavigationGuard.current?.()))) return;
      applyWorkspaceScreen("workspace");
    }
    await handleViewRuntimeSession(runtime, fullScreenViewOpen);
  }

  async function applyMaxLiveSessions(value: number) {
    try {
      setCapacityBusy(true);
      setCapacityError(null);
      await refreshRuntimeCapacity(() => backend.setMaxLiveSessions(value));
      setCapacityRequest(null);
    } catch (error) {
      setCapacityError(errorMessage(error));
    } finally {
      setCapacityBusy(false);
    }
  }

  async function showCapacityManagerIfBlocked(request: CapacityRequest) {
    if (request.kind === "limit" || request.kind === "manage") return false;
    try {
      const capacity = await refreshRuntimeCapacity();
      const blocked = capacity.liveSessions.length >= capacity.maxLiveSessions;
      if (blocked) {
        setCapacityError(null);
        setCapacityRequest(request);
      }
      return blocked;
    } catch {
      return false;
    }
  }

  function handleMaxLiveSessionsChange(value: number) {
    if (value === runtimeCapacity.maxLiveSessions) return;
    if (runtimeCapacity.liveSessions.length > value) {
      setCapacityError(null);
      setCapacityRequest({ kind: "limit", value });
      return;
    }
    void applyMaxLiveSessions(value);
  }

  async function continueCapacityRequest(
    request: CapacityRequest,
    capacity: RuntimeCapacity,
  ) {
    if (request.kind === "limit") {
      if (capacity.liveSessions.length <= request.value) {
        await applyMaxLiveSessions(request.value);
      }
      return;
    }
    if (request.kind === "manage") return;
    if (capacity.liveSessions.length >= capacity.maxLiveSessions) {
      return;
    }
    setCapacityRequest(null);
    if (request.kind === "start") {
      await startSessionNow(
        request.profileId,
        request.projectId,
        request.executionTarget,
        request.approvalPolicy,
        request.environmentId ?? null,
      );
    } else if (request.kind === "first-task") {
      setFirstTaskReviewSnapshot(request.intent.task);
      setFirstTaskProgress("reviewing");
      setFirstTaskReview(true);
      setTeamRunError(
        "Capacity is available. Review the task and choose Start task again.",
      );
      setTeamRunDialogOpen(true);
    } else if (request.kind === "resume") {
      await resumeSessionNow(request.session);
    } else if (request.kind === "branch") {
      await branchConversationNow(
        request.session,
        request.runId,
        request.providerTurnId,
      );
    } else {
      await startWorkflowStepNow(request.step, request.projectId);
    }
  }

  async function handleCloseManagedRuntime(runtime: LiveRuntimeSummary) {
    const request = capacityRequest;
    if (!request) return;
    try {
      setCapacityBusySessionId(runtime.sessionId);
      setCapacityError(null);
      const capacity = await refreshRuntimeCapacity(() =>
        backend.closeRuntimeSession(runtime.sessionId),
      );
      runViewsBySessionRef.current.delete(runtime.sessionId);
      // A closed runtime runs nothing; its run has ended.
      liveRunBySessionRef.current.delete(runtime.sessionId);
      if (selectedSessionIdRef.current === runtime.sessionId) {
        setSelectedSessionId(null);
        selectedSessionIdRef.current = null;
        setActiveRunId(null);
        dispatchRunView({ type: "reset" });
      }
      await continueCapacityRequest(request, capacity);
    } catch (error) {
      setCapacityError(errorMessage(error));
    } finally {
      setCapacityBusySessionId(null);
    }
  }

  async function handleMoveSession(
    session: AgentSession,
    destinationProjectId: string,
  ) {
    if (sessionActionId) return;
    try {
      setSessionActionId(session.id);
      setAppError(null);
      const moved = await backend.moveSession(
        session.id,
        session.projectId,
        destinationProjectId,
      );
      runViewsBySessionRef.current.delete(session.id);
      if (await handleSelectProject(destinationProjectId)) {
        await showSessionHistory(moved);
      }
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setSessionActionId(null);
    }
  }

  async function handleSetSessionArchived(
    session: AgentSession,
    archived: boolean,
  ) {
    if (!selectedProjectId || session.id === liveSessionId) return;
    try {
      setSessionActionId(session.id);
      setAppError(null);
      await backend.setSessionArchived(session.id, archived);
      await loadProjectSessions(
        selectedProjectId,
        archived && session.id === selectedSessionId,
      );
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setSessionActionId(null);
    }
  }

  async function handleEndSession(session: AgentSession) {
    try {
      setSessionActionId(session.id);
      setAppError(null);
      await refreshRuntimeCapacity(() =>
        backend.closeRuntimeSession(session.id),
      );
      await loadProjectSessions(session.projectId, false);
      if (selectedSessionIdRef.current === session.id) {
        setSessions((current) =>
          current.map((candidate) =>
            candidate.id === session.id
              ? {
                  ...candidate,
                  state: "ready",
                  endedAt: new Date().toISOString(),
                }
              : candidate,
          ),
        );
      }
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setSessionActionId(null);
    }
  }

  async function handleCancelSessionRun(session: AgentSession) {
    try {
      setSessionActionId(session.id);
      setAppError(null);
      await backend.cancelRun(session.id);
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setSessionActionId(null);
    }
  }

  async function handleDeleteSession(session: AgentSession) {
    if (!selectedProjectId) return;
    const runtime = runtimeCapacity.liveSessions.find(
      (candidate) => candidate.sessionId === session.id,
    );
    if (
      runtime?.state === "working" ||
      runtime?.state === "awaiting_approval" ||
      runtime?.state === "compacting"
    ) {
      setAppError("Cancel the current run before deleting this session.");
      return;
    }
    const name = session.agentProfileName || "Codex";
    const confirmed = await confirmAction(
      `Permanently delete the ${name} session from ${shortDate(session.startedAt)}?\n\n${runtime ? "Its idle runtime will be closed first. " : ""}This removes its conversation, generated images, activity, approvals, and usage history. Ask Codex questions remain in Ask Codex History. This cannot be undone.`,
    );
    if (!confirmed) return;
    try {
      setSessionActionId(session.id);
      setAppError(null);
      await backend.deleteSession(session.id);
      forgetSessionRunViews(runViewCachesRef.current, session.id);
      historyLoadEventsRef.current.delete(session.id);
      await loadProjectSessions(
        selectedProjectId,
        session.id === selectedSessionId,
      );
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setSessionActionId(null);
    }
  }

  async function handleRefresh() {
    if (!selectedProjectId) return;
    const projectId = selectedProjectId;
    const target = repositoryTargetRef.current;
    try {
      setAppError(null);
      setRefreshing(true);
      const project = await backend.refreshProject(projectId);
      setProjects((current) =>
        current.map((item) => (item.id === project.id ? project : item)),
      );
      if (target && repositoryTargetRef.current?.key === target.key) {
        await reloadRepositoryStatus(target);
      }
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setRefreshing(false);
    }
  }

  function handleAppearancePreferencesChange(
    preferences: AppearancePreferences,
  ) {
    setAppearancePreferences(preferences);
    saveAppearancePreferences(preferences);
  }

  async function handleOpenProjectRepository(
    projectId: string,
    action: "view" | "commit" | "pull" | "push" = "view",
    toggle = false,
  ) {
    if (
      toggle &&
      action === "view" &&
      projectId === selectedProjectId &&
      activeWorkspaceScreen === "workspace" &&
      rightPaneVisible &&
      inspectorMode === "repository"
    ) {
      if (narrowWorkspace) setCompactPane(null);
      else setRightPaneOpen(false);
      return;
    }
    if (projectId !== selectedProjectId) {
      const selected = await handleSelectProject(projectId);
      if (!selected) return;
    }
    showWorkspaceScreen("workspace");
    if (narrowWorkspace) setCompactPane("right");
    else setRightPaneOpen(true);
    setInspectorMode("repository");
    setRepositoryNotice(null);
    setRepositoryActionRequest((current) => ({
      id: (current?.id ?? 0) + 1,
      projectId,
      action,
    }));
    const target = repositoryTargetRef.current;
    if (target?.projectId === projectId) {
      await reloadRepositoryStatus(target).catch(() => undefined);
    }
  }

  async function handleSelectRepositoryPath(path: string) {
    const target = repositoryTargetRef.current;
    if (!target) return;
    await loadRepositoryDiff(target, path);
  }

  function captureVerifiedRepositoryTarget(
    paths: string[] = [],
  ): { target: RepositoryTarget; status: RepositoryStatus } | null {
    const target = repositoryTargetRef.current;
    const owner = repositoryStatusOwnerRef.current;
    const validPaths = new Set(
      repositoryStatus?.changes.map((change) => change.path) ?? [],
    );
    if (
      !target ||
      !repositoryStatus ||
      repositoryStatus.projectId !== target.projectId ||
      owner?.targetKey !== target.key ||
      owner.generation !== repositoryStatusRequestRef.current ||
      paths.some((path) => !validPaths.has(path))
    ) {
      setRepositoryError(
        "Repository details changed. Refresh this repository before continuing.",
      );
      return null;
    }
    return { target: { ...target }, status: repositoryStatus };
  }

  function beginRepositoryMutation(target: RepositoryTarget): number {
    const mutation = ++repositoryMutationRef.current;
    const generation = ++repositoryStatusRequestRef.current;
    repositoryStatusOwnerRef.current = {
      targetKey: target.key,
      generation,
    };
    setRepositoryStatusLoading(false);
    setRepositoryBusy(true);
    setRepositoryError(null);
    setRepositoryNotice(null);
    return mutation;
  }

  function applyRepositoryMutationResult(
    target: RepositoryTarget,
    status: RepositoryStatus,
    summary: string,
  ) {
    if (!target.environmentId) {
      setProjects((current) =>
        current.map((project) =>
          project.id === target.projectId
            ? {
                ...project,
                branch: status.branch,
                isDirty: status.dirty,
              }
            : project,
        ),
      );
    }
    if (repositoryTargetRef.current?.key !== target.key) return;
    repositoryStatusOwnerRef.current = {
      targetKey: target.key,
      generation: repositoryStatusRequestRef.current,
    };
    repositoryDiffRequestRef.current += 1;
    repositoryDiffOwnerRef.current = null;
    repositorySelectedPathRef.current = null;
    setRepositoryStatus(status);
    setRepositorySelectedPath(null);
    setRepositoryDiff(null);
    setRepositoryDiffLoading(false);
    setRepositoryNotice(summary);
  }

  async function handleCommitRepository(
    paths: string[],
    message: string,
  ): Promise<boolean> {
    const captured = captureVerifiedRepositoryTarget(paths);
    if (!captured || paths.length === 0 || !message.trim()) return false;
    const { target } = captured;
    const mutation = beginRepositoryMutation(target);
    try {
      const result = await backend.commitRepositoryChanges(
        target.projectId,
        target.environmentId,
        paths,
        message,
      );
      applyRepositoryMutationResult(target, result.status, result.summary);
      return true;
    } catch (error) {
      if (repositoryTargetRef.current?.key === target.key) {
        setRepositoryError(errorMessage(error));
      }
      return false;
    } finally {
      if (repositoryMutationRef.current === mutation) setRepositoryBusy(false);
    }
  }

  async function handlePullRepository(): Promise<boolean> {
    const captured = captureVerifiedRepositoryTarget();
    const upstream = captured?.status.upstream;
    if (!captured || !upstream) return false;
    const { target, status } = captured;
    const mutation = beginRepositoryMutation(target);
    try {
      const result = await backend.pullRepository(
        target.projectId,
        target.environmentId,
        status.branch,
        upstream,
      );
      applyRepositoryMutationResult(target, result.status, result.summary);
      return true;
    } catch (error) {
      if (repositoryTargetRef.current?.key === target.key) {
        setRepositoryError(errorMessage(error));
      }
      return false;
    } finally {
      if (repositoryMutationRef.current === mutation) setRepositoryBusy(false);
    }
  }

  async function handlePushRepository(
    approved?: RepositoryPushSnapshot,
  ): Promise<boolean> {
    const captured = captureVerifiedRepositoryTarget();
    const upstream = captured?.status.upstream;
    if (!captured || !upstream) return false;
    const { target, status } = captured;
    const snapshot = approved ?? status.pushSnapshot;
    if (!snapshot) {
      setRepositoryError("Refresh repository status before approving a push.");
      return false;
    }
    const mutation = beginRepositoryMutation(target);
    try {
      const result = await backend.pushRepository(
        target.projectId,
        target.environmentId,
        snapshot.branch,
        snapshot.upstream,
        status.ahead,
        snapshot,
      );
      applyRepositoryMutationResult(target, result.status, result.summary);
      return true;
    } catch (error) {
      if (repositoryTargetRef.current?.key === target.key) {
        setRepositoryError(errorMessage(error));
      }
      return false;
    } finally {
      if (repositoryMutationRef.current === mutation) setRepositoryBusy(false);
    }
  }

  async function handleRefreshProjectSetup() {
    if (!selectedProjectId) return;
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      setProfileError(null);
      const [, catalogResult] = await Promise.allSettled([
        refreshProjectSetupAndLibrary(projectId, false),
        reloadAgentCatalog(projectId),
      ]);
      if (catalogResult.status === "rejected") throw catalogResult.reason;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError((current) => current ?? errorMessage(error));
      }
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function scanSkillLibrary(roots: string[], persistRoots = true) {
    const projectId = selectedProjectIdRef.current;
    if (!projectId) return null;
    const request = ++skillLibraryRequestRef.current;
    const ownsRequest = () =>
      ownsRecommendationRequest(
        selectedProjectIdRef.current,
        skillLibraryRequestRef.current,
        projectId,
        request,
      );
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const inventory = await backend.scanSkillLibrary(
        projectId,
        roots,
        persistRoots,
      );
      if (!ownsRequest()) return null;
      setSkillLibrary(inventory);
      setSkillLibraryRoots(inventory.scanRoots);
      projectRecommendationRequestRef.current += 1;
      setProjectRecommendations(null);
      setProjectRecommendationsError(null);
      if (projectId && typeof backend.listSkillInventory === "function") {
        void refreshSkillInventory(true).catch(() => undefined);
      }
      return inventory;
    } catch (error) {
      if (!ownsRequest()) return null;
      setSkillLibraryError(errorMessage(error));
      throw error;
    } finally {
      if (ownsRequest()) setSkillLibraryBusy(false);
    }
  }

  const refreshSkillInventory = useCallback(async (forceReload = false) => {
    const projectId = selectedProjectIdRef.current;
    if (!projectId) return;
    if (typeof backend.listSkillInventory !== "function") return;
    const request = ++skillInventoryRequestRef.current;
    setSkillInventoryBusy(true);
    setSkillInventoryError(null);
    try {
      const inventory = await backend.listSkillInventory(
        projectId,
        forceReload,
      );
      if (
        selectedProjectIdRef.current === projectId &&
        skillInventoryRequestRef.current === request
      ) {
        setSkillInventory(inventory);
      }
    } catch (error) {
      if (
        selectedProjectIdRef.current === projectId &&
        skillInventoryRequestRef.current === request
      ) {
        setSkillInventoryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (
        selectedProjectIdRef.current === projectId &&
        skillInventoryRequestRef.current === request
      ) {
        setSkillInventoryBusy(false);
      }
    }
  }, []);

  const refreshProjectRecommendations = useCallback(async () => {
    const projectId = selectedProjectId;
    if (!projectId) return null;
    const request = ++projectRecommendationRequestRef.current;
    setProjectRecommendationsBusy(true);
    setProjectRecommendationsError(null);
    try {
      const report = await backend.recommendProjectAssets(projectId);
      if (
        !ownsRecommendationRequest(
          selectedProjectIdRef.current,
          projectRecommendationRequestRef.current,
          projectId,
          request,
        )
      ) {
        return null;
      }
      setProjectRecommendations(report);
      return report;
    } catch (error) {
      if (
        ownsRecommendationRequest(
          selectedProjectIdRef.current,
          projectRecommendationRequestRef.current,
          projectId,
          request,
        )
      ) {
        setProjectRecommendationsError(errorMessage(error));
      }
      throw error;
    } finally {
      if (
        ownsRecommendationRequest(
          selectedProjectIdRef.current,
          projectRecommendationRequestRef.current,
          projectId,
          request,
        )
      ) {
        setProjectRecommendationsBusy(false);
      }
    }
  }, [selectedProjectId]);

  useEffect(() => {
    projectRecommendationRequestRef.current += 1;
    setProjectRecommendations(null);
    setProjectRecommendationsError(null);
    setProjectRecommendationsBusy(false);
  }, [selectedProjectId]);

  async function handleSaveRecommendationPreferences(
    preferences: ProjectRecommendationPreferences,
  ) {
    const projectId = selectedProjectIdRef.current;
    if (!projectId)
      throw new Error("Choose a project before saving its purpose.");
    await backend.saveProjectRecommendationPreferences(projectId, preferences);
    if (selectedProjectIdRef.current !== projectId) return null;
    return refreshProjectRecommendations();
  }

  async function handleClearRecommendationPreferences() {
    const projectId = selectedProjectIdRef.current;
    if (!projectId)
      throw new Error("Choose a project before resetting its purpose.");
    await backend.clearProjectRecommendationPreferences(projectId);
    if (selectedProjectIdRef.current !== projectId) return null;
    return refreshProjectRecommendations();
  }

  async function handleAddSkillRecommendation(
    recommendation: ProjectAssetRecommendation,
  ) {
    const projectId = selectedProjectId;
    const reportId = projectRecommendations?.reportId;
    if (
      !projectId ||
      !reportId ||
      projectRecommendations?.projectId !== projectId
    ) {
      throw new Error("Choose a project before adding a recommended skill.");
    }
    const reviewed = await backend.validateProjectRecommendation(
      projectId,
      reportId,
      recommendation.id,
    );
    if (
      reviewed.candidateId !== recommendation.candidateId ||
      reviewed.fingerprint !== recommendation.fingerprint
    ) {
      throw new Error(
        "This recommendation changed after review. Rescan recommendations.",
      );
    }
    if (recommendation.sourceKind === "bundled") {
      const skill = bundledSkills.find(
        (candidate) => candidate.name === recommendation.candidateId,
      );
      if (!skill) {
        throw new Error(
          "This bundled skill is no longer available. Rescan recommendations.",
        );
      }
      if (
        !recommendation.fingerprint ||
        recommendation.fingerprint !== skill.fingerprint
      ) {
        throw new Error(
          "This bundled skill changed after the recommendation was reviewed. Rescan recommendations.",
        );
      }
      const result = await backend.installBundledSkill(
        projectId,
        skill.name,
        recommendation.fingerprint,
        false,
      );
      void refreshProjectSetupAndLibrary(projectId).catch((error) =>
        setProjectSetupError(
          `Skill added, but inventory refresh failed: ${errorMessage(error)}`,
        ),
      );
      return result;
    }
    if (!recommendation.sourcePath || !recommendation.fingerprint) {
      throw new Error(
        "This skill source is incomplete. Rescan recommendations.",
      );
    }
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.importLibraryItem(
        projectId,
        projectRecommendations?.scanRoots ?? skillLibraryRoots,
        recommendation.sourcePath,
        recommendation.fingerprint,
        false,
      );
      void Promise.all([
        refreshProjectSetupAndLibrary(projectId),
        refreshSkillInventory(true),
      ]).catch((error) =>
        setSkillLibraryError(
          `Skill added, but inventory refresh failed: ${errorMessage(error)}`,
        ),
      );
      return result;
    } catch (error) {
      setSkillLibraryError(errorMessage(error));
      throw error;
    } finally {
      setSkillLibraryBusy(false);
    }
  }

  async function handleAddAgentRecommendation(
    recommendation: ProjectAssetRecommendation,
  ) {
    const projectId = selectedProjectId;
    const reportId = projectRecommendations?.reportId;
    if (
      !projectId ||
      !reportId ||
      projectRecommendations?.projectId !== projectId
    ) {
      throw new Error("Choose a project before adding a recommended agent.");
    }
    const reviewed = await backend.validateProjectRecommendation(
      projectId,
      reportId,
      recommendation.id,
    );
    if (
      reviewed.candidateId !== recommendation.candidateId ||
      reviewed.fingerprint !== recommendation.fingerprint ||
      reviewed.sourceRevision !== recommendation.sourceRevision
    ) {
      throw new Error(
        "This recommendation changed after review. Rescan recommendations.",
      );
    }
    await handleCopyAgentToProject(
      recommendation.candidateId,
      false,
      recommendation.fingerprint,
      recommendation.sourceRevision,
      false,
    );
    void Promise.all([
      reloadAgentCatalog(projectId),
      backend.inspectProjectSetup(projectId).then(setProjectSetup),
    ]).catch((error) =>
      setProfileError(
        `Agent added, but inventory refresh failed: ${errorMessage(error)}`,
      ),
    );
  }

  const setSkillEnabled = useCallback(
    async (path: string, enabled: boolean) => {
      if (!selectedProjectId) return;
      await backend.setSkillEnabled(selectedProjectId, path, enabled);
      await refreshSkillInventory(true);
    },
    [refreshSkillInventory, selectedProjectId],
  );

  async function handleAddLibraryRoot() {
    if (!selectedProjectId || skillLibraryBusy) return;
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Add a skills and agents scan folder",
    });
    if (typeof selected !== "string") return;
    const rootReview = reviewSkillLibraryRoot(selected, skillLibraryRoots);
    if (rootReview.decision === "reject") {
      setSkillLibraryError(rootReview.message ?? "Choose another scan folder.");
      return;
    }
    if (
      rootReview.decision === "confirm" &&
      !(await confirmAction(`${rootReview.message}\n\nAdd this folder anyway?`))
    ) {
      return;
    }
    const roots = [...new Set([...skillLibraryRoots, selected])];
    setSkillLibraryError(null);
    try {
      await scanSkillLibrary(roots);
    } catch {
      // The manager displays the actionable scan error.
    }
  }

  async function handleRemoveLibraryRoot(root: string) {
    const roots = skillLibraryRoots.filter((candidate) => candidate !== root);
    setSkillLibraryRoots(roots);
    try {
      await scanSkillLibrary(roots);
    } catch {
      // The manager displays the actionable scan error.
    }
  }

  async function handleImportLibraryItem(
    item: LibraryItem,
    replace: boolean,
  ): Promise<LibraryImportResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before importing a library item.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.importLibraryItem(
        projectId,
        skillLibraryRoots,
        item.sourcePath,
        item.fingerprint,
        replace,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryBusy(false);
      }
    }
  }

  async function handleCopyLibraryItemToManaged(
    item: LibraryItem,
  ): Promise<LibraryDefinitionMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before copying a library definition.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.copyLibraryItemToManaged(
        projectId,
        skillLibraryRoots,
        item.sourcePath,
        item.fingerprint,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryBusy(false);
      }
    }
  }

  async function handleSaveManagedLibraryDefinition(
    item: LibraryItem,
    sourcePath: string,
    contents: string,
  ): Promise<LibraryDefinitionMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before editing a library definition.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.saveManagedLibraryDefinition(
        projectId,
        item.kind,
        sourcePath,
        item.fingerprint,
        contents,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryBusy(false);
      }
    }
  }

  async function handleCreateManagedSkill(
    name: string,
    contents: string,
    linkToProject: boolean,
  ): Promise<SkillCreationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before creating a skill.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.createManagedSkill(
        projectId,
        name,
        contents,
        linkToProject,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryBusy(false);
      }
    }
  }

  async function handleDuplicateManagedSkill(
    item: LibraryItem,
  ): Promise<LibraryDefinitionMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before duplicating a skill.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.duplicateManagedSkill(
        projectId,
        item.sourcePath,
        item.fingerprint,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryBusy(false);
      }
    }
  }

  async function handleDeleteManagedSkill(
    item: LibraryItem,
  ): Promise<LibraryDefinitionMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before deleting a skill.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.deleteManagedSkill(
        projectId,
        item.sourcePath,
        item.fingerprint,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryBusy(false);
      }
    }
  }

  async function handleOpenLibrarySkillLocation(
    item: LibraryItem,
    sourcePath: string,
    action: "reveal" | "terminal",
  ): Promise<void> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before opening a skill location.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryError(null);
      await backend.openLibrarySkillLocation(
        projectId,
        skillLibraryRoots,
        sourcePath,
        item.fingerprint,
        action,
      );
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    }
  }

  async function handleLinkLibrarySkill(
    item: LibraryItem,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before linking a skill.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.linkLibrarySkill(
        projectId,
        item.sourcePath,
        item.fingerprint,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryBusy(false);
      }
    }
  }

  async function handleUnlinkLibrarySkill(
    item: LibraryItem,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before unlinking a skill.");
    }
    const projectId = selectedProjectId;
    try {
      setSkillLibraryBusy(true);
      setSkillLibraryError(null);
      const result = await backend.unlinkLibrarySkill(
        projectId,
        `${item.destinationPath}/SKILL.md`,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setSkillLibraryBusy(false);
      }
    }
  }

  async function refreshProjectSetupAndLibrary(
    requestedProjectId: string | null = selectedProjectIdRef.current,
    afterMutation = true,
  ): Promise<boolean> {
    if (
      !requestedProjectId ||
      selectedProjectIdRef.current !== requestedProjectId
    ) {
      return false;
    }
    const request = ++projectSetupRefreshRequestRef.current;
    const skillRequest = ++skillInventoryRequestRef.current;
    const ownsRequest = () =>
      ownsRecommendationRequest(
        selectedProjectIdRef.current,
        projectSetupRefreshRequestRef.current,
        requestedProjectId,
        request,
      );
    setSkillInventoryBusy(true);
    setSkillInventoryError(null);
    try {
      const [projectInventory, libraryInventory, defaults, skills] =
        await Promise.all([
          backend.inspectProjectSetup(requestedProjectId),
          backend.scanSkillLibrary(
            requestedProjectId,
            skillLibraryRoots,
            false,
          ),
          backend.listBundledSkills(requestedProjectId),
          typeof backend.listSkillInventory === "function"
            ? backend.listSkillInventory(requestedProjectId, true)
            : Promise.resolve(null),
        ]);
      if (!ownsRequest()) return false;
      setProjectSetup(projectInventory);
      setSkillLibrary(libraryInventory);
      setSkillLibraryRoots(libraryInventory.scanRoots);
      setBundledSkills(defaults);
      if (skillInventoryRequestRef.current === skillRequest && skills) {
        setSkillInventory(skills);
      }
      return true;
    } catch (error) {
      if (ownsRequest()) {
        const message = afterMutation
          ? `The project changed successfully, but its inventory is stale. Retry Refresh. ${errorMessage(error)}`
          : `The inventory refresh failed. Existing project data is unchanged. Retry Refresh. ${errorMessage(error)}`;
        setProjectSetupError(message);
        setSkillLibraryError(message);
        setSkillInventoryError(message);
      }
      return false;
    } finally {
      if (ownsRequest() && skillInventoryRequestRef.current === skillRequest) {
        setSkillInventoryBusy(false);
      }
    }
  }

  async function handleCreateProjectDefinition(
    draft: ProjectDefinitionDraft,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before creating a definition.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.createProjectDefinition(projectId, draft);
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleSaveCreatorPrompt(
    kind: "agent" | "skill" | "product-review" | "team",
    prompt: string,
  ) {
    if (!selectedProjectId) {
      throw new Error("Choose a project before saving a creator prompt.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const prompts = await backend.saveCreatorPrompt(projectId, kind, prompt);
      if (selectedProjectIdRef.current === projectId) {
        setCreatorPrompts(prompts);
      }
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleResetCreatorPrompt(
    kind: "agent" | "skill" | "product-review" | "team",
  ) {
    if (!selectedProjectId) {
      throw new Error("Choose a project before resetting a creator prompt.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const prompts = await backend.resetCreatorPrompt(projectId, kind);
      if (selectedProjectIdRef.current === projectId) {
        setCreatorPrompts(prompts);
      }
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleRequestCreatorPromptAiProposal(
    kind: "agent" | "skill" | "product-review" | "team",
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ): Promise<DefinitionProposal> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before requesting an AI proposal.");
    }
    setProjectSetupError(null);
    try {
      const proposal = await backend.requestCreatorPromptProposal({
        projectId: selectedProjectId,
        kind,
        draftFingerprint,
        contents: draft,
        changeRequest,
      });
      await loadProjectSessions(selectedProjectId, false);
      return proposal;
    } finally {
      await loadAskCodexHistory();
    }
  }

  async function handleSaveProjectDefinition(
    item: ProjectSetupFile,
    contents: string,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before editing a definition.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.saveProjectDefinition(
        projectId,
        item.kind,
        item.path,
        contents,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleUnlinkProjectAgent(
    item: ProjectSetupFile,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before unlinking an agent.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.unlinkProjectAgentDefinition(
        projectId,
        item.path,
      );
      await Promise.all([
        refreshProjectSetupAndLibrary(projectId),
        reloadAgentCatalog(projectId),
      ]);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleDeleteProjectAgent(
    item: ProjectSetupFile,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before deleting an agent.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.deleteProjectAgent(projectId, item.path);
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleMoveProjectAgentToLibrary(
    item: ProjectSetupFile,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before moving an agent.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.moveProjectAgentToLibrary(
        projectId,
        item.path,
      );
      await Promise.all([
        refreshProjectSetupAndLibrary(projectId),
        reloadAgentCatalog(projectId),
      ]);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleDeleteProjectSkill(
    item: ProjectSetupFile,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before deleting a skill.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.deleteProjectSkill(projectId, item.path);
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleMoveProjectSkillToGlobal(
    item: ProjectSetupFile,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before moving a skill.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.moveProjectSkillToGlobal(
        projectId,
        item.path,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleMaterializeLinkedProjectSkill(
    item: ProjectSetupFile,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before copying a linked skill.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.materializeLinkedProjectSkill(
        projectId,
        item.path,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleInstallBundledSkill(
    skill: BundledSkill,
    replace: boolean,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before adding a portable skill copy.");
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.installBundledSkill(
        projectId,
        skill.name,
        skill.fingerprint,
        replace,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleRemoveBundledSkill(
    skill: BundledSkill,
  ): Promise<ProjectSkillMutationResult> {
    if (!selectedProjectId) {
      throw new Error(
        "Choose a project before removing a portable skill copy.",
      );
    }
    const projectId = selectedProjectId;
    try {
      setProjectSetupBusy(true);
      setProjectSetupError(null);
      const result = await backend.removeBundledSkill(
        projectId,
        skill.name,
        skill.fingerprint,
      );
      await refreshProjectSetupAndLibrary(projectId);
      return result;
    } catch (error) {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupError(errorMessage(error));
      }
      throw error;
    } finally {
      if (selectedProjectIdRef.current === projectId) {
        setProjectSetupBusy(false);
      }
    }
  }

  async function handleRequestProfileAiProposal(
    profile: AgentProfile | null,
    draft: EditableProfileConfiguration,
    changeRequest: string,
    draftFingerprint: string,
  ): Promise<DefinitionProposal> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before requesting an AI proposal.");
    }
    setAppError(null);
    try {
      const proposal = await backend.requestProfileProposal({
        projectId: selectedProjectId,
        profileId: profile?.id ?? null,
        baseRevision: profile?.revision ?? null,
        draftFingerprint,
        name: draft.name,
        description: draft.description,
        instructions:
          profile?.kind === "builtin"
            ? draft.additionalInstructions
            : draft.instructions,
        changeRequest,
      });
      await loadProjectSessions(selectedProjectId, false);
      return proposal;
    } finally {
      await loadAskCodexHistory();
    }
  }

  async function handleSetDefinitionProposalState(
    proposalId: string,
    proposalState: "used" | "rejected",
  ) {
    await backend.setDefinitionProposalState(proposalId, proposalState);
    await loadAskCodexHistory();
  }

  async function handleInspectGitHubSource(
    repositoryUrl: string,
    requestedRef: string,
    selectedPath: string,
  ): Promise<GitHubSourceInspection> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before inspecting a public source.");
    }
    setGithubSourceBusy(true);
    setGithubSourceError(null);
    try {
      const inspection = await backend.inspectGitHubSource(
        selectedProjectId,
        repositoryUrl,
        requestedRef,
        selectedPath,
      );
      setGithubSources((current) => [
        inspection,
        ...current.filter((source) => source.id !== inspection.id),
      ]);
      return inspection;
    } catch (error) {
      setGithubSourceError(errorMessage(error));
      throw error;
    } finally {
      setGithubSourceBusy(false);
    }
  }

  async function handleReviewGitHubSourceItems(
    sourceId: string,
    itemIds: string[],
  ): Promise<GitHubSourceInspection> {
    setGithubSourceBusy(true);
    setGithubSourceError(null);
    try {
      const inspection = await backend.reviewGitHubSourceItems(
        sourceId,
        itemIds,
      );
      setGithubSources((current) =>
        current.map((source) => (source.id === sourceId ? inspection : source)),
      );
      return inspection;
    } catch (error) {
      setGithubSourceError(errorMessage(error));
      throw error;
    } finally {
      setGithubSourceBusy(false);
    }
  }

  async function handleLoadGitHubSourceItemDetail(
    sourceId: string,
    itemId: string,
  ): Promise<GitHubSourceItemDetail> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before opening source details.");
    }
    return backend.getGitHubSourceItemDetail(
      selectedProjectId,
      sourceId,
      itemId,
    );
  }

  async function handleImportGitHubSourceItem(
    source: GitHubSourceInspection,
    item: GitHubSourceItem,
    replace: boolean,
  ): Promise<LibraryImportResult> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before importing a public definition.");
    }
    setGithubSourceBusy(true);
    setGithubSourceError(null);
    try {
      const result = await backend.importGitHubSourceItem(
        selectedProjectId,
        source.id,
        item.id,
        replace,
      );
      const inventory = await backend.inspectProjectSetup(selectedProjectId);
      setProjectSetup(inventory);
      return result;
    } catch (error) {
      setGithubSourceError(errorMessage(error));
      throw error;
    } finally {
      setGithubSourceBusy(false);
    }
  }

  async function handleRequestGitHubSourceAiReview(
    sourceId: string,
    itemIds: string[],
  ): Promise<GitHubSourceInspection> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before requesting source review.");
    }
    setGithubSourceBusy(true);
    setGithubSourceError(null);
    try {
      const inspection = await backend.requestGitHubSourceAiReview(
        sourceId,
        selectedProjectId,
        itemIds,
      );
      setGithubSources((current) =>
        current.map((source) => (source.id === sourceId ? inspection : source)),
      );
      await loadProjectSessions(selectedProjectId, false);
      return inspection;
    } catch (error) {
      setGithubSourceError(errorMessage(error));
      throw error;
    } finally {
      setGithubSourceBusy(false);
    }
  }

  async function handleRequestDefinitionAiReview(
    item: ProjectSetupFile,
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ): Promise<DefinitionProposal> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before requesting an AI proposal.");
    }
    setProjectSetupError(null);
    try {
      const proposal = await backend.requestProjectDefinitionProposal({
        projectId: selectedProjectId,
        kind: item.kind,
        relativePath: item.path,
        draftFingerprint,
        contents: draft,
        changeRequest,
      });
      await loadProjectSessions(selectedProjectId, false);
      return proposal;
    } finally {
      await loadAskCodexHistory();
    }
  }

  async function handleRequestManagedLibraryDefinitionAiReview(
    item: LibraryItem,
    sourcePath: string,
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ): Promise<DefinitionProposal> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before requesting an AI proposal.");
    }
    setSkillLibraryError(null);
    try {
      const proposal = await backend.requestManagedLibraryDefinitionProposal({
        projectId: selectedProjectId,
        kind: item.kind,
        sourcePath,
        expectedFingerprint: item.fingerprint,
        draftFingerprint,
        contents: draft,
        changeRequest,
      });
      await loadProjectSessions(selectedProjectId, false);
      return proposal;
    } finally {
      await loadAskCodexHistory();
    }
  }

  async function handleRequestNewSkillProposal(
    brief: string,
    draftFingerprint: string,
  ): Promise<DefinitionProposal> {
    if (!selectedProjectId) {
      throw new Error("Choose a project before requesting a skill proposal.");
    }
    setSkillLibraryError(null);
    try {
      const proposal = await backend.requestNewSkillProposal({
        projectId: selectedProjectId,
        brief,
        draftFingerprint,
      });
      await loadProjectSessions(selectedProjectId, false);
      return proposal;
    } finally {
      await loadAskCodexHistory();
    }
  }

  function handleRequestDefinitionAiDraft(draft: ProjectDefinitionDraft) {
    setComposerValue(
      `Draft a new ${draft.provider} project ${draft.kind} named ${draft.name}. Purpose: ${draft.description} Return the complete provider-compatible definition and its expected project path. Keep it focused and efficient, and wait for my approval before creating the file.`,
    );
    setProjectSetupOpen(false);
    setAppError(null);
  }

  function openManager(view: ManagerView) {
    whenGuardAllows(managerNavigationGuard.current?.(view), () => {
      setManagerView(view);
      setSettingsOpen(false);
      setProjectSetupOpen(false);
    });
  }

  async function handleWorkspaceModeChange(
    mode: WorkspaceMode,
  ): Promise<boolean> {
    if (mode === workspaceModeRef.current) return true;
    if (workspaceModeBusy || !workspaceModeReady) return false;
    if (!(await guardAllows(managerNavigationGuard.current?.()))) return false;
    if (mode === workspaceModeRef.current) return true;
    try {
      setWorkspaceModeBusy(true);
      setWorkspaceModeError(null);
      const accepted = await backend.setWorkspaceMode(mode);
      if (!isWorkspaceMode(accepted))
        throw new Error("Forge could not confirm the workspace change.");
      workspaceModeRef.current = accepted;
      setWorkspaceMode(accepted);
      setSettingsOpen(false);
      setProjectSetupOpen(false);
      setWorkflowDialogOpen(false);
      setSchedulerDialogOpen(false);
      setTeamRunDialogOpen(false);
      setLeadSpecialistsDialogOpen(false);
      setDecisionManagerOpen(false);
      setProfileManagerOpen(false);
      setAppError(null);
      if (accepted === "advanced" && simpleContentChanged.current) {
        simpleContentChanged.current = false;
        void handleRefreshProjectSetup();
      }
      return true;
    } catch (error) {
      setWorkspaceModeError(errorMessage(error));
      return false;
    } finally {
      setWorkspaceModeBusy(false);
    }
  }

  function handleOpenProjectSetup() {
    if (!selectedProjectId) return;
    const nextScreen = toggleWorkspaceDestination(
      activeWorkspaceScreen,
      "project-setup",
    );
    if (nextScreen === "workspace") {
      showWorkspaceScreen("workspace");
      return;
    }
    showWorkspaceScreen(nextScreen);
    if (!skillLibrary && !skillLibraryBusy) {
      void scanSkillLibrary(skillLibraryRoots, false).catch(() => undefined);
    }
  }

  async function handleMoveAskCodexHistory(
    entry: AskCodexHistorySummary,
    destinationProjectId: string,
  ) {
    const moved = await backend.moveAskCodexHistory(
      entry.id,
      entry.projectId,
      destinationProjectId,
    );
    setAskCodexHistory((current) =>
      current.map((item) =>
        item.id === moved.id ? { ...item, ...moved } : item,
      ),
    );
    if (entry.sessionId && selectedSessionIdRef.current === entry.sessionId) {
      runViewsBySessionRef.current.delete(entry.sessionId);
      setSelectedSessionId(null);
      selectedSessionIdRef.current = null;
      setActiveRunId(null);
      dispatchRunView({ type: "reset" });
    }
    try {
      if (selectedProjectId)
        setSessions(await backend.listSessions(selectedProjectId));
      await refreshRuntimeCapacity();
    } catch {
      setAppError(
        "The discussion moved successfully. Refresh the project to update its session list.",
      );
    }
    return moved;
  }

  async function handleAskCodexHistoryAgain(entry: AskCodexHistoryEntry) {
    if (!projects.some((project) => project.id === entry.projectId)) {
      throw new Error(
        `The original project ${entry.projectName} is no longer available. Copy the question to reuse it elsewhere.`,
      );
    }
    if (entry.projectId !== selectedProjectId) {
      const selected = await handleSelectProject(entry.projectId);
      if (!selected) {
        throw new Error(
          "Finish or cancel the active run before switching projects.",
        );
      }
    }
    setAskCodexReplay(entry);
    setProjectSetupOpen(true);
  }

  async function handleOpenAskCodexHistoryRun(entry: AskCodexHistoryEntry) {
    if (!entry.sessionId || !entry.runId) {
      throw new Error("The original Builder run is no longer available.");
    }
    if (!projects.some((project) => project.id === entry.projectId)) {
      throw new Error(
        `The original project ${entry.projectName} is no longer available.`,
      );
    }
    if (entry.projectId !== selectedProjectId) {
      const selected = await handleSelectProject(entry.projectId);
      if (!selected) {
        throw new Error(
          "Finish or cancel the active run before switching projects.",
        );
      }
    }
    const projectSessions = await backend.listSessions(entry.projectId);
    const session = projectSessions.find(
      (candidate) => candidate.id === entry.sessionId,
    );
    if (!session) {
      throw new Error(
        "The original session was deleted. The saved question and proposal remain available here.",
      );
    }
    setSessions(projectSessions);
    setAskCodexReplay(null);
    setProjectSetupOpen(false);
    await showSessionHistory(session);
  }

  async function handleRefreshContext() {
    if (!selectedProjectId || !selectedProfileId) return;
    try {
      setContextBusy(true);
      setContextError(null);
      const selection = await backend.refreshContextIndex(
        selectedProjectId,
        composerValue.trim(),
        selectedProfileId,
        repositoryEnvironment?.id ?? null,
      );
      setContextPreview(selection);
      setIndexedProjectId(selectedProjectId);
    } catch (error) {
      setContextError(errorMessage(error));
    } finally {
      setContextBusy(false);
    }
  }

  async function reloadDecisionsAndContext(
    projectId: string,
    profileId: string,
  ) {
    const [decisions, selection] = await Promise.all([
      backend.listProjectDecisions(projectId),
      backend.previewContext(
        projectId,
        composerValue.trim(),
        profileId,
        projectId === selectedProjectId
          ? (repositoryEnvironment?.id ?? null)
          : null,
      ),
    ]);
    setProjectDecisions(decisions);
    setContextPreview(selection);
  }

  async function handleSaveDecision(
    decisionId: string | null,
    category: DecisionCategory,
    summary: string,
  ): Promise<boolean> {
    if (!selectedProjectId || !selectedProfileId) return false;
    try {
      setDecisionBusy(true);
      setDecisionError(null);
      if (decisionId) {
        await backend.updateProjectDecision(decisionId, category, summary);
      } else {
        await backend.createProjectDecision(
          selectedProjectId,
          category,
          summary,
        );
      }
      await reloadDecisionsAndContext(selectedProjectId, selectedProfileId);
      return true;
    } catch (error) {
      setDecisionError(errorMessage(error));
      return false;
    } finally {
      setDecisionBusy(false);
    }
  }

  async function handleDecisionState(
    decisionId: string,
    decisionState: "active" | "archived",
  ) {
    if (!selectedProjectId || !selectedProfileId) return;
    try {
      setDecisionBusy(true);
      setDecisionError(null);
      await backend.setProjectDecisionState(decisionId, decisionState);
      await reloadDecisionsAndContext(selectedProjectId, selectedProfileId);
    } catch (error) {
      setDecisionError(errorMessage(error));
    } finally {
      setDecisionBusy(false);
    }
  }

  function handleSelectProfile(profileId: string) {
    if (runView.runState === "running" || compressionActive) return;
    setProfileError(null);
    setSelectedProfileId(profileId);
  }

  function handleSelectManagedProfile(profileId: string) {
    setProfileError(null);
    setSelectedManagedProfileId(profileId);
  }

  async function reloadAgentCatalog(
    projectId: string,
    preference: ProfileSelectionPreference = "preserve",
  ) {
    const requestId = ++agentCatalogRequestRef.current;
    const [profilesResult, libraryResult] = await Promise.allSettled([
      backend.listAgentProfiles(projectId),
      backend.listAgentLibrary(projectId),
    ]);
    const profiles =
      profilesResult.status === "fulfilled" ? profilesResult.value : [];
    const library =
      libraryResult.status === "fulfilled" ? libraryResult.value : [];
    if (
      selectedProjectIdRef.current === projectId &&
      requestId === agentCatalogRequestRef.current
    ) {
      if (profilesResult.status === "fulfilled") {
        setAgentProfiles(profiles);
        setProfilesProjectId(projectId);
        setProfileCatalogError(null);
        setSelectedProfileId((current) =>
          resolveLaunchProfileId(profiles, current, preference),
        );
      } else {
        setAgentProfiles([]);
        setProfilesProjectId(null);
        setSelectedProfileId(null);
        setProfileCatalogError(
          `CNERD could not load this project's agents. ${errorMessage(profilesResult.reason)}`,
        );
      }
      if (libraryResult.status === "fulfilled") {
        setAgentLibrary(library);
        setSelectedManagedProfileId((current) =>
          current && library.some((entry) => entry.profile.id === current)
            ? current
            : (library.find((entry) => entry.profile.state === "active")
                ?.profile.id ??
              library[0]?.profile.id ??
              profiles.find((profile) => profile.kind !== "standard-chat")
                ?.id ??
              null),
        );
      } else {
        setProfileError(
          `The CNERD Library could not be loaded. ${errorMessage(libraryResult.reason)}`,
        );
      }
    }
    const failures = [profilesResult, libraryResult]
      .filter(
        (result): result is PromiseRejectedResult =>
          result.status === "rejected",
      )
      .map((result) => errorMessage(result.reason));
    if (failures.length > 0) {
      throw new Error(failures.join(" "));
    }
    return { profiles, library };
  }

  function handleRetryAgentCatalog() {
    if (!selectedProjectId) return;
    setAgentProfiles([]);
    setProfilesProjectId(null);
    setSelectedProfileId(null);
    setProfileCatalogError(null);
    void reloadAgentCatalog(selectedProjectId, "default").catch(
      () => undefined,
    );
  }

  async function handleReloadAgentLibrary() {
    if (!selectedProjectId) return;
    try {
      setProfileBusy(true);
      setProfileError(null);
      const library = await backend.listAgentLibrary(selectedProjectId);
      setAgentLibrary(library);
      setSelectedManagedProfileId((current) =>
        current && library.some((entry) => entry.profile.id === current)
          ? current
          : (library.find((entry) => entry.profile.state === "active")?.profile
              .id ??
            library[0]?.profile.id ??
            null),
      );
    } catch (error) {
      setProfileError(
        `Could not load the CNERD Library. ${errorMessage(error)}`,
      );
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleSaveProfile(
    profileId: string,
    configuration: EditableProfileConfiguration,
  ): Promise<boolean> {
    if (!selectedProjectId) return false;
    if (!configuration.defaultExecutionTarget) {
      setProfileError("Select a provider before saving this agent profile.");
      return false;
    }
    try {
      setProfileBusy(true);
      setProfileError(null);
      const updated = await backend.updateAgentProfile(profileId, {
        ...configuration,
        defaultExecutionTarget: configuration.defaultExecutionTarget,
      });
      const [catalog, inventory] = await Promise.all([
        reloadAgentCatalog(selectedProjectId),
        backend.inspectProjectSetup(selectedProjectId),
      ]);
      const verified = findAgentInCatalog(catalog, profileId);
      if (!verified || verified.revision !== updated.revision) {
        throw new Error(
          "The agent update was written but could not be verified after reload. Refresh Agents before making more changes.",
        );
      }
      setProjectSetup(inventory);
      if (
        selectedProfileId === profileId &&
        catalog.profiles.some((profile) => profile.id === profileId)
      ) {
        setContextPreview(
          await backend.previewContext(
            selectedProjectId,
            composerValue.trim(),
            profileId,
            repositoryEnvironment?.id ?? null,
          ),
        );
      }
      return true;
    } catch (error) {
      setProfileError(errorMessage(error));
      return false;
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleCreateProfile(
    configuration: EditableProfileConfiguration,
  ): Promise<boolean> {
    if (!selectedProjectId) return false;
    if (!configuration.defaultExecutionTarget) {
      setProfileError("Select a provider before creating this agent profile.");
      return false;
    }
    try {
      setProfileBusy(true);
      setProfileError(null);
      const created = await backend.createAgentProfile(selectedProjectId, {
        ...configuration,
        defaultExecutionTarget: configuration.defaultExecutionTarget,
      });
      const [catalog, inventory] = await Promise.all([
        reloadAgentCatalog(selectedProjectId),
        backend.inspectProjectSetup(selectedProjectId),
      ]);
      const verified = findAgentInCatalog(catalog, created.id);
      if (!verified || verified.revision !== created.revision) {
        throw new Error(
          "The new agent was written but could not be verified in the CNERD Library. Refresh Agents before trying again.",
        );
      }
      setProjectSetup(inventory);
      setSelectedManagedProfileId(created.id);
      return true;
    } catch (error) {
      setProfileError(errorMessage(error));
      return false;
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleResetProfile(profileId: string) {
    if (!selectedProjectId) return;
    try {
      setProfileBusy(true);
      setProfileError(null);
      await backend.resetAgentProfile(profileId);
      await reloadAgentCatalog(selectedProjectId);
    } catch (error) {
      setProfileError(errorMessage(error));
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleSetProfileState(
    profileId: string,
    profileState: "active" | "archived",
  ) {
    if (!selectedProjectId) return;
    try {
      setProfileBusy(true);
      setProfileError(null);
      await backend.setAgentProfileState(profileId, profileState);
      const [catalog, inventory] = await Promise.all([
        reloadAgentCatalog(selectedProjectId),
        backend.inspectProjectSetup(selectedProjectId),
      ]);
      setProjectSetup(inventory);
      if (profileState === "archived" && selectedProfileId === profileId) {
        setSelectedProfileId(
          catalog.profiles.find((profile) => profile.isDefault)?.id ??
            catalog.profiles.find((profile) => profile.state === "active")
              ?.id ??
            null,
        );
      }
    } catch (error) {
      setProfileError(errorMessage(error));
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleDeleteProfile(profileId: string): Promise<boolean> {
    if (!selectedProjectId) return false;
    try {
      setProfileBusy(true);
      setProfileError(null);
      await backend.deleteAgentProfile(profileId);
      const [catalog, inventory] = await Promise.all([
        reloadAgentCatalog(selectedProjectId),
        backend.inspectProjectSetup(selectedProjectId),
      ]);
      if (findAgentInCatalog(catalog, profileId)) {
        throw new Error(
          "The selected agent still appears after deletion. No success was recorded; refresh Agents before retrying.",
        );
      }
      setProjectSetup(inventory);
      if (selectedProfileId === profileId) {
        setSelectedProfileId(
          catalog.profiles.find((profile) => profile.isDefault)?.id ??
            catalog.profiles.find((profile) => profile.state === "active")
              ?.id ??
            null,
        );
      }
      if (selectedManagedProfileId === profileId) {
        setSelectedManagedProfileId(
          catalog.library.find((entry) => entry.profile.state === "active")
            ?.profile.id ??
            catalog.library[0]?.profile.id ??
            catalog.profiles.find((profile) => profile.isDefault)?.id ??
            catalog.profiles.find((profile) => profile.state === "active")
              ?.id ??
            null,
        );
      }
      return true;
    } catch (error) {
      setProfileError(errorMessage(error));
      return false;
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleSetDefaultProfile(profileId: string) {
    if (!selectedProjectId) return;
    try {
      setProfileBusy(true);
      setProfileError(null);
      await backend.setDefaultAgentProfile(selectedProjectId, profileId);
      await reloadAgentCatalog(selectedProjectId);
      setSelectedProfileId(profileId);
      setSelectedManagedProfileId(profileId);
    } catch (error) {
      setProfileError(errorMessage(error));
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleSetAgentLink(profileId: string, linked: boolean) {
    if (!selectedProjectId) return;
    try {
      setProfileBusy(true);
      setProfileError(null);
      await backend.setAgentProfileLink(selectedProjectId, profileId, linked);
      const [catalog, inventory] = await Promise.all([
        reloadAgentCatalog(selectedProjectId),
        backend.inspectProjectSetup(selectedProjectId),
      ]);
      setProjectSetup(inventory);
      if (!linked && selectedProfileId === profileId) {
        setSelectedProfileId(
          catalog.profiles.find((profile) => profile.isDefault)?.id ??
            catalog.profiles.find((profile) => profile.state === "active")
              ?.id ??
            null,
        );
      }
      setSelectedManagedProfileId(profileId);
    } catch (error) {
      setProfileError(errorMessage(error));
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleCopyAgentToProject(
    profileId: string,
    replace: boolean,
    expectedFingerprint?: string | null,
    expectedRevision?: number | null,
    refreshAfter = true,
  ) {
    if (!selectedProjectId) return;
    try {
      setProfileBusy(true);
      setProfileError(null);
      await backend.copyAgentProfileToProject(
        selectedProjectId,
        profileId,
        replace,
        expectedFingerprint,
        expectedRevision,
      );
      if (refreshAfter) {
        const [catalog, inventory] = await Promise.all([
          reloadAgentCatalog(selectedProjectId),
          backend.inspectProjectSetup(selectedProjectId),
        ]);
        setProjectSetup(inventory);
        setSelectedProfileId(
          catalog.profiles.find((profile) => profile.id === profileId)?.id ??
            profileId,
        );
        setSelectedManagedProfileId(profileId);
      }
    } catch (error) {
      setProfileError(errorMessage(error));
      throw error;
    } finally {
      setProfileBusy(false);
    }
  }

  async function handleMaterializeLinkedAgent(profileId: string) {
    if (!selectedProjectId) return;
    try {
      setProfileBusy(true);
      setProfileError(null);
      await backend.materializeLinkedProjectAgent(selectedProjectId, profileId);
      const [, inventory] = await Promise.all([
        reloadAgentCatalog(selectedProjectId),
        backend.inspectProjectSetup(selectedProjectId),
      ]);
      setProjectSetup(inventory);
      setSelectedProfileId(profileId);
      setSelectedManagedProfileId(profileId);
    } catch (error) {
      setProfileError(errorMessage(error));
      throw error;
    } finally {
      setProfileBusy(false);
    }
  }

  function replaceWorkflow(updated: DeliveryWorkflow) {
    setDeliveryWorkflows((current) => [
      updated,
      ...current.filter((workflow) => workflow.id !== updated.id),
    ]);
  }

  function replaceSchedule(updated: ScheduledWorkflow) {
    setScheduledWorkflows((current) => [
      updated,
      ...current.filter((schedule) => schedule.id !== updated.id),
    ]);
  }

  function handleOpenScheduler() {
    if (!selectedProjectId) return;
    const nextScreen = toggleWorkspaceDestination(
      activeWorkspaceScreen,
      "scheduler",
    );
    if (nextScreen === "workspace") {
      if (schedulerBusy) return;
      setSchedulerError(null);
      showWorkspaceScreen("workspace");
      return;
    }
    setSchedulerError(null);
    void loadCollaborationDetails(selectedProjectId).catch((error) =>
      setSchedulerError(errorMessage(error)),
    );
    showWorkspaceScreen(nextScreen);
  }

  async function handleCreateSchedule(
    input: ScheduleCreateInput,
  ): Promise<boolean> {
    if (!selectedProjectId) return false;
    try {
      setSchedulerBusy(true);
      setSchedulerError(null);
      const schedule = await backend.createScheduledWorkflow(
        selectedProjectId,
        input,
      );
      replaceSchedule(schedule);
      return true;
    } catch (error) {
      setSchedulerError(errorMessage(error));
      return false;
    } finally {
      setSchedulerBusy(false);
    }
  }

  async function handleSetScheduleState(
    schedule: ScheduledWorkflow,
    state: "active" | "paused",
  ) {
    try {
      setSchedulerBusy(true);
      setSchedulerError(null);
      replaceSchedule(
        await backend.setScheduledWorkflowState(schedule.id, state),
      );
    } catch (error) {
      setSchedulerError(errorMessage(error));
    } finally {
      setSchedulerBusy(false);
    }
  }

  async function handleRunScheduleNow(schedule: ScheduledWorkflow) {
    try {
      setSchedulerBusy(true);
      setSchedulerError(null);
      replaceSchedule(await backend.enqueueScheduledWorkflowNow(schedule.id));
    } catch (error) {
      setSchedulerError(errorMessage(error));
    } finally {
      setSchedulerBusy(false);
    }
  }

  async function handleSkipScheduledRun(run: ScheduledWorkflowRun) {
    if (!selectedProjectId) return;
    try {
      setSchedulerBusy(true);
      setSchedulerError(null);
      await backend.skipScheduledWorkflowRun(run.id);
      await reloadSchedules(selectedProjectId);
    } catch (error) {
      setSchedulerError(errorMessage(error));
    } finally {
      setSchedulerBusy(false);
    }
  }

  async function handleDispatchScheduledRun(
    _schedule: ScheduledWorkflow,
    run: ScheduledWorkflowRun,
  ) {
    if (!selectedProjectId) return;
    try {
      setSchedulerBusy(true);
      setSchedulerError(null);
      const dispatch = await backend.dispatchScheduledWorkflowRun(run.id);
      replaceWorkflow(dispatch.workflow);
      await reloadSchedules(selectedProjectId);
      setSchedulerDialogOpen(false);
      setWorkflowError(null);
      setWorkflowDialogOpen(true);
    } catch (error) {
      setSchedulerError(errorMessage(error));
    } finally {
      setSchedulerBusy(false);
    }
  }

  async function handleRefreshScheduler() {
    if (!selectedProjectId) return;
    try {
      setSchedulerRefreshing(true);
      setSchedulerError(null);
      setScheduledWorkflows(await backend.refreshScheduler(selectedProjectId));
    } catch (error) {
      setSchedulerError(errorMessage(error));
    } finally {
      setSchedulerRefreshing(false);
    }
  }

  function handleOpenWorkflow() {
    if (!selectedProjectId) return;
    const nextScreen = toggleWorkspaceDestination(
      activeWorkspaceScreen,
      "workflow",
    );
    if (nextScreen === "workspace") {
      if (workflowBusy) return;
      setWorkflowError(null);
      showWorkspaceScreen("workspace");
      return;
    }
    setWorkflowError(null);
    setFocusedDiscussionId(null);
    setFocusedDiscussionArtifactId(null);
    setDiscussionInitialView("details");
    void loadCollaborationDetails(selectedProjectId).catch((error) =>
      setWorkflowError(errorMessage(error)),
    );
    showWorkspaceScreen(nextScreen);
  }

  async function handleCreateWorkflow(
    objective: string,
    retryLimit: number,
    environmentId?: string | null,
  ): Promise<boolean> {
    if (!selectedProjectId) return false;
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      const workflow = await backend.createDeliveryWorkflow(
        selectedProjectId,
        objective,
        retryLimit,
        environmentId,
      );
      replaceWorkflow(workflow);
      return true;
    } catch (error) {
      setWorkflowError(errorMessage(error));
      return false;
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function handleSelectCollaborationFinalizer(
    runId: string,
    participantId: string,
  ) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      const run = await backend.selectCollaborationFinalizer(
        runId,
        participantId,
      );
      setCollaborationRuns((current) =>
        current.map((candidate) => (candidate.id === run.id ? run : candidate)),
      );
    } catch (error) {
      setWorkflowError(errorMessage(error));
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function handleSelectCollaborationWriter(
    runId: string,
    participantId: string,
  ) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      const run = await backend.selectCollaborationWriter(runId, participantId);
      setCollaborationRuns((current) =>
        current.map((candidate) => (candidate.id === run.id ? run : candidate)),
      );
    } catch (error) {
      setWorkflowError(errorMessage(error));
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function handleRetryCollaborationParticipant(
    runId: string,
    participantId: string,
  ) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      const run = await backend.retryCollaborationParticipant(
        runId,
        participantId,
      );
      setCollaborationRuns((current) =>
        current.map((candidate) => (candidate.id === run.id ? run : candidate)),
      );
    } catch (error) {
      setWorkflowError(errorMessage(error));
    } finally {
      setWorkflowBusy(false);
    }
  }

  function handleOpenCollaborationSession(sessionId: string) {
    const session = sessions.find((candidate) => candidate.id === sessionId);
    if (!session) return;
    showWorkspaceScreen("workspace");
    void showSessionHistory(session).catch((error) =>
      setAppError(errorMessage(error)),
    );
  }

  async function handleStartWorkflowStep(step: WorkflowStep) {
    if (!selectedProjectId) return;
    await startWorkflowStepWithCleanup(step, selectedProjectId);
  }

  async function startWorkflowStepWithCleanup(
    step: WorkflowStep,
    projectId: string,
    workflowOverride?: DeliveryWorkflow,
  ) {
    const workflow =
      workflowOverride ??
      deliveryWorkflows.find((candidate) => candidate.id === step.workflowId);
    const previousStep = workflow?.steps.find(
      (candidate) =>
        candidate.position === step.position - 1 &&
        candidate.state === "completed" &&
        candidate.sessionId,
    );
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      let capacity = await refreshRuntimeCapacity();
      const completedRuntime = previousStep?.sessionId
        ? capacity.liveSessions.find(
            (runtime) =>
              runtime.sessionId === previousStep.sessionId &&
              runtime.state === "ready",
          )
        : null;
      if (completedRuntime) {
        capacity = await refreshRuntimeCapacity(() =>
          backend.closeRuntimeSession(completedRuntime.sessionId),
        );
        runViewsBySessionRef.current.delete(completedRuntime.sessionId);
        // A closed runtime runs nothing; its run has ended.
        liveRunBySessionRef.current.delete(completedRuntime.sessionId);
        if (selectedSessionIdRef.current === completedRuntime.sessionId) {
          setSelectedSessionId(null);
          selectedSessionIdRef.current = null;
          setActiveRunId(null);
          dispatchRunView({ type: "reset" });
        }
        await loadProjectSessions(projectId, false);
      }

      const request: CapacityRequest = {
        kind: "workflow",
        projectId,
        step,
      };
      if (capacity.liveSessions.length >= capacity.maxLiveSessions) {
        setCapacityError(null);
        setCapacityRequest(request);
        return;
      }
    } catch (error) {
      const message = errorMessage(error);
      setWorkflowError(message);
      setAppError(message);
      return;
    } finally {
      setWorkflowBusy(false);
    }
    await startWorkflowStepNow(step, projectId);
  }

  startWorkflowStepWithCleanupRef.current = startWorkflowStepWithCleanup;

  async function handleWorkflowAutoContinueChange(
    step: WorkflowStep,
    enabled: boolean,
  ) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      if (step.sessionId) {
        autoContinueFailedSessionsRef.current.delete(step.sessionId);
      }
      replaceWorkflow(
        await backend.setWorkflowStepAutoContinue(step.id, enabled),
      );
    } catch (error) {
      setWorkflowError(errorMessage(error));
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function startWorkflowStepNow(step: WorkflowStep, projectId: string) {
    try {
      setWorking(true);
      setWorkflowBusy(true);
      setWorkflowError(null);
      setAppError(null);
      const launch = await backend.prepareWorkflowStep(step.id);
      const runtime = await backend.startWorkflowStepSession(step.id);
      await refreshRuntimeCapacity();
      const startedView = runViewReducer(initialRunViewState, {
        type: "start",
        prompt: launch.prompt,
        rootThreadId: runtime.providerSessionRef,
      });
      const submission = beginRunSubmission(runtime.sessionId, startedView);
      let dispatch: Awaited<ReturnType<typeof backend.sendTask>>;
      try {
        setSelectedSessionId(runtime.sessionId);
        selectedSessionIdRef.current = runtime.sessionId;
        activeRunIdRef.current = null;
        setActiveRunId(null);
        setLatestCompression(null);
        setCompactionPending(false);
        setActiveContextAudit(null);
        dispatchRunView({ type: "replace", state: startedView });
        dispatch = await backend.sendTask(runtime.sessionId, launch.prompt);
        const accumulatedView = adoptSubmittedRun(
          runtime.sessionId,
          submission,
          dispatch.run.id,
        );
        if (selectedSessionIdRef.current === runtime.sessionId) {
          activeRunIdRef.current = dispatch.run.id;
          setActiveRunId(dispatch.run.id);
          dispatchRunView({ type: "replace", state: accumulatedView });
        }
      } finally {
        abandonRunSubmission(runtime.sessionId, submission);
      }
      setActiveContextAudit(dispatch.contextAudit);
      setEfficiencyReceipts(
        await backend.getEfficiencyReceipts(
          projectId,
          runtime.sessionId,
          dispatch.run.id,
        ),
      );
      const workflow = await backend.attachWorkflowRun(
        step.id,
        dispatch.run.id,
      );
      replaceWorkflow(workflow);
      await loadProjectSessions(projectId, false);
      setWorkflowDialogOpen(false);
    } catch (error) {
      const message = errorMessage(error);
      const request: CapacityRequest = { kind: "workflow", projectId, step };
      if (!(await showCapacityManagerIfBlocked(request))) {
        setWorkflowError(message);
        setAppError(message);
        dispatchRunView({
          type: "events",
          events: [{ type: "run.failed", message }],
        });
      }
    } finally {
      setWorking(false);
      setWorkflowBusy(false);
    }
  }

  async function handleApproveWorkflowStep(
    step: WorkflowStep,
    handoff: string,
  ): Promise<boolean> {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      const workflow = await backend.approveWorkflowCheckpoint(
        step.id,
        handoff,
      );
      replaceWorkflow(workflow);
      if (selectedProjectId && workflow.state === "completed") {
        setScheduledWorkflows(
          await backend.refreshScheduler(selectedProjectId),
        );
      }
      return true;
    } catch (error) {
      setWorkflowError(errorMessage(error));
      return false;
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function handleRetryWorkflowStep(step: WorkflowStep) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      const workflow = await backend.retryWorkflowStep(step.id);
      replaceWorkflow(workflow);
    } catch (error) {
      setWorkflowError(errorMessage(error));
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function handleCancelWorkflow(workflow: DeliveryWorkflow) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      const cancelled = await backend.cancelDeliveryWorkflow(workflow.id);
      replaceWorkflow(cancelled);
      if (selectedProjectId) {
        setScheduledWorkflows(
          await backend.refreshScheduler(selectedProjectId),
        );
      }
    } catch (error) {
      setWorkflowError(errorMessage(error));
    } finally {
      setWorkflowBusy(false);
    }
  }

  async function handleDeleteWorkflow(workflow: DeliveryWorkflow) {
    try {
      setWorkflowBusy(true);
      setWorkflowError(null);
      await backend.deleteDeliveryWorkflow(workflow.id);
      setDeliveryWorkflows((current) =>
        current.filter((candidate) => candidate.id !== workflow.id),
      );
      if (selectedProjectId) {
        setScheduledWorkflows(
          await backend.refreshScheduler(selectedProjectId),
        );
      }
    } catch (error) {
      setWorkflowError(errorMessage(error));
    } finally {
      setWorkflowBusy(false);
    }
  }

  function handleOpenProfileManager() {
    if (!selectedProjectId) return;
    setDecisionManagerOpen(false);
    setSettingsOpen(false);
    setProjectSetupOpen(true);
    setWorkflowDialogOpen(false);
    setSchedulerDialogOpen(false);
    setProfileError(null);
    setProfileManagerOpen(false);
  }

  function handleOpenSettings() {
    const nextScreen = toggleWorkspaceDestination(
      activeWorkspaceScreen,
      "settings",
    );
    if (nextScreen === "workspace") {
      handleCloseSettings();
      return;
    }
    setSettingsInitialView("runtime-providers");
    setProviderError(null);
    showWorkspaceScreen(nextScreen);
  }

  function handleCloseSettings() {
    if (providerBusy || localControlBusy || projectMemoryBusy) return;
    setProviderError(null);
    setLocalControlError(null);
    setSettingsOpen(false);
  }

  async function handleEnableProjectMemory() {
    if (!selectedProjectId) return;
    try {
      setProjectMemoryBusy(true);
      setProjectMemoryError(null);
      setProjectMemoryStatus(
        await backend.enableProjectMemory(selectedProjectId),
      );
    } catch (error) {
      setProjectMemoryError(errorMessage(error));
    } finally {
      setProjectMemoryBusy(false);
    }
  }

  async function handleDisableProjectMemory() {
    if (!selectedProjectId) return;
    try {
      setProjectMemoryBusy(true);
      setProjectMemoryError(null);
      setProjectMemoryStatus(
        await backend.disableProjectMemory(selectedProjectId),
      );
    } catch (error) {
      setProjectMemoryError(errorMessage(error));
    } finally {
      setProjectMemoryBusy(false);
    }
  }

  async function handlePublishProjectDiscussions() {
    if (!selectedProjectId) return;
    try {
      setProjectMemoryBusy(true);
      setProjectMemoryError(null);
      const result = await backend.publishProjectDiscussions(selectedProjectId);
      const [status, discussions] = await Promise.all([
        backend.getProjectMemoryStatus(selectedProjectId),
        backend.listDiscussionSummaries(selectedProjectId),
      ]);
      setProjectMemoryStatus(status);
      setDiscussionSummaries(discussions);
      if (result.failedRunIds.length > 0) {
        setProjectMemoryError(
          `${result.synced} saved; retry ${result.failedRunIds.length} Discussion${result.failedRunIds.length === 1 ? "" : "s"}.`,
        );
      }
    } catch (error) {
      setProjectMemoryError(errorMessage(error));
    } finally {
      setProjectMemoryBusy(false);
    }
  }

  async function handleRemoveProjectMemory(
    confirmation: string,
  ): Promise<boolean> {
    if (!selectedProjectId) return false;
    try {
      setProjectMemoryBusy(true);
      setProjectMemoryError(null);
      await backend.removePortableProjectRecord(
        selectedProjectId,
        confirmation,
      );
      setProjectMemoryStatus(
        await backend.getProjectMemoryStatus(selectedProjectId),
      );
      return true;
    } catch (error) {
      setProjectMemoryError(errorMessage(error));
      return false;
    } finally {
      setProjectMemoryBusy(false);
    }
  }

  async function handleSetMachineCeiling(ceiling: SandboxLevel) {
    setLocalControlBusy(true);
    setLocalControlError(null);
    try {
      setMachinePermissionState(
        await backend.setMachinePermissionCeiling(ceiling),
      );
    } catch (error) {
      setLocalControlError(errorMessage(error));
    } finally {
      setLocalControlBusy(false);
    }
  }

  async function handleCreateEnvironment(name: string) {
    if (!selectedProjectId) return;
    setLocalControlBusy(true);
    setLocalControlError(null);
    try {
      await backend.createManagedEnvironment(selectedProjectId, name);
      setProjectEnvironments(
        await backend.listProjectEnvironments(selectedProjectId),
      );
    } catch (error) {
      setLocalControlError(errorMessage(error));
    } finally {
      setLocalControlBusy(false);
    }
  }

  async function handleArchiveEnvironment(environment: Environment) {
    if (
      !(await confirmAction(
        `Archive “${environment.name}”? New sessions will no longer launch in this worktree.`,
      ))
    ) {
      return;
    }
    setLocalControlBusy(true);
    setLocalControlError(null);
    try {
      await backend.archiveEnvironment(environment.id);
      if (selectedProjectId) {
        setProjectEnvironments(
          await backend.listProjectEnvironments(selectedProjectId),
        );
      }
    } catch (error) {
      setLocalControlError(errorMessage(error));
    } finally {
      setLocalControlBusy(false);
    }
  }

  async function handleRemoveEnvironment(environment: Environment) {
    if (!selectedProjectId) return;
    if (
      !(await confirmAction(
        `Remove the clean worktree “${environment.name}”? Its Git branch and CNERD history will be retained.`,
      ))
    ) {
      return;
    }
    setLocalControlBusy(true);
    setLocalControlError(null);
    try {
      await backend.removeManagedEnvironment(selectedProjectId, environment.id);
      setProjectEnvironments(
        await backend.listProjectEnvironments(selectedProjectId),
      );
    } catch (error) {
      setLocalControlError(errorMessage(error));
    } finally {
      setLocalControlBusy(false);
    }
  }

  async function handleReconcileEnvironments() {
    if (!selectedProjectId) return;
    setLocalControlBusy(true);
    setLocalControlError(null);
    try {
      setProjectEnvironments(
        await backend.reconcileProjectEnvironments(selectedProjectId),
      );
    } catch (error) {
      setLocalControlError(errorMessage(error));
    } finally {
      setLocalControlBusy(false);
    }
  }

  async function handleInstallCli() {
    const directory = await openDialog({
      title: "Choose a directory for the cnerd command",
      directory: true,
      multiple: false,
    });
    if (typeof directory !== "string") return;
    setLocalControlBusy(true);
    setLocalControlError(null);
    try {
      setCliInstallStatus(await backend.installCli(directory));
    } catch (error) {
      setLocalControlError(errorMessage(error));
    } finally {
      setLocalControlBusy(false);
    }
  }

  async function handleRemoveCli() {
    if (
      !(await confirmAction(
        "Remove the CNERD CLI installed by this application?",
      ))
    ) {
      return;
    }
    setLocalControlBusy(true);
    setLocalControlError(null);
    try {
      setCliInstallStatus(await backend.removeCli());
    } catch (error) {
      setLocalControlError(errorMessage(error));
    } finally {
      setLocalControlBusy(false);
    }
  }

  function handleOpenApproval() {
    if (!runView.pendingApproval) return;
    if (workspaceModeRef.current === "manager") {
      void handleWorkspaceModeChange("advanced").then((changed) => {
        if (!changed) return;
        if (narrowWorkspace) setCompactPane("right");
        else setRightPaneOpen(true);
        setInspectorMode("run");
        setApprovalFocusRequest((request) => request + 1);
      });
      return;
    }
    if (
      activeWorkspaceScreen === "workspace" &&
      rightPaneVisible &&
      inspectorMode === "run"
    ) {
      if (narrowWorkspace) setCompactPane(null);
      else setRightPaneOpen(false);
      return;
    }
    setAskCodexReplay(null);
    showWorkspaceScreen("workspace");
    if (narrowWorkspace) setCompactPane("right");
    else setRightPaneOpen(true);
    setInspectorMode("run");
    setApprovalFocusRequest((request) => request + 1);
  }

  async function handleSetDefaultProvider(providerId: string) {
    if (!selectedProjectId) return;
    try {
      setProviderBusy(true);
      setProviderError(null);
      const project = await backend.setProjectDefaultProvider(
        selectedProjectId,
        providerId,
      );
      setProjects((current) =>
        current.map((item) => (item.id === project.id ? project : item)),
      );
    } catch (error) {
      setProviderError(errorMessage(error));
    } finally {
      setProviderBusy(false);
    }
  }

  async function handleSaveAnthropicPlatformKey(
    apiKey: string,
  ): Promise<boolean> {
    try {
      setProviderBusy(true);
      setProviderError(null);
      await backend.saveAnthropicPlatformKey(apiKey);
      setProviderConnections(await backend.listProviderConnections());
      return true;
    } catch (error) {
      setProviderError(errorMessage(error));
      return false;
    } finally {
      setProviderBusy(false);
    }
  }

  async function handleDeleteAnthropicPlatformKey(): Promise<boolean> {
    try {
      setProviderBusy(true);
      setProviderError(null);
      await backend.deleteAnthropicPlatformKey();
      setProviderConnections(await backend.listProviderConnections());
      return true;
    } catch (error) {
      setProviderError(errorMessage(error));
      return false;
    } finally {
      setProviderBusy(false);
    }
  }

  async function handleTestProviderConnection(
    connectionId: string,
    apiKey?: string,
    baseUrl?: string,
  ) {
    try {
      setProviderError(null);
      const testedConnection = await backend.testProviderConnection(
        connectionId,
        apiKey ?? null,
        baseUrl ?? null,
      );
      setProviderConnections((current) =>
        current.map((connection) =>
          connection.id === testedConnection.id ? testedConnection : connection,
        ),
      );
    } catch (error) {
      setProviderError(errorMessage(error));
    }
  }

  async function handleSaveOpenAICompatibleConnection(
    connectionId: string | null,
    name: string,
    baseUrl: string,
  ): Promise<boolean> {
    try {
      setProviderBusy(true);
      setProviderError(null);
      const saved = await backend.saveOpenAICompatibleConnection(
        connectionId,
        name,
        baseUrl,
      );
      setProviderConnections(await backend.listProviderConnections());
      await loadModelCatalog("openai-compatible", saved.id);
      return true;
    } catch (error) {
      setProviderError(errorMessage(error));
      return false;
    } finally {
      setProviderBusy(false);
    }
  }

  async function handleStartClaudeCliLogin() {
    try {
      setProviderError(null);
      const connection = await backend.startClaudeCliLogin();
      setProviderConnections((current) =>
        current.map((item) => (item.id === connection.id ? connection : item)),
      );
    } catch (error) {
      setProviderError(errorMessage(error));
    }
  }

  async function handleStartSession(profileId = selectedProfileId) {
    if (
      selectedProject &&
      (selectedProject.setupState ?? "ready") !== "ready"
    ) {
      if (selectedProject) {
        setDeferredSetupProjects((current) => {
          const next = new Set(current);
          next.delete(selectedProject.id);
          return next;
        });
      }
      return;
    }
    if (
      !selectedProjectId ||
      !profileId ||
      compressionActive ||
      agentCatalogStatus !== "ready"
    ) {
      return;
    }
    const profile = agentProfiles.find(
      (candidate) =>
        candidate.id === profileId &&
        candidate.projectId === selectedProjectId &&
        candidate.state === "active",
    );
    if (!profile) {
      setProfilesProjectId(null);
      setSelectedProfileId(null);
      setProfileCatalogError(
        "The selected agent is no longer active in this project. Reload the project agents before starting a session.",
      );
      return;
    }
    if (profile.kind === "standard-chat") {
      await startSessionNow(profile.id, selectedProjectId);
      return;
    }
    setSelectedProfileId(profileId);
    setLaunchInitialMode("single");
    setTeamRunError(null);
    setTeamRunDialogOpen(true);
  }

  function handleProjectGroupApplied(project: Project) {
    setProjects((current) =>
      current.map((candidate) =>
        candidate.id === project.id ? project : candidate,
      ),
    );
    setDeferredSetupProjects((current) => {
      const next = new Set(current);
      next.delete(project.id);
      return next;
    });
    if (selectedProjectIdRef.current === project.id) {
      projectRecommendationRequestRef.current += 1;
      setProjectRecommendations(null);
      setProjectRecommendationsError(null);
      setAgentProfiles([]);
      setProfilesProjectId(null);
      setSelectedProfileId(null);
      setProfileCatalogError(null);
    }
    void reloadAgentCatalog(project.id, "default").catch(() => undefined);
    void refreshProjectSetupAndLibrary(project.id);
  }

  async function startSessionNow(
    profileId: string,
    projectId: string,
    executionTarget?: AgentExecutionTarget,
    approvalPolicy: "manual" | "yolo" = "manual",
    environmentId: string | null = null,
    blockedRequest?: CapacityRequest,
  ): Promise<SessionStartOutcome> {
    let runtime: RuntimeSession;
    try {
      setStartingSession(true);
      setWorking(true);
      setAppError(null);
      runtime = await backend.startSession(
        projectId,
        profileId,
        executionTarget ?? null,
        environmentId,
        approvalPolicy === "yolo" ? "auto_safe" : "manual",
      );
    } catch (error) {
      const request: CapacityRequest = blockedRequest ?? {
        kind: "start",
        projectId,
        profileId,
        executionTarget,
        approvalPolicy,
        environmentId,
      };
      if (await showCapacityManagerIfBlocked(request)) {
        setStartingSession(false);
        setWorking(false);
        return { kind: "capacity_blocked" };
      }
      const message = errorMessage(error);
      setAppError(message);
      setStartingSession(false);
      setWorking(false);
      return isUncertainLaunchError(message)
        ? { kind: "uncertain", message }
        : { kind: "failed", message };
    }

    if (selectedProjectIdRef.current === projectId) {
      setSelectedProfileId(profileId);
      setSelectedSessionId(runtime.sessionId);
      selectedSessionIdRef.current = runtime.sessionId;
      setActiveRunId(null);
      setLatestCompression(null);
      setCompactionPending(false);
      setActiveContextAudit(null);
      dispatchRunView({ type: "reset" });
    }

    const refreshFailures: string[] = [];
    const refreshes = await Promise.allSettled([
      refreshRuntimeCapacity(),
      backend.getEfficiencyReceipts(projectId, runtime.sessionId, null),
      selectedProjectIdRef.current === projectId
        ? loadProjectSessions(projectId, false)
        : backend.listSessions(projectId).then(() => undefined),
    ]);
    const [capacityResult, receiptsResult] = refreshes;
    if (capacityResult.status === "rejected") {
      refreshFailures.push("runtime capacity");
    }
    if (
      receiptsResult.status === "fulfilled" &&
      selectedProjectIdRef.current === projectId
    ) {
      setEfficiencyReceipts(receiptsResult.value);
    } else if (receiptsResult.status === "rejected") {
      refreshFailures.push("usage receipts");
    }
    if (refreshes[2].status === "rejected") {
      refreshFailures.push("session history");
    }
    const warning =
      refreshFailures.length > 0
        ? `Session started, but ${refreshFailures.join(", ")} could not be refreshed.`
        : undefined;
    if (warning) setAppError(warning);
    setStartingSession(false);
    setWorking(false);
    return { kind: "started", runtime, warning };
  }

  /**
   * Starts routing a session's new run to `startedView` until dispatch
   * returns its run id. The session's earlier runs are recorded, so a late
   * event of one of them never lands on the new view.
   */
  function beginRunSubmission(
    sessionId: string,
    startedView: RunViewState,
  ): PendingSubmission {
    const priorRunIds = new Set<string>();
    for (const [runId, owner] of runSessionRef.current) {
      if (owner === sessionId) priorRunIds.add(runId);
    }
    const previousLiveRunId = liveRunBySessionRef.current.get(sessionId);
    if (previousLiveRunId) priorRunIds.add(previousLiveRunId);
    const submission: PendingSubmission = {
      view: startedView,
      startedView,
      runId: null,
      priorRunIds,
      finished: false,
    };
    pendingSubmissionBySessionRef.current.set(sessionId, submission);
    taskSubmissionsBySessionRef.current.set(
      sessionId,
      (taskSubmissionsBySessionRef.current.get(sessionId) ?? 0) + 1,
    );
    runOwnershipGenerationRef.current += 1;
    liveRunBySessionRef.current.delete(sessionId);
    runViewsBySessionRef.current.set(sessionId, startedView);
    return submission;
  }

  /**
   * Makes the submission's accumulated view the complete view of its run and
   * stops pending routing. Returns that view.
   */
  function adoptSubmittedRun(
    sessionId: string,
    submission: PendingSubmission,
    runId: string,
  ): RunViewState {
    runOwnershipGenerationRef.current += 1;
    if (pendingSubmissionBySessionRef.current.get(sessionId) === submission) {
      pendingSubmissionBySessionRef.current.delete(sessionId);
    }
    // Events are routed to the submission only for its own run. Should they
    // have shown another run, that run keeps them as an incomplete view.
    const ownsEvents = submission.runId === null || submission.runId === runId;
    if (!ownsEvents && submission.runId) {
      headlessRunViewsRef.current.set(submission.runId, submission.view);
      runSessionRef.current.set(submission.runId, sessionId);
    }
    const view = ownsEvents ? submission.view : submission.startedView;
    if (ownsEvents && submission.finished) {
      rememberEndedRun(endedRunIdsRef.current, runId);
    } else if (!endedRunIdsRef.current.has(runId)) {
      liveRunBySessionRef.current.set(sessionId, runId);
    }
    // Events for this run that were routed elsewhere while another run id was
    // learned are not in `view`; history holds them.
    const missedEvents =
      !ownsEvents &&
      (headlessRunViewsRef.current.has(runId) ||
        endedRunIdsRef.current.has(runId));
    runViewsByRunRef.current.set(runId, view);
    headlessRunViewsRef.current.delete(runId);
    runSessionRef.current.set(runId, sessionId);
    runViewsBySessionRef.current.set(sessionId, view);
    pruneRunViews(runViewCachesRef.current, activeRunIdRef.current, runId);
    // Reloading selects the session, so only do it for the one on screen;
    // any other session loads its history when it is opened.
    if (missedEvents && selectedSessionIdRef.current === sessionId) {
      reloadSessionHistoryRef.current(sessionId);
    }
    return view;
  }

  /** Ends pending routing for a submission that has no run. */
  function abandonRunSubmission(
    sessionId: string,
    submission: PendingSubmission,
  ) {
    if (pendingSubmissionBySessionRef.current.get(sessionId) === submission) {
      runOwnershipGenerationRef.current += 1;
      pendingSubmissionBySessionRef.current.delete(sessionId);
    }
  }

  async function submitTaskToSession(
    projectId: string,
    runtime: RuntimeSession,
    snapshot: FirstTaskSnapshot,
  ): Promise<TaskSubmitOutcome> {
    const sessionId = runtime.sessionId;
    if (pendingSubmissionBySessionRef.current.has(sessionId)) {
      return {
        kind: "failed",
        sessionId,
        message: "A task submission is already pending for this session.",
      };
    }
    const startedView = runViewReducer(initialRunViewState, {
      type: "start",
      prompt: snapshot.prompt,
      attachments: snapshot.attachments,
      rootThreadId: runtime.providerSessionRef,
    });
    const submission = beginRunSubmission(sessionId, startedView);
    if (selectedProjectIdRef.current === projectId) {
      setSelectedSessionId(sessionId);
      selectedSessionIdRef.current = sessionId;
      activeRunIdRef.current = null;
      setActiveRunId(null);
      dispatchRunView({
        type: "start",
        prompt: snapshot.prompt,
        attachments: snapshot.attachments,
        rootThreadId: runtime.providerSessionRef,
      });
    }
    try {
      const useWebResearch =
        snapshot.webResearchEnabled &&
        runtime.providerId !== "openai-compatible";
      const dispatch = await backend.sendTask(
        sessionId,
        snapshot.prompt,
        snapshot.attachments.map((attachment) => attachment.path),
        snapshot.routingOverride,
        snapshot.checkSkills,
        snapshot.previewSkillNames,
        useWebResearch ? "live" : "disabled",
      );
      const accumulatedView = adoptSubmittedRun(
        sessionId,
        submission,
        dispatch.run.id,
      );
      if (
        selectedProjectIdRef.current === projectId &&
        selectedSessionIdRef.current === sessionId
      ) {
        setTranscriptTurns((current) => {
          const turn = {
            runId: dispatch.run.id,
            startedAt: dispatch.run.startedAt,
            endedAt: dispatch.run.endedAt,
            providerTurnId: null,
            submittedSkills: dispatch.run.appliedSkills ?? [],
            webResearchEnabled: dispatch.run.webResearchMode === "live",
            contextAudit: dispatch.contextAudit,
            view: accumulatedView,
          };
          return current.some(
            (candidate) => candidate.runId === dispatch.run.id,
          )
            ? current.map((candidate) =>
                candidate.runId === dispatch.run.id ? turn : candidate,
              )
            : [...current, turn];
        });
      }
      if (
        selectedProjectIdRef.current === projectId &&
        selectedSessionIdRef.current === sessionId
      ) {
        activeRunIdRef.current = dispatch.run.id;
        setActiveRunId(dispatch.run.id);
        setActiveContextAudit(dispatch.contextAudit);
        dispatchRunView({ type: "replace", state: accumulatedView });
        setSubmittedSkills(dispatch.run.appliedSkills ?? []);
        setSubmittedWebResearchEnabled(dispatch.run.webResearchMode === "live");
      }
      try {
        const receipts = await backend.getEfficiencyReceipts(
          projectId,
          sessionId,
          dispatch.run.id,
        );
        if (selectedProjectIdRef.current === projectId) {
          setEfficiencyReceipts(receipts);
        }
        return { kind: "accepted", runId: dispatch.run.id };
      } catch {
        const warning =
          "Task started, but its usage receipts could not be refreshed.";
        if (selectedProjectIdRef.current === projectId) setAppError(warning);
        return { kind: "accepted", runId: dispatch.run.id, warning };
      }
    } catch (error) {
      const message = errorMessage(error);
      const failedView = runViewReducer(submission.view, {
        type: "events",
        events: [{ type: "run.failed", message }],
      });
      runViewsBySessionRef.current.set(sessionId, failedView);
      if (
        selectedProjectIdRef.current === projectId &&
        selectedSessionIdRef.current === sessionId
      ) {
        dispatchRunView({ type: "replace", state: failedView });
        setAppError(message);
      }
      return isUncertainLaunchError(message)
        ? { kind: "uncertain", message, sessionId }
        : { kind: "failed", message, sessionId };
    } finally {
      abandonRunSubmission(sessionId, submission);
      setStartingSession(false);
      setWorking(false);
    }
  }

  const handleAddAttachmentPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0 || attachmentBusy) return;
      const projectId = selectedProjectIdRef.current;
      if (!projectId) return;
      const revision = composerRevisionRef.current;
      const request = ++attachmentRequestRef.current;
      try {
        setAttachmentBusy(true);
        setAppError(null);
        const prepared = await backend.prepareTaskAttachments([
          ...composerAttachments.map((attachment) => attachment.path),
          ...paths,
        ]);
        if (
          attachmentRequestRef.current !== request ||
          selectedProjectIdRef.current !== projectId ||
          composerRevisionRef.current !== revision
        ) {
          return;
        }
        setComposerAttachments(prepared);
        markComposerDraftChanged();
      } catch (error) {
        if (
          attachmentRequestRef.current === request &&
          selectedProjectIdRef.current === projectId
        ) {
          setAppError(errorMessage(error));
        }
      } finally {
        if (attachmentRequestRef.current === request) setAttachmentBusy(false);
      }
    },
    [attachmentBusy, composerAttachments],
  );

  const handleBrowseAttachments = useCallback(async () => {
    const projectId = selectedProjectIdRef.current;
    const revision = composerRevisionRef.current;
    try {
      const selected = await openDialog({
        directory: false,
        multiple: true,
        title: "Attach files or photos",
      });
      const paths = Array.isArray(selected)
        ? selected
        : typeof selected === "string"
          ? [selected]
          : [];
      if (
        selectedProjectIdRef.current !== projectId ||
        composerRevisionRef.current !== revision
      ) {
        return;
      }
      await handleAddAttachmentPaths(paths);
    } catch (error) {
      setAppError(errorMessage(error));
    }
  }, [handleAddAttachmentPaths]);

  const handleRemoveAttachment = useCallback((path: string) => {
    attachmentRequestRef.current += 1;
    setAttachmentBusy(false);
    setComposerAttachments((current) =>
      current.filter((attachment) => attachment.path !== path),
    );
    markComposerDraftChanged();
  }, []);

  async function handleSubmitTask() {
    if (
      !liveSessionId ||
      (!composerValue.trim() && composerAttachments.length === 0) ||
      compressionActive
    )
      return;
    if (!selectedProjectId || !selectedSession) return;
    const projectId = selectedProjectId;
    const snapshot = buildFirstTaskSnapshot({
      rawText: composerValue,
      attachments: composerAttachments,
      routingOverride,
      checkSkills,
      excludedSkillNames,
      previewSkillNames:
        runPlanPreview?.skillSuggestions.map((skill) => skill.name) ?? [],
      webResearchEnabled,
      draftRevision: composerRevisionRef.current,
    });
    const runtime: RuntimeSession = {
      sessionId: liveSessionId,
      projectId,
      providerId: selectedSession.providerId,
      providerSessionRef: selectedSession.providerSessionRef,
      executionTarget: selectedSession.executionTarget ??
        selectedProfile?.defaultExecutionTarget ?? {
          providerId: selectedSession.providerId,
          connectionId: "",
          modelPolicy: "auto",
          modelId: null,
          reasoningEffort: null,
        },
    };
    try {
      setWorking(true);
      setAppError(null);
      const outcome = await submitTaskToSession(projectId, runtime, snapshot);
      if (outcome.kind === "accepted") {
        clearSubmittedProjectDraft(projectId, snapshot.draftRevision);
      }
    } finally {
      setWorking(false);
    }
  }

  function handleOpenTeamRun() {
    if (
      !selectedProjectId ||
      runView.runState === "running" ||
      compressionActive
    ) {
      return;
    }
    setLaunchInitialMode("collaborate");
    setTeamRunError(null);
    setTeamRunDialogOpen(true);
  }

  function captureCurrentFirstTask(): FirstTaskSnapshot {
    return buildFirstTaskSnapshot({
      rawText: composerValue,
      attachments: composerAttachments,
      routingOverride,
      checkSkills,
      excludedSkillNames,
      previewSkillNames:
        runPlanPreview?.skillSuggestions.map((skill) => skill.name) ?? [],
      webResearchEnabled,
      draftRevision: composerRevisionRef.current,
    });
  }

  function handleReviewFirstTask() {
    if (
      !selectedProjectId ||
      !selectedProfile ||
      agentCatalogStatus !== "ready" ||
      !selectedAccessSummary.canConfirm ||
      attachmentBusy ||
      firstTaskOperationRef.current ||
      (!composerValue.trim() && composerAttachments.length === 0)
    ) {
      return;
    }
    setFirstTaskReviewSnapshot(captureCurrentFirstTask());
    setFirstTaskReview(true);
    setFirstTaskProgress("reviewing");
    setFirstTaskRetryIntent(null);
    setLaunchInitialMode("single");
    setTeamRunError(null);
    setTeamRunDialogOpen(true);
  }

  async function handleStartEmptySession() {
    if (
      !selectedProjectId ||
      !selectedProfile ||
      firstTaskOperationRef.current
    ) {
      return;
    }
    await startSessionNow(
      selectedProfile.id,
      selectedProjectId,
      selectedProfile.defaultExecutionTarget,
      "manual",
      repositoryEnvironment?.id ?? null,
    );
  }

  function handleOpenAdvancedFirstTask() {
    if (!selectedProjectId || !selectedProfile) return;
    setFirstTaskReview(false);
    setFirstTaskReviewSnapshot(null);
    setLaunchInitialMode("single");
    setTeamRunError(null);
    setTeamRunDialogOpen(true);
  }

  async function handleLaunchSingle(
    profileId: string,
    executionTarget: AgentExecutionTarget,
    approvalPolicy: "manual" | "yolo",
    environmentId: string | null,
  ): Promise<boolean> {
    if (!selectedProjectId || compressionActive) {
      return false;
    }
    const projectId = selectedProjectId;
    if (firstTaskReview && firstTaskReviewSnapshot) {
      if (firstTaskOperationRef.current) return false;
      const profile = agentProfiles.find(
        (candidate) =>
          candidate.id === profileId &&
          candidate.projectId === projectId &&
          candidate.state === "active",
      );
      const access = summarizeAccess(profile ?? null, machinePermissionState);
      if (!profile || !access.canConfirm) {
        setTeamRunError(
          access.canConfirm
            ? "The selected agent is no longer available. Review the task again."
            : "Access is still being checked. Wait for verification before starting.",
        );
        return false;
      }
      const intent: FirstTaskIntent = {
        id:
          globalThis.crypto?.randomUUID?.() ??
          `first-task-${Date.now()}-${Math.random()}`,
        projectId,
        environmentId,
        profileId,
        profileRevision: profile.revision,
        executionTarget: { ...executionTarget },
        approvalPolicy,
        task: firstTaskReviewSnapshot,
      };
      if (
        runtimeCapacity.liveSessions.length >= runtimeCapacity.maxLiveSessions
      ) {
        setCapacityError(null);
        setCapacityRequest({ kind: "first-task", intent });
        setFirstTaskProgress("capacity_blocked");
        setTeamRunDialogOpen(false);
        return true;
      }

      firstTaskOperationRef.current = { intentId: intent.id, sessionId: null };
      setTeamRunBusy(true);
      setTeamRunError(null);
      try {
        let runtime: RuntimeSession;
        if (
          firstTaskRetryIntent &&
          firstTaskRetryIntent.intent.projectId === intent.projectId &&
          firstTaskRetryIntent.intent.task.draftRevision ===
            intent.task.draftRevision
        ) {
          runtime = firstTaskRetryIntent.runtime;
        } else {
          setFirstTaskProgress("starting_session");
          const started = await startSessionNow(
            intent.profileId,
            intent.projectId,
            intent.executionTarget,
            intent.approvalPolicy,
            intent.environmentId,
            { kind: "first-task", intent },
          );
          if (started.kind !== "started") {
            setFirstTaskProgress(started.kind);
            if (started.kind === "failed" || started.kind === "uncertain") {
              setTeamRunError(started.message);
            }
            return started.kind === "capacity_blocked";
          }
          runtime = started.runtime;
          firstTaskOperationRef.current = {
            intentId: intent.id,
            sessionId: runtime.sessionId,
          };
        }

        setFirstTaskProgress("submitting_task");
        const submitted = await submitTaskToSession(
          intent.projectId,
          runtime,
          intent.task,
        );
        if (submitted.kind === "accepted") {
          setFirstTaskProgress("accepted");
          clearSubmittedProjectDraft(
            intent.projectId,
            intent.task.draftRevision,
          );
          setFirstTaskRetryIntent(null);
          setFirstTaskReview(false);
          setFirstTaskReviewSnapshot(null);
          setTeamRunDialogOpen(false);
          return true;
        }
        setFirstTaskProgress(submitted.kind);
        setTeamRunError(submitted.message);
        if (submitted.kind === "failed") {
          setFirstTaskRetryIntent({ intent, runtime });
        } else {
          setFirstTaskRetryIntent(null);
        }
        return false;
      } finally {
        if (firstTaskOperationRef.current?.intentId === intent.id) {
          firstTaskOperationRef.current = null;
          setTeamRunBusy(false);
        }
      }
    }
    if (
      runtimeCapacity.liveSessions.length >= runtimeCapacity.maxLiveSessions
    ) {
      setCapacityError(null);
      setCapacityRequest({
        kind: "start",
        projectId: selectedProjectId,
        profileId,
        executionTarget,
        approvalPolicy,
        environmentId,
      });
      setTeamRunDialogOpen(false);
      return true;
    }
    try {
      setTeamRunBusy(true);
      setTeamRunError(null);
      const outcome = await startSessionNow(
        profileId,
        projectId,
        executionTarget,
        approvalPolicy,
        environmentId,
      );
      if (outcome.kind === "started") {
        setTeamRunDialogOpen(false);
        return true;
      }
      if (outcome.kind === "failed" || outcome.kind === "uncertain") {
        setTeamRunError(outcome.message);
      }
      return outcome.kind === "capacity_blocked";
    } catch (error) {
      setTeamRunError(errorMessage(error));
      return false;
    } finally {
      setTeamRunBusy(false);
    }
  }

  async function handleStartCollaboration(
    request: StartCollaborationRequest,
  ): Promise<boolean> {
    try {
      setTeamRunBusy(true);
      setTeamRunError(null);
      const run = await backend.startCollaboration(request);
      setCollaborationRuns((current) => [
        run,
        ...current.filter((candidate) => candidate.id !== run.id),
      ]);
      setDiscussionSummaries((current) => [
        discussionSummaryFromRun(run),
        ...current.filter((candidate) => candidate.id !== run.id),
      ]);
      setComposerValue("");
      setComposerAttachments([]);
      setTeamRunDialogOpen(false);
      setFollowUpDiscussion(null);
      setWorkflowError(null);
      showWorkspaceScreen("workflow");
      return true;
    } catch (error) {
      setTeamRunError(errorMessage(error));
      return false;
    } finally {
      setTeamRunBusy(false);
    }
  }

  function handleOpenLeadSpecialists() {
    if (!liveSessionId || selectedSession?.providerId !== "codex") {
      setTeamRunError(
        "Lead and specialists requires an active OpenAI session for the lead.",
      );
      return;
    }
    setTeamRunDialogOpen(false);
    setTeamRunError(null);
    setLeadSpecialistsDialogOpen(true);
  }

  async function handleStartLeadSpecialists(
    templateId: TeamRunTemplateId,
    agentNames: string[],
  ): Promise<boolean> {
    if (!liveSessionId) return false;
    if (!composerValue.trim() && composerAttachments.length === 0) {
      setTeamRunError(
        "Add an objective or attachment in the main composer before starting this strategy.",
      );
      return false;
    }
    const prompt =
      composerValue.trim() ||
      (composerAttachments.length === 1
        ? "Review the attached file."
        : "Review the attached files.");
    const sessionId = liveSessionId;
    if (pendingSubmissionBySessionRef.current.has(sessionId)) {
      setTeamRunError("A task submission is already pending for this session.");
      return false;
    }
    const startedView = runViewReducer(initialRunViewState, {
      type: "start",
      prompt,
      attachments: composerAttachments,
      rootThreadId: selectedSession?.providerSessionRef,
    });
    const submission = beginRunSubmission(sessionId, startedView);
    try {
      setTeamRunBusy(true);
      setTeamRunError(null);
      activeRunIdRef.current = null;
      setActiveRunId(null);
      dispatchRunView({ type: "replace", state: startedView });
      const dispatch = await backend.sendTeamTask(
        liveSessionId,
        prompt,
        templateId,
        agentNames,
        composerAttachments.map((attachment) => attachment.path),
        routingOverride,
        checkSkills,
        runPlanPreview?.skillSuggestions.map((skill) => skill.name) ?? [],
      );
      const accumulatedView = adoptSubmittedRun(
        sessionId,
        submission,
        dispatch.run.id,
      );
      if (selectedSessionIdRef.current === sessionId) {
        activeRunIdRef.current = dispatch.run.id;
        setActiveRunId(dispatch.run.id);
        dispatchRunView({ type: "replace", state: accumulatedView });
      }
      setActiveContextAudit(dispatch.contextAudit);
      setComposerValue("");
      setComposerAttachments([]);
      setSubmittedSkills(dispatch.run.appliedSkills ?? []);
      setRunPlanPreview(null);
      setLeadSpecialistsDialogOpen(false);
      return true;
    } catch (error) {
      const message = errorMessage(error);
      setTeamRunError(message);
      const failedView = runViewReducer(submission.view, {
        type: "events",
        events: [{ type: "run.failed", message }],
      });
      runViewsBySessionRef.current.set(sessionId, failedView);
      if (selectedSessionIdRef.current === sessionId) {
        dispatchRunView({ type: "replace", state: failedView });
      }
      return false;
    } finally {
      abandonRunSubmission(sessionId, submission);
      setTeamRunBusy(false);
    }
  }

  const showingContextPreview =
    hasLiveSession &&
    runView.runState !== "running" &&
    (composerValue.trim().length > 0 || composerAttachments.length > 0);
  const displayedContext = showingContextPreview
    ? contextPreview
    : (activeContextAudit?.selection ?? contextPreview);

  function handleOpenDecisionManager() {
    if (
      !selectedProjectId ||
      runView.runState === "running" ||
      compressionActive
    )
      return;
    setProfileManagerOpen(false);
    setSettingsOpen(false);
    setProjectSetupOpen(false);
    setWorkflowDialogOpen(false);
    setSchedulerDialogOpen(false);
    setDecisionError(null);
    setDecisionManagerOpen(true);
  }

  function handleCloseDecisionManager() {
    if (decisionBusy) return;
    setDecisionError(null);
    setDecisionManagerOpen(false);
  }

  async function handleCancel() {
    if (!liveSessionId) return;
    try {
      setWorking(true);
      setAppError(null);
      await backend.cancelRun(liveSessionId);
    } catch (error) {
      setAppError(errorMessage(error));
    } finally {
      setWorking(false);
    }
  }

  async function handleCompactContext() {
    if (
      !liveSessionId ||
      !activeRunId ||
      runView.runState === "running" ||
      compressionActive
    )
      return;
    setCompactionPending(true);
    setAppError(null);
    try {
      const requested = await backend.compactSessionContext(liveSessionId);
      setLatestCompression(requested);
      await refreshCompressionUntilTerminal(liveSessionId, requested.id);
    } catch (error) {
      const message = errorMessage(error);
      setAppError(message);
      try {
        const compressions =
          await backend.listSessionCompressions(liveSessionId);
        setLatestCompression(compressions[0] ?? null);
      } catch {
        // Preserve the provider-facing error if history also fails to refresh.
      }
    } finally {
      setCompactionPending(false);
    }
  }

  async function refreshCompressionUntilTerminal(
    sessionId: string,
    compressionId: string,
  ) {
    for (let attempt = 0; attempt < 120; attempt += 1) {
      const compressions = await backend.listSessionCompressions(sessionId);
      const latest = compressions[0] ?? null;
      setLatestCompression(latest);
      if (
        !latest ||
        latest.id !== compressionId ||
        latest.state === "completed" ||
        latest.state === "failed"
      ) {
        return;
      }
      await new Promise((resolve) => window.setTimeout(resolve, 500));
    }
    setAppError(
      "Codex is still compacting this conversation. Keep the session open until it finishes.",
    );
  }

  const handleApproval = useCallback(
    async (
      decision: "accept" | "decline",
      requestId: string | number,
      resolutionSource: "manual_ui" | "auto_safe" = "manual_ui",
    ) => {
      // Only the request the user saw may be resolved, and only once.
      if (approvalInFlightRef.current) return;
      const approval = runView.pendingApprovals.find(
        (candidate) => String(candidate.requestId) === String(requestId),
      );
      if (!approval || !liveSessionId || !activeRunId) return;
      approvalInFlightRef.current = true;
      try {
        setApprovalBusy(true);
        setAppError(null);
        await backend.respondToApproval(
          liveSessionId,
          activeRunId,
          approval.requestId,
          decision,
          resolutionSource,
        );
      } catch (error) {
        setAppError(errorMessage(error));
      } finally {
        approvalInFlightRef.current = false;
        setApprovalBusy(false);
      }
    },
    [activeRunId, liveSessionId, runView.pendingApprovals],
  );

  const handleSessionApprovalModeChange = useCallback(
    async (enabled: boolean) => {
      if (!selectedSession || selectedSession.providerId !== "codex") return;
      try {
        setApprovalModeBusy(true);
        setAppError(null);
        const updated = await backend.setSessionApprovalMode(
          selectedSession.id,
          enabled ? "auto_safe" : "manual",
        );
        setSessions((current) =>
          current.map((session) =>
            session.id === updated.id ? updated : session,
          ),
        );
      } catch (error) {
        setAppError(errorMessage(error));
      } finally {
        setApprovalModeBusy(false);
      }
    },
    [selectedSession],
  );

  const canCompact =
    hasLiveSession &&
    selectedSession?.providerId === "codex" &&
    !!activeRunId &&
    runView.runState !== "running" &&
    !compressionActive &&
    !working;
  const compactDisabledReason = compressionActive
    ? "Context compaction is already in progress"
    : !hasLiveSession
      ? "Only the live session can be compacted"
      : runView.runState === "running"
        ? "Wait for the current run to finish"
        : !activeRunId
          ? "Complete a task before compacting context"
          : working
            ? "Wait for the current operation to finish"
            : "Compact context is unavailable";

  const softwareDeliveryEnabled =
    selectedProject?.primaryAgentGroupId ===
    "cnerd:agent-group:software-development";
  const softwareHistoryAvailable =
    deliveryWorkflows.length > 0 || scheduledWorkflows.length > 0;
  const workflowHistoryAvailable =
    softwareHistoryAvailable || discussionSummaries.length > 0;

  const projectSetupWorkspace = workspaceMode === "advanced" &&
    projectSetupOpen &&
    !settingsOpen &&
    selectedProject && (
      <DefinitionQualityScope
        projectId={selectedProject.id}
        workspacePath={selectedProject.workspacePath}
        configuration={JSON.stringify(
          selectedProfile?.defaultExecutionTarget ??
            DEFAULT_CODEX_EXECUTION_TARGET,
        )}
      >
        <ProjectSetupDialog
          key={selectedProject.id}
          workspaceMode={workspaceMode}
          navigationGuardRef={managerNavigationGuard}
          project={selectedProject}
          appliedGroup={activeAgentGroup}
          inventory={projectSetup}
          creatorPrompts={creatorPrompts}
          library={skillLibrary}
          skillInventory={skillInventory}
          skillInventoryBusy={skillInventoryBusy}
          skillInventoryError={skillInventoryError}
          recommendations={projectRecommendations}
          recommendationsBusy={projectRecommendationsBusy}
          recommendationsError={projectRecommendationsError}
          busy={
            projectSetupBusy ||
            profileBusy ||
            (!projectSetupError &&
              projectSetup?.projectId !== selectedProject.id) ||
            (!profileCatalogError && profilesProjectId !== selectedProject.id)
          }
          libraryBusy={skillLibraryBusy}
          error={projectSetupError ?? profileCatalogError ?? profileError}
          libraryError={skillLibraryError}
          profiles={agentProfiles.filter(
            (profile) => profile.kind !== "standard-chat",
          )}
          agentLibrary={agentLibrary}
          selectedProfileId={selectedManagedProfileId}
          bundledSkills={bundledSkills}
          githubSources={githubSources}
          githubSourceBusy={githubSourceBusy}
          githubSourceError={githubSourceError}
          askCodexHistory={askCodexHistory}
          historyDestinationProjects={projects}
          onMoveAskCodexHistory={handleMoveAskCodexHistory}
          askCodexHistoryBusy={askCodexHistoryBusy}
          askCodexHistoryError={askCodexHistoryError}
          askCodexReplay={askCodexReplay}
          runtimeBusy={
            working || runView.runState === "running" || compressionActive
          }
          providers={runtimeProviders}
          connections={providerConnections}
          modelsByTarget={modelsByProvider}
          modelCatalogErrors={modelCatalogErrors}
          modelCatalogLoading={modelCatalogLoading}
          onRetryModels={(providerId, connectionId) =>
            void loadModelCatalog(providerId, connectionId)
          }
          onReloadAgentLibrary={() => void handleReloadAgentLibrary()}
          onProjectUpdated={handleProjectGroupApplied}
          onClose={() => {
            setAskCodexReplay(null);
            setProjectSetupOpen(false);
          }}
          onRefresh={() => void handleRefreshProjectSetup()}
          onSaveCreatorPrompt={handleSaveCreatorPrompt}
          onResetCreatorPrompt={handleResetCreatorPrompt}
          onRequestCreatorPromptAiProposal={
            handleRequestCreatorPromptAiProposal
          }
          onAddLibraryRoot={() => void handleAddLibraryRoot()}
          onRemoveLibraryRoot={(root) => void handleRemoveLibraryRoot(root)}
          onRescanLibrary={() =>
            void scanSkillLibrary(skillLibraryRoots).catch(() => undefined)
          }
          onRefreshSkillInventory={refreshSkillInventory}
          onRefreshRecommendations={refreshProjectRecommendations}
          onSaveRecommendationPreferences={handleSaveRecommendationPreferences}
          onClearRecommendationPreferences={
            handleClearRecommendationPreferences
          }
          onAddSkillRecommendation={handleAddSkillRecommendation}
          onAddAgentRecommendation={handleAddAgentRecommendation}
          onSetSkillEnabled={setSkillEnabled}
          onImportLibraryItem={handleImportLibraryItem}
          onCopyLibraryItemToManaged={handleCopyLibraryItemToManaged}
          onSaveManagedLibraryDefinition={handleSaveManagedLibraryDefinition}
          onCreateManagedSkill={handleCreateManagedSkill}
          onDuplicateManagedSkill={handleDuplicateManagedSkill}
          onDeleteManagedSkill={handleDeleteManagedSkill}
          onOpenLibrarySkillLocation={handleOpenLibrarySkillLocation}
          onLinkLibrarySkill={handleLinkLibrarySkill}
          onUnlinkLibrarySkill={handleUnlinkLibrarySkill}
          onCreateProjectDefinition={handleCreateProjectDefinition}
          onSaveProjectDefinition={handleSaveProjectDefinition}
          onUnlinkProjectAgent={handleUnlinkProjectAgent}
          onDeleteProjectAgent={handleDeleteProjectAgent}
          onMoveProjectAgentToLibrary={handleMoveProjectAgentToLibrary}
          onDeleteProjectSkill={handleDeleteProjectSkill}
          onMoveProjectSkillToGlobal={handleMoveProjectSkillToGlobal}
          onMaterializeLinkedProjectSkill={handleMaterializeLinkedProjectSkill}
          onRequestDefinitionAiReview={handleRequestDefinitionAiReview}
          onRequestManagedLibraryDefinitionAiReview={
            handleRequestManagedLibraryDefinitionAiReview
          }
          onRequestNewSkillProposal={handleRequestNewSkillProposal}
          onRequestDefinitionAiDraft={handleRequestDefinitionAiDraft}
          onSelectProfile={handleSelectManagedProfile}
          onSaveProfile={handleSaveProfile}
          onCreateProfile={handleCreateProfile}
          onResetProfile={handleResetProfile}
          onSetProfileState={handleSetProfileState}
          onDeleteProfile={handleDeleteProfile}
          onSetDefaultProfile={handleSetDefaultProfile}
          onSetAgentLink={handleSetAgentLink}
          onCopyAgentToProject={handleCopyAgentToProject}
          onMaterializeLinkedAgent={handleMaterializeLinkedAgent}
          onRequestProfileAiProposal={handleRequestProfileAiProposal}
          onSetDefinitionProposalState={handleSetDefinitionProposalState}
          onRefreshAskCodexHistory={loadAskCodexHistory}
          onLoadAskCodexHistoryEntry={loadAskCodexHistoryEntry}
          onAskCodexHistoryAgain={handleAskCodexHistoryAgain}
          onOpenAskCodexHistoryRun={handleOpenAskCodexHistoryRun}
          onAskCodexReplayConsumed={() => setAskCodexReplay(null)}
          onInstallBundledSkill={handleInstallBundledSkill}
          onRemoveBundledSkill={handleRemoveBundledSkill}
          onInspectGitHubSource={handleInspectGitHubSource}
          onReviewGitHubSourceItems={handleReviewGitHubSourceItems}
          onLoadGitHubSourceItemDetail={handleLoadGitHubSourceItemDetail}
          onImportGitHubSourceItem={handleImportGitHubSourceItem}
          onRequestGitHubSourceAiReview={handleRequestGitHubSourceAiReview}
        />
      </DefinitionQualityScope>
    );

  const runtimeChangeLocked =
    runView.runState === "running" || compressionActive;
  const runtimeChangeLockedReason =
    runView.runState === "running"
      ? "Finish the current task before changing this project's runtime."
      : compressionActive
        ? "Wait for context compaction to finish before changing this project's runtime."
        : null;
  const settingsWorkspace = settingsOpen && (
    <SettingsWorkspace
      workspaceMode={workspaceMode}
      initialView={settingsInitialView}
      project={selectedProject}
      providers={runtimeProviders}
      providerConnections={providerConnections}
      busy={providerBusy || capacityBusy || projectStorageActionId !== null}
      error={providerError}
      runtimeChangeLocked={runtimeChangeLocked}
      runtimeChangeLockedReason={runtimeChangeLockedReason}
      appearancePreferences={appearancePreferences}
      runtimeCapacity={runtimeCapacity}
      capacityBusy={capacityBusy}
      capacityError={capacityError}
      detachedProjects={detachedProjects}
      detachedLoading={detachedProjectsLoading}
      detachedActionId={projectStorageActionId}
      detachedError={projectStorageError}
      detachedNotice={projectStorageNotice}
      machinePermissionState={machinePermissionState}
      environments={projectEnvironments}
      cliInstallStatus={cliInstallStatus}
      projectMemoryStatus={projectMemoryStatus}
      projectMemoryBusy={projectMemoryBusy}
      projectMemoryError={projectMemoryError}
      localControlBusy={localControlBusy}
      localControlError={localControlError}
      onClose={handleCloseSettings}
      onSetProjectDefault={handleSetDefaultProvider}
      onAppearancePreferencesChange={handleAppearancePreferencesChange}
      onMaxLiveSessionsChange={handleMaxLiveSessionsChange}
      onManageLiveSessions={() => {
        setCapacityError(null);
        setCapacityRequest({ kind: "manage" });
      }}
      onReattachDetachedProject={(summary) =>
        void handleReattachDetachedProject(summary)
      }
      onExportDetachedProject={(summary) =>
        void handleExportProjectHistory(summary, false)
      }
      onDeleteDetachedProject={handleReviewDetachedProject}
      onImportProjectArchive={() => void handleImportProjectArchive()}
      onSetMachineCeiling={handleSetMachineCeiling}
      onCreateEnvironment={handleCreateEnvironment}
      onArchiveEnvironment={handleArchiveEnvironment}
      onRemoveEnvironment={handleRemoveEnvironment}
      onReconcileEnvironments={handleReconcileEnvironments}
      onInstallCli={handleInstallCli}
      onRemoveCli={handleRemoveCli}
      onTestProviderConnection={handleTestProviderConnection}
      onStartClaudeCliLogin={handleStartClaudeCliLogin}
      onSaveAnthropicPlatformKey={handleSaveAnthropicPlatformKey}
      onDeleteAnthropicPlatformKey={handleDeleteAnthropicPlatformKey}
      onSaveOpenAICompatibleConnection={handleSaveOpenAICompatibleConnection}
      onEnableProjectMemory={handleEnableProjectMemory}
      onDisableProjectMemory={handleDisableProjectMemory}
      onPublishProjectDiscussions={handlePublishProjectDiscussions}
      onRevealProjectMemory={() => {
        if (!selectedProjectId) return;
        void backend
          .revealPortableProjectFolder(selectedProjectId)
          .catch((error) => setProjectMemoryError(errorMessage(error)));
      }}
      onRemoveProjectMemory={handleRemoveProjectMemory}
      onOpenExternalUrl={(url) => backend.openExternalUrl(url)}
    />
  );

  const workflowWorkspace = workflowDialogOpen && selectedProject && (
    <WorkflowDialog
      projectName={selectedProject.name}
      workflows={deliveryWorkflows}
      templates={workflowTemplates}
      collaborationRuns={collaborationRuns}
      initialCollaborationId={focusedDiscussionId}
      initialCollaborationView={discussionInitialView}
      initialArtifactId={focusedDiscussionArtifactId}
      environments={projectEnvironments}
      busy={workflowBusy}
      runtimeBusy={
        working || runView.runState === "running" || compressionActive
      }
      machineReadOnly={machinePermissionState?.ceiling === "read_only"}
      readOnly={!softwareDeliveryEnabled}
      error={workflowError}
      onClose={() => {
        if (workflowBusy) return;
        setWorkflowError(null);
        setWorkflowDialogOpen(false);
      }}
      onCreate={handleCreateWorkflow}
      onStart={handleStartWorkflowStep}
      onApprove={handleApproveWorkflowStep}
      onAutoContinueChange={handleWorkflowAutoContinueChange}
      onRetry={handleRetryWorkflowStep}
      onCancel={handleCancelWorkflow}
      onDelete={handleDeleteWorkflow}
      onOpenCollaborate={handleOpenTeamRun}
      onSelectFinalizer={handleSelectCollaborationFinalizer}
      onSelectWriter={handleSelectCollaborationWriter}
      onRetryParticipant={handleRetryCollaborationParticipant}
      onOpenSession={handleOpenCollaborationSession}
      onExportCollaboration={handleExportCollaboration}
      onStartFollowUp={(run) => void handleStartFollowUpDiscussion(run)}
      onAddToProjectMemory={() => {
        setWorkflowDialogOpen(false);
        setDecisionManagerOpen(true);
      }}
      onRevealMarkdown={(run) =>
        void backend
          .revealDiscussionMarkdown(run.id)
          .catch((error) => setWorkflowError(errorMessage(error)))
      }
      onOpenInMeReader={handleOpenDiscussionInMeReader}
      onOpenMeReaderWebsite={() => backend.openMeReaderWebsite()}
      onRetryPortableSave={handleRetryPortableRun}
    />
  );

  const schedulerWorkspace = schedulerDialogOpen && selectedProject && (
    <SchedulerDialog
      projectName={selectedProject.name}
      isGitProject={selectedProject.workspaceKind === "git"}
      schedules={scheduledWorkflows}
      environments={projectEnvironments}
      activeWorkflow={activeWorkflow}
      collaborationRuns={collaborationRuns}
      busy={schedulerBusy}
      refreshing={schedulerRefreshing}
      readOnly={!softwareDeliveryEnabled}
      error={schedulerError}
      onClose={() => {
        if (schedulerBusy) return;
        setSchedulerError(null);
        setSchedulerDialogOpen(false);
      }}
      onCreate={handleCreateSchedule}
      onSetState={handleSetScheduleState}
      onRunNow={handleRunScheduleNow}
      onDispatch={handleDispatchScheduledRun}
      onSkip={handleSkipScheduledRun}
      onRefresh={handleRefreshScheduler}
    />
  );

  const commandPaletteItems: CommandPaletteItem[] = [
    ...(["agents", "library", "groups", "projects"] as const).map((view) => ({
      id: `manager.${view}`,
      keywords: ["manage", view],
      label:
        view === "library"
          ? "Manage Skills"
          : view === "groups"
            ? "Manage Teams"
            : view === "projects"
              ? "Manage Projects"
              : "Manage Agents",
      category: "Navigation",
      onActivate: () => openManager(view),
    })),
    {
      id: "manager.advanced",
      keywords: ["advanced", "manager", "workspace"],
      label:
        workspaceMode === "manager"
          ? "Open Advanced Workspace"
          : "Open Simple Workspace",
      category: "Navigation",
      onActivate: () =>
        void handleWorkspaceModeChange(
          workspaceMode === "manager" ? "advanced" : "manager",
        ),
    },
    {
      id: "navigation.workspace",
      label: "Open Workspace",
      keywords: ["home", "conversation", "task"],
      category: "Navigation",
      onActivate: () => showWorkspaceScreen("workspace"),
    },
    {
      id: "navigation.settings",
      label: "Open Settings",
      keywords: ["preferences", "configuration"],
      category: "Navigation",
      onActivate: () => showWorkspaceScreen("settings"),
    },
    {
      id: "settings.permissions",
      label: "Manage Machine Permissions",
      keywords: ["sandbox", "ceiling", "read only", "workspace write"],
      category: "Settings",
      onActivate: () => {
        setSettingsInitialView("machine-permissions");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "settings.providers",
      label: "View Provider Capability Matrix",
      keywords: ["codex", "claude", "support", "runtime"],
      category: "Settings",
      onActivate: () => {
        setSettingsInitialView("runtime-providers");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "settings.cli",
      label: "Manage CNERD Command Line",
      keywords: ["cnerd", "cli", "install", "terminal"],
      category: "Settings",
      onActivate: () => {
        setSettingsInitialView("command-line");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "settings.environments",
      label: "Manage Project Environments",
      keywords: ["worktree", "primary checkout", "archive", "reconcile"],
      category: "Settings",
      disabledReason: selectedProject ? null : "Select a project first.",
      onActivate: () => {
        setSettingsInitialView("environments");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "settings.project-memory",
      label: "Manage Project Memory",
      keywords: ["portable", "discussion", "markdown", "restore"],
      category: "Settings",
      disabledReason: selectedProject ? null : "Select a project first.",
      onActivate: () => {
        setSettingsInitialView("project-memory");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "settings.appearance",
      label: "Manage Appearance",
      keywords: ["theme", "light", "dark", "density"],
      category: "Settings",
      onActivate: () => {
        setSettingsInitialView("appearance");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "settings.help-about",
      label: "Open Help & About",
      keywords: ["about", "version", "cnerd", "links", "open source"],
      category: "Settings",
      onActivate: () => {
        setSettingsInitialView("help-about");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "settings.live-sessions",
      label: "Manage Live Sessions",
      keywords: ["runtime", "capacity", "close"],
      category: "Settings",
      onActivate: () => {
        setSettingsInitialView("live-sessions");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "settings.detached-projects",
      label: "Manage Detached Projects",
      keywords: ["history", "archive", "reattach", "import"],
      category: "Settings",
      onActivate: () => {
        setSettingsInitialView("detached-projects");
        showWorkspaceScreen("settings");
      },
    },
    {
      id: "navigation.workflow",
      label: "Open Workflow",
      keywords: ["delivery", "collaboration", "team run"],
      category: "Navigation",
      disabledReason: selectedProject ? null : "Select a project first.",
      onActivate: () => {
        setWorkflowError(null);
        if (selectedProjectId) {
          void loadCollaborationDetails(selectedProjectId).catch((error) =>
            setWorkflowError(errorMessage(error)),
          );
        }
        showWorkspaceScreen("workflow");
      },
    },
    {
      id: "navigation.scheduler",
      label: "Open Scheduled Workflows",
      keywords: ["schedule", "queue", "interval", "automation"],
      category: "Navigation",
      disabledReason: selectedProject ? null : "Select a project first.",
      onActivate: () => {
        setSchedulerError(null);
        if (selectedProjectId) {
          void loadCollaborationDetails(selectedProjectId).catch((error) =>
            setSchedulerError(errorMessage(error)),
          );
        }
        showWorkspaceScreen("scheduler");
      },
    },
    {
      id: "action.refresh",
      label: "Refresh Project Status",
      keywords: ["reload", "git", "providers"],
      category: "Safe Action",
      disabledReason: selectedProject ? null : "Select a project first.",
      onActivate: () => void handleRefresh(),
    },
    {
      id: "action.start-session",
      label: "Start Agent Session…",
      keywords: ["new", "run", "agent", "environment"],
      category: "Action",
      disabledReason: !selectedProject
        ? "Select a project first."
        : agentCatalogStatus === "loading"
          ? "Project agents are still loading."
          : agentCatalogStatus === "error"
            ? "Project agents could not be loaded."
            : !selectedProfile
              ? "No active project agent is available."
              : projectEnvironments.some(
                    (environment) => environment.state === "ready",
                  )
                ? null
                : "No healthy environment is available.",
      onActivate: () => void handleStartSession(),
    },
    ...projects.map<CommandPaletteItem>((project) => ({
      id: `project.${project.id}`,
      label: `Open Project: ${project.name}`,
      keywords: [project.workspacePath, project.workspaceKind],
      category: "Project",
      onActivate: () => void handleSelectProject(project.id),
    })),
    ...sessions.map<CommandPaletteItem>((session) => ({
      id: `session.${session.id}`,
      label: `Open Session: ${session.agentProfileName}`,
      keywords: [session.agentProfileName, session.providerId, session.id],
      category: "Session",
      onActivate: () => void handleSelectSession(session),
    })),
    ...projectEnvironments.map<CommandPaletteItem>((environment) => ({
      id: `environment.${environment.id}`,
      label: `Environment: ${environment.name}`,
      keywords: [
        environment.workspacePath,
        environment.kind,
        environment.branch ?? "",
      ],
      category: "Environment",
      disabledReason:
        environment.state === "ready"
          ? null
          : `Environment is ${environment.state.replace(/_/g, " ")}.`,
      onActivate: () => {
        setSettingsInitialView("environments");
        showWorkspaceScreen("settings");
      },
    })),
  ];

  // Settings, Project Setup, Workflow and Scheduler hide .app-content, so a
  // background approval or an app error would be invisible there. Show the
  // same alerts above those views instead.
  const fullScreenViewOpen =
    workspaceMode === "advanced" &&
    (projectSetupOpen ||
      settingsOpen ||
      workflowDialogOpen ||
      schedulerDialogOpen);
  const providerIssue =
    providerConnectionsLoaded && !providerNoticeDismissed
      ? providerSetupIssue(
          providerConnections,
          selectedProject?.defaultProviderId ?? "codex",
        )
      : null;
  const providerNotice = providerIssue && (
    <div className="error-banner" role="status">
      <AlertCircle size={17} />
      {providerIssue.kind === "codex" ? (
        <span>
          <strong>Codex is not ready.</strong> {providerIssue.detail} Install
          the Codex CLI and sign in to it in a terminal, or connect another
          provider, then check again in Settings › Runtime providers.
        </span>
      ) : (
        <span>
          <strong>No AI provider is ready.</strong> Connect a provider and sign
          in to it, then check again in Settings › Runtime providers.
        </span>
      )}
      <button
        className="icon-button"
        type="button"
        onClick={() => setProviderNoticeDismissed(true)}
        aria-label="Dismiss provider setup notice"
      >
        <X size={15} />
      </button>
    </div>
  );
  const appAlerts = (
    <>
      {backgroundApproval && (
        <button
          className="background-approval-banner"
          type="button"
          onClick={() =>
            void handleReviewBackgroundApproval(backgroundApproval)
          }
        >
          <AlertCircle size={17} aria-hidden="true" />
          <span>
            <strong>Approval needed</strong>
            {projects.find(
              (project) => project.id === backgroundApproval.projectId,
            )?.name ?? "A background project"}{" "}
            is waiting for you.
          </span>
          <span className="background-approval-action">Review</span>
        </button>
      )}
      {appError && (
        <div className="error-banner" role="alert">
          <AlertCircle size={17} />
          <span>{appError}</span>
          <button
            className="icon-button"
            type="button"
            onClick={() => setAppError(null)}
            aria-label="Dismiss error"
          >
            <X size={15} />
          </button>
        </div>
      )}
    </>
  );

  if (bootError && !workspaceModeReady) {
    return (
      <main className="boot-failure" role="alert">
        <h1>Forge could not load your projects</h1>
        <p>{bootError}</p>
        <button
          className="button button-primary"
          type="button"
          onClick={retryBootstrap}
          disabled={booting}
        >
          Retry
        </button>
      </main>
    );
  }

  return (
    <>
      <div
        className={`app-shell ${workspaceMode === "manager" ? "is-manager" : ""} ${
          leftPaneVisible ? "is-sidebar-open" : "is-sidebar-collapsed"
        } ${rightPaneVisible ? "is-inspector-open" : "is-inspector-collapsed"}${
          projectSetupOpen ? " has-project-setup" : ""
        }${settingsOpen ? " has-settings" : ""}${
          workflowDialogOpen ? " has-workflow" : ""
        }${schedulerDialogOpen ? " has-scheduler" : ""}`}
        style={shellStyle}
        aria-hidden={
          decisionManagerOpen ||
          profileManagerOpen ||
          teamRunDialogOpen ||
          leadSpecialistsDialogOpen ||
          Boolean(pendingProjectAttachment) ||
          commandPaletteOpen
            ? true
            : undefined
        }
      >
        <WorkspaceHeader
          workspaceMode={workspaceMode}
          modeBusy={workspaceModeBusy || !workspaceModeReady}
          onWorkspaceModeChange={(mode) => void handleWorkspaceModeChange(mode)}
          onOpenManager={openManager}
          managerView={
            workspaceMode === "manager" && !settingsOpen ? managerView : null
          }
          onBeforeProfileSwitch={() =>
            managerNavigationGuard.current?.() ?? true
          }
          project={selectedProject}
          activeAgentGroupName={activeAgentGroupName}
          repositoryStatus={repositoryStatus}
          appearancePreferences={appearancePreferences}
          projectSetup={projectSetup}
          projectSetupBusy={projectSetupBusy}
          profiles={agentProfiles}
          profilesLoading={
            !!selectedProject && profilesProjectId !== selectedProject.id
          }
          agentCatalogStatus={agentCatalogStatus}
          selectedProfile={selectedProfile}
          session={selectedSession}
          hasLiveSession={hasLiveSession}
          runState={runView.runState}
          startingSession={startingSession}
          refreshing={refreshing}
          interactionBusy={compressionActive}
          overallWorking={
            working ||
            runView.runState === "running" ||
            compressionActive ||
            collaborationWorkingCount > 0
          }
          activeWorkflow={activeWorkflow}
          pendingScheduleCount={pendingScheduleCount}
          pendingApprovalCount={runView.pendingApprovals.length}
          showScheduler={
            softwareDeliveryEnabled || scheduledWorkflows.length > 0
          }
          showWorkflow={softwareDeliveryEnabled || workflowHistoryAvailable}
          collaborationWorkingCount={collaborationWorkingCount}
          schedulerOpen={schedulerDialogOpen}
          workflowOpen={workflowDialogOpen}
          projectSetupOpen={projectSetupOpen}
          settingsOpen={settingsOpen}
          approvalOpen={
            activeWorkspaceScreen === "workspace" &&
            rightPaneVisible &&
            inspectorMode === "run"
          }
          repositoryOpen={
            activeWorkspaceScreen === "workspace" &&
            rightPaneVisible &&
            inspectorMode === "repository"
          }
          leftPaneOpen={workspaceMode === "manager" || leftPaneVisible}
          rightPaneOpen={rightPaneVisible}
          canNavigateBack={canNavigateBack}
          canNavigateForward={canNavigateForward}
          onToggleLeftPane={handleToggleLeftPane}
          onToggleRightPane={handleToggleRightPane}
          onNavigateBack={() => void handleNavigateHistory(-1)}
          onNavigateForward={() => void handleNavigateHistory(1)}
          onOpenApproval={handleOpenApproval}
          onOpenRepository={() => {
            if (selectedProjectId) {
              void handleOpenProjectRepository(selectedProjectId, "view", true);
            }
          }}
          onOpenSettings={handleOpenSettings}
          onOpenCommandPalette={() => setCommandPaletteOpen(true)}
          onStartSession={() => void handleStartSession()}
          onRefresh={() => void handleRefresh()}
          onOpenProjectSetup={handleOpenProjectSetup}
          onSelectProfile={handleSelectProfile}
          onStartProfileSession={(profileId) =>
            void handleStartSession(profileId)
          }
          onOpenWorkflow={handleOpenWorkflow}
          onOpenScheduler={handleOpenScheduler}
        />

        {leftPaneVisible && (
          <>
            <Sidebar
              projects={projects}
              selectedProjectId={selectedProjectId}
              sessions={sidebarSessions}
              discussions={discussionSummaries}
              discussionCatalogStatus={discussionCatalogStatus}
              discussionCatalogError={discussionCatalogError}
              selectedSessionId={selectedSessionId}
              liveSessionId={liveSessionId}
              liveRuntimes={runtimeCapacity.liveSessions}
              maxLiveSessions={runtimeCapacity.maxLiveSessions}
              sessionWorking={
                selectedLiveRuntime?.state === "working" ||
                selectedLiveRuntime?.state === "awaiting_approval" ||
                selectedLiveRuntime?.state === "compacting"
              }
              interactionDisabled={false}
              sessionActionId={sessionActionId}
              repositoryStatus={repositoryStatus}
              showSidebarRepositoryStatus={
                appearancePreferences.showSidebarRepositoryStatus
              }
              onAddProject={() => void handleAddProject()}
              onSelectProject={(id) =>
                void handleSelectProject(id, true, false)
              }
              onRevealProject={(id) => void handleRevealProject(id)}
              onOpenProjectTerminal={(id) => void handleOpenProjectTerminal(id)}
              onOpenProjectRepository={(id, action) =>
                void handleOpenProjectRepository(id, action)
              }
              onRemoveProject={(project) =>
                void handleOpenProjectRemoval(project)
              }
              onSelectSession={(session) => void handleSelectSession(session)}
              onReviewDiscussion={(discussion) =>
                void openDiscussion(discussion, "analysis")
              }
              onViewDiscussionDetails={(discussion) =>
                void openDiscussion(discussion, "details")
              }
              onOpenDiscussionParticipant={(
                discussion,
                participantId,
                sessionId,
              ) => {
                if (sessionId) handleOpenCollaborationSession(sessionId);
                else void openDiscussion(discussion, "analysis", participantId);
              }}
              onRenameDiscussion={handleRenameDiscussion}
              onRetryDiscussionSave={(discussion) =>
                void handleRetryDiscussionSave(discussion)
              }
              onRetryDiscussions={() => {
                if (selectedProjectId) {
                  void reloadDiscussionSummaries(selectedProjectId);
                }
              }}
              onResumeSession={(session) => void handleResumeSession(session)}
              onEndSession={(session) => void handleEndSession(session)}
              onCancelSessionRun={(session) =>
                void handleCancelSessionRun(session)
              }
              onMoveSession={(session, projectId) =>
                void handleMoveSession(session, projectId)
              }
              onSetSessionArchived={(session, archived) =>
                void handleSetSessionArchived(session, archived)
              }
              onDeleteSession={(session) => void handleDeleteSession(session)}
            />
            <PaneResizeHandle
              side="left"
              value={paneLayout.left}
              min={MIN_LEFT_PANE_WIDTH}
              max={paneLayout.leftMax}
              defaultValue={DEFAULT_LEFT_PANE_WIDTH}
              onResize={(value) =>
                setLeftPaneWidth(
                  clamp(value, MIN_LEFT_PANE_WIDTH, paneLayout.leftMax),
                )
              }
            />
          </>
        )}

        <section className="app-content">
          {!fullScreenViewOpen && appAlerts}
          {!fullScreenViewOpen && providerNotice}
          {parallelWorkingCount > 1 && (
            <div className="parallel-session-warning" role="status">
              <AlertCircle size={16} aria-hidden="true" />
              <span>
                {parallelWorkingCount} sessions are working in this workspace.
                Their repository changes may overlap.
              </span>
            </div>
          )}

          <div className="workspace-grid" aria-busy={booting}>
            {workspaceMode === "manager" ? null : booting ? (
              <div className="boot-state">Loading local projects…</div>
            ) : onboardingVisible && selectedProject ? (
              <ProjectOnboarding
                project={selectedProject}
                agentLibrary={agentLibrary}
                onProjectUpdated={handleProjectGroupApplied}
                onOpenAgents={() => {
                  setDeferredSetupProjects((current) =>
                    new Set(current).add(selectedProject.id),
                  );
                  setProjectSetupOpen(true);
                }}
                onOpenSkills={() => {
                  setDeferredSetupProjects((current) =>
                    new Set(current).add(selectedProject.id),
                  );
                  setProjectSetupOpen(true);
                }}
              />
            ) : (
              <>
                {selectedProject &&
                (selectedProject.setupState ?? "ready") !== "ready" ? (
                  <div className="setup-needed-workspace">
                    <div className="project-onboarding-mark">
                      <AlertCircle size={22} />
                    </div>
                    <span className="eyebrow">Setup needed</span>
                    <h2>Choose the team for {selectedProject.name}</h2>
                    <p>
                      You can browse this project and its folder, but sessions
                      and the composer stay disabled until a valid Agent Team
                      supplies a default agent.
                    </p>
                    <button
                      className="button button-primary"
                      type="button"
                      onClick={() =>
                        setDeferredSetupProjects((current) => {
                          const next = new Set(current);
                          next.delete(selectedProject.id);
                          return next;
                        })
                      }
                    >
                      Select or create a team
                    </button>
                  </div>
                ) : (
                  <Conversation
                    project={selectedProject}
                    environment={
                      projectEnvironments.find(
                        (environment) =>
                          environment.id === selectedSession?.environmentId,
                      ) ??
                      projectEnvironments.find(
                        (environment) => environment.kind === "primary",
                      ) ??
                      null
                    }
                    session={selectedSession}
                    providerConnections={providerConnections}
                    selectedProfile={selectedProfile}
                    agentCatalogStatus={agentCatalogStatus}
                    profileCatalogError={profileCatalogError}
                    hasLiveSession={hasLiveSession}
                    prompt={runView.prompt}
                    agentText={runView.agentText}
                    generatedImages={runView.generatedImages}
                    runState={runView.runState}
                    activities={visibleActivities}
                    collaborationRun={selectedSessionCollaboration}
                    onOpenCollaboration={handleOpenWorkflow}
                    historyTurns={transcriptTurns}
                    selectedRunId={activeRunId}
                    hasEarlierTurns={historyHasMore}
                    historyBusy={historyBusy}
                    teamAgents={runView.teamAgents}
                    teamHandoffs={runView.teamHandoffs}
                    composerValue={composerValue}
                    attachments={composerAttachments}
                    submittedAttachments={runView.attachments}
                    submittedSkills={submittedSkills}
                    submittedWebResearchEnabled={submittedWebResearchEnabled}
                    attachmentBusy={attachmentBusy}
                    busy={working}
                    contextCompacting={compressionActive}
                    terminalRequest={terminalRequest}
                    routingOverride={routingOverride}
                    routingPreview={runPlanPreview?.routingDecision ?? null}
                    routingOptions={runPlanPreview?.routingOptions ?? []}
                    skillSuggestions={runPlanPreview?.skillSuggestions ?? []}
                    checkSkills={checkSkills}
                    webResearchEnabled={webResearchEnabled}
                    riskEscalationRecommended={
                      runPlanPreview?.riskEscalationRecommended ?? false
                    }
                    availableProfiles={agentProfiles}
                    onComposerChange={handleComposerChange}
                    onCheckSkillsChange={handleCheckSkillsChange}
                    onWebResearchEnabledChange={handleWebResearchChange}
                    onRemoveSkillSuggestion={(name) => {
                      setExcludedSkillNames((current) =>
                        current.includes(name) ? current : [...current, name],
                      );
                      markComposerDraftChanged();
                    }}
                    onAddAttachmentPaths={handleAddAttachmentPaths}
                    onBrowseAttachments={handleBrowseAttachments}
                    onRemoveAttachment={handleRemoveAttachment}
                    onChooseProject={() => void handleAddProject()}
                    onStartSession={() => void handleStartSession()}
                    onReviewFirstTask={handleReviewFirstTask}
                    onStartEmptySession={() => void handleStartEmptySession()}
                    onOpenAdvancedSetup={handleOpenAdvancedFirstTask}
                    firstTaskProgress={firstTaskProgress}
                    accessSummary={
                      selectedProfile
                        ? `${selectedProfile.name} · ${selectedAccessSummary.text}`
                        : selectedAccessSummary.text
                    }
                    accessCanConfirm={selectedAccessSummary.canConfirm}
                    onRetryAgentCatalog={handleRetryAgentCatalog}
                    onManageProfiles={handleOpenProfileManager}
                    onRevealProject={() => {
                      if (selectedProjectId)
                        void handleRevealProject(selectedProjectId);
                    }}
                    onSubmit={() => void handleSubmitTask()}
                    onCancel={() => void handleCancel()}
                    onResumeSession={() => {
                      if (selectedSession)
                        void handleResumeSession(selectedSession);
                    }}
                    onLoadEarlierTurns={() => void handleLoadEarlierTurns()}
                    onExportResponse={(runId, response) =>
                      void handleExportResponse(runId, response)
                    }
                    onExportConversation={() => void handleExportConversation()}
                    conversationExportBusy={conversationExportBusy}
                    onBranchConversation={(runId, providerTurnId) =>
                      void handleBranchConversation(runId, providerTurnId)
                    }
                    conversationBranchingEnabled={
                      selectedSession?.providerId === "codex"
                    }
                    onOpenTeamRun={handleOpenTeamRun}
                    teamRunEnabled={Boolean(
                      selectedProjectId && selectedProject?.primaryAgentGroupId,
                    )}
                    onRoutingOverrideChange={handleRoutingOverrideChange}
                  />
                )}
                {rightPaneVisible &&
                  (selectedProject?.setupState ?? "ready") === "ready" && (
                    <>
                      <PaneResizeHandle
                        side="right"
                        value={paneLayout.right}
                        min={MIN_RIGHT_PANE_WIDTH}
                        max={paneLayout.rightMax}
                        defaultValue={DEFAULT_RIGHT_PANE_WIDTH}
                        onResize={(value) =>
                          setRightPaneWidth(
                            clamp(
                              value,
                              MIN_RIGHT_PANE_WIDTH,
                              paneLayout.rightMax,
                            ),
                          )
                        }
                      />
                      <Inspector
                        qualityRunId={activeRunId}
                        qualityRefreshKey={runView.activities.length}
                        mode={inspectorMode}
                        projectName={selectedProject?.name ?? "No project"}
                        diff={runView.diff}
                        pendingApproval={runView.pendingApproval}
                        approvalScope={`${selectedSessionId ?? ""}:${activeRunId ?? ""}`}
                        usage={runView.usage}
                        efficiencyReceipts={efficiencyReceipts}
                        previewDecision={
                          runPlanPreview?.routingDecision ?? null
                        }
                        efficiencyPreviewActive={showingContextPreview}
                        approvalBusy={approvalBusy || historyBusy}
                        approvalFocusRequest={approvalFocusRequest}
                        autoSafeEnabled={
                          selectedSession?.approvalMode === "auto_safe"
                        }
                        autoSafeAvailable={
                          selectedSession?.providerId === "codex"
                        }
                        autoSafeBusy={approvalModeBusy}
                        contextSelection={displayedContext}
                        contextBusy={contextBusy}
                        contextError={contextError}
                        contextIsAudit={
                          !showingContextPreview && !!activeContextAudit
                        }
                        hasContextPrompt={
                          showingContextPreview || !!activeContextAudit?.runId
                        }
                        contextHistoryMissing={
                          !!activeRunId &&
                          !activeContextAudit &&
                          !hasLiveSession
                        }
                        decisionCount={activeDecisionCount}
                        contextRefreshDisabled={
                          runView.runState === "running" || compressionActive
                        }
                        repositoryStatus={repositoryStatus}
                        repositoryTargetKey={
                          activeRepositoryTarget?.key ?? "no-repository"
                        }
                        repositoryDiff={repositoryDiff}
                        repositorySelectedPath={repositorySelectedPath}
                        repositoryLoading={repositoryLoading}
                        repositoryBusy={repositoryBusy}
                        repositoryError={repositoryError}
                        repositoryNotice={repositoryNotice}
                        repositoryActionRequest={repositoryActionRequest}
                        onModeChange={setInspectorMode}
                        onRefreshRepository={() => {
                          const target = repositoryTargetRef.current;
                          if (target) {
                            void reloadRepositoryStatus(target).catch(
                              () => undefined,
                            );
                          }
                        }}
                        onSelectRepositoryPath={(path) =>
                          void handleSelectRepositoryPath(path)
                        }
                        onCommitRepository={handleCommitRepository}
                        onPullRepository={handlePullRepository}
                        onPushRepository={handlePushRepository}
                        onResolveApproval={(decision, requestId) =>
                          void handleApproval(decision, requestId)
                        }
                        onAutoSafeEnabledChange={(enabled) =>
                          void handleSessionApprovalModeChange(enabled)
                        }
                        onRefreshContext={() => void handleRefreshContext()}
                        onManageDecisions={handleOpenDecisionManager}
                      />
                    </>
                  )}
              </>
            )}
          </div>

          <StatusBar
            project={selectedProject}
            runState={runView.runState}
            usage={runView.usage}
            hasLiveSession={hasLiveSession}
            hasSession={!!selectedSession}
            session={selectedSession}
            environment={
              projectEnvironments.find(
                (environment) =>
                  environment.id === selectedSession?.environmentId,
              ) ?? null
            }
            compression={latestCompression}
            compactionPending={compactionPending}
            canCompact={canCompact}
            compactDisabledReason={compactDisabledReason}
            onCompact={() => void handleCompactContext()}
          />
        </section>
        {workspaceMode === "manager" ? (
          <div
            className={`manager-workspace${managerView === "projects" && !settingsOpen && projects.length > 0 ? " has-project-list" : ""}`}
          >
            {managerView === "projects" &&
              !settingsOpen &&
              projects.length > 0 && (
                <ManagerProjects
                  projects={projects}
                  selectedProjectId={selectedProjectId}
                  busy={booting || workspaceModeBusy}
                  onSelect={(id) => void handleSelectProject(id, true, false)}
                  onAdd={() => void handleAddProject()}
                />
              )}
            <div className="manager-workspace-content">
              {(softwareHistoryAvailable ||
                discussionSummaries.length > 0 ||
                runtimeCapacity.liveSessions.length > 0) && (
                <p className="manager-suspended-notice" role="status">
                  Your existing sessions and workflows are available in
                  Advanced. Scheduled work and automatic handoffs wait while the
                  manager is open.
                </p>
              )}
              {appError && (
                <div className="error-banner" role="alert">
                  <AlertCircle size={17} />
                  <span>{appError}</span>
                  <button
                    className="icon-button"
                    type="button"
                    onClick={() => setAppError(null)}
                    aria-label="Dismiss manager error"
                  >
                    <X size={15} />
                  </button>
                </div>
              )}
              {!settingsOpen && providerNotice}
              {booting ? (
                <div className="boot-state">Loading your Forge library…</div>
              ) : (
                settingsWorkspace || (
                  <SimpleWorkspace
                    view={managerView}
                    project={selectedProject}
                    guard={managerNavigationGuard}
                    onAddProject={() => void handleAddProject()}
                    onChanged={() => {
                      simpleContentChanged.current = true;
                    }}
                  />
                )
              )}
              <footer className="manager-footer">
                <span>CNerd Forge</span>
                <span>v{__APP_VERSION__}</span>
              </footer>
            </div>
          </div>
        ) : (
          <>
            {projectSetupWorkspace}
            {settingsWorkspace}
            {workflowWorkspace}
            {schedulerWorkspace}
            {fullScreenViewOpen && (backgroundApproval || appError) && (
              <div className="app-overlay-alerts">{appAlerts}</div>
            )}
          </>
        )}
      </div>
      {workspaceModeError && (
        <div className="workspace-mode-error" role="alert">
          <span>{workspaceModeError}</span>
          <button
            className="icon-button"
            type="button"
            aria-label="Dismiss workspace mode error"
            onClick={() => setWorkspaceModeError(null)}
          >
            <X size={15} />
          </button>
        </div>
      )}
      {decisionManagerOpen && (
        <DecisionManager
          open
          projectName={selectedProject?.name ?? "this project"}
          decisions={projectDecisions}
          busy={decisionBusy}
          error={decisionError}
          onClose={handleCloseDecisionManager}
          onSave={handleSaveDecision}
          onSetState={handleDecisionState}
        />
      )}
      {pendingProjectAttachment && (
        <ProjectAttachmentDialog
          path={pendingProjectAttachment.path}
          preview={pendingProjectAttachment.preview}
          busy={projectAttachmentBusy}
          error={projectAttachmentError}
          onCancel={() => {
            if (projectAttachmentBusy) return;
            setPendingProjectAttachment(null);
            setProjectAttachmentError(null);
          }}
          onAttach={(restore, keepPortableMemory, skills) =>
            void handleConfirmProjectAttachment(
              restore,
              keepPortableMemory,
              skills,
            )
          }
        />
      )}
      {teamRunDialogOpen && selectedProject && (
        <AgentLaunchDialog
          projectId={selectedProject.id}
          projectName={selectedProject.name}
          initialProfileId={selectedProfileId ?? agentProfiles[0]?.id ?? ""}
          initialMode={launchInitialMode}
          initialObjective={
            followUpDiscussion
              ? ""
              : launchInitialMode === "collaborate"
                ? composerValue
                : (firstTaskReviewSnapshot?.prompt ?? "")
          }
          initialDiscussionTitle={followUpDiscussion?.title ?? ""}
          parentRunId={followUpDiscussion?.parentRunId ?? null}
          initialContinuationBrief={followUpDiscussion?.brief ?? ""}
          followUpCandidates={followUpDiscussion?.candidates ?? []}
          attachmentPaths={
            followUpDiscussion
              ? followUpDiscussion.candidates.map(
                  (candidate) =>
                    `${selectedProject.workspacePath.replace(/[\\/]$/, "")}/${candidate.path}`,
                )
              : launchInitialMode === "collaborate"
                ? composerAttachments.map((attachment) => attachment.path)
                : []
          }
          profiles={agentProfiles.filter(
            (profile) => profile.state === "active",
          )}
          providers={runtimeProviders}
          environments={projectEnvironments}
          machinePermissionState={machinePermissionState}
          connections={providerConnections}
          modelsByProvider={modelsByProvider}
          modelCatalogErrors={modelCatalogErrors}
          modelCatalogLoading={modelCatalogLoading}
          onRetryModels={(providerId, connectionId) =>
            void loadModelCatalog(providerId, connectionId)
          }
          onOpenProviderCapabilities={() => {
            setTeamRunDialogOpen(false);
            setSettingsInitialView("runtime-providers");
            showWorkspaceScreen("settings");
          }}
          templates={workflowTemplates}
          busy={teamRunBusy}
          error={teamRunError}
          onClose={() => {
            if (teamRunBusy) return;
            const restoreFirstTaskFocus = firstTaskReview;
            setTeamRunError(null);
            setFollowUpDiscussion(null);
            setTeamRunDialogOpen(false);
            setFirstTaskReview(false);
            setFirstTaskReviewSnapshot(null);
            setFirstTaskProgress("idle");
            setFirstTaskRetryIntent(null);
            if (restoreFirstTaskFocus) {
              window.requestAnimationFrame(() => {
                document.getElementById("first-task-input")?.focus();
              });
            }
          }}
          onStartSingle={handleLaunchSingle}
          onStartCollaboration={handleStartCollaboration}
          leadSpecialistsAvailable={
            Boolean(liveSessionId) && selectedSession?.providerId === "codex"
          }
          onOpenLeadSpecialists={handleOpenLeadSpecialists}
          firstTask={firstTaskReview ? firstTaskReviewSnapshot : null}
          firstTaskProgress={firstTaskProgress}
          onEditTask={() => {
            if (teamRunBusy) return;
            setTeamRunDialogOpen(false);
            setFirstTaskReview(false);
            setFirstTaskReviewSnapshot(null);
            setFirstTaskProgress("idle");
            window.requestAnimationFrame(() => {
              document.getElementById("first-task-input")?.focus();
            });
          }}
        />
      )}
      {commandPaletteOpen && (
        <CommandPalette
          items={
            workspaceMode === "manager"
              ? managerCommands(commandPaletteItems)
              : commandPaletteItems.filter(
                  (item) =>
                    !item.id.startsWith("manager.") ||
                    item.id === "manager.advanced",
                )
          }
          onClose={() => setCommandPaletteOpen(false)}
        />
      )}
      {leadSpecialistsDialogOpen && selectedProject && (
        <TeamRunDialog
          projectName={selectedProject.name}
          agents={projectSetup?.agents ?? []}
          busy={teamRunBusy}
          error={teamRunError}
          onClose={() => {
            if (teamRunBusy) return;
            setTeamRunError(null);
            setLeadSpecialistsDialogOpen(false);
          }}
          onStart={handleStartLeadSpecialists}
        />
      )}
      <RuntimeCapacityDialog
        open={capacityRequest !== null}
        capacity={runtimeCapacity}
        projects={projects}
        targetLimit={
          capacityRequest?.kind === "limit" ? capacityRequest.value : null
        }
        busySessionId={capacityBusySessionId}
        error={capacityError}
        onClose={() => {
          if (capacityBusySessionId) return;
          setCapacityRequest(null);
          setCapacityError(null);
        }}
        onCloseSession={(runtime) => void handleCloseManagedRuntime(runtime)}
        onViewSession={(runtime) => void handleViewRuntimeSession(runtime)}
      />
      {projectRemovalProject && (
        <ProjectRemovalDialog
          summary={projectRemovalSummary}
          loading={projectRemovalLoading}
          busy={projectStorageActionId !== null}
          error={projectStorageError}
          onClose={closeProjectRemoval}
          onDetach={() => void handleDetachProject()}
          onExportAndDelete={() => {
            if (projectRemovalSummary) {
              void handleExportProjectHistory(projectRemovalSummary, true);
            }
          }}
          onDelete={() => void handleDeleteProjectData()}
        />
      )}
    </>
  );
}

export default App;
import type { SkillSetupPreview } from "./modules/core/portable-skills";
