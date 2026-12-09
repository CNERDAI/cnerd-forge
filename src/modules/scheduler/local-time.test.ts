import { describe, expect, it } from "vitest";
import { defaultLocalDateTimeParts, localDateTime } from "./local-time";

describe("local scheduler time", () => {
  it("creates explicit local date and time parts", () => {
    const base = new Date(2026, 7, 25, 9, 7, 0, 0);
    expect(defaultLocalDateTimeParts(60, base)).toEqual({
      date: "2026-08-25",
      hour: "10",
      minute: "07",
      period: "AM",
    });
  });

  it("converts midnight and noon without losing the selected minute", () => {
    const midnight = localDateTime({
      date: "2026-08-25",
      hour: "12",
      minute: "05",
      period: "AM",
    });
    const noon = localDateTime({
      date: "2026-08-25",
      hour: "12",
      minute: "45",
      period: "PM",
    });

    expect(midnight?.getHours()).toBe(0);
    expect(midnight?.getMinutes()).toBe(5);
    expect(noon?.getHours()).toBe(12);
    expect(noon?.getMinutes()).toBe(45);
  });

  it("rejects incomplete or invalid selections", () => {
    expect(
      localDateTime({
        date: "2026-02-30",
        hour: "10",
        minute: "00",
        period: "AM",
      }),
    ).toBeNull();
    expect(
      localDateTime({
        date: "2026-08-25",
        hour: "13",
        minute: "00",
        period: "PM",
      }),
    ).toBeNull();
  });
});
