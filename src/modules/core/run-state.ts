import type {
  ActivityEntry,
  AgentNode,
  GeneratedImage,
  HandoffEnvelope,
  NormalizedAgentEvent,
  PendingApproval,
  RunState,
  TaskAttachment,
  TokenUsage,
} from "./types";

export interface RunViewState {
  prompt: string;
  attachments: TaskAttachment[];
  agentText: string;
  generatedImages: GeneratedImage[];
  diff: string;
  pendingApproval: PendingApproval | null;
  pendingApprovals: PendingApproval[];
  usage: TokenUsage | null;
  rootThreadId: string | null;
  teamAgents: AgentNode[];
  teamHandoffs: HandoffEnvelope[];
  runState: RunState;
  activities: ActivityEntry[];
  error: string | null;
  /**
   * Per run, the sequence of the newest persisted event this view includes.
   * A persisted event at or below it is already in the view.
   */
  appliedSequences: Readonly<Record<string, number>>;
}

/**
 * Events from one runtime envelope. `sequence` is the run's persisted event
 * sequence, or null for an event that is never persisted (and so is never in
 * a history snapshot).
 */
export interface LiveEventBatch {
  runId: string | null;
  sequence: number | null;
  events: NormalizedAgentEvent[];
  /** The run whose complete view the live subscriber applied this batch to. */
  appliedToRunId?: string | null;
}

export type RunViewAction =
  | { type: "reset" }
  | { type: "replace"; state: RunViewState }
  | {
      type: "start";
      prompt: string;
      attachments?: TaskAttachment[];
      rootThreadId?: string | null;
    }
  | {
      type: "load";
      prompt: string;
      attachments?: TaskAttachment[];
      state: RunState;
      events: NormalizedAgentEvent[];
      toolCalls?: number;
      rootThreadId?: string | null;
    }
  | {
      type: "events";
      events: NormalizedAgentEvent[];
      timestamp?: string;
      runId?: string | null;
      sequence?: number | null;
    };

export const initialRunViewState: RunViewState = {
  prompt: "",
  attachments: [],
  agentText: "",
  generatedImages: [],
  diff: "",
  pendingApproval: null,
  pendingApprovals: [],
  usage: null,
  rootThreadId: null,
  teamAgents: [],
  teamHandoffs: [],
  runState: "idle",
  activities: [],
  error: null,
  appliedSequences: {},
};

export function runViewReducer(
  state: RunViewState,
  action: RunViewAction,
): RunViewState {
  if (action.type === "reset") {
    return initialRunViewState;
  }
  if (action.type === "replace") {
    return action.state;
  }
  if (action.type === "start") {
    return {
      ...initialRunViewState,
      prompt: action.prompt,
      attachments: action.attachments ?? [],
      rootThreadId: action.rootThreadId ?? null,
      runState: "running",
    };
  }
  if (action.type === "load") {
    const loaded = applyEvents(
      {
        ...initialRunViewState,
        prompt: action.prompt,
        attachments: action.attachments ?? [],
        rootThreadId: action.rootThreadId ?? null,
        runState: action.state,
      },
      action.events,
      new Date().toISOString(),
    );
    const reconciled = isTerminalRunState(action.state)
      ? {
          ...loaded,
          runState: action.state,
          pendingApproval: null,
          pendingApprovals: [],
        }
      : loaded;
    return reconciled.usage && action.toolCalls !== undefined
      ? {
          ...reconciled,
          usage: { ...reconciled.usage, toolCalls: action.toolCalls },
        }
      : reconciled;
  }
  const { runId, sequence } = action;
  const sequenced = typeof sequence === "number" && Boolean(runId);
  // A persisted event the view already includes (from a snapshot or an
  // earlier delivery) is never applied again.
  if (sequenced && sequence <= appliedSequenceOf(state, runId!)) {
    return state;
  }
  const next = applyEvents(
    state,
    action.events,
    action.timestamp ?? new Date().toISOString(),
  );
  return sequenced ? withAppliedSequence(next, runId!, sequence!) : next;
}

/** The highest sequence of `runId` this view includes; 0 when none. */
export function appliedSequenceOf(view: RunViewState, runId: string): number {
  return view.appliedSequences[runId] ?? 0;
}

/** Records that `view` includes the persisted events of `runId` up to `sequence`. */
export function withAppliedSequence(
  view: RunViewState,
  runId: string,
  sequence: number,
): RunViewState {
  return sequence > appliedSequenceOf(view, runId)
    ? {
        ...view,
        appliedSequences: { ...view.appliedSequences, [runId]: sequence },
      }
    : view;
}

