import { describe, expect, it } from "vitest";
import { shortDateTime } from "./format";

describe("core formatting", () => {
  it("formats a session timestamp with its date, hour, and minute", () => {
    const timestamp = new Date(2026, 7, 26, 14, 44, 35).toISOString();
    const expected = new Intl.DateTimeFormat(undefined, {
      month: "short",
      day: "numeric",
      hour: "numeric",
      minute: "2-digit",
    }).format(new Date(timestamp));

    expect(shortDateTime(timestamp)).toBe(expected);
  });

  it("labels an invalid session timestamp instead of rendering a broken date", () => {
    expect(shortDateTime("not-a-timestamp")).toBe("Unknown time");
  });
});
