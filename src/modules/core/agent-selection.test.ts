import { describe, expect, it } from "vitest";
import type { AgentProfile } from "./types";
import { resolveLaunchProfileId } from "./agent-selection";

function profile(
  id: string,
  options: Partial<AgentProfile> = {},
): AgentProfile {
  return {
    id,
    projectId: "project-1",
    role: id,
    kind: "custom",
    state: "active",
    baseRole: null,
    name: id,
    description: `${id} description`,
    baseInstructions: "",
    additionalInstructions: "",
    instructions: `${id} instructions`,
    sandboxMode: "read-only",
    contextFileLimit: 8,
    contextTokenBudget: 16_000,
    runSeconds: 900,
    toolCallLimit: 20,
    isDefault: false,
    revision: 1,
    createdAt: "now",
    updatedAt: "now",
    ...options,
  };
}

describe("resolveLaunchProfileId", () => {
  const profiles = [
    profile("reviewer"),
    profile("default", { isDefault: true }),
  ];

  it("selects the active default for initial and team-application loads", () => {
    expect(resolveLaunchProfileId(profiles, "reviewer", "default")).toBe(
      "default",
    );
    expect(resolveLaunchProfileId(profiles, null, "default")).toBe("default");
  });

  it("preserves a valid active selection during an ordinary refresh", () => {
    expect(resolveLaunchProfileId(profiles, "reviewer", "preserve")).toBe(
      "reviewer",
    );
  });

  it("repairs stale or archived selections deterministically", () => {
    expect(resolveLaunchProfileId(profiles, "missing", "preserve")).toBe(
      "default",
    );
    expect(
      resolveLaunchProfileId(
        [
          profile("archived-default", {
            state: "archived",
            isDefault: true,
          }),
          profile("active-fallback"),
        ],
        "archived-default",
        "preserve",
      ),
    ).toBe("active-fallback");
  });

  it("returns null when the catalog has no active profiles", () => {
    expect(resolveLaunchProfileId([], null, "default")).toBeNull();
    expect(
      resolveLaunchProfileId(
        [profile("archived", { state: "archived", isDefault: true })],
        "archived",
        "preserve",
      ),
    ).toBeNull();
  });
});
