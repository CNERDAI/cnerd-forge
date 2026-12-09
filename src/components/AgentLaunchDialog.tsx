import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
} from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertCircle,
  Bot,
  LoaderCircle,
  Plus,
  SlidersHorizontal,
  Trash2,
  Users,
  X,
} from "lucide-react";
import type {
  AgentExecutionTarget,
  AgentProfile,
  CollaborationParticipantInput,
  Environment,
  FollowUpInputCandidate,
  MachinePermissionState,
  ProviderConnection,
  RuntimeModel,
  RuntimeProvider,
  StartCollaborationRequest,
  WorkflowTemplate,
} from "../modules/core/types";
import {
  DEFAULT_CLAUDE_EXECUTION_TARGET,
  DEFAULT_CODEX_EXECUTION_TARGET,
} from "../modules/core/types";
import { ExecutionTargetFields } from "./ExecutionTargetFields";
import {
  summarizeAccess,
  type FirstTaskSnapshot,
} from "../modules/core/first-task-launch";

type RunMode = "single" | "collaborate";

type ParticipantDraft = CollaborationParticipantInput;

interface AgentLaunchDialogProps {
  projectId: string;
  projectName: string;
  initialProfileId: string;
  initialMode?: RunMode;
  initialObjective?: string;
  initialDiscussionTitle?: string;
  parentRunId?: string | null;
  initialContinuationBrief?: string;
  followUpCandidates?: FollowUpInputCandidate[];
  attachmentPaths?: string[];
  profiles: AgentProfile[];
  connections: ProviderConnection[];
  modelsByProvider: Record<string, RuntimeModel[]>;
  providers?: RuntimeProvider[];
  environments?: Environment[];
  machinePermissionState?: MachinePermissionState | null;
  modelCatalogErrors?: Record<string, string | null>;
  modelCatalogLoading?: Record<string, boolean>;
  onRetryModels?: (providerId: string, connectionId: string) => void;
  onOpenProviderCapabilities?: () => void;
  templates?: WorkflowTemplate[];
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onStartSingle: (
    profileId: string,
    target: AgentExecutionTarget,
    approvalPolicy: "manual" | "yolo",
    environmentId: string | null,
  ) => Promise<boolean>;
  onStartCollaboration: (
    request: StartCollaborationRequest,
  ) => Promise<boolean>;
  leadSpecialistsAvailable?: boolean;
  onOpenLeadSpecialists?: () => void;
  firstTask?: FirstTaskSnapshot | null;
  firstTaskProgress?: string;
  onEditTask?: () => void;
}

function id(): string {
  return (
    globalThis.crypto?.randomUUID?.() ??
    `participant-${Date.now()}-${Math.random()}`
  );
}

