import { describe, expect, it } from "vitest";
import { normalizeCodexEnvelope } from "./normalize";

describe("normalizeCodexEnvelope", () => {
  it("normalizes streamed agent text", () => {
    expect(
      normalizeCodexEnvelope({
        method: "item/agentMessage/delta",
        params: { itemId: "item-1", delta: "Hello" },
      }),
    ).toEqual([{ type: "message.delta", itemId: "item-1", text: "Hello" }]);
  });

  it("scopes child-agent messages and collaboration items to their thread", () => {
    expect(
      normalizeCodexEnvelope({
        method: "item/agentMessage/delta",
        params: { threadId: "child-1", itemId: "item-1", delta: "Finding" },
      }),
    ).toEqual([
      {
        type: "message.delta",
        itemId: "item-1",
        text: "Finding",
        threadId: "child-1",
      },
    ]);
    expect(
      normalizeCodexEnvelope({
        method: "item/completed",
        params: {
          threadId: "root-1",
          item: {
            type: "collabAgentToolCall",
            senderThreadId: "root-1",
            receiverThreadIds: ["child-1"],
            prompt: "Inspect the auth boundary",
            model: "gpt-5.6-luna",
            reasoningEffort: "low",
            status: "running",
          },
        },
      }),
    ).toEqual([
      {
        type: "agent.updated",
        agentId: "child-1",
        parentAgentId: "root-1",
        status: "running",
        model: "gpt-5.6-luna",
        reasoningEffort: "low",
        prompt: "Inspect the auth boundary",
        threadId: "root-1",
      },
      {
        type: "agent.handoff",
        fromAgentId: "root-1",
        toAgentId: "child-1",
        purpose: "assignment",
        summary: "Inspect the auth boundary",
        threadId: "root-1",
      },
    ]);
  });

  it("normalizes subagent activity into a specialist status update", () => {
    expect(
      normalizeCodexEnvelope({
        method: "item/completed",
        params: {
          threadId: "root-1",
          item: {
            type: "subAgentActivity",
            agentThreadId: "child-1",
            agentPath: ".codex/agents/security.toml",
            kind: "started",
          },
        },
      }),
    ).toEqual([
      {
        type: "agent.updated",
        agentId: "child-1",
        parentAgentId: "root-1",
        name: "security.toml",
        role: "specialist",
        status: "running",
        threadId: "root-1",
      },
    ]);
  });

  it("does not treat a root thread lifecycle event as a specialist", () => {
    expect(
      normalizeCodexEnvelope({
        method: "thread/started",
        params: { thread: { id: "root-1" } },
      }),
    ).toEqual([]);
  });

  it("normalizes completed generated images for inline display", () => {
    expect(
      normalizeCodexEnvelope({
        method: "item/completed",
        params: {
          item: {
            id: "image-1",
            type: "imageGeneration",
            result: "iVBORw0KGgoAAA",
            savedPath: "/tmp/hello.png",
            revisedPrompt: "A friendly planet",
            transparentBackground: false,
          },
        },
      }),
    ).toEqual([
      {
        type: "image.completed",
        image: {
          id: "image-1",
          dataUrl: "data:image/png;base64,iVBORw0KGgoAAA",
          savedPath: "/tmp/hello.png",
          revisedPrompt: "A friendly planet",
          transparentBackground: false,
        },
      },
    ]);
  });

  it("reports image generation progress without exposing provider data", () => {
    expect(
      normalizeCodexEnvelope({
        method: "item/started",
        params: { item: { id: "image-1", type: "imageGeneration" } },
      }),
    ).toEqual([{ type: "image.started", itemId: "image-1" }]);
  });

  it("normalizes live web research with visible queries and safe sources", () => {
    expect(
      normalizeCodexEnvelope({
        method: "item/started",
        params: {
          item: {
            id: "web-1",
            type: "webSearch",
            query: "current Tauri release",
            action: { type: "search", query: "current Tauri release" },
          },
        },
      }),
    ).toEqual([
      {
        type: "research.started",
        itemId: "web-1",
        action: "search",
        query: "current Tauri release",
      },
    ]);

    expect(
      normalizeCodexEnvelope({
        method: "item/completed",
        params: {
          item: {
            id: "web-1",
            type: "webSearch",
            query: "current Tauri release",
            action: { type: "open_page", url: "https://tauri.app/start/" },
            results: [
              { title: "Tauri", url: "https://tauri.app/start/" },
              { title: "Unsafe", url: "javascript:alert(1)" },
            ],
          },
        },
      }),
    ).toEqual([
      {
        type: "research.completed",
        itemId: "web-1",
        action: "open",
        query: "current Tauri release",
        url: "https://tauri.app/start/",
        sources: [{ title: "Tauri", url: "https://tauri.app/start/" }],
        status: "completed",
      },
    ]);
  });

  it("normalizes command approvals without leaking provider shapes", () => {
    expect(
      normalizeCodexEnvelope({
        id: 42,
        method: "item/commandExecution/requestApproval",
        params: {
          itemId: "cmd-1",
          command: "git push origin main",
          cwd: "/workspace",
          reason: "Push changes to the remote",
        },
      }),
    ).toEqual([
      {
        type: "approval.required",
        approval: {
          requestId: 42,
          actionType: "command",
          title: "Command approval",
          summary: "Push changes to the remote",
          command: "git push origin main",
          cwd: "/workspace",
        },
      },
    ]);
  });

  it("uses the aggregated turn diff", () => {
    expect(
      normalizeCodexEnvelope({
        method: "turn/diff/updated",
        params: { diff: "--- a/file\n+++ b/file" },
      }),
    ).toEqual([{ type: "file.diff", diff: "--- a/file\n+++ b/file" }]);
  });

  it("normalizes provider compaction lifecycle without leaking its item shape", () => {
    expect(
      normalizeCodexEnvelope({
        method: "item/started",
        params: { item: { id: "compact-1", type: "contextCompaction" } },
      }),
    ).toEqual([{ type: "compression.started", itemId: "compact-1" }]);
    expect(
      normalizeCodexEnvelope({
        method: "item/completed",
        params: { item: { id: "compact-1", type: "contextCompaction" } },
      }),
    ).toEqual([{ type: "compression.completed", itemId: "compact-1" }]);
  });

  it("normalizes local compaction failures separately from run failures", () => {
    expect(
      normalizeCodexEnvelope({
        method: "compression/failed",
        params: {
          compressionId: "compression-1",
          message: "Compaction was rejected.",
        },
      }),
    ).toEqual([
      {
        type: "compression.failed",
        compressionId: "compression-1",
        message: "Compaction was rejected.",
      },
    ]);
  });

  it("normalizes compact local lifecycle messages from the native boundary", () => {
    expect(
      normalizeCodexEnvelope({
        method: "compression/completed",
        params: { compressionId: "compression-1", itemId: "compact-1" },
      }),
    ).toEqual([{ type: "compression.completed", itemId: "compact-1" }]);
  });

  it("shows local profile budget interruptions as warnings", () => {
    expect(
      normalizeCodexEnvelope({
        method: "runtime/warning",
        params: { message: "Builder reached its 50-tool run limit." },
      }),
    ).toEqual([
      {
        type: "system.warning",
        message: "Builder reached its 50-tool run limit.",
      },
    ]);
  });

  it("keeps retryable provider disconnects nonterminal", () => {
    expect(
      normalizeCodexEnvelope({
        method: "error",
        params: {
          error: { message: "Reconnecting... 2/5" },
          willRetry: true,
        },
      }),
    ).toEqual([
      {
        type: "system.warning",
        message: "Reconnecting... 2/5",
      },
    ]);
    expect(
      normalizeCodexEnvelope({
        method: "error",
        params: {
          error: { message: "Connection failed." },
          willRetry: false,
        },
      }),
    ).toEqual([{ type: "run.failed", message: "Connection failed." }]);
  });

  it("cleans ANSI logging noise and explains duplicate-target patch failures", () => {
    expect(
      normalizeCodexEnvelope({
        method: "runtime/stderr",
        params: {
          message:
            "\u001b[2m2026-08-26T21:19:36Z\u001b[0m \u001b[31mERROR\u001b[0m error=apply_patch verification failed: invalid patch: multiple operations target /workspace/index.html",
        },
      }),
    ).toEqual([
      {
        type: "system.warning",
        code: "edit.patch_duplicate_target",
        message:
          "Codex rejected an edit because one patch targeted /workspace/index.html more than once. No changes from that patch were applied; the agent can retry with one operation per file.",
      },
    ]);
  });

  it("makes skills context truncation explicit and non-fatal", () => {
    expect(
      normalizeCodexEnvelope({
        method: "configWarning",
        params: {
          message:
            "Skill descriptions were shortened to fit the skills context budget. Codex can still see every skill.",
        },
      }),
    ).toEqual([
      {
        type: "system.warning",
        code: "context.skills_truncated",
        message:
          "Skill descriptions were shortened to fit the context budget. Every skill remains available; disable unused skills or plugins if you want their full descriptions included.",
      },
    ]);
  });

  it("normalizes the last turn usage instead of the cumulative thread total", () => {
    expect(
      normalizeCodexEnvelope({
        method: "thread/tokenUsage/updated",
        params: {
          tokenUsage: {
            last: {
              inputTokens: 120,
              cachedInputTokens: 50,
              cacheWriteInputTokens: 10,
              outputTokens: 30,
              reasoningOutputTokens: 5,
              totalTokens: 150,
            },
            total: { inputTokens: 9_999, outputTokens: 9_999 },
            modelContextWindow: 400_000,
          },
        },
      }),
    ).toEqual([
      {
        type: "usage.updated",
        usage: {
          inputTokens: 120,
          cachedTokens: 50,
          cacheWriteTokens: 10,
          outputTokens: 30,
          reasoningOutputTokens: 5,
          totalTokens: 150,
          contextWindow: 400_000,
        },
      },
    ]);
  });

  it("drops empty deltas silently but still flags a missing delta", () => {
    for (const method of [
      "item/agentMessage/delta",
      "item/commandExecution/outputDelta",
    ]) {
      expect(
        normalizeCodexEnvelope({ method, params: { itemId: "i", delta: "" } }),
      ).toEqual([]);
      expect(
        normalizeCodexEnvelope({ method, params: { itemId: "i" } })[0]?.type,
      ).toBe("system.warning");
    }
    expect(
      normalizeCodexEnvelope({
        method: "item/agentMessage/delta",
        params: { itemId: "i", delta: "Hi" },
      }),
    ).toEqual([{ type: "message.delta", itemId: "i", text: "Hi" }]);
  });

  it("does not throw on malformed or unknown provider data", () => {
    expect(() => normalizeCodexEnvelope("not-an-envelope")).not.toThrow();
    expect(normalizeCodexEnvelope("not-an-envelope")[0]?.type).toBe(
      "system.warning",
    );
    expect(
      normalizeCodexEnvelope({ method: "future/event", params: {} }),
    ).toEqual([]);
  });

  it("emits no completion for an empty agent message, so the reply is kept", () => {
    expect(
      normalizeCodexEnvelope({
        method: "item/completed",
        params: { item: { type: "agentMessage", id: "answer", text: "" } },
      }),
    ).toEqual([]);
    expect(
      normalizeCodexEnvelope({
        method: "item/completed",
        params: { item: { type: "agentMessage", id: "answer", text: "Done." } },
      }),
    ).toEqual([{ type: "message.completed", itemId: "answer", text: "Done." }]);
  });

  it("carries automatic approval decisions and refusals without Codex shapes", () => {
    expect(
      normalizeCodexEnvelope({
        method: "approval/resolved",
        params: {
          requestId: 7,
          decision: "accept",
          runId: "run-1",
          resolutionSource: "auto_safe",
          resolutionRule: "read_only_command",
          resolutionReason: "Reads files inside the workspace.",
        },
      }),
    ).toEqual([
      {
        type: "approval.resolved",
        requestId: 7,
        decision: "accept",
        automatic: true,
        reason: "Reads files inside the workspace.",
      },
    ]);
    expect(
      normalizeCodexEnvelope({
        method: "approval/resolved",
        params: {
          requestId: 7,
          decision: "accept",
          resolutionSource: "manual_ui",
          resolutionReason: "A person reviewed the action in CNERD.",
        },
      }),
    ).toEqual([
      { type: "approval.resolved", requestId: 7, decision: "accept" },
    ]);
    expect(
      normalizeCodexEnvelope({
        method: "approval/autoSafeRefused",
        params: {
          requestId: 8,
          itemId: "item-8",
          rule: "outside_workspace",
          reason: "Writes outside the workspace.",
          pathCount: 2,
        },
      }),
    ).toEqual([
      {
        type: "approval.auto_refused",
        requestId: 8,
        reason: "Writes outside the workspace.",
      },
    ]);
    expect(
      normalizeCodexEnvelope({
        method: "approval/someFutureMethod",
        params: { requestId: 9 },
      }),
    ).toEqual([]);
  });
});
