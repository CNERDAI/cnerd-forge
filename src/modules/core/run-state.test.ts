import { describe, expect, it } from "vitest";
import {
  applyLiveBatches,
  appliedSequenceOf,
  initialRunViewState,
  orderLiveBatches,
  runViewReducer,
  type LiveEventBatch,
} from "./run-state";
import type { NormalizedAgentEvent } from "./types";

describe("runViewReducer", () => {
  it("does not accumulate raw command output deltas in run state", () => {
    const running = runViewReducer(initialRunViewState, {
      type: "start",
      prompt: "Run a noisy command",
    });
    const next = runViewReducer(running, {
      type: "events",
      events: Array.from({ length: 50 }, () => ({
        type: "command.output" as const,
        itemId: "command-1",
        output: "x".repeat(1_000),
      })),
    });
    expect(JSON.stringify(next).length).toBeLessThan(
      JSON.stringify(running).length + 50_000,
    );
    expect(next).not.toHaveProperty("commandOutput");
  });

  it("streams messages and reaches the completed state", () => {
    const running = runViewReducer(initialRunViewState, {
      type: "start",
      prompt: "Fix the tests",
    });
    const completed = runViewReducer(running, {
      type: "events",
      timestamp: "2026-08-24T12:00:00Z",
      events: [
        { type: "message.delta", itemId: "a", text: "Fixed " },
        { type: "message.delta", itemId: "a", text: "the tests." },
        { type: "run.completed", state: "completed" },
      ],
    });

    expect(completed.agentText).toBe("Fixed the tests.");
    expect(completed.runState).toBe("completed");
  });

  it("keeps submitted attachments with the visible run", () => {
    const attachment = {
      path: "/tmp/reference.png",
      name: "reference.png",
      kind: "image",
      sizeBytes: 2048,
    };
    const state = runViewReducer(initialRunViewState, {
      type: "start",
      prompt: "Review this layout",
      attachments: [attachment],
    });

    expect(state.attachments).toEqual([attachment]);
  });

  it("shows generated images and replaces duplicate completion events", () => {
    const image = {
      id: "image-1",
      dataUrl: "data:image/png;base64,iVBORw0KGgoAAA",
      savedPath: "/tmp/generated.png",
      revisedPrompt: "A clean app icon",
      transparentBackground: true,
    };
    const first = runViewReducer(initialRunViewState, {
      type: "events",
      events: [{ type: "image.completed", image }],
    });
    const repeated = runViewReducer(first, {
      type: "events",
      events: [{ type: "image.completed", image }],
    });

    expect(repeated.generatedImages).toEqual([image]);
  });

  it("clears a pending approval after rejection", () => {
    const pending = runViewReducer(initialRunViewState, {
      type: "events",
      events: [
        {
          type: "approval.required",
          approval: {
            requestId: 7,
            actionType: "command",
            title: "Command approval",
            summary: "Delete build output",
          },
        },
      ],
    });
    const rejected = runViewReducer(pending, {
      type: "events",
      events: [
        { type: "approval.resolved", requestId: 7, decision: "decline" },
      ],
    });

    expect(pending.pendingApproval?.requestId).toBe(7);
    expect(rejected.pendingApproval).toBeNull();
    expect(
      rejected.activities[rejected.activities.length - 1]?.event.type,
    ).toBe("approval.resolved");
  });

  it("keeps numeric and text approval request identities separate", () => {
    const pending = runViewReducer(initialRunViewState, {
      type: "events",
      events: [
        {
          type: "approval.required",
          approval: {
            requestId: 17,
            actionType: "command",
            title: "Numeric request",
            summary: "First provider request",
          },
        },
        {
          type: "approval.required",
          approval: {
            requestId: "17",
            actionType: "command",
            title: "Text request",
            summary: "Second provider request",
          },
        },
      ],
    });
    const numericResolved = runViewReducer(pending, {
      type: "events",
      events: [
        { type: "approval.resolved", requestId: 17, decision: "accept" },
      ],
    });

    expect(pending.pendingApprovals.map((item) => item.requestId)).toEqual([
      17,
      "17",
    ]);
    expect(
      numericResolved.pendingApprovals.map((item) => item.requestId),
    ).toEqual(["17"]);
    expect(numericResolved.pendingApproval?.requestId).toBe("17");
  });

  it("ignores approval requests that arrive after a run is terminal", () => {
    const state = runViewReducer(initialRunViewState, {
      type: "events",
      events: [
        { type: "run.failed", message: "Connection failed." },
        {
          type: "approval.required",
          approval: {
            requestId: 8,
            actionType: "command",
            title: "Command approval",
            summary: "Late provider request",
          },
        },
      ],
    });

    expect(state.runState).toBe("failed");
    expect(state.pendingApproval).toBeNull();
    expect(state.pendingApprovals).toEqual([]);
  });

  it("keeps persisted terminal state authoritative when replaying stale events", () => {
    const state = runViewReducer(initialRunViewState, {
      type: "load",
      prompt: "Research the assessment",
      state: "failed",
      events: [
        { type: "run.started", turnId: "turn-1" },
        { type: "system.warning", message: "Reconnecting... 5/5" },
        {
          type: "approval.required",
          approval: {
            requestId: 9,
            actionType: "command",
            title: "Command approval",
            summary: "Late provider request",
          },
        },
      ],
    });

    expect(state.runState).toBe("failed");
    expect(state.pendingApproval).toBeNull();
  });

  it("caps activity history to protect UI memory", () => {
    const events = Array.from({ length: 240 }, (_, index) => ({
      type: "system.warning" as const,
      message: `warning ${index}`,
    }));
    const state = runViewReducer(initialRunViewState, {
      type: "events",
      events,
    });
    expect(state.activities).toHaveLength(200);
  });

  it("shows compression activity without changing the completed run state", () => {
    const state = runViewReducer(
      { ...initialRunViewState, runState: "completed" },
      {
        type: "events",
        events: [
          { type: "compression.started", itemId: "compact-1" },
          { type: "compression.completed", itemId: "compact-1" },
        ],
      },
    );

    expect(state.runState).toBe("completed");
    expect(state.activities.map((entry) => entry.event.type)).toEqual([
      "compression.started",
      "compression.completed",
    ]);
  });

  it("keeps child-agent completion out of the parent run state", () => {
    const running = runViewReducer(initialRunViewState, {
      type: "start",
      prompt: "Review the project",
      rootThreadId: "root-1",
    });
    const childCompleted = runViewReducer(running, {
      type: "events",
      events: [
        {
          type: "message.completed",
          itemId: "child-message",
          text: "I found one risk.",
          threadId: "child-1",
        },
        {
          type: "run.completed",
          state: "completed",
          threadId: "child-1",
        },
      ],
    });

    expect(childCompleted.runState).toBe("running");
    expect(childCompleted.agentText).toBe("");
  });
});