function applyEvents(
  source: RunViewState,
  events: NormalizedAgentEvent[],
  timestamp: string,
): RunViewState {
  let state = source;
  for (const event of events) {
    switch (event.type) {
      case "message.delta":
        if (
          !event.threadId ||
          !state.rootThreadId ||
          event.threadId === state.rootThreadId
        ) {
          state = { ...state, agentText: state.agentText + event.text };
        }
        break;
      case "message.completed":
        if (
          !event.threadId ||
          !state.rootThreadId ||
          event.threadId === state.rootThreadId
        ) {
          // The completed text replaces the streamed text, even when empty,
          // so the deltas of the next message do not append to stale text.
          state = { ...state, agentText: event.text };
        } else {
          state = updateAgentMessage(state, event.threadId, event.text);
        }
        break;
      case "image.completed":
        state = {
          ...state,
          generatedImages: upsertGeneratedImage(
            state.generatedImages,
            event.image,
          ),
        };
        break;
      case "command.output":
        // Raw command output is not shown anywhere; keeping every delta grew
        // without bound for long-running commands.
        break;
      case "file.diff":
        state = { ...state, diff: event.diff };
        break;
      case "approval.required":
        if (!isTerminalRunState(state.runState)) {
          state = addApproval(state, event.approval);
        }
        break;
      case "approval.resolved":
        state = removeApproval(state, event.requestId);
        break;
      case "approval.auto_refused":
        state = noteAutoApprovalRefusal(state, event.requestId, event.reason);
        break;
      case "usage.updated":
        state = { ...state, usage: event.usage };
        break;
      case "routing.updated":
      case "efficiency.updated":
        break;
      case "run.started":
        if (
          !event.threadId ||
          !state.rootThreadId ||
          event.threadId === state.rootThreadId
        ) {
          state = { ...state, runState: "running", error: null };
        }
        break;
      case "run.completed":
        if (
          !event.threadId ||
          !state.rootThreadId ||
          event.threadId === state.rootThreadId
        ) {
          state = {
            ...state,
            runState: event.state,
            pendingApproval: null,
            pendingApprovals: [],
          };
        }
        break;
      case "run.failed":
        if (
          !event.threadId ||
          !state.rootThreadId ||
          event.threadId === state.rootThreadId
        ) {
          state = {
            ...state,
            runState: "failed",
            error: event.message,
            pendingApproval: null,
            pendingApprovals: [],
          };
        }
        break;
      case "system.warning":
      case "image.started":
      case "compression.started":
      case "compression.completed":
      case "compression.failed":
      case "command.started":
      case "command.completed":
        break;
      case "agent.updated":
        state = upsertAgent(state, event);
        break;
      case "agent.handoff":
        state = {
          ...state,
          teamHandoffs: [
            ...state.teamHandoffs,
            {
              id: `${timestamp}-${state.teamHandoffs.length}`,
              runId: "",
              fromAgentId: event.fromAgentId,
              toAgentId: event.toAgentId,
              purpose: event.purpose,
              summary: event.summary,
              evidenceReferences: [],
              openQuestions: [],
              createdAt: timestamp,
            },
          ].slice(-100),
        };
    }

    if (isActivity(event)) {
      const activities = [
        ...state.activities,
        {
          id: `${timestamp}-${state.activities.length}-${event.type}`,
          event,
          timestamp,
        },
      ].slice(-200);
      state = { ...state, activities };
    }
  }
  return state;
}

export function isTerminalRunState(state: RunState): boolean {
  return state === "completed" || state === "failed" || state === "cancelled";
}

function addApproval(
  state: RunViewState,
  approval: PendingApproval,
): RunViewState {
  const pendingApprovals = state.pendingApprovals.some((candidate) =>
    sameApprovalRequestId(candidate.requestId, approval.requestId),
  )
    ? state.pendingApprovals
    : [...state.pendingApprovals, approval];
  return {
    ...state,
    pendingApprovals,
    pendingApproval: pendingApprovals[0] ?? null,
  };
}

function removeApproval(
  state: RunViewState,
  requestId: string | number,
): RunViewState {
  const pendingApprovals = state.pendingApprovals.filter(
    (candidate) => !sameApprovalRequestId(candidate.requestId, requestId),
  );
  return {
    ...state,
    pendingApprovals,
    pendingApproval: pendingApprovals[0] ?? null,
  };
}

