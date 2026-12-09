import { profileStorage } from "../modules/core/profile-storage";
import {
  FormEvent,
  KeyboardEvent,
  Suspense,
  lazy,
  useEffect,
  useRef,
  useState,
} from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  Bot,
  Check,
  Copy,
  Download,
  FileText,
  Folder,
  FolderOpen,
  GitFork,
  Globe2,
  Image as ImageIcon,
  LoaderCircle,
  MessageCircle,
  Paperclip,
  Play,
  RefreshCw,
  Send,
  ShieldCheck,
  SlidersHorizontal,
  Square,
  SquareTerminal,
  Sparkles,
  ThumbsDown,
  ThumbsUp,
  Upload,
  Users,
  UserRound,
  X,
} from "lucide-react";
import type {
  AgentProfile,
  AgentSession,
  CollaborationRun,
  Environment,
  GeneratedImage,
  Project,
  ProviderConnection,
  RoutingDecision,
  RoutingTier,
  RunState,
  SkillSuggestion,
  TaskAttachment,
} from "../modules/core/types";
import type { AgentCatalogStatus } from "../modules/core/agent-selection";
import type { RunViewState } from "../modules/core/run-state";
import {
  parseStructuredProposal,
  responseMarkdown,
} from "../modules/core/conversation-export";
import { ActivityTimeline } from "./ActivityTimeline";
import {
  ConversationMinimap,
  type ConversationMinimapTarget,
} from "./ConversationMinimap";
import { TeamRunPanel } from "./TeamRunPanel";
import type {
  ActivityEntry,
  AgentNode,
  HandoffEnvelope,
} from "../modules/core/types";

const TerminalPanel = lazy(async () => ({
  default: (await import("./TerminalPanel")).TerminalPanel,
}));

type ResponseFeedback = "good" | "bad";
const RESPONSE_FEEDBACK_STORAGE_KEY = "cnerd:response-feedback";

function loadResponseFeedback(): Record<string, ResponseFeedback> {
  try {
    const stored: unknown = JSON.parse(
      profileStorage.getItem(RESPONSE_FEEDBACK_STORAGE_KEY) ?? "{}",
    );
    if (!stored || typeof stored !== "object" || Array.isArray(stored)) {
      return {};
    }
    return Object.fromEntries(
      Object.entries(stored).filter(
        (entry): entry is [string, ResponseFeedback] =>
          entry[1] === "good" || entry[1] === "bad",
      ),
    );
  } catch {
    return {};
  }
}

function storeResponseFeedback(feedback: Record<string, ResponseFeedback>) {
  profileStorage.setItem(
    RESPONSE_FEEDBACK_STORAGE_KEY,
    JSON.stringify(feedback),
  );
}

function launchDescription(description?: string) {
  const fallback = "A focused agent profile for this project session.";
  const sentences = (description?.trim() || fallback)
    .split(/(?<=[.!?])\s+(?=[A-Z])/u)
    .map((sentence) => sentence.trim())
    .filter(Boolean);
  const summary = sentences[0] ?? fallback;
  const boundary = sentences.find(
    (sentence) =>
      sentence !== summary &&
      /\bdoes not\b|\bdoesn’t\b|\bnot replace\b|\bnot impersonate\b/i.test(
        sentence,
      ),
  );
  return { summary, boundary };
}

function conversationTurnTarget(runId: string): ConversationMinimapTarget {
  return `turn:${runId}`;
}

interface ConversationProps {
  project: Project | null;
  environment?: Environment | null;
  session: AgentSession | null;
  providerConnections?: ProviderConnection[];
  selectedProfile: AgentProfile | null;
  agentCatalogStatus?: AgentCatalogStatus;
  profileCatalogError?: string | null;
  hasLiveSession: boolean;
  prompt: string;
  agentText: string;
  generatedImages: GeneratedImage[];
  runState: RunState;
  activities: ActivityEntry[];
  collaborationRun?: CollaborationRun | null;
  historyTurns?: Array<{
    runId: string;
    startedAt: string;
    endedAt: string | null;
    providerTurnId: string | null;
    submittedSkills: string[];
    webResearchEnabled?: boolean;
    view: RunViewState;
  }>;
  selectedRunId?: string | null;
  hasEarlierTurns?: boolean;
  historyBusy?: boolean;
  teamAgents?: AgentNode[];
  teamHandoffs?: HandoffEnvelope[];
  composerValue: string;
  attachments: TaskAttachment[];
  submittedAttachments: TaskAttachment[];
  submittedSkills: string[];
  submittedWebResearchEnabled?: boolean;
  attachmentBusy: boolean;
  busy: boolean;
  contextCompacting: boolean;
  terminalRequest: number;
  routingOverride: RoutingTier | null;
  routingPreview: RoutingDecision | null;
  routingOptions: RoutingDecision[];
  skillSuggestions: SkillSuggestion[];
  checkSkills: boolean;
  webResearchEnabled?: boolean;
  riskEscalationRecommended: boolean;
  availableProfiles: AgentProfile[];
  onComposerChange: (value: string) => void;
  onCheckSkillsChange: (checked: boolean) => void;
  onWebResearchEnabledChange?: (checked: boolean) => void;
  onRemoveSkillSuggestion: (name: string) => void;
  onAddAttachmentPaths: (paths: string[]) => void;
  onBrowseAttachments: () => void;
  onRemoveAttachment: (path: string) => void;
  onChooseProject: () => void;
  onStartSession: () => void;
  onReviewFirstTask?: () => void;
  onStartEmptySession?: () => void;
  onOpenAdvancedSetup?: () => void;
  firstTaskProgress?: string;
  accessSummary?: string;
  accessCanConfirm?: boolean;
  onRetryAgentCatalog?: () => void;
  onManageProfiles: () => void;
  onRevealProject: () => void;
  onSubmit: () => void;
  onCancel: () => void;
  onResumeSession?: () => void;
  onLoadEarlierTurns?: () => void;
  onExportResponse?: (runId: string, response: string) => void;
  onExportConversation?: () => void;
  conversationExportBusy?: boolean;
  onBranchConversation?: (runId: string, providerTurnId: string) => void;
  conversationBranchingEnabled?: boolean;
  onOpenTeamRun?: () => void;
  onOpenCollaboration?: () => void;
  teamRunEnabled?: boolean;
  onRoutingOverrideChange: (tier: RoutingTier | null) => void;
}

