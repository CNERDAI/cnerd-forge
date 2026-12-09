import { useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import {
  AlertTriangle,
  Bot,
  Clipboard,
  Clock3,
  ExternalLink,
  FileText,
  FolderInput,
  LoaderCircle,
  RefreshCw,
  RotateCcw,
  Search,
} from "lucide-react";
import type {
  AskCodexHistoryEntry,
  AskCodexHistorySummary,
} from "../modules/core/types";
import { shortDate } from "../modules/core/format";
import { DefinitionProposalDiff } from "./DefinitionProposalDiff";

interface AskCodexHistoryViewProps {
  entries: AskCodexHistorySummary[];
  destinationProjects?: { id: string; name: string }[];
  onMove?: (
    entry: AskCodexHistorySummary,
    projectId: string,
  ) => Promise<AskCodexHistoryEntry>;
  busy: boolean;
  error: string | null;
  activeProjectId: string;
  onRefresh: () => Promise<void>;
  onLoadEntry: (historyId: string) => Promise<AskCodexHistoryEntry>;
  onAskAgain: (entry: AskCodexHistoryEntry) => Promise<void>;
  onOpenRun: (entry: AskCodexHistoryEntry) => Promise<void>;
}

export function AskCodexHistoryView({
  entries,
  destinationProjects = [],
  onMove,
  busy,
  error,
  activeProjectId,
  onRefresh,
  onLoadEntry,
  onAskAgain,
  onOpenRun,
}: AskCodexHistoryViewProps) {
  const pointerDrag = useRef<{
    id: number;
    x: number;
    y: number;
    moved: boolean;
  } | null>(null);
  const [movingEntry, setMovingEntry] = useState<AskCodexHistorySummary | null>(
    null,
  );
  const [moveBusy, setMoveBusy] = useState(false);
  const [moveError, setMoveError] = useState<string | null>(null);
  const [dropProjectId, setDropProjectId] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [projectFilter, setProjectFilter] = useState("all");
  const [stateFilter, setStateFilter] = useState("all");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<AskCodexHistoryEntry | null>(null);
  const [detailBusy, setDetailBusy] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [actionBusy, setActionBusy] = useState<"again" | "run" | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const projects = useMemo(
    () =>
      Array.from(
        new Map(entries.map((entry) => [entry.projectId, entry.projectName])),
      ).sort((left, right) => left[1].localeCompare(right[1])),
    [entries],
  );
  const filteredEntries = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    return entries.filter((entry) => {
      if (projectFilter !== "all" && entry.projectId !== projectFilter) {
        return false;
      }
      if (stateFilter !== "all" && entry.state !== stateFilter) return false;
      if (!needle) return true;
      return [
        entry.question,
        entry.projectName,
        entry.targetName,
        entry.targetPath ?? "",
        targetKindLabel(entry.targetKind),
      ].some((value) => value.toLocaleLowerCase().includes(needle));
    });
  }, [entries, projectFilter, query, stateFilter]);

  useEffect(() => {
    setSelectedId((current) =>
      filteredEntries.some((entry) => entry.id === current)
        ? current
        : (filteredEntries[0]?.id ?? null),
    );
  }, [filteredEntries]);

  useEffect(() => {
    if (!selectedId) {
      setDetail(null);
      setDetailError(null);
      return;
    }
    let disposed = false;
    setDetailBusy(true);
    setDetailError(null);
    setNotice(null);
    void onLoadEntry(selectedId)
      .then((entry) => {
        if (!disposed) setDetail(entry);
      })
      .catch((loadError) => {
        if (!disposed) setDetailError(localErrorMessage(loadError));
      })
      .finally(() => {
        if (!disposed) setDetailBusy(false);
      });
    return () => {
      disposed = true;
    };
  }, [onLoadEntry, selectedId]);

  async function moveTo(projectId: string) {
    if (!movingEntry || !onMove || moveBusy) return;
    setMoveBusy(true);
    setMoveError(null);
    try {
      const moved = await onMove(movingEntry, projectId);
      setDetail(moved);
      setSelectedId(moved.id);
      setProjectFilter("all");
      setMovingEntry(null);
      setNotice(`Discussion moved to ${moved.projectName}.`);
    } catch (error) {
      setMoveError(localErrorMessage(error));
    } finally {
      setMoveBusy(false);
      setDropProjectId(null);
    }
  }

  async function copyQuestion() {
    if (!detail) return;
    try {
      await navigator.clipboard.writeText(detail.question);
      setNotice("Question copied.");
    } catch (copyError) {
      setNotice(`Could not copy the question: ${localErrorMessage(copyError)}`);
    }
  }

  async function runAction(action: "again" | "run") {
    if (!detail) return;
    setActionBusy(action);
    setDetailError(null);
    try {
      if (action === "again") await onAskAgain(detail);
      else await onOpenRun(detail);
    } catch (actionError) {
      setDetailError(localErrorMessage(actionError));
    } finally {
      setActionBusy(null);
    }
  }

  return (
    <section className="ask-history" aria-labelledby="ask-history-title">
      <header className="ask-history-heading">
        <div>
          <h3 id="ask-history-title">Ask Codex History</h3>
          <p>
            Find the exact questions used to improve agents and skills across
            every project.
          </p>
        </div>
        <button
          className="button button-secondary"
          type="button"
          onClick={() => void onRefresh()}
          disabled={busy}
        >
          <RefreshCw className={busy ? "is-spinning" : undefined} size={14} />
          Refresh
        </button>
      </header>

      {movingEntry && (
        <section
          className="ask-history-move"
          aria-label="Move discussion to project"
          aria-busy={moveBusy}
        >
          <div className="ask-history-heading">
            <div>
              <strong>Move discussion to project</strong>
              <p>
                Choose a project or drop the discussion onto it. Its saved
                history moves with it.
              </p>
            </div>
            <button
              type="button"
              className="button button-secondary"
              disabled={moveBusy}
              onClick={() => {
                setMovingEntry(null);
                setMoveError(null);
              }}
            >
              Cancel
            </button>
          </div>
          <div className="ask-history-destinations">
            {destinationProjects
              .filter((project) => project.id !== movingEntry.projectId)
              .map((project) => (
                <button
                  key={project.id}
                  data-history-destination={project.id}
                  type="button"
                  className={`button button-secondary${dropProjectId === project.id ? " is-drop-target" : ""}`}
                  disabled={moveBusy}
                  onClick={() => void moveTo(project.id)}
                  onDragOver={(event) => {
                    if (
                      event.dataTransfer.types.includes(
                        "application/x-cnerd-history",
                      )
                    ) {
                      event.preventDefault();
                      event.dataTransfer.dropEffect = "move";
                      setDropProjectId(project.id);
                    }
                  }}
                  onDragLeave={() => setDropProjectId(null)}
                  onDrop={(event) => {
                    event.preventDefault();
                    if (
                      event.dataTransfer.getData(
                        "application/x-cnerd-history",
                      ) === movingEntry.id
                    )
                      void moveTo(project.id);
                  }}
                >
                  <FolderInput size={14} />
                  {project.name}
                </button>
              ))}
          </div>
          {destinationProjects.filter(
            (project) => project.id !== movingEntry.projectId,
          ).length === 0 && (
            <p>
              No other projects are available. Add the destination project
              first.
            </p>
          )}
          {moveBusy && <p role="status">Moving discussion…</p>}
          {moveError && (
            <p className="inline-error" role="alert">
              {moveError}
            </p>
          )}
        </section>
      )}

      <div className="ask-history-toolbar">
        <label className="ask-history-search">
          <Search size={15} aria-hidden="true" />
          <span className="sr-only">Search Ask Codex history</span>
          <input
            type="search"
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
            placeholder="Search questions, projects, agents, or skills"
          />
        </label>
        <label>
          <span>Project</span>
          <select
            value={projectFilter}
            onChange={(event) => setProjectFilter(event.currentTarget.value)}
          >
            <option value="all">All projects</option>
            {projects.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
                {id === activeProjectId ? " (current)" : ""}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>Result</span>
          <select
            value={stateFilter}
            onChange={(event) => setStateFilter(event.currentTarget.value)}
          >
            <option value="all">All results</option>
            <option value="used">Used</option>
            <option value="rejected">Rejected</option>
            <option value="proposed">Proposal ready</option>
            <option value="failed">Failed</option>
            <option value="running">Running</option>
          </select>
        </label>
        <span className="ask-history-result-count" role="status">
          {filteredEntries.length}{" "}
          {filteredEntries.length === 1 ? "question" : "questions"}
        </span>
      </div>

      {error ? (
        <div className="ask-history-empty is-error" role="alert">
          <AlertTriangle size={18} />
          <div>
            <strong>History could not be loaded</strong>
            <span>{error}</span>
          </div>
        </div>
      ) : busy && entries.length === 0 ? (
        <div className="ask-history-empty" role="status">
          <LoaderCircle className="is-spinning" size={18} />
          <span>Loading Ask Codex history…</span>
        </div>
      ) : filteredEntries.length === 0 ? (
        <div className="ask-history-empty">
          <Clock3 size={19} />
          <div>
            <strong>
              {entries.length === 0
                ? "No questions yet"
                : "No matching questions"}
            </strong>
            <span>
              {entries.length === 0
                ? "Questions will appear here as soon as you use Ask Codex."
                : "Try a different search or filter."}
            </span>
          </div>
        </div>
      ) : (
        <div className="ask-history-layout">
          <ol className="ask-history-list" aria-label="Ask Codex questions">
            {filteredEntries.map((entry) => (
              <li key={entry.id}>
                <button
                  type="button"
                  className={entry.id === selectedId ? "is-active" : undefined}
                  data-movable={Boolean(
                    onMove &&
                    entry.targetKind === "agent-team-pack" &&
                    entry.state !== "running" &&
                    !moveBusy,
                  )}
                  onPointerDown={(event) => {
                    if (
                      !onMove ||
                      entry.targetKind !== "agent-team-pack" ||
                      entry.state === "running" ||
                      moveBusy ||
                      event.button !== 0
                    )
                      return;
                    pointerDrag.current = {
                      id: event.pointerId,
                      x: event.clientX,
                      y: event.clientY,
                      moved: false,
                    };
                    event.currentTarget.setPointerCapture(event.pointerId);
                  }}
                  onPointerMove={(event) => {
                    const drag = pointerDrag.current;
                    if (!drag || drag.id !== event.pointerId) return;
                    if (
                      !drag.moved &&
                      Math.hypot(
                        event.clientX - drag.x,
                        event.clientY - drag.y,
                      ) > 8
                    ) {
                      drag.moved = true;
                      flushSync(() => setMovingEntry(entry));
                      setMoveError(null);
                    }
                    if (drag.moved) {
                      const target = document
                        .elementFromPoint(event.clientX, event.clientY)
                        ?.closest<HTMLElement>("[data-history-destination]");
                      setDropProjectId(
                        target?.dataset.historyDestination ?? null,
                      );
                    }
                  }}
                  onPointerUp={(event) => {
                    const drag = pointerDrag.current;
                    if (!drag || drag.id !== event.pointerId) return;
                    event.currentTarget.releasePointerCapture(event.pointerId);
                    if (drag.moved) {
                      const target = document
                        .elementFromPoint(event.clientX, event.clientY)
                        ?.closest<HTMLElement>("[data-history-destination]");
                      if (target?.dataset.historyDestination)
                        void moveTo(target.dataset.historyDestination);
                    }
                    setDropProjectId(null);
                  }}
                  onPointerCancel={() => {
                    pointerDrag.current = null;
                    setDropProjectId(null);
                  }}
                  onDragStart={(event) => {
                    event.dataTransfer.setData(
                      "application/x-cnerd-history",
                      entry.id,
                    );
                    event.dataTransfer.effectAllowed = "move";
                    setMovingEntry(entry);
                    setMoveError(null);
                  }}
                  onClick={() => {
                    if (!pointerDrag.current?.moved) setSelectedId(entry.id);
                    pointerDrag.current = null;
                  }}
                >
                  <span className="ask-history-item-icon">
                    {entry.targetKind === "session-profile" ? (
                      <Bot size={15} />
                    ) : (
                      <FileText size={15} />
                    )}
                  </span>
                  <span className="ask-history-item-copy">
                    <strong>{entry.question}</strong>
                    <span>
                      {entry.targetName} · {entry.projectName}
                    </span>
                    <small>
                      {shortDate(entry.createdAt)} ·{" "}
                      {historyStateLabel(entry.state)}
                    </small>
                  </span>
                </button>
              </li>
            ))}
          </ol>

          <article className="ask-history-detail" aria-live="polite">
            {detailBusy ? (
              <div className="ask-history-empty" role="status">
                <LoaderCircle className="is-spinning" size={18} />
                <span>Loading question details…</span>
              </div>
            ) : detailError ? (
              <div className="ask-history-empty is-error" role="alert">
                <AlertTriangle size={18} />
                <span>{detailError}</span>
              </div>
            ) : detail ? (
              <>
                <header className="ask-history-detail-heading">
                  <div>
                    <span>Question asked</span>
                    <h4>{detail.question}</h4>
                  </div>
                  <span className={`ask-history-state is-${detail.state}`}>
                    {historyStateLabel(detail.state)}
                  </span>
                </header>

                <dl className="ask-history-metadata">
                  <div>
                    <dt>Target</dt>
                    <dd>{detail.targetName}</dd>
                  </div>
                  <div>
                    <dt>Type</dt>
                    <dd>{targetKindLabel(detail.targetKind)}</dd>
                  </div>
                  <div>
                    <dt>Project</dt>
                    <dd>{detail.projectName}</dd>
                  </div>
                  <div>
                    <dt>Asked</dt>
                    <dd>{longDate(detail.createdAt)}</dd>
                  </div>
                  {detail.targetPath && (
                    <div className="is-wide">
                      <dt>File</dt>
                      <dd title={detail.targetPath}>{detail.targetPath}</dd>
                    </div>
                  )}
                </dl>

                <div className="ask-history-actions">
                  <button
                    className="button button-primary"
                    type="button"
                    onClick={() => void runAction("again")}
                    disabled={actionBusy !== null}
                  >
                    {actionBusy === "again" ? (
                      <LoaderCircle className="is-spinning" size={14} />
                    ) : (
                      <RotateCcw size={14} />
                    )}
                    Ask again
                  </button>
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={() => void copyQuestion()}
                  >
                    <Clipboard size={14} />
                    Copy question
                  </button>
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={() => void runAction("run")}
                    disabled={
                      !detail.sessionId || !detail.runId || actionBusy !== null
                    }
                    title={
                      detail.sessionId && detail.runId
                        ? "Open the original Builder session"
                        : "The original run is no longer available"
                    }
                  >
                    {actionBusy === "run" ? (
                      <LoaderCircle className="is-spinning" size={14} />
                    ) : (
                      <ExternalLink size={14} />
                    )}
                    View original run
                  </button>
                  {onMove && detail.targetKind === "agent-team-pack" && (
                    <button
                      type="button"
                      className="button button-secondary"
                      disabled={
                        detail.state === "running" ||
                        moveBusy ||
                        actionBusy !== null
                      }
                      onClick={() => {
                        setMovingEntry(
                          entries.find((entry) => entry.id === detail.id) ??
                            detail,
                        );
                        setMoveError(null);
                      }}
                    >
                      <FolderInput size={14} /> Move to project…
                    </button>
                  )}
                  {notice && <span role="status">{notice}</span>}
                </div>

                {detail.errorSummary && (
                  <div className="ask-history-failure" role="note">
                    <AlertTriangle size={15} />
                    <div>
                      <strong>Proposal did not complete</strong>
                      <span>{detail.errorSummary}</span>
                    </div>
                  </div>
                )}

                {detail.proposedInstructions !== null && (
                  <section
                    className="ask-history-proposal"
                    aria-label="Saved proposal"
                  >
                    <div className="ask-history-section-heading">
                      <div>
                        <span>Saved proposal</span>
                        <strong>
                          {detail.proposedName || detail.targetName}
                        </strong>
                      </div>
                      {detail.rationale && <p>{detail.rationale}</p>}
                    </div>
                    {detail.targetKind === "session-profile" &&
                      (detail.baseName !== detail.proposedName ||
                        detail.baseDescription !==
                          detail.proposedDescription) && (
                        <div className="ask-history-identity-change">
                          <div>
                            <span>Original identity</span>
                            <strong>
                              {detail.baseName || "Untitled agent"}
                            </strong>
                            <p>{detail.baseDescription || "No description"}</p>
                          </div>
                          <div>
                            <span>Proposed identity</span>
                            <strong>
                              {detail.proposedName || "Untitled agent"}
                            </strong>
                            <p>
                              {detail.proposedDescription || "No description"}
                            </p>
                          </div>
                        </div>
                      )}
                    {detail.targetKind === "agent-team-pack" ? (
                      <TeamPackHistorySummary
                        json={detail.proposedInstructions}
                      />
                    ) : (
                      <DefinitionProposalDiff
                        current={detail.baseInstructions}
                        proposed={detail.proposedInstructions}
                        fileName={detail.targetPath ?? detail.targetName}
                      />
                    )}
                  </section>
                )}
              </>
            ) : null}
          </article>
        </div>
      )}
    </section>
  );
}

