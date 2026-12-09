import { describe, expect, it } from "vitest";
import { reviewSkillLibraryRoot } from "./skill-library-roots";

describe("reviewSkillLibraryRoot", () => {
  it("accepts focused skill folders", () => {
    expect(
      reviewSkillLibraryRoot("/Users/test/project/.agents/skills", []),
    ).toEqual({ decision: "accept" });
  });

  it("rejects duplicate and overlapping folders", () => {
    const roots = ["/Users/test/Documents/Dev"];

    expect(
      reviewSkillLibraryRoot("/Users/test/Documents/Dev", roots).decision,
    ).toBe("reject");
    expect(
      reviewSkillLibraryRoot("/Users/test/Documents", roots).decision,
    ).toBe("reject");
    expect(
      reviewSkillLibraryRoot(
        "/Users/test/Documents/Dev/project/.codex/skills",
        roots,
      ).decision,
    ).toBe("reject");
  });

  it("requires confirmation for broad non-overlapping folders", () => {
    const review = reviewSkillLibraryRoot("/Users/test/Documents", [
      "/Users/test/.codex/skills",
    ]);

    expect(review.decision).toBe("confirm");
    expect(review.message).toContain("unrelated projects");
  });
});
