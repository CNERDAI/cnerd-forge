import {
  BookOpenText,
  FileCode2,
  LoaderCircle,
  RefreshCw,
  ScanSearch,
  TriangleAlert,
} from "lucide-react";
import type { ContextSelection } from "../modules/core/types";
import { compactNumber } from "../modules/telemetry/format";
import { InspectorSection } from "./InspectorSection";

interface ContextPanelProps {
  selection: ContextSelection | null;
  busy: boolean;
  error: string | null;
  isAudit: boolean;
  hasTaskPrompt: boolean;
  historyMissing: boolean;
  decisionCount: number;
  refreshDisabled: boolean;
  expanded: boolean;
  onManageDecisions: () => void;
  onRefresh: () => void;
  onToggle: () => void;
}

export function ContextPanel({
  selection,
  busy,
  error,
  isAudit,
  hasTaskPrompt,
  historyMissing,
  decisionCount,
  refreshDisabled,
  expanded,
  onManageDecisions,
  onRefresh,
  onToggle,
}: ContextPanelProps) {
  return (
    <InspectorSection
      id="inspector-context"
      label="Context"
      icon={<ScanSearch size={16} aria-hidden="true" />}
      expanded={expanded}
      className="context-section"
      onToggle={onToggle}
      trailing={
        <div className="context-heading-actions">
          <button
            className="context-decisions-button"
            type="button"
            onClick={onManageDecisions}
            disabled={refreshDisabled}
            aria-label={`Manage project decisions, ${decisionCount} active`}
          >
            <BookOpenText size={13} />
            Decisions
            <span>{decisionCount}</span>
          </button>
          <button
            className="icon-button context-refresh"
            type="button"
            onClick={onRefresh}
            disabled={refreshDisabled || busy || isAudit}
            aria-label="Reindex project context"
            title={
              isAudit
                ? "Historical run context cannot be changed"
                : "Reindex project context"
            }
          >
            <RefreshCw className={busy ? "is-spinning" : undefined} size={14} />
          </button>
        </div>
      }
    >
      <div className="context-body" aria-live="polite">
        {error ? (
          <div className="context-message is-error" role="alert">
            <TriangleAlert size={15} aria-hidden="true" />
            <span>{error}</span>
          </div>
        ) : !selection ? (
          <div className="context-message">
            <LoaderCircle
              className="is-spinning"
              size={15}
              aria-hidden="true"
            />
            <span>Indexing project files…</span>
          </div>
        ) : (
          <>
            <div className="context-summary">
              <span>
                {compactNumber(selection.candidateFiles)} files · index{" "}
                {selection.indexRevision.slice(0, 8)}
              </span>
              <strong>
                {isAudit ? "Used for run" : busy ? "Selecting…" : "Ready"}
              </strong>
            </div>

            {historyMissing ? (
              <div className="context-message context-idle-copy">
                <ScanSearch size={15} aria-hidden="true" />
                <span>
                  This run predates ContextGuard; no selection audit was
                  recorded.
                </span>
              </div>
            ) : hasTaskPrompt ? (
              <div className="context-selection-groups">
                {selection.selectedDecisions.length > 0 && (
                  <section
                    className="context-decision-preview"
                    aria-label="Selected project decisions"
                  >
                    <h3>
                      Project decisions
                      <span>{selection.selectedDecisions.length}</span>
                    </h3>
                    <ul>
                      {selection.selectedDecisions.map((decision) => (
                        <li key={decision.id} title={decision.summary}>
                          <span>{decision.category}</span>
                          <div>
                            <p>{decision.summary}</p>
                            <small>{decision.reasons.join(" · ")}</small>
                          </div>
                        </li>
                      ))}
                    </ul>
                  </section>
                )}
                {selection.selectedFiles.length > 0 ? (
                  <ol className="context-file-list">
                    {selection.selectedFiles.map((file) => (
                      <li key={file.path} title={file.path}>
                        <FileCode2 size={13} aria-hidden="true" />
                        <span>
                          <strong>{file.path}</strong>
                          <small>{file.reasons.join(" · ")}</small>
                        </span>
                        <em>{file.score}</em>
                      </li>
                    ))}
                  </ol>
                ) : (
                  <div className="context-message">
                    <ScanSearch size={15} aria-hidden="true" />
                    <span>No file matched the current task terms.</span>
                  </div>
                )}
              </div>
            ) : (
              <div className="context-message context-idle-copy">
                <ScanSearch size={15} aria-hidden="true" />
                <span>Type a task to preview its initial file focus.</span>
              </div>
            )}

            {hasTaskPrompt && !historyMissing && (
              <div className="context-metrics">
                <span>
                  {selection.selectedFiles.length} files ·{" "}
                  {selection.selectedDecisions.length} decisions ·{" "}
                  {formatBytes(selection.selectedBytes)}
                </span>
                {selection.fileLimit > 0 && selection.tokenBudget > 0 && (
                  <span className="context-budget-line">
                    Profile cap: {selection.fileLimit} files ·{" "}
                    {compactNumber(selection.tokenBudget)} tokens
                  </span>
                )}
              </div>
            )}
            {selection.budgetLimited && (
              <div className="context-truncated">
                Selection was bounded by the active agent profile.
              </div>
            )}
            {selection.truncated && (
              <div className="context-truncated">
                Index capped at 10,000 files.
              </div>
            )}
          </>
        )}
      </div>
    </InspectorSection>
  );
}

function formatBytes(bytes: number): string {
  if (bytes < 1_024) return `${bytes} B`;
  if (bytes < 1_048_576)
    return `${(bytes / 1_024).toFixed(bytes < 10_240 ? 1 : 0)} KB`;
  return `${(bytes / 1_048_576).toFixed(1)} MB`;
}
