import { describe, expect, it } from "vitest";
import { buildTextDiff } from "./text-diff";

describe("buildTextDiff", () => {
  it("groups a replacement into one navigable change", () => {
    const result = buildTextDiff(
      "# Skill\nOld guidance\nKeep this",
      "# Skill\nNew guidance\nKeep this",
    );

    expect(result.changeCount).toBe(1);
    expect(result.addedCount).toBe(1);
    expect(result.removedCount).toBe(1);
    expect(result.lines.map((line) => line.kind)).toEqual([
      "equal",
      "delete",
      "insert",
      "equal",
    ]);
    expect(result.sideBySideRows[1].before?.text).toBe("Old guidance");
    expect(result.sideBySideRows[1].after?.text).toBe("New guidance");
  });

  it("keeps separated edits as separate change groups", () => {
    const result = buildTextDiff(
      "one\ntwo\nthree\nfour\nfive",
      "one\nTWO\nthree\nFOUR\nfive",
    );

    expect(result.changeCount).toBe(2);
    expect(
      result.lines
        .filter((line) => line.kind !== "equal")
        .map((line) => line.changeIndex),
    ).toEqual([0, 0, 1, 1]);
  });

  it("handles an entirely new file", () => {
    const result = buildTextDiff("", "first\nsecond");

    expect(result.changeCount).toBe(1);
    expect(result.addedCount).toBe(2);
    expect(result.removedCount).toBe(0);
    expect(result.sideBySideRows.every((row) => row.before === null)).toBe(
      true,
    );
  });
});
