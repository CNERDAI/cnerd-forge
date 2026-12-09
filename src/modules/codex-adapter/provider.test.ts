import { describe, expect, it } from "vitest";
import { normalizeRuntimeEventEnvelope } from "./provider";

describe("normalizeRuntimeEventEnvelope", () => {
  it("keeps provider events attached to their project and session", () => {
    const routed = normalizeRuntimeEventEnvelope({
      sessionId: "session-b",
      projectId: "project-b",
      providerId: "codex",
      payload: {
        method: "turn/started",
        params: { threadId: "thread-b", turn: { id: "turn-b" } },
      },
    });

    expect(routed).toMatchObject({
      sessionId: "session-b",
      projectId: "project-b",
      providerId: "codex",
    });
    expect(routed?.events[0]).toMatchObject({ type: "run.started" });
  });

  it("rejects untagged provider payloads", () => {
    expect(
      normalizeRuntimeEventEnvelope({
        method: "turn/started",
        params: { threadId: "thread-a" },
      }),
    ).toBeNull();
  });

  it("routes Claude payloads through the Claude normalizer", () => {
    const routed = normalizeRuntimeEventEnvelope({
      sessionId: "claude-session",
      projectId: "project-b",
      providerId: "anthropic",
      payload: {
        type: "assistant",
        message: { id: "msg-1", content: [{ type: "text", text: "Hi" }] },
      },
    });
    expect(routed?.events).toEqual([
      { type: "message.completed", itemId: "msg-1", text: "Hi" },
    ]);
  });

  it("routes OpenAI-compatible streaming payloads through the local normalizer", () => {
    const routed = normalizeRuntimeEventEnvelope({
      sessionId: "gx10-session",
      projectId: "project-b",
      providerId: "openai-compatible",
      payload: {
        type: "openai_compatible_chunk",
        message_id: "chatcmpl-gx10",
        delta: "GX10 ready",
      },
    });
    expect(routed?.events).toEqual([
      {
        type: "message.delta",
        itemId: "chatcmpl-gx10",
        text: "GX10 ready",
      },
    ]);
  });

  it("carries the run and persisted sequence, and null for unpersisted events", () => {
    const persisted = normalizeRuntimeEventEnvelope({
      sessionId: "gx10-session",
      projectId: "project-b",
      providerId: "openai-compatible",
      runId: "run-1",
      sequence: 4,
      payload: {
        type: "openai_compatible_chunk",
        message_id: "m",
        delta: "x",
      },
    });
    expect(persisted).toMatchObject({ runId: "run-1", sequence: 4 });
    const unpersisted = normalizeRuntimeEventEnvelope({
      sessionId: "gx10-session",
      projectId: "project-b",
      providerId: "openai-compatible",
      runId: "run-1",
      sequence: null,
      payload: { type: "cnerd_run_completed", run_id: "run-1" },
    });
    expect(unpersisted).toMatchObject({ runId: "run-1", sequence: null });
  });
});
