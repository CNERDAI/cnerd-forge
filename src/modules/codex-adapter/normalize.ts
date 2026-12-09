import type {
  EfficiencyReceipts,
  NormalizedAgentEvent,
  PendingApproval,
  RoutingDecision,
  TeamAgentStatus,
  TokenUsage,
} from "../core/types";
import {
  asRecord,
  isCodexRequestId,
  number,
  text,
  type CodexEnvelope,
} from "./protocol";

export function normalizeCodexEnvelope(input: unknown): NormalizedAgentEvent[] {
  const events = normalizeCodexEnvelopeInternal(input);
  const envelope = asRecord(input);
  const params = asRecord(envelope?.params);
  const thread = asRecord(params?.thread);
  const threadId = text(params?.threadId) ?? text(thread?.id);
  const agentName = text(params?.agentPath)?.split(/[\\/]/).pop();
  return events.map((event) => ({
    ...event,
    ...(threadId ? { threadId } : {}),
    ...(agentName ? { agentName } : {}),
  }));
}

function normalizeCodexEnvelopeInternal(
  input: unknown,
): NormalizedAgentEvent[] {
  const envelope = asRecord(input) as CodexEnvelope | null;
  if (!envelope) {
    return [malformedWarning()];
  }
  const method = text(envelope.method);
  if (!method) {
    const responseError = asRecord(envelope.error);
    const message = text(responseError?.message);
    return message ? [{ type: "run.failed", message }] : [];
  }
  const params = asRecord(envelope.params);

  switch (method) {
    case "item/agentMessage/delta":
      // An empty delta is valid and carries nothing: drop it silently.
      if (!params || typeof params.delta !== "string") {
        return [malformedWarning(method)];
      }
      return params.delta
        ? [
            {
              type: "message.delta",
              itemId: text(params.itemId) ?? "agent-message",
              text: params.delta,
            },
          ]
        : [];

    case "item/started":
      return normalizeItem(params, false);

    case "item/completed":
      return normalizeItem(params, true);

    case "thread/started":
      return normalizeThreadLifecycle(params, "running");

    case "thread/status/changed":
      return normalizeThreadLifecycle(
        params,
        normalizeAgentStatus(text(params?.status)),
      );

    case "item/commandExecution/outputDelta":
      if (!params || typeof params.delta !== "string") {
        return [malformedWarning(method)];
      }
      return params.delta
        ? [
            {
              type: "command.output",
              itemId: text(params.itemId) ?? "command",
              output: params.delta,
            },
          ]
        : [];

    case "turn/diff/updated":
      return params && typeof params.diff === "string"
        ? [{ type: "file.diff", diff: params.diff }]
        : [malformedWarning(method)];

    case "item/commandExecution/requestApproval":
      return approvalEvent(envelope, params, "command");

    case "item/fileChange/requestApproval":
      return approvalEvent(envelope, params, "file_change");

    case "approval/resolved": {
      if (!params || !isCodexRequestId(params.requestId)) {
        return [malformedWarning(method)];
      }
      const decision = params.decision === "accept" ? "accept" : "decline";
      const automatic = isAutomaticResolution(params.resolutionSource);
      const reason = text(params.resolutionReason);
      return [
        {
          type: "approval.resolved",
          requestId: params.requestId,
          decision,
          ...(automatic ? { automatic } : {}),
          ...(automatic && reason ? { reason } : {}),
        },
      ];
    }

    case "approval/autoSafeRefused": {
      if (!params || !isCodexRequestId(params.requestId)) {
        return [malformedWarning(method)];
      }
      const reason = text(params.reason);
      return [
        {
          type: "approval.auto_refused",
          requestId: params.requestId,
          ...(reason ? { reason } : {}),
        },
      ];
    }

    case "compression/started":
      return params && text(params.itemId)
        ? [
            {
              type: "compression.started",
              itemId: text(params.itemId) ?? "context-compaction",
            },
          ]
        : [malformedWarning(method)];

    case "compression/completed":
      return params && text(params.itemId)
        ? [
            {
              type: "compression.completed",
              itemId: text(params.itemId) ?? "context-compaction",
            },
          ]
        : [malformedWarning(method)];

    case "compression/failed":
      return params && text(params.compressionId) && text(params.message)
        ? [
            {
              type: "compression.failed",
              compressionId: text(params.compressionId) ?? "compression",
              message: text(params.message) ?? "Context compaction failed.",
            },
          ]
        : [malformedWarning(method)];

    case "thread/tokenUsage/updated":
      return normalizeUsage(params);

    case "routing.updated": {
      const decision = asRecord(params?.decision);
      const runId = text(params?.runId);
      return runId && decision
        ? [
            {
              type: "routing.updated",
              runId,
              decision: decision as unknown as RoutingDecision,
            },
          ]
        : [malformedWarning(method)];
    }

    case "efficiency.updated": {
      const receipts = asRecord(params?.receipts);
      const runId = text(params?.runId);
      return runId && receipts
        ? [
            {
              type: "efficiency.updated",
              runId,
              receipts: receipts as unknown as EfficiencyReceipts,
            },
          ]
        : [malformedWarning(method)];
    }

    case "turn/started": {
      const turn = asRecord(params?.turn);
      return [{ type: "run.started", turnId: text(turn?.id) }];
    }

    case "turn/completed": {
      const turn = asRecord(params?.turn);
      const status = text(turn?.status);
      if (status === "completed") {
        return [{ type: "run.completed", state: "completed" }];
      }
      if (status === "interrupted") {
        return [{ type: "run.completed", state: "cancelled" }];
      }
      const error = asRecord(turn?.error);
      return [
        {
          type: "run.failed",
          message: text(error?.message) ?? "The Codex run failed.",
        },
      ];
    }

    case "error": {
      const error = asRecord(params?.error);
      const message = text(error?.message) ?? "Codex reported a runtime error.";
      if (params?.willRetry === true) {
        return [normalizeWarning(message)];
      }
      return [
        {
          type: "run.failed",
          message,
        },
      ];
    }

    case "runtime/terminated":
    case "runtime/malformedEvent":
    case "runtime/warning":
    case "warning":
    case "configWarning":
      return [
        normalizeWarning(
          text(params?.message) ??
            text(params?.summary) ??
            "Codex reported a runtime warning.",
        ),
      ];

    case "runtime/stderr": {
      const message = text(params?.message);
      if (!message || message.includes("could not create PATH aliases")) {
        return [];
      }
      return [normalizeWarning(message)];
    }

    default:
      return [];
  }
}

