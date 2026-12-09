import type { NormalizedAgentEvent, TokenUsage } from "../core/types";

type RecordValue = Record<string, unknown>;

function record(value: unknown): RecordValue | null {
  return value && typeof value === "object" ? (value as RecordValue) : null;
}

function text(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function number(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

export function normalizeClaudeEnvelope(
  input: unknown,
): NormalizedAgentEvent[] {
  const envelope = record(input);
  if (!envelope) {
    return [
      { type: "system.warning", message: "Claude emitted malformed data." },
    ];
  }
  const type = text(envelope.type);
  if (type === "cnerd_run_started") return [{ type: "run.started" }];
  if (type === "cnerd_run_completed") {
    return [{ type: "run.completed", state: "completed" }];
  }
  if (type === "cnerd_run_cancelled") {
    return [{ type: "run.completed", state: "cancelled" }];
  }
  if (type === "cnerd_run_failed") {
    return [
      {
        type: "run.failed",
        message: text(envelope.message) ?? "Claude run failed.",
      },
    ];
  }
  if (type === "assistant") {
    const message = record(envelope.message);
    const content = Array.isArray(message?.content) ? message.content : [];
    const blocks = content
      .map(record)
      .filter((item): item is RecordValue => item !== null);
    const events: NormalizedAgentEvent[] = [];
    const result = blocks
      .filter((item) => item.type === "text")
      .map((item) => text(item.text) ?? "")
      .join("");
    if (result) {
      events.push({
        type: "message.completed",
        itemId: text(message?.id) ?? "claude-message",
        text: result,
      });
    }
    for (const [index, item] of blocks.entries()) {
      const researchEvent = normalizeResearchBlock(
        item,
        text(message?.id) ?? "claude-research",
        index,
      );
      if (researchEvent) {
        events.push(researchEvent);
        continue;
      }
      if (item.type !== "tool_use") continue;
      const toolName = text(item.name) ?? "Tool";
      events.push({
        type: "tool.started",
        itemId:
          text(item.id) ?? `${text(message?.id) ?? "claude-tool"}-${index}`,
        toolName,
        summary: toolSummary(toolName, record(item.input)),
      });
    }
    return events;
  }
  if (type === "user") {
    const message = record(envelope.message);
    const content = Array.isArray(message?.content) ? message.content : [];
    return content
      .map(record)
      .filter((item): item is RecordValue => item?.type === "tool_result")
      .map((item, index): NormalizedAgentEvent => {
        const failed = item.is_error === true;
        return {
          type: "tool.completed",
          itemId:
            text(item.tool_use_id) ??
            `${text(message?.id) ?? "claude-tool-result"}-${index}`,
          status: failed ? "failed" : "completed",
          summary: failed
            ? "Claude's tool request was blocked or failed."
            : "Claude's tool request completed.",
        };
      });
  }
  if (type === "result") {
    const usage = record(envelope.usage);
    const tokenUsage: TokenUsage = {
      inputTokens: number(usage?.input_tokens),
      outputTokens: number(usage?.output_tokens),
      cachedTokens: number(usage?.cache_read_input_tokens),
      cacheWriteTokens: number(usage?.cache_creation_input_tokens),
      reasoningOutputTokens: 0,
      totalTokens:
        number(usage?.input_tokens) +
        number(usage?.cache_read_input_tokens) +
        number(usage?.cache_creation_input_tokens) +
        number(usage?.output_tokens),
      contextWindow: null,
    };
    const events: NormalizedAgentEvent[] = [
      { type: "usage.updated", usage: tokenUsage },
      {
        type: "agent.updated",
        agentId: text(envelope.session_id) ?? "claude-session",
        name: "Claude",
        status: envelope.is_error === true ? "errored" : "completed",
      },
    ];
    if (envelope.is_error === true) {
      events.push({
        type: "run.failed",
        message: text(envelope.result) ?? "Claude run failed.",
      });
    }
    return events;
  }
  if (type === "system" && envelope.subtype === "init") {
    return [
      {
        type: "agent.updated",
        agentId: text(envelope.session_id) ?? "claude-session",
        name: "Claude",
        status: "running",
        model: text(envelope.model),
      },
    ];
  }
  return [];
}

function normalizeResearchBlock(
  item: RecordValue,
  messageId: string,
  index: number,
): NormalizedAgentEvent | null {
  const blockType = text(item.type);
  const toolName = text(item.name)?.toLowerCase().replace(/_/g, "");
  const itemId =
    text(item.id) ?? text(item.tool_use_id) ?? `${messageId}-${index}`;
  if (
    (blockType === "tool_use" || blockType === "server_tool_use") &&
    (toolName === "websearch" || toolName === "webfetch")
  ) {
    const input = record(item.input);
    const query = text(input?.query)?.trim();
    const url = safeWebUrl(text(input?.url));
    return {
      type: "research.started",
      itemId,
      action: toolName === "webfetch" ? "open" : "search",
      ...(query ? { query } : {}),
      ...(url ? { url } : {}),
    };
  }
  if (
    blockType !== "web_search_tool_result" &&
    blockType !== "web_fetch_tool_result"
  ) {
    return null;
  }
  const sources = researchSources(item.content);
  const failed = researchResultFailed(item.content);
  return {
    type: "research.completed",
    itemId,
    action: blockType === "web_fetch_tool_result" ? "open" : "search",
    sources,
    status: failed ? "failed" : "completed",
  };
}

function researchSources(value: unknown) {
  const sources: Array<{ title?: string; url: string }> = [];
  const seen = new Set<string>();
  const visit = (candidate: unknown) => {
    if (sources.length >= 8) return;
    if (Array.isArray(candidate)) {
      candidate.forEach(visit);
      return;
    }
    const entry = record(candidate);
    if (!entry) return;
    const url = safeWebUrl(text(entry.url));
    if (url && !seen.has(url)) {
      seen.add(url);
      const title = text(entry.title)?.trim();
      sources.push({ ...(title ? { title } : {}), url });
    }
    Object.values(entry).forEach(visit);
  };
  visit(value);
  return sources;
}

function researchResultFailed(value: unknown): boolean {
  const visit = (candidate: unknown): boolean => {
    if (Array.isArray(candidate)) return candidate.some(visit);
    const entry = record(candidate);
    if (!entry) return false;
    const type = text(entry.type) ?? "";
    return (
      type.endsWith("_error") ||
      entry.is_error === true ||
      Object.values(entry).some(visit)
    );
  };
  return visit(value);
}

function safeWebUrl(value: string | null): string | undefined {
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

function toolSummary(toolName: string, input: RecordValue | null): string {
  const path =
    text(input?.file_path) ?? text(input?.path) ?? text(input?.directory);
  const pattern = text(input?.pattern) ?? text(input?.query);
  if (toolName === "Read") {
    return path ? `Read ${compactPath(path)}` : "Read a project file";
  }
  if (toolName === "Glob") {
    return pattern ? `Find files matching ${pattern}` : "Find project files";
  }
  if (toolName === "Grep") {
    const scope = path ? ` in ${compactPath(path)}` : "";
    return pattern
      ? `Search for ${pattern}${scope}`
      : `Search project text${scope}`;
  }
  return path
    ? `${toolName} requested for ${compactPath(path)}`
    : `${toolName} requested`;
}

function compactPath(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.slice(-2).join("/") || path;
}
