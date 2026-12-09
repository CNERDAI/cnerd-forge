import { useModalFocus } from "./useModalFocus";
import { useEffect, useState } from "react";
import {
  AlertTriangle,
  Archive,
  Download,
  LoaderCircle,
  Trash2,
  X,
} from "lucide-react";
import type { ProjectStorageSummary } from "../modules/core/types";
import { formatBytes } from "../modules/core/format";

interface ProjectRemovalDialogProps {
  summary: ProjectStorageSummary | null;
  loading: boolean;
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onDetach: () => void;
  onExportAndDelete: () => void;
  onDelete: () => void;
}

export function ProjectRemovalDialog({
  summary,
  loading,
  busy,
  error,
  onClose,
  onDetach,
  onExportAndDelete,
  onDelete,
}: ProjectRemovalDialogProps) {
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [confirmation, setConfirmation] = useState("");

  useEffect(() => {
    setConfirmDelete(false);
    setConfirmation("");
  }, [summary?.project.id]);

  const dialogRef = useModalFocus(onClose, busy);

  const project = summary?.project;
  const detached = Boolean(summary?.detachedAt);
  const normalizedConfirmation = confirmation.trim().toLowerCase();
  const normalizedProjectName = project?.name.trim().toLowerCase() ?? "";
  const confirmed =
    normalizedConfirmation.length > 0 &&
    normalizedConfirmation === normalizedProjectName;
  const confirmationMismatch = confirmation.length > 0 && !confirmed;

  return (
    <div
      className="dialog-backdrop project-removal-backdrop"
      role="presentation"
    >
      <section
        className="project-removal-dialog"
        ref={dialogRef}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-labelledby="project-removal-title"
        aria-describedby="project-removal-description"
      >
        <header className="project-removal-header">
          <div>
            <span className="project-setup-eyebrow">Project Storage</span>
            <h2 id="project-removal-title">
              {detached ? "Manage stored project data" : "Remove project"}
            </h2>
            <p id="project-removal-description">
              {project
                ? `${project.name}'s source folder will not be deleted.`
                : "Review what CNERD will retain or permanently remove."}
            </p>
          </div>
          <button
            className="icon-button"
            type="button"
            onClick={onClose}
            disabled={busy}
            aria-label="Close project storage dialog"
          >
            <X size={17} />
          </button>
        </header>

        <div className="project-removal-body">
          {loading || !summary ? (
            <div className="project-removal-loading" aria-live="polite">
              <LoaderCircle className="spin" size={18} />
              Measuring saved project history…
            </div>
          ) : (
            <>
              <section
                className="project-removal-summary"
                aria-label="Stored project data"
              >
                <strong>{summary.project.name}</strong>
                <span title={summary.project.workspacePath}>
                  {summary.project.workspacePath}
                </span>
                <dl>
                  <div>
                    <dt>Sessions</dt>
                    <dd>{summary.sessionCount}</dd>
                  </div>
                  <div>
                    <dt>Runs</dt>
                    <dd>{summary.runCount}</dd>
                  </div>
                  <div>
                    <dt>Decisions</dt>
                    <dd>{summary.decisionCount}</dd>
                  </div>
                  <div>
                    <dt>Estimated storage</dt>
                    <dd>{formatBytes(summary.estimatedStorageBytes)}</dd>
                  </div>
                </dl>
              </section>

              {!confirmDelete ? (
                <div className="project-removal-options">
                  {!detached && (
                    <article className="project-removal-option is-recommended">
                      <Archive size={18} aria-hidden="true" />
                      <div>
                        <strong>Detach and keep history</strong>
                        <p>
                          Hide the project from the sidebar and keep its history
                          visible under Detached Projects. Active schedules will
                          be paused. Portable analysis files remain with the
                          project folder for later reattachment.
                        </p>
                      </div>
                      <button
                        className="button button-primary"
                        type="button"
                        disabled={busy}
                        onClick={onDetach}
                      >
                        {busy ? (
                          <LoaderCircle className="spin" size={15} />
                        ) : null}
                        Detach Project
                      </button>
                    </article>
                  )}

                  <article className="project-removal-option">
                    <Download size={18} aria-hidden="true" />
                    <div>
                      <strong>Export history, then delete</strong>
                      <p>
                        Save a portable CNERD history archive. Local data is
                        deleted only after the export succeeds.
                      </p>
                    </div>
                    <button
                      className="button button-secondary"
                      type="button"
                      disabled={busy}
                      onClick={onExportAndDelete}
                    >
                      Export &amp; Delete…
                    </button>
                  </article>

                  <article className="project-removal-option is-danger">
                    <Trash2 size={18} aria-hidden="true" />
                    <div>
                      <strong>Delete CNERD history permanently</strong>
                      <p>
                        Remove sessions, runs, decisions, workflows, schedules,
                        usage, and project-specific links from this
                        installation. Verified portable files remain in the
                        project folder. This cannot be undone.
                      </p>
                    </div>
                    <button
                      className="button button-danger"
                      type="button"
                      disabled={busy}
                      onClick={() => setConfirmDelete(true)}
                    >
                      Delete Permanently…
                    </button>
                  </article>
                </div>
              ) : (
                <section className="project-removal-confirm" role="alert">
                  <AlertTriangle size={20} aria-hidden="true" />
                  <div>
                    <strong>
                      Delete all CNERD data for {summary.project.name}?
                    </strong>
                    <p>
                      The source folder stays in place. Type the project name to
                      confirm permanent database deletion. Capitalization does
                      not matter.
                    </p>
                    <label>
                      Project name
                      <input
                        type="text"
                        value={confirmation}
                        onChange={(event) =>
                          setConfirmation(event.currentTarget.value)
                        }
                        autoFocus
                        autoCapitalize="off"
                        autoCorrect="off"
                        spellCheck={false}
                        aria-describedby={
                          confirmationMismatch
                            ? "project-removal-confirmation-error"
                            : undefined
                        }
                        aria-invalid={confirmationMismatch}
                        disabled={busy}
                      />
                    </label>
                    {confirmationMismatch && (
                      <small
                        id="project-removal-confirmation-error"
                        className="project-removal-confirmation-error"
                        role="status"
                      >
                        Enter {summary.project.name} to enable permanent
                        deletion.
                      </small>
                    )}
                    <div className="project-removal-confirm-actions">
                      <button
                        className="button button-secondary"
                        type="button"
                        disabled={busy}
                        onClick={() => {
                          setConfirmDelete(false);
                          setConfirmation("");
                        }}
                      >
                        Go Back
                      </button>
                      <button
                        className="button button-danger"
                        type="button"
                        disabled={busy || !confirmed}
                        onClick={onDelete}
                      >
                        {busy ? (
                          <LoaderCircle className="spin" size={15} />
                        ) : null}
                        Delete CNERD Data
                      </button>
                    </div>
                  </div>
                </section>
              )}
            </>
          )}

          {error && (
            <p className="project-removal-error" role="alert">
              {error}
            </p>
          )}
        </div>

        <footer className="project-removal-footer">
          <span>No project files are changed by these actions.</span>
          <button
            className="button button-secondary"
            type="button"
            onClick={onClose}
            disabled={busy}
          >
            Cancel
          </button>
        </footer>
      </section>
    </div>
  );
}