export function Conversation({
  project,
  environment = null,
  session,
  providerConnections = [],
  selectedProfile,
  agentCatalogStatus = "ready",
  profileCatalogError = null,
  hasLiveSession,
  prompt,
  agentText,
  generatedImages,
  runState,
  activities,
  collaborationRun = null,
  historyTurns = [],
  selectedRunId = null,
  hasEarlierTurns = false,
  historyBusy = false,
  teamAgents = [],
  teamHandoffs = [],
  composerValue,
  attachments,
  submittedAttachments,
  submittedSkills,
  submittedWebResearchEnabled = false,
  attachmentBusy,
  busy,
  contextCompacting,
  terminalRequest,
  routingOverride,
  skillSuggestions,
  checkSkills,
  webResearchEnabled = false,
  riskEscalationRecommended,
  availableProfiles,
  onComposerChange,
  onCheckSkillsChange,
  onWebResearchEnabledChange = () => undefined,
  onRemoveSkillSuggestion,
  onAddAttachmentPaths,
  onBrowseAttachments,
  onRemoveAttachment,
  onChooseProject,
  onStartSession,
  onReviewFirstTask = () => undefined,
  onStartEmptySession = onStartSession,
  onOpenAdvancedSetup = onStartSession,
  firstTaskProgress = "idle",
  accessSummary = "Checking access…",
  accessCanConfirm = false,
  onRetryAgentCatalog = () => undefined,
  onManageProfiles,
  onRevealProject,
  onSubmit,
  onCancel,
  onResumeSession = () => undefined,
  onLoadEarlierTurns = () => undefined,
  onExportResponse = () => undefined,
  onExportConversation = () => undefined,
  conversationExportBusy = false,
  onBranchConversation = () => undefined,
  conversationBranchingEnabled = true,
  onOpenTeamRun = () => undefined,
  onOpenCollaboration = () => undefined,
  teamRunEnabled = false,
}: ConversationProps) {
  const workspaceRef = useRef<HTMLElement>(null);
  const streamRef = useRef<HTMLDivElement>(null);
  const turnRefs = useRef(new Map<string, HTMLElement>());
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const [dropActive, setDropActive] = useState(false);
  const [terminalOpen, setTerminalOpen] = useState(false);
  const [mentionQuery, setMentionQuery] = useState<string | null>(null);
  const [mentionStart, setMentionStart] = useState(0);
  const [mentionIndex, setMentionIndex] = useState(0);
  const [responseFeedback, setResponseFeedback] =
    useState<Record<string, ResponseFeedback>>(loadResponseFeedback);
  const [copiedMessage, setCopiedMessage] = useState<string | null>(null);
  const [actionStatus, setActionStatus] = useState("");
  const [activeMinimapTarget, setActiveMinimapTarget] =
    useState<ConversationMinimapTarget>("top");
  const copiedTimerRef = useRef<number | null>(null);
  const attachmentsEnabled =
    Boolean(project) &&
    (!session || hasLiveSession) &&
    runState !== "running" &&
    !contextCompacting;
  const sessionTarget = session?.executionTarget ?? {
    providerId: session?.providerId ?? "codex",
    connectionId: "",
    modelId: null,
    reasoningEffort: null,
  };
  const sessionConnection = providerConnections.find(
    (connection) => connection.id === sessionTarget.connectionId,
  );
  const profileDescription = launchDescription(selectedProfile?.description);
  const displayedTurns =
    historyTurns.length > 0
      ? historyTurns
      : prompt
        ? [
            {
              runId: selectedRunId ?? "current",
              startedAt: session?.startedAt ?? "",
              endedAt: session?.endedAt ?? null,
              providerTurnId: null,
              submittedSkills,
              webResearchEnabled: submittedWebResearchEnabled,
              view: {
                prompt,
                attachments: submittedAttachments,
                agentText,
                generatedImages,
                activities,
                teamAgents,
                teamHandoffs,
                runState,
              } as RunViewState,
            },
          ]
        : [];

  useEffect(() => {
    if (terminalRequest > 0) setTerminalOpen(true);
  }, [terminalRequest]);

  useEffect(() => {
    setActiveMinimapTarget("top");
  }, [session?.id]);

  useEffect(
    () => () => {
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
    },
    [],
  );

  useEffect(() => {
    if (!attachmentsEnabled) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let webview;
    try {
      webview = getCurrentWebview();
    } catch {
      // Browser previews do not expose Tauri's native webview metadata.
      return;
    }
    void webview
      .onDragDropEvent((event) => {
        const element = workspaceRef.current;
        if (!element || event.payload.type === "leave") {
          setDropActive(false);
          return;
        }
        const position = event.payload.position.toLogical(
          window.devicePixelRatio || 1,
        );
        const bounds = element.getBoundingClientRect();
        const inside =
          position.x >= bounds.left &&
          position.x <= bounds.right &&
          position.y >= bounds.top &&
          position.y <= bounds.bottom;
        if (event.payload.type === "drop") {
          setDropActive(false);
          if (inside && event.payload.paths.length > 0) {
            onAddAttachmentPaths(event.payload.paths);
          }
          return;
        }
        setDropActive(inside);
      })
      .then((dispose) => {
        if (disposed) dispose();
        else unlisten = dispose;
      })
      .catch(() => {
        // The web preview has no native Tauri file-drop bridge.
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [attachmentsEnabled, onAddAttachmentPaths]);

  const terminalPanel = project && terminalOpen && (
    <Suspense
      fallback={
        <div className="project-terminal terminal-loading" role="status">
          Starting project terminal…
        </div>
      }
    >
      <TerminalPanel
        key={`${project.id}-${terminalRequest}`}
        project={project}
        environment={environment}
        onClose={() => setTerminalOpen(false)}
      />
    </Suspense>
  );

  if (!project) {
    return (
      <main className="workspace-main empty-workspace">
        <div className="empty-state">
          <span className="empty-state-icon">
            <Folder size={28} aria-hidden="true" />
          </span>
          <h2>Open a project folder</h2>
          <p>
            Use any readable local folder. When Git is available, CNERD also
            shows its branch and working-tree status.
          </p>
          <button
            className="button button-primary"
            type="button"
            onClick={onChooseProject}
          >
            <Folder size={16} />
            Choose folder
          </button>
        </div>
      </main>
    );
  }

  if (!session) {
    const standardChat = selectedProfile?.kind === "standard-chat";
    const catalogLoading = agentCatalogStatus === "loading";
    const catalogError = agentCatalogStatus === "error";
    const catalogEmpty = agentCatalogStatus === "ready" && !selectedProfile;
    const catalogUnavailable = catalogError || catalogEmpty;
    const launchTitle = catalogLoading
      ? "Loading project agent"
      : catalogUnavailable
        ? "Agent setup needs attention"
        : "What would you like to work on?";
    const launchDescription = catalogLoading
      ? "Verifying this project's Agent Team and default agent."
      : catalogError
        ? (profileCatalogError ??
          "CNERD could not load this project's agents. The applied Agent Team is unchanged.")
        : catalogEmpty
          ? "This project has no active agent. Link or activate an agent before starting a session."
          : profileDescription.summary;
    return (
      <main
        className="workspace-main session-launch-workspace"
        ref={workspaceRef}
      >
        {dropActive && (
          <div className="attachment-drop-overlay" role="status">
            <span className="attachment-drop-icon">
              <Upload size={22} aria-hidden="true" />
            </span>
            <strong>Drop to attach</strong>
            <span>Photos and files will be added to this task.</span>
          </div>
        )}
        <div className="session-launch-scroll">
          <section
            className="session-launch"
            aria-labelledby="session-launch-title"
          >
            <div className="session-launch-visual" aria-hidden="true">
              <span className="session-launch-node is-agent">
                {standardChat ? <MessageCircle size={25} /> : <Bot size={25} />}
              </span>
              <span className="session-launch-connector">
                <i />
              </span>
              <span className="session-launch-node is-workspace">
                <Folder size={24} />
              </span>
            </div>

            <span className="eyebrow">
              {catalogLoading
                ? "Preparing project"
                : catalogUnavailable
                  ? "Setup required"
                  : "Ready to start"}
            </span>
            <h2 id="session-launch-title">{launchTitle}</h2>
            <p
              className={`session-launch-description${catalogError ? " is-error" : ""}`}
              role={
                catalogError ? "alert" : catalogLoading ? "status" : undefined
              }
            >
              {launchDescription}
            </p>
            {!catalogUnavailable &&
              !catalogLoading &&
              profileDescription.boundary && (
                <p className="session-launch-boundary">
                  <ShieldCheck size={13} aria-hidden="true" />
                  {profileDescription.boundary}
                </p>
              )}

            <div className="session-launch-details">
              <span className="session-launch-section-label">Working in</span>
              <div className="session-launch-project">
                <span className="session-launch-project-icon">
                  <Folder size={18} aria-hidden="true" />
                </span>
                <span>
                  <strong title={project.workspacePath}>{project.name}</strong>
                  <small>
                    {project.workspaceKind === "git"
                      ? "Git workspace"
                      : "Local folder"}
                    {" · "}
                    {catalogLoading
                      ? "Agent access is being verified"
                      : catalogUnavailable
                        ? "Agent access is unavailable"
                        : accessSummary}
                  </small>
                </span>
              </div>

              {selectedProfile && (
                <>
                  <span className="session-launch-section-label">
                    Before you start
                  </span>
                  <dl className="session-launch-limits">
                    <div>
                      <dt>Initial context</dt>
                      <dd>
                        Initial focus: up to {selectedProfile.contextFileLimit}{" "}
                        suggested files; the agent may inspect other files as
                        needed.
                      </dd>
                    </div>
                    <div>
                      <dt>Task time limit</dt>
                      <dd>
                        Stops a task after {selectedProfile.runSeconds / 60}{" "}
                        minutes
                      </dd>
                    </div>
                    <div>
                      <dt>Tool-call limit</dt>
                      <dd>
                        Stops a task after {selectedProfile.toolCallLimit} tool
                        actions
                      </dd>
                    </div>
                  </dl>
                </>
              )}
            </div>

            {!catalogUnavailable && (
              <section className="first-task-composer">
                <label htmlFor="first-task-input">Task</label>
                <textarea
                  id="first-task-input"
                  ref={textareaRef}
                  value={composerValue}
                  rows={4}
                  placeholder="Describe a task for this project…"
                  onChange={(event) =>
                    onComposerChange(event.currentTarget.value)
                  }
                  onKeyDown={(event) => {
                    if (
                      event.key === "Enter" &&
                      (event.metaKey || event.ctrlKey) &&
                      !event.nativeEvent.isComposing
                    ) {
                      event.preventDefault();
                      onReviewFirstTask();
                    }
                  }}
                />
                {attachments.length > 0 && (
                  <AttachmentList
                    attachments={attachments}
                    onRemove={onRemoveAttachment}
                  />
                )}
                <div className="first-task-composer-tools">
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={onBrowseAttachments}
                    disabled={!attachmentsEnabled || attachmentBusy}
                  >
                    {attachmentBusy ? (
                      <LoaderCircle className="is-spinning" size={14} />
                    ) : (
                      <Paperclip size={14} />
                    )}
                    Attach files
                  </button>
                </div>
                <p className="session-launch-helper">
                  Enter adds a new line · ⌘/Ctrl+Enter opens review
                </p>
              </section>
            )}

            {catalogUnavailable ? (
              <div
                className="session-launch-recovery-actions"
                aria-label="Agent recovery actions"
              >
                <button
                  className="button button-primary"
                  type="button"
                  onClick={onRetryAgentCatalog}
                >
                  <RefreshCw size={15} aria-hidden="true" />
                  Retry agents
                </button>
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={onManageProfiles}
                >
                  <SlidersHorizontal size={14} aria-hidden="true" />
                  Review agents
                </button>
              </div>
            ) : (
              <>
                <button
                  className="button button-primary session-launch-start"
                  type="button"
                  onClick={onReviewFirstTask}
                  disabled={
                    busy ||
                    catalogLoading ||
                    !selectedProfile ||
                    !accessCanConfirm ||
                    attachmentBusy ||
                    (!composerValue.trim() && attachments.length === 0) ||
                    ["starting_session", "submitting_task"].includes(
                      firstTaskProgress,
                    )
                  }
                >
                  {busy || catalogLoading ? (
                    <LoaderCircle className="is-spinning" size={16} />
                  ) : (
                    <Play size={15} fill="currentColor" />
                  )}
                  {catalogLoading
                    ? "Loading agent…"
                    : busy
                      ? firstTaskProgress === "submitting_task"
                        ? "Starting task…"
                        : "Starting session…"
                      : "Review and start"}
                </button>
                <p className="session-launch-helper">
                  Review confirms the agent, environment, access, and execution
                  settings before anything runs.
                </p>
              </>
            )}

            <div
              className="session-launch-actions"
              aria-label="Project actions"
            >
              {!catalogUnavailable && (
                <button
                  className="button button-secondary session-launch-utility"
                  type="button"
                  onClick={onStartEmptySession}
                  disabled={busy || catalogLoading || !accessCanConfirm}
                >
                  <MessageCircle size={13} aria-hidden="true" />
                  Start empty session
                </button>
              )}
              {!catalogUnavailable && (
                <button
                  className="button button-secondary session-launch-utility"
                  type="button"
                  onClick={onOpenAdvancedSetup}
                  disabled={busy || catalogLoading}
                >
                  <SlidersHorizontal size={13} aria-hidden="true" />
                  Advanced setup…
                </button>
              )}
              {!catalogUnavailable && (
                <button
                  className="button button-secondary session-launch-utility"
                  type="button"
                  onClick={onManageProfiles}
                >
                  <SlidersHorizontal size={13} aria-hidden="true" />
                  {selectedProfile ? "Review profile" : "Review agents"}
                </button>
              )}
              <button
                className="button button-secondary session-launch-utility"
                type="button"
                onClick={onRevealProject}
              >
                <FolderOpen size={13} aria-hidden="true" />
                Reveal folder
              </button>
              <button
                className="button button-secondary session-launch-utility"
                type="button"
                onClick={() => setTerminalOpen((open) => !open)}
                aria-pressed={terminalOpen}
              >
                <SquareTerminal size={13} aria-hidden="true" />
                {terminalOpen ? "Close Terminal" : "Open Terminal"}
              </button>
            </div>
          </section>
        </div>
        {terminalPanel}
      </main>
    );
  }

  const canSubmit =
    hasLiveSession &&
    runState !== "running" &&
    !contextCompacting &&
    (composerValue.trim().length > 0 || attachments.length > 0);
  const mentionItems =
    mentionQuery === null
      ? []
      : [
          ...session.availableSkills
            .filter((skill) =>
              skill.name.toLowerCase().includes(mentionQuery.toLowerCase()),
            )
            .slice(0, 8)
            .map((skill) => ({
              kind: "Skill" as const,
              label: skill.name,
              description: skill.description,
              insertion: `@${skill.name}`,
            })),
          ...availableProfiles
            .filter(
              (profile) =>
                profile.state === "active" &&
                profile.name.toLowerCase().includes(mentionQuery.toLowerCase()),
            )
            .slice(0, 4)
            .map((profile) => ({
              kind: "Agent profile" as const,
              label: profile.name,
              description: profile.description,
              insertion: `@${profile.name.replace(/\s+/g, "-").toLowerCase()}`,
            })),
        ];

  function updateMention(value: string, caret: number) {
    const beforeCaret = value.slice(0, caret);
    const match = beforeCaret.match(/(?:^|\s)@([\w-]*)$/);
    if (!match) {
      setMentionQuery(null);
      return;
    }
    setMentionQuery(match[1]);
    setMentionStart(caret - match[1].length - 1);
    setMentionIndex(0);
  }

  function insertMention(item: (typeof mentionItems)[number]) {
    const textarea = textareaRef.current;
    const caret = textarea?.selectionStart ?? composerValue.length;
    const next = `${composerValue.slice(0, mentionStart)}${item.insertion} ${composerValue.slice(caret)}`;
    onComposerChange(next);
    setMentionQuery(null);
    window.requestAnimationFrame(() => {
      const nextCaret = mentionStart + item.insertion.length + 1;
      textarea?.focus();
      textarea?.setSelectionRange(nextCaret, nextCaret);
    });
  }

  function handleSubmit(event: FormEvent) {
    event.preventDefault();
    if (canSubmit) onSubmit();
  }

  async function copyMessage(key: string, text: string, label: string) {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedMessage(key);
      setActionStatus(`${label} copied.`);
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
      copiedTimerRef.current = window.setTimeout(() => {
        setCopiedMessage(null);
        copiedTimerRef.current = null;
      }, 1_500);
    } catch {
      setActionStatus(`${label} could not be copied.`);
    }
  }

  function updateResponseFeedback(runId: string, value: ResponseFeedback) {
    setResponseFeedback((current) => {
      const next = { ...current };
      if (next[runId] === value) delete next[runId];
      else next[runId] = value;
      storeResponseFeedback(next);
      return next;
    });
  }

  function handleKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (mentionItems.length > 0 && mentionQuery !== null) {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        setMentionIndex((current) =>
          event.key === "ArrowDown"
            ? (current + 1) % mentionItems.length
            : (current - 1 + mentionItems.length) % mentionItems.length,
        );
        return;
      }
      if (event.key === "Tab" || event.key === "Enter") {
        event.preventDefault();
        insertMention(mentionItems[mentionIndex] ?? mentionItems[0]);
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        setMentionQuery(null);
        return;
      }
    }
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      if (canSubmit) onSubmit();
    }
  }

  function scrollToConversationElement(element: HTMLElement) {
    const stream = streamRef.current;
    if (!stream) return;
    const streamBounds = stream.getBoundingClientRect();
    const elementBounds = element.getBoundingClientRect();
    const top = stream.scrollTop + elementBounds.top - streamBounds.top - 16;
    scrollConversationStream(Math.max(0, top));
  }

  function scrollConversationStream(top: number) {
    const stream = streamRef.current;
    if (!stream) return;
    const behavior = window.matchMedia?.("(prefers-reduced-motion: reduce)")
      .matches
      ? "auto"
      : "smooth";
    if (typeof stream.scrollTo === "function") {
      stream.scrollTo({ top, behavior });
    } else {
      stream.scrollTop = top;
    }
  }

  function handleMinimapSelect(target: ConversationMinimapTarget) {
    const stream = streamRef.current;
    if (!stream) return;
    setActiveMinimapTarget(target);
    if (target === "top") {
      scrollConversationStream(0);
      return;
    }
    if (target === "bottom") {
      scrollConversationStream(stream.scrollHeight);
      return;
    }
    const runId = target.slice("turn:".length);
    const turn = turnRefs.current.get(runId);
    if (turn) scrollToConversationElement(turn);
  }

  function handleConversationScroll() {
    const stream = streamRef.current;
    if (!stream) return;
    const edgeThreshold = 6;
    if (stream.scrollTop <= edgeThreshold) {
      setActiveMinimapTarget("top");
      return;
    }
    if (
      stream.scrollTop + stream.clientHeight >=
      stream.scrollHeight - edgeThreshold
    ) {
      setActiveMinimapTarget("bottom");
      return;
    }

    const streamBounds = stream.getBoundingClientRect();
    const readingLine =
      streamBounds.top + Math.min(stream.clientHeight * 0.34, 220);
    let nextTarget: ConversationMinimapTarget = "top";
    for (const turn of displayedTurns) {
      const element = turnRefs.current.get(turn.runId);
      if (!element || element.getBoundingClientRect().top > readingLine) break;
      nextTarget = conversationTurnTarget(turn.runId);
    }
    setActiveMinimapTarget(nextTarget);
  }

  return (
    <main className="workspace-main" ref={workspaceRef}>
      {dropActive && (
        <div className="attachment-drop-overlay" role="status">
          <span className="attachment-drop-icon">
            <Upload size={22} aria-hidden="true" />
          </span>
          <strong>Drop to attach</strong>
          <span>Photos and files will be added to this task.</span>
        </div>
      )}
      <div className="conversation-stream-region">
        <ConversationMinimap
          turns={displayedTurns.map((turn) => ({
            runId: turn.runId,
            prompt: turn.view.prompt,
            startedAt: turn.startedAt,
            runState: turn.view.runState,
            agents: turn.view.teamAgents ?? [],
            handoffs: turn.view.teamHandoffs ?? [],
          }))}
          sessionName={session.agentProfileName || "Agent"}
          sessionRole={session.agentProfileRole}
          activeTarget={activeMinimapTarget}
          hasEarlierTurns={hasEarlierTurns}
          historyBusy={historyBusy}
          onLoadEarlierTurns={onLoadEarlierTurns}
          onSelect={handleMinimapSelect}
        />
        <div
          className="stream-scroll"
          ref={streamRef}
          aria-live="polite"
          onScroll={handleConversationScroll}
        >
          <section
            className="conversation-section"
            aria-label="Task conversation"
          >
            <span className="sr-only" role="status" aria-live="polite">
              {actionStatus}
            </span>
            {hasEarlierTurns && (
              <button
                className="button button-secondary load-earlier-turns"
                type="button"
                disabled={historyBusy}
                onClick={onLoadEarlierTurns}
              >
                {historyBusy ? "Loading earlier turns…" : "Load earlier turns"}
              </button>
            )}
            {displayedTurns.length > 0 ? (
              displayedTurns.map((turn) => (
                <section
                  key={turn.runId}
                  ref={(element) => {
                    if (element) turnRefs.current.set(turn.runId, element);
                    else turnRefs.current.delete(turn.runId);
                  }}
                  className="transcript-turn"
                >
                  <article className="message message-user">
                    <div className="message-rail">
                      <span className="message-avatar">
                        <UserRound size={15} aria-hidden="true" />
                      </span>
                      <button
                        className="message-rail-action"
                        type="button"
                        aria-label="Copy your message"
                        title="Copy your message"
                        onClick={(event) => {
                          event.stopPropagation();
                          void copyMessage(
                            `user:${turn.runId}`,
                            turn.view.prompt,
                            "Your message",
                          );
                        }}
                      >
                        {copiedMessage === `user:${turn.runId}` ? (
                          <Check size={13} aria-hidden="true" />
                        ) : (
                          <Copy size={13} aria-hidden="true" />
                        )}
                      </button>
                    </div>
                    <div className="message-body">
                      <div className="message-label">You</div>
                      <TaskPromptContent prompt={turn.view.prompt} />
                      {turn.submittedSkills.length > 0 && (
                        <div
                          className="sent-skill-hints"
                          aria-label="Skills used"
                        >
                          {turn.submittedSkills.map((skill) => (
                            <span key={skill}>✦ @{skill}</span>
                          ))}
                        </div>
                      )}
                      {turn.webResearchEnabled && (
                        <div
                          className="sent-run-options"
                          aria-label="Run options used"
                        >
                          <span>
                            <Globe2 size={10} aria-hidden="true" />
                            Web research enabled
                          </span>
                        </div>
                      )}
                      {turn.view.attachments.length > 0 && (
                        <AttachmentList attachments={turn.view.attachments} />
                      )}
                    </div>
                  </article>
                  <ActivityTimeline
                    activities={turn.view.activities}
                    startedAt={turn.startedAt}
                    endedAt={turn.endedAt}
                    runState={turn.view.runState}
                  />
                  <article className="message message-agent">
                    <div className="message-rail">
                      <span className="message-avatar agent-avatar">
                        <Bot size={16} aria-hidden="true" />
                      </span>
                      <button
                        className="message-rail-action"
                        type="button"
                        disabled={!turn.view.agentText}
                        aria-label="Copy agent response"
                        title="Copy agent response"
                        onClick={(event) => {
                          event.stopPropagation();
                          void copyMessage(
                            `agent:${turn.runId}`,
                            responseMarkdown(turn.view.agentText),
                            "Agent response",
                          );
                        }}
                      >
                        {copiedMessage === `agent:${turn.runId}` ? (
                          <Check size={13} aria-hidden="true" />
                        ) : (
                          <Copy size={13} aria-hidden="true" />
                        )}
                      </button>
                      <button
                        className="message-rail-action"
                        type="button"
                        disabled={!turn.view.agentText}
                        aria-label="Export agent response as Markdown"
                        title="Export agent response as Markdown"
                        onClick={(event) => {
                          event.stopPropagation();
                          onExportResponse(
                            turn.runId,
                            responseMarkdown(turn.view.agentText),
                          );
                        }}
                      >
                        <Download size={13} aria-hidden="true" />
                      </button>
                    </div>
                    <div className="message-body">
                      <div className="message-label">
                        {session.agentProfileName || "Codex"}
                      </div>
                      {turn.view.agentText ? (
                        <AgentResponse
                          text={turn.view.agentText}
                          streaming={turn.view.runState === "running"}
                        />
                      ) : turn.view.runState === "running" ? (
                        <div className="thinking-state">
                          <span
                            className="thinking-dots"
                            aria-label={`${session.agentProfileName || "Codex"} is working`}
                          >
                            <i />
                            <i />
                            <i />
                          </span>
                          Working in the project…
                        </div>
                      ) : turn.view.generatedImages.length === 0 ? (
                        <p className="muted-copy">
                          {turn.view.error ||
                            "No agent response was recorded for this run."}
                        </p>
                      ) : null}
                      {turn.view.generatedImages.length > 0 && (
                        <GeneratedImageGallery
                          images={turn.view.generatedImages}
                        />
                      )}
                      {turn.view.agentText &&
                        turn.view.runState !== "running" && (
                          <footer className="response-footer">
                            <div className="response-actions">
                              <button
                                className="response-action"
                                type="button"
                                aria-label="Good response"
                                title="Good response"
                                aria-pressed={
                                  responseFeedback[turn.runId] === "good"
                                }
                                onClick={(event) => {
                                  event.stopPropagation();
                                  updateResponseFeedback(turn.runId, "good");
                                }}
                              >
                                <ThumbsUp size={13} aria-hidden="true" />
                              </button>
                              <button
                                className="response-action"
                                type="button"
                                aria-label="Bad response"
                                title="Bad response"
                                aria-pressed={
                                  responseFeedback[turn.runId] === "bad"
                                }
                                onClick={(event) => {
                                  event.stopPropagation();
                                  updateResponseFeedback(turn.runId, "bad");
                                }}
                              >
                                <ThumbsDown size={13} aria-hidden="true" />
                              </button>
                              <button
                                className="response-action"
                                type="button"
                                disabled={
                                  !conversationBranchingEnabled ||
                                  !turn.providerTurnId ||
                                  busy
                                }
                                aria-label="Branch conversation from this response"
                                title={
                                  !conversationBranchingEnabled
                                    ? "Conversation branching is currently available for OpenAI sessions"
                                    : turn.providerTurnId
                                      ? "Branch conversation from this response"
                                      : "Branching is unavailable for this saved response"
                                }
                                onClick={(event) => {
                                  event.stopPropagation();
                                  if (turn.providerTurnId) {
                                    onBranchConversation(
                                      turn.runId,
                                      turn.providerTurnId,
                                    );
                                  }
                                }}
                              >
                                <GitFork size={13} aria-hidden="true" />
                              </button>
                              <button
                                className="response-action"
                                type="button"
                                disabled={conversationExportBusy}
                                aria-label="Export entire conversation as Markdown"
                                title="Export entire conversation as Markdown"
                                onClick={(event) => {
                                  event.stopPropagation();
                                  onExportConversation();
                                }}
                              >
                                {conversationExportBusy ? (
                                  <LoaderCircle
                                    className="is-spinning"
                                    size={13}
                                    aria-hidden="true"
                                  />
                                ) : (
                                  <Download size={13} aria-hidden="true" />
                                )}
                              </button>
                            </div>
                            {turn.endedAt && (
                              <time dateTime={turn.endedAt}>
                                Completed{" "}
                                {new Date(turn.endedAt).toLocaleString()}
                              </time>
                            )}
                          </footer>
                        )}
                    </div>
                  </article>
                </section>
              ))
            ) : (
              <div className="conversation-empty">
                <Bot size={19} aria-hidden="true" />
                <div>
                  <h2>No tasks in this session yet</h2>
                  <p>
                    Start a task when you are ready. Project context and
                    efficiency remain available in the inspector.
                  </p>
                </div>
              </div>
            )}
          </section>

          {collaborationRun && (
            <button
              className="collaboration-session-link"
              type="button"
              onClick={onOpenCollaboration}
            >
              <Users size={15} aria-hidden="true" />
              <span>
                <strong>Part of a model collaboration</strong>
                Open the ordered discussion, handoffs, and final synthesis.
              </span>
              <span>Open collaboration</span>
            </button>
          )}
          <TeamRunPanel agents={teamAgents} handoffs={teamHandoffs} />
        </div>
      </div>

      {terminalPanel}

      <form className="composer" onSubmit={handleSubmit}>
        {!hasLiveSession && (
          <div className="historical-note">
            <span>This is saved history.</span>
            <button
              className="session-target-badge historical-resume-action"
              type="button"
              onClick={onResumeSession}
              disabled={busy}
            >
              <Play size={13} aria-hidden="true" />
              Resume session
            </button>
          </div>
        )}
        <div className="composer-meta-row">
          <button
            className={`activity-terminal-action${terminalOpen ? " is-active" : ""}`}
            type="button"
            onClick={() => setTerminalOpen((open) => !open)}
            aria-pressed={terminalOpen}
          >
            <SquareTerminal size={14} aria-hidden="true" /> Terminal
          </button>
          <span>
            Requested {session.requestedSandboxMode ?? session.sandboxMode} ·
            ceiling {session.machinePermissionCeiling ?? session.sandboxMode} ·
            effective {session.sandboxMode} · {session.runSeconds / 60} min ·{" "}
            {session.toolCallLimit} tools
          </span>
        </div>
        <div className="composer-box">
          {attachments.length > 0 && (
            <AttachmentList
              attachments={attachments}
              onRemove={onRemoveAttachment}
            />
          )}
          <label className="sr-only" htmlFor="task-prompt">
            Project task
          </label>
          <textarea
            ref={textareaRef}
            id="task-prompt"
            value={composerValue}
            onChange={(event) => {
              onComposerChange(event.currentTarget.value);
              updateMention(
                event.currentTarget.value,
                event.currentTarget.selectionStart,
              );
            }}
            onKeyDown={handleKeyDown}
            placeholder={
              hasLiveSession
                ? contextCompacting
                  ? "Compacting conversation context…"
                  : attachments.length > 0
                    ? "Add instructions for these attachments (optional)…"
                    : "Describe a focused project task…"
                : "Resume this session or start a new one"
            }
            rows={2}
            disabled={
              !hasLiveSession || runState === "running" || contextCompacting
            }
          />
          {mentionQuery !== null && mentionItems.length > 0 && (
            <div
              className="mention-menu"
              role="listbox"
              aria-label="Prompt mentions"
            >
              {mentionItems.map((item, index) => (
                <button
                  key={`${item.kind}-${item.label}`}
                  type="button"
                  className={index === mentionIndex ? "is-active" : undefined}
                  role="option"
                  aria-selected={index === mentionIndex}
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => insertMention(item)}
                >
                  <span>{item.label}</span>
                  <small>{item.kind}</small>
                </button>
              ))}
            </div>
          )}
          {skillSuggestions.length > 0 && (
            <div className="composer-skill-hints" aria-label="Suggested skills">
              {skillSuggestions.map((skill) => (
                <span
                  key={skill.name}
                  title={skill.description || skill.source}
                >
                  ✦ @{skill.name}
                  <button
                    type="button"
                    onClick={() => onRemoveSkillSuggestion(skill.name)}
                    aria-label={`Remove ${skill.name} skill suggestion`}
                  >
                    <X size={10} />
                  </button>
                </span>
              ))}
            </div>
          )}
          <button
            className="composer-attach-action"
            type="button"
            onClick={onBrowseAttachments}
            disabled={
              !attachmentsEnabled || attachmentBusy || attachments.length >= 8
            }
            aria-label="Attach files or photos"
            title={
              attachments.length >= 8
                ? "Eight attachments is the maximum"
                : "Attach files or photos"
            }
          >
            {attachmentBusy ? (
              <LoaderCircle className="is-spinning" size={15} />
            ) : (
              <Paperclip size={15} />
            )}
          </button>
          {hasLiveSession && (
            <span className="composer-input-hint">
              Drop files or photos · Enter to send · Shift+Enter for a new line
            </span>
          )}
          {runState === "running" ? (
            <button
              className="composer-action cancel-action"
              type="button"
              onClick={onCancel}
              disabled={busy}
              aria-label="Cancel current run"
              title="Cancel current run"
            >
              <Square size={14} fill="currentColor" />
            </button>
          ) : (
            <button
              className="composer-action send-action"
              type="submit"
              disabled={!canSubmit || busy}
              aria-label="Send task"
              title="Send task (Enter)"
            >
              <Send size={16} />
            </button>
          )}
        </div>
        <div className="composer-toolbar">
          <div className="composer-team-controls">
            <button
              className="team-run-trigger"
              type="button"
              onClick={onOpenTeamRun}
              disabled={
                !teamRunEnabled ||
                busy ||
                sessionTarget.providerId === "openai-compatible"
              }
              title={
                sessionTarget.providerId === "openai-compatible"
                  ? "Local-model sessions are single-agent in this release"
                  : "Start a bounded multi-model collaboration"
              }
            >
              <Users size={12} aria-hidden="true" />
              Collaborate
            </button>
          </div>
          <div className="composer-session-controls">
            <button
              type="button"
              className="session-target-badge"
              onClick={onStartSession}
              disabled={runState === "running" || contextCompacting}
              title={
                session
                  ? `Connected to ${sessionConnection?.name ?? "the selected runtime"}${sessionConnection?.baseUrl ? ` at ${sessionConnection.baseUrl}` : ""}. Provider and model are locked for this session. Start a new session to change them.`
                  : "Start a session to choose a provider and model."
              }
            >
              <Bot size={12} aria-hidden="true" />
              {session
                ? `${selectedProfile?.name ?? session.agentProfileName} · ${sessionTarget.providerId === "anthropic" ? "Claude" : sessionTarget.providerId === "openai-compatible" ? (sessionConnection?.name ?? "Local model") : "OpenAI"} · ${sessionTarget.modelId ?? "Auto"}${sessionTarget.reasoningEffort ? ` · ${sessionTarget.reasoningEffort}` : ""}`
                : "Session target"}
            </button>
            <label
              className="web-research-control"
              title={
                sessionTarget.providerId === "openai-compatible"
                  ? "Web research is unavailable for local-model sessions"
                  : "Allow provider-hosted live web search and page retrieval for this run. This does not enable shell network access."
              }
            >
              <input
                type="checkbox"
                checked={webResearchEnabled}
                onChange={(event) =>
                  onWebResearchEnabledChange(event.currentTarget.checked)
                }
                disabled={
                  !hasLiveSession ||
                  runState === "running" ||
                  contextCompacting ||
                  sessionTarget.providerId === "openai-compatible"
                }
              />
              <Globe2 size={11} aria-hidden="true" />
              Web research
            </label>
            <label
              className="skill-check-control"
              title="Check enabled skills for each prompt"
            >
              <input
                type="checkbox"
                checked={checkSkills}
                onChange={(event) =>
                  onCheckSkillsChange(event.currentTarget.checked)
                }
                disabled={
                  !hasLiveSession || runState === "running" || contextCompacting
                }
              />
              <Sparkles size={11} aria-hidden="true" />
              Check skills
            </label>
          </div>
        </div>
        {riskEscalationRecommended && routingOverride !== "deep" && (
          <p className="routing-risk-hint">
            Deep is recommended for this prompt; the session model will not
            change automatically.
          </p>
        )}
      </form>
    </main>
  );
}