function noteAutoApprovalRefusal(
  state: RunViewState,
  requestId: string | number,
  reason: string | undefined,
): RunViewState {
  if (!reason) return state;
  const pendingApprovals = state.pendingApprovals.map((candidate) =>
    sameApprovalRequestId(candidate.requestId, requestId)
      ? { ...candidate, autoApprovalRefusal: reason }
      : candidate,
  );
  return {
    ...state,
    pendingApprovals,
    pendingApproval: pendingApprovals[0] ?? null,
  };
}

function sameApprovalRequestId(
  left: string | number,
  right: string | number,
): boolean {
  return typeof left === typeof right && left === right;
}

function upsertAgent(
  state: RunViewState,
  event: Extract<NormalizedAgentEvent, { type: "agent.updated" }>,
): RunViewState {
  const now = new Date().toISOString();
  const existing = state.teamAgents.find((agent) => agent.id === event.agentId);
  const next: AgentNode = {
    id: event.agentId,
    threadId: event.agentId,
    parentThreadId: event.parentAgentId ?? null,
    name: event.name ?? existing?.name ?? "Subagent",
    role: event.role ?? existing?.role ?? "specialist",
    status: event.status,
    readOnly: existing?.readOnly ?? true,
    model: event.model ?? existing?.model ?? null,
    reasoningEffort: event.reasoningEffort ?? existing?.reasoningEffort ?? null,
    prompt: event.prompt ?? existing?.prompt ?? null,
    startedAt: existing?.startedAt ?? (event.status === "running" ? now : null),
    endedAt: [
      "completed",
      "interrupted",
      "errored",
      "shutdown",
      "not_found",
    ].includes(event.status)
      ? now
      : (existing?.endedAt ?? null),
    lastMessage: existing?.lastMessage ?? null,
  };
  return {
    ...state,
    teamAgents: existing
      ? state.teamAgents.map((agent) => (agent.id === next.id ? next : agent))
      : [...state.teamAgents, next],
  };
}

function updateAgentMessage(
  state: RunViewState,
  agentId: string,
  message: string,
): RunViewState {
  if (!state.teamAgents.some((agent) => agent.id === agentId)) return state;
  return {
    ...state,
    teamAgents: state.teamAgents.map((agent) =>
      agent.id === agentId ? { ...agent, lastMessage: message } : agent,
    ),
  };
}

function upsertGeneratedImage(
  images: GeneratedImage[],
  image: GeneratedImage,
): GeneratedImage[] {
  const existing = images.findIndex((candidate) => candidate.id === image.id);
  const next =
    existing === -1
      ? [...images, image]
      : images.map((candidate, index) =>
          index === existing ? image : candidate,
        );
  return next.slice(-8);
}

function isActivity(event: NormalizedAgentEvent): boolean {
  return ![
    "message.delta",
    "message.completed",
    "command.output",
    "file.diff",
    "usage.updated",
    "routing.updated",
    "efficiency.updated",
  ].includes(event.type);
}

/**
 * Orders live batches by persisted sequence. A batch that is not persisted
 * keeps its place after the persisted batch it arrived behind. The backend
 * emits a run's persisted events in sequence order, so this normally keeps
 * arrival order.
 */
export function orderLiveBatches(batches: LiveEventBatch[]): LiveEventBatch[] {
  let position = 0;
  return batches
    .map((batch, index) => {
      if (batch.sequence !== null) position = batch.sequence;
      return {
        batch,
        index,
        position: batch.sequence ?? position,
        unpersisted: batch.sequence === null ? 1 : 0,
      };
    })
    .sort(
      (left, right) =>
        left.position - right.position ||
        left.unpersisted - right.unpersisted ||
        left.index - right.index,
    )
    .map(({ batch }) => batch);
}

/**
 * Applies the live batches of `runId` that arrived while a history snapshot
 * was read onto `base`, in sequence order. A persisted batch is applied only
 * when its sequence is above what `base` includes, so each persisted event is
 * applied once whether it arrived before or after the read. An unpersisted
 * batch is never in a snapshot; it is applied unless `base` is the complete
 * view the live subscriber already applied it to.
 */
export function applyLiveBatches(
  base: RunViewState,
  runId: string,
  batches: LiveEventBatch[],
  baseIsCompleteView: boolean,
): RunViewState {
  let state = base;
  for (const batch of orderLiveBatches(batches)) {
    if (batch.runId !== runId) continue;
    if (baseIsCompleteView && batch.appliedToRunId === runId) continue;
    state = runViewReducer(state, {
      type: "events",
      events: batch.events,
      runId: batch.runId,
      sequence: batch.sequence,
    });
  }
  return state;
}
