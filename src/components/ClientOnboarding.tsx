import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { ClipboardList, LoaderCircle, X } from "lucide-react";
import ReactMarkdown from "react-markdown";
import "./ClientOnboarding.css";

interface OnboardingRun {
  id: string;
  state: string;
  phase: string;
  directory: string;
  calls: number;
  observedTokens: number;
  decision: string;
  error: string | null;
}
export function ClientOnboarding({
  projectId,
  projectName,
}: {
  projectId: string;
  projectName: string;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState(false);
  const [brief, setBrief] = useState("");
  const [run, setRun] = useState<OnboardingRun | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);
  const running = run?.state === "running";
  useEffect(() => {
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    async function refresh() {
      try {
        const next = await invoke<OnboardingRun | null>(
          "get_client_onboarding",
          { projectId },
        );
        if (cancelled) return;
        setRun(next);
        if (next?.state === "running")
          timer = setTimeout(() => void refresh(), 1500);
      } catch (e) {
        if (!cancelled) setError(String(e));
      }
    }
    void refresh();
    return () => {
      cancelled = true;
      if (timer) clearTimeout(timer);
    };
  }, [open, projectId, busy]);
  async function show() {
    setOpen(true);
    setError(null);
    setLoading(true);
    dialog.current?.showModal();
    try {
      if (!brief)
        setBrief(
          await invoke<string>("read_client_onboarding_brief", { projectId }),
        );
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }
  async function start() {
    setBusy(true);
    setError(null);
    try {
      setRun(
        await invoke<OnboardingRun>("start_client_onboarding", {
          projectId,
          brief,
        }),
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  async function cancel() {
    setBusy(true);
    setError(null);
    try {
      await invoke("cancel_client_onboarding", { projectId });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <button
        type="button"
        className="icon-button titlebar-icon has-tooltip"
        aria-label="Client onboarding"
        data-tooltip={
          running ? `Onboarding: ${run.phase}` : "Client onboarding"
        }
        aria-busy={running}
        onClick={() => void show()}
      >
        {running ? (
          <LoaderCircle size={16} className="onboarding-spinner" />
        ) : (
          <ClipboardList size={16} />
        )}
      </button>
      {createPortal(
        <dialog
          ref={dialog}
          className="client-onboarding-dialog"
          aria-labelledby="client-onboarding-title"
          onClose={() => setOpen(false)}
        >
          <header>
            <div>
              <h2 id="client-onboarding-title">Client onboarding</h2>
              <p>{projectName}</p>
            </div>
            <button
              className="icon-button"
              aria-label="Close client onboarding"
              onClick={() => dialog.current?.close()}
            >
              <X size={18} />
            </button>
          </header>
          <p>
            Describe the business, customers, goal, offer, available materials
            and limits. Unknown is fine.
          </p>
          <label htmlFor="client-onboarding-brief">Client brief</label>
          <textarea
            id="client-onboarding-brief"
            value={brief}
            onChange={(e) => setBrief(e.target.value)}
            disabled={busy || running || loading}
            rows={7}
            maxLength={12000}
            placeholder="Paste client notes, or use START-HERE.md from this client's folder."
          />
          <p className="onboarding-help">
            Forge prepares a plan, runs two fresh reviews, and makes one
            correction if needed. It saves one decision page. Nothing is built,
            published or sent. This uses your Codex sign-in; up to six calls and
            15 minutes.
          </p>
          {error && <p role="alert">{error}</p>}
          <div className="onboarding-actions">
            {running ? (
              <button disabled={busy} onClick={() => void cancel()}>
                Cancel onboarding
              </button>
            ) : (
              <button
                disabled={busy || loading || brief.trim().length < 10}
                onClick={() => void start()}
              >
                {busy
                  ? "Starting…"
                  : run
                    ? "Start a new onboarding run"
                    : "Start onboarding"}
              </button>
            )}
            {running && (
              <span role="status">
                {run.phase} · {run.calls}/6 calls
              </span>
            )}
          </div>
          {run && (
            <section aria-label="Onboarding result">
              <p>
                <strong>
                  {run.state === "running"
                    ? "In progress"
                    : run.state === "ready-for-review"
                      ? "Ready for your plan review"
                      : run.state === "needs-attention"
                        ? "Your judgment is needed"
                        : run.state}
                </strong>
              </p>
              {run.error && <p role="alert">{run.error}</p>}
              {run.decision && (
                <div className="onboarding-decision">
                  <ReactMarkdown
                    components={{
                      a: ({ children }) => <span>{children}</span>,
                      img: ({ alt }) => <span>{alt}</span>,
                    }}
                  >
                    {run.decision}
                  </ReactMarkdown>
                </div>
              )}
              <p className="onboarding-path">Saved in: {run.directory}</p>
              <p className="onboarding-help">
                Observed provider tokens: {run.observedTokens.toLocaleString()}.
                Reports remain available after you close this window. Human
                approval is separate.
              </p>
            </section>
          )}
        </dialog>,
        document.body,
      )}
    </>
  );
}
