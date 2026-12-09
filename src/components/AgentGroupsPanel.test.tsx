// @vitest-environment jsdom

import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  AgentGroup,
  AgentTeamPackDraft,
  AgentLibraryEntry,
  LibraryInventory,
  Project,
  SkillCatalogEntry,
} from "../modules/core/types";
import { backend } from "../modules/persistence/backend";
import { AgentGroupsPanel } from "./AgentGroupsPanel";

const dialogMocks = vi.hoisted(() => ({
  open: vi.fn(),
  save: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: dialogMocks.open,
  save: dialogMocks.save,
}));

vi.mock("../modules/persistence/backend", () => ({
  backend: {
    listAgentGroups: vi.fn(),
    listSkillCatalog: vi.fn(),
    createAgentGroup: vi.fn(),
    updateAgentGroup: vi.fn(),
    duplicateAgentGroup: vi.fn(),
    archiveAgentGroup: vi.fn(),
    deleteAgentGroup: vi.fn(),
    previewAgentGroupApplication: vi.fn(),
    applyAgentGroup: vi.fn(),
    listAgentTeamPackTemplates: vi.fn(),
    getAgentTeamPackTemplate: vi.fn(),
    inspectAgentTeamPack: vi.fn(),
    requestAgentTeamPackProposal: vi.fn(),
    installAgentTeamPack: vi.fn(),
    exportAgentTeamPack: vi.fn(),
    exportAgentTeamPackDraft: vi.fn(),
  },
  errorMessage: (error: unknown) => String(error),
}));

const project: Project = {
  id: "project-1",
  name: "Fixture",
  workspacePath: "/tmp/fixture",
  workspaceKind: "folder",
  branch: "local",
  isDirty: false,
  setupState: "ready",
  primaryAgentGroupId: null,
  appliedAgentGroupRevision: null,
  createdAt: "2026-08-31T00:00:00Z",
  updatedAt: "2026-08-31T00:00:00Z",
  defaultProviderId: "codex",
};

const softwareGroup: AgentGroup = {
  id: "cnerd:agent-group:software-development",
  slug: "software-development",
  name: "Software Development",
  description: "Build and verify software.",
  kind: "builtin",
  state: "active",
  revision: 1,
  agents: [],
  skills: [],
  valid: true,
  projectCount: 0,
  softwareDelivery: true,
  createdAt: "2026-08-31T00:00:00Z",
  updatedAt: "2026-08-31T00:00:00Z",
};

const teamPack: AgentTeamPackDraft = {
  format: "cnerd-agent-team-pack",
  formatVersion: 1,
  packId: "fixture-team-pack",
  packVersion: "1.0.0",
  category: "Legal",
  team: {
    name: "Imported Legal Team",
    purpose: "Review legal records with a supervised specialist team.",
    leadMemberKey: "lead-member",
    members: [
      {
        key: "lead-member",
        sourceKind: "embedded-agent",
        sourceId: "",
        agentKey: "lead-agent",
        name: "Legal Lead",
        isLead: true,
        included: true,
      },
    ],
    sharedSkillKeys: [],
    bundledSkillIds: [],
  },
  agents: [
    {
      key: "lead-agent",
      name: "Legal Lead",
      description: "Coordinates the legal review.",
      instructions: "Review the record carefully.",
      sandboxMode: "read-only",
      contextFileLimit: 8,
      contextTokenBudget: 8_000,
      runSeconds: 600,
      toolCallLimit: 20,
    },
  ],
  skills: [],
};

afterEach(cleanup);

beforeEach(() => {
  vi.clearAllMocks();
  dialogMocks.open.mockResolvedValue(null);
  vi.mocked(backend.listSkillCatalog).mockResolvedValue([]);
  vi.mocked(backend.listAgentGroups).mockResolvedValue([softwareGroup]);
});

