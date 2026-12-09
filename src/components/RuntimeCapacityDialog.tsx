import { useModalFocus } from "./useModalFocus";
import { AlertCircle, LoaderCircle, X } from "lucide-react";
import type {
  LiveRuntimeSummary,
  Project,
  RuntimeCapacity,
} from "../modules/core/types";
import { shortDate } from "../modules/core/format";

interface RuntimeCapacityDialogProps {
  open: boolean;
  capacity: RuntimeCapacity;
  projects: Project[];
  targetLimit: number | null;
  busySessionId: string | null;
  error: string | null;
  onClose: () => void;
  onCloseSession: (session: LiveRuntimeSummary) => void;
  onViewSession: (session: LiveRuntimeSummary) => void;
}

const STATE_LABELS: Record<string, string> = {
  ready: "Ready",
  working: "Working",
  awaiting_approval: "Awaiting approval",
  compacting: "Compacting",
  failed: "Failed",
};

export function RuntimeCapacityDialog({
  open,
  capacity,
  projects,
  targetLimit,
  busySessionId,
  error,
  onClose,
  onCloseSession,
  onViewSession,
}: RuntimeCapacityDialogProps) {
  const dialogRef = useModalFocus(onClose, busySessionId !== null, open);
  if (!open) return null;
  const closuresNeeded = Math.max(
    1,
    capacity.liveSessions.length -
      (targetLimit ?? capacity.maxLiveSessions) +
      (targetLimit === null ? 1 : 0),
  );

  return (
    <div
      className="dialog-backdrop runtime-capacity-backdrop"
      role="presentation"
    >
      <section
        className="runtime-capacity-dialog"
        ref={dialogRef}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-labelledby="runtime-capacity-title"
        aria-describedby="runtime-capacity-description"
      >
        <header className="runtime-capacity-header">
          <div>
            <span className="project-setup-eyebrow">Live Sessions</span>
            <h2 id="runtime-capacity-title">
              {targetLimit === null
                ? "Choose a session to close"
                : `Lower the limit to ${targetLimit}`}
            </h2>
            <p id="runtime-capacity-description">
              {targetLimit === null
                ? "CNERD will keep every other session running. Close one idle session to continue."
                : `Close ${closuresNeeded} idle session${closuresNeeded === 1 ? "" : "s"} before the new limit can be saved.`}
            </p>
          </div>
          <button
            className="icon-button"
            type="button"
            onClick={onClose}
            disabled={busySessionId !== null}
            aria-label="Cancel session management"
          >
            <X size={17} />
          </button>
        </header>

        {error && (
          <div className="runtime-capacity-error" role="alert">
            <AlertCircle size={16} aria-hidden="true" />
            <span>{error}</span>
          </div>
        )}

        <div className="runtime-capacity-list" role="list">
          {capacity.liveSessions.map((session) => {
            const project = projects.find(
              (candidate) => candidate.id === session.projectId,
            );
            const closeable = session.state === "ready";
            const busy = busySessionId === session.sessionId;
            return (
              <article
                className="runtime-capacity-row"
                key={session.sessionId}
                role="listitem"
              >
                <span
                  className={`runtime-state-dot is-${session.state}`}
                  aria-hidden="true"
                />
                <div className="runtime-capacity-copy">
                  <strong>{project?.name ?? "Unknown project"}</strong>
                  <span>
                    {STATE_LABELS[session.state] ?? session.state} · Active{" "}
                    {shortDate(session.lastActivityAt)}
                  </span>
                </div>
                {closeable ? (
                  <button
                    className="button button-danger"
                    type="button"
                    disabled={busySessionId !== null}
                    onClick={() => onCloseSession(session)}
                  >
                    {busy ? <LoaderCircle className="spin" size={15} /> : null}
                    Close Session
                  </button>
                ) : (
                  <button
                    className="button button-secondary"
                    type="button"
                    disabled={busySessionId !== null}
                    onClick={() => onViewSession(session)}
                  >
                    View Session
                  </button>
                )}
              </article>
            );
          })}
        </div>

        <footer className="runtime-capacity-footer">
          <span>
            {capacity.liveSessions.length}/{capacity.maxLiveSessions} live
          </span>
          <button
            className="button button-secondary"
            type="button"
            onClick={onClose}
            disabled={busySessionId !== null}
          >
            Cancel
          </button>
        </footer>
      </section>
    </div>
  );
}
