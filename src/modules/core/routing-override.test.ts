import { describe, expect, it } from "vitest";
import { routingOverrideReducer } from "./routing-override";

describe("session routing override", () => {
  it("keeps the selected tier after send and resets on navigation", () => {
    const selected = routingOverrideReducer(null, {
      type: "select",
      tier: "deep",
    });
    expect(selected).toBe("deep");
    expect(
      routingOverrideReducer(selected, { type: "reset", reason: "sent" }),
    ).toBe("deep");
    for (const reason of ["project", "session", "history"] as const) {
      expect(
        routingOverrideReducer(selected, { type: "reset", reason }),
      ).toBeNull();
    }
  });
});