function TaskPromptContent({ prompt }: { prompt: string }) {
  const summary = collaborationPromptSummary(prompt);
  if (!summary) return <p>{prompt}</p>;
  return (
    <div className="collaboration-prompt-summary">
      <strong>{summary.phase}</strong>
      <p>{summary.objective}</p>
      <span>
        {summary.sharedInputCount === 0
          ? "No pinned shared inputs"
          : `${summary.sharedInputCount} pinned shared input${summary.sharedInputCount === 1 ? "" : "s"}`}
      </span>
      <details>
        <summary>Technical details</summary>
        <pre>{prompt}</pre>
      </details>
    </div>
  );
}

function collaborationPromptSummary(prompt: string): {
  phase: string;
  objective: string;
  sharedInputCount: number;
} | null {
  const phaseMatch = prompt.match(/^COLLABORATION PHASE:\s*([^\n]+)/i);
  if (!phaseMatch) return null;
  const objectiveMatch = prompt.match(
    /(?:^|\n)(?:Original objective|Objective):\n([\s\S]*?)(?=\n\n(?:Immutable|Deterministic|Your current|Approved|All peer|Work independently|You are))/i,
  );
  const manifestMatch = prompt.match(
    /(?:Immutable input manifest|Immutable inputs):\n([^\n]+(?:\n(?!\n)[^\n]+)*)/i,
  );
  let sharedInputCount = 0;
  if (manifestMatch) {
    try {
      const parsed: unknown = JSON.parse(manifestMatch[1].trim());
      if (Array.isArray(parsed)) sharedInputCount = parsed.length;
    } catch {
      sharedInputCount = 0;
    }
  }
  return {
    phase: phaseMatch[1]
      .trim()
      .replace(/\b\w/g, (letter) => letter.toUpperCase()),
    objective:
      objectiveMatch?.[1].trim() ||
      "Continue the saved collaboration objective.",
    sharedInputCount,
  };
}

