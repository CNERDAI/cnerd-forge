export type TextDiffKind = "equal" | "delete" | "insert";

export interface TextDiffLine {
  kind: TextDiffKind;
  text: string;
  beforeLine: number | null;
  afterLine: number | null;
  changeIndex: number | null;
}

export interface SideBySideDiffRow {
  before: TextDiffLine | null;
  after: TextDiffLine | null;
  changeIndex: number | null;
}

export interface TextDiffResult {
  lines: TextDiffLine[];
  sideBySideRows: SideBySideDiffRow[];
  changeCount: number;
  addedCount: number;
  removedCount: number;
}

interface RawDiffLine {
  kind: TextDiffKind;
  text: string;
}

interface DiffAnchor {
  beforeIndex: number;
  afterIndex: number;
}

const LCS_FALLBACK_CELL_LIMIT = 40_000;

export function buildTextDiff(
  beforeText: string,
  afterText: string,
): TextDiffResult {
  const before = splitLines(beforeText);
  const after = splitLines(afterText);
  const raw: RawDiffLine[] = [];

  diffRange(before, after, 0, before.length, 0, after.length, raw);

  let beforeLine = 1;
  let afterLine = 1;
  let nextChangeIndex = 0;
  let activeChangeIndex: number | null = null;
  let addedCount = 0;
  let removedCount = 0;

  const lines = raw.map<TextDiffLine>((line) => {
    if (line.kind === "equal") {
      activeChangeIndex = null;
      return {
        ...line,
        beforeLine: beforeLine++,
        afterLine: afterLine++,
        changeIndex: null,
      };
    }

    if (activeChangeIndex === null) {
      activeChangeIndex = nextChangeIndex;
      nextChangeIndex += 1;
    }

    if (line.kind === "delete") {
      removedCount += 1;
      return {
        ...line,
        beforeLine: beforeLine++,
        afterLine: null,
        changeIndex: activeChangeIndex,
      };
    }

    addedCount += 1;
    return {
      ...line,
      beforeLine: null,
      afterLine: afterLine++,
      changeIndex: activeChangeIndex,
    };
  });

  return {
    lines,
    sideBySideRows: buildSideBySideRows(lines),
    changeCount: nextChangeIndex,
    addedCount,
    removedCount,
  };
}

function splitLines(text: string): string[] {
  if (!text) return [];
  return text.replace(/\r\n?/g, "\n").split("\n");
}

function diffRange(
  before: string[],
  after: string[],
  initialBeforeStart: number,
  initialBeforeEnd: number,
  initialAfterStart: number,
  initialAfterEnd: number,
  output: RawDiffLine[],
) {
  let beforeStart = initialBeforeStart;
  let beforeEnd = initialBeforeEnd;
  let afterStart = initialAfterStart;
  let afterEnd = initialAfterEnd;

  while (
    beforeStart < beforeEnd &&
    afterStart < afterEnd &&
    before[beforeStart] === after[afterStart]
  ) {
    output.push({ kind: "equal", text: before[beforeStart] });
    beforeStart += 1;
    afterStart += 1;
  }

  let suffixLength = 0;
  while (
    beforeStart < beforeEnd &&
    afterStart < afterEnd &&
    before[beforeEnd - 1] === after[afterEnd - 1]
  ) {
    beforeEnd -= 1;
    afterEnd -= 1;
    suffixLength += 1;
  }

  if (beforeStart === beforeEnd) {
    for (let index = afterStart; index < afterEnd; index += 1) {
      output.push({ kind: "insert", text: after[index] });
    }
  } else if (afterStart === afterEnd) {
    for (let index = beforeStart; index < beforeEnd; index += 1) {
      output.push({ kind: "delete", text: before[index] });
    }
  } else {
    const anchors = findPatienceAnchors(
      before,
      after,
      beforeStart,
      beforeEnd,
      afterStart,
      afterEnd,
    );

    if (anchors.length === 0) {
      diffUnanchoredRange(
        before,
        after,
        beforeStart,
        beforeEnd,
        afterStart,
        afterEnd,
        output,
      );
    } else {
      let previousBefore = beforeStart;
      let previousAfter = afterStart;

      for (const anchor of anchors) {
        diffRange(
          before,
          after,
          previousBefore,
          anchor.beforeIndex,
          previousAfter,
          anchor.afterIndex,
          output,
        );
        output.push({ kind: "equal", text: before[anchor.beforeIndex] });
        previousBefore = anchor.beforeIndex + 1;
        previousAfter = anchor.afterIndex + 1;
      }

      diffRange(
        before,
        after,
        previousBefore,
        beforeEnd,
        previousAfter,
        afterEnd,
        output,
      );
    }
  }

  for (let offset = 0; offset < suffixLength; offset += 1) {
    output.push({
      kind: "equal",
      text: before[beforeEnd + offset],
    });
  }
}

