import { describe, expect, it } from "vitest";
import { ownsRecommendationRequest } from "./recommendation-lifecycle";

describe("recommendation request ownership", () => {
  it("rejects an old project response after a project switch", () => {
    expect(ownsRecommendationRequest("project-b", 2, "project-a", 1)).toBe(
      false,
    );
  });

  it("rejects an older rescan from the same project", () => {
    expect(ownsRecommendationRequest("project-a", 3, "project-a", 2)).toBe(
      false,
    );
  });

  it("allows only the current project and generation", () => {
    expect(ownsRecommendationRequest("project-a", 3, "project-a", 3)).toBe(
      true,
    );
  });
});
