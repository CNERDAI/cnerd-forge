import { useEffect, useId, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { requirementStatus, type QualityTask } from "../modules/core/quality";

export function QualityPanel({
  runId,
  refreshKey,
}: {
  runId: string | null;
  refreshKey?: string | number;
}) {
  const [task, setTask] = useState<QualityTask | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [requirement, setRequirement] = useState("");
  const [observation, setObservation] = useState("");
  const [paths, setPaths] = useState("");
  const [configuration, setConfiguration] = useState("");
  const generation = useRef(0);
  const uid = useId();
  async function refresh() {
    const request = ++generation.current;
    if (!runId) {
      setTask(null);
      return;
    }
    try {
      const value = await invoke<QualityTask | null>("quality_for_run", {
        runId,
      });
      if (request !== generation.current) return;
      setTask(value);
      setLoaded(true);
      setError("");
      setRequirement((current) =>
        value?.requirements.some((r) => r.id === current)
          ? current
          : (value?.requirements[0]?.id ?? ""),
      );
    } catch (e) {
      if (request === generation.current) setError(String(e));
    }
  }
  useEffect(() => {
    setTask(null);
    setLoaded(false);
    setObservation("");
    setPaths("");
    setConfiguration("");
    setError("");
    void refresh();
    return () => {
      generation.current += 1;
    };
    // refresh is intentionally keyed to run identity and terminal changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [runId]);
  useEffect(() => {
    void refresh(); /* Refresh evidence without discarding an in-progress observation. */
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refreshKey]);
  async function act(action: string, passed = true, check = requirement) {
    if (!task) return;
    const request = generation.current;
    setBusy(true);
    setError("");
    try {
      const result = await invoke<QualityTask>("quality_human_action", {
        taskId: task.id,
        revision: task.revision,
        action,
        requirementId: check,
        observation,
        paths: paths
          .split("\n")
          .map((p) => p.trim())
          .filter(Boolean),
        passed,
      });
      if (request === generation.current) {
        setTask(result);
        setObservation("");
        if (action === "review_request")
          setNotice(
            "Review requested. Use a separate Reviewer session or record an independent human review of this revision.",
          );
        window.dispatchEvent(new Event("forge-quality-changed"));
      }
    } catch (e) {
      if (request === generation.current) setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  async function beginObjective() {
    if (!task) return;
    setBusy(true);
    setError("");
    try {
      const next = await invoke<QualityTask>("quality_begin", {
        taskId: task.id,
        objective: observation,
      });
      setNotice(
        `Next request starts a new task: ${next.objective}. Previous evidence remains in history.`,
      );
      setObservation("");
    } catch (error) {
      setError(String(error));
    } finally {
      setBusy(false);
    }
  }
  async function qualify() {
    if (!task) return;
    setBusy(true);
    try {
      await invoke("quality_qualify", {
        taskId: task.id,
        revision: task.revision,
        path: paths.trim(),
        configuration,
      });
      await refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  if (!runId) return null;
  const disabled = busy || !task || task.closed || task.state === "in_progress";
  const noteMissing = observation.trim().length < 8;
  return (
    <section className="quality-panel" aria-label="Task quality">
      <header>
        <strong>Task quality</strong>
        <button
          type="button"
          className="button button-secondary"
          disabled={busy}
          onClick={() => void refresh()}
        >
          Refresh
        </button>
      </header>
      {error && <p role="alert">{error}</p>}
      {notice && <p role="status">{notice}</p>}
      {!task && loaded && <p>Legacy — quality not assessed.</p>}
      {task && (
        <>
          <p role="status">
            {task.state.replace(/_/g, " ")} · revision {task.revision}
          </p>
          <p>
            {task.profile.replace(/_/g, " ")} — {task.profileReason}
          </p>
          <details>
            <summary>Requirements and evidence</summary>
            <ul>
              {task.requirements.map((r) => (
                <li key={r.id}>
                  <strong>{requirementStatus(task, r)}</strong>: {r.label}
                </li>
              ))}
            </ul>
            {task.blockers.length > 0 && (
              <ul aria-label="Quality blockers">
                {task.blockers.map((b, i) => (
                  <li key={i}>{b}</li>
                ))}
              </ul>
            )}
            {task.evidence.map((e) => (
              <details key={e.id}>
                <summary>
                  {e.requirementId} · {e.source.replace(/_/g, " ")} · revision{" "}
                  {e.revision}
                </summary>
                <p>{e.observation}</p>
                <p>
                  {e.actor} · {e.createdAt}
                </p>
                {e.artifacts.map((a) => (
                  <p key={a.path}>
                    {a.path}: <code>{a.sha256}</code>
                  </p>
                ))}
              </details>
            ))}
          </details>
          {!task.closed && (
            <details>
              <summary>Verify, review or decide</summary>
              <p>
                Record what you actually observed. Final decisions require
                native confirmation. Acceptance does not authorize deployment.
                For a different objective, close this task incomplete, then send
                a new request; previous evidence stays in history.
              </p>
              <label htmlFor={`${uid}-check`}>Check</label>
              <select
                id={`${uid}-check`}
                value={requirement}
                onChange={(e) => setRequirement(e.target.value)}
                disabled={disabled}
              >
                {task.requirements.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.label}
                  </option>
                ))}
              </select>
              <label htmlFor={`${uid}-note`}>
                Observation or decision reason
              </label>
              <textarea
                id={`${uid}-note`}
                value={observation}
                maxLength={8000}
                onChange={(e) => setObservation(e.target.value)}
                disabled={disabled}
              />
              <label htmlFor={`${uid}-files`}>
                Evidence files, relative to the workspace (one per line)
              </label>
              <textarea
                id={`${uid}-files`}
                value={paths}
                onChange={(e) => setPaths(e.target.value)}
                disabled={disabled}
              />
              <div className="quality-actions">
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={
                    disabled || noteMissing || task.state !== "needs_review"
                  }
                  onClick={() => void act("review_request")}
                >
                  Request review
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={disabled || noteMissing}
                  onClick={() => void beginObjective()}
                >
                  Start new objective
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={disabled || noteMissing}
                  onClick={() => void act("verify")}
                >
                  {task.requirements.find((r) => r.id === requirement)?.review
                    ? "Record independent review"
                    : "Record passing check"}
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={disabled || noteMissing}
                  onClick={() => void act("verify", false)}
                >
                  Record failure
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={disabled || noteMissing}
                  onClick={() => void act("finding")}
                >
                  Add blocking finding
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={
                    disabled ||
                    noteMissing ||
                    task.correctionCount >= task.retryLimit
                  }
                  onClick={() => void act("correct")}
                >
                  Return for correction
                </button>
                <button
                  type="button"
                  className="button button-primary"
                  disabled={
                    disabled ||
                    noteMissing ||
                    task.state !== "ready_for_acceptance"
                  }
                  onClick={() => void act("accept")}
                >
                  Accept deliverable
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={disabled || noteMissing}
                  onClick={() => void act("close")}
                >
                  Close incomplete
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={disabled || noteMissing}
                  onClick={() => void act("criterion")}
                >
                  Add criterion
                </button>
                <button
                  type="button"
                  className="button button-secondary"
                  disabled={disabled || noteMissing}
                  onClick={() => void act("objective")}
                >
                  Revise objective
                </button>
                {task.requirements.some((r) => r.id === "activation") && (
                  <button
                    type="button"
                    className="button button-secondary"
                    disabled={disabled || noteMissing}
                    onClick={() => void act("evaluation_config")}
                  >
                    Use observation as evaluation configuration
                  </button>
                )}
              </div>
              {task.findings
                .filter((f) => !f.resolved)
                .map((f) => (
                  <p key={f.id}>
                    {f.description}{" "}
                    <button
                      type="button"
                      disabled={disabled || noteMissing}
                      onClick={() => void act("resolve", true, f.id)}
                    >
                      Record resolution
                    </button>
                  </p>
                ))}
              {task.requirements.some((r) => r.id === "activation") && (
                <>
                  <label htmlFor={`${uid}-config`}>
                    Tested provider, model and configuration
                  </label>
                  <input
                    id={`${uid}-config`}
                    value={configuration}
                    onChange={(e) => setConfiguration(e.target.value)}
                  />
                  <p>
                    Evaluated configuration:{" "}
                    {task.evaluationConfiguration || "Not set"}. Put the exact
                    definition file (or agent:ID) in Evidence files above.
                    Qualification applies only to this content and tested
                    configuration.
                  </p>
                  <button
                    type="button"
                    className="button button-secondary"
                    disabled={
                      disabled ||
                      task.state !== "accepted" ||
                      !configuration.trim() ||
                      !paths.trim() ||
                      paths.trim().includes("\n")
                    }
                    onClick={() => void qualify()}
                  >
                    Qualify definition
                  </button>
                </>
              )}
            </details>
          )}
        </>
      )}
    </section>
  );
}
