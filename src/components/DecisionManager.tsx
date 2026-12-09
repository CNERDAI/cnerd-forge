import { FormEvent, useEffect, useMemo, useState } from "react";
import {
  Archive,
  Check,
  LoaderCircle,
  Pencil,
  RotateCcw,
  X,
} from "lucide-react";
import type { DecisionCategory, ProjectDecision } from "../modules/core/types";

interface DecisionManagerProps {
  open: boolean;
  projectName: string;
  decisions: ProjectDecision[];
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onSave: (
    decisionId: string | null,
    category: DecisionCategory,
    summary: string,
  ) => Promise<boolean>;
  onSetState: (
    decisionId: string,
    state: "active" | "archived",
  ) => Promise<void>;
}

const CATEGORY_OPTIONS: Array<{
  value: DecisionCategory;
  label: string;
}> = [
  { value: "constraint", label: "Constraint" },
  { value: "architecture", label: "Architecture" },
  { value: "convention", label: "Convention" },
  { value: "preference", label: "Preference" },
];

export function DecisionManager({
  open,
  projectName,
  decisions,
  busy,
  error,
  onClose,
  onSave,
  onSetState,
}: DecisionManagerProps) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [category, setCategory] = useState<DecisionCategory>("constraint");
  const [summary, setSummary] = useState("");
  const activeDecisions = useMemo(
    () => decisions.filter((decision) => decision.state === "active"),
    [decisions],
  );
  const archivedDecisions = useMemo(
    () => decisions.filter((decision) => decision.state === "archived"),
    [decisions],
  );

  useEffect(() => {
    if (!open) return;
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !busy) onClose();
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [busy, onClose, open]);

  if (!open) return null;

  function resetForm() {
    setEditingId(null);
    setCategory("constraint");
    setSummary("");
  }

  function beginEditing(decision: ProjectDecision) {
    setEditingId(decision.id);
    setCategory(decision.category);
    setSummary(decision.summary);
  }

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    const saved = await onSave(editingId, category, summary);
    if (saved) resetForm();
  }

  return (
    <div
      className="dialog-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !busy) onClose();
      }}
    >
      <section
        className="decision-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="decision-dialog-title"
      >
        <header className="decision-dialog-header">
          <div>
            <h2 id="decision-dialog-title">Project decisions</h2>
            <p>
              Compact, user-authored context for future tasks in {projectName}.
            </p>
          </div>
          <button
            className="icon-button"
            type="button"
            onClick={onClose}
            disabled={busy}
            aria-label="Close project decisions"
          >
            <X size={17} />
          </button>
        </header>

        <form
          className="decision-form"
          onSubmit={(event) => void handleSubmit(event)}
        >
          <div className="decision-form-row">
            <label>
              <span>Category</span>
              <select
                value={category}
                onChange={(event) =>
                  setCategory(event.currentTarget.value as DecisionCategory)
                }
                disabled={busy}
              >
                {CATEGORY_OPTIONS.map((option) => (
                  <option key={option.value} value={option.value}>
                    {option.label}
                  </option>
                ))}
              </select>
            </label>
            <span className="decision-limit">{summary.length}/320</span>
          </div>
          <label className="decision-summary-field">
            <span>Decision</span>
            <textarea
              value={summary}
              onChange={(event) => setSummary(event.currentTarget.value)}
              placeholder="Example: Keep provider-native payloads inside adapter boundaries."
              maxLength={320}
              rows={3}
              disabled={busy}
              autoFocus
            />
          </label>
          {error && (
            <p className="decision-form-error" role="alert">
              {error}
            </p>
          )}
          <div className="decision-form-actions">
            {editingId && (
              <button
                className="button button-secondary"
                type="button"
                onClick={resetForm}
                disabled={busy}
              >
                Cancel edit
              </button>
            )}
            <button
              className="button button-primary"
              type="submit"
              disabled={busy || summary.trim().length < 3}
            >
              {busy ? (
                <LoaderCircle className="is-spinning" size={15} />
              ) : (
                <Check size={15} />
              )}
              {editingId ? "Save decision" : "Add decision"}
            </button>
          </div>
        </form>

        <div className="decision-list-scroll">
          <section
            className="decision-list-section"
            aria-label="Active project decisions"
          >
            <div className="decision-list-heading">
              <h3>Active</h3>
              <span>{activeDecisions.length}</span>
            </div>
            {activeDecisions.length ? (
              <ul className="decision-list">
                {activeDecisions.map((decision) => (
                  <DecisionRow
                    key={decision.id}
                    decision={decision}
                    busy={busy}
                    onEdit={() => beginEditing(decision)}
                    onState={() => {
                      if (editingId === decision.id) resetForm();
                      void onSetState(decision.id, "archived");
                    }}
                  />
                ))}
              </ul>
            ) : (
              <p className="decision-list-empty">
                No active decisions. Add only durable guidance the project
                should remember.
              </p>
            )}
          </section>

          {archivedDecisions.length > 0 && (
            <details className="archived-decisions">
              <summary>Archived · {archivedDecisions.length}</summary>
              <ul className="decision-list">
                {archivedDecisions.map((decision) => (
                  <DecisionRow
                    key={decision.id}
                    decision={decision}
                    busy={busy}
                    onState={() => void onSetState(decision.id, "active")}
                  />
                ))}
              </ul>
            </details>
          )}
        </div>
      </section>
    </div>
  );
}

interface DecisionRowProps {
  decision: ProjectDecision;
  busy: boolean;
  onEdit?: () => void;
  onState: () => void;
}

function DecisionRow({ decision, busy, onEdit, onState }: DecisionRowProps) {
  const archived = decision.state === "archived";
  return (
    <li className={`decision-row${archived ? " is-archived" : ""}`}>
      <div className="decision-row-copy">
        <span className="decision-category">{decision.category}</span>
        <p>{decision.summary}</p>
      </div>
      <div className="decision-row-actions">
        {onEdit && (
          <button
            className="button button-secondary decision-row-button"
            type="button"
            onClick={onEdit}
            disabled={busy}
          >
            <Pencil size={13} />
            Edit
          </button>
        )}
        <button
          className="button button-secondary decision-row-button"
          type="button"
          onClick={onState}
          disabled={busy}
        >
          {archived ? <RotateCcw size={13} /> : <Archive size={13} />}
          {archived ? "Restore" : "Archive"}
        </button>
      </div>
    </li>
  );
}
