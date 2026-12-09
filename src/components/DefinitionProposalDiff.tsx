import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, ChevronUp } from "lucide-react";
import {
  buildTextDiff,
  type SideBySideDiffRow,
  type TextDiffLine,
} from "../modules/core/text-diff";

type DiffView = "unified" | "split" | "files";

interface DefinitionProposalDiffProps {
  current: string;
  proposed: string;
  fileName: string;
}

interface InlineChange {
  prefix: string;
  changed: string;
  suffix: string;
}

interface CollapsedDiffRow {
  kind: "collapsed";
  key: string;
  count: number;
}

type UnifiedDiffRow = TextDiffLine | CollapsedDiffRow;

export function DefinitionProposalDiff({
  current,
  proposed,
  fileName,
}: DefinitionProposalDiffProps) {
  const [view, setView] = useState<DiffView>("unified");
  const [activeChange, setActiveChange] = useState(0);
  const viewportRef = useRef<HTMLDivElement>(null);
  const diff = useMemo(
    () => buildTextDiff(current, proposed),
    [current, proposed],
  );
  const unifiedRows = useMemo(
    () => collapseUnchangedRows(diff.lines),
    [diff.lines],
  );
  const counterparts = useMemo(
    () => buildCounterpartMaps(diff.lines),
    [diff.lines],
  );

  useEffect(() => {
    setActiveChange(0);
  }, [current, proposed]);

  function selectView(nextView: DiffView) {
    setView(nextView);
    window.requestAnimationFrame(() => scrollToChange(activeChange));
  }

  function scrollToChange(changeIndex: number) {
    const viewport = viewportRef.current;
    const target = viewport?.querySelector<HTMLElement>(
      `[data-change-index="${changeIndex}"]`,
    );
    if (!viewport || !target) return;
    const targetCenter = target.offsetTop + target.offsetHeight / 2;
    viewport.scrollTo({
      top: Math.max(0, targetCenter - viewport.clientHeight / 2),
      behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches
        ? "auto"
        : "smooth",
    });
  }

  function moveChange(direction: -1 | 1) {
    if (diff.changeCount === 0) return;
    const next =
      (activeChange + direction + diff.changeCount) % diff.changeCount;
    setActiveChange(next);
    scrollToChange(next);
  }

  return (
    <div className="proposal-diff">
      <div className="proposal-diff-toolbar">
        <div className="proposal-file-summary" title={fileName}>
          <span aria-hidden="true">M</span>
          <code>{fileName}</code>
          <small className="is-added">+{diff.addedCount}</small>
          <small className="is-removed">−{diff.removedCount}</small>
        </div>
        <div
          className="proposal-view-switcher"
          role="group"
          aria-label="Proposal comparison view"
        >
          <button
            type="button"
            className={view === "unified" ? "is-active" : undefined}
            aria-pressed={view === "unified"}
            onClick={() => selectView("unified")}
          >
            Changes
          </button>
          <button
            type="button"
            className={view === "split" ? "is-active" : undefined}
            aria-pressed={view === "split"}
            onClick={() => selectView("split")}
          >
            Side by side
          </button>
          <button
            type="button"
            className={view === "files" ? "is-active" : undefined}
            aria-pressed={view === "files"}
            onClick={() => selectView("files")}
          >
            Full files
          </button>
        </div>
        {view !== "files" && (
          <div className="proposal-change-navigation">
            <span>
              {diff.changeCount === 0
                ? "No changes"
                : `Change ${activeChange + 1} of ${diff.changeCount}`}
            </span>
            <button
              type="button"
              onClick={() => moveChange(-1)}
              disabled={diff.changeCount === 0}
              aria-label="Previous change"
              title="Previous change"
            >
              <ChevronUp size={14} />
            </button>
            <button
              type="button"
              onClick={() => moveChange(1)}
              disabled={diff.changeCount === 0}
              aria-label="Next change"
              title="Next change"
            >
              <ChevronDown size={14} />
            </button>
          </div>
        )}
      </div>

      {view === "unified" ? (
        <div
          className="proposal-diff-viewport is-unified"
          ref={viewportRef}
          aria-label={`Changes proposed for ${fileName}`}
        >
          {unifiedRows.map((row) => {
            if (row.kind === "collapsed") {
              return (
                <div className="proposal-diff-collapsed" key={row.key}>
                  <span>{row.count} unchanged lines</span>
                </div>
              );
            }
            const counterpart =
              row.kind === "delete"
                ? counterparts.afterByBeforeLine.get(row.beforeLine ?? -1)
                : row.kind === "insert"
                  ? counterparts.beforeByAfterLine.get(row.afterLine ?? -1)
                  : undefined;
            return (
              <UnifiedLine
                key={`${row.kind}-${row.beforeLine ?? "x"}-${row.afterLine ?? "x"}`}
                line={row}
                counterpart={counterpart}
                active={row.changeIndex === activeChange}
              />
            );
          })}
        </div>
      ) : view === "split" ? (
        <div
          className="proposal-diff-viewport is-split"
          ref={viewportRef}
          aria-label={`Current and proposed versions of ${fileName}`}
        >
          <div className="proposal-split-heading">
            <span>Current draft</span>
            <span>Proposed file</span>
          </div>
          {diff.sideBySideRows.map((row, index) => (
            <SplitLine
              key={`${row.before?.beforeLine ?? "x"}-${row.after?.afterLine ?? "x"}-${index}`}
              row={row}
              active={row.changeIndex === activeChange}
            />
          ))}
        </div>
      ) : (
        <div
          className="proposal-full-files"
          aria-label={`Full current and proposed versions of ${fileName}`}
        >
          <section>
            <span>Current draft</span>
            <pre>{current || "This file is empty."}</pre>
          </section>
          <section>
            <span>Proposed file</span>
            <pre>{proposed || "This file is empty."}</pre>
          </section>
        </div>
      )}
    </div>
  );
}