const ANSI_CONTROL_SEQUENCE = new RegExp(
  `${String.fromCharCode(27)}\\[[0-?]*[ -/]*[@-~]`,
  "g",
);

function normalizeWarning(message: string): NormalizedAgentEvent {
  const cleanMessage = message
    .replace(ANSI_CONTROL_SEQUENCE, "")
    .split(String.fromCharCode(27))
    .join("")
    .trim();

  if (
    cleanMessage.includes("apply_patch verification failed") &&
    cleanMessage.includes("multiple operations target")
  ) {
    const target = cleanMessage
      .match(/multiple operations target (.+)$/)?.[1]
      ?.trim();
    return {
      type: "system.warning",
      code: "edit.patch_duplicate_target",
      message: target
        ? `Codex rejected an edit because one patch targeted ${target} more than once. No changes from that patch were applied; the agent can retry with one operation per file.`
        : "Codex rejected an edit because one patch targeted the same file more than once. No changes from that patch were applied; the agent can retry with one operation per file.",
    };
  }

  if (
    cleanMessage.includes(
      "Skill descriptions were shortened to fit the skills context budget",
    )
  ) {
    return {
      type: "system.warning",
      code: "context.skills_truncated",
      message:
        "Skill descriptions were shortened to fit the context budget. Every skill remains available; disable unused skills or plugins if you want their full descriptions included.",
    };
  }

  return {
    type: "system.warning",
    message: cleanMessage || "Codex reported a runtime warning.",
  };
}

