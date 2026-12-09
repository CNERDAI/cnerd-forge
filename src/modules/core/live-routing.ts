/**
 * Where a live runtime event belongs. Deterministic: decided from the
 * envelope's run id, the session's pending submission and its live run.
 */

/** A submitted task whose run id the UI has not been told yet. */
export interface PendingRunRoute {
  /** The run this submission's events have shown to belong to, once known. */
  runId: string | null;
  /** Runs of the session that existed before the submission. */
  priorRunIds: ReadonlySet<string>;
}

export type LiveEventRoute =
  /** Apply to the pending submission's view; `learnedRunId` is its run. */
  | { kind: "pending"; learnedRunId: string | null }
  /** Apply to this run's view. */
  | { kind: "run"; runId: string }
  /** No run is known: only the session's view. */
  | { kind: "session" };

/**
 * Routes one envelope.
 *
 * - An envelope with a run id goes to that run. While a submission is pending,
 *   the first run id that is not one of the session's earlier runs is the
 *   submission's run (a session runs one task at a time), so its events go to
 *   the submission's view; a late event of an earlier run goes to that run.
 * - An envelope without a run id (never persisted) goes to the pending
 *   submission, else to the session's live run, else to the session only.
 */
export function routeLiveEvent(
  envelopeRunId: string | null,
  pending: PendingRunRoute | undefined,
  sessionLiveRunId: string | null,
): LiveEventRoute {
  if (pending) {
    if (envelopeRunId === null || envelopeRunId === pending.runId) {
      return { kind: "pending", learnedRunId: pending.runId };
    }
    if (pending.runId === null && !pending.priorRunIds.has(envelopeRunId)) {
      return { kind: "pending", learnedRunId: envelopeRunId };
    }
    return { kind: "run", runId: envelopeRunId };
  }
  const runId = envelopeRunId ?? sessionLiveRunId;
  return runId ? { kind: "run", runId } : { kind: "session" };
}

/**
 * Seeds the run-view cache from the view on screen. The cache is the only
 * writer of event-driven updates and the screen shows a copy of it, so the
 * copy may be older than the cached view; it is stored only when the run has
 * no cached view and never replaces one. Returns whether it was stored.
 */
export function seedRunView<View>(
  cache: Map<string, View>,
  runId: string,
  view: View,
): boolean {
  if (cache.has(runId)) return false;
  cache.set(runId, view);
  return true;
}