function diffUnanchoredRange(
  before: string[],
  after: string[],
  beforeStart: number,
  beforeEnd: number,
  afterStart: number,
  afterEnd: number,
  output: RawDiffLine[],
) {
  const beforeLength = beforeEnd - beforeStart;
  const afterLength = afterEnd - afterStart;

  if (beforeLength * afterLength > LCS_FALLBACK_CELL_LIMIT) {
    for (let index = beforeStart; index < beforeEnd; index += 1) {
      output.push({ kind: "delete", text: before[index] });
    }
    for (let index = afterStart; index < afterEnd; index += 1) {
      output.push({ kind: "insert", text: after[index] });
    }
    return;
  }

  const width = afterLength + 1;
  const matrix = new Uint32Array((beforeLength + 1) * width);

  for (
    let beforeOffset = beforeLength - 1;
    beforeOffset >= 0;
    beforeOffset -= 1
  ) {
    for (
      let afterOffset = afterLength - 1;
      afterOffset >= 0;
      afterOffset -= 1
    ) {
      const matrixIndex = beforeOffset * width + afterOffset;
      matrix[matrixIndex] =
        before[beforeStart + beforeOffset] === after[afterStart + afterOffset]
          ? matrix[(beforeOffset + 1) * width + afterOffset + 1] + 1
          : Math.max(
              matrix[(beforeOffset + 1) * width + afterOffset],
              matrix[beforeOffset * width + afterOffset + 1],
            );
    }
  }

  let beforeOffset = 0;
  let afterOffset = 0;
  while (beforeOffset < beforeLength && afterOffset < afterLength) {
    const beforeLine = before[beforeStart + beforeOffset];
    const afterLine = after[afterStart + afterOffset];
    if (beforeLine === afterLine) {
      output.push({ kind: "equal", text: beforeLine });
      beforeOffset += 1;
      afterOffset += 1;
    } else if (
      matrix[(beforeOffset + 1) * width + afterOffset] >=
      matrix[beforeOffset * width + afterOffset + 1]
    ) {
      output.push({ kind: "delete", text: beforeLine });
      beforeOffset += 1;
    } else {
      output.push({ kind: "insert", text: afterLine });
      afterOffset += 1;
    }
  }

  while (beforeOffset < beforeLength) {
    output.push({
      kind: "delete",
      text: before[beforeStart + beforeOffset],
    });
    beforeOffset += 1;
  }
  while (afterOffset < afterLength) {
    output.push({
      kind: "insert",
      text: after[afterStart + afterOffset],
    });
    afterOffset += 1;
  }
}

function findPatienceAnchors(
  before: string[],
  after: string[],
  beforeStart: number,
  beforeEnd: number,
  afterStart: number,
  afterEnd: number,
): DiffAnchor[] {
  const beforeOccurrences = lineOccurrences(before, beforeStart, beforeEnd);
  const afterOccurrences = lineOccurrences(after, afterStart, afterEnd);
  const candidates: DiffAnchor[] = [];

  for (const occurrence of beforeOccurrences.values()) {
    if (occurrence.count !== 1) continue;
    const afterOccurrence = afterOccurrences.get(occurrence.text);
    if (!afterOccurrence || afterOccurrence.count !== 1) continue;
    candidates.push({
      beforeIndex: occurrence.index,
      afterIndex: afterOccurrence.index,
    });
  }

  candidates.sort((left, right) => left.beforeIndex - right.beforeIndex);
  if (candidates.length < 2) return candidates;

  const tails: number[] = [];
  const previous = new Int32Array(candidates.length);
  previous.fill(-1);

  for (
    let candidateIndex = 0;
    candidateIndex < candidates.length;
    candidateIndex += 1
  ) {
    const afterIndex = candidates[candidateIndex].afterIndex;
    let low = 0;
    let high = tails.length;
    while (low < high) {
      const middle = Math.floor((low + high) / 2);
      if (candidates[tails[middle]].afterIndex < afterIndex) low = middle + 1;
      else high = middle;
    }
    if (low > 0) previous[candidateIndex] = tails[low - 1];
    tails[low] = candidateIndex;
  }

  const anchors: DiffAnchor[] = [];
  let candidateIndex = tails[tails.length - 1];
  while (candidateIndex >= 0) {
    anchors.push(candidates[candidateIndex]);
    candidateIndex = previous[candidateIndex];
  }
  return anchors.reverse();
}

function lineOccurrences(lines: string[], start: number, end: number) {
  const occurrences = new Map<
    string,
    { text: string; index: number; count: number }
  >();
  for (let index = start; index < end; index += 1) {
    const text = lines[index];
    const occurrence = occurrences.get(text);
    if (occurrence) occurrence.count += 1;
    else occurrences.set(text, { text, index, count: 1 });
  }
  return occurrences;
}

function buildSideBySideRows(lines: TextDiffLine[]): SideBySideDiffRow[] {
  const rows: SideBySideDiffRow[] = [];
  let index = 0;

  while (index < lines.length) {
    const line = lines[index];
    if (line.kind === "equal") {
      rows.push({ before: line, after: line, changeIndex: null });
      index += 1;
      continue;
    }

    const changeIndex = line.changeIndex;
    const deleted: TextDiffLine[] = [];
    const inserted: TextDiffLine[] = [];
    while (index < lines.length && lines[index].changeIndex === changeIndex) {
      if (lines[index].kind === "delete") deleted.push(lines[index]);
      else inserted.push(lines[index]);
      index += 1;
    }

    const rowCount = Math.max(deleted.length, inserted.length);
    for (let rowIndex = 0; rowIndex < rowCount; rowIndex += 1) {
      rows.push({
        before: deleted[rowIndex] ?? null,
        after: inserted[rowIndex] ?? null,
        changeIndex,
      });
    }
  }

  return rows;
}
