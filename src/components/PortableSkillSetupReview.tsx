import { useEffect, useRef, useState } from "react";
import { LoaderCircle } from "lucide-react";
import { backend } from "../modules/persistence/backend";
import type { SkillSetupPreview } from "../modules/core/portable-skills";

export function PortableSkillSetupReview({
  path,
  disabled = false,
  onChange,
}: {
  path: string;
  disabled?: boolean;
  onChange: (preview: SkillSetupPreview | null) => void;
}) {
  const [preview, setPreview] = useState<SkillSetupPreview | null>(null);
  const [selected, setSelected] = useState<string[] | undefined>();
  const [revision, setRevision] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const notify = useRef(onChange);
  notify.current = onChange;
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    notify.current(null);
    backend
      .previewPortableSkills(path, selected)
      .then((result) => {
        if (cancelled) return;
        setPreview(result);
        notify.current(result);
      })
      .catch((error: unknown) => {
        if (!cancelled) setError(String(error));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [path, selected, revision]);
  return (
    <section
      className="portable-skill-review"
      aria-label="Portable project skills"
      aria-busy={loading}
    >
      <div>
        <h3>Skills that stay with your project</h3>
        <p>
          Review existing skills and connect selected skills for Codex and
          Claude Code, even when CNerd Forge is closed.
        </p>
      </div>
      {loading && (
        <p role="status">
          <LoaderCircle size={14} className="is-spinning" /> Reviewing project
          files…
        </p>
      )}
      {error && (
        <div className="workflow-error" role="alert">
          <p>{error}</p>
          <button
            className="button button-secondary"
            type="button"
            disabled={disabled || loading}
            onClick={() => setRevision((value) => value + 1)}
          >
            Retry skill review
          </button>
        </div>
      )}
      {preview && (
        <>
          <p>
            {preview.projectKind === "new"
              ? "This appears to be a new project folder."
              : "This folder contains an existing project."}{" "}
            {preview.existingGuidance.length > 0
              ? `Found ${preview.existingGuidance.join(", ")}.`
              : "No existing project instructions were found."}{" "}
            {preview.existingAgentCount > 0
              ? `${preview.existingAgentCount} existing agent definitions will be preserved.`
              : "No agents or teams will be added."}
          </p>
          <div className="portable-skill-list">
            {[...preview.skills]
              .sort(
                (a, b) =>
                  Number(b.existingPaths.length > 0) -
                  Number(a.existingPaths.length > 0),
              )
              .map((skill) => (
                <label key={skill.name} className="portable-skill-choice">
                  <input
                    type="checkbox"
                    checked={skill.selected || skill.state === "connected"}
                    disabled={
                      disabled ||
                      loading ||
                      Boolean(skill.issue) ||
                      skill.state === "connected"
                    }
                    onChange={(event) => {
                      const names = preview.skills
                        .filter((item) => item.selected)
                        .map((item) => item.name);
                      setSelected(
                        event.currentTarget.checked
                          ? [...names, skill.name]
                          : names.filter((name) => name !== skill.name),
                      );
                    }}
                  />
                  <span>
                    <strong>{skill.name}</strong>
                    <small>
                      {skill.state === "connected"
                        ? "Connected to project · Codex and Claude Code files verified"
                        : skill.issue
                          ? "Needs attention"
                          : skill.existingPaths.length
                            ? "Existing project skill · add missing tool support"
                            : skill.recommendationKind === "core"
                              ? "Recommended core skill"
                              : "Recommended for this project"}
                    </small>
                    <span>{skill.description}</span>
                    {skill.issue ? (
                      <small className="workflow-error">{skill.issue}</small>
                    ) : (
                      <details className="portable-skill-details">
                        <summary>Why this skill and which files</summary>
                        <small>{skill.reason}</small>
                        {skill.existingPaths.length > 0 && (
                          <small>
                            In project: {skill.existingPaths.join(", ")}
                          </small>
                        )}
                        {skill.selected && skill.addPaths.length > 0 && (
                          <small>Will add: {skill.addPaths.join(", ")}</small>
                        )}
                      </details>
                    )}
                  </span>
                </label>
              ))}
          </div>
          {preview.guidance.length > 0 && (
            <details className="portable-guidance-review">
              <summary>Review instruction and source changes</summary>
              <p>
                Instruction edits maintain only the marked CNerd Forge section.
                Existing text is preserved and backed up. A project-local source
                record tracks installed skill versions and supporting files.
              </p>
              {[...preview.guidance]
                .sort(
                  (a, b) =>
                    Number(a.path.startsWith(".cnerd/")) -
                    Number(b.path.startsWith(".cnerd/")),
                )
                .map((change) => (
                  <div key={change.path}>
                    <h4>
                      {change.path}
                      {change.before === change.after
                        ? " · already current"
                        : change.before
                          ? " · update"
                          : " · create"}
                    </h4>
                    <pre>{change.after}</pre>
                  </div>
                ))}
            </details>
          )}
          <p className="portable-skill-note">
            Files are checked locally. External tool discovery and behavior are
            verified separately; no token savings are assumed.
          </p>
          <button
            className="button button-secondary"
            type="button"
            disabled={disabled || loading}
            onClick={() => setRevision((value) => value + 1)}
          >
            Refresh skill review
          </button>
        </>
      )}
    </section>
  );
}

export function PortableSkillSetupDialog({
  path,
  onClose,
  onApplied,
}: {
  path: string;
  onClose: () => void;
  onApplied: () => void;
}) {
  const [preview, setPreview] = useState<SkillSetupPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);
  return (
    <div className="dialog-backdrop">
      <section
        className="decision-dialog portable-skill-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="portable-skill-title"
      >
        <header className="decision-dialog-header">
          <div>
            <h2 id="portable-skill-title">Connect project skills</h2>
            <p>{path}</p>
          </div>
        </header>
        <div className="project-attachment-body">
          <PortableSkillSetupReview
            key={revision}
            path={path}
            disabled={busy}
            onChange={setPreview}
          />
          {error && (
            <p role="alert" className="workflow-error">
              {error}
            </p>
          )}
        </div>
        <footer className="team-run-actions">
          <button
            className="button button-secondary"
            disabled={busy}
            onClick={onClose}
          >
            Cancel
          </button>
          <button
            className="button button-primary"
            disabled={busy || !preview}
            onClick={async () => {
              if (!preview) return;
              setBusy(true);
              setError(null);
              try {
                await backend.applyPortableSkills(
                  path,
                  preview.skills
                    .filter((skill) => skill.selected)
                    .map((skill) => skill.name),
                  preview.fingerprint,
                );
                onApplied();
                onClose();
              } catch (error) {
                setError(
                  `${String(error)} Completed copies are preserved; review the refreshed files before retrying.`,
                );
                setRevision((value) => value + 1);
              } finally {
                setBusy(false);
              }
            }}
          >
            {busy ? "Connecting…" : "Apply reviewed setup"}
          </button>
        </footer>
      </section>
    </div>
  );
}