function GeneratedImageGallery({ images }: { images: GeneratedImage[] }) {
  return (
    <div
      className="generated-image-gallery"
      aria-label={`${images.length} generated ${images.length === 1 ? "image" : "images"}`}
    >
      {images.map((image, index) => {
        const filename = image.savedPath?.split(/[\\/]/).pop();
        return (
          <figure className="generated-image-card" key={image.id}>
            <img
              src={image.dataUrl}
              alt={generatedImageAlt(image, index)}
              decoding="async"
            />
            <figcaption>
              <span>Generated image</span>
              {filename && (
                <code title={image.savedPath ?? undefined}>{filename}</code>
              )}
            </figcaption>
          </figure>
        );
      })}
    </div>
  );
}

function AgentResponse({
  text,
  streaming,
}: {
  text: string;
  streaming: boolean;
}) {
  const proposal = parseStructuredProposal(text);
  if (!proposal) {
    return (
      <p className="agent-response">
        {text}
        {streaming && <span className="stream-caret" aria-hidden="true" />}
      </p>
    );
  }

  return (
    <div
      className="agent-response structured-proposal-response"
      aria-label="Structured proposal response"
    >
      {proposal.name && <ProposalField label="Name" value={proposal.name} />}
      {proposal.description && (
        <ProposalField label="Description" value={proposal.description} />
      )}
      <ProposalField
        label="Instructions"
        value={proposal.instructions}
        preserveWhitespace
      />
      {proposal.rationale && (
        <ProposalField label="Rationale" value={proposal.rationale} />
      )}
      {streaming && <span className="stream-caret" aria-hidden="true" />}
    </div>
  );
}