function historyStateLabel(state: string) {
  if (state === "used") return "Used";
  if (state === "rejected") return "Rejected";
  if (state === "proposed") return "Proposal ready";
  if (state === "failed") return "Failed";
  if (state === "cancelled") return "Cancelled";
  if (state === "running") return "Running";
  return state;
}

function targetKindLabel(kind: string) {
  if (kind === "session-profile") return "Session agent";
  if (kind === "creator-prompt") return "Agent creator prompt";
  if (kind === "project-agent") return "Project agent";
  if (kind === "project-skill") return "Project skill";
  if (kind === "agent-team-pack") return "Agent Team Pack";
  return kind;
}

function TeamPackHistorySummary({ json }: { json: string }) {
  try {
    const pack = JSON.parse(json) as {
      packVersion?: string;
      category?: string;
      team?: {
        name?: string;
        purpose?: string;
        members?: unknown[];
        sharedSkillKeys?: unknown[];
        bundledSkillIds?: unknown[];
      };
      agents?: unknown[];
      skills?: unknown[];
    };
    return (
      <div className="ask-history-team-pack-summary">
        <strong>{pack.team?.name ?? "Agent Team Pack"}</strong>
        <span>
          {pack.category ?? "Custom"} · v{pack.packVersion ?? "1.0.0"}
        </span>
        <p>
          {pack.team?.purpose ?? "Portable supervised Agent Team proposal."}
        </p>
        <small>
          {pack.agents?.length ?? 0} agents ·{" "}
          {(pack.skills?.length ?? 0) +
            (pack.team?.bundledSkillIds?.length ?? 0)}{" "}
          shared skills · ready for review
        </small>
      </div>
    );
  } catch {
    return (
      <p className="inline-warning">
        The saved Team Pack proposal is unavailable for preview. Ask again to
        regenerate it.
      </p>
    );
  }
}

function longDate(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "Unknown time";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}

function localErrorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}