export function AgentLaunchDialog({
  projectId,
  projectName,
  initialProfileId,
  initialMode = "single",
  initialObjective = "",
  initialDiscussionTitle = "",
  parentRunId = null,
  initialContinuationBrief = "",
  followUpCandidates = [],
  attachmentPaths = [],
  profiles,
  connections,
  modelsByProvider,
  providers = [],
  environments = [],
  machinePermissionState = null,
  modelCatalogErrors = {},
  modelCatalogLoading = {},
  onRetryModels,
  onOpenProviderCapabilities = () => undefined,
  templates = [],
  busy,
  error,
  onClose,
  onStartSingle,
  onStartCollaboration,
  leadSpecialistsAvailable = false,
  onOpenLeadSpecialists = () => undefined,
  firstTask = null,
  firstTaskProgress = "idle",
  onEditTask = onClose,
}: AgentLaunchDialogProps) {
  const initialProfile =
    profiles.find((profile) => profile.id === initialProfileId) ?? profiles[0];
  const [mode, setMode] = useState<RunMode>(initialMode);
  const [singleProfileId, setSingleProfileId] = useState(
    initialProfile?.id ?? "",
  );
  const [singleTarget, setSingleTarget] = useState<AgentExecutionTarget>(
    initialProfile?.defaultExecutionTarget ?? DEFAULT_CODEX_EXECUTION_TARGET,
  );
  const [participants, setParticipants] = useState<ParticipantDraft[]>(() => [
    {
      participantId: id(),
      agentProfileId: initialProfile?.id ?? "",
      executionTarget: { ...DEFAULT_CODEX_EXECUTION_TARGET },
    },
    {
      participantId: id(),
      agentProfileId: initialProfile?.id ?? "",
      executionTarget: { ...DEFAULT_CLAUDE_EXECUTION_TARGET },
    },
  ]);
  const [finalizerParticipantId, setFinalizerParticipantId] = useState(
    () => participants[0]?.participantId ?? "",
  );
  const [sharedInputPaths, setSharedInputPaths] = useState(attachmentPaths);
  const [objective, setObjective] = useState(initialObjective);
  const [discussionTitle, setDiscussionTitle] = useState(
    initialDiscussionTitle || suggestedDiscussionTitle(initialObjective),
  );
  const [continuationBrief, setContinuationBrief] = useState(
    initialContinuationBrief,
  );
  const [rounds, setRounds] = useState(1);
  const [templateSlug, setTemplateSlug] = useState("model-collaboration");
  const [approvalPolicy, setApprovalPolicy] = useState<"manual" | "yolo">(
    "manual",
  );
  const [environmentId, setEnvironmentId] = useState(
    () =>
      environments.find(
        (environment) =>
          environment.kind === "primary" && environment.state === "ready",
      )?.id ??
      environments.find((environment) => environment.state === "ready")?.id ??
      "",
  );
  const [validationError, setValidationError] = useState<string | null>(null);
  const [advancedOpen, setAdvancedOpen] = useState(!firstTask);
  const dialogRef = useRef<HTMLElement>(null);

  useEffect(() => {
    if (environmentId || environments.length === 0) return;
    setEnvironmentId(
      environments.find(
        (environment) =>
          environment.kind === "primary" && environment.state === "ready",
      )?.id ??
        environments.find((environment) => environment.state === "ready")?.id ??
        "",
    );
  }, [environmentId, environments]);

  const exactDuplicate = useMemo(() => {
    const seen = new Set<string>();
    for (const participant of participants) {
      const target = participant.executionTarget;
      const key = [
        participant.agentProfileId,
        target.providerId,
        target.connectionId,
        target.modelPolicy === "pinned"
          ? (target.modelId ?? "default")
          : "auto",
      ].join("|");
      if (seen.has(key)) return true;
      seen.add(key);
    }
    return false;
  }, [participants]);
  const capabilityError = useMemo(() => {
    const unsupported = (providerId: string, capability: string) => {
      const provider = providers.find(
        (candidate) => candidate.id === providerId,
      );
      if (!provider) return null;
      const support = provider.capabilities.find(
        (entry) => entry.capability === capability,
      );
      return support?.level === "unsupported"
        ? (support.reason ?? `${provider.name} does not support ${capability}.`)
        : null;
    };
    if (mode === "single") {
      const selectedProfile = profiles.find(
        (profile) => profile.id === singleProfileId,
      );
      const effectiveWrite =
        selectedProfile?.sandboxMode === "workspace-write" &&
        machinePermissionState?.ceiling === "workspace_write";
      const provider = providers.find(
        (candidate) => candidate.id === singleTarget.providerId,
      );
      const sandboxSupport = provider?.capabilities.find(
        (entry) => entry.capability === "sandbox_enforcement",
      );
      return (
        unsupported(singleTarget.providerId, "sandbox_enforcement") ??
        (effectiveWrite &&
        sandboxSupport?.level === "limited" &&
        singleTarget.providerId !== "openai-compatible"
          ? (sandboxSupport.reason ??
            `${provider?.name ?? "This provider"} cannot enforce workspace-write sessions.`)
          : null) ??
        (approvalPolicy === "yolo"
          ? unsupported(singleTarget.providerId, "approvals")
          : null)
      );
    }
    for (const participant of participants) {
      const reason =
        unsupported(
          participant.executionTarget.providerId,
          "multi_agent_support",
        ) ??
        unsupported(
          participant.executionTarget.providerId,
          "structured_handoffs",
        ) ??
        (approvalPolicy === "yolo"
          ? unsupported(participant.executionTarget.providerId, "approvals")
          : null);
      if (reason) return reason;
    }
    return null;
  }, [
    approvalPolicy,
    machinePermissionState?.ceiling,
    mode,
    participants,
    profiles,
    providers,
    singleProfileId,
    singleTarget.providerId,
  ]);
  const selectedSingleProfile = profiles.find(
    (profile) => profile.id === singleProfileId,
  );
  const targetValidationError = useMemo(() => {
    if (mode !== "single") return null;
    if (!selectedSingleProfile)
      return "The selected agent is no longer available.";
    if (
      environments.length > 0 &&
      !environments.some(
        (environment) =>
          environment.id === environmentId && environment.state === "ready",
      )
    ) {
      return "The selected environment is no longer ready.";
    }
    const selectedConnection = connections.find(
      (connection) =>
        connection.providerId === singleTarget.providerId &&
        connection.id === singleTarget.connectionId,
    );
    if (!selectedConnection) {
      return "The selected provider connection is no longer available.";
    }
    if (!selectedConnection.available || !selectedConnection.authenticated) {
      return "The selected provider connection needs setup before this task can start.";
    }
    if (singleTarget.modelPolicy !== "pinned") return null;
    if (!singleTarget.modelId) {
      return "The pinned execution target does not name a model.";
    }
    const catalogKey = `${singleTarget.providerId}:${singleTarget.connectionId}`;
    if (modelCatalogLoading[catalogKey]) {
      return "Checking whether the pinned model is available…";
    }
    const models =
      modelsByProvider[catalogKey] ??
      modelsByProvider[singleTarget.providerId] ??
      [];
    if (!models.some((model) => model.id === singleTarget.modelId)) {
      return modelCatalogErrors[catalogKey]
        ? "The pinned model could not be verified because its catalog is unavailable."
        : "The pinned model is no longer available on this connection.";
    }
    return null;
  }, [
    connections,
    environmentId,
    environments,
    mode,
    modelCatalogErrors,
    modelCatalogLoading,
    modelsByProvider,
    selectedSingleProfile,
    singleTarget.connectionId,
    singleTarget.modelId,
    singleTarget.modelPolicy,
    singleTarget.providerId,
  ]);
  const accessSummary = summarizeAccess(
    selectedSingleProfile ?? null,
    machinePermissionState,
  );
  const requestedSandbox = selectedSingleProfile?.sandboxMode ?? "read-only";
  const machineCeiling = !machinePermissionState
    ? "Checking access…"
    : machinePermissionState.ceiling === "read_only"
      ? "read-only"
      : "workspace-write";
  const effectiveSandbox =
    singleTarget.providerId === "openai-compatible"
      ? "read-only (provider limit)"
      : (accessSummary.effectiveSandbox ?? "Checking access…");

  useEffect(() => {
    if (!firstTask) return;
    const dialog = dialogRef.current;
    if (!dialog) return;
    const focusable =
      dialog.querySelector<HTMLElement>(
        ".first-task-review-summary button:not([disabled])",
      ) ??
      dialog.querySelector<HTMLElement>(
        "button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), summary",
      );
    focusable?.focus();
  }, [firstTask]);

  function handleDialogKeyDown(event: KeyboardEvent<HTMLElement>) {
    if (event.key === "Escape" && !busy) {
      event.preventDefault();
      onClose();
      return;
    }
    if (event.key !== "Tab") return;
    const focusable = Array.from(
      event.currentTarget.querySelectorAll<HTMLElement>(
        "button:not([disabled]):not([hidden]), input:not([disabled]):not([hidden]), select:not([disabled]):not([hidden]), textarea:not([disabled]):not([hidden]), summary",
      ),
    ).filter((element) => element.offsetParent !== null);
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setValidationError(null);
    if (mode === "single") {
      if (!singleProfileId) return setValidationError("Choose an agent.");
      await onStartSingle(
        singleProfileId,
        singleTarget,
        approvalPolicy,
        environmentId || null,
      );
      return;
    }
    if (!objective.trim() && sharedInputPaths.length === 0) {
      return setValidationError("Describe the objective or attach an input.");
    }
    if (!discussionTitle.trim() || discussionTitle.trim().length > 80) {
      return setValidationError(
        "Use a Discussion name between 1 and 80 characters.",
      );
    }
    if (continuationBrief.length > 2_000) {
      return setValidationError(
        "Keep the continuation brief under 2,000 characters.",
      );
    }
    if (parentRunId && !continuationBrief.trim()) {
      return setValidationError(
        "Review the prior result and add a continuation brief before starting the follow-up.",
      );
    }
    if (sharedInputPaths.length > 8) {
      return setValidationError("Choose no more than eight shared inputs.");
    }
    if (exactDuplicate) {
      return setValidationError(
        "Change the agent, connection, or model for the duplicate participant.",
      );
    }
    await onStartCollaboration({
      projectId,
      environmentId: environmentId || null,
      templateSlug,
      title: discussionTitle.trim(),
      objective: objective.trim() || "Review the attached inputs.",
      parentRunId,
      continuationBrief: continuationBrief.trim() || null,
      attachmentPaths: sharedInputPaths,
      participants,
      finalizerParticipantId,
      reviewRounds: rounds,
      approvalPolicy,
    });
  }

  function updateParticipant(index: number, next: Partial<ParticipantDraft>) {
    setParticipants((current) =>
      current.map((participant, position) =>
        position === index ? { ...participant, ...next } : participant,
      ),
    );
  }

  function removeParticipant(index: number) {
    const removed = participants[index];
    const remaining = participants.filter((_, position) => position !== index);
    setParticipants(remaining);
    if (removed?.participantId === finalizerParticipantId) {
      setFinalizerParticipantId(remaining[0]?.participantId ?? "");
    }
  }

  async function addSharedInputs() {
    const selected = await openDialog({
      title: "Add shared collaboration inputs",
      multiple: true,
      directory: false,
    });
    if (!selected) return;
    const additions = Array.isArray(selected) ? selected : [selected];
    setSharedInputPaths((current) => [
      ...current,
      ...additions.filter((path) => !current.includes(path)),
    ]);
  }

  return (
    <div
      className="dialog-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !busy) onClose();
      }}
    >
      <section
        ref={dialogRef}
        className="agent-launch-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="agent-launch-title"
        onKeyDown={handleDialogKeyDown}
      >
        <header className="decision-dialog-header">
          <div>
            <span className="workflow-eyebrow">
              <Bot size={13} /> {firstTask ? "Task review" : "Execution setup"}
            </span>
            <h2 id="agent-launch-title">
              {firstTask ? "Review and start" : `Start work in ${projectName}`}
            </h2>
            <p>
              {firstTask
                ? `Confirm this task for ${projectName} before anything runs.`
                : "An agent defines the job. The execution target defines which provider and model performs it."}
            </p>
          </div>
          <button
            className="icon-button"
            type="button"
            onClick={onClose}
            disabled={busy}
            aria-label="Close launch setup"
          >
            <X size={17} />
          </button>
        </header>
        <form
          className="agent-launch-form"
          onSubmit={(event) => void submit(event)}
        >
          {firstTask && (
            <section className="first-task-review-summary">
              <div>
                <strong>Task</strong>
                <button type="button" onClick={onEditTask} disabled={busy}>
                  Edit task
                </button>
              </div>
              <p>{firstTask.rawText.trim() || firstTask.prompt}</p>
              {firstTask.attachments.length > 0 && (
                <ul>
                  {firstTask.attachments.map((attachment) => (
                    <li key={attachment.path} title={attachment.path}>
                      {attachment.name}
                    </li>
                  ))}
                </ul>
              )}
              <dl>
                <div>
                  <dt>Agent</dt>
                  <dd>{selectedSingleProfile?.name ?? "Unavailable"}</dd>
                </div>
                <div>
                  <dt>Access</dt>
                  <dd>{accessSummary.text}</dd>
                </div>
                <div>
                  <dt>Initial focus</dt>
                  <dd>
                    Up to {selectedSingleProfile?.contextFileLimit ?? 0}{" "}
                    suggested files; the agent may inspect other files as
                    needed.
                  </dd>
                </div>
              </dl>
              <button
                className="button button-secondary first-task-advanced-toggle"
                type="button"
                aria-expanded={advancedOpen}
                onClick={() => setAdvancedOpen((open) => !open)}
              >
                <SlidersHorizontal size={14} /> Advanced settings
              </button>
            </section>
          )}

          <fieldset
            className={`run-mode-switch${firstTask && !advancedOpen ? " first-task-advanced-hidden" : ""}`}
          >
            <legend>Run mode</legend>
            <label className={mode === "single" ? "is-selected" : ""}>
              <input
                type="radio"
                name="run-mode"
                value="single"
                autoFocus={initialMode === "single"}
                checked={mode === "single"}
                onChange={() => setMode("single")}
              />
              <span>
                <Bot size={15} />
                <strong>Single</strong>
                <small>One agent and one execution target.</small>
              </span>
            </label>
            <label className={mode === "collaborate" ? "is-selected" : ""}>
              <input
                type="radio"
                name="run-mode"
                value="collaborate"
                autoFocus={initialMode === "collaborate"}
                checked={mode === "collaborate"}
                onChange={() => setMode("collaborate")}
              />
              <span>
                <Users size={15} />
                <strong>Collaborate</strong>
                <small>
                  Independent results, peer review, selected synthesis.
                </small>
              </span>
            </label>
          </fieldset>

          <section
            className={`launch-environment${firstTask && !advancedOpen ? " first-task-advanced-hidden" : ""}`}
            aria-labelledby="launch-environment-title"
          >
            <label>
              <span id="launch-environment-title">Environment</span>
              <select
                value={environmentId}
                onChange={(event) =>
                  setEnvironmentId(event.currentTarget.value)
                }
                required={environments.length > 0}
              >
                {environments.length === 0 && (
                  <option value="">Primary checkout · resolved on start</option>
                )}
                {environments.map((environment) => (
                  <option
                    key={environment.id}
                    value={environment.id}
                    disabled={environment.state !== "ready"}
                  >
                    {environment.name} ·{" "}
                    {environment.kind === "primary"
                      ? "primary checkout"
                      : "managed worktree"}
                    {environment.state === "ready"
                      ? ""
                      : ` · ${environment.state}`}
                  </option>
                ))}
              </select>
            </label>
            {mode === "single" ? (
              <p className="launch-permission-summary">
                <span>
                  Requested <strong>{requestedSandbox}</strong>
                </span>
                <span>
                  Machine ceiling <strong>{machineCeiling}</strong>
                </span>
                <span>
                  Effective <strong>{effectiveSandbox}</strong>
                </span>
              </p>
            ) : (
              <p>
                Collaboration analysis is read-only. Any later writing phase
                requires a manual writer choice and a workspace-write ceiling.
              </p>
            )}
          </section>

          {mode === "single" ? (
            <div
              className={`launch-target-grid${firstTask && !advancedOpen ? " first-task-advanced-hidden" : ""}`}
            >
              <label>
                <span>Agent</span>
                <select
                  value={singleProfileId}
                  onChange={(event) => {
                    const profileId = event.currentTarget.value;
                    const profile = profiles.find(
                      (candidate) => candidate.id === profileId,
                    );
                    setSingleProfileId(profileId);
                    setSingleTarget(
                      profile?.defaultExecutionTarget ??
                        DEFAULT_CODEX_EXECUTION_TARGET,
                    );
                  }}
                >
                  {profiles.map((profile) => (
                    <option key={profile.id} value={profile.id}>
                      {profile.name}
                    </option>
                  ))}
                </select>
              </label>
              <ExecutionTargetFields
                target={singleTarget}
                onChange={(target) => target && setSingleTarget(target)}
                providers={providers}
                connections={connections}
                modelsByTarget={modelsByProvider}
                modelCatalogErrors={modelCatalogErrors}
                modelCatalogLoading={modelCatalogLoading}
                onRetryModels={onRetryModels}
              />
            </div>
          ) : (
            <div className="collaboration-launch-fields">
              <label className="collaboration-objective">
                <span>Discussion name</span>
                <input
                  value={discussionTitle}
                  onChange={(event) =>
                    setDiscussionTitle(event.currentTarget.value)
                  }
                  maxLength={80}
                  placeholder="Name this Discussion"
                  required
                />
                <small>{discussionTitle.trim().length}/80</small>
              </label>
              <label className="round-count">
                <span>Workflow template</span>
                <select
                  value={templateSlug}
                  onChange={(event) =>
                    setTemplateSlug(event.currentTarget.value)
                  }
                >
                  {(templates.length > 0
                    ? templates.filter((template) =>
                        [
                          "model-collaboration",
                          "collaborative-implementation",
                        ].includes(template.slug),
                      )
                    : [
                        {
                          slug: "model-collaboration",
                          name: "Model Collaboration",
                        },
                        {
                          slug: "collaborative-implementation",
                          name: "Collaborative Implementation",
                        },
                      ]
                  ).map((template) => (
                    <option key={template.slug} value={template.slug}>
                      {template.name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="collaboration-objective">
                <span>Objective</span>
                <textarea
                  value={objective}
                  onChange={(event) => setObjective(event.currentTarget.value)}
                  placeholder="What should these participants solve or review together?"
                  rows={3}
                />
              </label>
              {parentRunId && (
                <label className="collaboration-objective continuation-brief-field">
                  <span>Continuation brief</span>
                  <textarea
                    value={continuationBrief}
                    onChange={(event) =>
                      setContinuationBrief(event.currentTarget.value)
                    }
                    maxLength={2000}
                    rows={5}
                    placeholder="Review the prior result's compact handoff before launching."
                  />
                  <small>
                    {continuationBrief.length}/2,000 · Review and edit before
                    launch
                  </small>
                  {!continuationBrief.trim() && (
                    <span className="collaboration-input-warning">
                      <AlertCircle size={14} /> The prior result did not contain
                      a valid continuation brief. Review the result and add a
                      compact handoff before starting.
                    </span>
                  )}
                </label>
              )}
              {parentRunId && followUpCandidates.length > 0 && (
                <fieldset className="follow-up-file-review">
                  <legend>
                    Files added or changed since the prior Discussion
                  </legend>
                  <p>
                    Confirm up to eight files to include. No provider is
                    contacted until you start.
                  </p>
                  {followUpCandidates.map((candidate, index) => {
                    const absolutePath = attachmentPaths[index];
                    return (
                      <label key={candidate.path}>
                        <input
                          type="checkbox"
                          checked={Boolean(
                            absolutePath &&
                            sharedInputPaths.includes(absolutePath),
                          )}
                          onChange={(event) => {
                            if (!absolutePath) return;
                            setSharedInputPaths((current) =>
                              event.currentTarget.checked
                                ? Array.from(
                                    new Set([...current, absolutePath]),
                                  )
                                : current.filter(
                                    (path) => path !== absolutePath,
                                  ),
                            );
                          }}
                        />
                        <span>
                          <strong>{candidate.name}</strong>
                          <small>
                            {candidate.changeKind} · {candidate.path}
                          </small>
                        </span>
                      </label>
                    );
                  })}
                </fieldset>
              )}
              <section
                className="collaboration-shared-inputs"
                aria-labelledby="shared-inputs-heading"
              >
                <div className="participant-table-heading">
                  <div>
                    <strong id="shared-inputs-heading">Shared inputs</strong>
                    <span>
                      {sharedInputPaths.length} pinned file
                      {sharedInputPaths.length === 1 ? "" : "s"}
                    </span>
                  </div>
                  <button
                    type="button"
                    className="button button-secondary"
                    onClick={() => void addSharedInputs()}
                    disabled={busy}
                  >
                    <Plus size={14} /> Add files
                  </button>
                </div>
                {sharedInputPaths.length > 0 ? (
                  <ul>
                    {sharedInputPaths.map((path) => (
                      <li key={path}>
                        <span title={path}>{fileName(path)}</span>
                        <button
                          className="icon-button"
                          type="button"
                          aria-label={`Remove ${fileName(path)}`}
                          onClick={() =>
                            setSharedInputPaths((current) =>
                              current.filter((candidate) => candidate !== path),
                            )
                          }
                          disabled={busy}
                        >
                          <X size={14} />
                        </button>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="collaboration-input-warning">
                    <AlertCircle size={14} /> No pinned shared inputs;
                    participants may inspect the project independently.
                  </p>
                )}
              </section>
              <div
                className="participant-table"
                role="group"
                aria-label="Collaboration participants"
              >
                <div className="participant-table-heading">
                  <div>
                    <strong>Participants</strong>
                    <span>2–4 isolated, read-only sessions</span>
                  </div>
                  <span>Final synthesizer</span>
                </div>
                {participants.map((participant, index) => (
                  <div
                    className="participant-row"
                    key={participant.participantId}
                  >
                    <span className="participant-number">{index + 1}</span>
                    <label>
                      <span>Agent</span>
                      <select
                        value={participant.agentProfileId}
                        onChange={(event) =>
                          updateParticipant(index, {
                            agentProfileId: event.currentTarget.value,
                          })
                        }
                      >
                        {profiles.map((profile) => (
                          <option key={profile.id} value={profile.id}>
                            {profile.name}
                          </option>
                        ))}
                      </select>
                    </label>
                    <ExecutionTargetFields
                      target={participant.executionTarget}
                      onChange={(executionTarget) =>
                        executionTarget &&
                        updateParticipant(index, { executionTarget })
                      }
                      providers={providers}
                      connections={connections}
                      modelsByTarget={modelsByProvider}
                      modelCatalogErrors={modelCatalogErrors}
                      modelCatalogLoading={modelCatalogLoading}
                      onRetryModels={onRetryModels}
                      compact
                    />
                    <label className="finalizer-radio">
                      <input
                        type="radio"
                        name="final-synthesizer"
                        value={participant.participantId}
                        checked={
                          finalizerParticipantId === participant.participantId
                        }
                        onChange={() =>
                          setFinalizerParticipantId(participant.participantId)
                        }
                      />
                      <span>Final</span>
                    </label>
                    <button
                      type="button"
                      className="icon-button"
                      disabled={busy || participants.length <= 2}
                      onClick={() => removeParticipant(index)}
                      aria-label={`Remove participant ${index + 1}`}
                    >
                      <Trash2 size={15} />
                    </button>
                  </div>
                ))}
                <button
                  type="button"
                  className="button button-secondary add-participant"
                  disabled={busy || participants.length >= 4}
                  onClick={() =>
                    setParticipants((current) => [
                      ...current,
                      {
                        participantId: id(),
                        agentProfileId: initialProfile?.id ?? "",
                        executionTarget: { ...DEFAULT_CODEX_EXECUTION_TARGET },
                      },
                    ])
                  }
                >
                  <Plus size={14} /> Add participant
                </button>
                <p className="finalizer-help">
                  After peer review, this participant receives every response
                  and writes the final team answer.
                </p>
              </div>
              <label className="round-count">
                <span>Peer review rounds</span>
                <select
                  value={rounds}
                  onChange={(event) =>
                    setRounds(Number(event.currentTarget.value))
                  }
                >
                  <option value={1}>1 round · recommended</option>
                  <option value={2}>2 rounds</option>
                  <option value={3}>3 rounds</option>
                </select>
              </label>
              <p className="round-count-help">
                One round includes independent answers, mutual review, and an
                automatic final synthesis.
              </p>
            </div>
          )}

          <label
            className={`yolo-launch-option${firstTask && !advancedOpen ? " first-task-advanced-hidden" : ""}`}
          >
            <input
              type="checkbox"
              checked={approvalPolicy === "yolo"}
              onChange={(event) =>
                setApprovalPolicy(
                  event.currentTarget.checked ? "yolo" : "manual",
                )
              }
            />
            <span>
              <strong>Auto-safe approvals</strong>
              <small>
                Auto-approve Codex requests to add, edit, or move files when
                writes are enabled, every affected path is verified inside the
                selected environment, and the request avoids sensitive files,
                Git metadata, symbolic links, and broader access.
              </small>
            </span>
          </label>
          {(capabilityError ||
            targetValidationError ||
            validationError ||
            error) && (
            <p className="workflow-error" role="alert">
              <AlertCircle size={14} />{" "}
              {capabilityError ??
                targetValidationError ??
                validationError ??
                error}
              {capabilityError && (
                <button type="button" onClick={onOpenProviderCapabilities}>
                  View capability matrix
                </button>
              )}
              {targetValidationError && firstTask && !advancedOpen && (
                <button type="button" onClick={() => setAdvancedOpen(true)}>
                  Review target
                </button>
              )}
            </p>
          )}
          <footer className="team-run-actions">
            <span>
              {mode === "single"
                ? "Single is selected fresh whenever this launch sheet opens."
                : "Provider/model assignments lock when work starts."}
            </span>
            <div>
              {mode === "collaborate" && (
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={onOpenLeadSpecialists}
                  disabled={busy || !leadSpecialistsAvailable}
                  title={
                    leadSpecialistsAvailable
                      ? "Use the existing bounded lead-and-specialists strategy"
                      : "Start or open an OpenAI session to use lead and specialists"
                  }
                >
                  Lead &amp; specialists…
                </button>
              )}
              <button
                className="button button-secondary"
                type="button"
                onClick={firstTask ? onEditTask : onClose}
                disabled={busy}
              >
                {firstTask ? "Back" : "Cancel"}
              </button>
              <button
                className="button button-primary"
                type="submit"
                disabled={
                  busy ||
                  profiles.length === 0 ||
                  Boolean(capabilityError) ||
                  Boolean(targetValidationError) ||
                  (firstTask && firstTaskProgress === "uncertain") ||
                  (mode === "single" && !accessSummary.canConfirm)
                }
              >
                {busy ? (
                  <LoaderCircle className="is-spinning" size={15} />
                ) : mode === "single" ? (
                  <Bot size={15} />
                ) : (
                  <Users size={15} />
                )}
                {busy && firstTaskProgress === "starting_session"
                  ? "Starting session…"
                  : busy && firstTaskProgress === "submitting_task"
                    ? "Starting task…"
                    : mode === "single"
                      ? firstTaskProgress === "uncertain"
                        ? "Status uncertain"
                        : firstTaskProgress === "failed"
                          ? "Retry task"
                          : firstTask
                            ? "Start task"
                            : "Start Session"
                      : "Start Collaboration"}
              </button>
            </div>
          </footer>
        </form>
      </section>
    </div>
  );
}

function fileName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

function suggestedDiscussionTitle(objective: string): string {
  const line = objective
    .split(/\r?\n/)
    .map((value) => value.trim())
    .find(Boolean);
  return (line || "New discussion").replace(/\s+/g, " ").slice(0, 80);
}
