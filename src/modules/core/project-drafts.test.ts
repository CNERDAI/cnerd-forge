import { describe, expect, it } from "vitest";
import {
  loadProjectDraft,
  storeProjectDraft,
  type ProjectComposerDraft,
} from "./project-drafts";

describe("project composer drafts", () => {
  it("keeps prompt state and attachments isolated by project", () => {
    const drafts = new Map<string, ProjectComposerDraft>();
    storeProjectDraft(drafts, "project-a", {
      revision: 4,
      composerValue: "Finish project A",
      attachments: [
        {
          path: "/tmp/a.txt",
          name: "a.txt",
          kind: "file",
          sizeBytes: 12,
        },
      ],
      checkSkills: false,
      excludedSkillNames: ["skill-a"],
      routingOverride: "deep",
      webResearchEnabled: true,
    });

    expect(loadProjectDraft(drafts, "project-a")).toMatchObject({
      composerValue: "Finish project A",
      revision: 4,
      checkSkills: false,
      routingOverride: "deep",
      webResearchEnabled: true,
    });
    expect(loadProjectDraft(drafts, "project-b")).toEqual({
      composerValue: "",
      revision: 0,
      attachments: [],
      checkSkills: true,
      excludedSkillNames: [],
      routingOverride: null,
      webResearchEnabled: false,
    });
  });
});
