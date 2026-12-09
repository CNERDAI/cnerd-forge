import { describe, expect, it } from "vitest";
import { routeLiveEvent, seedRunView } from "./live-routing";
import {
  initialRunViewState,
  runViewReducer,
  type RunViewState,
} from "./run-state";

const pending = (runId: string | null = null) => ({
  runId,
  priorRunIds: new Set(["run-a"]),
});

describe("routeLiveEvent", () => {
  it("routes by the envelope's run id, never to the session's other run", () => {
    expect(routeLiveEvent("run-b", undefined, "run-a")).toEqual({
      kind: "run",
      runId: "run-b",
    });
    expect(routeLiveEvent(null, undefined, "run-a")).toEqual({
      kind: "run",
      runId: "run-a",
    });
    expect(routeLiveEvent(null, undefined, null)).toEqual({ kind: "session" });
  });

  it("sends a late event of an earlier run to that run, not to a pending submission", () => {
    expect(routeLiveEvent("run-a", pending(), null)).toEqual({
      kind: "run",
      runId: "run-a",
    });
    // The first new run id is the submission's run; others go to their run.
    expect(routeLiveEvent("run-b", pending(), null)).toEqual({
      kind: "pending",
      learnedRunId: "run-b",
    });
    expect(routeLiveEvent("run-b", pending("run-b"), null)).toEqual({
      kind: "pending",
      learnedRunId: "run-b",
    });
    expect(routeLiveEvent("run-c", pending("run-b"), null)).toEqual({
      kind: "run",
      runId: "run-c",
    });
    expect(routeLiveEvent(null, pending(), "run-a")).toEqual({
      kind: "pending",
      learnedRunId: null,
    });
  });
});

describe("seedRunView", () => {
  // The [runView] effect used to write the rendered view back into the cache.
  // Under fast streaming, the render of event 10 could be written after the
  // subscriber cached event 11, so event 12 was applied to a view without 11
  // and 11 was lost for good (its sequence was then below the view's). This
  // drives that interleaving deterministically at the cache level.
  const event = (sequence: number, text: string) => ({
    type: "events" as const,
    runId: "run-a",
    sequence,
    events: [{ type: "message.delta" as const, itemId: "answer", text }],
  });

  it("never replaces a newer cached view with an older rendered one", () => {
    const cache = new Map<string, RunViewState>();
    const rendered10 = runViewReducer(initialRunViewState, event(10, "ten "));
    cache.set("run-a", rendered10);
    const cached11 = runViewReducer(cache.get("run-a")!, {
      type: "events",
      runId: "run-a",
      sequence: 11,
      events: [
        {
          type: "approval.required",
          approval: {
            requestId: 11,
            actionType: "command",
            title: "Command approval",
            summary: "Run it",
          },
        },
      ],
    });
    cache.set("run-a", cached11);

    // The effect for the render of event 10 lands now.
    expect(seedRunView(cache, "run-a", rendered10)).toBe(false);
    const after12 = runViewReducer(cache.get("run-a")!, event(12, "twelve"));

    expect(after12.agentText).toBe("ten twelve");
    expect(after12.pendingApproval?.requestId).toBe(11);
    expect(after12.appliedSequences["run-a"]).toBe(12);
  });

  it("seeds a run that has no cached view", () => {
    const cache = new Map<string, RunViewState>();
    expect(seedRunView(cache, "run-a", initialRunViewState)).toBe(true);
    expect(cache.get("run-a")).toBe(initialRunViewState);
  });
});
