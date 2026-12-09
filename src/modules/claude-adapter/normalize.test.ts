import { describe, expect, it } from "vitest";
import { normalizeClaudeEnvelope } from "./normalize";

describe("normalizeClaudeEnvelope", () => {
  it("normalizes assistant text with its recorded message id", () => {
    expect(
      normalizeClaudeEnvelope({
        type: "assistant",
        message: {
          id: "msg-1",
          content: [
            { type: "text", text: "First" },
            { type: "text", text: " result" },
          ],
        },
      }),
    ).toEqual([
      { type: "message.completed", itemId: "msg-1", text: "First result" },
    ]);
  });

  it("preserves usage and authentication failures", () => {
    const events = normalizeClaudeEnvelope({
      type: "result",
      is_error: true,
      result: "authentication_failed",
      usage: {
        input_tokens: 10,
        cache_read_input_tokens: 20,
        cache_creation_input_tokens: 5,
        output_tokens: 3,
      },
    });
    expect(events[0]).toMatchObject({
      type: "usage.updated",
      usage: {
        inputTokens: 10,
        cachedTokens: 20,
        cacheWriteTokens: 5,
        outputTokens: 3,
        totalTokens: 38,
      },
    });
    expect(events[1]).toMatchObject({
      type: "agent.updated",
      status: "errored",
    });
    expect(events[2]).toEqual({
      type: "run.failed",
      message: "authentication_failed",
    });
  });

  it("marks the Claude activity complete when a result succeeds", () => {
    expect(
      normalizeClaudeEnvelope({
        type: "result",
        session_id: "claude-1",
        is_error: false,
        usage: {},
      }),
    ).toContainEqual({
      type: "agent.updated",
      agentId: "claude-1",
      name: "Claude",
      status: "completed",
    });
  });

  it("treats explicit Claude cancellation as cancelled completion", () => {
    expect(normalizeClaudeEnvelope({ type: "cnerd_run_cancelled" })).toEqual([
      { type: "run.completed", state: "cancelled" },
    ]);
  });

  it("surfaces Claude read, search, and blocked tool activity without tool output", () => {
    expect(
      normalizeClaudeEnvelope({
        type: "assistant",
        message: {
          id: "msg-tools",
          content: [
            {
              type: "tool_use",
              id: "read-1",
              name: "Read",
              input: { file_path: "/workspace/images/xray1.jpg" },
            },
            {
              type: "tool_use",
              id: "grep-1",
              name: "Grep",
              input: { pattern: "tumor", path: "/workspace" },
            },
          ],
        },
      }),
    ).toEqual([
      {
        type: "tool.started",
        itemId: "read-1",
        toolName: "Read",
        summary: "Read images/xray1.jpg",
      },
      {
        type: "tool.started",
        itemId: "grep-1",
        toolName: "Grep",
        summary: "Search for tumor in workspace",
      },
    ]);
    expect(
      normalizeClaudeEnvelope({
        type: "user",
        message: {
          content: [
            {
              type: "tool_result",
              tool_use_id: "write-1",
              is_error: true,
              content: "large private provider output that must not be copied",
            },
          ],
        },
      }),
    ).toEqual([
      {
        type: "tool.completed",
        itemId: "write-1",
        status: "failed",
        summary: "Claude's tool request was blocked or failed.",
      },
    ]);
  });

  it("normalizes Claude web tools and server-side sources", () => {
    expect(
      normalizeClaudeEnvelope({
        type: "assistant",
        message: {
          id: "msg-web",
          content: [
            {
              type: "tool_use",
              id: "search-1",
              name: "WebSearch",
              input: { query: "latest Rust release" },
            },
            {
              type: "server_tool_use",
              id: "fetch-1",
              name: "web_fetch",
              input: { url: "https://www.rust-lang.org/" },
            },
            {
              type: "web_search_tool_result",
              tool_use_id: "search-1",
              content: [
                {
                  type: "web_search_result",
                  title: "Rust",
                  url: "https://www.rust-lang.org/",
                },
                {
                  type: "web_search_result",
                  title: "Unsafe",
                  url: "file:///tmp/private",
                },
              ],
            },
          ],
        },
      }),
    ).toEqual([
      {
        type: "research.started",
        itemId: "search-1",
        action: "search",
        query: "latest Rust release",
      },
      {
        type: "research.started",
        itemId: "fetch-1",
        action: "open",
        url: "https://www.rust-lang.org/",
      },
      {
        type: "research.completed",
        itemId: "search-1",
        action: "search",
        sources: [{ title: "Rust", url: "https://www.rust-lang.org/" }],
        status: "completed",
      },
    ]);
  });
});
