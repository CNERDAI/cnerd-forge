// @vitest-environment jsdom
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  PortableSkillSetupDialog,
  PortableSkillSetupReview,
} from "./PortableSkillSetupReview";
import type { SkillSetupPreview } from "../modules/core/portable-skills";
const api = vi.hoisted(() => ({
  previewPortableSkills: vi.fn(),
  applyPortableSkills: vi.fn(),
}));
vi.mock("../modules/persistence/backend", () => ({ backend: api }));
const fixture: SkillSetupPreview = {
  workspacePath: "/project",
  projectKind: "existing",
  existingGuidance: ["AGENTS.md"],
  existingAgentCount: 2,
  skills: [
    {
      name: "minimal-change",
      description: "Preserve unrelated work",
      reason: "General practice",
      state: "recommended",
      selected: true,
      existingPaths: [],
      addPaths: [
        ".agents/skills/minimal-change",
        ".claude/skills/minimal-change",
      ],
      fingerprint: "skill-hash",
      issue: null,
    },
    {
      name: "owner-review",
      description: "Owner's custom review",
      reason: "Preserve project version",
      state: "connected",
      selected: true,
      existingPaths: [
        ".agents/skills/owner-review",
        ".claude/skills/owner-review",
      ],
      addPaths: [],
      fingerprint: "owner-hash",
      issue: null,
    },
  ],
  guidance: [
    {
      path: "AGENTS.md",
      before: "Owner rules",
      after: "Owner rules\nReviewed skill section",
    },
  ],
  warnings: [],
  fingerprint: "review-hash",
};
beforeEach(() => {
  api.previewPortableSkills
    .mockReset()
    .mockImplementation(async (_path, names?: string[]) => ({
      ...fixture,
      skills: fixture.skills.map((skill) => ({
        ...skill,
        selected: names ? names.includes(skill.name) : skill.selected,
      })),
    }));
  api.applyPortableSkills.mockReset().mockResolvedValue(fixture);
});
afterEach(cleanup);
describe("portable skill setup review", () => {
  it("shows existing skills first and never mutates during inspection", async () => {
    render(<PortableSkillSetupReview path="/project" onChange={vi.fn()} />);
    await screen.findByText("owner-review");
    expect(
      screen.getAllByRole("checkbox")[0].parentElement?.textContent,
    ).toContain("owner-review");
    expect(
      screen.getByText(/2 existing agent definitions will be preserved/),
    ).toBeTruthy();
    expect(api.applyPortableSkills).not.toHaveBeenCalled();
  });
  it("refreshes the exact plan after selection changes", async () => {
    const change = vi.fn();
    render(<PortableSkillSetupReview path="/project" onChange={change} />);
    await screen.findByText("minimal-change");
    fireEvent.click(screen.getByRole("checkbox", { name: /minimal-change/ }));
    await waitFor(() =>
      expect(api.previewPortableSkills).toHaveBeenLastCalledWith("/project", [
        "owner-review",
      ]),
    );
    await waitFor(() =>
      expect(change.mock.lastCall?.[0]?.skills[0].selected).toBe(false),
    );
  });
  it("applies only the displayed selection and review fingerprint", async () => {
    const closed = vi.fn();
    const applied = vi.fn();
    render(
      <PortableSkillSetupDialog
        path="/project"
        onClose={closed}
        onApplied={applied}
      />,
    );
    await screen.findByText("minimal-change");
    fireEvent.click(
      screen.getByRole("button", { name: "Apply reviewed setup" }),
    );
    await waitFor(() =>
      expect(api.applyPortableSkills).toHaveBeenCalledWith(
        "/project",
        ["minimal-change", "owner-review"],
        "review-hash",
      ),
    );
    await waitFor(() => expect(applied).toHaveBeenCalledOnce());
    expect(closed).toHaveBeenCalledOnce();
  });
  it("keeps apply disabled after discovery errors and supports retry", async () => {
    api.previewPortableSkills.mockRejectedValueOnce(
      new Error("Unreadable project instructions"),
    );
    render(
      <PortableSkillSetupDialog
        path="/project"
        onClose={vi.fn()}
        onApplied={vi.fn()}
      />,
    );
    await screen.findByText(/Unreadable project instructions/);
    expect(
      (
        screen.getByRole("button", {
          name: "Apply reviewed setup",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Retry skill review" }));
    await screen.findByText("minimal-change");
    expect(
      (
        screen.getByRole("button", {
          name: "Apply reviewed setup",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(false);
  });
  it("does not claim success on a stale review and refreshes authoritative state", async () => {
    api.applyPortableSkills.mockRejectedValueOnce(
      new Error("Files changed after review"),
    );
    const applied = vi.fn();
    render(
      <PortableSkillSetupDialog
        path="/project"
        onClose={vi.fn()}
        onApplied={applied}
      />,
    );
    await screen.findByText("minimal-change");
    fireEvent.click(
      screen.getByRole("button", { name: "Apply reviewed setup" }),
    );
    await screen.findByText(/Files changed after review/);
    await waitFor(() =>
      expect(api.previewPortableSkills).toHaveBeenCalledTimes(2),
    );
    expect(applied).not.toHaveBeenCalled();
  });
});