function normalizeItem(
  params: Record<string, unknown> | null,
  completed: boolean,
): NormalizedAgentEvent[] {
  const item = asRecord(params?.item);
  const itemType = text(item?.type);
  const itemId = text(item?.id) ?? itemType ?? "item";

  if (itemType === "contextCompaction") {
    return [
      completed
        ? { type: "compression.completed", itemId }
        : { type: "compression.started", itemId },
    ];
  }

  if (itemType === "webSearch") {
    const action = asRecord(item?.action);
    const actionType = text(action?.type);
    const researchAction =
      actionType === "open_page" || actionType === "openPage"
        ? "open"
        : actionType === "find_in_page" || actionType === "findInPage"
          ? "find"
          : "search";
    const query =
      text(action?.query) ??
      (Array.isArray(action?.queries)
        ? action.queries
            .filter((value): value is string => typeof value === "string")
            .join("; ")
        : undefined) ??
      text(item?.query);
    const url = safeWebUrl(text(action?.url));
    if (!completed) {
      return [
        {
          type: "research.started",
          itemId,
          action: researchAction,
          ...(query ? { query } : {}),
          ...(url ? { url } : {}),
        },
      ];
    }
    return [
      {
        type: "research.completed",
        itemId,
        action: researchAction,
        ...(query ? { query } : {}),
        ...(url ? { url } : {}),
        sources: researchSources(item?.results, url),
        status: "completed",
      },
    ];
  }

  if (itemType === "collabAgentToolCall") {
    const senderThreadId = text(item?.senderThreadId);
    const receiverThreadIds = Array.isArray(item?.receiverThreadIds)
      ? item.receiverThreadIds.filter(
          (value): value is string => typeof value === "string",
        )
      : [];
    const prompt = text(item?.prompt);
    const model = text(item?.model) ?? null;
    const reasoningEffort = text(item?.reasoningEffort) ?? null;
    const status = normalizeAgentStatus(text(item?.status));
    const agentStates = asRecord(item?.agentsStates);
    const events: NormalizedAgentEvent[] = [];
    for (const receiverThreadId of receiverThreadIds) {
      const state = asRecord(agentStates?.[receiverThreadId]);
      events.push({
        type: "agent.updated",
        agentId: receiverThreadId,
        parentAgentId: senderThreadId,
        status: normalizeAgentStatus(text(state?.status) ?? status),
        model,
        reasoningEffort,
        prompt,
      });
      if (prompt) {
        events.push({
          type: "agent.handoff",
          fromAgentId: senderThreadId ?? "root",
          toAgentId: receiverThreadId,
          purpose: "assignment",
          summary: prompt,
        });
      }
    }
    if (events.length === 0 && senderThreadId) {
      events.push({
        type: "agent.updated",
        agentId: senderThreadId,
        status,
        model,
        reasoningEffort,
        prompt,
      });
    }
    return events;
  }

  if (itemType === "subAgentActivity") {
    const agentId = text(item?.agentThreadId);
    if (!agentId) return [];
    const activityKind = text(item?.kind);
    const status: TeamAgentStatus =
      activityKind === "started"
        ? "running"
        : activityKind === "interrupted"
          ? "interrupted"
          : "waiting";
    return [
      {
        type: "agent.updated",
        agentId,
        parentAgentId: text(params?.threadId),
        name: text(item?.agentPath)?.split(/[\\/]/).pop(),
        role: "specialist",
        status,
      },
    ];
  }

  if (itemType === "agentMessage" && completed) {
    // An empty completion carries no reply; emitting it would clear the
    // streamed text, because a completed message replaces it.
    const completedText = text(item?.text);
    return completedText
      ? [{ type: "message.completed", itemId, text: completedText }]
      : [];
  }
  if (itemType === "imageGeneration") {
    if (!completed) {
      return [{ type: "image.started", itemId }];
    }
    const result = text(item?.result);
    if (!result) {
      return [
        {
          type: "system.warning",
          message: "Codex finished generating an image without display data.",
        },
      ];
    }
    return [
      {
        type: "image.completed",
        image: {
          id: itemId,
          dataUrl: toImageDataUrl(result),
          savedPath: text(item?.savedPath) ?? null,
          revisedPrompt: text(item?.revisedPrompt) ?? null,
          transparentBackground: item?.transparentBackground === true,
        },
      },
    ];
  }
  if (itemType === "commandExecution") {
    const command = text(item?.command) ?? "Command unavailable";
    if (!completed) {
      return [
        {
          type: "command.started",
          itemId,
          command,
          cwd: text(item?.cwd),
        },
      ];
    }
    return [
      {
        type: "command.completed",
        itemId,
        command,
        status: text(item?.status) ?? "completed",
        output: text(item?.aggregatedOutput),
        exitCode: number(item?.exitCode),
      },
    ];
  }
  if (itemType === "fileChange") {
    const changes = Array.isArray(item?.changes) ? item.changes : [];
    const diff = changes
      .map((change) => text(asRecord(change)?.diff) ?? "")
      .filter(Boolean)
      .join("\n");
    return diff ? [{ type: "file.diff", diff }] : [];
  }
  return [];
}

function researchSources(value: unknown, actionUrl?: string) {
  const sources: Array<{ title?: string; url: string }> = [];
  const seen = new Set<string>();
  const add = (urlValue: unknown, titleValue?: unknown) => {
    const url = safeWebUrl(text(urlValue));
    if (!url) return;
    const title = text(titleValue)?.trim();
    if (seen.has(url)) {
      if (title) {
        const existing = sources.find((source) => source.url === url);
        if (existing && !existing.title) existing.title = title;
      }
      return;
    }
    seen.add(url);
    sources.push({ ...(title ? { title } : {}), url });
  };
  if (actionUrl) add(actionUrl);
  const visit = (candidate: unknown) => {
    if (sources.length >= 8) return;
    if (Array.isArray(candidate)) {
      candidate.forEach(visit);
      return;
    }
    const entry = asRecord(candidate);
    if (!entry) return;
    add(entry.url, entry.title);
    Object.values(entry).forEach(visit);
  };
  visit(value);
  return sources;
}

