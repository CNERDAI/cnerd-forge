import { describe, expect, it } from "vitest";
import { normalizeOpenAICompatibleEnvelope } from "./normalize";

describe("normalizeOpenAICompatibleEnvelope", () => {
  it("does not classify the primary session as a team specialist", () => {
    expect(
      normalizeOpenAICompatibleEnvelope({
        type: "openai_compatible_init",
        session_id: "local-1",
        model: "deepseek-v4-flash-0731-spark",
      }),
    ).toEqual([]);
    expect(
      normalizeOpenAICompatibleEnvelope({
        type: "openai_compatible_chunk",
        message_id: "chatcmpl-1",
        delta: "Hello",
      }),
    ).toEqual([{ type: "message.delta", itemId: "chatcmpl-1", text: "Hello" }]);
  });

  it("normalizes usage and lifecycle events", () => {
    expect(
      normalizeOpenAICompatibleEnvelope({
        type: "openai_compatible_usage",
        usage: {
          prompt_tokens: 10,
          completion_tokens: 3,
          total_tokens: 13,
        },
      }),
    ).toEqual([
      {
        type: "usage.updated",
        usage: {
          inputTokens: 10,
          outputTokens: 3,
          cachedTokens: 0,
          cacheWriteTokens: 0,
          reasoningOutputTokens: 0,
          totalTokens: 13,
          contextWindow: null,
        },
      },
    ]);
    expect(
      normalizeOpenAICompatibleEnvelope({ type: "cnerd_run_completed" }),
    ).toEqual([{ type: "run.completed", state: "completed" }]);
  });

  it("normalizes the recorded full reply to a completed message", () => {
    expect(
      normalizeOpenAICompatibleEnvelope({
        type: "openai_compatible_message",
        message_id: "chatcmpl-1",
        model: "local",
        text: "Line one.\n\nLine two.",
      }),
    ).toEqual([
      {
        type: "message.completed",
        itemId: "chatcmpl-1",
        text: "Line one.\n\nLine two.",
      },
    ]);
  });
});