function ProposalField({
  label,
  value,
  preserveWhitespace = false,
}: {
  label: string;
  value: string;
  preserveWhitespace?: boolean;
}) {
  return (
    <section className="structured-proposal-field">
      <h3>{label}</h3>
      <div className={preserveWhitespace ? "preserve-whitespace" : undefined}>
        {value}
      </div>
    </section>
  );
}

function generatedImageAlt(image: GeneratedImage, index: number) {
  const prompt = image.revisedPrompt?.replace(/\s+/g, " ").trim();
  if (!prompt) return `Generated image ${index + 1}`;
  return `Generated image: ${prompt.slice(0, 180)}`;
}

function AttachmentList({
  attachments,
  onRemove,
}: {
  attachments: TaskAttachment[];
  onRemove?: (path: string) => void;
}) {
  return (
    <div
      className={`task-attachments${onRemove ? " is-editable" : " is-sent"}`}
      aria-label={`${attachments.length} attached ${attachments.length === 1 ? "file" : "files"}`}
    >
      {attachments.map((attachment) => (
        <div
          className="task-attachment"
          key={attachment.path}
          title={attachment.path}
        >
          <span className={`task-attachment-icon is-${attachment.kind}`}>
            {attachment.kind === "image" ? (
              <ImageIcon size={14} aria-hidden="true" />
            ) : (
              <FileText size={14} aria-hidden="true" />
            )}
          </span>
          <span className="task-attachment-copy">
            <strong>{attachment.name}</strong>
            <small>
              {attachment.kind === "image" ? "Image" : "File"} ·{" "}
              {formatBytes(attachment.sizeBytes)}
            </small>
          </span>
          {onRemove && (
            <button
              type="button"
              onClick={() => onRemove(attachment.path)}
              aria-label={`Remove ${attachment.name}`}
              title={`Remove ${attachment.name}`}
            >
              <X size={13} aria-hidden="true" />
            </button>
          )}
        </div>
      ))}
    </div>
  );
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
