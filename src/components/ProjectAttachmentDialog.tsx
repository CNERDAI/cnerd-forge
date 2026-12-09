import {
  AlertTriangle,
  FolderHeart,
  LoaderCircle,
  RotateCcw,
} from "lucide-react";
import { useState } from "react";
import type { PortableProjectPreview } from "../modules/core/types";
import type { SkillSetupPreview } from "../modules/core/portable-skills";
import { PortableSkillSetupReview } from "./PortableSkillSetupReview";

export function ProjectAttachmentDialog({
  path,
  preview,
  busy,
  error,
  onCancel,
  onAttach,
}: {
  path: string;
  preview: PortableProjectPreview;
  busy: boolean;
  error: string | null;
  onCancel: () => void;
  onAttach: (
    restore: boolean,
    keepPortableMemory: boolean,
    skills: SkillSetupPreview,
  ) => void;
}) {
  const [skills, setSkills] = useState<SkillSetupPreview | null>(null);
  const [keepPortableMemory, setKeepPortableMemory] = useState(true);
  const visiblePath = `${path.replace(/[\\/]$/, "")}/${preview.relativePath}`;

  return (
    <div className="dialog-backdrop">
      <section
        className="decision-dialog project-attachment-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="project-attachment-title"
      >
        <header className="decision-dialog-header">
          <div>
            <span className="workflow-eyebrow">
              <FolderHeart size={13} aria-hidden="true" /> Project record
            </span>
            <h2 id="project-attachment-title">
              {preview.found
                ? preview.valid
                  ? "Restore this project"
                  : "Portable record needs review"
                : "Set up this project"}
            </h2>
            <p>{path}</p>
          </div>
        </header>

        <div className="project-attachment-body">
          <PortableSkillSetupReview
            path={path}
            disabled={busy}
            onChange={setSkills}
          />
          {!preview.found && (
            <label className="portable-memory-opt-in">
              <input
                type="checkbox"
                checked={keepPortableMemory}
                onChange={(event) =>
                  setKeepPortableMemory(event.currentTarget.checked)
                }
                disabled={busy}
              />
              <span>
                <strong>Keep CNERD analysis with this folder</strong>
                <small>
                  Recommended. Approved Project Decisions and collaborative
                  Discussion results will be stored at {visiblePath} with a
                  versioned manifest in .cnerd.
                </small>
              </span>
            </label>
          )}

          {preview.found && preview.valid && (
            <div className="portable-restore-preview">
              <RotateCcw size={20} aria-hidden="true" />
              <div>
                <strong>{preview.projectName ?? "CNERD project"}</strong>
                <span>
                  {preview.discussionCount} verified Discussion
                  {preview.discussionCount === 1 ? "" : "s"} ·{" "}
                  {preview.sessionCount} historical participant session
                  {preview.sessionCount === 1 ? "" : "s"}
                </span>
                <small>
                  Results and participant analyses restore as read-only history.
                  Original provider sessions are not claimed as resumable.
                </small>
              </div>
            </div>
          )}

          {preview.found && !preview.valid && (
            <div className="portable-record-warning" role="alert">
              <AlertTriangle size={18} aria-hidden="true" />
              <div>
                <strong>CNERD will not trust or execute this record.</strong>
                <ul>
                  {preview.issues.map((issue) => (
                    <li key={issue}>{issue}</li>
                  ))}
                </ul>
                <small>
                  You can attach the folder without restoring this record. Only
                  the skill setup reviewed above will be applied.
                </small>
              </div>
            </div>
          )}

          {error && (
            <p className="workflow-error" role="alert">
              <AlertTriangle size={14} aria-hidden="true" /> {error}
            </p>
          )}
        </div>

        <footer className="team-run-actions project-attachment-actions">
          <span>
            {preview.found && preview.valid
              ? "The project identity and every referenced artifact hash were verified."
              : "Nothing is written until you confirm."}
          </span>
          <div>
            <button
              className="button button-secondary"
              type="button"
              onClick={onCancel}
              disabled={busy}
            >
              Cancel
            </button>
            <button
              className={
                preview.valid
                  ? "button button-primary"
                  : "button button-secondary"
              }
              type="button"
              onClick={() =>
                skills &&
                onAttach(
                  preview.found && preview.valid,
                  !preview.found && keepPortableMemory,
                  skills,
                )
              }
              disabled={busy || !skills}
            >
              {busy && <LoaderCircle className="is-spinning" size={14} />}
              {preview.found && preview.valid
                ? "Restore project"
                : "Attach folder"}
            </button>
          </div>
        </footer>
      </section>
    </div>
  );
}
