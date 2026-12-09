// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import type { AgentGroup, Project } from "../modules/core/types";

const mocks = vi.hoisted(() => ({
  listAgentGroups: vi.fn(),
  listSkillCatalog: vi.fn(),
  previewAgentGroupApplication: vi.fn(),
  applyAgentGroup: vi.fn(),
  recommendAgentGroup: vi.fn(),
  continueWithoutAgentGroup: vi.fn(),
}));

vi.mock("../modules/persistence/backend", () => ({
  backend: mocks,
  errorMessage: (error: unknown) => String(error),
}));

import { ProjectOnboarding } from "./ProjectOnboarding";

const project: Project = {
  id: "pending",
  name: "Research Project",
  workspacePath: "/tmp/research",
  workspaceKind: "folder",
  branch: "local",
  isDirty: false,
  createdAt: "now",
  updatedAt: "now",
  defaultProviderId: "codex",
  setupState: "setup-needed",
  primaryAgentGroupId: null,
  appliedAgentGroupRevision: null,
  appliedAgentGroupSnapshot: null,
  skillScopeMode: "group",
};

const software: AgentGroup = {
  id: "cnerd:agent-group:software-development",
  slug: "software-development",
  name: "Software Development",
  description: "Plan, build, review, and test software.",
  kind: "builtin",
  state: "active",
  revision: 1,
  agents: [
    {
      sourceKind: "builtin-role",
      sourceId: "builder",
      name: "Builder",
      description: "Builds software.",
      position: 0,
      isDefault: true,
      available: true,
    },
  ],
  skills: [],
  valid: true,
  projectCount: 0,
  softwareDelivery: true,
  createdAt: "now",
  updatedAt: "now",
};

afterEach(cleanup);

beforeEach(() => {
  vi.clearAllMocks();
  mocks.listAgentGroups.mockResolvedValue([software]);
  mocks.listSkillCatalog.mockResolvedValue([]);
  mocks.recommendAgentGroup.mockResolvedValue(software.id);
  mocks.previewAgentGroupApplication.mockResolvedValue({
    projectId: project.id,
    groupId: software.id,
    groupRevision: 1,
    previewFingerprint: "preview-1",
    switching: true,
    items: [
      {
        kind: "skill",
        name: "Common Sense UI",
        action: "available globally",
        detail: "Core skill available to every session",
      },
    ],
    warnings: [],
    blockers: [],
  });
  mocks.applyAgentGroup.mockResolvedValue({
    ...project,
    setupState: "ready",
    primaryAgentGroupId: software.id,
    appliedAgentGroupRevision: 1,
  });
  mocks.continueWithoutAgentGroup.mockResolvedValue({
    ...project,
    setupState: "ready",
    primaryAgentGroupId: null,
  });
});

describe("ProjectOnboarding", () => {
  it("applies the selected team when its Core skills are already global", async () => {
    const onProjectUpdated = vi.fn();
    render(
      <ProjectOnboarding
        project={project}
        agentLibrary={[]}
        onProjectUpdated={onProjectUpdated}
        onOpenAgents={vi.fn()}
        onOpenSkills={vi.fn()}
      />,
    );

    const useButton = await screen.findByRole("button", {
      name: "Use selected team",
    });
    const softwareCard = screen.getByRole("button", {
      name: /Software Development/,
    });
    await screen.findByText("Recommended");
    expect(screen.queryByText("Built-in")).toBeNull();
    expect(screen.getByText(/Starts with: Builder/)).toBeTruthy();
    expect(softwareCard.classList.contains("is-recommended")).toBe(true);
    expect(useButton.hasAttribute("disabled")).toBe(true);
    fireEvent.click(softwareCard);
    expect(useButton.hasAttribute("disabled")).toBe(false);
    fireEvent.click(useButton);

    await waitFor(() =>
      expect(mocks.applyAgentGroup).toHaveBeenCalledWith(
        project.id,
        software.id,
        "preview-1",
      ),
    );
    expect(onProjectUpdated).toHaveBeenCalledWith(
      expect.objectContaining({ setupState: "ready" }),
    );
  });

  it("does not imply a recommendation when the workspace scan has no match", async () => {
    mocks.recommendAgentGroup.mockResolvedValue(null);
    render(
      <ProjectOnboarding
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
        onOpenAgents={vi.fn()}
        onOpenSkills={vi.fn()}
      />,
    );

    await screen.findByText("Software Development");
    await waitFor(() =>
      expect(mocks.recommendAgentGroup).toHaveBeenCalledWith(project.id),
    );
    expect(screen.queryByText("Recommended")).toBeNull();
  });

  it("deselects the active team when its card is clicked again", async () => {
    render(
      <ProjectOnboarding
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
        onOpenAgents={vi.fn()}
        onOpenSkills={vi.fn()}
      />,
    );

    const softwareCard = await screen.findByRole("button", {
      name: /Software Development/,
    });
    const useButton = screen.getByRole("button", {
      name: "Use selected team",
    });

    fireEvent.click(softwareCard);
    expect(softwareCard.getAttribute("aria-pressed")).toBe("true");
    expect(useButton.hasAttribute("disabled")).toBe(false);

    fireEvent.click(softwareCard);
    expect(softwareCard.getAttribute("aria-pressed")).toBe("false");
    expect(useButton.hasAttribute("disabled")).toBe(true);
  });

  it("continues in standard chat mode and exposes group creation", async () => {
    const onProjectUpdated = vi.fn();
    render(
      <ProjectOnboarding
        project={project}
        agentLibrary={[]}
        onProjectUpdated={onProjectUpdated}
        onOpenAgents={vi.fn()}
        onOpenSkills={vi.fn()}
      />,
    );
    await screen.findByText("Software Development");
    const noAgentsButton = screen.getByRole("button", {
      name: "Continue with no agents",
    });
    expect(
      noAgentsButton.classList.contains("project-onboarding-no-agents"),
    ).toBe(true);
    fireEvent.click(noAgentsButton);
    await waitFor(() =>
      expect(mocks.continueWithoutAgentGroup).toHaveBeenCalledWith(project.id),
    );
    expect(onProjectUpdated).toHaveBeenCalledWith(
      expect.objectContaining({
        setupState: "ready",
        primaryAgentGroupId: null,
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: /Create Agent Team/ }));
    expect(
      await screen.findByRole("button", { name: "Back to team selection" }),
    ).toBeTruthy();
  });
});