describe("message.completed", () => {
  it("replaces the text even when the completed text is empty", () => {
    const streamed = runViewReducer(initialRunViewState, {
      type: "events",
      events: [{ type: "message.delta", itemId: "a", text: "Draft" }],
    });
    const completed = runViewReducer(streamed, {
      type: "events",
      events: [{ type: "message.completed", itemId: "a", text: "" }],
    });
    expect(completed.agentText).toBe("");
    const next = runViewReducer(completed, {
      type: "events",
      events: [{ type: "message.delta", itemId: "b", text: "Answer." }],
    });
    expect(next.agentText).toBe("Answer.");
  });
});

describe("sequenced events", () => {
  const RUN = "run-live";
  const delta = (text: string): NormalizedAgentEvent => ({
    type: "message.delta",
    itemId: "answer",
    text,
  });
  const batch = (
    sequence: number | null,
    events: NormalizedAgentEvent[],
    runId: string | null = RUN,
  ): LiveEventBatch => ({ runId, sequence, events });
  // A history snapshot holding `text` as persisted events 1..`sequence`.
  const snapshot = (text: string, sequence = 1) => ({
    ...runViewReducer(initialRunViewState, {
      type: "start",
      prompt: "Explain it",
      rootThreadId: "thread-root",
    }),
    agentText: text,
    appliedSequences: { [RUN]: sequence },
  });

  it("ignores a persisted event the view already includes", () => {
    const view = snapshot("Hello", 3);
    const stale = runViewReducer(view, {
      type: "events",
      events: [delta("Hello")],
      runId: RUN,
      sequence: 3,
    });
    expect(stale).toBe(view);
    const fresh = runViewReducer(view, {
      type: "events",
      events: [delta(" world")],
      runId: RUN,
      sequence: 4,
    });
    expect(fresh.agentText).toBe("Hello world");
    expect(appliedSequenceOf(fresh, RUN)).toBe(4);
    // Another run's sequence says nothing about this run's events.
    const other = runViewReducer(fresh, {
      type: "events",
      events: [delta("!")],
      runId: "run-other",
      sequence: 1,
    });
    expect(other.agentText).toBe("Hello world!");
    expect(appliedSequenceOf(other, RUN)).toBe(4);
    expect(
      runViewReducer(other, {
        type: "events",
        events: [delta(" world")],
        runId: RUN,
        sequence: 4,
      }),
    ).toBe(other);
  });

  it("keeps a new delta that equals the end of the snapshot text", () => {
    const merged = applyLiveBatches(
      snapshot("Line one.\n"),
      RUN,
      [batch(2, [delta("\n")]), batch(3, [delta("Line two.")])],
      false,
    );
    expect(merged.agentText).toBe("Line one.\n\nLine two.");
  });

  it("keeps a repeated table token", () => {
    const merged = applyLiveBatches(
      snapshot("|---|---|"),
      RUN,
      [batch(2, [delta("---|")])],
      false,
    );
    expect(merged.agentText).toBe("|---|---|---|");
  });

  it("applies every event type newer than the snapshot once, in sequence order", () => {
    const merged = applyLiveBatches(
      snapshot("Earlier. ", 2),
      RUN,
      [
        batch(2, [delta("Earlier. ")]),
        batch(4, [
          {
            type: "agent.updated",
            agentId: "child-1",
            status: "completed",
          },
        ]),
        batch(3, [
          {
            type: "command.started",
            itemId: "cmd-1",
            command: "pnpm test",
          },
        ]),
        batch(null, [{ type: "system.warning", message: "Slow disk." }]),
        batch(5, [{ type: "run.completed", state: "completed" }]),
      ],
      false,
    );
    expect(merged.agentText).toBe("Earlier. ");
    // The warning arrived right behind batch 3, so it stays behind it.
    expect(merged.activities.map((entry) => entry.event.type)).toEqual([
      "command.started",
      "system.warning",
      "agent.updated",
      "run.completed",
    ]);
    expect(merged.teamAgents[0]?.status).toBe("completed");
    expect(merged.runState).toBe("completed");
    expect(appliedSequenceOf(merged, RUN)).toBe(5);
  });

  it("does not add a second approval row for an approval the snapshot holds", () => {
    const approval: NormalizedAgentEvent = {
      type: "approval.required",
      approval: {
        requestId: 7,
        actionType: "command",
        title: "Run the linter",
        summary: "pnpm lint",
        command: "pnpm lint",
      },
    };
    const held = runViewReducer(snapshot("", 0), {
      type: "events",
      events: [approval],
      runId: RUN,
      sequence: 1,
    });
    const merged = applyLiveBatches(held, RUN, [batch(1, [approval])], false);
    expect(merged.activities).toHaveLength(1);
    expect(merged.pendingApprovals).toHaveLength(1);
  });

  it("skips unpersisted batches a complete view already applied", () => {
    const warning: LiveEventBatch = {
      ...batch(null, [{ type: "system.warning", message: "Slow disk." }]),
      appliedToRunId: RUN,
    };
    const view = snapshot("Text");
    expect(applyLiveBatches(view, RUN, [warning], true)).toBe(view);
    expect(
      applyLiveBatches(view, RUN, [warning], false).activities,
    ).toHaveLength(1);
    // Batches of other runs are left to their own views.
    expect(
      applyLiveBatches(view, RUN, [batch(9, [delta("x")], "run-other")], false),
    ).toBe(view);
  });

  it("keeps unpersisted batches behind the persisted batch they followed", () => {
    const ordered = orderLiveBatches([
      batch(null, [delta("a")]),
      batch(5, [delta("b")]),
      batch(null, [delta("c")]),
      batch(4, [delta("d")]),
      batch(6, [delta("e")]),
    ]);
    expect(
      ordered.map((entry) =>
        entry.events[0]?.type === "message.delta" ? entry.events[0].text : "",
      ),
    ).toEqual(["a", "d", "b", "c", "e"]);
  });
});

describe("automatic approval refusals", () => {
  it("keeps the request pending and records why it was not auto-approved", () => {
    const waiting = runViewReducer(
      runViewReducer(initialRunViewState, { type: "start", prompt: "Go" }),
      {
        type: "events",
        events: [
          {
            type: "approval.required",
            approval: {
              requestId: 4,
              actionType: "command",
              title: "Command approval",
              summary: "Run it",
            },
          },
          {
            type: "approval.auto_refused",
            requestId: 4,
            reason: "Uses the network.",
          },
          // Another request's refusal changes nothing here.
          { type: "approval.auto_refused", requestId: "4", reason: "Other" },
        ],
      },
    );
    expect(waiting.pendingApprovals).toHaveLength(1);
    expect(waiting.pendingApproval?.autoApprovalRefusal).toBe(
      "Uses the network.",
    );
  });
});
