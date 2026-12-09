import { describe, expect, it } from "vitest";
import { buildFirstTaskSnapshot, summarizeAccess } from "./first-task-launch";
import type { AgentProfile } from "./types";

const profile: AgentProfile = {
  id: "builder",
  projectId: "project",
  role: "builder",
  kind: "custom",
  state: "active",
  baseRole: null,
  name: "Builder",
  description: "Builds the project.",
  baseInstructions: "",
  additionalInstructions: "",
  instructions: "Build the project.",
  sandboxMode: "workspace-write",
  contextFileLimit: 8,
  contextTokenBudget: 16_000,
  runSeconds: 900,
  toolCallLimit: 20,
  isDefault: true,
  revision: 3,
  createdAt: "2026-09-09T00:00:00Z",
  updatedAt: "2026-09-09T00:00:00Z",
};

describe("first task launch", () => {
  it("copies a complete immutable task snapshot and uses the attachment fallback", () => {
    const attachments = [
      { path: "/tmp/a.png", name: "a.png", kind: "image", sizeBytes: 12 },
    ];
    const snapshot = buildFirstTaskSnapshot({
      rawText: "",
      attachments,
      routingOverride: "deep",
      checkSkills: false,
      excludedSkillNames: ["old-skill"],
      previewSkillNames: ["image-review"],
      webResearchEnabled: true,
      draftRevision: 7,
    });
    attachments[0].name = "changed.png";

    expect(snapshot.prompt).toBe("Review the attached file.");
    expect(snapshot.attachments[0].name).toBe("a.png");
    expect(snapshot).toMatchObject({
      routingOverride: "deep",
      checkSkills: false,
      excludedSkillNames: ["old-skill"],
      previewSkillNames: ["image-review"],
      webResearchEnabled: true,
      draftRevision: 7,
    });
  });

  it("reports unknown, clamped, and write-capable access truthfully", () => {
    expect(summarizeAccess(profile, null)).toMatchObject({
      canConfirm: false,
      text: "Checking access…",
    });
    expect(
      summarizeAccess(profile, {
        ceiling: "read_only",
        blockingSessionIds: [],
      }),
    ).toMatchObject({
      canConfirm: true,
      effectiveSandbox: "read-only",
    });
    expect(
      summarizeAccess(profile, {
        ceiling: "workspace_write",
        blockingSessionIds: [],
      }),
    ).toMatchObject({
      canConfirm: true,
      effectiveSandbox: "workspace-write",
    });
    expect(
      summarizeAccess(
        { ...profile, sandboxMode: "read-only" },
        { ceiling: "workspace_write", blockingSessionIds: [] },
      ).effectiveSandbox,
    ).toBe("read-only");
  });
});