function safeWebUrl(value: string | undefined): string | undefined {
  if (!value) return undefined;
  try {
    const url = new URL(value);
    return url.protocol === "http:" || url.protocol === "https:"
      ? url.toString()
      : undefined;
  } catch {
    return undefined;
  }
}

function normalizeThreadLifecycle(
  params: Record<string, unknown> | null,
  status: TeamAgentStatus,
): NormalizedAgentEvent[] {
  const thread = asRecord(params?.thread);
  const agentId = text(params?.threadId) ?? text(thread?.id);
  const parentAgentId =
    text(params?.parentThreadId) ?? text(thread?.parentThreadId);
  if (!agentId || !parentAgentId) return [];
  return [
    {
      type: "agent.updated",
      agentId,
      parentAgentId,
      name: text(params?.agentName) ?? text(thread?.agentNickname),
      role: text(params?.agentRole) ?? text(thread?.agentRole),
      status,
    },
  ];
}

function normalizeAgentStatus(value: string | undefined): TeamAgentStatus {
  switch (value) {
    case "running":
    case "completed":
    case "interrupted":
    case "errored":
    case "shutdown":
    case "notFound":
    case "not_found":
      return value === "notFound" ? "not_found" : value;
    case "waiting":
      return "waiting";
    case "pendingInit":
    case "pending":
    default:
      return "queued";
  }
}

function toImageDataUrl(result: string): string {
  if (result.startsWith("data:image/")) return result;
  const mimeType = result.startsWith("/9j/")
    ? "image/jpeg"
    : result.startsWith("UklGR")
      ? "image/webp"
      : result.startsWith("R0lGOD")
        ? "image/gif"
        : "image/png";
  return `data:${mimeType};base64,${result}`;
}

/** Forge's automatic approval policy decided, not a person. */
function isAutomaticResolution(source: unknown): boolean {
  return (
    source === "auto_safe" || source === "autoSafe" || source === "automatic"
  );
}

function approvalEvent(
  envelope: CodexEnvelope,
  params: Record<string, unknown> | null,
  actionType: PendingApproval["actionType"],
): NormalizedAgentEvent[] {
  if (!isCodexRequestId(envelope.id) || !params) {
    return [malformedWarning("approval request")];
  }
  const network = asRecord(params.networkApprovalContext);
  const command = text(params.command);
  const reason = text(params.reason);
  const host = text(network?.host);
  const summary =
    reason ??
    (host ? `Allow managed network access to ${host}` : undefined) ??
    command ??
    text(params.grantRoot) ??
    "Review the proposed action before Codex continues.";
  return [
    {
      type: "approval.required",
      approval: {
        requestId: envelope.id,
        actionType,
        title:
          actionType === "command"
            ? "Command approval"
            : "File change approval",
        summary,
        command,
        cwd: text(params.cwd) ?? text(params.grantRoot),
        ...(text(params.threadId) ? { threadId: text(params.threadId) } : {}),
        ...(text(params.agentPath)
          ? { agentName: text(params.agentPath)?.split(/[\\/]/).pop() }
          : {}),
      },
    },
  ];
}

function normalizeUsage(
  params: Record<string, unknown> | null,
): NormalizedAgentEvent[] {
  const tokenUsage = asRecord(params?.tokenUsage);
  const last = asRecord(tokenUsage?.last);
  if (!last) {
    return [malformedWarning("thread/tokenUsage/updated")];
  }
  const usage: TokenUsage = {
    inputTokens: number(last.inputTokens) ?? 0,
    outputTokens: number(last.outputTokens) ?? 0,
    cachedTokens: number(last.cachedInputTokens) ?? 0,
    cacheWriteTokens: number(last.cacheWriteInputTokens) ?? 0,
    reasoningOutputTokens: number(last.reasoningOutputTokens) ?? 0,
    totalTokens: number(last.totalTokens) ?? 0,
    contextWindow: number(tokenUsage?.modelContextWindow) ?? null,
  };
  return [{ type: "usage.updated", usage }];
}

function malformedWarning(method?: string): NormalizedAgentEvent {
  return {
    type: "system.warning",
    message: method
      ? `Ignored a malformed Codex event (${method}).`
      : "Ignored malformed Codex event data.",
  };
}