function UnifiedLine({
  line,
  counterpart,
  active,
}: {
  line: TextDiffLine;
  counterpart?: string;
  active: boolean;
}) {
  return (
    <div
      className={`proposal-diff-line is-${line.kind}${active ? " is-active" : ""}`}
      data-change-index={line.changeIndex ?? undefined}
    >
      <span className="proposal-line-number">{line.beforeLine ?? ""}</span>
      <span className="proposal-line-number">{line.afterLine ?? ""}</span>
      <span className="proposal-line-marker" aria-hidden="true">
        {line.kind === "delete" ? "−" : line.kind === "insert" ? "+" : ""}
      </span>
      <code>{renderChangedText(line.text, counterpart)}</code>
    </div>
  );
}

function SplitLine({
  row,
  active,
}: {
  row: SideBySideDiffRow;
  active: boolean;
}) {
  return (
    <div
      className={`proposal-split-row${active ? " is-active" : ""}`}
      data-change-index={row.changeIndex ?? undefined}
    >
      <SplitCell
        line={row.before}
        counterpart={row.after?.text}
        side="before"
      />
      <SplitCell line={row.after} counterpart={row.before?.text} side="after" />
    </div>
  );
}

function SplitCell({
  line,
  counterpart,
  side,
}: {
  line: TextDiffLine | null;
  counterpart?: string;
  side: "before" | "after";
}) {
  const kind = line?.kind ?? "empty";
  const lineNumber = side === "before" ? line?.beforeLine : line?.afterLine;
  return (
    <div className={`proposal-split-cell is-${kind}`}>
      <span className="proposal-line-number">{lineNumber ?? ""}</span>
      <span className="proposal-line-marker" aria-hidden="true">
        {kind === "delete" ? "−" : kind === "insert" ? "+" : ""}
      </span>
      <code>{line ? renderChangedText(line.text, counterpart) : ""}</code>
    </div>
  );
}

function renderChangedText(text: string, counterpart?: string) {
  if (counterpart === undefined || counterpart === text) return text || " ";
  const change = inlineChange(text, counterpart);
  return (
    <>
      {change.prefix}
      {change.changed && <mark>{change.changed}</mark>}
      {change.suffix}
    </>
  );
}

function inlineChange(text: string, counterpart: string): InlineChange {
  let prefixLength = 0;
  const maxPrefix = Math.min(text.length, counterpart.length);
  while (
    prefixLength < maxPrefix &&
    text[prefixLength] === counterpart[prefixLength]
  ) {
    prefixLength += 1;
  }

  let suffixLength = 0;
  const maxSuffix = Math.min(
    text.length - prefixLength,
    counterpart.length - prefixLength,
  );
  while (
    suffixLength < maxSuffix &&
    text[text.length - suffixLength - 1] ===
      counterpart[counterpart.length - suffixLength - 1]
  ) {
    suffixLength += 1;
  }

  return {
    prefix: text.slice(0, prefixLength),
    changed: text.slice(
      prefixLength,
      suffixLength ? text.length - suffixLength : text.length,
    ),
    suffix: suffixLength ? text.slice(text.length - suffixLength) : "",
  };
}

function collapseUnchangedRows(lines: TextDiffLine[]): UnifiedDiffRow[] {
  const rows: UnifiedDiffRow[] = [];
  let index = 0;
  const contextLines = 3;
  const collapseThreshold = contextLines * 2 + 3;

  while (index < lines.length) {
    if (lines[index].kind !== "equal") {
      rows.push(lines[index]);
      index += 1;
      continue;
    }

    const start = index;
    while (index < lines.length && lines[index].kind === "equal") index += 1;
    const count = index - start;
    if (count < collapseThreshold) {
      rows.push(...lines.slice(start, index));
      continue;
    }

    rows.push(...lines.slice(start, start + contextLines));
    rows.push({
      kind: "collapsed",
      key: `collapsed-${start}`,
      count: count - contextLines * 2,
    });
    rows.push(...lines.slice(index - contextLines, index));
  }

  return rows;
}

function buildCounterpartMaps(lines: TextDiffLine[]) {
  const beforeByAfterLine = new Map<number, string>();
  const afterByBeforeLine = new Map<number, string>();
  let index = 0;

  while (index < lines.length) {
    if (lines[index].kind === "equal") {
      index += 1;
      continue;
    }
    const changeIndex = lines[index].changeIndex;
    const deleted: TextDiffLine[] = [];
    const inserted: TextDiffLine[] = [];
    while (index < lines.length && lines[index].changeIndex === changeIndex) {
      if (lines[index].kind === "delete") deleted.push(lines[index]);
      else inserted.push(lines[index]);
      index += 1;
    }
    const pairCount = Math.min(deleted.length, inserted.length);
    for (let pairIndex = 0; pairIndex < pairCount; pairIndex += 1) {
      const beforeLine = deleted[pairIndex].beforeLine;
      const afterLine = inserted[pairIndex].afterLine;
      if (beforeLine !== null) {
        afterByBeforeLine.set(beforeLine, inserted[pairIndex].text);
      }
      if (afterLine !== null) {
        beforeByAfterLine.set(afterLine, deleted[pairIndex].text);
      }
    }
  }

  return { beforeByAfterLine, afterByBeforeLine };
}
