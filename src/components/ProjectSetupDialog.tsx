import type { NavigationGuard } from "../modules/core/navigation-guard";
import { confirmAction } from "../modules/core/confirm";
import { ProjectDefinitionQuality } from "./DefinitionQuality";
import { portableSkillGroups } from "../modules/core/portable-skill-groups";
import { ProjectConnectionActions } from "./ProjectConnectionActions";
import { PortableSkillSetupDialog } from "./PortableSkillSetupReview";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
  type RefObject,
} from "react";
import {
  AlertTriangle,
  ArrowLeft,
  BookOpen,
  Bot,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Copy,
  Download,
  Eye,
  FileText,
  Folder,
  FolderCog,
  FolderOpen,
  Github,
  History,
  Library,
  Link2,
  LoaderCircle,
  MoveRight,
  Pencil,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Save,
  ShieldCheck,
  Sparkles,
  SquareTerminal,
  Trash2,
  Undo2,
  Unlink,
  Users,
  WrapText,
  X,
} from "lucide-react";
import {
  projectSkillCopy,
  skillCopyGroups,
  skillDate,
} from "../modules/core/skill-presentation";
import { DefinitionProposalDiff } from "./DefinitionProposalDiff";
import { AskCodexHistoryView } from "./AskCodexHistoryView";
import { ProjectRecommendationPanel } from "./ProjectRecommendationPanel";
import {
  AgentProfilesPanel,
  type EditableProfileConfiguration,
} from "./AgentProfileManager";
import {
  AgentGroupsPanel,
  type AgentGroupResumeState,
} from "./AgentGroupsPanel";
import {
  buildProjectAssetSnapshot,
  type ProjectAgentAsset,
  type ProjectSkillAsset,
} from "../modules/core/project-assets";
import type {
  AgentGroup,
  AgentProfile,
  AgentLibraryEntry,
  AskCodexHistoryEntry,
  AskCodexHistorySummary,
  BundledSkill,
  CreatorPrompts,
  DefinitionProposal,
  GitHubSourceInspection,
  GitHubSourceItem,
  GitHubSourceItemDetail,
  LibraryDefinitionMutationResult,
  LibraryImportResult,
  LibraryInventory,
  LibraryItem,
  Project,
  ProjectAssetRecommendation,
  ProjectRecommendationPreferences,
  ProjectRecommendationReport,
  ProjectDefinitionDraft,
  ProjectSetupFile,
  ProjectSetupInventory,
  ProjectSkillMutationResult,
  ProviderConnection,
  RuntimeModel,
  RuntimeProvider,
  SkillCreationResult,
  SkillInventory,
} from "../modules/core/types";

import type {
  ManagerView,
  WorkspaceMode,
} from "../modules/core/workspace-mode";

type SetupView = ManagerView | "project" | "prompts" | "history";

const CNERD_DEFAULTS_ID = "cnerd-defaults";
const CNERD_DEFAULT_ORDER = [
  "operational-integrity",
  "understand-first",
  "common-sense-ui",
  "loopy",
];

type CreatorPromptKind = "agent" | "skill" | "product-review" | "team";

const CREATOR_PROMPT_COPY: Record<
  CreatorPromptKind,
  { label: string; reference: string; description: string }
> = {
  agent: {
    label: "Agent Creator Master Prompt",
    reference: "Agent design reference · project override",
    description:
      "This is the backend Agent Architect reference Codex uses to design new agents for this project. It defines how identity, responsibilities, workflow, boundaries, tools, and validation are drafted; it is not an agent and does not change existing agents. Saving affects future drafts only, while Restore default removes this project override and returns to CNERD's built-in master prompt.",
  },
  skill: {
    label: "Skills Creator Master Prompt",
    reference: "Skill design reference · project override",
    description:
      "This is the Skill Architect reference Codex uses when proposing reusable project skills. It defines activation, workflow, safety, and validation requirements; saving affects future proposals only, while Restore default returns to CNERD's built-in master prompt.",
  },
  "product-review": {
    label: "Product Review Document Creator Master Prompt",
    reference: "PRD handoff reference · project override",
    description:
      "This reference turns a product request into a bounded, testable Product Review Document for Architect handoff. It defines product outcomes, scope, requirements, acceptance criteria, constraints, risks, assumptions, and open decisions without prematurely prescribing the architecture. Saving affects future drafts only, while Restore default returns to CNERD's built-in master prompt.",
  },
  team: {
    label: "Agent Team Creator Master Prompt",
    reference: "Team design reference · project override",
    description:
      "This project-scoped reference guides Codex when proposing portable Agent Teams: one clear lead, non-overlapping specialists, consolidated shared skills, deterministic-first behavior, bounded runtime limits, and explicit safety and validation. It does not execute teams or create workflow graphs.",
  },
};

