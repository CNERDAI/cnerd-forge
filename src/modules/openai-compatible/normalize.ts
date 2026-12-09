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

export function normalizeOpenAICompatibleEnvelope(
  input: unknown,
): NormalizedAgentEvent[] {
  const envelope = record(input);
  if (!envelope) {
    return [
      {
        type: "system.warning",
        message: "The OpenAI-compatible endpoint emitted malformed data.",
      },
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
        message: text(envelope.message) ?? "The OpenAI-compatible run failed.",
      },
    ];
  }
  if (type === "openai_compatible_init") {
    // The compatible endpoint is the primary session, not a team specialist.
    // Session identity is shown from the locked execution target in the UI.
    return [];
  }
  if (type === "openai_compatible_chunk") {
    const delta = text(envelope.delta);
    if (!delta) return [];
    return [
      {
        type: "message.delta",
        itemId: text(envelope.message_id) ?? "openai-compatible-message",
        text: delta,
      },
    ];
  }
  if (type === "openai_compatible_message") {
    // The full reply, recorded once the stream finished; it replaces the
    // streamed deltas as Codex and Claude completed messages do.
    return [
      {
        type: "message.completed",
        itemId: text(envelope.message_id) ?? "openai-compatible-message",
        text: text(envelope.text) ?? "",
      },
    ];
  }
  if (type === "openai_compatible_usage") {
    const usage = record(envelope.usage);
    const tokenUsage: TokenUsage = {
      inputTokens: number(usage?.prompt_tokens),
      outputTokens: number(usage?.completion_tokens),
      cachedTokens: 0,
      cacheWriteTokens: 0,
      reasoningOutputTokens: 0,
      totalTokens:
        number(usage?.total_tokens) ||
        number(usage?.prompt_tokens) + number(usage?.completion_tokens),
      contextWindow: null,
    };
    return [{ type: "usage.updated", usage: tokenUsage }];
  }
  return [];
}
