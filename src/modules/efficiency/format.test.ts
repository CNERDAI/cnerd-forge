import { describe, expect, it } from "vitest";
import { formatUsdMicros, savingsLabel, shortTier } from "./format";

describe("efficiency receipt formatting", () => {
  it("formats zero, sub-cent, standard, unavailable, and premium values", () => {
    expect(formatUsdMicros(0)).toBe("$0.00");
    expect(formatUsdMicros(9_999)).toBe("<$0.01");
    expect(formatUsdMicros(25_000)).toMatch(/0\.025/);
    expect(formatUsdMicros(null)).toBe("—");
    expect(formatUsdMicros(-2_000_000)).toMatch(/2\.00/);
    expect(savingsLabel(-1)).toBe("Estimated premium");
    expect(savingsLabel(1)).toBe("Estimated savings");
    expect(shortTier("economy")).toBe("Fast");
  });
});