interface ProjectSetupDialogProps {
  workspaceMode?: WorkspaceMode;
  managerView?: ManagerView;
  onManagerViewChange?: (view: ManagerView | null) => void;
  navigationGuardRef?: RefObject<NavigationGuard<ManagerView> | null>;
  project: Project;
  appliedGroup?: AgentGroup | null;
  inventory: ProjectSetupInventory | null;
  creatorPrompts: CreatorPrompts | null;
  library: LibraryInventory | null;
  skillInventory?: SkillInventory | null;
  skillInventoryBusy?: boolean;
  skillInventoryError?: string | null;
  recommendations?: ProjectRecommendationReport | null;
  recommendationsBusy?: boolean;
  recommendationsError?: string | null;
  busy: boolean;
  libraryBusy: boolean;
  error: string | null;
  libraryError: string | null;
  profiles: AgentProfile[];
  agentLibrary: AgentLibraryEntry[];
  selectedProfileId: string | null;
  bundledSkills: BundledSkill[];
  githubSources: GitHubSourceInspection[];
  githubSourceBusy: boolean;
  githubSourceError: string | null;
  askCodexHistory: AskCodexHistorySummary[];
  askCodexHistoryBusy: boolean;
  askCodexHistoryError: string | null;
  askCodexReplay: AskCodexHistoryEntry | null;
  runtimeBusy: boolean;
  providers?: RuntimeProvider[];
  connections?: ProviderConnection[];
  modelsByTarget?: Record<string, RuntimeModel[]>;
  modelCatalogErrors?: Record<string, string | null>;
  modelCatalogLoading?: Record<string, boolean>;
  onRetryModels?: (providerId: string, connectionId: string) => void;
  onReloadAgentLibrary?: () => void;
  onProjectUpdated?: (project: Project) => void;
  onClose: () => void;
  onRefresh: () => void;
  onSaveCreatorPrompt: (
    kind: CreatorPromptKind,
    prompt: string,
  ) => Promise<void>;
  onResetCreatorPrompt: (kind: CreatorPromptKind) => Promise<void>;
  onRequestCreatorPromptAiProposal: (
    kind: CreatorPromptKind,
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onAddLibraryRoot: () => void;
  onRemoveLibraryRoot: (root: string) => void;
  onRescanLibrary: () => void;
  onRefreshSkillInventory?: (forceReload?: boolean) => Promise<void>;
  onRefreshRecommendations: () => Promise<unknown>;
  onSaveRecommendationPreferences?: (
    preferences: ProjectRecommendationPreferences,
  ) => Promise<unknown>;
  onClearRecommendationPreferences?: () => Promise<unknown>;
  onAddSkillRecommendation: (
    recommendation: ProjectAssetRecommendation,
  ) => Promise<unknown>;
  onAddAgentRecommendation: (
    recommendation: ProjectAssetRecommendation,
  ) => Promise<unknown>;
  onSetSkillEnabled?: (path: string, enabled: boolean) => Promise<void>;
  onImportLibraryItem: (
    item: LibraryItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  onCopyLibraryItemToManaged: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onSaveManagedLibraryDefinition: (
    item: LibraryItem,
    sourcePath: string,
    contents: string,
  ) => Promise<LibraryDefinitionMutationResult>;
  onCreateManagedSkill: (
    name: string,
    contents: string,
    linkToProject: boolean,
  ) => Promise<SkillCreationResult>;
  onDuplicateManagedSkill: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onDeleteManagedSkill: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onOpenLibrarySkillLocation: (
    item: LibraryItem,
    sourcePath: string,
    action: "reveal" | "terminal",
  ) => Promise<void>;
  onLinkLibrarySkill: (
    item: LibraryItem,
  ) => Promise<ProjectSkillMutationResult>;
  onUnlinkLibrarySkill: (
    item: LibraryItem,
  ) => Promise<ProjectSkillMutationResult>;
  onCreateProjectDefinition: (
    draft: ProjectDefinitionDraft,
  ) => Promise<ProjectSkillMutationResult>;
  onSaveProjectDefinition: (
    item: ProjectSetupFile,
    contents: string,
  ) => Promise<ProjectSkillMutationResult>;
  onUnlinkProjectAgent: (
    item: ProjectSetupFile,
  ) => Promise<ProjectSkillMutationResult>;
  onDeleteProjectAgent: (
    item: ProjectSetupFile,
  ) => Promise<ProjectSkillMutationResult>;
  onMoveProjectAgentToLibrary: (
    item: ProjectSetupFile,
  ) => Promise<ProjectSkillMutationResult>;
  onDeleteProjectSkill: (
    item: ProjectSetupFile,
  ) => Promise<ProjectSkillMutationResult>;
  onMoveProjectSkillToGlobal: (
    item: ProjectSetupFile,
  ) => Promise<ProjectSkillMutationResult>;
  onMaterializeLinkedProjectSkill: (
    item: ProjectSetupFile,
  ) => Promise<ProjectSkillMutationResult>;
  onRequestDefinitionAiReview: (
    item: ProjectSetupFile,
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onRequestManagedLibraryDefinitionAiReview: (
    item: LibraryItem,
    sourcePath: string,
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onRequestNewSkillProposal: (
    brief: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onRequestDefinitionAiDraft: (draft: ProjectDefinitionDraft) => void;
  onSelectProfile: (profileId: string) => void;
  onSaveProfile: (
    profileId: string,
    configuration: EditableProfileConfiguration,
  ) => Promise<boolean>;
  onCreateProfile: (
    configuration: EditableProfileConfiguration,
  ) => Promise<boolean>;
  onResetProfile: (profileId: string) => Promise<void>;
  onSetProfileState: (
    profileId: string,
    state: "active" | "archived",
  ) => Promise<void>;
  onDeleteProfile: (profileId: string) => Promise<boolean>;
  onSetDefaultProfile: (profileId: string) => Promise<void>;
  onSetAgentLink: (profileId: string, linked: boolean) => Promise<void>;
  onCopyAgentToProject: (profileId: string, replace: boolean) => Promise<void>;
  onMaterializeLinkedAgent: (profileId: string) => Promise<void>;
  onRequestProfileAiProposal: (
    profile: AgentProfile | null,
    draft: EditableProfileConfiguration,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onSetDefinitionProposalState: (
    proposalId: string,
    state: "used" | "rejected",
  ) => Promise<void>;
  onRefreshAskCodexHistory: () => Promise<void>;
  onLoadAskCodexHistoryEntry: (
    historyId: string,
  ) => Promise<AskCodexHistoryEntry>;
  onAskCodexHistoryAgain: (entry: AskCodexHistoryEntry) => Promise<void>;
  onOpenAskCodexHistoryRun: (entry: AskCodexHistoryEntry) => Promise<void>;
  historyDestinationProjects?: { id: string; name: string }[];
  onMoveAskCodexHistory?: (
    entry: AskCodexHistorySummary,
    projectId: string,
  ) => Promise<AskCodexHistoryEntry>;
  onAskCodexReplayConsumed: () => void;
  onInstallBundledSkill: (
    skill: BundledSkill,
    replace: boolean,
  ) => Promise<ProjectSkillMutationResult>;
  onRemoveBundledSkill: (
    skill: BundledSkill,
  ) => Promise<ProjectSkillMutationResult>;
  onInspectGitHubSource: (
    repositoryUrl: string,
    requestedRef: string,
    selectedPath: string,
  ) => Promise<GitHubSourceInspection>;
  onReviewGitHubSourceItems: (
    sourceId: string,
    itemIds: string[],
  ) => Promise<GitHubSourceInspection>;
  onLoadGitHubSourceItemDetail: (
    sourceId: string,
    itemId: string,
  ) => Promise<GitHubSourceItemDetail>;
  onImportGitHubSourceItem: (
    source: GitHubSourceInspection,
    item: GitHubSourceItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  onRequestGitHubSourceAiReview: (
    sourceId: string,
    itemIds: string[],
  ) => Promise<GitHubSourceInspection>;
}

export function ProjectSetupDialog({
  workspaceMode = "advanced",
  managerView,
  onManagerViewChange,
  navigationGuardRef,
  project,
  appliedGroup = null,
  inventory,
  creatorPrompts,
  library,
  skillInventory = null,
  skillInventoryBusy = false,
  skillInventoryError = null,
  recommendations = null,
  recommendationsBusy = false,
  recommendationsError = null,
  busy,
  libraryBusy,
  error,
  libraryError,
  profiles,
  agentLibrary,
  selectedProfileId,
  bundledSkills,
  githubSources,
  githubSourceBusy,
  githubSourceError,
  onInspectGitHubSource,
  onReviewGitHubSourceItems,
  onLoadGitHubSourceItemDetail,
  onImportGitHubSourceItem,
  onRequestGitHubSourceAiReview,
  askCodexHistory,
  askCodexHistoryBusy,
  askCodexHistoryError,
  askCodexReplay,
  runtimeBusy,
  providers = [],
  connections = [],
  modelsByTarget = {},
  modelCatalogErrors = {},
  modelCatalogLoading = {},
  onRetryModels,
  onReloadAgentLibrary,
  onProjectUpdated = () => undefined,
  onClose,
  onRefresh,
  onSaveCreatorPrompt,
  onResetCreatorPrompt,
  onRequestCreatorPromptAiProposal,
  onAddLibraryRoot,
  onRemoveLibraryRoot,
  onRescanLibrary,
  onRefreshSkillInventory = async () => undefined,
  onRefreshRecommendations,
  onSaveRecommendationPreferences = async () => undefined,
  onClearRecommendationPreferences = async () => undefined,
  onAddSkillRecommendation,
  onAddAgentRecommendation,
  onSetSkillEnabled = async () => undefined,
  onImportLibraryItem,
  onCopyLibraryItemToManaged,
  onSaveManagedLibraryDefinition,
  onCreateManagedSkill,
  onDuplicateManagedSkill,
  onDeleteManagedSkill,
  onOpenLibrarySkillLocation,
  onLinkLibrarySkill,
  onUnlinkLibrarySkill,
  onCreateProjectDefinition,
  onSaveProjectDefinition,
  onUnlinkProjectAgent,
  onDeleteProjectAgent,
  onMoveProjectAgentToLibrary,
  onDeleteProjectSkill,
  onMoveProjectSkillToGlobal,
  onMaterializeLinkedProjectSkill,
  onRequestDefinitionAiReview,
  onRequestManagedLibraryDefinitionAiReview,
  onRequestNewSkillProposal,
  onRequestDefinitionAiDraft,
  onSelectProfile,
  onSaveProfile,
  onCreateProfile,
  onResetProfile,
  onSetProfileState,
  onDeleteProfile,
  onSetDefaultProfile,
  onSetAgentLink,
  onCopyAgentToProject,
  onMaterializeLinkedAgent,
  onRequestProfileAiProposal,
  onSetDefinitionProposalState,
  onRefreshAskCodexHistory,
  onLoadAskCodexHistoryEntry,
  onAskCodexHistoryAgain,
  onOpenAskCodexHistoryRun,
  historyDestinationProjects,
  onMoveAskCodexHistory,
  onAskCodexReplayConsumed,
  onInstallBundledSkill,
  onRemoveBundledSkill,
}: ProjectSetupDialogProps) {
  const managerMode = workspaceMode === "manager";
  const [view, setViewState] = useState<SetupView>(
    managerMode ? (managerView ?? "agents") : "project",
  );
  const setView = useCallback(
    (next: SetupView) => {
      setViewState(next);
      if (managerMode) {
        onManagerViewChange?.(
          next === "agents" || next === "library" || next === "groups"
            ? next
            : null,
        );
      }
    },
    [managerMode, onManagerViewChange],
  );
  const [creatorPromptKind, setCreatorPromptKind] =
    useState<CreatorPromptKind>("agent");
  const [skillCreatorOpen, setSkillCreatorOpen] = useState(false);
  const [actionBusy, setActionBusy] = useState(false);
  const [groupResume, setGroupResume] = useState<AgentGroupResumeState | null>(
    null,
  );
  const [groupDirty, setGroupDirty] = useState(false);
  const [closeGroupGuard, setCloseGroupGuard] = useState(false);
  const [startAgentCreate, setStartAgentCreate] = useState(false);
  const [agentManagerView, setAgentManagerView] = useState<
    "my" | "discover" | "import"
  >("my");
  const [agentEditorDirty, setAgentEditorDirty] = useState(false);
  const [skillEditorDirty, setSkillEditorDirty] = useState(false);
  const [projectEditorDirty, setProjectEditorDirty] = useState(false);
  const [dirtyCreatorPrompts, setDirtyCreatorPrompts] = useState<
    ReadonlySet<CreatorPromptKind>
  >(() => new Set());
  const markCreatorPromptDirty = useCallback(
    (kind: CreatorPromptKind, dirty: boolean) => {
      setDirtyCreatorPrompts((previous) => {
        if (previous.has(kind) === dirty) return previous;
        const next = new Set(previous);
        if (dirty) next.add(kind);
        else next.delete(kind);
        return next;
      });
    },
    [],
  );
  const [navigationNotice, setNavigationNotice] = useState<string | null>(null);
  const [agentManagerNotice, setAgentManagerNotice] = useState<string | null>(
    null,
  );
  const [skillManagerTargetId, setSkillManagerTargetId] = useState<
    string | null
  >(null);
  const [creatorReturn, setCreatorReturn] = useState<{
    kind: "agent" | "skill";
    knownIds: string[];
  } | null>(null);
  const libraryLoadRequestedRef = useRef(false);
  const modalBusy = busy || libraryBusy || githubSourceBusy || actionBusy;
  const files = useMemo(
    () => [
      ...(inventory?.guidance ?? []),
      ...(inventory?.agents ?? []),
      ...(inventory?.skills ?? []),
    ],
    [inventory],
  );
  const assetSnapshot = useMemo(
    () =>
      buildProjectAssetSnapshot({
        project,
        profiles,
        agentLibrary,
        bundledSkills,
        skillInventory: skillInventory ?? null,
        inventory,
        appliedGroup,
      }),
    [
      agentLibrary,
      appliedGroup,
      bundledSkills,
      inventory,
      profiles,
      project,
      skillInventory,
    ],
  );
  const projectAgentCount = assetSnapshot.agents.length;
  const [portableSkillSetupOpen, setPortableSkillSetupOpen] = useState(false);
  const projectSkillCount = assetSnapshot.skills.filter(
    (skill) => skill.portable && !skill.needsAttention,
  ).length;
  const agentCountKnown = !(busy && profiles.length === 0);
  const skillCountKnown = Boolean(skillInventory || bundledSkills.length > 0);
  const projectAgentCountDisplay = agentCountKnown ? projectAgentCount : "—";
  const projectSkillCountDisplay = skillCountKnown ? projectSkillCount : "—";
  const availableAgentCount = assetSnapshot.agents.filter(
    (agent) => agent.status === "available",
  ).length;
  const availableSkillCount = assetSnapshot.skills.filter(
    (skill) => skill.status === "available",
  ).length;
  const agentHealthSummary = agentCountKnown
    ? `${projectAgentCount} connected · ${availableAgentCount} available${assetSnapshot.agentNeedsAttentionCount > 0 ? ` · ${assetSnapshot.agentNeedsAttentionCount} need attention` : ""}`
    : "Checking connected agents";
  const skillHealthSummary = skillCountKnown
    ? `${projectSkillCount} connected to project · ${availableSkillCount} available in CNerd Forge${assetSnapshot.skillNeedsAttentionCount > 0 ? ` · ${assetSnapshot.skillNeedsAttentionCount} need attention` : ""}`
    : "Checking connected skills";
  const guidanceCount = inventory?.guidance.length ?? 0;
  const portableDefinitionCount =
    (inventory?.agents.length ?? 0) +
    portableSkillGroups(inventory?.skills ?? []).length;
  const coverageSuffix = assetSnapshot.coverageComplete
    ? ""
    : " · coverage incomplete";

  const dirtyDraft =
    view === "agents" && agentEditorDirty
      ? "agent"
      : view === "library" && skillEditorDirty
        ? "skill"
        : view === "project" && projectEditorDirty
          ? "project definition"
          : view === "prompts" && dirtyCreatorPrompts.size > 0
            ? "creator prompt"
            : null;
  const checkSetupNavigation = useCallback(
    (next?: SetupView) => {
      if (next === view) return true;
      const blockingDraft =
        dirtyDraft ??
        (groupDirty && (view === "groups" || next !== "groups")
          ? "team"
          : null);
      if (blockingDraft) {
        setNavigationNotice(
          `Save or discard the current ${blockingDraft} draft before switching views.`,
        );
        return false;
      }
      setNavigationNotice(null);
      return true;
    },
    [dirtyDraft, groupDirty, view],
  );

  function selectSetupView(next: SetupView) {
    if (checkSetupNavigation(next)) setView(next);
  }

  useEffect(() => {
    if (!navigationGuardRef) return;
    navigationGuardRef.current = checkSetupNavigation;
    return () => {
      if (navigationGuardRef.current === checkSetupNavigation) {
        navigationGuardRef.current = null;
      }
    };
  }, [checkSetupNavigation, navigationGuardRef]);

  useEffect(() => {
    if (managerMode) setViewState(managerView ?? "agents");
  }, [managerMode, managerView]);

  useEffect(() => {
    if (view === "groups" && creatorReturn) {
      setCreatorReturn(null);
      setSkillCreatorOpen(false);
      setStartAgentCreate(false);
    }
  }, [creatorReturn, view]);

  useEffect(() => {
    if (!dirtyDraft && !groupDirty) setNavigationNotice(null);
  }, [dirtyDraft, groupDirty]);

  function selectAgentManagerView(next: "my" | "discover" | "import") {
    if (agentEditorDirty && agentManagerView === "my" && next !== "my") {
      setAgentManagerNotice(
        "Save or discard the current agent edits before switching views.",
      );
      return;
    }
    setAgentManagerNotice(null);
    setAgentManagerView(next);
    if (next === "import" && !library && !libraryBusy) {
      onRescanLibrary();
    }
  }

  const requestClose = useCallback(() => {
    if (view === "groups" && groupDirty) {
      setCloseGroupGuard(true);
      return;
    }
    if (checkSetupNavigation()) onClose();
  }, [checkSetupNavigation, groupDirty, onClose, view]);

  useEffect(() => {
    if (creatorReturn?.kind !== "agent" || !groupResume) return;
    const created = agentLibrary
      .map((entry) => entry.profile)
      .find((profile) => !creatorReturn.knownIds.includes(profile.id));
    if (!created) return;
    setGroupResume({
      ...groupResume,
      draft: {
        ...groupResume.draft,
        agents: groupResume.draft.agents.some(
          (agent) => agent.sourceId === created.id,
        )
          ? groupResume.draft.agents
          : [
              ...groupResume.draft.agents,
              {
                sourceKind: "library",
                sourceId: created.id,
                isDefault: groupResume.draft.agents.length === 0,
              },
            ],
      },
    });
    setCreatorReturn(null);
    setStartAgentCreate(false);
    setView("groups");
  }, [agentLibrary, creatorReturn, groupResume, setView]);

  async function createManagedSkillAndReturn(
    name: string,
    contents: string,
    linkToProject: boolean,
  ) {
    const result = await onCreateManagedSkill(name, contents, linkToProject);
    if (creatorReturn?.kind === "skill" && groupResume) {
      setGroupResume({
        ...groupResume,
        draft: {
          ...groupResume.draft,
          skillIds: groupResume.draft.skillIds.includes(result.catalogId)
            ? groupResume.draft.skillIds
            : [...groupResume.draft.skillIds, result.catalogId],
        },
      });
      setCreatorReturn(null);
      setSkillCreatorOpen(false);
      setView("groups");
    }
    return result;
  }

  useEffect(() => {
    if (managerMode) return;
    function handleKeyDown(event: KeyboardEvent) {
      if (
        event.key === "Escape" &&
        !modalBusy &&
        !document.querySelector('[role="menu"], .agent-team-picker')
      ) {
        requestClose();
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [managerMode, modalBusy, requestClose]);

  useEffect(() => {
    if (view !== "library") {
      libraryLoadRequestedRef.current = false;
      return;
    }
    if (library || libraryBusy || libraryLoadRequestedRef.current) return;
    libraryLoadRequestedRef.current = true;
    onRescanLibrary();
  }, [library, libraryBusy, onRescanLibrary, view]);

  useEffect(() => {
    if (
      managerMode ||
      !askCodexReplay ||
      askCodexReplay.projectId !== project.id
    )
      return;
    if (askCodexReplay.targetKind === "session-profile") {
      setView("agents");
    } else if (askCodexReplay.targetKind === "creator-prompt") {
      const replayKind = askCodexReplay.targetId;
      setCreatorPromptKind(
        replayKind === "skill" ||
          replayKind === "product-review" ||
          replayKind === "team"
          ? replayKind
          : "agent",
      );
      setView("prompts");
    } else if (askCodexReplay.targetKind === "new-skill") {
      setSkillCreatorOpen(true);
      setView("library");
    } else if (askCodexReplay.targetKind === "agent-team-pack") {
      setView("groups");
    } else {
      setView("project");
    }
  }, [askCodexReplay, managerMode, project.id, setView]);

  return (
    <div className="project-setup-workspace">
      {portableSkillSetupOpen && (
        <PortableSkillSetupDialog
          path={project.workspacePath}
          onClose={() => setPortableSkillSetupOpen(false)}
          onApplied={onRefresh}
        />
      )}
      <section
        className="project-setup-dialog"
        role="main"
        aria-labelledby="project-setup-title"
      >
        <header className="decision-dialog-header project-setup-header">
          <div className="project-setup-heading">
            {!managerMode && (
              <button
                className="icon-button project-setup-back"
                type="button"
                onClick={requestClose}
                disabled={modalBusy}
                aria-label="Back to workspace"
                title="Back to workspace"
              >
                <ArrowLeft size={18} />
              </button>
            )}
            <div>
              <h2 id="project-setup-title">
                {managerMode
                  ? view === "library"
                    ? "Skills"
                    : view === "groups"
                      ? "Teams"
                      : "Agents"
                  : "Project Setup — Agent & Skill Managers"}
              </h2>
              <p>
                {view === "groups"
                  ? `Reusable agent and skill packages for ${project.name}`
                  : view === "agents"
                    ? `${agentHealthSummary} · ${assetSnapshot.libraryAgentCount} in the CNERD Library${coverageSuffix}`
                    : view === "prompts"
                      ? `Master prompts used to create agents, skills, and product review documents for ${project.name}`
                      : view === "project"
                        ? `Project configuration · ${projectAgentCountDisplay} agent${projectAgentCount === 1 ? "" : "s"} · ${projectSkillCountDisplay} skill${projectSkillCount === 1 ? "" : "s"} · ${guidanceCount} guidance · ${portableDefinitionCount} portable definition${portableDefinitionCount === 1 ? "" : "s"}${coverageSuffix}`
                        : view === "library"
                          ? `${skillHealthSummary} · ${assetSnapshot.librarySkillCount} in the CNERD Library${coverageSuffix}`
                          : "Search every question sent through Ask Codex"}
              </p>
              <span
                className="project-setup-path"
                title={project.workspacePath}
              >
                {project.workspacePath}
              </span>
            </div>
          </div>
          <div className="project-setup-header-actions">
            {(view === "project" || view === "library") && (
              <button
                className="button button-primary"
                type="button"
                disabled={modalBusy || !inventory}
                onClick={() => setPortableSkillSetupOpen(true)}
              >
                Connect project skills
              </button>
            )}
            {view === "project" ? (
              <button
                className="button button-secondary project-setup-refresh"
                type="button"
                onClick={onRefresh}
                disabled={modalBusy}
              >
                {busy ? (
                  <LoaderCircle className="is-spinning" size={14} />
                ) : (
                  <RefreshCw size={14} />
                )}
                Rescan
              </button>
            ) : view === "library" ? (
              <>
                <button
                  className="button button-secondary project-setup-refresh"
                  type="button"
                  onClick={onRescanLibrary}
                  disabled={modalBusy}
                >
                  <RefreshCw
                    className={libraryBusy ? "is-spinning" : undefined}
                    size={14}
                  />
                  {libraryError && !library
                    ? "Retry library scan"
                    : "Rescan library"}
                </button>
                <button
                  className="button button-secondary project-setup-refresh"
                  type="button"
                  onClick={onAddLibraryRoot}
                  disabled={modalBusy || (library?.scanRoots.length ?? 0) >= 9}
                >
                  <Plus size={14} />
                  Add folder
                </button>
                <button
                  className="button button-primary project-setup-refresh"
                  type="button"
                  onClick={() => {
                    if (checkSetupNavigation()) setSkillCreatorOpen(true);
                  }}
                  disabled={modalBusy || skillCreatorOpen}
                >
                  <Sparkles size={14} />
                  New skill
                </button>
              </>
            ) : null}
          </div>
        </header>

        {!managerMode ? (
          <div
            className="project-setup-tabs"
            role="tablist"
            aria-label="Setup views"
          >
            <button
              type="button"
              role="tab"
              aria-selected={view === "project"}
              className={view === "project" ? "is-active" : undefined}
              onClick={() => selectSetupView("project")}
            >
              <FolderCog size={14} />
              Project Definitions
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={view === "groups"}
              className={view === "groups" ? "is-active" : undefined}
              onClick={() => selectSetupView("groups")}
            >
              <Users size={14} />
              Agent Teams
            </button>
            <button
              type="button"
              role="tab"
              aria-label="Agents"
              aria-selected={view === "agents"}
              className={view === "agents" ? "is-active" : undefined}
              onClick={() => selectSetupView("agents")}
              title={`${projectAgentCount} agents connected to ${project.name}; ${inventory?.agents.length ?? 0} portable project files`}
            >
              <Bot size={14} />
              Agents
              <span>{projectAgentCountDisplay}</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-label="Skills"
              aria-selected={view === "library"}
              className={view === "library" ? "is-active" : undefined}
              onClick={() => selectSetupView("library")}
              title={`${projectSkillCount} skills connected to ${project.name}; ${inventory?.skills.length ?? 0} portable project files`}
            >
              <Library size={14} />
              Skills
              <span>{projectSkillCountDisplay}</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={view === "prompts"}
              className={view === "prompts" ? "is-active" : undefined}
              onClick={() => selectSetupView("prompts")}
            >
              <FileText size={14} />
              Master Prompts
              <span title="Four prompts: three existing plus Agent Team Creator">
                4
              </span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={view === "history"}
              className={view === "history" ? "is-active" : undefined}
              onClick={() => selectSetupView("history")}
            >
              <History size={14} />
              History
              <span>{askCodexHistory.length}</span>
            </button>
          </div>
        ) : managerView === undefined ? (
          <div
            className="project-setup-tabs"
            role="tablist"
            aria-label="Manager views"
          >
            {(
              [
                { value: "agents", label: "Agents", Icon: Bot },
                { value: "library", label: "Skills", Icon: Library },
                { value: "groups", label: "Teams", Icon: Users },
              ] as const
            ).map(({ value, label, Icon }) => (
              <button
                key={value}
                type="button"
                role="tab"
                aria-selected={view === value}
                className={view === value ? "is-active" : undefined}
                onClick={() => selectSetupView(value)}
              >
                <Icon size={14} aria-hidden="true" />
                {label}
              </button>
            ))}
          </div>
        ) : null}
        {navigationNotice && (
          <p
            className="skills-catalog-notice manager-navigation-notice"
            role="status"
          >
            {navigationNotice}
          </p>
        )}

        {view === "groups" ? (
          <AgentGroupsPanel
            project={project}
            agentLibrary={agentLibrary}
            library={library}
            resumeState={groupResume}
            onResumeStateChange={setGroupResume}
            onDirtyChange={setGroupDirty}
            onProjectUpdated={onProjectUpdated}
            onApplied={managerMode ? undefined : onClose}
            askCodexReplay={askCodexReplay}
            onAskCodexReplayConsumed={onAskCodexReplayConsumed}
            onCopyLibraryItemToManaged={onCopyLibraryItemToManaged}
            onOpenAgents={(state) => {
              setGroupResume(state);
              setCreatorReturn({
                kind: "agent",
                knownIds: agentLibrary.map((entry) => entry.profile.id),
              });
              setStartAgentCreate(true);
              setAgentManagerView("my");
              setView("agents");
            }}
            onOpenSkills={(state) => {
              setGroupResume(state);
              setCreatorReturn({
                kind: "skill",
                knownIds: library?.items.map((item) => item.id) ?? [],
              });
              setView("library");
              setSkillCreatorOpen(true);
            }}
          />
        ) : view === "agents" ? (
          <div className="skills-workspace agent-manager-workspace">
            <nav
              className="skills-workspace-tabs"
              role="tablist"
              aria-label="Agents views"
            >
              <button
                type="button"
                role="tab"
                aria-selected={agentManagerView === "my"}
                className={agentManagerView === "my" ? "is-active" : undefined}
                onClick={() => selectAgentManagerView("my")}
              >
                My Agents
              </button>
              {!managerMode && (
                <button
                  type="button"
                  role="tab"
                  aria-selected={agentManagerView === "discover"}
                  className={
                    agentManagerView === "discover" ? "is-active" : undefined
                  }
                  onClick={() => selectAgentManagerView("discover")}
                >
                  Discover/Recommend
                </button>
              )}
              <button
                type="button"
                role="tab"
                aria-selected={agentManagerView === "import"}
                className={
                  agentManagerView === "import" ? "is-active" : undefined
                }
                onClick={() => selectAgentManagerView("import")}
              >
                Import
              </button>
            </nav>
            {agentManagerNotice && (
              <p className="skills-catalog-notice" role="status">
                {agentManagerNotice}
              </p>
            )}
            {agentManagerView === "my" ? (
              <AgentProfilesPanel
                embedded
                startCreating={startAgentCreate}
                projectName={project.name}
                profiles={profiles}
                library={agentLibrary}
                selectedProfileId={selectedProfileId}
                busy={busy}
                runtimeBusy={runtimeBusy}
                error={error}
                providers={providers}
                connections={connections}
                modelsByTarget={modelsByTarget}
                modelCatalogErrors={modelCatalogErrors}
                modelCatalogLoading={modelCatalogLoading}
                onRetryModels={onRetryModels}
                onReloadLibrary={onReloadAgentLibrary}
                onSelect={onSelectProfile}
                onSave={onSaveProfile}
                onCreate={onCreateProfile}
                onReset={onResetProfile}
                onSetState={onSetProfileState}
                onDelete={onDeleteProfile}
                onSetDefault={onSetDefaultProfile}
                onSetLink={onSetAgentLink}
                onCopyToProject={onCopyAgentToProject}
                onMaterialize={onMaterializeLinkedAgent}
                onRequestAiProposal={onRequestProfileAiProposal}
                onSetProposalState={onSetDefinitionProposalState}
                onDirtyChange={setAgentEditorDirty}
                askCodexReplay={askCodexReplay}
                onAskCodexReplayConsumed={onAskCodexReplayConsumed}
              />
            ) : agentManagerView === "discover" ? (
              <ProjectRecommendationPanel
                kind="agent"
                projectId={project.id}
                projectName={project.name}
                report={recommendations}
                busy={recommendationsBusy}
                error={recommendationsError}
                onRefresh={onRefreshRecommendations}
                onSavePreferences={onSaveRecommendationPreferences}
                onClearPreferences={onClearRecommendationPreferences}
                onAdd={onAddAgentRecommendation}
                onManageSources={() => setAgentManagerView("import")}
              />
            ) : (
              <AgentImportWorkspace
                managerMode={managerMode}
                library={library}
                busy={libraryBusy || actionBusy}
                error={libraryError}
                onAddRoot={onAddLibraryRoot}
                onRescan={onRescanLibrary}
                onImport={onImportLibraryItem}
                githubSources={githubSources}
                githubSourceBusy={githubSourceBusy}
                githubSourceError={githubSourceError}
                runtimeBusy={runtimeBusy}
                onInspectGitHubSource={onInspectGitHubSource}
                onReviewGitHubSourceItems={onReviewGitHubSourceItems}
                onLoadGitHubSourceItemDetail={onLoadGitHubSourceItemDetail}
                onImportGitHubSourceItem={onImportGitHubSourceItem}
                onRequestGitHubSourceAiReview={onRequestGitHubSourceAiReview}
              />
            )}
          </div>
        ) : view === "project" ? (
          <ProjectFilesView
            key={project.id}
            onDirtyChange={setProjectEditorDirty}
            projectId={project.id}
            onConnectionRemoved={onProjectUpdated}
            inventory={inventory}
            files={files}
            bundledSkills={bundledSkills}
            projectAgents={assetSnapshot.agents}
            projectSkills={assetSnapshot.skills}
            appliedGroup={appliedGroup}
            busy={busy}
            error={error}
            actionBusy={actionBusy}
            runtimeBusy={runtimeBusy}
            onCreate={async (draft) => {
              setActionBusy(true);
              try {
                return await onCreateProjectDefinition(draft);
              } finally {
                setActionBusy(false);
              }
            }}
            onSave={async (item, contents) => {
              setActionBusy(true);
              try {
                return await onSaveProjectDefinition(item, contents);
              } finally {
                setActionBusy(false);
              }
            }}
            onUnlink={async (item) => {
              setActionBusy(true);
              try {
                return await onUnlinkProjectAgent(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onDelete={async (item) => {
              setActionBusy(true);
              try {
                return item.kind === "agent"
                  ? await onDeleteProjectAgent(item)
                  : await onDeleteProjectSkill(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onMoveToGlobal={async (item) => {
              setActionBusy(true);
              try {
                return item.kind === "agent"
                  ? await onMoveProjectAgentToLibrary(item)
                  : await onMoveProjectSkillToGlobal(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onMaterialize={async (item) => {
              setActionBusy(true);
              try {
                return await onMaterializeLinkedProjectSkill(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onInstallBundled={async (skill, replace) => {
              setActionBusy(true);
              try {
                return await onInstallBundledSkill(skill, replace);
              } finally {
                setActionBusy(false);
              }
            }}
            onRemoveBundled={async (skill) => {
              setActionBusy(true);
              try {
                return await onRemoveBundledSkill(skill);
              } finally {
                setActionBusy(false);
              }
            }}
            onRequestAiReview={onRequestDefinitionAiReview}
            onSetProposalState={onSetDefinitionProposalState}
            onRequestAiDraft={onRequestDefinitionAiDraft}
            onOpenAgents={(profileId) => {
              if (!checkSetupNavigation("agents")) return;
              onSelectProfile(profileId);
              setView("agents");
            }}
            onOpenSkills={(skillId) => {
              if (!checkSetupNavigation("library")) return;
              setSkillManagerTargetId(skillId);
              setView("library");
            }}
            onOpenTeam={() => selectSetupView("groups")}
            askCodexReplay={askCodexReplay}
            onAskCodexReplayConsumed={onAskCodexReplayConsumed}
          />
        ) : view === "library" ? (
          <SkillsCenterView
            managerMode={managerMode}
            editorDirty={skillEditorDirty}
            onDirtyChange={setSkillEditorDirty}
            projectId={project.id}
            projectName={project.name}
            projectSkills={assetSnapshot.skills}
            initialSelectedSkillId={skillManagerTargetId}
            bundledSkills={bundledSkills}
            library={library}
            skillInventory={skillInventory}
            skillInventoryBusy={skillInventoryBusy}
            skillInventoryError={skillInventoryError}
            recommendations={recommendations}
            recommendationsBusy={recommendationsBusy}
            recommendationsError={recommendationsError}
            busy={libraryBusy}
            actionBusy={actionBusy}
            runtimeBusy={runtimeBusy}
            error={libraryError}
            creatorOpen={skillCreatorOpen}
            onCloseCreator={() => setSkillCreatorOpen(false)}
            onAddRoot={onAddLibraryRoot}
            onRemoveRoot={onRemoveLibraryRoot}
            githubSources={githubSources}
            githubSourceBusy={githubSourceBusy}
            githubSourceError={githubSourceError}
            onInspectGitHubSource={onInspectGitHubSource}
            onReviewGitHubSourceItems={onReviewGitHubSourceItems}
            onLoadGitHubSourceItemDetail={onLoadGitHubSourceItemDetail}
            onImportGitHubSourceItem={onImportGitHubSourceItem}
            onRequestGitHubSourceAiReview={onRequestGitHubSourceAiReview}
            onRefreshSkillInventory={onRefreshSkillInventory}
            onRefreshRecommendations={onRefreshRecommendations}
            onSaveRecommendationPreferences={onSaveRecommendationPreferences}
            onClearRecommendationPreferences={onClearRecommendationPreferences}
            onAddSkillRecommendation={onAddSkillRecommendation}
            onSetSkillEnabled={onSetSkillEnabled}
            onImport={async (item, replace) => {
              setActionBusy(true);
              try {
                return await onImportLibraryItem(item, replace);
              } finally {
                setActionBusy(false);
              }
            }}
            onCopyToManaged={async (item) => {
              setActionBusy(true);
              try {
                return await onCopyLibraryItemToManaged(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onSaveManaged={async (item, sourcePath, contents) => {
              setActionBusy(true);
              try {
                return await onSaveManagedLibraryDefinition(
                  item,
                  sourcePath,
                  contents,
                );
              } finally {
                setActionBusy(false);
              }
            }}
            onCreateManaged={async (name, contents, linkToProject) => {
              setActionBusy(true);
              try {
                return await createManagedSkillAndReturn(
                  name,
                  contents,
                  linkToProject,
                );
              } finally {
                setActionBusy(false);
              }
            }}
            onDuplicateManaged={async (item) => {
              setActionBusy(true);
              try {
                return await onDuplicateManagedSkill(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onDeleteManaged={async (item) => {
              setActionBusy(true);
              try {
                return await onDeleteManagedSkill(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onOpenLocation={onOpenLibrarySkillLocation}
            onLink={async (item) => {
              setActionBusy(true);
              try {
                return await onLinkLibrarySkill(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onUnlink={async (item) => {
              setActionBusy(true);
              try {
                return await onUnlinkLibrarySkill(item);
              } finally {
                setActionBusy(false);
              }
            }}
            onRemoveCopy={async (item) => {
              const projectSkill = inventory?.skills.find((skill) =>
                skill.path.endsWith(item.destinationPath),
              );
              if (!projectSkill) {
                throw new Error(
                  "The project copy could not be matched. Rescan Project Definitions, then try again.",
                );
              }
              setActionBusy(true);
              try {
                return await onDeleteProjectSkill(projectSkill);
              } finally {
                setActionBusy(false);
              }
            }}
            onInstallBundled={async (skill, replace) => {
              setActionBusy(true);
              try {
                return await onInstallBundledSkill(skill, replace);
              } finally {
                setActionBusy(false);
              }
            }}
            onMakePortable={async (item) => {
              const expectedPath = `${item.destinationPath.replace(/\/$/, "")}/SKILL.md`;
              const projectSkill = inventory?.skills.find(
                (skill) => skill.path === expectedPath,
              );
              if (!projectSkill) {
                throw new Error(
                  "The linked project skill could not be matched. Rescan Project Definitions, then try again.",
                );
              }
              setActionBusy(true);
              try {
                return await onMaterializeLinkedProjectSkill(projectSkill);
              } finally {
                setActionBusy(false);
              }
            }}
            onRequestAiReview={onRequestManagedLibraryDefinitionAiReview}
            onRequestNewSkillProposal={onRequestNewSkillProposal}
            onSetProposalState={onSetDefinitionProposalState}
            askCodexReplay={askCodexReplay}
            onAskCodexReplayConsumed={onAskCodexReplayConsumed}
          />
        ) : view === "prompts" ? (
          <section
            className="cnerd-prompts-view project-setup-body"
            aria-label="Master prompts"
          >
            <nav
              className="project-setup-nav creator-prompt-navigation"
              role="tablist"
              aria-label="Master prompt list"
            >
              <section className="project-setup-nav-section">
                <div className="project-setup-nav-heading">
                  <span>Master prompts</span>
                  <span>4</span>
                </div>
                <div className="project-setup-nav-list">
                  <button
                    id="agent-creator-prompt-tab"
                    type="button"
                    role="tab"
                    aria-selected={creatorPromptKind === "agent"}
                    aria-controls="agent-creator-prompt-panel"
                    className={`project-setup-nav-item${
                      creatorPromptKind === "agent" ? " is-active" : ""
                    }`}
                    onClick={() => setCreatorPromptKind("agent")}
                  >
                    <Bot size={15} aria-hidden="true" />
                    <span>
                      <strong>Agent Creator</strong>
                      <small>Designs specialized agents</small>
                    </span>
                  </button>
                  <button
                    id="team-creator-prompt-tab"
                    type="button"
                    role="tab"
                    aria-selected={creatorPromptKind === "team"}
                    aria-controls="team-creator-prompt-panel"
                    className={`project-setup-nav-item${
                      creatorPromptKind === "team" ? " is-active" : ""
                    }`}
                    onClick={() => setCreatorPromptKind("team")}
                  >
                    <Users size={15} aria-hidden="true" />
                    <span>
                      <strong>Agent Team Creator</strong>
                      <small>Builds portable supervised teams</small>
                    </span>
                  </button>
                  <button
                    id="skill-creator-prompt-tab"
                    type="button"
                    role="tab"
                    aria-selected={creatorPromptKind === "skill"}
                    aria-controls="skill-creator-prompt-panel"
                    className={`project-setup-nav-item${
                      creatorPromptKind === "skill" ? " is-active" : ""
                    }`}
                    onClick={() => setCreatorPromptKind("skill")}
                  >
                    <Library size={15} aria-hidden="true" />
                    <span>
                      <strong>Skills Creator</strong>
                      <small>Defines reusable skills</small>
                    </span>
                  </button>
                  <button
                    id="product-review-creator-prompt-tab"
                    type="button"
                    role="tab"
                    aria-selected={creatorPromptKind === "product-review"}
                    aria-controls="product-review-creator-prompt-panel"
                    className={`project-setup-nav-item${
                      creatorPromptKind === "product-review" ? " is-active" : ""
                    }`}
                    onClick={() => setCreatorPromptKind("product-review")}
                  >
                    <FileText size={15} aria-hidden="true" />
                    <span>
                      <strong>Product Review Document Creator</strong>
                      <small>Defines Architect-ready product scope</small>
                    </span>
                  </button>
                </div>
              </section>
            </nav>

            <section
              id="agent-creator-prompt-panel"
              className="creator-prompt-panel"
              role="tabpanel"
              aria-labelledby="agent-creator-prompt-tab"
              hidden={creatorPromptKind !== "agent"}
            >
              <CreatorPromptEditor
                onDirtyChange={markCreatorPromptDirty}
                kind="agent"
                prompt={creatorPrompts?.agent ?? null}
                busy={busy}
                error={error}
                onSave={onSaveCreatorPrompt}
                onReset={onResetCreatorPrompt}
                runtimeBusy={runtimeBusy}
                onRequestAiProposal={(draft, changeRequest, fingerprint) =>
                  onRequestCreatorPromptAiProposal(
                    "agent",
                    draft,
                    changeRequest,
                    fingerprint,
                  )
                }
                onSetProposalState={onSetDefinitionProposalState}
                askCodexReplay={askCodexReplay}
                onAskCodexReplayConsumed={onAskCodexReplayConsumed}
              />
            </section>
            <section
              id="skill-creator-prompt-panel"
              className="creator-prompt-panel"
              role="tabpanel"
              aria-labelledby="skill-creator-prompt-tab"
              hidden={creatorPromptKind !== "skill"}
            >
              <CreatorPromptEditor
                onDirtyChange={markCreatorPromptDirty}
                kind="skill"
                prompt={creatorPrompts?.skill ?? null}
                busy={busy}
                error={error}
                onSave={onSaveCreatorPrompt}
                onReset={onResetCreatorPrompt}
                runtimeBusy={runtimeBusy}
                onRequestAiProposal={(draft, changeRequest, fingerprint) =>
                  onRequestCreatorPromptAiProposal(
                    "skill",
                    draft,
                    changeRequest,
                    fingerprint,
                  )
                }
                onSetProposalState={onSetDefinitionProposalState}
                askCodexReplay={askCodexReplay}
                onAskCodexReplayConsumed={onAskCodexReplayConsumed}
              />
            </section>
            <section
              id="product-review-creator-prompt-panel"
              className="creator-prompt-panel"
              role="tabpanel"
              aria-labelledby="product-review-creator-prompt-tab"
              hidden={creatorPromptKind !== "product-review"}
            >
              <CreatorPromptEditor
                onDirtyChange={markCreatorPromptDirty}
                kind="product-review"
                prompt={creatorPrompts?.productReview ?? null}
                busy={busy}
                error={error}
                onSave={onSaveCreatorPrompt}
                onReset={onResetCreatorPrompt}
                runtimeBusy={runtimeBusy}
                onRequestAiProposal={(draft, changeRequest, fingerprint) =>
                  onRequestCreatorPromptAiProposal(
                    "product-review",
                    draft,
                    changeRequest,
                    fingerprint,
                  )
                }
                onSetProposalState={onSetDefinitionProposalState}
                askCodexReplay={askCodexReplay}
                onAskCodexReplayConsumed={onAskCodexReplayConsumed}
              />
            </section>
            <section
              id="team-creator-prompt-panel"
              className="creator-prompt-panel"
              role="tabpanel"
              aria-labelledby="team-creator-prompt-tab"
              hidden={creatorPromptKind !== "team"}
            >
              <CreatorPromptEditor
                onDirtyChange={markCreatorPromptDirty}
                kind="team"
                prompt={creatorPrompts?.team ?? null}
                busy={busy}
                error={error}
                onSave={onSaveCreatorPrompt}
                onReset={onResetCreatorPrompt}
                runtimeBusy={runtimeBusy}
                onRequestAiProposal={(draft, changeRequest, fingerprint) =>
                  onRequestCreatorPromptAiProposal(
                    "team",
                    draft,
                    changeRequest,
                    fingerprint,
                  )
                }
                onSetProposalState={onSetDefinitionProposalState}
                askCodexReplay={askCodexReplay}
                onAskCodexReplayConsumed={onAskCodexReplayConsumed}
              />
            </section>
          </section>
        ) : (
          <AskCodexHistoryView
            entries={askCodexHistory}
            destinationProjects={historyDestinationProjects}
            onMove={onMoveAskCodexHistory}
            busy={askCodexHistoryBusy}
            error={askCodexHistoryError}
            activeProjectId={project.id}
            onRefresh={onRefreshAskCodexHistory}
            onLoadEntry={onLoadAskCodexHistoryEntry}
            onAskAgain={onAskCodexHistoryAgain}
            onOpenRun={onOpenAskCodexHistoryRun}
          />
        )}
        {closeGroupGuard && (
          <div className="agent-group-apply-dialog" role="alertdialog">
            <div className="agent-group-apply-card">
              <header>
                <div>
                  <span className="eyebrow">Unsaved Agent Team</span>
                  <h3>Continue editing or discard changes?</h3>
                </div>
              </header>
              <p>
                The team draft is still available. Closing Project Setup now
                would discard those unsaved changes.
              </p>
              <footer>
                <button
                  className="button button-primary"
                  type="button"
                  onClick={() => setCloseGroupGuard(false)}
                >
                  Continue editing
                </button>
                <button
                  className="button button-danger"
                  type="button"
                  onClick={onClose}
                >
                  Discard changes
                </button>
              </footer>
            </div>
          </div>
        )}
      </section>
    </div>
  );
}

export function CreatorPromptEditor({
  onDirtyChange,
  kind,
  prompt,
  busy,
  error,
  onSave,
  onReset,
  runtimeBusy = false,
  onRequestAiProposal,
  onSetProposalState,
  askCodexReplay = null,
  onAskCodexReplayConsumed,
}: {
  onDirtyChange?: (kind: CreatorPromptKind, dirty: boolean) => void;
  kind: CreatorPromptKind;
  prompt: string | null;
  busy: boolean;
  error: string | null;
  onSave: (kind: CreatorPromptKind, prompt: string) => Promise<void>;
  onReset: (kind: CreatorPromptKind) => Promise<void>;
  runtimeBusy?: boolean;
  onRequestAiProposal?: (
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onSetProposalState?: (
    proposalId: string,
    state: "used" | "rejected",
  ) => Promise<void>;
  askCodexReplay?: AskCodexHistoryEntry | null;
  onAskCodexReplayConsumed?: () => void;
}) {
  const [draft, setDraft] = useState(prompt ?? "");
  const [savedDraft, setSavedDraft] = useState(prompt ?? "");
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);
  const [aiRequestOpen, setAiRequestOpen] = useState(false);
  const [aiChangeRequest, setAiChangeRequest] = useState("");
  const [aiBusy, setAiBusy] = useState(false);
  const [aiProposal, setAiProposal] = useState<DefinitionProposal | null>(null);
  const [undoAiDraft, setUndoAiDraft] = useState<string | null>(null);
  const promptCopy = CREATOR_PROMPT_COPY[kind];
  const label = promptCopy.label;
  const dirty = draft !== savedDraft;
  const unsavedDraft =
    dirty ||
    aiBusy ||
    Boolean(aiProposal || (aiRequestOpen && aiChangeRequest.trim()));

  useEffect(() => {
    onDirtyChange?.(kind, unsavedDraft);
    return () => onDirtyChange?.(kind, false);
  }, [kind, onDirtyChange, unsavedDraft]);

  useEffect(() => {
    if (prompt === null) return;
    setDraft(prompt);
    setSavedDraft(prompt);
    setActionError(null);
  }, [prompt]);

  useEffect(() => {
    if (
      !askCodexReplay ||
      askCodexReplay.targetKind !== "creator-prompt" ||
      askCodexReplay.targetId !== kind
    ) {
      return;
    }
    setDraft(askCodexReplay.baseInstructions);
    setSavedDraft(askCodexReplay.baseInstructions);
    setAiChangeRequest(askCodexReplay.question);
    setAiRequestOpen(true);
    setAiProposal(null);
    setActionError(null);
    setNotice(null);
    onAskCodexReplayConsumed?.();
  }, [askCodexReplay, kind, onAskCodexReplayConsumed]);

  async function save() {
    setActionError(null);
    setNotice(null);
    try {
      await onSave(kind, draft);
      setNotice(`${label} saved for this project.`);
    } catch (saveError) {
      setActionError(localErrorMessage(saveError));
    }
  }

  async function reset() {
    setActionError(null);
    setNotice(null);
    try {
      await onReset(kind);
      setConfirmReset(false);
      setNotice(`${label} restored to the built-in default.`);
    } catch (resetError) {
      setActionError(localErrorMessage(resetError));
    }
  }

  async function requestAiProposal() {
    if (!onRequestAiProposal || !aiChangeRequest.trim()) return;
    setAiBusy(true);
    setActionError(null);
    setNotice(null);
    try {
      const proposal = await onRequestAiProposal(
        draft,
        aiChangeRequest.trim(),
        await fingerprintText(draft),
      );
      setAiProposal(proposal);
      setAiRequestOpen(false);
    } catch (proposalError) {
      setActionError(localErrorMessage(proposalError));
    } finally {
      setAiBusy(false);
    }
  }

  async function applyAiProposal() {
    if (!aiProposal) return;
    if ((await fingerprintText(draft)) !== aiProposal.draftFingerprint) {
      setActionError(
        "The master prompt changed while Codex was working. Request a fresh proposal.",
      );
      return;
    }
    setUndoAiDraft(draft);
    setDraft(aiProposal.proposedInstructions);
    await onSetProposalState?.(aiProposal.id, "used");
    setAiProposal(null);
    setAiChangeRequest("");
    setNotice(
      "Codex's proposal is now in the unsaved editor. Review it, then Save prompt.",
    );
  }

  async function rejectAiProposal() {
    if (!aiProposal) return;
    await onSetProposalState?.(aiProposal.id, "rejected");
    setAiProposal(null);
    setNotice("Codex's proposal was rejected. Your prompt was not changed.");
  }

  if (prompt === null) {
    return <SetupLoading label={`Loading ${label.toLowerCase()}…`} />;
  }

  return (
    <article className="creator-prompt-editor">
      <header>
        <div>
          <span className="project-setup-kind">{promptCopy.reference}</span>
          <h3>{label}</h3>
          <p>{promptCopy.description}</p>
        </div>
        <span className="creator-prompt-badge">
          {draft.length.toLocaleString()} / 50,000
        </span>
      </header>

      {(actionError || error) && (
        <p className="decision-form-error creator-prompt-error" role="alert">
          {actionError ?? error}
        </p>
      )}
      {notice && (
        <p className="profile-notice creator-prompt-notice" role="status">
          {notice}
        </p>
      )}

      <label className="creator-prompt-field">
        <span>{label} instructions</span>
        <textarea
          value={draft}
          maxLength={50_000}
          onChange={(event) => {
            setDraft(event.currentTarget.value);
            setNotice(null);
            setConfirmReset(false);
          }}
          disabled={busy}
          spellCheck={false}
        />
      </label>

      {aiRequestOpen && (
        <div className="project-definition-ai-panel creator-prompt-ai-panel">
          <label>
            <span>What should Codex improve about this master prompt?</span>
            <textarea
              value={aiChangeRequest}
              maxLength={2_000}
              placeholder="For example: make generated masters more specialized, explicit about verification, and efficient with context."
              onChange={(event) =>
                setAiChangeRequest(event.currentTarget.value)
              }
              disabled={aiBusy}
              autoFocus
            />
          </label>
          <div>
            <span>
              A visible read-only Builder run will propose edits. Your prompt is
              not changed until you choose Use proposal.
            </span>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setAiRequestOpen(false)}
              disabled={aiBusy}
            >
              Cancel
            </button>
            <button
              className="button button-primary"
              type="button"
              onClick={() => void requestAiProposal()}
              disabled={aiBusy || !aiChangeRequest.trim()}
            >
              {aiBusy ? (
                <LoaderCircle className="is-spinning" size={14} />
              ) : (
                <Sparkles size={14} />
              )}
              Generate proposal
            </button>
          </div>
        </div>
      )}

      {aiProposal && (
        <div className="project-definition-ai-proposal creator-prompt-ai-proposal">
          <header>
            <div>
              <span>Master prompt proposal</span>
              <strong>{aiProposal.rationale}</strong>
            </div>
            <code>run {aiProposal.runId.slice(0, 8)}</code>
          </header>
          <DefinitionProposalDiff
            current={draft}
            proposed={aiProposal.proposedInstructions}
            fileName={label}
          />
          <footer>
            <span>Use proposal updates the unsaved editor only.</span>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => void rejectAiProposal()}
            >
              Reject
            </button>
            <button
              className="button button-primary"
              type="button"
              onClick={() => void applyAiProposal()}
            >
              Use proposal
            </button>
          </footer>
        </div>
      )}

      <footer>
        <div>
          {onRequestAiProposal && !aiRequestOpen && !aiProposal && (
            <button
              className="button button-secondary"
              type="button"
              onClick={() => {
                setAiRequestOpen(true);
                setAiProposal(null);
                setActionError(null);
                setNotice(null);
              }}
              disabled={busy || aiBusy || runtimeBusy}
              title={
                runtimeBusy
                  ? "Finish or cancel the active run first"
                  : "Ask Codex to improve this master prompt"
              }
            >
              <Sparkles size={14} /> Ask Codex
            </button>
          )}
          {confirmReset ? (
            <div className="creator-prompt-reset-confirm" role="alert">
              <span>
                Replace this project override with the built-in default?
              </span>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => setConfirmReset(false)}
                disabled={busy}
              >
                Cancel
              </button>
              <button
                className="button button-danger"
                type="button"
                onClick={() => void reset()}
                disabled={busy}
              >
                Restore default
              </button>
            </div>
          ) : (
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setConfirmReset(true)}
              disabled={busy}
            >
              <RotateCcw size={14} /> Restore default
            </button>
          )}
        </div>
        <div>
          {undoAiDraft !== null && (
            <button
              className="button button-secondary"
              type="button"
              onClick={() => {
                setDraft(undoAiDraft);
                setUndoAiDraft(null);
                setNotice("Codex's proposal was undone.");
              }}
              disabled={busy || aiBusy}
            >
              <Undo2 size={14} /> Undo Codex
            </button>
          )}
          <button
            className="button button-secondary"
            type="button"
            onClick={() => {
              setDraft(savedDraft);
              setNotice(null);
              setActionError(null);
            }}
            disabled={busy || !dirty}
          >
            <Undo2 size={14} /> Undo edits
          </button>
          <button
            className="button button-primary"
            type="button"
            onClick={() => void save()}
            disabled={busy || !dirty || !draft.trim()}
          >
            {busy ? (
              <LoaderCircle className="is-spinning" size={14} />
            ) : (
              <Save size={14} />
            )}
            Save prompt
          </button>
        </div>
      </footer>
    </article>
  );
}

function ProjectFilesView({
  onDirtyChange,
  projectId,
  onConnectionRemoved,
  inventory,
  files,
  bundledSkills,
  projectAgents,
  projectSkills,
  appliedGroup,
  busy,
  error,
  actionBusy,
  runtimeBusy,
  onCreate,
  onSave,
  onUnlink,
  onDelete,
  onMoveToGlobal,
  onMaterialize,
  onInstallBundled,
  onRemoveBundled,
  onRequestAiReview,
  onSetProposalState,
  onRequestAiDraft,
  onOpenAgents,
  onOpenSkills,
  onOpenTeam,
  askCodexReplay,
  onAskCodexReplayConsumed,
}: {
  onDirtyChange: (dirty: boolean) => void;
  projectId: string;
  onConnectionRemoved: (project: Project) => void;
  inventory: ProjectSetupInventory | null;
  files: ProjectSetupFile[];
  bundledSkills: BundledSkill[];
  projectAgents: ProjectAgentAsset[];
  projectSkills: ProjectSkillAsset[];
  appliedGroup: AgentGroup | null;
  busy: boolean;
  error: string | null;
  actionBusy: boolean;
  runtimeBusy: boolean;
  onCreate: (
    draft: ProjectDefinitionDraft,
  ) => Promise<ProjectSkillMutationResult>;
  onSave: (
    item: ProjectSetupFile,
    contents: string,
  ) => Promise<ProjectSkillMutationResult>;
  onUnlink: (item: ProjectSetupFile) => Promise<ProjectSkillMutationResult>;
  onDelete: (item: ProjectSetupFile) => Promise<ProjectSkillMutationResult>;
  onMoveToGlobal: (
    item: ProjectSetupFile,
  ) => Promise<ProjectSkillMutationResult>;
  onMaterialize: (
    item: ProjectSetupFile,
  ) => Promise<ProjectSkillMutationResult>;
  onInstallBundled: (
    skill: BundledSkill,
    replace: boolean,
  ) => Promise<ProjectSkillMutationResult>;
  onRemoveBundled: (skill: BundledSkill) => Promise<ProjectSkillMutationResult>;
  onRequestAiReview: (
    item: ProjectSetupFile,
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onSetProposalState: (
    proposalId: string,
    state: "used" | "rejected",
  ) => Promise<void>;
  onRequestAiDraft: (draft: ProjectDefinitionDraft) => void;
  onOpenAgents: (profileId: string) => void;
  onOpenSkills: (skillId: string) => void;
  onOpenTeam: () => void;
  askCodexReplay: AskCodexHistoryEntry | null;
  onAskCodexReplayConsumed: () => void;
}) {
  const [selectedId, setSelectedId] = useState<string | null>(
    files[0]?.id ?? CNERD_DEFAULTS_ID,
  );
  const [pendingSelectionPath, setPendingSelectionPath] = useState<
    string | null
  >(null);
  const [creating, setCreating] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [confirmAction, setConfirmAction] = useState<"delete" | "move" | null>(
    null,
  );
  const [contextMenu, setContextMenu] = useState<{
    itemId: string;
    x: number;
    y: number;
  } | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<ProjectSkillMutationResult | null>(null);
  const [aiRequestOpen, setAiRequestOpen] = useState(false);
  const [aiChangeRequest, setAiChangeRequest] = useState("");
  const [aiBusy, setAiBusy] = useState(false);
  const [aiProposal, setAiProposal] = useState<DefinitionProposal | null>(null);
  const [aiError, setAiError] = useState<string | null>(null);
  const [undoAiDraft, setUndoAiDraft] = useState<string | null>(null);
  const [aiNotice, setAiNotice] = useState<string | null>(null);
  const defaultsSelected = !creating && selectedId === CNERD_DEFAULTS_ID;
  const selected =
    creating || defaultsSelected
      ? null
      : (files.find((item) => item.id === selectedId) ?? files[0] ?? null);
  const editing = selected?.id === editingId;
  const dirty = editing && draft !== selected?.contentPreview;
  const unsavedDraft =
    creating ||
    dirty ||
    aiBusy ||
    Boolean(aiProposal || (aiRequestOpen && aiChangeRequest.trim()));

  useEffect(() => {
    onDirtyChange(unsavedDraft);
    return () => onDirtyChange(false);
  }, [onDirtyChange, unsavedDraft]);

  useEffect(() => {
    const pendingItem = pendingSelectionPath
      ? files.find((item) => pendingSelectionPath.endsWith(`/${item.path}`))
      : null;
    if (pendingItem) {
      setSelectedId(pendingItem.id);
      setPendingSelectionPath(null);
      return;
    }
    setSelectedId((current) =>
      current === CNERD_DEFAULTS_ID || files.some((item) => item.id === current)
        ? current
        : CNERD_DEFAULTS_ID,
    );
    setEditingId((current) =>
      files.some((item) => item.id === current) ? current : null,
    );
  }, [files, pendingSelectionPath]);

  useEffect(() => {
    setActionError(null);
  }, [inventory?.scannedAt]);

  useEffect(() => {
    setAiRequestOpen(false);
    setAiProposal(null);
    setAiError(null);
    setAiNotice(null);
    setUndoAiDraft(null);
  }, [selected?.id]);

  useEffect(() => {
    if (!askCodexReplay || !askCodexReplay.targetKind.startsWith("project-")) {
      return;
    }
    const item = files.find(
      (candidate) =>
        candidate.path === askCodexReplay.targetPath ||
        candidate.path === askCodexReplay.targetId,
    );
    if (!item) {
      if (!busy) {
        setActionError(
          `The original target ${askCodexReplay.targetName} is no longer available. The question remains in History for copying.`,
        );
        onAskCodexReplayConsumed();
      }
      return;
    }
    if (selected?.id !== item.id) {
      setSelectedId(item.id);
      return;
    }
    setCreating(false);
    setConfirmAction(null);
    setActionError(null);
    setNotice(null);
    setDraft(item.contentPreview || starterContentsFor(item));
    setEditingId(item.id);
    setAiChangeRequest(askCodexReplay.question);
    setAiRequestOpen(true);
    setAiProposal(null);
    setAiError(null);
    setAiNotice(null);
    onAskCodexReplayConsumed();
  }, [askCodexReplay, busy, files, onAskCodexReplayConsumed, selected]);

  useEffect(() => {
    if (!contextMenu) return;
    const close = () => setContextMenu(null);
    window.addEventListener("click", close);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
    };
  }, [contextMenu]);

  function selectItem(id: string) {
    if (actionBusy) return;
    if (dirty && id !== selected?.id) {
      setActionError(
        "Save or cancel the current definition edits before switching files.",
      );
      return;
    }
    setSelectedId(id);
    setCreating(false);
    setEditingId(null);
    setConfirmAction(null);
    setActionError(null);
  }

  function selectDefaults() {
    if (actionBusy) return;
    if (dirty) {
      setActionError(
        "Save or cancel the current definition edits before switching sections.",
      );
      return;
    }
    setSelectedId(CNERD_DEFAULTS_ID);
    setCreating(false);
    setEditingId(null);
    setConfirmAction(null);
    setActionError(null);
  }

  async function setBundledSkillEnabled(
    skill: BundledSkill,
    enabled: boolean,
    replace = false,
  ) {
    setActionError(null);
    setNotice(null);
    try {
      const result = enabled
        ? await onInstallBundled(skill, replace)
        : await onRemoveBundled(skill);
      setNotice({
        ...result,
        action: enabled ? "enabled-default" : "disabled-default",
      });
    } catch (skillError) {
      setActionError(localErrorMessage(skillError));
    }
  }

  function beginEdit(item: ProjectSetupFile) {
    setSelectedId(item.id);
    setConfirmAction(null);
    setActionError(null);
    setNotice(null);
    if (!item.editable) {
      setActionError(
        item.scope === "linked"
          ? "Make a project copy before editing this linked global skill."
          : "This definition cannot be edited safely in place.",
      );
      return;
    }
    if (item.previewTruncated) {
      setActionError(
        "This definition is larger than the safe in-app preview. Edit it in a full file editor.",
      );
      return;
    }
    setDraft(item.contentPreview || starterContentsFor(item));
    setEditingId(item.id);
  }

  function showDefinitionMenu(item: ProjectSetupFile, x: number, y: number) {
    if (dirty) {
      setActionError(
        "Save or cancel the current definition edits before opening actions.",
      );
      return;
    }
    setSelectedId(item.id);
    setActionError(null);
    setContextMenu({
      itemId: item.id,
      x: Math.max(8, Math.min(x, window.innerWidth - 276)),
      y: Math.max(8, Math.min(y, window.innerHeight - 220)),
    });
  }

  function openDefinitionMenu(
    item: ProjectSetupFile,
    event: ReactMouseEvent<HTMLButtonElement>,
  ) {
    event.preventDefault();
    event.stopPropagation();
    showDefinitionMenu(item, event.clientX, event.clientY);
  }

  function openDefinitionMenuFromKeyboard(
    item: ProjectSetupFile,
    event: ReactKeyboardEvent<HTMLButtonElement>,
  ) {
    if (
      event.key !== "ContextMenu" &&
      !(event.shiftKey && event.key === "F10")
    ) {
      return;
    }
    event.preventDefault();
    const bounds = event.currentTarget.getBoundingClientRect();
    showDefinitionMenu(item, bounds.left + 24, bounds.top + 24);
  }

  async function saveDefinition(item: ProjectSetupFile) {
    setActionError(null);
    setNotice(null);
    try {
      const result = await onSave(item, draft);
      setNotice(result);
      setEditingId(null);
    } catch (saveError) {
      setActionError(localErrorMessage(saveError));
    }
  }

  async function createDefinition(draftDefinition: ProjectDefinitionDraft) {
    setActionError(null);
    setNotice(null);
    try {
      const result = await onCreate(draftDefinition);
      setNotice(result);
      setCreating(false);
      setPendingSelectionPath(result.projectPath);
    } catch (createError) {
      setActionError(localErrorMessage(createError));
      throw createError;
    }
  }

  async function runConfirmedAction(item: ProjectSetupFile) {
    if (!confirmAction) return;
    setActionError(null);
    setNotice(null);
    try {
      const result =
        confirmAction === "delete"
          ? await onDelete(item)
          : await onMoveToGlobal(item);
      setNotice(result);
      setConfirmAction(null);
      setEditingId(null);
    } catch (actionFailure) {
      setActionError(localErrorMessage(actionFailure));
    }
  }

  async function materializeLinkedSkill(item: ProjectSetupFile) {
    setActionError(null);
    setNotice(null);
    try {
      const result = await onMaterialize(item);
      setNotice(result);
      setSelectedId(item.id);
    } catch (actionFailure) {
      setActionError(localErrorMessage(actionFailure));
    }
  }

  async function unlinkLinkedAgent(item: ProjectSetupFile) {
    setActionError(null);
    setNotice(null);
    try {
      const result = await onUnlink(item);
      setNotice(result);
      setEditingId(null);
    } catch (actionFailure) {
      setActionError(localErrorMessage(actionFailure));
    }
  }

  function openAiEditor(item: ProjectSetupFile) {
    if (!matchesEditableDefinition(item)) {
      setActionError(
        "AI proposals are available for editable project agents and skills.",
      );
      return;
    }
    if (!editing) beginEdit(item);
    setAiRequestOpen(true);
    setAiProposal(null);
    setAiError(null);
    setAiNotice(null);
  }

  async function requestAiProposal() {
    if (!selected || !aiChangeRequest.trim()) return;
    const currentDraft = editing
      ? draft
      : selected.contentPreview || starterContentsFor(selected);
    setAiBusy(true);
    setAiError(null);
    try {
      const fingerprint = await fingerprintText(currentDraft);
      setAiProposal(
        await onRequestAiReview(
          selected,
          currentDraft,
          aiChangeRequest.trim(),
          fingerprint,
        ),
      );
      setAiRequestOpen(false);
    } catch (proposalError) {
      setAiError(localErrorMessage(proposalError));
    } finally {
      setAiBusy(false);
    }
  }

  async function applyAiProposal() {
    if (!aiProposal || !selected) return;
    const currentDraft = editing
      ? draft
      : selected.contentPreview || starterContentsFor(selected);
    if ((await fingerprintText(currentDraft)) !== aiProposal.draftFingerprint) {
      setAiError(
        "The definition draft changed while AI was working. Request a fresh proposal.",
      );
      return;
    }
    setUndoAiDraft(currentDraft);
    setDraft(aiProposal.proposedInstructions);
    setEditingId(selected.id);
    await onSetProposalState(aiProposal.id, "used");
    setAiProposal(null);
    setAiNotice(
      "AI proposal added to the unsaved file draft. Review it, then Save changes.",
    );
  }

  async function rejectAiProposal() {
    if (!aiProposal) return;
    await onSetProposalState(aiProposal.id, "rejected");
    setAiProposal(null);
    setAiNotice("AI proposal rejected. The file draft was not changed.");
  }

  if (!inventory && error) {
    return (
      <SetupError
        message={`${error} Check that the project folder is available, reconnect its drive if needed, then select Rescan.`}
      />
    );
  }

  if (busy && !inventory) {
    return (
      <SetupLoading label="Examining project guidance, agents, and skills…" />
    );
  }

  return (
    <>
      {(error || actionError) && (
        <SetupError message={actionError ?? error ?? ""} />
      )}
      {notice && <ProjectSkillNotice result={notice} />}
      {aiError && <SetupError message={aiError} />}
      {aiNotice && (
        <div className="project-definition-ai-notice" role="status">
          <span>{aiNotice}</span>
          {undoAiDraft !== null && (
            <button
              className="button button-secondary"
              type="button"
              onClick={() => {
                setDraft(undoAiDraft);
                setUndoAiDraft(null);
                setAiNotice("AI proposal undone.");
              }}
              disabled={actionBusy}
            >
              <Undo2 size={14} /> Undo
            </button>
          )}
        </div>
      )}
      {aiRequestOpen && (
        <div className="project-definition-ai-panel">
          <label>
            <span>What should AI improve?</span>
            <textarea
              value={aiChangeRequest}
              onChange={(event) =>
                setAiChangeRequest(event.currentTarget.value.slice(0, 2_000))
              }
              disabled={aiBusy}
              autoFocus
            />
          </label>
          <div>
            <span>
              A visible read-only Builder run will use only this draft and
              request.
            </span>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setAiRequestOpen(false)}
              disabled={aiBusy}
            >
              Cancel
            </button>
            <button
              className="button button-primary"
              type="button"
              onClick={() => void requestAiProposal()}
              disabled={aiBusy || !aiChangeRequest.trim()}
            >
              {aiBusy ? (
                <LoaderCircle className="is-spinning" size={14} />
              ) : (
                <Sparkles size={14} />
              )}{" "}
              Generate proposal
            </button>
          </div>
        </div>
      )}
      {aiProposal && (
        <div className="project-definition-ai-proposal">
          <header>
            <div>
              <span>AI file proposal</span>
              <strong>{aiProposal.rationale}</strong>
            </div>
            <code>run {aiProposal.runId.slice(0, 8)}</code>
          </header>
          <DefinitionProposalDiff
            current={draft}
            proposed={aiProposal.proposedInstructions}
            fileName={selected?.path ?? "Definition file"}
          />
          <footer>
            <span>Use proposal updates the unsaved editor only.</span>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => void rejectAiProposal()}
            >
              Reject
            </button>
            <button
              className="button button-primary"
              type="button"
              onClick={() => void applyAiProposal()}
            >
              Use proposal
            </button>
          </footer>
        </div>
      )}
      <div className="project-setup-body">
        <nav className="project-setup-nav" aria-label="Project setup files">
          <button
            className="project-setup-create-button"
            type="button"
            onClick={() => {
              if (dirty || actionBusy) return;
              setCreating(true);
              setEditingId(null);
              setConfirmAction(null);
              setActionError(null);
            }}
            disabled={actionBusy || Boolean(dirty)}
          >
            <Plus size={14} />
            New agent or skill
          </button>
          <section className="project-setup-nav-section project-defaults-nav-section">
            <div className="project-setup-nav-heading">
              <span>Project defaults</span>
              <span>1</span>
            </div>
            <div className="project-setup-nav-list">
              <button
                className={`project-setup-nav-item${defaultsSelected ? " is-active" : ""}`}
                type="button"
                onClick={selectDefaults}
                aria-current={defaultsSelected ? "page" : undefined}
              >
                <ShieldCheck size={15} aria-hidden="true" />
                <span>
                  <strong>CNERD defaults</strong>
                  <small>
                    {bundledSkills.filter((skill) => skill.core).length} always
                    on · {bundledSkills.filter((skill) => !skill.core).length}{" "}
                    optional
                  </small>
                </span>
              </button>
            </div>
          </section>
          <section className="project-setup-nav-section">
            <div className="project-setup-nav-heading">
              <span>Applied Agent Team</span>
              <span>{appliedGroup ? 1 : 0}</span>
            </div>
            {appliedGroup ? (
              <div className="project-setup-nav-list">
                <ProjectConnectionActions
                  projectId={projectId}
                  kind="team"
                  id={appliedGroup.id}
                  name={appliedGroup.name}
                  disabled={actionBusy || Boolean(dirty)}
                  onRemoved={onConnectionRemoved}
                >
                  <button
                    className="project-setup-nav-item"
                    type="button"
                    onClick={onOpenTeam}
                  >
                    <Users size={15} aria-hidden="true" />
                    <span>
                      <strong>{appliedGroup.name}</strong>
                      <small>
                        {appliedGroup.agents.length} agents ·{" "}
                        {appliedGroup.skills.length} shared skills
                      </small>
                    </span>
                    <ChevronRight size={13} aria-hidden="true" />
                  </button>
                </ProjectConnectionActions>
              </div>
            ) : (
              <p className="project-setup-section-empty">No team applied</p>
            )}
          </section>
          <ProjectAssetSection
            title="Connected agents"
            projectId={projectId}
            disabled={actionBusy || Boolean(dirty)}
            onRemoved={onConnectionRemoved}
            kind="agent"
            items={projectAgents}
            onOpen={(id) => {
              const asset = projectAgents.find((item) => item.id === id);
              const matches = (inventory?.agents ?? []).filter((file) =>
                asset?.references.includes(file.path),
              );
              if (matches.length === 1) selectItem(matches[0].id);
              else onOpenAgents(id);
            }}
          />
          <ProjectAssetSection
            title="Connected skills"
            projectId={projectId}
            disabled={actionBusy || Boolean(dirty)}
            onRemoved={onConnectionRemoved}
            kind="skill"
            items={projectSkills.filter(
              (skill) => skill.portable && !skill.needsAttention,
            )}
            onOpen={(id) => {
              const asset = projectSkills.find((item) => item.id === id);
              const matches = (inventory?.skills ?? []).filter((file) =>
                asset?.references.includes(file.path),
              );
              if (matches.length === 1) selectItem(matches[0].id);
              else onOpenSkills(id);
            }}
          />
          <ProjectAssetSection
            title="Other available skills"
            projectId={projectId}
            disabled={actionBusy || Boolean(dirty)}
            onRemoved={onConnectionRemoved}
            kind="skill"
            items={projectSkills.filter(
              (skill) => !skill.portable || skill.needsAttention,
            )}
            onOpen={onOpenSkills}
          />
          <SetupSection
            title="Guidance"
            items={inventory?.guidance ?? []}
            selectedId={selected?.id ?? null}
            onSelect={selectItem}
            onContextMenu={openDefinitionMenu}
            onContextMenuKey={openDefinitionMenuFromKeyboard}
          />
          <SetupSection
            title="Portable agent files"
            items={inventory?.agents ?? []}
            selectedId={selected?.id ?? null}
            onSelect={selectItem}
            onContextMenu={openDefinitionMenu}
            onContextMenuKey={openDefinitionMenuFromKeyboard}
          />
          <SetupSection
            title="Portable skill files"
            items={portableSkillGroups(inventory?.skills ?? []).map(
              (group) =>
                group.find((file) => file.id === selected?.id) ?? group[0],
            )}
            selectedId={selected?.id ?? null}
            onSelect={selectItem}
            onContextMenu={openDefinitionMenu}
            onContextMenuKey={openDefinitionMenuFromKeyboard}
          />
          {inventory &&
            (inventory.truncated || inventory.warnings.length > 0) && (
              <ScanWarning
                truncated={inventory.truncated}
                warningCount={inventory.warnings.length}
                label="Project scan"
              />
            )}
        </nav>
        {creating ? (
          <DefinitionCreator
            busy={actionBusy}
            onCancel={() => setCreating(false)}
            onCreate={createDefinition}
            onAskCodex={onRequestAiDraft}
          />
        ) : defaultsSelected ? (
          <ProjectDefaultsPreview
            skills={bundledSkills}
            busy={actionBusy}
            onSetEnabled={(skill, enabled, replace) =>
              void setBundledSkillEnabled(skill, enabled, replace)
            }
          />
        ) : selected ? (
          <SetupPreview
            locations={
              selected.kind === "skill"
                ? portableSkillGroups(inventory?.skills ?? []).find((group) =>
                    group.some((file) => file.id === selected.id),
                  )
                : undefined
            }
            onSelectLocation={selectItem}
            item={selected}
            busy={actionBusy}
            editing={editing}
            draft={draft}
            dirty={dirty}
            confirmAction={confirmAction}
            onDraftChange={setDraft}
            onEdit={() => beginEdit(selected)}
            onCancelEdit={() => {
              setEditingId(null);
              setDraft(selected.contentPreview);
              setActionError(null);
            }}
            onSave={() => void saveDefinition(selected)}
            onRequestAiReview={() => openAiEditor(selected)}
            runtimeBusy={runtimeBusy}
            onMaterialize={() => void materializeLinkedSkill(selected)}
            onCancelConfirm={() => setConfirmAction(null)}
            onConfirm={() => void runConfirmedAction(selected)}
          />
        ) : (
          <ProjectSetupEmpty onCreate={() => setCreating(true)} />
        )}
        {contextMenu && (
          <DefinitionContextMenu
            item={files.find((item) => item.id === contextMenu.itemId) ?? null}
            x={contextMenu.x}
            y={contextMenu.y}
            busy={actionBusy}
            onClose={() => setContextMenu(null)}
            onEdit={(item) => beginEdit(item)}
            onReview={(item) => openAiEditor(item)}
            onMaterialize={(item) => void materializeLinkedSkill(item)}
            onUnlink={(item) => void unlinkLinkedAgent(item)}
            onMove={(item) => {
              setSelectedId(item.id);
              setEditingId(null);
              setConfirmAction("move");
            }}
            onDelete={(item) => {
              setSelectedId(item.id);
              setEditingId(null);
              setConfirmAction("delete");
            }}
          />
        )}
      </div>
    </>
  );
}

function ProjectAssetSection({
  projectId,
  disabled,
  onRemoved,
  title,
  kind,
  items,
  onOpen,
}: {
  projectId: string;
  disabled: boolean;
  onRemoved: (project: Project) => void;
  title: string;
  kind: "agent" | "skill";
  items: Array<ProjectAgentAsset | ProjectSkillAsset>;
  onOpen: (itemId: string) => void;
}) {
  return (
    <section className="project-setup-nav-section">
      <div className="project-setup-nav-heading">
        <span>{title}</span>
        <span>{items.length}</span>
      </div>
      {items.length === 0 ? (
        <p className="project-setup-section-empty">None connected</p>
      ) : (
        <div className="project-setup-nav-list">
          {items.map((item) => (
            <ProjectConnectionActions
              key={`${kind}:${item.id}`}
              projectId={projectId}
              kind={kind}
              id={item.id}
              name={item.name}
              remainingSources={
                "inventoryItem" in item
                  ? [
                      ...new Set(
                        item.inventoryItem.locations
                          .filter(
                            (location) =>
                              location.enabled &&
                              ["codex", "plugin"].includes(location.origin) &&
                              location.scope !== "project",
                          )
                          .map(
                            (location) =>
                              location.path ??
                              location.pluginName ??
                              location.origin,
                          ),
                      ),
                    ]
                  : []
              }
              disabled={disabled}
              onRemoved={onRemoved}
            >
              <button
                className="project-setup-nav-item project-asset-nav-item"
                type="button"
                key={`${kind}:${item.id}`}
                onClick={() => onOpen(item.id)}
                title={
                  item.portable
                    ? "View project definition"
                    : `Open ${kind === "agent" ? "Agents" : "Skills"} manager`
                }
              >
                {kind === "agent" ? (
                  <Bot size={15} aria-hidden="true" />
                ) : (
                  <Library size={15} aria-hidden="true" />
                )}
                <span>
                  <strong>
                    {"displayName" in item ? item.displayName : item.name}
                  </strong>
                  <small>
                    {item.needsAttention
                      ? "inventoryItem" in item &&
                        item.inventoryItem.conflictState === "different-content"
                        ? `Needs attention · ${item.inventoryItem.locations.length} conflicting copies`
                        : `Needs attention${item.references[0] ? ` · ${item.references[0]}` : ""}`
                      : item.origins
                          .map(
                            (origin) =>
                              ({
                                "cnerd-core": "Always-on default",
                                "legacy-runtime": "Application default",
                                "applied-team": "Applied team",
                                "project-file": "Project file",
                                codex: "Provider skill",
                                plugin: "Plugin",
                              })[origin] ?? origin,
                          )
                          .join(" · ") || "Project configuration"}
                  </small>
                </span>
                <span
                  className={`project-asset-state is-${item.needsAttention ? "needs-attention" : item.status}`}
                  aria-label={
                    item.needsAttention ? "needs attention" : item.status
                  }
                />
              </button>
            </ProjectConnectionActions>
          ))}
        </div>
      )}
    </section>
  );
}

function ProjectDefaultsPreview({
  skills,
  busy,
  onSetEnabled,
}: {
  skills: BundledSkill[];
  busy: boolean;
  onSetEnabled: (
    skill: BundledSkill,
    enabled: boolean,
    replace?: boolean,
  ) => void;
}) {
  const orderedSkills = [...skills].sort((left, right) => {
    const leftIndex = CNERD_DEFAULT_ORDER.indexOf(left.name);
    const rightIndex = CNERD_DEFAULT_ORDER.indexOf(right.name);
    return (
      (leftIndex < 0 ? Number.MAX_SAFE_INTEGER : leftIndex) -
        (rightIndex < 0 ? Number.MAX_SAFE_INTEGER : rightIndex) ||
      left.displayName.localeCompare(right.displayName)
    );
  });

  return (
    <article className="project-defaults-preview">
      <header>
        <span className="project-setup-kind">Project defaults</span>
        <h3>CNERD defaults</h3>
        <p>
          A small baseline for every project. Always-on skills are supplied by
          CNERD at run time; optional skills are copied into this project only
          when you turn them on.
        </p>
      </header>
      <div className="project-defaults-list">
        {orderedSkills.map((skill) => {
          const enabled = skill.core || skill.installedState !== "missing";
          const modified = skill.installedState === "modified";
          const updateAvailable = skill.installedState === "update-available";
          const portable = skill.installedState === "exact";
          return (
            <section className="project-default-skill" key={skill.name}>
              <span className="project-default-skill-icon" aria-hidden="true">
                {skill.core ? (
                  <ShieldCheck size={17} />
                ) : (
                  <BookOpen size={17} />
                )}
              </span>
              <div>
                <strong>{skill.displayName}</strong>
                <p>{skill.description}</p>
                <small>
                  {skill.core
                    ? "Available to every CNERD session"
                    : modified
                      ? "A different project version is currently present"
                      : "Optional project skill"}
                </small>
              </div>
              <div className="project-default-toggle-control">
                {skill.core ? (
                  <button
                    className="button button-secondary project-default-copy-action"
                    type="button"
                    disabled={busy || portable}
                    onClick={async () => {
                      if (
                        (modified || updateAvailable) &&
                        !(await confirmAction(
                          updateAvailable
                            ? `Install the available ${skill.displayName} update into this project? A verified backup will be kept.`
                            : `Replace this project's ${skill.displayName} copy with the bundled version? A verified backup will be kept.`,
                        ))
                      ) {
                        return;
                      }
                      onSetEnabled(skill, true, modified || updateAvailable);
                    }}
                  >
                    {portable ? <Check size={13} /> : <Copy size={13} />}
                    {portable
                      ? "In project"
                      : updateAvailable
                        ? "Update copy"
                        : modified
                          ? "Review copy"
                          : "Add copy"}
                  </button>
                ) : (
                  <>
                    <button
                      className={`project-default-toggle${enabled ? " is-on" : ""}`}
                      type="button"
                      role="switch"
                      aria-checked={enabled}
                      aria-label={`${skill.displayName}: ${enabled ? "on" : "off"}`}
                      disabled={busy}
                      onClick={() => onSetEnabled(skill, !enabled)}
                    >
                      <span aria-hidden="true" />
                    </button>
                    <small>{enabled ? "On" : "Off"}</small>
                  </>
                )}
              </div>
            </section>
          );
        })}
        {orderedSkills.length === 0 && (
          <p className="project-defaults-empty">
            CNERD defaults are unavailable in this build.
          </p>
        )}
      </div>
      <footer>
        <ShieldCheck size={14} aria-hidden="true" />
        <span>
          Skills are selected only when a task matches, keeping unrelated
          instructions out of model context.
        </span>
      </footer>
    </article>
  );
}

function DefinitionCreator({
  busy,
  onCancel,
  onCreate,
  onAskCodex,
}: {
  busy: boolean;
  onCancel: () => void;
  onCreate: (draft: ProjectDefinitionDraft) => Promise<void>;
  onAskCodex: (draft: ProjectDefinitionDraft) => void;
}) {
  const [kind, setKind] = useState<ProjectDefinitionDraft["kind"]>("skill");
  const [provider, setProvider] =
    useState<ProjectDefinitionDraft["provider"]>("shared");
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const complete = Boolean(name && description.trim());
  const draft = { kind, provider, name, description: description.trim() };

  function changeKind(nextKind: ProjectDefinitionDraft["kind"]) {
    setKind(nextKind);
    if (nextKind === "agent" && provider === "shared") setProvider("codex");
  }

  return (
    <article className="project-setup-preview project-definition-creator">
      <header>
        <span className="project-setup-kind">New project definition</span>
        <h3>Create an agent or skill</h3>
        <p>
          Start with a valid provider template, then edit it here or ask Codex
          for a focused draft.
        </p>
      </header>
      <div className="project-definition-form">
        <div className="project-definition-field-group">
          <span className="project-definition-label">Definition type</span>
          <div
            className="project-definition-choice"
            role="group"
            aria-label="Definition type"
          >
            {(["skill", "agent"] as const).map((option) => (
              <button
                type="button"
                key={option}
                className={kind === option ? "is-active" : undefined}
                onClick={() => changeKind(option)}
                disabled={busy}
              >
                {option === "skill" ? (
                  <Sparkles size={14} />
                ) : (
                  <Bot size={14} />
                )}
                {option === "skill" ? "Skill" : "Agent"}
              </button>
            ))}
          </div>
        </div>
        <label className="project-definition-field">
          <span>Provider</span>
          <select
            value={provider}
            onChange={(event) =>
              setProvider(
                event.currentTarget.value as ProjectDefinitionDraft["provider"],
              )
            }
            disabled={busy}
          >
            {kind === "skill" && <option value="shared">Shared</option>}
            <option value="codex">Codex</option>
            <option value="claude">Claude</option>
          </select>
        </label>
        <label className="project-definition-field">
          <span>Identifier</span>
          <input
            value={name}
            onChange={(event) =>
              setName(
                event.currentTarget.value
                  .toLowerCase()
                  .replace(/\s+/g, "-")
                  .replace(/[^a-z0-9_-]/g, "")
                  .slice(0, 64),
              )
            }
            placeholder={kind === "skill" ? "release-check" : "code-reviewer"}
            disabled={busy}
            spellCheck={false}
          />
          <small>Lowercase letters, numbers, hyphens, and underscores.</small>
        </label>
        <label className="project-definition-field project-definition-field-wide">
          <span>Description</span>
          <textarea
            value={description}
            onChange={(event) =>
              setDescription(event.currentTarget.value.slice(0, 500))
            }
            placeholder={
              kind === "skill"
                ? "Describe when this skill should be used and the outcome it produces."
                : "Describe the agent's role and when a project should use it."
            }
            disabled={busy}
          />
          <small>{description.length}/500 characters</small>
        </label>
      </div>
      <footer className="project-definition-form-actions">
        <span>
          Codex help prepares a Builder task; nothing is sent automatically.
        </span>
        <div>
          <button
            className="button button-secondary"
            type="button"
            onClick={onCancel}
            disabled={busy}
          >
            Cancel
          </button>
          <button
            className="button button-secondary"
            type="button"
            onClick={() => onAskCodex(draft)}
            disabled={busy || !complete}
          >
            <Sparkles size={14} />
            Draft with Codex
          </button>
          <button
            className="button button-primary"
            type="button"
            onClick={() => void onCreate(draft).catch(() => undefined)}
            disabled={busy || !complete}
          >
            {busy ? (
              <LoaderCircle className="is-spinning" size={14} />
            ) : (
              <Plus size={14} />
            )}
            Create definition
          </button>
        </div>
      </footer>
    </article>
  );
}

function AgentImportWorkspace({
  managerMode,
  library,
  busy,
  error,
  onAddRoot,
  onRescan,
  onImport,
  githubSources,
  githubSourceBusy,
  githubSourceError,
  runtimeBusy,
  onInspectGitHubSource,
  onReviewGitHubSourceItems,
  onLoadGitHubSourceItemDetail,
  onImportGitHubSourceItem,
  onRequestGitHubSourceAiReview,
}: {
  managerMode: boolean;
  library: LibraryInventory | null;
  busy: boolean;
  error: string | null;
  onAddRoot: () => void;
  onRescan: () => void;
  onImport: (
    item: LibraryItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  githubSources: GitHubSourceInspection[];
  githubSourceBusy: boolean;
  githubSourceError: string | null;
  runtimeBusy: boolean;
  onInspectGitHubSource: (
    repositoryUrl: string,
    requestedRef: string,
    selectedPath: string,
  ) => Promise<GitHubSourceInspection>;
  onReviewGitHubSourceItems: (
    sourceId: string,
    itemIds: string[],
  ) => Promise<GitHubSourceInspection>;
  onLoadGitHubSourceItemDetail: (
    sourceId: string,
    itemId: string,
  ) => Promise<GitHubSourceItemDetail>;
  onImportGitHubSourceItem: (
    source: GitHubSourceInspection,
    item: GitHubSourceItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  onRequestGitHubSourceAiReview: (
    sourceId: string,
    itemIds: string[],
  ) => Promise<GitHubSourceInspection>;
}) {
  const [actionId, setActionId] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const agents = (library?.items ?? []).filter(
    (item) => item.kind === "agent" && item.valid,
  );

  async function importAgent(item: LibraryItem) {
    const replace = item.projectState === "modified";
    if (
      replace &&
      !(await confirmAction(
        `Replace the project-owned ${item.name} definition with this reviewed copy? A verified backup will be kept.`,
      ))
    ) {
      return;
    }
    setActionId(item.id);
    setNotice(null);
    setActionError(null);
    try {
      const result = await onImport(item, replace);
      setNotice(
        `${result.replaced ? "Replaced" : "Added"} ${item.name} in Project Definitions.`,
      );
    } catch (importError) {
      setActionError(localErrorMessage(importError));
    } finally {
      setActionId(null);
    }
  }

  return (
    <div className="skills-import-workspace agent-import-workspace">
      <section className="skills-import-section">
        <div className="definition-import-heading">
          <div>
            <span className="project-setup-kind">Folder imports</span>
            <h3>Review local agent sources</h3>
            <p>
              Scan your saved folders and add a reviewed portable agent file to
              this project.
            </p>
          </div>
          <div>
            <button
              className="button button-secondary"
              type="button"
              onClick={onRescan}
              disabled={busy}
            >
              <RefreshCw
                className={busy ? "is-spinning" : undefined}
                size={14}
              />
              Rescan
            </button>
            <button
              className="button button-secondary"
              type="button"
              onClick={onAddRoot}
              disabled={busy}
            >
              <Plus size={14} /> Add folder
            </button>
          </div>
        </div>
        {(actionError || error) && (
          <SetupError message={actionError ?? error ?? ""} />
        )}
        {notice && (
          <p className="skills-catalog-notice" role="status">
            {notice}
          </p>
        )}
        {busy && !library ? (
          <p className="skills-catalog-empty">Scanning local agent folders…</p>
        ) : agents.length === 0 ? (
          <p className="skills-catalog-empty">
            No importable agent definitions were found. Add a folder that
            contains Codex, Claude, or shared agent files.
          </p>
        ) : (
          <div className="definition-import-list">
            {agents.map((item) => (
              <article className="definition-import-row" key={item.id}>
                <div>
                  <strong>{item.name}</strong>
                  <span>{item.description || item.sourcePath}</span>
                  <small>
                    {item.provider} · {item.sourcePath}
                  </small>
                </div>
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={() => void importAgent(item)}
                  disabled={
                    busy || actionId !== null || item.projectState === "exact"
                  }
                >
                  {actionId === item.id ? (
                    <LoaderCircle className="is-spinning" size={14} />
                  ) : item.projectState === "exact" ? (
                    <Check size={14} />
                  ) : (
                    <Download size={14} />
                  )}
                  {item.projectState === "exact"
                    ? "In project"
                    : item.projectState === "modified"
                      ? "Review replacement"
                      : "Add to project"}
                </button>
              </article>
            ))}
          </div>
        )}
      </section>
      {!managerMode && (
        <section className="skills-import-section">
          <div>
            <span className="project-setup-kind">GitHub acquisition</span>
            <h3>Import agents from GitHub</h3>
            <p>
              Inspect a pinned source and review agent files before importing.
            </p>
          </div>
          <GitHubSourcesView
            kindFilter="agent"
            sources={githubSources}
            busy={githubSourceBusy}
            runtimeBusy={runtimeBusy}
            error={githubSourceError}
            onInspect={onInspectGitHubSource}
            onReview={onReviewGitHubSourceItems}
            onLoadDetail={onLoadGitHubSourceItemDetail}
            onImport={onImportGitHubSourceItem}
            onRequestAiReview={onRequestGitHubSourceAiReview}
          />
        </section>
      )}
    </div>
  );
}

function SkillsCenterView({
  managerMode,
  editorDirty,
  onDirtyChange,
  projectId,
  projectName,
  projectSkills,
  initialSelectedSkillId,
  bundledSkills,
  library,
  skillInventory,
  skillInventoryBusy,
  skillInventoryError,
  recommendations,
  recommendationsBusy,
  recommendationsError,
  busy,
  actionBusy,
  runtimeBusy,
  error,
  creatorOpen,
  onCloseCreator,
  onAddRoot,
  onRemoveRoot,
  githubSources,
  githubSourceBusy,
  githubSourceError,
  onInspectGitHubSource,
  onReviewGitHubSourceItems,
  onLoadGitHubSourceItemDetail,
  onImportGitHubSourceItem,
  onRequestGitHubSourceAiReview,
  onRefreshSkillInventory,
  onRefreshRecommendations,
  onSaveRecommendationPreferences,
  onClearRecommendationPreferences,
  onAddSkillRecommendation,
  onSetSkillEnabled,
  onImport,
  onCopyToManaged,
  onSaveManaged,
  onCreateManaged,
  onDuplicateManaged,
  onDeleteManaged,
  onOpenLocation,
  onLink,
  onUnlink,
  onRemoveCopy,
  onInstallBundled,
  onMakePortable,
  onRequestAiReview,
  onRequestNewSkillProposal,
  onSetProposalState,
  askCodexReplay,
  onAskCodexReplayConsumed,
}: {
  managerMode: boolean;
  editorDirty: boolean;
  onDirtyChange?: (dirty: boolean) => void;
  projectId: string;
  projectName: string;
  projectSkills: ProjectSkillAsset[];
  initialSelectedSkillId: string | null;
  bundledSkills: BundledSkill[];
  library: LibraryInventory | null;
  skillInventory: SkillInventory | null;
  skillInventoryBusy: boolean;
  skillInventoryError: string | null;
  recommendations: ProjectRecommendationReport | null;
  recommendationsBusy: boolean;
  recommendationsError: string | null;
  busy: boolean;
  actionBusy: boolean;
  runtimeBusy: boolean;
  error: string | null;
  creatorOpen: boolean;
  onCloseCreator: () => void;
  onAddRoot: () => void;
  onRemoveRoot: (root: string) => void;
  githubSources: GitHubSourceInspection[];
  githubSourceBusy: boolean;
  githubSourceError: string | null;
  onInspectGitHubSource: (
    repositoryUrl: string,
    requestedRef: string,
    selectedPath: string,
  ) => Promise<GitHubSourceInspection>;
  onReviewGitHubSourceItems: (
    sourceId: string,
    itemIds: string[],
  ) => Promise<GitHubSourceInspection>;
  onLoadGitHubSourceItemDetail: (
    sourceId: string,
    itemId: string,
  ) => Promise<GitHubSourceItemDetail>;
  onImportGitHubSourceItem: (
    source: GitHubSourceInspection,
    item: GitHubSourceItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  onRequestGitHubSourceAiReview: (
    sourceId: string,
    itemIds: string[],
  ) => Promise<GitHubSourceInspection>;
  onRefreshSkillInventory: (forceReload?: boolean) => Promise<void>;
  onRefreshRecommendations: () => Promise<unknown>;
  onSaveRecommendationPreferences: (
    preferences: ProjectRecommendationPreferences,
  ) => Promise<unknown>;
  onClearRecommendationPreferences: () => Promise<unknown>;
  onAddSkillRecommendation: (
    recommendation: ProjectAssetRecommendation,
  ) => Promise<unknown>;
  onSetSkillEnabled: (path: string, enabled: boolean) => Promise<void>;
  onImport: (
    item: LibraryItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  onCopyToManaged: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onSaveManaged: (
    item: LibraryItem,
    sourcePath: string,
    contents: string,
  ) => Promise<LibraryDefinitionMutationResult>;
  onCreateManaged: (
    name: string,
    contents: string,
    linkToProject: boolean,
  ) => Promise<SkillCreationResult>;
  onDuplicateManaged: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onDeleteManaged: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onOpenLocation: (
    item: LibraryItem,
    sourcePath: string,
    action: "reveal" | "terminal",
  ) => Promise<void>;
  onLink: (item: LibraryItem) => Promise<ProjectSkillMutationResult>;
  onUnlink: (item: LibraryItem) => Promise<ProjectSkillMutationResult>;
  onRemoveCopy: (item: LibraryItem) => Promise<ProjectSkillMutationResult>;
  onInstallBundled: (
    skill: BundledSkill,
    replace: boolean,
  ) => Promise<ProjectSkillMutationResult>;
  onMakePortable: (item: LibraryItem) => Promise<ProjectSkillMutationResult>;
  onRequestAiReview: (
    item: LibraryItem,
    sourcePath: string,
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onRequestNewSkillProposal: (
    brief: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onSetProposalState: (
    proposalId: string,
    proposalState: "used" | "rejected",
  ) => Promise<void>;
  askCodexReplay: AskCodexHistoryEntry | null;
  onAskCodexReplayConsumed: () => void;
}) {
  const [skillCreationNotice, setSkillCreationNotice] =
    useState<SkillCreationResult | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  if (creatorOpen) {
    return (
      <div className="skills-center-view">
        {(actionError || error) && (
          <SetupError message={actionError ?? error ?? ""} />
        )}
        <NewSkillCreator
          onDirtyChange={onDirtyChange}
          projectName={projectName}
          busy={actionBusy || busy}
          runtimeBusy={runtimeBusy}
          askCodexReplay={askCodexReplay}
          onAskCodexReplayConsumed={onAskCodexReplayConsumed}
          onCancel={onCloseCreator}
          onRequestProposal={onRequestNewSkillProposal}
          onSetProposalState={onSetProposalState}
          onCreate={onCreateManaged}
          onCreated={(result) => {
            setSkillCreationNotice(result);
            setActionError(null);
            onCloseCreator();
          }}
        />
      </div>
    );
  }

  // Keep the existing reviewed local-library editor available while an older
  // CLI cannot provide the unified catalog. A real catalog response (including
  // a structured offline issue) immediately switches to the new workspace.
  if (
    !skillInventory &&
    !skillInventoryBusy &&
    (library || bundledSkills.length > 0)
  ) {
    return (
      <div className="skills-center-view">
        {(actionError || error) && (
          <SetupError message={actionError ?? error ?? ""} />
        )}
        <section className="skills-library-intro">
          <div>
            <span className="project-setup-kind">Skills import</span>
            <h3>Review local skills</h3>
            <p>
              The Codex catalog is unavailable, so existing local import tools
              remain available.
            </p>
          </div>
        </section>
        <section
          className="skills-library-browser"
          aria-label="Available skills"
        >
          <LibraryView
            managerMode={managerMode}
            onDirtyChange={onDirtyChange}
            library={library}
            bundledSkills={bundledSkills}
            busy={busy}
            actionBusy={actionBusy}
            runtimeBusy={runtimeBusy}
            error={error}
            onAddRoot={onAddRoot}
            onRemoveRoot={onRemoveRoot}
            onImport={onImport}
            onCopyToManaged={onCopyToManaged}
            onSaveManaged={onSaveManaged}
            onDuplicateManaged={onDuplicateManaged}
            onDeleteManaged={onDeleteManaged}
            onOpenLocation={onOpenLocation}
            onLink={onLink}
            onUnlink={onUnlink}
            onRemoveCopy={onRemoveCopy}
            onRequestAiReview={onRequestAiReview}
            onSetProposalState={onSetProposalState}
          />
        </section>
      </div>
    );
  }

  return (
    <div className="skills-center-view">
      {(actionError || error) && (
        <SetupError message={actionError ?? error ?? ""} />
      )}
      {skillCreationNotice && (
        <p className="new-skill-success" role="status">
          <CheckCircle2 size={14} />
          <span>
            <strong>Skill created in the CNERD Library.</strong>
            {skillCreationNotice.projectPath
              ? ` Portable copy added to ${projectName}.`
              : " Ready to add to a project when needed."}
          </span>
        </p>
      )}
      <UnifiedSkillsWorkspace
        managerMode={managerMode}
        editorDirty={editorDirty}
        projectId={projectId}
        projectName={projectName}
        projectSkills={projectSkills}
        initialSelectedSkillId={initialSelectedSkillId}
        bundledSkills={bundledSkills}
        skillInventory={skillInventory}
        library={library}
        skillInventoryBusy={skillInventoryBusy}
        skillInventoryError={skillInventoryError}
        recommendations={recommendations}
        recommendationsBusy={recommendationsBusy}
        recommendationsError={recommendationsError}
        onRefreshSkillInventory={onRefreshSkillInventory}
        onRefreshRecommendations={onRefreshRecommendations}
        onSaveRecommendationPreferences={onSaveRecommendationPreferences}
        onClearRecommendationPreferences={onClearRecommendationPreferences}
        onAddSkillRecommendation={onAddSkillRecommendation}
        onSetSkillEnabled={onSetSkillEnabled}
        onCopyToManaged={onCopyToManaged}
        onImport={onImport}
        onInstallBundled={onInstallBundled}
        onMakePortable={onMakePortable}
        importView={
          <>
            <section className="skills-import-section">
              <div>
                <span className="project-setup-kind">Folder imports</span>
                <h3>Review local skill sources</h3>
                <p>
                  Scan bounded folders and copy reviewed skills into the CNERD
                  Library.
                </p>
              </div>
              <LibraryView
                managerMode={managerMode}
                onDirtyChange={onDirtyChange}
                library={library}
                bundledSkills={bundledSkills}
                busy={busy}
                actionBusy={actionBusy}
                runtimeBusy={runtimeBusy}
                error={error}
                onAddRoot={onAddRoot}
                onRemoveRoot={onRemoveRoot}
                onImport={onImport}
                onCopyToManaged={onCopyToManaged}
                onSaveManaged={onSaveManaged}
                onDuplicateManaged={onDuplicateManaged}
                onDeleteManaged={onDeleteManaged}
                onOpenLocation={onOpenLocation}
                onLink={onLink}
                onUnlink={onUnlink}
                onRemoveCopy={onRemoveCopy}
                onRequestAiReview={onRequestAiReview}
                onSetProposalState={onSetProposalState}
              />
            </section>
            {!managerMode && (
              <section className="skills-import-section">
                <div>
                  <span className="project-setup-kind">GitHub acquisition</span>
                  <h3>Import from GitHub</h3>
                  <p>
                    Paste a repository URL for a reviewed import. This is not
                    plugin search.
                  </p>
                </div>
                <GitHubSourcesView
                  kindFilter="skill"
                  sources={githubSources}
                  busy={githubSourceBusy}
                  runtimeBusy={runtimeBusy}
                  error={githubSourceError}
                  onInspect={onInspectGitHubSource}
                  onReview={onReviewGitHubSourceItems}
                  onLoadDetail={onLoadGitHubSourceItemDetail}
                  onImport={onImportGitHubSourceItem}
                  onRequestAiReview={onRequestGitHubSourceAiReview}
                />
              </section>
            )}
          </>
        }
      />
    </div>
  );
}

function UnifiedSkillsWorkspace({
  managerMode,
  editorDirty,
  projectId,
  projectName,
  projectSkills,
  initialSelectedSkillId,
  bundledSkills,
  skillInventory,
  library,
  skillInventoryBusy,
  skillInventoryError,
  recommendations,
  recommendationsBusy,
  recommendationsError,
  onRefreshSkillInventory,
  onRefreshRecommendations,
  onSaveRecommendationPreferences,
  onClearRecommendationPreferences,
  onAddSkillRecommendation,
  onSetSkillEnabled,
  onCopyToManaged,
  onImport,
  onInstallBundled,
  onMakePortable,
  importView,
}: {
  managerMode: boolean;
  editorDirty: boolean;
  projectId: string;
  projectName: string;
  projectSkills: ProjectSkillAsset[];
  initialSelectedSkillId: string | null;
  bundledSkills: BundledSkill[];
  skillInventory: SkillInventory | null;
  library: LibraryInventory | null;
  skillInventoryBusy: boolean;
  skillInventoryError: string | null;
  recommendations: ProjectRecommendationReport | null;
  recommendationsBusy: boolean;
  recommendationsError: string | null;
  onRefreshSkillInventory: (forceReload?: boolean) => Promise<void>;
  onRefreshRecommendations: () => Promise<unknown>;
  onSaveRecommendationPreferences: (
    preferences: ProjectRecommendationPreferences,
  ) => Promise<unknown>;
  onClearRecommendationPreferences: () => Promise<unknown>;
  onAddSkillRecommendation: (
    recommendation: ProjectAssetRecommendation,
  ) => Promise<unknown>;
  onSetSkillEnabled: (path: string, enabled: boolean) => Promise<void>;
  onCopyToManaged: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onImport: (
    item: LibraryItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  onInstallBundled: (
    skill: BundledSkill,
    replace: boolean,
  ) => Promise<ProjectSkillMutationResult>;
  onMakePortable: (item: LibraryItem) => Promise<ProjectSkillMutationResult>;
  importView: ReactNode;
}) {
  const [activeView, setActiveView] = useState<"my" | "discover" | "import">(
    "my",
  );
  const [query, setQuery] = useState("");
  const [listScope, setListScope] = useState<"project" | "library">("project");
  const [providerFilter, setProviderFilter] = useState("all");
  const [statusFilter, setStatusFilter] = useState("all");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [selectedLocationId, setSelectedLocationId] = useState<string | null>(
    null,
  );
  const [projectActionBusy, setProjectActionBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  function selectView(next: typeof activeView) {
    if (next !== activeView && editorDirty) {
      setNotice(
        "Save or cancel the current skill edits before switching views.",
      );
      return;
    }
    setNotice(null);
    setActiveView(next);
  }

  useEffect(() => {
    if (activeView === "my" && !skillInventory && !skillInventoryBusy)
      void onRefreshSkillInventory();
  }, [activeView, onRefreshSkillInventory, skillInventory, skillInventoryBusy]);

  useEffect(() => {
    if (!initialSelectedSkillId) return;
    setActiveView("my");
    setListScope("project");
    setSelectedId(initialSelectedSkillId);
  }, [initialSelectedSkillId]);

  const normalized = (value: string) =>
    value.toLowerCase().replace(/[-_]+/g, " ").replace(/\s+/g, " ").trim();
  const scopedItems =
    listScope === "project"
      ? projectSkills.map((skill) => skill.inventoryItem)
      : (skillInventory?.items ?? []);
  const providerOptions = [
    ...new Set(
      scopedItems.flatMap((item) => [
        ...item.providers,
        ...item.locations.map((location) => location.origin),
      ]),
    ),
  ]
    .filter(Boolean)
    .sort((left, right) => left.localeCompare(right));
  const filteredItems = scopedItems.filter((item) => {
    const needle = normalized(query);
    const haystack = normalized(
      [
        item.name,
        item.displayName,
        item.description,
        ...item.providers,
        ...item.locations.flatMap((location) => [
          location.origin,
          location.pluginName ?? "",
        ]),
      ].join(" "),
    );
    const queryMatches =
      !needle ||
      haystack.includes(needle) ||
      needle.split(" ").every((part) => haystack.includes(part));
    const providerMatches =
      providerFilter === "all" ||
      item.providers.includes(providerFilter) ||
      item.locations.some((location) => location.origin === providerFilter);
    const statusMatches =
      statusFilter === "all" || item.status === statusFilter;
    return queryMatches && providerMatches && statusMatches;
  });
  const filtersActive = Boolean(
    query.trim() || providerFilter !== "all" || statusFilter !== "all",
  );
  const selected =
    filteredItems.find((item) => item.id === selectedId) ??
    filteredItems[0] ??
    null;
  const currentCopy = selected ? projectSkillCopy(selected) : null;
  const coreCopy = selected?.locations.find(
    (location) => location.origin === "cnerd-core",
  );
  const matchesCore = Boolean(
    currentCopy?.fingerprint &&
    currentCopy.fingerprint === coreCopy?.fingerprint,
  );
  const currentMetadata = currentCopy?.version
    ? currentCopy
    : matchesCore
      ? coreCopy
      : currentCopy;
  const copyGroups = selected ? skillCopyGroups(selected) : [];
  const ambiguousSources =
    selected?.conflictState === "different-content" ||
    selected?.conflictState === "unknown-equivalence";
  const sourceSelectionRequired = ambiguousSources && !selectedLocationId;
  const selectedLocation = selected
    ? (selected.locations.find(
        (location) => location.id === selectedLocationId,
      ) ??
      (ambiguousSources
        ? null
        : (selected.locations.find((location) =>
            listScope === "project"
              ? location.scope === "project" ||
                location.scope === "core" ||
                location.origin === "cnerd-core"
              : location.origin === "cnerd-library",
          ) ??
          selected.locations[0] ??
          null)))
    : null;
  const selectedLibraryItem = selected
    ? (library?.items.find(
        (item) =>
          item.kind === "skill" &&
          selectedLocation?.path === item.sourcePath &&
          (!selectedLocation.fingerprint ||
            selectedLocation.fingerprint === item.fingerprint),
      ) ?? null)
    : null;
  const selectedBundledSkill = selected
    ? (bundledSkills.find(
        (skill) =>
          normalizeSkillIdentifier(skill.name) ===
            normalizeSkillIdentifier(selected.name) &&
          Boolean(selectedLocation?.fingerprint) &&
          selectedLocation?.fingerprint === skill.fingerprint,
      ) ?? null)
    : null;
  const selectedProjectState = selectedBundledSkill
    ? selectedBundledSkill.installedState
    : selectedLibraryItem
      ? selectedLibraryItem.projectState
      : selected?.locations.some((location) => location.scope === "project")
        ? "exact"
        : "unavailable";
  const selectedIsCore = Boolean(
    selectedBundledSkill?.core ||
    selected?.locations.some(
      (location) =>
        location.origin === "cnerd-core" || location.scope === "core",
    ),
  );
  const sortedItems = [...filteredItems].sort((left, right) => {
    const rank = (item: typeof left) =>
      item.locations.some((location) => location.origin === "cnerd-core")
        ? 0
        : item.locations.some((location) => location.scope === "project")
          ? 1
          : item.locations.some((location) => location.origin === "plugin")
            ? 2
            : item.locations.some(
                  (location) => location.origin === "cnerd-library",
                )
              ? 3
              : 4;
    return (
      rank(left) - rank(right) ||
      left.displayName.localeCompare(right.displayName)
    );
  });

  useEffect(() => {
    setSelectedLocationId(null);
  }, [listScope, selected?.id]);

  async function addSelectedSkillToProject() {
    if (!selected) return;
    if (sourceSelectionRequired) {
      setNotice(
        "Choose the exact source you want to use before changing the project.",
      );
      return;
    }
    setProjectActionBusy(true);
    setNotice(null);
    try {
      if (selectedBundledSkill) {
        const replace = ["modified", "update-available"].includes(
          selectedBundledSkill.installedState,
        );
        if (
          replace &&
          !(await confirmAction(
            selectedBundledSkill.installedState === "update-available"
              ? `Install the available ${selected.displayName} update into this project? A verified backup will be kept.`
              : `Replace this project's ${selected.displayName} copy with the bundled version? A verified backup will be kept.`,
          ))
        ) {
          return;
        }
        await onInstallBundled(selectedBundledSkill, replace);
        setNotice(`${selected.displayName} was copied into the project.`);
      } else if (selectedLibraryItem) {
        if (selectedLibraryItem.projectState === "linked") {
          await onMakePortable(selectedLibraryItem);
          setNotice(`${selected.displayName} is now a portable project copy.`);
        } else {
          const replace = ["modified", "update-available"].includes(
            selectedLibraryItem.projectState,
          );
          if (
            replace &&
            !(await confirmAction(
              selectedLibraryItem.projectState === "update-available"
                ? `Install the available ${selected.displayName} update into this project? A verified backup will be kept.`
                : `Replace this project's ${selected.displayName} copy with the reviewed library version? A verified backup will be kept.`,
            ))
          ) {
            return;
          }
          await onImport(selectedLibraryItem, replace);
          setNotice(`${selected.displayName} was copied into the project.`);
        }
      } else {
        setNotice(
          "This provider-managed skill cannot be copied directly. Import it into the CNERD Library first.",
        );
      }
      await onRefreshSkillInventory(true);
    } catch (error) {
      setNotice(localErrorMessage(error));
    } finally {
      setProjectActionBusy(false);
    }
  }

  return (
    <div className="skills-workspace">
      <nav
        className="skills-workspace-tabs"
        aria-label="Skills views"
        role="tablist"
      >
        <button
          type="button"
          role="tab"
          aria-selected={activeView === "my"}
          className={activeView === "my" ? "is-active" : undefined}
          onClick={() => selectView("my")}
        >
          My Skills
        </button>
        {!managerMode && (
          <button
            type="button"
            role="tab"
            aria-selected={activeView === "discover"}
            className={activeView === "discover" ? "is-active" : undefined}
            onClick={() => setActiveView("discover")}
          >
            Discover/Recommend
          </button>
        )}
        <button
          type="button"
          role="tab"
          aria-selected={activeView === "import"}
          className={activeView === "import" ? "is-active" : undefined}
          onClick={() => selectView("import")}
        >
          Import
        </button>
      </nav>
      {notice && (
        <p className="skills-catalog-notice" role="status">
          {notice}
        </p>
      )}
      {activeView === "my" && (
        <div className="skills-catalog-layout">
          <section className="skills-catalog-list" aria-label="My Skills">
            <div
              className="profile-scope-tabs skills-scope-tabs"
              role="tablist"
              aria-label="Skill sources"
            >
              <button
                type="button"
                role="tab"
                aria-selected={listScope === "project"}
                className={listScope === "project" ? "is-active" : undefined}
                onClick={() => setListScope("project")}
              >
                <FolderCog size={13} /> Available here{" "}
                <span>{projectSkills.length}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={listScope === "library"}
                className={listScope === "library" ? "is-active" : undefined}
                onClick={() => setListScope("library")}
              >
                <Library size={13} /> CNERD Library{" "}
                <span>{skillInventory?.items.length ?? "—"}</span>
              </button>
            </div>
            <div className="skills-catalog-toolbar">
              <label className="skills-search-field">
                <Search size={14} />
                <input
                  value={query}
                  onChange={(event) => setQuery(event.currentTarget.value)}
                  placeholder="Search skills"
                  aria-label="Search skills"
                />
              </label>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => void onRefreshSkillInventory(true)}
                disabled={skillInventoryBusy}
              >
                <RefreshCw
                  size={14}
                  className={skillInventoryBusy ? "is-spinning" : undefined}
                />{" "}
                Refresh
              </button>
            </div>
            <div className="skills-catalog-filters">
              <label>
                <span>Provider</span>
                <select
                  value={providerFilter}
                  onChange={(event) =>
                    setProviderFilter(event.currentTarget.value)
                  }
                  aria-label="Filter skills by provider"
                >
                  <option value="all">All providers</option>
                  {providerOptions.map((provider) => (
                    <option value={provider} key={provider}>
                      {provider}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                <span>Status</span>
                <select
                  value={statusFilter}
                  onChange={(event) =>
                    setStatusFilter(event.currentTarget.value)
                  }
                  aria-label="Filter skills by status"
                >
                  <option value="all">All statuses</option>
                  <option value="available">Available</option>
                  <option value="disabled">Disabled</option>
                  <option value="needs-attention">Needs attention</option>
                  <option value="library">Library only</option>
                </select>
              </label>
              <span aria-live="polite">
                Showing {filteredItems.length} of {scopedItems.length}
              </span>
            </div>
            {skillInventoryError && (
              <SetupError message={skillInventoryError} />
            )}
            {skillInventory?.issues.map((catalogIssue) => (
              <p
                className={`skills-catalog-issue is-${catalogIssue.severity}`}
                key={`${catalogIssue.source}-${catalogIssue.message}`}
              >
                {catalogIssue.message}
              </p>
            ))}
            {skillInventoryBusy && !skillInventory ? (
              <p className="skills-catalog-empty">
                Loading the authoritative Codex inventory…
              </p>
            ) : sortedItems.length === 0 ? (
              <p className="skills-catalog-empty">
                {filtersActive
                  ? "No skills match the current search and filters."
                  : listScope === "project"
                    ? "No skills are connected to this project."
                    : "No reusable skills were found in the CNERD Library."}
              </p>
            ) : (
              sortedItems.map((item) => (
                <button
                  type="button"
                  className={`skills-catalog-row${selected?.id === item.id ? " is-selected" : ""}`}
                  key={item.id}
                  onClick={() => setSelectedId(item.id)}
                >
                  <span className="skills-catalog-row-icon">
                    <Library size={15} />
                  </span>
                  <span className="skills-catalog-row-copy">
                    <strong>{item.displayName}</strong>
                    <small>{item.description || item.name}</small>
                    <em>
                      {item.locations.length > 1
                        ? item.conflictState === "different-content"
                          ? "Other versions saved"
                          : "Identical copies saved"
                        : (item.locations[0]?.origin ?? "Unknown origin")}
                    </em>
                  </span>
                  <span className={`skills-catalog-status is-${item.status}`}>
                    {item.status.replace("-", " ")}
                  </span>
                </button>
              ))
            )}
          </section>
          <section className="skills-catalog-detail" aria-label="Skill details">
            {!selected ? (
              <p className="skills-catalog-empty">
                Select a skill to inspect its locations and instructions.
              </p>
            ) : (
              <>
                <div className="skills-catalog-detail-heading">
                  <div>
                    <span className="project-setup-kind">
                      {selected.locations[0]?.origin ?? "Skill"}
                    </span>
                    <h3>{selected.displayName}</h3>
                    <p>{selected.description}</p>
                  </div>
                  <span
                    className={`skills-catalog-status is-${selected.status}`}
                  >
                    {selected.status.replace("-", " ")}
                  </span>
                </div>
                {listScope === "project" && currentCopy && (
                  <section
                    className="skills-current-copy"
                    aria-label="Current project skill"
                  >
                    <strong>
                      {currentCopy.scope === "project"
                        ? "Your project copy"
                        : currentCopy.origin === "cnerd-core"
                          ? "Provided by CNERD Core"
                          : "Connected provider copy"}
                    </strong>
                    <p>
                      {currentMetadata?.version
                        ? `Version ${currentMetadata.version}`
                        : "Version unknown"}
                      {matchesCore && currentCopy.scope === "project"
                        ? " · Matches installed CNERD Core"
                        : ""}
                    </p>
                    <dl>
                      <div>
                        <dt>Skill updated</dt>
                        <dd>{skillDate(currentMetadata?.updatedAt)}</dd>
                      </div>
                      <div>
                        <dt>File modified</dt>
                        <dd>{skillDate(currentCopy.fileModifiedAt)}</dd>
                      </div>
                    </dl>
                    <code>{currentCopy.path}</code>
                    <small>
                      {matchesCore
                        ? "No replacement is needed to match installed CNERD Core."
                        : "Other saved copies do not change this copy. Review them before choosing a replacement."}
                    </small>
                  </section>
                )}
                <details
                  className="skills-copy-review"
                  key={`${listScope}:${selected.id}`}
                >
                  <summary>
                    Review saved copies · {copyGroups.length}{" "}
                    {copyGroups.length === 1
                      ? "content group"
                      : "content groups"}
                  </summary>
                  <p>
                    Identical contents are grouped together. Dates describe each
                    file; they do not establish which version is best. Selecting
                    a source below only chooses it for the copy action.
                  </p>
                  <div className="skills-catalog-meta">
                    <span>
                      Providers: {selected.providers.join(", ") || "Codex"}
                    </span>
                    {selectedLocation?.version && (
                      <span>Selected version {selectedLocation.version}</span>
                    )}
                    <span>
                      {selected.conflictState === "different-content"
                        ? "Different saved contents"
                        : selected.conflictState === "unknown-equivalence"
                          ? "Unverified saved contents"
                          : selected.locations.length > 1
                            ? `Available in ${selected.locations.length} locations`
                            : "Single location"}
                    </span>
                  </div>
                  <div className="skills-catalog-project-action">
                    <div>
                      <strong>
                        {selectedProjectState === "exact"
                          ? "Portable copy in project"
                          : selectedIsCore
                            ? "Available through CNERD Core"
                            : selectedProjectState === "linked"
                              ? "Legacy live link"
                              : selectedProjectState === "modified"
                                ? "Project has its own version"
                                : selectedProjectState === "update-available"
                                  ? "Update available"
                                  : "Not stored in this project"}
                      </strong>
                      <small>
                        {selectedProjectState === "exact"
                          ? "The project owns this copy and can use it without CNERD."
                          : selectedIsCore
                            ? "Available in CNerd Forge. Use Connect project skills to install project-owned files and tool guidance."
                            : selectedProjectState === "linked"
                              ? "Make portable to remove the dependency on the CNERD Library."
                              : selectedProjectState === "modified"
                                ? "The project file stays authoritative unless you confirm replacement."
                                : selectedProjectState === "update-available"
                                  ? "The library source changed; updating is optional and keeps a verified backup."
                                  : "Copy it into the project for use by compatible models and tools."}
                      </small>
                    </div>
                    <button
                      className="button button-primary"
                      type="button"
                      disabled={
                        projectActionBusy ||
                        sourceSelectionRequired ||
                        selectedProjectState === "exact" ||
                        selectedProjectState === "unavailable"
                      }
                      onClick={() => void addSelectedSkillToProject()}
                    >
                      {projectActionBusy ? (
                        <LoaderCircle className="is-spinning" size={14} />
                      ) : selectedProjectState === "exact" ? (
                        <Check size={14} />
                      ) : (
                        <Copy size={14} />
                      )}
                      {selectedProjectState === "exact"
                        ? "In project"
                        : selectedIsCore
                          ? "Create portable copy"
                          : selectedProjectState === "linked"
                            ? "Make portable"
                            : selectedProjectState === "modified"
                              ? "Review copy"
                              : selectedProjectState === "update-available"
                                ? "Update copy"
                                : "Add to project"}
                    </button>
                  </div>
                  <details className="skills-catalog-instructions">
                    <summary>Instructions preview</summary>
                    <pre>
                      {selectedLibraryItem?.contentPreview ??
                        (ambiguousSources
                          ? "Choose a source location to preview its exact instructions."
                          : selected.contentPreview) ??
                        "Instructions are available from the selected skill location."}
                    </pre>
                  </details>
                  <div className="skills-catalog-locations">
                    <h4>
                      Locations
                      {ambiguousSources && (
                        <small>
                          Choose the exact source before taking action.
                        </small>
                      )}
                    </h4>
                    {copyGroups.map((group, index) => (
                      <details className="skills-copy-group" key={group[0].id}>
                        <summary>
                          {group[0].version
                            ? `Version ${group[0].version}`
                            : "Version unknown"}{" "}
                          · {group.length}{" "}
                          {group.length === 1 ? "location" : "identical copies"}{" "}
                          · Group {index + 1}
                        </summary>
                        {group.map((location) => (
                          <div
                            className={`skills-catalog-location${selectedLocation?.id === location.id ? " is-selected" : ""}`}
                            key={location.id}
                          >
                            <div>
                              <strong>
                                {ambiguousSources && (
                                  <input
                                    type="radio"
                                    name={`skill-source-${selected.id}`}
                                    checked={selectedLocationId === location.id}
                                    onChange={() =>
                                      setSelectedLocationId(location.id)
                                    }
                                    aria-label={`Use ${location.path ?? location.origin}`}
                                  />
                                )}
                                {location.origin}
                                {location.pluginName
                                  ? ` · ${location.pluginName}`
                                  : ""}
                              </strong>
                              <small title={location.path ?? undefined}>
                                {location.path ?? `Reference: ${location.id}`}
                              </small>
                              <small>
                                Skill updated: {skillDate(location.updatedAt)} ·
                                File modified:{" "}
                                {skillDate(location.fileModifiedAt)}
                              </small>
                            </div>
                            <span>
                              {location.valid === false
                                ? "Invalid"
                                : location.editable
                                  ? "Editable"
                                  : location.enabled
                                    ? "Read only"
                                    : "Disabled"}
                            </span>
                            {location.fingerprint && (
                              <details>
                                <summary>Advanced</summary>
                                <code>
                                  Content ID {location.fingerprint.slice(0, 12)}
                                </code>
                              </details>
                            )}
                            {location.editable && location.path && (
                              <>
                                <button
                                  type="button"
                                  className="button button-secondary"
                                  onClick={() => setActiveView("import")}
                                >
                                  Edit in Import
                                </button>
                                {!managerMode && (
                                  <button
                                    type="button"
                                    className="button button-secondary"
                                    onClick={() =>
                                      void onSetSkillEnabled(
                                        location.path!,
                                        !location.enabled,
                                      )
                                    }
                                  >
                                    {location.enabled
                                      ? "Disable in provider"
                                      : "Enable in provider"}
                                  </button>
                                )}
                              </>
                            )}
                            {!location.editable && location.path && (
                              <button
                                type="button"
                                className="button button-secondary"
                                onClick={() => {
                                  const source = library?.items.find(
                                    (item) => item.sourcePath === location.path,
                                  );
                                  if (source)
                                    void onCopyToManaged(source).then(() =>
                                      setNotice("Copied to the CNERD Library."),
                                    );
                                  else
                                    setNotice(
                                      "This location is managed by its provider; import it to edit a local copy.",
                                    );
                                }}
                              >
                                Copy to CNERD Library
                              </button>
                            )}
                          </div>
                        ))}
                      </details>
                    ))}
                  </div>
                </details>
              </>
            )}
          </section>
        </div>
      )}
      {activeView === "discover" && (
        <ProjectRecommendationPanel
          kind="skill"
          projectId={projectId}
          projectName={projectName}
          report={recommendations}
          busy={recommendationsBusy}
          error={recommendationsError}
          onRefresh={onRefreshRecommendations}
          onSavePreferences={onSaveRecommendationPreferences}
          onClearPreferences={onClearRecommendationPreferences}
          onAdd={onAddSkillRecommendation}
          onManageSources={() => setActiveView("import")}
        />
      )}
      {activeView === "import" && (
        <div className="skills-import-workspace">
          {!managerMode && (
            <p className="skills-import-description">
              Folder and GitHub acquisition stays here. Existing saved roots and
              reviewed sources are preserved.
            </p>
          )}
          {importView}
        </div>
      )}
    </div>
  );
}

function NewSkillCreator({
  onDirtyChange,
  projectName,
  busy,
  runtimeBusy,
  askCodexReplay,
  onAskCodexReplayConsumed,
  onCancel,
  onRequestProposal,
  onSetProposalState,
  onCreate,
  onCreated,
}: {
  onDirtyChange?: (dirty: boolean) => void;
  projectName: string;
  busy: boolean;
  runtimeBusy: boolean;
  askCodexReplay: AskCodexHistoryEntry | null;
  onAskCodexReplayConsumed: () => void;
  onCancel: () => void;
  onRequestProposal: (
    brief: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onSetProposalState: (
    proposalId: string,
    proposalState: "used" | "rejected",
  ) => Promise<void>;
  onCreate: (
    name: string,
    contents: string,
    linkToProject: boolean,
  ) => Promise<SkillCreationResult>;
  onCreated: (result: SkillCreationResult) => void;
}) {
  const [brief, setBrief] = useState("");
  const [linkToProject, setLinkToProject] = useState(true);
  const [proposal, setProposal] = useState<DefinitionProposal | null>(null);
  const [name, setName] = useState("");
  const [contents, setContents] = useState("");
  const [proposalBusy, setProposalBusy] = useState(false);
  const [saveBusy, setSaveBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const dirty = Boolean(brief.trim() || proposal || proposalBusy || saveBusy);

  useEffect(() => {
    onDirtyChange?.(dirty);
    return () => onDirtyChange?.(false);
  }, [dirty, onDirtyChange]);

  useEffect(() => {
    if (!askCodexReplay || askCodexReplay.targetKind !== "new-skill") return;
    setBrief(askCodexReplay.question);
    setProposal(null);
    setName("");
    setContents("");
    setActionError(null);
    onAskCodexReplayConsumed();
  }, [askCodexReplay, onAskCodexReplayConsumed]);

  async function generateProposal() {
    const requestedSkill = brief.trim();
    if (!requestedSkill) return;
    setProposalBusy(true);
    setActionError(null);
    try {
      const fingerprint = await fingerprintText(requestedSkill);
      const nextProposal = await onRequestProposal(requestedSkill, fingerprint);
      setProposal(nextProposal);
      setName(nextProposal.proposedName);
      setContents(nextProposal.proposedInstructions);
    } catch (proposalError) {
      setActionError(localErrorMessage(proposalError));
    } finally {
      setProposalBusy(false);
    }
  }

  async function rejectProposal() {
    if (!proposal) return;
    setProposalBusy(true);
    setActionError(null);
    try {
      await onSetProposalState(proposal.id, "rejected");
      setProposal(null);
      setName("");
      setContents("");
    } catch (rejectionError) {
      setActionError(localErrorMessage(rejectionError));
    } finally {
      setProposalBusy(false);
    }
  }

  async function cancelCreator() {
    if (proposal) {
      try {
        await onSetProposalState(proposal.id, "rejected");
      } catch {
        // Closing the draft should not be blocked by history bookkeeping.
      }
    }
    onCancel();
  }

  async function saveSkill() {
    if (!proposal || !name || !contents.trim()) return;
    setSaveBusy(true);
    setActionError(null);
    try {
      const result = await onCreate(name, contents, linkToProject);
      try {
        await onSetProposalState(proposal.id, "used");
      } catch {
        // The saved skill remains the source of truth if history cannot update.
      }
      onCreated(result);
    } catch (saveError) {
      setActionError(localErrorMessage(saveError));
    } finally {
      setSaveBusy(false);
    }
  }

  const working = busy || proposalBusy || saveBusy;

  return (
    <article className="new-skill-creator" aria-labelledby="new-skill-title">
      <header>
        <div>
          <span className="project-definition-kind">Skills manager</span>
          <h3 id="new-skill-title">Create a reusable skill</h3>
          <p>
            Describe the outcome in plain language. CNERD uses this
            project&apos;s Skills Creator Master Prompt to prepare a complete,
            reviewable SKILL.md proposal.
          </p>
        </div>
        <span className="new-skill-master-badge">
          <Sparkles size={13} /> Skills Creator
        </span>
      </header>

      {actionError && (
        <p className="new-skill-error" role="alert">
          <AlertTriangle size={14} /> {actionError}
        </p>
      )}

      {!proposal ? (
        <>
          <label className="new-skill-brief">
            <span>What should this skill do?</span>
            <textarea
              autoFocus
              value={brief}
              onChange={(event) =>
                setBrief(event.currentTarget.value.slice(0, 2_000))
              }
              placeholder="Example: Review a release before deployment, verify every artifact, and report blockers with evidence."
              disabled={working}
              aria-describedby="new-skill-brief-help"
            />
            <small id="new-skill-brief-help">
              A short objective is enough. The master prompt supplies the
              activation rules, workflow, safety boundaries, and validation.
              <span>{brief.length}/2,000</span>
            </small>
          </label>

          <div className="new-skill-destination">
            <div>
              <Library size={17} />
              <span>
                <strong>CNERD Library</strong>
                Saved once as a reusable shared skill.
              </span>
            </div>
            <label>
              <input
                type="checkbox"
                checked={linkToProject}
                onChange={(event) =>
                  setLinkToProject(event.currentTarget.checked)
                }
                disabled={working}
              />
              <span>
                Also copy into <strong>{projectName}</strong>
              </span>
            </label>
          </div>

          <footer>
            <span>
              Runs as a read-only Builder proposal using the active model
              routing. Nothing is saved until you approve it.
            </span>
            <div>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => void cancelCreator()}
                disabled={working}
              >
                Cancel
              </button>
              <button
                className="button button-primary"
                type="button"
                onClick={() => void generateProposal()}
                disabled={working || runtimeBusy || !brief.trim()}
                title={
                  runtimeBusy
                    ? "Finish or cancel the active run first"
                    : "Generate a skill with the Skills Creator Master Prompt"
                }
              >
                {proposalBusy ? (
                  <LoaderCircle className="is-spinning" size={14} />
                ) : (
                  <Sparkles size={14} />
                )}
                Generate skill
              </button>
            </div>
          </footer>
        </>
      ) : (
        <>
          <div className="new-skill-proposal-heading">
            <div>
              <span>Generated proposal</span>
              <strong>{proposal.proposedDescription}</strong>
            </div>
            <code>run {proposal.runId.slice(0, 8)}</code>
          </div>

          <div className="new-skill-proposal-fields">
            <label className="project-definition-field">
              <span>Skill identifier</span>
              <input
                value={name}
                onChange={(event) => {
                  const nextName = normalizeSkillIdentifier(
                    event.currentTarget.value,
                  );
                  setName(nextName);
                  setContents((current) =>
                    replaceSkillFrontmatterName(current, nextName),
                  );
                }}
                disabled={working}
                spellCheck={false}
              />
              <small>Matches the SKILL.md frontmatter and folder name.</small>
            </label>
            <div className="new-skill-rationale">
              <span>Why this design</span>
              <p>{proposal.rationale}</p>
            </div>
          </div>

          <label className="new-skill-editor">
            <span>Complete SKILL.md</span>
            <textarea
              value={contents}
              onChange={(event) => {
                const nextContents = event.currentTarget.value;
                setContents(nextContents);
                const configuredName = skillFrontmatterName(nextContents);
                if (configuredName) setName(configuredName);
              }}
              disabled={working}
              spellCheck={false}
              aria-label="New skill SKILL.md editor"
            />
            <small>{contents.length.toLocaleString()} characters</small>
          </label>

          <div className="new-skill-save-destination">
            <Library size={14} /> Save to CNERD Library
            {linkToProject && <span>· Link to {projectName}</span>}
          </div>

          <footer>
            <span>Review the complete file before saving.</span>
            <div>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => void rejectProposal()}
                disabled={working}
              >
                Reject and revise brief
              </button>
              <button
                className="button button-primary"
                type="button"
                onClick={() => void saveSkill()}
                disabled={working || !name || !contents.trim()}
              >
                {saveBusy || busy ? (
                  <LoaderCircle className="is-spinning" size={14} />
                ) : (
                  <Save size={14} />
                )}
                Save skill
              </button>
            </div>
          </footer>
        </>
      )}
    </article>
  );
}

function GitHubSourcesView({
  kindFilter,
  sources,
  busy,
  runtimeBusy,
  error,
  onInspect,
  onReview,
  onLoadDetail,
  onImport,
  onRequestAiReview,
}: {
  kindFilter?: "skill" | "agent";
  sources: GitHubSourceInspection[];
  busy: boolean;
  runtimeBusy: boolean;
  error: string | null;
  onInspect: (
    repositoryUrl: string,
    requestedRef: string,
    selectedPath: string,
  ) => Promise<GitHubSourceInspection>;
  onReview: (
    sourceId: string,
    itemIds: string[],
  ) => Promise<GitHubSourceInspection>;
  onLoadDetail: (
    sourceId: string,
    itemId: string,
  ) => Promise<GitHubSourceItemDetail>;
  onImport: (
    source: GitHubSourceInspection,
    item: GitHubSourceItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  onRequestAiReview: (
    sourceId: string,
    itemIds: string[],
  ) => Promise<GitHubSourceInspection>;
}) {
  const [repositoryUrl, setRepositoryUrl] = useState("");
  const [requestedRef, setRequestedRef] = useState("");
  const [selectedPath, setSelectedPath] = useState("");
  const [selectedSourceId, setSelectedSourceId] = useState<string | null>(
    sources[0]?.id ?? null,
  );
  const [selectedItemIds, setSelectedItemIds] = useState<string[]>([]);
  const [acknowledged, setAcknowledged] = useState(false);
  const [confirmImportId, setConfirmImportId] = useState<string | null>(null);
  const [detailItemId, setDetailItemId] = useState<string | null>(null);
  const [detail, setDetail] = useState<GitHubSourceItemDetail | null>(null);
  const [detailDocumentPath, setDetailDocumentPath] = useState<string | null>(
    null,
  );
  const [detailBusy, setDetailBusy] = useState(false);
  const [viewedItemIds, setViewedItemIds] = useState<string[]>([]);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const selectedSource =
    sources.find((source) => source.id === selectedSourceId) ??
    sources[0] ??
    null;
  const visibleItems =
    selectedSource?.items.filter(
      (item) => !kindFilter || item.kind === kindFilter,
    ) ?? [];

  useEffect(() => {
    if (
      sources.length > 0 &&
      !sources.some((source) => source.id === selectedSourceId)
    ) {
      setSelectedSourceId(sources[0].id);
    }
  }, [selectedSourceId, sources]);

  useEffect(() => {
    setSelectedItemIds([]);
    setAcknowledged(false);
    setConfirmImportId(null);
    setDetailItemId(null);
    setDetail(null);
    setDetailDocumentPath(null);
    setViewedItemIds([]);
    setActionError(null);
    setNotice(null);
  }, [selectedSource?.id]);

  async function inspectSource(
    url = repositoryUrl,
    ref = requestedRef,
    path = selectedPath,
  ) {
    if (!url.trim()) return;
    setActionError(null);
    setNotice(null);
    try {
      const inspected = await onInspect(url.trim(), ref.trim(), path.trim());
      setSelectedSourceId(inspected.id);
      setRepositoryUrl(inspected.repositoryUrl);
      setRequestedRef(inspected.requestedRef);
      setSelectedPath(inspected.selectedPath);
    } catch (inspectError) {
      setActionError(localErrorMessage(inspectError));
    }
  }

  async function reviewSelected() {
    if (!selectedSource || selectedItemIds.length === 0 || !acknowledged)
      return;
    setActionError(null);
    try {
      await onReview(selectedSource.id, selectedItemIds);
      setAcknowledged(false);
      setNotice(
        `Recorded review for ${selectedItemIds.length} definition${selectedItemIds.length === 1 ? "" : "s"} at commit ${selectedSource.resolvedCommit.slice(0, 10)}.`,
      );
    } catch (reviewError) {
      setActionError(localErrorMessage(reviewError));
    }
  }

  async function importItem(item: GitHubSourceItem, replace: boolean) {
    if (!selectedSource) return;
    setActionError(null);
    setNotice(null);
    try {
      const result = await onImport(selectedSource, item, replace);
      setConfirmImportId(null);
      setNotice(
        `${result.replaced ? "Replaced" : "Added"} ${item.name} at ${item.destinationPath}.${result.backupPath ? " The previous copy was backed up." : ""}`,
      );
    } catch (importError) {
      setActionError(localErrorMessage(importError));
    }
  }

  async function loadItemDetail(item: GitHubSourceItem) {
    if (!selectedSource) return;
    if (detailItemId === item.id && detail) {
      setDetailItemId(null);
      setDetail(null);
      setDetailDocumentPath(null);
      return;
    }
    setDetailItemId(item.id);
    setDetail(null);
    setDetailDocumentPath(null);
    setDetailBusy(true);
    setActionError(null);
    try {
      const loaded = await onLoadDetail(selectedSource.id, item.id);
      setDetail(loaded);
      setDetailDocumentPath(loaded.documents[0]?.path ?? null);
      setViewedItemIds((current) =>
        current.includes(item.id) ? current : [...current, item.id],
      );
    } catch (detailError) {
      setActionError(localErrorMessage(detailError));
      setDetailItemId(null);
    } finally {
      setDetailBusy(false);
    }
  }

  async function requestAiReview() {
    if (!selectedSource || selectedItemIds.length === 0) return;
    setActionError(null);
    setNotice(null);
    try {
      await onRequestAiReview(selectedSource.id, selectedItemIds);
      setNotice(
        "Optional Reviewer findings were added. They did not change review status.",
      );
    } catch (reviewError) {
      setActionError(localErrorMessage(reviewError));
    }
  }

  const selectedItemsViewed = selectedItemIds.every((itemId) =>
    viewedItemIds.includes(itemId),
  );
  const activeDetailDocument =
    detail?.documents.find(
      (document) => document.path === detailDocumentPath,
    ) ?? detail?.documents[0];

  return (
    <div className="github-sources-view">
      <section
        className="github-source-intake"
        aria-labelledby="github-source-title"
      >
        <header>
          <span className="source-icon">
            <Github size={18} />
          </span>
          <div>
            <span className="project-setup-eyebrow">
              Public GitHub · no credentials
            </span>
            <h3 id="github-source-title">Inspect before importing</h3>
            <p>
              CNERD pins one commit, quarantines the archive, and reviews files
              without executing them.
            </p>
          </div>
        </header>
        <div className="github-source-form">
          <label className="github-source-url">
            <span>Repository or folder URL</span>
            <input
              value={repositoryUrl}
              placeholder="https://github.com/owner/repository"
              onChange={(event) => setRepositoryUrl(event.currentTarget.value)}
              disabled={busy}
            />
          </label>
          <label>
            <span>Ref</span>
            <input
              value={requestedRef}
              placeholder="Default branch"
              onChange={(event) => setRequestedRef(event.currentTarget.value)}
              disabled={busy}
            />
          </label>
          <label>
            <span>Path</span>
            <input
              value={selectedPath}
              placeholder="Whole repository"
              onChange={(event) => setSelectedPath(event.currentTarget.value)}
              disabled={busy}
            />
          </label>
          <button
            className="button button-primary"
            type="button"
            onClick={() => void inspectSource()}
            disabled={busy || !repositoryUrl.trim()}
          >
            {busy ? (
              <LoaderCircle className="is-spinning" size={14} />
            ) : (
              <ShieldCheck size={14} />
            )}
            Inspect source
          </button>
        </div>
        <p className="github-ref-help">
          Branches containing slashes are unambiguous because Ref and Path
          remain editable.
        </p>
      </section>

      {(actionError || error) && (
        <SetupError message={actionError ?? error ?? ""} />
      )}
      {notice && (
        <p className="github-source-notice" role="status">
          <CheckCircle2 size={14} /> {notice}
        </p>
      )}

      {sources.length > 0 && (
        <div className="github-source-history">
          <label>
            <span>Saved inspections</span>
            <select
              value={selectedSource?.id ?? ""}
              onChange={(event) =>
                setSelectedSourceId(event.currentTarget.value)
              }
              disabled={busy}
            >
              {sources.map((source) => (
                <option key={source.id} value={source.id}>
                  {source.owner}/{source.repository} ·{" "}
                  {source.resolvedCommit.slice(0, 8)} · {source.items.length}{" "}
                  found
                </option>
              ))}
            </select>
          </label>
        </div>
      )}

      {selectedSource ? (
        <section className="github-source-review">
          <header className="github-source-summary">
            <div>
              <span
                className={`source-review-status is-${selectedSource.state}`}
              >
                {sourceStatusLabel(selectedSource.state)}
              </span>
              <h3>
                {selectedSource.owner}/{selectedSource.repository}
              </h3>
              <p>
                <code>{selectedSource.resolvedCommit}</code>
              </p>
            </div>
            <button
              className="button button-secondary"
              type="button"
              onClick={() =>
                void inspectSource(
                  selectedSource.repositoryUrl,
                  selectedSource.requestedRef,
                  selectedSource.selectedPath,
                )
              }
              disabled={busy}
            >
              <RefreshCw size={14} /> Check for updates
            </button>
          </header>
          <dl className="github-source-metadata">
            <div>
              <dt>Ref</dt>
              <dd>{selectedSource.requestedRef}</dd>
            </div>
            <div>
              <dt>Path</dt>
              <dd>{selectedSource.selectedPath || "Whole repository"}</dd>
            </div>
            <div>
              <dt>License</dt>
              <dd>{selectedSource.license}</dd>
            </div>
            <div>
              <dt>Signature</dt>
              <dd>{selectedSource.signatureStatus}</dd>
            </div>
          </dl>

          {selectedSource.findings.length > 0 && (
            <div className="github-findings">
              <h4>Deterministic findings</h4>
              {selectedSource.findings.map((finding, index) => (
                <article
                  className={`github-finding is-${finding.severity}`}
                  key={`${finding.category}-${index}`}
                >
                  {finding.severity === "informational" ? (
                    <FileText size={14} />
                  ) : (
                    <AlertTriangle size={14} />
                  )}
                  <div>
                    <strong>
                      {finding.severity.replace("-", " ")} · {finding.category}
                    </strong>
                    <p>{finding.summary}</p>
                    <small>
                      {finding.affectedFiles.slice(0, 4).join(" · ")}
                    </small>
                  </div>
                </article>
              ))}
            </div>
          )}

          <div className="github-source-items">
            <header>
              <div>
                <h4>
                  Discovered {kindFilter ? `${kindFilter} ` : ""}definitions
                </h4>
                <p>Select only the bundles you intend to review and import.</p>
              </div>
              <span>{visibleItems.length}</span>
            </header>
            {visibleItems.length === 0 ? (
              <div className="github-source-empty">
                No supported {kindFilter ? `${kindFilter} ` : ""}definitions
                were found at this ref and path.
              </div>
            ) : (
              visibleItems.map((item) => {
                const checked = selectedItemIds.includes(item.id);
                const confirmReplace = confirmImportId === item.id;
                const detailViewed = viewedItemIds.includes(item.id);
                return (
                  <article className="github-source-item" key={item.id}>
                    <label className="github-item-check">
                      <input
                        type="checkbox"
                        checked={checked}
                        disabled={busy || item.structurallyBlocked}
                        onChange={() => {
                          setAcknowledged(false);
                          setSelectedItemIds((current) =>
                            checked
                              ? current.filter((id) => id !== item.id)
                              : [...current, item.id],
                          );
                        }}
                      />
                      <span>
                        <strong>{item.name}</strong>
                        <small>
                          {item.kind} · {item.provider} · {item.sourcePath}
                        </small>
                      </span>
                    </label>
                    <div className="github-item-context">
                      <span
                        className={`source-review-status is-${item.reviewStatus}`}
                      >
                        {sourceStatusLabel(item.reviewStatus)}
                      </span>
                      <code>{item.fingerprint.slice(0, 10)}</code>
                      <span>
                        {item.fileCount} file{item.fileCount === 1 ? "" : "s"}
                      </span>
                      <span>Project: {item.projectState}</span>
                    </div>
                    {item.findings.length > 0 && (
                      <p className="github-item-findings">
                        {item.findings.length} finding
                        {item.findings.length === 1 ? "" : "s"}:{" "}
                        {item.findings
                          .map((finding) => finding.category)
                          .join(", ")}
                      </p>
                    )}
                    <div className="github-item-actions">
                      <span>{item.destinationPath}</span>
                      <div>
                        <button
                          className="button button-secondary"
                          type="button"
                          aria-expanded={detailItemId === item.id}
                          onClick={() => void loadItemDetail(item)}
                          disabled={
                            busy || (detailBusy && detailItemId === item.id)
                          }
                        >
                          {detailBusy && detailItemId === item.id ? (
                            <LoaderCircle className="is-spinning" size={14} />
                          ) : (
                            <Eye size={14} />
                          )}
                          {detailItemId === item.id
                            ? "Close details"
                            : "View details"}
                        </button>
                        {confirmReplace ? (
                          <>
                            <button
                              className="button button-secondary"
                              type="button"
                              onClick={() => setConfirmImportId(null)}
                              disabled={busy}
                            >
                              Cancel
                            </button>
                            <button
                              className="button button-danger"
                              type="button"
                              onClick={() => void importItem(item, true)}
                              disabled={busy}
                            >
                              Replace with backup
                            </button>
                          </>
                        ) : (
                          <button
                            className="button button-secondary"
                            type="button"
                            onClick={() =>
                              item.projectState === "modified"
                                ? setConfirmImportId(item.id)
                                : void importItem(item, false)
                            }
                            disabled={
                              busy ||
                              !detailViewed ||
                              item.reviewStatus !== "reviewed" ||
                              item.projectState === "exact"
                            }
                          >
                            <Download size={14} />{" "}
                            {item.projectState === "exact"
                              ? "Exact copy installed"
                              : item.projectState === "modified"
                                ? "Review replacement"
                                : "Import exact copy"}
                          </button>
                        )}
                      </div>
                    </div>
                    {detailItemId === item.id && (
                      <section
                        className="github-item-detail"
                        aria-label={`${item.name} source details`}
                      >
                        {detailBusy || !detail ? (
                          <div className="github-item-detail-loading">
                            <LoaderCircle className="is-spinning" size={16} />
                            Loading the pinned source snapshot…
                          </div>
                        ) : (
                          <>
                            <header>
                              <div
                                className="github-item-document-tabs"
                                role="tablist"
                                aria-label={`${item.name} source documents`}
                              >
                                {detail.documents.map((document) => (
                                  <button
                                    type="button"
                                    role="tab"
                                    aria-selected={
                                      activeDetailDocument?.path ===
                                      document.path
                                    }
                                    className={
                                      activeDetailDocument?.path ===
                                      document.path
                                        ? "is-active"
                                        : undefined
                                    }
                                    key={document.path}
                                    onClick={() =>
                                      setDetailDocumentPath(document.path)
                                    }
                                  >
                                    {document.label}
                                  </button>
                                ))}
                              </div>
                              <code>{activeDetailDocument?.path}</code>
                            </header>
                            <pre aria-label={`${item.name} source document`}>
                              <code>
                                {activeDetailDocument?.contents ||
                                  "This source document is empty."}
                              </code>
                            </pre>
                            {activeDetailDocument?.truncated && (
                              <p>
                                Preview limited to 96 KB. The fingerprint and
                                exact-copy import still cover the complete file.
                              </p>
                            )}
                            <details className="github-item-manifest">
                              <summary>
                                Bundle manifest · {detail.files.length} file
                                {detail.files.length === 1 ? "" : "s"}
                                {detail.filesTruncated ? " shown" : ""}
                              </summary>
                              <ul>
                                {detail.files.map((file) => (
                                  <li key={file.path}>
                                    <code>{file.path}</code>
                                    <span>{formatBytes(file.sizeBytes)}</span>
                                  </li>
                                ))}
                              </ul>
                            </details>
                          </>
                        )}
                      </section>
                    )}
                  </article>
                );
              })
            )}
          </div>

          {selectedItemIds.length > 0 && (
            <div className="github-review-acknowledgement">
              <label>
                <input
                  type="checkbox"
                  checked={acknowledged}
                  onChange={(event) =>
                    setAcknowledged(event.currentTarget.checked)
                  }
                  disabled={busy || !selectedItemsViewed}
                />
                <span>
                  I opened the definition details and reviewed the findings and
                  affected files for this exact commit and each selected
                  fingerprint.
                </span>
              </label>
              <div>
                <span>
                  {!selectedItemsViewed
                    ? "Open View details for every selected definition before marking it reviewed."
                    : runtimeBusy
                      ? "Optional AI review is unavailable while another run is active."
                      : "AI review is optional and never changes review status automatically."}
                </span>
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={() => void requestAiReview()}
                  disabled={busy || runtimeBusy}
                >
                  <Sparkles size={14} /> Optional AI review
                </button>
                <button
                  className="button button-primary"
                  type="button"
                  onClick={() => void reviewSelected()}
                  disabled={busy || !selectedItemsViewed || !acknowledged}
                >
                  Mark reviewed for this version
                </button>
              </div>
            </div>
          )}
        </section>
      ) : (
        <div className="github-sources-placeholder">
          <ShieldCheck size={28} aria-hidden="true" />
          <h3>No public sources inspected</h3>
          <p>
            Start with a public repository or folder URL. CNERD never runs
            downloaded definitions during inspection.
          </p>
        </div>
      )}
    </div>
  );
}

function sourceStatusLabel(status: string) {
  if (status === "reviewed") return "Reviewed for this version";
  if (status === "changed") return "Changed since review";
  if (status === "blocked") return "Structurally blocked";
  if (status === "findings") return "Findings";
  return "Unreviewed";
}

function LibraryView({
  managerMode,
  onDirtyChange,
  library,
  bundledSkills,
  busy,
  actionBusy,
  runtimeBusy,
  error,
  onAddRoot,
  onRemoveRoot,
  onImport,
  onCopyToManaged,
  onSaveManaged,
  onDuplicateManaged,
  onDeleteManaged,
  onOpenLocation,
  onLink,
  onUnlink,
  onRemoveCopy,
  onRequestAiReview,
  onSetProposalState,
}: {
  managerMode: boolean;
  onDirtyChange?: (dirty: boolean) => void;
  library: LibraryInventory | null;
  bundledSkills: BundledSkill[];
  busy: boolean;
  actionBusy: boolean;
  runtimeBusy: boolean;
  error: string | null;
  onAddRoot: () => void;
  onRemoveRoot: (root: string) => void;
  onImport: (
    item: LibraryItem,
    replace: boolean,
  ) => Promise<LibraryImportResult>;
  onCopyToManaged: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onSaveManaged: (
    item: LibraryItem,
    sourcePath: string,
    contents: string,
  ) => Promise<LibraryDefinitionMutationResult>;
  onDuplicateManaged: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onDeleteManaged: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onOpenLocation: (
    item: LibraryItem,
    sourcePath: string,
    action: "reveal" | "terminal",
  ) => Promise<void>;
  onLink: (item: LibraryItem) => Promise<ProjectSkillMutationResult>;
  onUnlink: (item: LibraryItem) => Promise<ProjectSkillMutationResult>;
  onRemoveCopy: (item: LibraryItem) => Promise<ProjectSkillMutationResult>;
  onRequestAiReview: (
    item: LibraryItem,
    sourcePath: string,
    draft: string,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onSetProposalState: (
    proposalId: string,
    proposalState: "used" | "rejected",
  ) => Promise<void>;
}) {
  const [query, setQuery] = useState("");
  const [provider, setProvider] = useState("all");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    itemId: string;
    x: number;
    y: number;
  } | null>(null);
  const [deleteTargetId, setDeleteTargetId] = useState<string | null>(null);
  const [collapsedVariantGroups, setCollapsedVariantGroups] = useState<
    Set<string>
  >(new Set());
  const [wrapLines, setWrapLines] = useState(true);
  const [draft, setDraft] = useState("");
  const [pendingSelectionSource, setPendingSelectionSource] = useState<
    string | null
  >(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<LibraryImportResult | null>(null);
  const [managerNotice, setManagerNotice] =
    useState<LibraryDefinitionMutationResult | null>(null);
  const [linkNotice, setLinkNotice] =
    useState<ProjectSkillMutationResult | null>(null);
  const [aiRequestOpen, setAiRequestOpen] = useState(false);
  const [aiChangeRequest, setAiChangeRequest] = useState("");
  const [aiProposal, setAiProposal] = useState<DefinitionProposal | null>(null);
  const [aiBusy, setAiBusy] = useState(false);
  const [aiError, setAiError] = useState<string | null>(null);
  const [aiNotice, setAiNotice] = useState<string | null>(null);
  const [undoAiDraft, setUndoAiDraft] = useState<string | null>(null);
  const coreSkills = useMemo(
    () =>
      bundledSkills
        .filter((skill) => skill.core)
        .sort((left, right) => {
          const leftIndex = CNERD_DEFAULT_ORDER.indexOf(left.name);
          const rightIndex = CNERD_DEFAULT_ORDER.indexOf(right.name);
          return (
            (leftIndex < 0 ? Number.MAX_SAFE_INTEGER : leftIndex) -
              (rightIndex < 0 ? Number.MAX_SAFE_INTEGER : rightIndex) ||
            left.displayName.localeCompare(right.displayName)
          );
        }),
    [bundledSkills],
  );
  const skillItems = useMemo(
    () => visibleLibrarySkills(library?.items ?? [], bundledSkills),
    [bundledSkills, library],
  );
  const filteredCoreSkills = useMemo(() => {
    if (provider !== "all" && provider !== "shared") return [];
    const normalized = query.trim().toLowerCase();
    if (!normalized) return coreSkills;
    return coreSkills.filter((skill) =>
      [
        skill.name,
        skill.displayName,
        skill.description,
        skill.source,
        skill.destinationPath,
        "CNERD Core",
        "always on",
      ].some((value) => value.toLowerCase().includes(normalized)),
    );
  }, [coreSkills, provider, query]);
  const filteredItems = useMemo(() => {
    const normalized = query.trim().toLowerCase();
    return skillItems.filter((item) => {
      if (provider !== "all" && item.provider !== provider) return false;
      if (!normalized) return true;
      return [
        item.name,
        item.description,
        item.provider,
        item.destinationPath,
        ...item.sourceLocations.map((source) => source.path),
      ].some((value) => value.toLowerCase().includes(normalized));
    });
  }, [provider, query, skillItems]);
  const variantGroups = useMemo(() => {
    const groups = new Map<string, LibraryItem[]>();
    for (const item of filteredItems) {
      const key = libraryVariantKey(item);
      const group = groups.get(key);
      if (group) group.push(item);
      else groups.set(key, [item]);
    }
    return [...groups.entries()].map(([key, items]) => ({
      key,
      items,
      total: Math.max(items.length, items[0]?.variantCount ?? 1),
    }));
  }, [filteredItems]);
  const selectedCoreSkill =
    filteredCoreSkills.find(
      (skill) => bundledSkillListId(skill) === selectedId,
    ) ?? null;
  const selected = filteredItems.find((item) => item.id === selectedId) ?? null;
  const deleteTarget = skillItems.find((item) => item.id === deleteTargetId);
  const managedSource =
    selected && library?.managedRoot
      ? managedDefinitionSource(selected, library.managedRoot)
      : null;
  const editing = Boolean(
    selected && managedSource && editingId === selected.id,
  );
  const dirty = Boolean(
    editing && selected && draft !== selected.contentPreview,
  );
  const unsavedEdit =
    dirty ||
    aiBusy ||
    Boolean(aiProposal || (aiRequestOpen && aiChangeRequest.trim()));
  useEffect(() => {
    onDirtyChange?.(unsavedEdit);
    return () => onDirtyChange?.(false);
  }, [onDirtyChange, unsavedEdit]);

  const deleteLinkedProjects =
    deleteTarget?.projectUsages.filter(
      (usage) => usage.relationship === "linked",
    ) ?? [];
  const deleteProjectCopies =
    deleteTarget?.projectUsages.filter(
      (usage) => usage.relationship === "copy",
    ) ?? [];

  useEffect(() => {
    setSelectedId((current) =>
      filteredCoreSkills.some(
        (skill) => bundledSkillListId(skill) === current,
      ) || filteredItems.some((item) => item.id === current)
        ? current
        : filteredCoreSkills[0]
          ? bundledSkillListId(filteredCoreSkills[0])
          : (filteredItems[0]?.id ?? null),
    );
  }, [filteredCoreSkills, filteredItems]);

  useEffect(() => {
    if (!pendingSelectionSource || !library) return;
    const updated = library.items.find((item) =>
      item.sourceLocations.some(
        (source) => source.path === pendingSelectionSource,
      ),
    );
    if (updated) setSelectedId(updated.id);
    setPendingSelectionSource(null);
  }, [library, pendingSelectionSource]);

  useEffect(() => {
    setConfirmId(null);
    setActionError(null);
    setNotice(null);
    setLinkNotice(null);
    setEditingId(null);
    setAiRequestOpen(false);
    setAiProposal(null);
    setAiError(null);
    setAiNotice(null);
    setUndoAiDraft(null);
  }, [selectedId]);

  useEffect(() => {
    if (!contextMenu) return;
    const close = () => setContextMenu(null);
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };
    window.addEventListener("click", close);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    window.addEventListener("keydown", closeOnEscape);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
      window.removeEventListener("keydown", closeOnEscape);
    };
  }, [contextMenu]);

  async function importItem(item: LibraryItem, replace: boolean) {
    setActionError(null);
    setNotice(null);
    try {
      const result = await onImport(item, replace);
      setConfirmId(null);
      setNotice(result);
      setLinkNotice(null);
    } catch (importError) {
      setActionError(localErrorMessage(importError));
    }
  }

  async function setManagedLink(item: LibraryItem, linked: boolean) {
    setActionError(null);
    setNotice(null);
    setLinkNotice(null);
    try {
      const source = library?.managedRoot
        ? managedDefinitionSource(item, library.managedRoot)
        : null;
      setLinkNotice(
        linked
          ? await onLink(withLibrarySource(item, source ?? item.sourcePath))
          : await onUnlink(item),
      );
    } catch (linkError) {
      setActionError(localErrorMessage(linkError));
    }
  }

  async function removeProjectCopy(item: LibraryItem) {
    setActionError(null);
    setNotice(null);
    setLinkNotice(null);
    try {
      setLinkNotice(await onRemoveCopy(item));
    } catch (removeError) {
      setActionError(localErrorMessage(removeError));
    }
  }

  function selectItem(item: LibraryItem) {
    if (dirty && item.id !== selected?.id) {
      setActionError(
        "Save or cancel the current library edits before switching definitions.",
      );
      return;
    }
    setSelectedId(item.id);
    setActionError(null);
    setNotice(null);
    setManagerNotice(null);
    setLinkNotice(null);
  }

  function beginManagedEdit(item: LibraryItem) {
    const source = library?.managedRoot
      ? managedDefinitionSource(item, library.managedRoot)
      : null;
    setActionError(null);
    setManagerNotice(null);
    if (!source) {
      setActionError(
        "Copy this definition to the CNERD Library before editing it.",
      );
      return false;
    }
    if (!item.valid) {
      setActionError(
        "Fix the definition's required metadata before editing it.",
      );
      return false;
    }
    if (item.previewTruncated) {
      setActionError(
        "This definition is larger than the safe in-app editor limit. Use a full file editor.",
      );
      return false;
    }
    setDraft(item.contentPreview);
    setEditingId(item.id);
    return true;
  }

  async function copyToManaged(item: LibraryItem) {
    setActionError(null);
    setManagerNotice(null);
    try {
      const result = await onCopyToManaged(item);
      setManagerNotice(result);
      setPendingSelectionSource(result.sourcePath);
    } catch (copyError) {
      setActionError(localErrorMessage(copyError));
    }
  }

  async function saveManaged(item: LibraryItem) {
    if (!managedSource) return;
    setActionError(null);
    setManagerNotice(null);
    try {
      const result = await onSaveManaged(item, managedSource, draft);
      setManagerNotice(result);
      setPendingSelectionSource(result.sourcePath);
      setEditingId(null);
    } catch (saveError) {
      setActionError(localErrorMessage(saveError));
    }
  }

  async function duplicateManaged(item: LibraryItem) {
    setActionError(null);
    setManagerNotice(null);
    try {
      const source = library?.managedRoot
        ? managedDefinitionSource(item, library.managedRoot)
        : null;
      if (!source) {
        throw new Error("Only a CNERD Library master can be duplicated here.");
      }
      const result = await onDuplicateManaged(withLibrarySource(item, source));
      setManagerNotice(result);
      setPendingSelectionSource(result.sourcePath);
    } catch (duplicateError) {
      setActionError(localErrorMessage(duplicateError));
    }
  }

  async function deleteManaged(item: LibraryItem) {
    setActionError(null);
    setManagerNotice(null);
    try {
      const source = library?.managedRoot
        ? managedDefinitionSource(item, library.managedRoot)
        : null;
      if (!source) {
        throw new Error("Only a CNERD Library master can be deleted here.");
      }
      const result = await onDeleteManaged(withLibrarySource(item, source));
      setManagerNotice(result);
      setDeleteTargetId(null);
      setSelectedId(null);
    } catch (deleteError) {
      setActionError(localErrorMessage(deleteError));
    }
  }

  async function openLocation(
    item: LibraryItem,
    sourcePath: string,
    action: "reveal" | "terminal",
  ) {
    setActionError(null);
    try {
      await onOpenLocation(item, sourcePath, action);
    } catch (openError) {
      setActionError(localErrorMessage(openError));
    }
  }

  function showSkillMenu(item: LibraryItem, x: number, y: number) {
    if (dirty && item.id !== selected?.id) {
      setActionError(
        "Save or cancel the current library edits before opening another skill's actions.",
      );
      return;
    }
    setSelectedId(item.id);
    setContextMenu({
      itemId: item.id,
      x: Math.max(8, Math.min(x, window.innerWidth - 214)),
      y: Math.max(8, Math.min(y, window.innerHeight - 390)),
    });
  }

  function openAiEditor(item: LibraryItem) {
    if (runtimeBusy) {
      setActionError("Finish or cancel the active run before asking Codex.");
      return;
    }
    if (!editing && !beginManagedEdit(item)) return;
    setAiRequestOpen(true);
    setAiProposal(null);
    setAiError(null);
    setAiNotice(null);
  }

  async function requestAiProposal() {
    if (!selected || !managedSource || !aiChangeRequest.trim()) return;
    const currentDraft = editing ? draft : selected.contentPreview;
    setAiBusy(true);
    setAiError(null);
    try {
      const fingerprint = await fingerprintText(currentDraft);
      setAiProposal(
        await onRequestAiReview(
          selected,
          managedSource,
          currentDraft,
          aiChangeRequest.trim(),
          fingerprint,
        ),
      );
      setAiRequestOpen(false);
    } catch (proposalError) {
      setAiError(localErrorMessage(proposalError));
    } finally {
      setAiBusy(false);
    }
  }

  async function applyAiProposal() {
    if (!aiProposal || !selected) return;
    const currentDraft = editing ? draft : selected.contentPreview;
    if ((await fingerprintText(currentDraft)) !== aiProposal.draftFingerprint) {
      setAiError(
        "The definition draft changed while AI was working. Request a fresh proposal.",
      );
      return;
    }
    setUndoAiDraft(currentDraft);
    setDraft(aiProposal.proposedInstructions);
    setEditingId(selected.id);
    await onSetProposalState(aiProposal.id, "used");
    setAiProposal(null);
    setAiNotice(
      "AI proposal added to the unsaved library draft. Review it, then Save changes.",
    );
  }

  async function rejectAiProposal() {
    if (!aiProposal) return;
    await onSetProposalState(aiProposal.id, "rejected");
    setAiProposal(null);
    setAiNotice("AI proposal rejected. The library draft was not changed.");
  }

  function renderLibraryItem(item: LibraryItem, variantChild = false) {
    return (
      <button
        className={`library-list-item${variantChild ? " is-variant" : ""}${
          item.id === selected?.id ? " is-active" : ""
        }`}
        type="button"
        key={item.id}
        onClick={() => selectItem(item)}
        onContextMenu={(event) => {
          event.preventDefault();
          showSkillMenu(item, event.clientX, event.clientY);
        }}
        onKeyDown={(event) => {
          if (
            event.key !== "ContextMenu" &&
            !(event.shiftKey && event.key === "F10")
          ) {
            return;
          }
          event.preventDefault();
          const bounds = event.currentTarget.getBoundingClientRect();
          showSkillMenu(item, bounds.left + 24, bounds.top + 24);
        }}
        aria-haspopup="menu"
        aria-label={
          variantChild
            ? `${item.name}, version ${item.fingerprint.slice(0, 7)}, ${item.fileCount} file${item.fileCount === 1 ? "" : "s"}`
            : undefined
        }
      >
        <SetupIcon kind={item.kind} />
        <span>
          <strong>{variantChild ? "Copy location" : item.name}</strong>
          <small>
            <OwnershipBadge scope={item.scope} compact />
            <span aria-hidden="true"> · </span>
            {item.fileCount} file{item.fileCount === 1 ? "" : "s"} ·{" "}
            {providerLabel(item.provider)} ·{" "}
            {projectStateLabel(item.projectState)}
          </small>
        </span>
        <LibraryStateBadge item={item} />
      </button>
    );
  }

  function renderCoreSkill(skill: BundledSkill) {
    const id = bundledSkillListId(skill);
    return (
      <button
        className={`library-list-item${id === selectedId ? " is-active" : ""}`}
        type="button"
        key={id}
        onClick={() => {
          if (dirty) {
            setActionError(
              "Save or cancel the current library edits before switching definitions.",
            );
            return;
          }
          setSelectedId(id);
          setActionError(null);
          setContextMenu(null);
        }}
      >
        <ShieldCheck size={15} aria-hidden="true" />
        <span>
          <strong>{skill.displayName}</strong>
          <small>CNERD Core · Available to every session</small>
        </span>
        <span
          className="library-list-state is-exact"
          title="CNERD provides this Core skill automatically"
        >
          <ShieldCheck size={12} aria-hidden="true" />
          <span>Always on</span>
        </span>
      </button>
    );
  }

  if (busy && !library) {
    return (
      <SetupLoading label="Scanning skills and agents without running them…" />
    );
  }

  if (!library) {
    return (
      <>
        {error && <SetupError message={error} />}
        <div className="library-empty">
          <span className="empty-state-icon">
            <Library size={27} aria-hidden="true" />
          </span>
          <h3>No skill sources yet</h3>
          <p>
            Add your development folder, then add global Codex or Claude folders
            if needed. Scanning is read-only and never runs discovered scripts.
          </p>
          <button
            className="button button-primary"
            type="button"
            onClick={onAddRoot}
          >
            <FolderOpen size={15} />
            Choose a scan folder
          </button>
        </div>
      </>
    );
  }

  return (
    <>
      {(error || actionError) && (
        <SetupError message={actionError ?? error ?? ""} />
      )}
      {notice && <LibraryNotice result={notice} />}
      {managerNotice && <LibraryDefinitionNotice result={managerNotice} />}
      {linkNotice && <ProjectSkillNotice result={linkNotice} />}
      {deleteTarget && (
        <div className="profile-archive-confirm" role="alert">
          <div className="library-delete-impact">
            <strong>Delete {deleteTarget.name} from the CNERD Library?</strong>
            <span>
              The complete master bundle will move to a recoverable backup.
            </span>
            {deleteLinkedProjects.length > 0 ? (
              <div>
                <b>
                  {deleteLinkedProjects.length} live project link
                  {deleteLinkedProjects.length === 1 ? "" : "s"} will be
                  removed:
                </b>
                <ul>
                  {deleteLinkedProjects.map((usage) => (
                    <li key={usage.projectId}>{usage.projectName}</li>
                  ))}
                </ul>
              </div>
            ) : (
              <small>No live project links will be removed.</small>
            )}
            {deleteProjectCopies.length > 0 && (
              <small>
                {deleteProjectCopies.length} independent project cop
                {deleteProjectCopies.length === 1 ? "y" : "ies"} will remain
                unchanged.
              </small>
            )}
          </div>
          <button
            className="button button-secondary"
            type="button"
            onClick={() => setDeleteTargetId(null)}
            disabled={actionBusy}
          >
            Cancel
          </button>
          <button
            className="button button-danger"
            type="button"
            onClick={() => void deleteManaged(deleteTarget)}
            disabled={actionBusy}
          >
            <Trash2 size={14} /> Delete skill
          </button>
        </div>
      )}
      {aiError && <SetupError message={aiError} />}
      {aiNotice && (
        <div className="project-definition-ai-notice" role="status">
          <span>{aiNotice}</span>
          {undoAiDraft !== null && (
            <button
              className="button button-secondary"
              type="button"
              onClick={() => {
                setDraft(undoAiDraft);
                setUndoAiDraft(null);
                setAiNotice("AI proposal undone.");
              }}
              disabled={actionBusy || aiBusy}
            >
              <Undo2 size={14} /> Undo
            </button>
          )}
        </div>
      )}
      {aiRequestOpen && (
        <div className="project-definition-ai-panel">
          <label>
            <span>What should Codex improve?</span>
            <textarea
              value={aiChangeRequest}
              onChange={(event) =>
                setAiChangeRequest(event.currentTarget.value.slice(0, 2_000))
              }
              disabled={aiBusy}
              autoFocus
            />
          </label>
          <div>
            <span>
              A visible read-only Builder run will use the configured
              {selected?.kind === "agent"
                ? " Agent Creator "
                : " Skill Creator "}
              prompt, this draft, and your request.
            </span>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setAiRequestOpen(false)}
              disabled={aiBusy}
            >
              Cancel
            </button>
            <button
              className="button button-primary"
              type="button"
              onClick={() => void requestAiProposal()}
              disabled={aiBusy || !aiChangeRequest.trim()}
            >
              {aiBusy ? (
                <LoaderCircle className="is-spinning" size={14} />
              ) : (
                <Sparkles size={14} />
              )}
              Generate proposal
            </button>
          </div>
        </div>
      )}
      {aiProposal && (
        <div className="project-definition-ai-proposal">
          <header>
            <div>
              <span>AI library proposal</span>
              <strong>{aiProposal.rationale}</strong>
            </div>
            <code>run {aiProposal.runId.slice(0, 8)}</code>
          </header>
          <DefinitionProposalDiff
            current={draft}
            proposed={aiProposal.proposedInstructions}
            fileName={selected?.destinationPath ?? "Library definition"}
          />
          <footer>
            <span>Use proposal updates the unsaved editor only.</span>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => void rejectAiProposal()}
            >
              Reject
            </button>
            <button
              className="button button-primary"
              type="button"
              onClick={() => void applyAiProposal()}
            >
              Use proposal
            </button>
          </footer>
        </div>
      )}
      <LibraryRootBar
        library={library}
        items={skillItems}
        busy={busy || actionBusy}
        onRemoveRoot={onRemoveRoot}
      />
      <div className="library-toolbar">
        <label className="library-search">
          <Search size={14} aria-hidden="true" />
          <span className="sr-only">Search skills</span>
          <input
            type="search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search name, path, or description"
          />
        </label>
        <label>
          <span className="sr-only">Filter by provider</span>
          <select
            value={provider}
            onChange={(event) => setProvider(event.target.value)}
          >
            <option value="all">All providers</option>
            <option value="shared">Shared</option>
            <option value="codex">Codex</option>
            <option value="claude">Claude</option>
          </select>
        </label>
      </div>

      {coreSkills.length + skillItems.length === 0 ? (
        <LibraryEmpty filtered={false} />
      ) : filteredCoreSkills.length + filteredItems.length === 0 ? (
        <LibraryEmpty filtered />
      ) : (
        <div className="library-body">
          <nav className="library-list" aria-label="Available skills list">
            {filteredCoreSkills.map(renderCoreSkill)}
            {variantGroups.map((group) => {
              if (group.total === 1) return renderLibraryItem(group.items[0]);
              const collapsed = collapsedVariantGroups.has(group.key);
              const first = group.items[0];
              return (
                <div
                  className="library-variant-group"
                  role="group"
                  aria-label={`${first.name} variants`}
                  key={group.key}
                >
                  <button
                    className="library-variant-disclosure"
                    type="button"
                    aria-expanded={!collapsed}
                    onClick={() =>
                      setCollapsedVariantGroups((current) => {
                        const next = new Set(current);
                        if (next.has(group.key)) next.delete(group.key);
                        else next.add(group.key);
                        return next;
                      })
                    }
                  >
                    {collapsed ? (
                      <ChevronRight size={14} aria-hidden="true" />
                    ) : (
                      <ChevronDown size={14} aria-hidden="true" />
                    )}
                    <span>
                      <strong>{first.name}</strong>
                      <small>
                        Different contents · {group.items.length}
                        {group.items.length === group.total
                          ? ""
                          : ` of ${group.total}`}{" "}
                        variants shown
                      </small>
                    </span>
                    <b>{group.total}</b>
                  </button>
                  <div className="library-variant-items" hidden={collapsed}>
                    {group.items.map((item) => renderLibraryItem(item, true))}
                  </div>
                </div>
              );
            })}
            {(library.truncated || library.warnings.length > 0) && (
              <ScanWarning
                truncated={library.truncated}
                warningCount={library.warnings.length}
                label="Library scan"
              />
            )}
          </nav>
          {contextMenu && (
            <LibrarySkillContextMenu
              item={
                filteredItems.find((item) => item.id === contextMenu.itemId) ??
                null
              }
              managedRoot={library.managedRoot}
              x={contextMenu.x}
              y={contextMenu.y}
              busy={actionBusy}
              onClose={() => setContextMenu(null)}
              onSetLink={(item, linked) => void setManagedLink(item, linked)}
              onRemoveCopy={(item) => void removeProjectCopy(item)}
              onAddToProject={(item) => {
                setSelectedId(item.id);
                if (item.projectState === "modified") setConfirmId(item.id);
                else void importItem(item, false);
              }}
              onCopyToManaged={(item) => void copyToManaged(item)}
              onDuplicate={(item) => void duplicateManaged(item)}
              onDelete={(item) => setDeleteTargetId(item.id)}
              onReveal={(item, sourcePath) =>
                void openLocation(item, sourcePath, "reveal")
              }
              onOpenTerminal={
                managerMode
                  ? undefined
                  : (item, sourcePath) =>
                      void openLocation(item, sourcePath, "terminal")
              }
            />
          )}
          {selectedCoreSkill ? (
            <BundledCoreSkillPreview skill={selectedCoreSkill} />
          ) : selected ? (
            <LibraryPreview
              key={selected.id}
              item={selected}
              busy={actionBusy || aiBusy}
              runtimeBusy={runtimeBusy}
              confirming={confirmId === selected.id}
              managedSource={managedSource}
              managedLinkable={
                selected.kind === "skill" && Boolean(managedSource)
              }
              editing={editing}
              draft={draft}
              dirty={dirty}
              wrapLines={wrapLines}
              onRequestReplace={() => setConfirmId(selected.id)}
              onCancelReplace={() => setConfirmId(null)}
              onImport={(replace) => void importItem(selected, replace)}
              onSetLink={(linked) => void setManagedLink(selected, linked)}
              onRemoveCopy={() => void removeProjectCopy(selected)}
              onCopyToManaged={() => void copyToManaged(selected)}
              onEdit={() => void beginManagedEdit(selected)}
              onCancelEdit={() => {
                setDraft(selected.contentPreview);
                setEditingId(null);
                setAiRequestOpen(false);
                setAiProposal(null);
                setAiError(null);
              }}
              onDraftChange={setDraft}
              onSave={() => void saveManaged(selected)}
              onRequestAi={() => openAiEditor(selected)}
              onToggleWrap={() => setWrapLines((wrapped) => !wrapped)}
            />
          ) : null}
        </div>
      )}
    </>
  );
}

function BundledCoreSkillPreview({ skill }: { skill: BundledSkill }) {
  return (
    <article className="library-preview library-manager">
      <header className="library-manager-header">
        <div className="library-manager-identity">
          <div className="project-setup-eyebrow">
            <span className="project-setup-kind">Skills Manager</span>
            <span className="library-definition-type">CNERD Core skill</span>
          </div>
          <h3>{skill.displayName}</h3>
          <p>{skill.description}</p>
        </div>
      </header>

      <div className="library-manager-summary">
        <div className="library-project-state is-exact">
          <ShieldCheck size={14} aria-hidden="true" />
          <span>
            <strong>Always on</strong>
            <small>Available to every CNERD session</small>
          </span>
        </div>
        <code title={skill.name}>{skill.name}</code>
        <span>Version {skill.version}</span>
        <span>CNERD Core</span>
      </div>

      <div className="library-action-row">
        <span>
          CNERD supplies this protected skill at run time and selects it only
          when a task matches. It does not need to be copied into this project.
        </span>
        <button
          className="button button-secondary"
          type="button"
          disabled
          title="Core skills are managed by CNERD"
        >
          <ShieldCheck size={14} aria-hidden="true" /> Always on
        </button>
      </div>
    </article>
  );
}

function LibrarySkillContextMenu({
  item,
  managedRoot,
  x,
  y,
  busy,
  onClose,
  onSetLink,
  onRemoveCopy,
  onAddToProject,
  onCopyToManaged,
  onDuplicate,
  onDelete,
  onReveal,
  onOpenTerminal,
}: {
  item: LibraryItem | null;
  managedRoot: string | null;
  x: number;
  y: number;
  busy: boolean;
  onClose: () => void;
  onSetLink: (item: LibraryItem, linked: boolean) => void;
  onRemoveCopy: (item: LibraryItem) => void;
  onAddToProject: (item: LibraryItem) => void;
  onCopyToManaged: (item: LibraryItem) => void;
  onDuplicate: (item: LibraryItem) => void;
  onDelete: (item: LibraryItem) => void;
  onReveal: (item: LibraryItem, sourcePath: string) => void;
  onOpenTerminal?: (item: LibraryItem, sourcePath: string) => void;
}) {
  if (!item) return null;
  const managedSource = managedRoot
    ? managedDefinitionSource(item, managedRoot)
    : null;
  const linked = item.projectState === "linked";
  const sourcePath = managedSource ?? item.sourcePath;
  const linkedProjects = item.projectUsages.filter(
    (usage) => usage.relationship === "linked",
  );
  const projectCopies = item.projectUsages.filter(
    (usage) => usage.relationship === "copy",
  );
  function run(action: (selected: LibraryItem) => void) {
    action(item as LibraryItem);
    onClose();
  }
  return (
    <div
      className="project-skill-context-menu profile-context-menu"
      role="menu"
      aria-label={`Library actions for ${item.name}`}
      style={{ left: x, top: y }}
      onClick={(event) => event.stopPropagation()}
      onPointerDown={(event) => event.stopPropagation()}
    >
      <div className="project-skill-context-identity">
        <SetupIcon kind="skill" />
        <span>{item.name}</span>
      </div>
      <div className="project-skill-context-usage">
        <strong>
          {linkedProjects.length} linked project
          {linkedProjects.length === 1 ? "" : "s"}
        </strong>
        {linkedProjects.length > 0 && (
          <span>
            {linkedProjects.map((usage) => usage.projectName).join(", ")}
          </span>
        )}
        {projectCopies.length > 0 && (
          <small>
            {projectCopies.length} independent cop
            {projectCopies.length === 1 ? "y" : "ies"}
          </small>
        )}
      </div>
      <button
        type="button"
        role="menuitem"
        disabled={busy}
        onClick={() => run((selected) => onReveal(selected, sourcePath))}
      >
        <FolderOpen size={14} /> Reveal in Finder
      </button>
      {onOpenTerminal && (
        <button
          type="button"
          role="menuitem"
          disabled={busy}
          onClick={() =>
            run((selected) => onOpenTerminal(selected, sourcePath))
          }
        >
          <SquareTerminal size={14} /> Open Terminal Here
        </button>
      )}
      <div className="project-skill-context-separator" role="separator" />
      {item.projectState === "exact" ? (
        <button
          type="button"
          role="menuitem"
          disabled={busy}
          onClick={() => run(onRemoveCopy)}
        >
          <Trash2 size={14} /> Remove from project
        </button>
      ) : managedSource ? (
        <button
          type="button"
          role="menuitem"
          disabled={busy || (item.projectState !== "missing" && !linked)}
          onClick={() => run((selected) => onSetLink(selected, !linked))}
        >
          {linked ? <Unlink size={14} /> : <Link2 size={14} />}
          {linked ? "Unlink from project" : "Link to project"}
        </button>
      ) : (
        <>
          <button
            type="button"
            role="menuitem"
            disabled={busy || !item.valid || item.projectState === "exact"}
            onClick={() => run(onAddToProject)}
          >
            <Download size={14} />
            {item.projectState === "modified"
              ? "Review project replacement"
              : item.projectState === "exact"
                ? "Already in project"
                : "Add to project"}
          </button>
          <button
            type="button"
            role="menuitem"
            disabled={busy || !item.valid}
            onClick={() => run(onCopyToManaged)}
          >
            <Library size={14} /> Copy to CNERD Library
          </button>
        </>
      )}
      {managedSource && (
        <button
          type="button"
          role="menuitem"
          disabled={busy}
          onClick={() => run(onDuplicate)}
        >
          <Copy size={14} /> Duplicate skill
        </button>
      )}
      {managedSource && (
        <>
          <div className="project-skill-context-separator" role="separator" />
          <button
            className="is-danger"
            type="button"
            role="menuitem"
            disabled={busy}
            onClick={() => run(onDelete)}
          >
            <Trash2 size={14} /> Delete from CNERD Library…
          </button>
        </>
      )}
    </div>
  );
}

function LibraryRootBar({
  library,
  items,
  busy,
  onRemoveRoot,
}: {
  library: LibraryInventory;
  items: LibraryItem[];
  busy: boolean;
  onRemoveRoot: (root: string) => void;
}) {
  const exactCopyCount = items.reduce(
    (total, item) => total + Math.max(0, item.sourceLocations.length - 1),
    0,
  );
  const variantGroupCount = new Set(
    items
      .filter((item) => item.variantCount > 1)
      .map((item) => `${item.provider}:${item.destinationPath}`),
  ).size;
  return (
    <details className="library-source-panel">
      <summary>
        <span>
          <FolderOpen size={14} aria-hidden="true" />
          <strong>Skill sources</strong>
          <small>
            {library.scanRoots.length} folder
            {library.scanRoots.length === 1 ? "" : "s"}
          </small>
        </span>
        <span>
          {exactCopyCount} duplicate{exactCopyCount === 1 ? "" : "s"} grouped
          {variantGroupCount > 0
            ? ` · ${variantGroupCount} with conflicting copies`
            : ""}
        </span>
        <ChevronDown size={14} aria-hidden="true" />
      </summary>
      <div className="library-source-panel-content">
        <p>
          CNERD automatically checks standard agent folders. Added folders can
          be removed from this scan and added again later; their files are never
          deleted.
        </p>
        <ul aria-label="Folders included in this skill scan">
          {library.scanRoots.map((root) => {
            const managed = root === library.managedRoot;
            const automatic = !managed && isStandardSkillRoot(root);
            return (
              <li key={root} title={root}>
                <span className="library-source-icon" aria-hidden="true">
                  {managed ? <Library size={13} /> : <FolderOpen size={13} />}
                </span>
                <span>
                  <strong>
                    {managed
                      ? "CNERD Library"
                      : automatic
                        ? standardSkillRootLabel(root)
                        : "Added folder"}
                  </strong>
                  <code>{root}</code>
                </span>
                {managed || automatic ? (
                  <small>{managed ? "Managed by CNERD" : "Automatic"}</small>
                ) : (
                  <button
                    type="button"
                    onClick={() => onRemoveRoot(root)}
                    disabled={busy}
                    aria-label={`Stop scanning ${root}`}
                    title="Stop scanning this folder; no files will be deleted"
                  >
                    <X size={12} /> Stop scanning
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      </div>
    </details>
  );
}

function LibraryPreview({
  item,
  busy,
  runtimeBusy,
  confirming,
  managedSource,
  managedLinkable,
  editing,
  draft,
  dirty,
  wrapLines,
  onRequestReplace,
  onCancelReplace,
  onImport,
  onSetLink,
  onRemoveCopy,
  onCopyToManaged,
  onEdit,
  onCancelEdit,
  onDraftChange,
  onSave,
  onRequestAi,
  onToggleWrap,
}: {
  item: LibraryItem;
  busy: boolean;
  runtimeBusy: boolean;
  confirming: boolean;
  managedSource: string | null;
  managedLinkable: boolean;
  editing: boolean;
  draft: string;
  dirty: boolean;
  wrapLines: boolean;
  onRequestReplace: () => void;
  onCancelReplace: () => void;
  onImport: (replace: boolean) => void;
  onSetLink: (linked: boolean) => void;
  onRemoveCopy: () => void;
  onCopyToManaged: () => void;
  onEdit: () => void;
  onCancelEdit: () => void;
  onDraftChange: (value: string) => void;
  onSave: () => void;
  onRequestAi: () => void;
  onToggleWrap: () => void;
}) {
  const installed = item.projectState === "exact";
  const linked = item.projectState === "linked";
  const modified = item.projectState === "modified";
  return (
    <article
      className={`library-preview library-manager${editing ? " is-editing" : ""}`}
    >
      <header className="library-manager-header">
        <div className="library-manager-identity">
          <div className="project-setup-eyebrow">
            <span className="project-setup-kind">Skills Manager</span>
            <span className="library-definition-type">
              {providerLabel(item.provider)} {item.kind}
            </span>
            <OwnershipBadge scope={item.scope} />
          </div>
          <h3>{item.name}</h3>
          <p>{item.description}</p>
        </div>
        <div className="library-manager-actions">
          {installed ? (
            <button
              className="button button-danger"
              type="button"
              onClick={onRemoveCopy}
              disabled={busy}
            >
              <Trash2 size={14} /> Remove from project
            </button>
          ) : managedLinkable ? (
            <button
              className={`button ${linked ? "button-secondary" : "button-primary"}`}
              type="button"
              onClick={() => onSetLink(!linked)}
              disabled={busy}
            >
              {linked ? <Unlink size={14} /> : <Link2 size={14} />}
              {linked ? "Unlink from project" : "Link to project"}
            </button>
          ) : (
            <button
              className="button button-primary"
              type="button"
              onClick={() => (modified ? onRequestReplace() : onImport(false))}
              disabled={busy || !item.valid}
            >
              {modified ? <ShieldCheck size={14} /> : <Download size={14} />}
              {modified ? "Review replacement" : "Add to project"}
            </button>
          )}
          {managedSource ? (
            <>
              <button
                className="button button-secondary"
                type="button"
                onClick={onRequestAi}
                disabled={busy || runtimeBusy || item.previewTruncated}
                title={
                  runtimeBusy
                    ? "Finish or cancel the active run first"
                    : `Use the configured ${item.kind === "agent" ? "Agent" : "Skill"} Creator prompt`
                }
              >
                <Sparkles size={14} /> Ask Codex
              </button>
              {editing ? (
                <>
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={onCancelEdit}
                    disabled={busy}
                  >
                    Cancel
                  </button>
                  <button
                    className="button button-primary"
                    type="button"
                    onClick={onSave}
                    disabled={busy || !dirty || !draft.trim()}
                  >
                    {busy ? (
                      <LoaderCircle className="is-spinning" size={14} />
                    ) : (
                      <Save size={14} />
                    )}
                    Save
                  </button>
                </>
              ) : (
                <button
                  className="button button-primary"
                  type="button"
                  onClick={onEdit}
                  disabled={busy || item.previewTruncated || !item.valid}
                  title={
                    item.previewTruncated
                      ? "Use a full file editor for definitions larger than 16 KB"
                      : "Edit the managed CNERD Library copy"
                  }
                >
                  <Pencil size={14} /> Edit
                </button>
              )}
            </>
          ) : (
            <button
              className="button button-secondary"
              type="button"
              onClick={onCopyToManaged}
              disabled={busy || !item.valid}
              title="Create an editable copy without changing the discovered source"
            >
              {busy ? (
                <LoaderCircle className="is-spinning" size={14} />
              ) : (
                <Library size={14} />
              )}
              Copy to CNERD Library
            </button>
          )}
        </div>
      </header>

      <div className="library-manager-summary">
        <div className={`library-project-state is-${item.projectState}`}>
          <LibraryStateIcon item={item} />
          <span>
            <strong>{projectStateLabel(item.projectState)}</strong>
            <small>{projectStateHelp(item)}</small>
          </span>
        </div>
        <code title={item.destinationPath}>{item.destinationPath}</code>
        <span>
          {item.fileCount} file{item.fileCount === 1 ? "" : "s"} ·{" "}
          {formatBytes(item.sizeBytes)}
        </span>
        <details className="library-manager-details">
          <summary>
            Details · {item.fileCount} file{item.fileCount === 1 ? "" : "s"} ·{" "}
            {item.projectUsages.length} project
            {item.projectUsages.length === 1 ? "" : "s"}
          </summary>
          <div className="library-manager-details-content">
            <dl className="library-metadata">
              <div>
                <dt>Fingerprint</dt>
                <dd title={item.fingerprint}>
                  {item.fingerprint.slice(0, 12)}
                </dd>
              </div>
              <div>
                <dt>Copies found</dt>
                <dd>
                  {item.sourceLocations.length} exact · {item.variantCount}{" "}
                  variant{item.variantCount === 1 ? "" : "s"}
                </dd>
              </div>
            </dl>
            <section className="library-detail-list" aria-label="Bundle files">
              <h4>Bundle files</h4>
              <ul>
                {item.bundleFiles.map((file) => (
                  <li key={file.path} title={file.path}>
                    <code>{file.path}</code>
                    <span>{formatBytes(file.sizeBytes)}</span>
                  </li>
                ))}
              </ul>
            </section>
            <section
              className="library-detail-list"
              aria-label="Projects using this skill"
            >
              <h4>Projects using this skill</h4>
              {item.projectUsages.length > 0 ? (
                <ul>
                  {item.projectUsages.map((usage) => (
                    <li
                      key={`${usage.projectId}:${usage.relationship}`}
                      title={usage.skillPath}
                    >
                      {usage.relationship === "linked" ? (
                        <Link2 size={12} aria-label="Live link" />
                      ) : (
                        <Copy size={12} aria-label="Independent copy" />
                      )}
                      <strong>{usage.projectName}</strong>
                      <span>
                        {usage.relationship === "linked"
                          ? "Linked"
                          : "Independent copy"}
                      </span>
                    </li>
                  ))}
                </ul>
              ) : (
                <p>No known projects use this version.</p>
              )}
            </section>
            <section
              className="library-detail-list"
              aria-label="Source locations"
            >
              <h4>Source locations</h4>
              <ul>
                {item.sourceLocations.map((source) => (
                  <li key={source.path} title={source.path}>
                    <OwnershipBadge scope={source.scope} compact />
                    <code>{source.path}</code>
                  </li>
                ))}
              </ul>
            </section>
            <small className="library-details-resize-hint">
              Drag the lower-right edge to resize details.
            </small>
          </div>
        </details>
      </div>

      {!item.valid && (
        <div className="project-setup-invalid" role="status">
          <AlertTriangle size={14} />
          Required metadata is missing. Fix the source, then rescan before
          importing.
        </div>
      )}

      {confirming ? (
        <div className="library-replace-confirm" role="alert">
          <AlertTriangle size={16} />
          <span>
            <strong>Replace the modified project version?</strong>
            <small>
              CNERD will back up the current item in app data before installing
              this reviewed fingerprint. Contents are not merged.
            </small>
          </span>
          <div>
            <button
              className="button button-secondary"
              type="button"
              onClick={onCancelReplace}
              disabled={busy}
            >
              Cancel
            </button>
            <button
              className="button button-danger"
              type="button"
              onClick={() => onImport(true)}
              disabled={busy}
            >
              {busy && <LoaderCircle className="is-spinning" size={14} />}
              Replace in project
            </button>
          </div>
        </div>
      ) : (
        <div className="library-action-row">
          <span>
            {managedLinkable
              ? "This CNERD Library master can be linked without creating another editable copy."
              : `This is a read-only ${providerLabel(item.provider)} source. Adding it copies the skill into this project; the source is not changed.`}
          </span>
          <button
            className={
              modified || linked
                ? "button button-secondary"
                : "button button-primary"
            }
            type="button"
            disabled={busy || installed || !item.valid}
            onClick={() =>
              linked
                ? onSetLink(false)
                : modified
                  ? onRequestReplace()
                  : managedLinkable
                    ? onSetLink(true)
                    : onImport(false)
            }
          >
            {busy ? (
              <LoaderCircle className="is-spinning" size={14} />
            ) : installed || linked ? (
              <Check size={14} />
            ) : modified ? (
              <ShieldCheck size={14} />
            ) : (
              <Plus size={14} />
            )}
            {linked
              ? "Unlink from project"
              : installed
                ? "Added to project"
                : modified
                  ? "Review replacement"
                  : managedLinkable
                    ? "Link to project"
                    : "Add to project"}
          </button>
        </div>
      )}

      <div className="library-code-toolbar">
        <span>{editing ? "Definition editor" : "Definition preview"}</span>
        <button
          type="button"
          aria-pressed={wrapLines}
          onClick={onToggleWrap}
          title={wrapLines ? "Show horizontal scrolling" : "Wrap long lines"}
        >
          <WrapText size={13} aria-hidden="true" />
          Wrap lines
        </button>
      </div>
      {editing ? (
        <label className="library-manager-editor">
          <span>Managed library definition</span>
          <textarea
            value={draft}
            onChange={(event) => onDraftChange(event.currentTarget.value)}
            spellCheck={false}
            wrap={wrapLines ? "soft" : "off"}
            aria-label={`${item.name} definition editor`}
          />
          <small>
            Saving updates the CNERD Library and creates a recoverable backup.{" "}
            {draft.length.toLocaleString()} characters.
          </small>
        </label>
      ) : (
        <pre
          className={wrapLines ? "is-wrapped" : undefined}
          aria-label={`${item.name} definition preview`}
        >
          <code>{item.contentPreview || "This definition is empty."}</code>
        </pre>
      )}
      {item.previewTruncated && (
        <p className="project-setup-truncated">
          Preview limited to the first 16 KB. Fingerprinting includes the full
          bounded definition.
        </p>
      )}
    </article>
  );
}

function SetupSection({
  title,
  items,
  selectedId,
  onSelect,
  onContextMenu,
  onContextMenuKey,
}: {
  title: string;
  items: ProjectSetupFile[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onContextMenu?: (
    item: ProjectSetupFile,
    event: ReactMouseEvent<HTMLButtonElement>,
  ) => void;
  onContextMenuKey?: (
    item: ProjectSetupFile,
    event: ReactKeyboardEvent<HTMLButtonElement>,
  ) => void;
}) {
  return (
    <section className="project-setup-nav-section">
      <div className="project-setup-nav-heading">
        <span>{title}</span>
        <span>{items.length}</span>
      </div>
      {items.length ? (
        <div className="project-setup-nav-list">
          {items.map((item) => (
            <button
              className={`project-setup-nav-item${item.id === selectedId ? " is-active" : ""}`}
              type="button"
              key={item.id}
              onClick={() => onSelect(item.id)}
              onContextMenu={(event) => onContextMenu?.(item, event)}
              onKeyDown={(event) => onContextMenuKey?.(item, event)}
              aria-haspopup="menu"
              title={
                item.kind === "skill"
                  ? "Project-only skill · right-click for actions"
                  : "Project definition · right-click for actions"
              }
            >
              <SetupIcon kind={item.kind} />
              <span>
                <strong>{item.name}</strong>
                <small>{item.description}</small>
              </span>
              <span className="project-setup-item-trailing">
                {(item.kind === "skill" || item.scope === "linked") && (
                  <OwnershipBadge scope={item.scope} compact />
                )}
                {!item.valid && (
                  <AlertTriangle
                    className="setup-invalid-icon"
                    size={13}
                    aria-label="Configuration needs attention"
                  />
                )}
              </span>
            </button>
          ))}
        </div>
      ) : (
        <p className="project-setup-section-empty">None found</p>
      )}
    </section>
  );
}

function SetupPreview({
  locations,
  onSelectLocation,
  item,
  busy,
  editing,
  draft,
  dirty,
  confirmAction,
  onDraftChange,
  onEdit,
  onCancelEdit,
  onSave,
  onRequestAiReview,
  onMaterialize,
  onCancelConfirm,
  onConfirm,
  runtimeBusy,
}: {
  locations?: ProjectSetupFile[];
  onSelectLocation: (id: string) => void;
  item: ProjectSetupFile;
  busy: boolean;
  editing: boolean;
  draft: string;
  dirty: boolean;
  confirmAction: "delete" | "move" | null;
  onDraftChange: (value: string) => void;
  onEdit: () => void;
  onCancelEdit: () => void;
  onSave: () => void;
  onRequestAiReview: () => void;
  onMaterialize: () => void;
  onCancelConfirm: () => void;
  onConfirm: () => void;
  runtimeBusy: boolean;
}) {
  const isSkill = item.kind === "skill";
  const linked = item.scope === "linked";
  const missingDefinition = !item.contentPreview;
  const canRequestAiReview = matchesEditableDefinition(item);
  const hasHeaderActions =
    canRequestAiReview || (!editing && item.editable) || (linked && isSkill);
  return (
    <article className="project-setup-preview">
      <header>
        <div className="project-skill-heading">
          <div>
            <div className="project-setup-eyebrow">
              <span className="project-setup-kind">{kindLabel(item.kind)}</span>
              {(isSkill || linked) && <OwnershipBadge scope={item.scope} />}
            </div>
            <h3>{item.name}</h3>
            {isSkill && (
              <ProjectDefinitionQuality
                path={item.path}
                name={item.name}
                revision={item.contentPreview ?? ""}
              />
            )}
            <p>{item.description}</p>
          </div>
          {!confirmAction && hasHeaderActions && (
            <div className="project-skill-actions">
              {canRequestAiReview && (
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={onRequestAiReview}
                  disabled={busy || runtimeBusy}
                  title={
                    runtimeBusy
                      ? "Finish or cancel the active run first"
                      : "Start a visible read-only Builder proposal run"
                  }
                >
                  <Sparkles size={14} />
                  <span>
                    {missingDefinition ? "Ask Codex to draft" : "Ask Codex"}
                  </span>
                </button>
              )}
              {!editing && item.editable && (
                <button
                  className="button button-primary"
                  type="button"
                  onClick={onEdit}
                  disabled={busy || item.previewTruncated}
                  title={
                    item.previewTruncated
                      ? "Use a full file editor for definitions larger than 16 KB"
                      : "Edit this project copy"
                  }
                >
                  <Pencil size={14} />
                  {missingDefinition
                    ? `Create ${definitionFileName(item)}`
                    : `Edit ${kindLabel(item.kind).toLowerCase()}`}
                </button>
              )}
              {linked && isSkill && (
                <button
                  className="button button-primary"
                  type="button"
                  onClick={onMaterialize}
                  disabled={busy}
                  title="Create a verified project copy and leave the global source unchanged"
                >
                  <FolderOpen size={14} />
                  Make project copy
                </button>
              )}
            </div>
          )}
        </div>
        {locations && locations.length > 1 && (
          <label className="project-definition-field">
            <span>Skill file location</span>
            <select
              aria-label="Skill file location"
              value={item.id}
              disabled={busy || editing || !!confirmAction}
              onChange={(event) => onSelectLocation(event.currentTarget.value)}
            >
              {locations.map((location) => (
                <option key={location.id} value={location.id}>
                  {location.path}
                </option>
              ))}
            </select>
          </label>
        )}
        <code>{item.path}</code>
        {item.metadata.length > 0 && (
          <span className="project-setup-metadata">
            {item.metadata.join(" · ")}
          </span>
        )}
      </header>
      {!item.valid && (
        <div className="project-setup-invalid" role="status">
          <AlertTriangle size={14} />
          {missingDefinition
            ? `This ${kindLabel(item.kind).toLowerCase()} needs its definition file.`
            : "This file is visible, but required configuration fields are missing."}
        </div>
      )}
      {linked && (
        <div className="project-setup-linked" role="status">
          <Library size={14} />
          <span>
            {isSkill
              ? "This project references a global skill through a symbolic link. Review is safe; make a project copy before editing. The global source remains unchanged."
              : "This definition is synchronized from the CNERD Agent Library and remains read-only here. Right-click it to unlink the project without changing the library master."}
          </span>
        </div>
      )}
      {confirmAction && matchesDefinitionKind(item.kind) ? (
        <ProjectDefinitionConfirmation
          item={item}
          action={confirmAction}
          busy={busy}
          onCancel={onCancelConfirm}
          onConfirm={onConfirm}
        />
      ) : editing ? (
        <div className="project-skill-editor">
          <label htmlFor="project-skill-editor-input">
            {definitionFileName(item)}
          </label>
          <textarea
            id="project-skill-editor-input"
            value={draft}
            onChange={(event) => onDraftChange(event.currentTarget.value)}
            disabled={busy}
            spellCheck={false}
            autoFocus
          />
          <div className="project-skill-editor-footer">
            <span>
              {draft.length.toLocaleString()} characters ·{" "}
              {item.contentPreview
                ? "saving creates a recoverable backup"
                : "creates this project definition"}
            </span>
            <div>
              <button
                className="button button-secondary"
                type="button"
                onClick={onCancelEdit}
                disabled={busy}
              >
                Cancel
              </button>
              <button
                className="button button-primary"
                type="button"
                onClick={onSave}
                disabled={busy || !dirty}
              >
                {busy ? (
                  <LoaderCircle className="is-spinning" size={14} />
                ) : (
                  <Save size={14} />
                )}
                Save changes
              </button>
            </div>
          </div>
        </div>
      ) : (
        <pre
          className="project-definition-source-preview"
          aria-label={`${item.name} file preview`}
        >
          <code>{readableDefinitionPreview(item)}</code>
        </pre>
      )}
      {item.previewTruncated && (
        <p className="project-setup-truncated">
          Preview limited to the first 16 KB. Use a full file editor to avoid
          overwriting unseen content.
        </p>
      )}
    </article>
  );
}

function readableDefinitionPreview(item: ProjectSetupFile) {
  const contents = item.contentPreview || "This file is empty.";
  if (item.kind !== "agent" || !item.path.toLowerCase().endsWith(".toml")) {
    return contents;
  }
  return contents.replace(
    /^(\s*developer_instructions\s*=\s*)("(?:[^"\\]|\\.)*")\s*$/m,
    (line, prefix: string, quotedValue: string) => {
      try {
        const instructions = JSON.parse(quotedValue) as string;
        return `${prefix}"""\n${instructions}\n"""`;
      } catch {
        return line;
      }
    },
  );
}

function ProjectDefinitionConfirmation({
  item,
  action,
  busy,
  onCancel,
  onConfirm,
}: {
  item: ProjectSetupFile;
  action: "delete" | "move";
  busy: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const deleting = action === "delete";
  const agent = item.kind === "agent";
  return (
    <div className="project-skill-confirmation" role="alert">
      <span className="project-skill-confirmation-icon">
        {deleting ? <Trash2 size={18} /> : <Library size={18} />}
      </span>
      <div>
        <strong>
          {deleting
            ? `Delete ${item.name} from this project?`
            : `Move ${item.name} to the CNERD ${agent ? "Agent" : "Global"} Library?`}
        </strong>
        <p>
          {deleting
            ? agent
              ? "Only this project-owned agent will be removed. Agents already in your local library are not changed."
              : "Only this project copy will be removed. Global library skills are never deleted by this action."
            : agent
              ? "CNERD preserves and verifies the complete source definition before removing the project copy. The library agent remains unlinked until you add it to a project."
              : "CNERD verifies the global copy before removing this project copy. A conflicting global version will stop the move."}
        </p>
        <small>
          A recoverable {agent ? "definition" : "bundle"} backup is created
          first.
        </small>
      </div>
      <div className="project-skill-confirmation-actions">
        <button
          className="button button-secondary"
          type="button"
          onClick={onCancel}
          disabled={busy}
        >
          Cancel
        </button>
        <button
          className={
            deleting ? "button button-danger" : "button button-primary"
          }
          type="button"
          onClick={onConfirm}
          disabled={busy}
        >
          {busy ? (
            <LoaderCircle className="is-spinning" size={14} />
          ) : deleting ? (
            <Trash2 size={14} />
          ) : (
            <MoveRight size={14} />
          )}
          {deleting
            ? "Delete project copy"
            : agent
              ? "Move to Agent Library"
              : "Move to global"}
        </button>
      </div>
    </div>
  );
}

function DefinitionContextMenu({
  item,
  x,
  y,
  busy,
  onClose,
  onEdit,
  onReview,
  onMaterialize,
  onUnlink,
  onMove,
  onDelete,
}: {
  item: ProjectSetupFile | null;
  x: number;
  y: number;
  busy: boolean;
  onClose: () => void;
  onEdit: (item: ProjectSetupFile) => void;
  onReview: (item: ProjectSetupFile) => void;
  onMaterialize: (item: ProjectSetupFile) => void;
  onUnlink: (item: ProjectSetupFile) => void;
  onMove: (item: ProjectSetupFile) => void;
  onDelete: (item: ProjectSetupFile) => void;
}) {
  if (!item) return null;
  function run(action: (selected: ProjectSetupFile) => void) {
    action(item as ProjectSetupFile);
    onClose();
  }
  return (
    <div
      className="project-skill-context-menu"
      role="menu"
      aria-label={`${item.name} definition actions`}
      style={{ left: x, top: y }}
      onClick={(event) => event.stopPropagation()}
      onPointerDown={(event) => event.stopPropagation()}
    >
      <div className="project-skill-context-identity">
        {item.kind === "skill" || item.scope === "linked" ? (
          <OwnershipBadge scope={item.scope} />
        ) : (
          <span className="project-definition-kind">
            {kindLabel(item.kind)}
          </span>
        )}
        <span>{item.name}</span>
      </div>
      <button
        type="button"
        role="menuitem"
        onClick={() => run(onEdit)}
        disabled={busy || item.previewTruncated || !item.editable}
      >
        <Pencil size={14} />
        {item.contentPreview
          ? "Edit definition"
          : `Create ${definitionFileName(item)}`}
      </button>
      {item.kind === "skill" && item.scope === "linked" && (
        <button
          type="button"
          role="menuitem"
          onClick={() => run(onMaterialize)}
          disabled={busy}
        >
          <FolderOpen size={14} />
          Make project copy
        </button>
      )}
      {item.kind === "agent" && item.scope === "linked" && (
        <button
          type="button"
          role="menuitem"
          onClick={() => run(onUnlink)}
          disabled={busy}
        >
          <Unlink size={14} />
          Unlink from project
        </button>
      )}
      <button
        type="button"
        role="menuitem"
        onClick={() => run(onReview)}
        disabled={busy}
      >
        <Sparkles size={14} />
        {item.contentPreview ? "Ask Codex to review" : "Ask Codex to draft"}
      </button>
      {matchesDefinitionKind(item.kind) &&
        item.scope !== "linked" &&
        item.contentPreview && (
          <>
            <button
              type="button"
              role="menuitem"
              onClick={() => run(onMove)}
              disabled={busy}
            >
              <Library size={14} />
              {item.kind === "agent"
                ? "Move to Agent Library…"
                : "Move to global library"}
            </button>
            <div className="project-skill-context-separator" role="separator" />
            <button
              className="is-danger"
              type="button"
              role="menuitem"
              onClick={() => run(onDelete)}
              disabled={busy}
            >
              <Trash2 size={14} />
              Delete from project…
            </button>
          </>
        )}
    </div>
  );
}

function OwnershipBadge({
  scope,
  compact = false,
}: {
  scope: string;
  compact?: boolean;
}) {
  const global = scope === "global" || scope === "linked";
  const linked = scope === "linked";
  return (
    <span
      className={`ownership-badge is-${global ? "global" : "project"}${compact ? " is-compact" : ""}`}
      title={
        linked
          ? "This project links to a reusable source; edit the source or make a project copy when available"
          : global
            ? "Reusable source stored outside this project"
            : "Stored only inside the open project"
      }
    >
      {global ? <Library size={10} /> : <Folder size={10} />}
      <span>
        {compact
          ? linked
            ? "Linked"
            : global
              ? "Reusable"
              : "Project"
          : linked
            ? "Linked source"
            : global
              ? "Reusable source"
              : "Project only"}
      </span>
    </span>
  );
}

function ProjectSetupEmpty({ onCreate }: { onCreate: () => void }) {
  return (
    <div className="project-setup-empty">
      <span className="empty-state-icon">
        <FolderCog size={27} aria-hidden="true" />
      </span>
      <h3>No project-specific setup found</h3>
      <p>
        Create a project agent or skill here, or use Skills manager to import an
        existing definition.
      </p>
      <button
        className="button button-primary"
        type="button"
        onClick={onCreate}
      >
        <Plus size={14} />
        New agent or skill
      </button>
    </div>
  );
}

function definitionFileName(item: ProjectSetupFile) {
  const parts = item.path.split("/");
  return parts[parts.length - 1] ?? "definition";
}

function starterContentsFor(item: ProjectSetupFile) {
  const parts = item.path.split("/");
  const sourceIndex =
    item.kind === "skill" ? parts.length - 2 : parts.length - 1;
  const sourceName = parts[sourceIndex] ?? "project-definition";
  const identifier = sourceName.replace(/\.(toml|md)$/i, "");
  const title = identifier
    .split(/[-_]/)
    .filter(Boolean)
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(" ");
  const description =
    item.kind === "agent"
      ? "Describe this agent's project role and when it should be used."
      : "Describe when this skill should be used and the outcome it produces.";
  if (item.kind === "guidance") {
    return "# Project Agent Instructions\n\n## Objective\n\nDescribe how agents should work in this project.\n";
  }
  if (item.kind === "agent" && item.path.startsWith(".codex/")) {
    return `name = "${identifier}"\ndescription = ${JSON.stringify(description)}\ndeveloper_instructions = """\n# Role\n\n${description}\n\n# Working approach\n\n- Inspect relevant context before acting.\n- Make focused, reviewable changes.\n- Verify the result.\n"""\n`;
  }
  return `---\nname: ${identifier}\ndescription: ${JSON.stringify(description)}\n---\n\n# ${title}\n\n${description}\n\n## Working approach\n\n1. Inspect the relevant project context.\n2. Perform the smallest complete change.\n3. Verify the result and report limitations.\n`;
}

function LibraryEmpty({ filtered }: { filtered: boolean }) {
  return (
    <div className="library-empty library-empty-compact">
      {filtered ? <Search size={24} /> : <Sparkles size={24} />}
      <h3>{filtered ? "No matching skills" : "No skills found"}</h3>
      <p>
        {filtered ? (
          "Change the search or filters to see the rest of the library."
        ) : (
          <>
            Create a new skill or add a folder containing an{" "}
            <code>.agents/skills</code>, <code>.codex/skills</code>, or{" "}
            <code>.claude/skills</code> library.
          </>
        )}
      </p>
    </div>
  );
}

function SetupLoading({ label }: { label: string }) {
  return (
    <div className="project-setup-loading" aria-live="polite">
      <LoaderCircle className="is-spinning" size={20} />
      <span>{label}</span>
    </div>
  );
}

function SetupError({ message }: { message: string }) {
  return (
    <div className="project-setup-error" role="alert">
      <AlertTriangle size={15} />
      <span>{message}</span>
    </div>
  );
}

function LibraryNotice({ result }: { result: LibraryImportResult }) {
  return (
    <div className="library-notice" role="status">
      <CheckCircle2 size={15} />
      <span>
        {result.replaced ? "Replaced" : "Added"} at {result.targetPath}
        {result.backupPath ? ` · Backup: ${result.backupPath}` : ""}
      </span>
    </div>
  );
}

function LibraryDefinitionNotice({
  result,
}: {
  result: LibraryDefinitionMutationResult;
}) {
  const saved = result.action === "saved";
  const message =
    result.action === "deleted"
      ? "Skill removed from the CNERD Library"
      : result.action === "duplicated"
        ? "Skill duplicated in the CNERD Library"
        : saved
          ? "CNERD Library definition saved"
          : "Editable CNERD Library copy created";
  return (
    <div className="library-notice" role="status">
      <CheckCircle2 size={15} />
      <span title={result.sourcePath}>
        {message}
        {result.backupPath ? " · recoverable backup verified" : ""}
      </span>
    </div>
  );
}

function ProjectSkillNotice({
  result,
}: {
  result: ProjectSkillMutationResult;
}) {
  const actionLabel =
    result.action === "linked"
      ? "Master skill linked to this project"
      : result.action === "enabled-default"
        ? "Optional CNERD skill added to this project"
        : result.action === "disabled-default"
          ? "Optional CNERD skill removed from this project"
          : result.action === "unlinked"
            ? "Skill unlinked; master copy preserved"
            : result.action === "unlinked-agent"
              ? "Agent unlinked; library master preserved"
              : result.action === "deleted"
                ? "Project definition deleted"
                : result.action === "moved-agent"
                  ? "Agent moved to the local CNERD Library"
                  : result.action === "moved"
                    ? "Skill moved to the CNERD Library and linked back"
                    : result.action === "materialized"
                      ? "Linked skill copied into this project"
                      : result.action === "created"
                        ? "Project definition created"
                        : "Project definition saved";
  return (
    <div className="library-notice" role="status">
      <CheckCircle2 size={15} />
      <span
        title={
          result.backupPath
            ? `Recoverable backup: ${result.backupPath}`
            : result.projectPath
        }
      >
        {actionLabel}
        {result.backupPath ? " · backup verified" : ""}
      </span>
    </div>
  );
}

function ScanWarning({
  truncated,
  warningCount,
  label,
}: {
  truncated: boolean;
  warningCount: number;
  label: string;
}) {
  return (
    <div className="project-setup-warning">
      <AlertTriangle size={13} />
      <span>
        {truncated
          ? `${label} reached a safety limit.`
          : `${warningCount} item warning${warningCount === 1 ? "" : "s"}.`}
      </span>
    </div>
  );
}

function LibraryStateIcon({ item }: { item: LibraryItem }) {
  if (item.projectState === "linked") {
    return (
      <Link2 className="library-state-linked" size={13} aria-hidden="true" />
    );
  }
  if (!item.valid) {
    return (
      <AlertTriangle
        className="setup-invalid-icon"
        size={13}
        aria-hidden="true"
      />
    );
  }
  if (item.projectState === "exact") {
    return (
      <CheckCircle2
        className="library-state-exact"
        size={13}
        aria-hidden="true"
      />
    );
  }
  if (
    item.projectState === "modified" ||
    item.projectState === "update-available"
  ) {
    return (
      <AlertTriangle
        className="library-state-modified"
        size={13}
        aria-hidden="true"
      />
    );
  }
  return (
    <Plus className="library-state-missing" size={13} aria-hidden="true" />
  );
}

function LibraryStateBadge({ item }: { item: LibraryItem }) {
  const state = !item.valid ? "invalid" : item.projectState;
  const label =
    state === "linked"
      ? "Linked"
      : state === "exact"
        ? "Added"
        : state === "modified"
          ? "Different version"
          : state === "update-available"
            ? "Update available"
            : state === "invalid"
              ? "Needs attention"
              : "Not in project";
  return (
    <span
      className={`library-list-state is-${state}`}
      title={
        !item.valid
          ? "Required skill metadata is missing"
          : projectStateHelp(item)
      }
    >
      <LibraryStateIcon item={item} />
      <span>{label}</span>
    </span>
  );
}

function SetupIcon({ kind }: { kind: string }) {
  if (kind === "agent") return <Bot size={15} aria-hidden="true" />;
  if (kind === "skill") return <BookOpen size={15} aria-hidden="true" />;
  return <FileText size={15} aria-hidden="true" />;
}

function kindLabel(kind: string) {
  if (kind === "agent") return "Custom agent";
  if (kind === "skill") return "Project skill";
  return "Project guidance";
}

function matchesEditableDefinition(item: ProjectSetupFile) {
  return (
    matchesDefinitionKind(item.kind) &&
    item.editable &&
    !item.previewTruncated &&
    item.scope !== "linked"
  );
}

function matchesDefinitionKind(kind: string) {
  return kind === "agent" || kind === "skill";
}

function libraryVariantKey(item: LibraryItem) {
  return `${item.provider}:${item.destinationPath.toLowerCase()}`;
}

function isStandardSkillRoot(root: string) {
  const normalized = root.replace(/\\/g, "/").replace(/\/+$/, "");
  return /\.(?:agents|codex|claude)\/skills$/i.test(normalized);
}

function standardSkillRootLabel(root: string) {
  const normalized = root.replace(/\\/g, "/").replace(/\/+$/, "");
  if (/\.codex\/skills$/i.test(normalized)) return "Codex skills";
  if (/\.claude\/skills$/i.test(normalized)) return "Claude skills";
  return "Shared agent skills";
}

function normalizedSkillDestination(value: string) {
  return value
    .replace(/\\/g, "/")
    .replace(/\/SKILL\.md$/i, "")
    .replace(/\/+$/, "")
    .toLowerCase();
}

function skillLogicalName(item: LibraryItem) {
  const parts = normalizedSkillDestination(item.destinationPath).split("/");
  return parts[parts.length - 1];
}

function isCatalogSkillDuplicate(
  item: LibraryItem,
  bundledSkills: BundledSkill[],
) {
  if (item.kind !== "skill") return false;
  const logicalName = skillLogicalName(item);
  return bundledSkills.some(
    (skill) =>
      skill.name.toLowerCase() === logicalName &&
      (skill.core || skill.fingerprint === item.fingerprint),
  );
}

function visibleLibrarySkills(
  items: LibraryItem[],
  bundledSkills: BundledSkill[],
) {
  return items.filter(
    (item) =>
      item.kind === "skill" && !isCatalogSkillDuplicate(item, bundledSkills),
  );
}

function bundledSkillListId(skill: BundledSkill) {
  return `bundled:${skill.name}`;
}

function withLibrarySource(item: LibraryItem, sourcePath: string): LibraryItem {
  return item.sourcePath === sourcePath ? item : { ...item, sourcePath };
}

function managedDefinitionSource(item: LibraryItem, managedRoot: string) {
  const normalizedRoot = managedRoot.replace(/\\/g, "/").replace(/\/+$/, "");
  return (
    item.sourceLocations.find((source) => {
      const normalizedPath = source.path.replace(/\\/g, "/");
      return (
        normalizedPath === normalizedRoot ||
        normalizedPath.startsWith(`${normalizedRoot}/`)
      );
    })?.path ?? null
  );
}

function normalizeSkillIdentifier(value: string) {
  return value
    .toLowerCase()
    .replace(/\s+/g, "-")
    .replace(/[^a-z0-9_-]/g, "")
    .replace(/^[-_]+/, "")
    .slice(0, 64);
}

function skillFrontmatterName(contents: string) {
  const lines = contents.split(/\r?\n/);
  if (lines[0]?.trim() !== "---") return null;
  for (let index = 1; index < lines.length; index += 1) {
    const line = lines[index];
    if (line.trim() === "---") return null;
    const match = line.match(/^\s*name\s*:\s*(.*?)\s*$/);
    if (!match) continue;
    const configured = match[1].replace(/^(?:"|')|(?:"|')$/g, "");
    return /^[a-z0-9][a-z0-9_-]{0,63}$/.test(configured) ? configured : null;
  }
  return null;
}

function replaceSkillFrontmatterName(contents: string, name: string) {
  const lines = contents.split("\n");
  if (lines[0]?.trim() !== "---") return contents;
  for (let index = 1; index < lines.length; index += 1) {
    if (lines[index].trim() === "---") break;
    if (/^\s*name\s*:/.test(lines[index])) {
      lines[index] = `name: ${name}`;
      return lines.join("\n");
    }
  }
  return contents;
}

async function fingerprintText(contents: string) {
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(contents),
  );
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
}

function providerLabel(provider: string) {
  if (provider === "claude") return "Claude";
  if (provider === "codex") return "Codex";
  return "Shared";
}

function projectStateLabel(state: string) {
  if (state === "linked") return "Linked to project";
  if (state === "exact") return "Added to project";
  if (state === "update-available") return "Update available";
  if (state === "modified") return "Different project version";
  return "Not in project";
}

function projectStateHelp(item: LibraryItem) {
  if (item.projectState === "linked") {
    return "The project path points to this CNERD-managed master skill.";
  }
  if (item.projectState === "exact") {
    return "The project fingerprint exactly matches this version.";
  }
  if (item.projectState === "modified") {
    return "The destination exists with different contents. Replacement needs review.";
  }
  if (item.projectState === "update-available") {
    return "The source changed while the project copy stayed unchanged. Updating is optional.";
  }
  return "The provider-specific destination is available.";
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function localErrorMessage(error: unknown) {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "The library action could not be completed.";
}