describe("AgentGroupsPanel", () => {
  it("preselects Software Development without applying it", async () => {
    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
      />,
    );
    expect(
      (
        await screen.findByRole("button", { name: /Software Development/ })
      ).classList.contains("is-active"),
    ).toBe(true);
    expect(backend.applyAgentGroup).not.toHaveBeenCalled();
  });

  it("focuses required fields, preserves the draft, and saves an empty-agent Draft", async () => {
    let groups = [softwareGroup];
    vi.mocked(backend.listAgentGroups).mockImplementation(async () => groups);
    vi.mocked(backend.createAgentGroup).mockImplementation(
      async (_projectId, draft) => {
        const created: AgentGroup = {
          ...softwareGroup,
          id: "legal-group",
          slug: "legal-research",
          name: draft.name,
          description: draft.description,
          kind: "custom",
          state: "draft",
          valid: false,
          softwareDelivery: false,
        };
        groups = [...groups, created];
        return created;
      },
    );
    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
      />,
    );
    fireEvent.click(
      await screen.findByRole("button", { name: "Create Agent Team" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Save Team" }));
    const name = screen.getByRole("textbox", { name: /Team name/ });
    expect(document.activeElement).toBe(name);
    expect(name.getAttribute("aria-invalid")).toBe("true");
    fireEvent.change(name, { target: { value: "Legal Research" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Team" }));
    const purpose = screen.getByRole("textbox", { name: /Purpose/ });
    expect(document.activeElement).toBe(purpose);
    expect((name as HTMLInputElement).value).toBe("Legal Research");
    fireEvent.change(purpose, {
      target: { value: "Research legal questions with traceable evidence." },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save Team" }));
    await waitFor(() =>
      expect(backend.createAgentGroup).toHaveBeenCalledOnce(),
    );
    expect(
      (screen.getByRole("button", { name: "Use Team" }) as HTMLButtonElement)
        .disabled,
    ).toBe(false);
  });

  it("previews, applies, and returns to the workspace", async () => {
    const legalGroup: AgentGroup = {
      ...softwareGroup,
      id: "legal-group",
      name: "Legal Research",
      kind: "custom",
      state: "active",
      softwareDelivery: false,
    };
    vi.mocked(backend.listAgentGroups).mockResolvedValue([legalGroup]);
    vi.mocked(backend.previewAgentGroupApplication).mockResolvedValue({
      projectId: project.id,
      groupId: legalGroup.id,
      groupRevision: 1,
      previewFingerprint: "fingerprint",
      switching: false,
      items: [
        {
          kind: "agent",
          name: "Lawyer",
          action: "link",
          detail: "Make available",
        },
      ],
      warnings: [],
      blockers: [],
    });
    vi.mocked(backend.applyAgentGroup).mockResolvedValue({
      ...project,
      primaryAgentGroupId: legalGroup.id,
      appliedAgentGroupRevision: 1,
    });
    const onApplied = vi.fn();
    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
        onApplied={onApplied}
      />,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Use Team" }));
    fireEvent.click(
      await screen.findByRole("button", {
        name: "Apply and return to workspace",
      }),
    );
    await waitFor(() => expect(onApplied).toHaveBeenCalledOnce());
    expect(backend.applyAgentGroup).toHaveBeenCalledWith(
      project.id,
      legalGroup.id,
      "fingerprint",
    );
  });

  it("fingerprint-copies a scanned skill and attaches its returned catalog ID", async () => {
    const legalGroup: AgentGroup = {
      ...softwareGroup,
      id: "legal-group",
      name: "Legal Research",
      kind: "custom",
      state: "draft",
      valid: false,
      softwareDelivery: false,
    };
    const scanned: LibraryInventory = {
      projectId: project.id,
      scanRoots: ["/skills"],
      managedRoot: "/managed",
      scannedAt: "2026-08-31T00:00:00Z",
      exactCopyCount: 0,
      variantGroupCount: 0,
      warnings: [],
      truncated: false,
      items: [
        {
          id: "scan-common-sense",
          kind: "skill",
          provider: "shared",
          name: "Common Sense UI",
          description: "Review practical UI behavior.",
          fingerprint: "skill-fingerprint",
          sourcePath: "/skills/common-sense-ui",
          sourceLocations: [
            { path: "/skills/common-sense-ui", scope: "global" },
          ],
          scope: "global",
          destinationPath: ".agents/skills/common-sense-ui",
          projectState: "missing",
          contentPreview: "---\nname: common-sense-ui\n---",
          previewTruncated: false,
          valid: true,
          fileCount: 1,
          sizeBytes: 100,
          variantCount: 1,
          bundleFiles: [{ path: "SKILL.md", sizeBytes: 100 }],
          projectUsages: [],
        },
      ],
    };
    let catalog: SkillCatalogEntry[] = [];
    vi.mocked(backend.listAgentGroups).mockResolvedValue([legalGroup]);
    vi.mocked(backend.listSkillCatalog).mockImplementation(async () => catalog);
    const onCopy = vi.fn(async () => {
      catalog = [
        {
          id: "managed:common-sense-ui",
          name: "common-sense-ui",
          displayName: "Common Sense UI",
          description: "Review practical UI behavior.",
          sourceKind: "managed",
          sourcePath: "/managed/common-sense-ui",
          fingerprint: "skill-fingerprint",
          version: "managed",
          core: false,
          state: "active",
        },
      ];
      return {
        action: "copied",
        sourcePath: "/managed/common-sense-ui",
        fingerprint: "skill-fingerprint",
        backupPath: null,
        catalogId: "managed:common-sense-ui",
      };
    });
    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        library={scanned}
        onProjectUpdated={vi.fn()}
        onCopyLibraryItemToManaged={onCopy}
      />,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Edit" }));
    fireEvent.click(screen.getByRole("button", { name: "Add Skill" }));
    fireEvent.click(screen.getByRole("option", { name: /Common Sense UI/ }));
    await waitFor(() => expect(onCopy).toHaveBeenCalledOnce());
    await waitFor(() =>
      expect(screen.getByText("Common Sense UI")).toBeTruthy(),
    );
  });

  it("asks before deleting a team and deletes only after confirmation", async () => {
    const customGroup: AgentGroup = {
      ...softwareGroup,
      id: "custom-team",
      name: "Custom Team",
      kind: "custom",
      softwareDelivery: false,
    };
    vi.mocked(backend.listAgentGroups).mockResolvedValue([customGroup]);
    vi.mocked(backend.deleteAgentGroup).mockResolvedValue(undefined as never);
    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
      />,
    );
    fireEvent.click(await screen.findByRole("button", { name: /Custom Team/ }));
    fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
    expect(backend.deleteAgentGroup).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(backend.deleteAgentGroup).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete permanently" }));
    await waitFor(() =>
      expect(backend.deleteAgentGroup).toHaveBeenCalledWith("custom-team"),
    );
  });

  it("shows only assigned team contents until an Add control is opened", async () => {
    const legalGroup: AgentGroup = {
      ...softwareGroup,
      id: "legal-team",
      name: "Legal Research",
      kind: "custom",
      state: "active",
      softwareDelivery: false,
      agents: [
        {
          sourceKind: "library",
          sourceId: "lawyer",
          name: "Legal Analyst",
          description: "Reviews legal questions and supporting authority.",
          position: 0,
          isDefault: true,
          available: true,
        },
      ],
      skills: [
        {
          skillId: "contract-review",
          name: "Contract Review",
          description: "Checks obligations and material clauses.",
          sourceKind: "managed",
          position: 0,
          available: true,
        },
      ],
    };
    const agentEntry = (
      id: string,
      name: string,
      description: string,
    ): AgentLibraryEntry => ({
      linked: false,
      profile: {
        id,
        projectId: "library",
        role: id,
        kind: "custom",
        state: "active",
        baseRole: null,
        name,
        description,
        baseInstructions: "",
        additionalInstructions: "",
        instructions: "Work carefully.",
        sandboxMode: "read-only",
        contextFileLimit: 20,
        contextTokenBudget: 20_000,
        runSeconds: 600,
        toolCallLimit: 20,
        isDefault: false,
        revision: 1,
        createdAt: "2026-08-31T00:00:00Z",
        updatedAt: "2026-08-31T00:00:00Z",
      },
    });
    vi.mocked(backend.listAgentGroups).mockResolvedValue([legalGroup]);
    vi.mocked(backend.listSkillCatalog).mockResolvedValue([
      {
        id: "contract-review",
        name: "contract-review",
        displayName: "Contract Review",
        description: "Checks obligations and material clauses.",
        sourceKind: "managed",
        sourcePath: "/managed/contract-review",
        fingerprint: "contract-review-fingerprint",
        version: "managed",
        core: false,
        state: "active",
      },
      {
        id: "citation-research",
        name: "citation-research",
        displayName: "Citation Research",
        description: "Finds and verifies cited authority.",
        sourceKind: "managed",
        sourcePath: "/managed/citation-research",
        fingerprint: "citation-research-fingerprint",
        version: "managed",
        core: false,
        state: "active",
      },
    ]);

    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[
          agentEntry(
            "lawyer",
            "Legal Analyst",
            "Reviews legal questions and supporting authority.",
          ),
          agentEntry(
            "paralegal",
            "Paralegal",
            "Organizes evidence and verifies citations.",
          ),
        ]}
        onProjectUpdated={vi.fn()}
      />,
    );

    expect(await screen.findByText("Legal Analyst")).toBeTruthy();
    expect(screen.getByText("Contract Review")).toBeTruthy();
    expect(screen.queryByText("Paralegal")).toBeNull();
    expect(screen.queryByText("Citation Research")).toBeNull();
    expect(document.querySelector(".agent-team-details")).toBeTruthy();
    expect(screen.queryByRole("textbox", { name: /Team name/ })).toBeNull();
    expect(document.querySelectorAll(".agent-team-required")).toHaveLength(0);

    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    expect(
      screen
        .getByRole("textbox", { name: /Team name/ })
        .getAttribute("aria-required"),
    ).toBe("true");
    expect(
      screen
        .getByRole("textbox", { name: /Purpose/ })
        .getAttribute("aria-required"),
    ).toBe("true");
    expect(document.querySelectorAll(".agent-team-required")).toHaveLength(2);
    fireEvent.click(screen.getByRole("button", { name: "Add Agent" }));
    fireEvent.click(screen.getByRole("option", { name: /Paralegal/ }));
    expect(screen.getByText("Paralegal")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Add Skill" }));
    fireEvent.click(screen.getByRole("option", { name: /Citation Research/ }));
    expect(screen.getByText("Citation Research")).toBeTruthy();
  });

  it("preserves external requirements across mode changes and cancelled imports", async () => {
    dialogMocks.open.mockResolvedValueOnce(null);
    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
      />,
    );
    fireEvent.click(
      await screen.findByRole("button", { name: "Create Agent Team" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Create with any AI" }));
    fireEvent.change(
      screen.getByRole("textbox", {
        name: "What should this team accomplish?",
      }),
      { target: { value: "Proposal writers" } },
    );
    fireEvent.click(screen.getByRole("button", { name: "Ask Codex" }));
    expect(
      (
        screen.getByRole("textbox", {
          name: "What should this team accomplish?",
        }) as HTMLTextAreaElement
      ).value,
    ).toBe("Proposal writers");
    expect(
      screen
        .getByRole("button", { name: "Ask Codex" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "Create with any AI" }));
    expect(
      (
        screen.getByRole("textbox", {
          name: "What should this team accomplish?",
        }) as HTMLTextAreaElement
      ).value,
    ).toBe("Proposal writers");
    fireEvent.click(
      screen.getAllByRole("button", { name: "Choose Team Pack JSON" })[1],
    );
    await waitFor(() => expect(dialogMocks.open).toHaveBeenCalled());
    expect(
      screen.getByRole("region", { name: "Create with any AI" }),
    ).toBeTruthy();
    expect(backend.inspectAgentTeamPack).not.toHaveBeenCalled();
  });

  it("explains that supporting package JSON files are not importable Team Packs", async () => {
    dialogMocks.open.mockResolvedValueOnce("/tmp/PACKAGE-MANIFEST.json");

    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
      />,
    );

    fireEvent.click(
      await screen.findByRole("button", { name: "Create Agent Team" }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: "Choose Team Pack JSON" }),
    );

    expect((await screen.findByRole("alert")).textContent).toMatch(
      /Choose the file ending in \.cnerd-team\.json/,
    );
    expect(backend.inspectAgentTeamPack).not.toHaveBeenCalled();
  });

  it("shows backend import failures instead of silently returning to the chooser", async () => {
    dialogMocks.open.mockResolvedValueOnce("/tmp/broken.cnerd-team.json");
    vi.mocked(backend.inspectAgentTeamPack).mockRejectedValueOnce(
      "Team Pack JSON is invalid: missing field `format`.",
    );

    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
      />,
    );

    fireEvent.click(
      await screen.findByRole("button", { name: "Create Agent Team" }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: "Choose Team Pack JSON" }),
    );

    expect((await screen.findByRole("alert")).textContent).toMatch(
      /Team Pack JSON is invalid/,
    );
  });

  it("continues from successful installation to the separate Use Team review", async () => {
    const importedGroup: AgentGroup = {
      ...softwareGroup,
      id: "imported-legal-team",
      slug: "imported-legal-team",
      name: teamPack.team.name,
      description: teamPack.team.purpose,
      kind: "custom",
      state: "active",
      portablePackId: teamPack.packId,
      category: teamPack.category,
      agents: [
        {
          sourceKind: "library",
          sourceId: "legal-lead",
          name: "Legal Lead",
          description: "Coordinates the legal review.",
          position: 0,
          isDefault: true,
          available: true,
        },
      ],
      valid: true,
      softwareDelivery: false,
    };
    let groups = [softwareGroup];
    vi.mocked(backend.listAgentGroups).mockImplementation(async () => groups);
    dialogMocks.open.mockResolvedValueOnce(
      "/tmp/imported-legal-team.cnerd-team.json",
    );
    vi.mocked(backend.inspectAgentTeamPack).mockResolvedValueOnce({
      pack: teamPack,
      fingerprint: "pack-fingerprint",
      warnings: [],
      blockers: [],
      source: "import",
    });
    vi.mocked(backend.installAgentTeamPack).mockImplementationOnce(async () => {
      groups = [softwareGroup, importedGroup];
      return {
        team: importedGroup,
        createdAgentIds: ["legal-lead"],
        createdSkillIds: [],
        reusedAgentIds: [],
        reusedSkillIds: [],
        warnings: [],
      };
    });
    vi.mocked(backend.previewAgentGroupApplication).mockResolvedValueOnce({
      projectId: project.id,
      groupId: importedGroup.id,
      groupRevision: importedGroup.revision,
      previewFingerprint: "application-fingerprint",
      switching: false,
      items: [],
      warnings: [],
      blockers: [],
    });

    render(
      <AgentGroupsPanel
        project={project}
        agentLibrary={[]}
        onProjectUpdated={vi.fn()}
      />,
    );

    fireEvent.click(
      await screen.findByRole("button", { name: "Create Agent Team" }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: "Choose Team Pack JSON" }),
    );
    fireEvent.click(
      await screen.findByRole("button", { name: "Install Team Pack" }),
    );

    const useTeam = await screen.findByRole("button", {
      name: "Review & Use Team",
    });
    await waitFor(() =>
      expect((useTeam as HTMLButtonElement).disabled).toBe(false),
    );
    fireEvent.click(useTeam);

    expect(
      await screen.findByRole("heading", { name: "Use Imported Legal Team" }),
    ).toBeTruthy();
    expect(backend.previewAgentGroupApplication).toHaveBeenCalledWith(
      project.id,
      importedGroup.id,
    );
  });
});
