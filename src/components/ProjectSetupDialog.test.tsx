// @vitest-environment jsdom

import { createRef, type ComponentProps } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import type {
  AgentGroup,
  AgentProfile,
  BundledSkill,
  AskCodexHistoryEntry,
  GitHubSourceInspection,
  LibraryInventory,
  Project,
  ProjectRecommendationReport,
  ProjectSetupInventory,
  SkillInventory,
} from "../modules/core/types";
import { ProjectSetupDialog } from "./ProjectSetupDialog";

const project: Project = {
  id: "project-1",
  name: "Fixture",
  workspacePath: "/tmp/fixture",
  workspaceKind: "folder",
  branch: "local",
  isDirty: false,
  createdAt: "2026-08-25T00:00:00Z",
  updatedAt: "2026-08-25T00:00:00Z",
  defaultProviderId: "codex",
};

const inventory: ProjectSetupInventory = {
  projectId: project.id,
  scannedAt: "2026-08-25T00:00:00Z",
  guidance: [],
  agents: [],
  skills: [],
  warnings: [],
  truncated: false,
};

afterEach(cleanup);

type DialogProps = ComponentProps<typeof ProjectSetupDialog>;

function renderProjectSetup(overrides: Partial<DialogProps> = {}) {
  const props: DialogProps = {
    project,
    inventory,
    creatorPrompts: {
      agent: "Agent prompt",
      skill: "Skill prompt",
      productReview: "Product review prompt",
    },
    library: null,
    busy: false,
    libraryBusy: false,
    error: null,
    libraryError: null,
    profiles: [],
    agentLibrary: [],
    selectedProfileId: null,
    bundledSkills: [],
    githubSources: [],
    githubSourceBusy: false,
    githubSourceError: null,
    askCodexHistory: [],
    askCodexHistoryBusy: false,
    askCodexHistoryError: null,
    askCodexReplay: null,
    runtimeBusy: false,
    onClose: vi.fn(),
    onRefresh: vi.fn(),
    onSaveCreatorPrompt: vi.fn(),
    onResetCreatorPrompt: vi.fn(),
    onRequestCreatorPromptAiProposal: vi.fn(),
    onAddLibraryRoot: vi.fn(),
    onRemoveLibraryRoot: vi.fn(),
    onRescanLibrary: vi.fn(),
    onRefreshRecommendations: vi.fn(),
    onAddSkillRecommendation: vi.fn(),
    onAddAgentRecommendation: vi.fn(),
    onImportLibraryItem: vi.fn(),
    onCopyLibraryItemToManaged: vi.fn(),
    onSaveManagedLibraryDefinition: vi.fn(),
    onCreateManagedSkill: vi.fn(),
    onDuplicateManagedSkill: vi.fn(),
    onDeleteManagedSkill: vi.fn(),
    onOpenLibrarySkillLocation: vi.fn(),
    onLinkLibrarySkill: vi.fn(),
    onUnlinkLibrarySkill: vi.fn(),
    onCreateProjectDefinition: vi.fn(),
    onSaveProjectDefinition: vi.fn(),
    onUnlinkProjectAgent: vi.fn(),
    onDeleteProjectAgent: vi.fn(),
    onMoveProjectAgentToLibrary: vi.fn(),
    onDeleteProjectSkill: vi.fn(),
    onMoveProjectSkillToGlobal: vi.fn(),
    onMaterializeLinkedProjectSkill: vi.fn(),
    onRequestDefinitionAiReview: vi.fn(),
    onRequestManagedLibraryDefinitionAiReview: vi.fn(),
    onRequestNewSkillProposal: vi.fn(),
    onRequestDefinitionAiDraft: vi.fn(),
    onSelectProfile: vi.fn(),
    onSaveProfile: vi.fn(),
    onCreateProfile: vi.fn(),
    onResetProfile: vi.fn(),
    onSetProfileState: vi.fn(),
    onDeleteProfile: vi.fn(),
    onSetDefaultProfile: vi.fn(),
    onSetAgentLink: vi.fn(),
    onCopyAgentToProject: vi.fn(),
    onMaterializeLinkedAgent: vi.fn(),
    onRequestProfileAiProposal: vi.fn(),
    onSetDefinitionProposalState: vi.fn(),
    onRefreshAskCodexHistory: vi.fn(),
    onLoadAskCodexHistoryEntry: vi.fn(),
    onAskCodexHistoryAgain: vi.fn(),
    onOpenAskCodexHistoryRun: vi.fn(),
    onAskCodexReplayConsumed: vi.fn(),
    onInstallBundledSkill: vi.fn(),
    onRemoveBundledSkill: vi.fn(),
    onInspectGitHubSource: vi.fn(),
    onReviewGitHubSourceItems: vi.fn(),
    onLoadGitHubSourceItemDetail: vi.fn(),
    onImportGitHubSourceItem: vi.fn(),
    onRequestGitHubSourceAiReview: vi.fn(),
    ...overrides,
  };

  return { ...render(<ProjectSetupDialog {...props} />), props };
}

describe("ProjectSetupDialog", () => {
  it("opens the manager on Agents with direct navigation and local imports", () => {
    const onManagerViewChange = vi.fn();
    const onAddLibraryRoot = vi.fn();
    renderProjectSetup({
      workspaceMode: "manager",
      onManagerViewChange,
      onAddLibraryRoot,
    });

    const tabs = within(screen.getByRole("tablist", { name: "Manager views" }));
    expect(
      tabs.getAllByRole("tab").map((tab) => tab.textContent?.trim()),
    ).toEqual(["Agents", "Skills", "Teams"]);
    expect(
      tabs.getByRole("tab", { name: "Agents" }).getAttribute("aria-selected"),
    ).toBe("true");
    fireEvent.click(screen.getByRole("tab", { name: "Import" }));
    expect(
      screen.getByRole("heading", { name: "Review local agent sources" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Add folder" }));
    expect(onAddLibraryRoot).toHaveBeenCalledOnce();
    expect(screen.queryByRole("heading", { name: /from github/i })).toBeNull();

    fireEvent.click(tabs.getByRole("tab", { name: "Skills" }));
    expect(onManagerViewChange).toHaveBeenCalledWith("library");
    expect(screen.getByRole("heading", { name: "Skills" })).toBeTruthy();
    expect(
      screen.queryByRole("tab", { name: "Discover/Recommend" }),
    ).toBeNull();
    expect(
      screen.queryByRole("tab", {
        name: /Project Definitions|Master Prompts|History/,
      }),
    ).toBeNull();
  });

  it("protects a new skill draft during header navigation and releases the guard after canceling", () => {
    const navigationGuardRef =
      createRef<NonNullable<DialogProps["navigationGuardRef"]>["current"]>();
    const { props, rerender } = renderProjectSetup({
      workspaceMode: "manager",
      managerView: "library",
      navigationGuardRef,
    });

    expect(screen.queryByRole("tablist", { name: "Manager views" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "New skill" }));
    const brief = screen.getByRole<HTMLTextAreaElement>("textbox", {
      name: /what should this skill do/i,
    });
    fireEvent.change(brief, { target: { value: "Check a release manifest" } });
    act(() => {
      expect(navigationGuardRef.current?.("agents")).toBe(false);
      expect(navigationGuardRef.current?.()).toBe(false);
    });
    expect(screen.getByRole("status").textContent).toContain(
      "Save or discard the current skill draft",
    );
    expect(brief.value).toBe("Check a release manifest");

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    act(() => expect(navigationGuardRef.current?.("agents")).toBe(true));
    rerender(<ProjectSetupDialog {...props} managerView="agents" />);
    expect(screen.getByRole("heading", { name: "Agents" })).toBeTruthy();
  });
  it("keeps an unsent agent request open when leaving Advanced is blocked", () => {
    const navigationGuardRef =
      createRef<NonNullable<DialogProps["navigationGuardRef"]>["current"]>();
    renderProjectSetup({ navigationGuardRef });
    fireEvent.click(screen.getByRole("tab", { name: "Agents" }));
    fireEvent.click(screen.getAllByRole("tab", { name: /CNERD Library 0/ })[1]);
    fireEvent.click(screen.getByRole("button", { name: "New" }));
    fireEvent.click(screen.getByRole("button", { name: "Ask Codex" }));
    const brief = screen.getByRole<HTMLTextAreaElement>("textbox", {
      name: "What do you want the agent to do?",
    });
    fireEvent.change(brief, { target: { value: "Check a release manifest" } });

    act(() => expect(navigationGuardRef.current?.()).toBe(false));
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    expect(brief.value).toBe("Check a release manifest");
    expect(
      screen.getByText(/Save or discard the current agent draft/),
    ).toBeTruthy();

    fireEvent.click(screen.getAllByRole("button", { name: "Cancel" })[0]);
    act(() => expect(navigationGuardRef.current?.()).toBe(true));
  });

  it("shows the project copy first and groups matching copies without a warning", () => {
    const location = {
      id: "core",
      scope: "core",
      origin: "cnerd-core",
      provider: "shared",
      path: "/core/common-sense-ui",
      pluginId: null,
      pluginName: null,
      enabled: true,
      editable: false,
      fingerprint: "current",
      version: "1.0.1",
      updatedAt: "2026-09-13T23:22:34Z",
      fileModifiedAt: "2026-09-13T23:22:34Z",
    };
    renderProjectSetup({
      skillInventory: {
        projectId: project.id,
        scannedAt: project.updatedAt,
        issues: [],
        truncated: false,
        items: [
          {
            id: "common-sense-ui",
            name: "common-sense-ui",
            displayName: "Common Sense UI",
            description: "Practical interface judgment",
            status: "available",
            providers: ["shared"],
            version: "1.0.1",
            conflictState: "different-content",
            contentPreview: null,
            previewTruncated: false,
            locations: [
              location,
              {
                ...location,
                id: "project",
                origin: "codex",
                scope: "project",
                path: "/tmp/fixture/.agents/skills/common-sense-ui",
              },
              {
                ...location,
                id: "older",
                origin: "cnerd-library",
                scope: "personal",
                path: "/library/common-sense-ui",
                version: null,
                fingerprint: "older",
                enabled: false,
              },
            ],
          },
        ],
      },
    });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    const current = screen.getByRole("region", {
      name: "Current project skill",
    });
    expect(current.textContent).toContain("Your project copy");
    expect(current.textContent).toContain(
      "Version 1.0.1 · Matches installed CNERD Core",
    );
    expect(current.textContent).toContain("2026");
    expect(current.textContent).toContain(
      "/tmp/fixture/.agents/skills/common-sense-ui",
    );
    const review = screen.getByText("Review saved copies · 2 content groups");
    expect(review.parentElement?.hasAttribute("open")).toBe(false);
    fireEvent.click(review);
    expect(
      screen.getByText("Version 1.0.1 · 2 identical copies · Group 1"),
    ).toBeTruthy();
    expect(screen.queryByText("needs attention")).toBeNull();
  });

  it("opens on Project Definitions and presents the requested tab order", () => {
    const onClose = vi.fn();
    renderProjectSetup({ onClose });

    const tabs = screen.getAllByRole("tab");
    expect(
      tabs.map((tab) => tab.textContent?.replace(/[\d—]+$/, "").trim()),
    ).toEqual([
      "Project Definitions",
      "Agent Teams",
      "Agents",
      "Skills",
      "Master Prompts",
      "History",
    ]);
    expect(tabs[0].getAttribute("aria-selected")).toBe("true");
    expect(screen.getByRole("main")).toBeTruthy();
    screen.getByRole("button", { name: "Back to workspace" }).click();
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("separates verified project connections from runtime skill availability", () => {
    const profiles = ["Architect", "Builder", "Reviewer", "Tester"].map(
      (name, index) =>
        ({
          id: `profile-${index}`,
          projectId: project.id,
          role: name.toLocaleLowerCase(),
          kind: "builtin",
          state: "active",
          baseRole: name.toLocaleLowerCase(),
          name,
          description: `${name} role`,
          baseInstructions: "Protected",
          additionalInstructions: "",
          instructions: "Protected",
          sandboxMode: "read-only",
          contextFileLimit: 10,
          contextTokenBudget: 4_000,
          runSeconds: 300,
          toolCallLimit: 20,
          isDefault: index === 1,
          revision: 1,
          createdAt: project.createdAt,
          updatedAt: project.updatedAt,
        }) satisfies AgentProfile,
    );
    const bundledSkills: BundledSkill[] = [
      {
        name: "common-sense-ui",
        displayName: "Common Sense UI",
        description: "Practical interface judgment",
        version: "1.0.0",
        core: true,
        fingerprint: "common-sense-ui",
        license: "CNERD",
        source: "/core/common-sense-ui",
        installedState: "missing",
        destinationPath: ".agents/skills/common-sense-ui/SKILL.md",
      },
      {
        name: "loopy",
        displayName: "Loopy",
        description: "Repeatable loops",
        version: "1.0.0",
        core: false,
        fingerprint: "loopy",
        license: "CNERD",
        source: "/core/loopy",
        installedState: "missing",
        destinationPath: ".agents/skills/loopy/SKILL.md",
      },
    ];
    const skillInventory: SkillInventory = {
      projectId: project.id,
      scannedAt: project.updatedAt,
      issues: [],
      truncated: false,
      items: [
        {
          id: "common-sense-ui",
          name: "common-sense-ui",
          displayName: "Common Sense UI",
          description: "Practical interface judgment",
          status: "available",
          providers: ["shared"],
          version: "1.0.0",
          conflictState: "different-content",
          locations: [
            {
              id: "/core/common-sense-ui",
              scope: "core",
              origin: "cnerd-core",
              provider: "shared",
              path: "/core/common-sense-ui",
              pluginId: null,
              pluginName: null,
              enabled: true,
              editable: false,
              fingerprint: "common-sense-ui",
              version: "1.0.0",
            },
          ],
          contentPreview: "# Common Sense UI",
          previewTruncated: false,
        },
        {
          id: "release-review",
          name: "release-review",
          displayName: "Release Review",
          description: "Review releases",
          status: "available",
          providers: ["codex"],
          version: null,
          conflictState: "none",
          locations: [
            {
              id: "/personal/release-review",
              scope: "personal",
              origin: "codex",
              provider: "codex",
              path: "/personal/release-review",
              pluginId: null,
              pluginName: null,
              enabled: true,
              editable: true,
              fingerprint: "release-review",
              version: null,
            },
          ],
          contentPreview: "# Release Review",
          previewTruncated: false,
        },
      ],
    };
    const appliedGroup: AgentGroup = {
      id: "software-team",
      slug: "software-development",
      name: "Software Development",
      description: "Build software",
      kind: "builtin",
      state: "active",
      revision: 1,
      agents: [],
      skills: [
        {
          skillId: "cnerd:skill:common-sense-ui",
          name: "common-sense-ui",
          description: "Practical interface judgment",
          sourceKind: "bundled",
          position: 0,
          available: true,
        },
      ],
      valid: true,
      projectCount: 1,
      softwareDelivery: true,
      createdAt: project.createdAt,
      updatedAt: project.updatedAt,
    };

    renderProjectSetup({
      project: { ...project, skillScopeMode: "legacy" },
      profiles,
      bundledSkills,
      skillInventory,
      appliedGroup,
    });

    expect(screen.getByRole("tab", { name: "Agents" }).textContent).toContain(
      "4",
    );
    expect(screen.getByRole("tab", { name: "Skills" }).textContent).toContain(
      "0",
    );
    expect(
      screen.getByText("Connected agents").nextElementSibling?.textContent,
    ).toBe("4");
    expect(
      screen.getByText("Connected skills").nextElementSibling?.textContent,
    ).toBe("0");
    expect(screen.getByText("Software Development")).toBeTruthy();
    expect(
      screen.queryByText("Needs attention · 2 conflicting copies"),
    ).toBeNull();

    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    expect(screen.getByRole("tab", { name: "My Skills" })).toBeTruthy();
    expect(
      screen.getByRole("tab", { name: /^Available here 3$/ }),
    ).toBeTruthy();
    expect(screen.getByRole("tab", { name: /^CNERD Library 2$/ })).toBeTruthy();
  });

  it("filters the visible skill subset without changing Project or Library totals", () => {
    const makeSkill = (
      id: string,
      origin: string,
      scope: string,
      enabled: boolean,
    ): SkillInventory["items"][number] => ({
      id,
      name: id,
      displayName: id
        .split("-")
        .map((part) => `${part[0]?.toUpperCase() ?? ""}${part.slice(1)}`)
        .join(" "),
      description: `${id} description`,
      status:
        origin === "cnerd-library"
          ? "library"
          : enabled
            ? "available"
            : "disabled",
      providers: [origin === "plugin" ? "codex" : origin],
      version: null,
      conflictState: "none",
      locations: [
        {
          id: `${origin}:${id}`,
          scope,
          origin,
          provider: origin === "plugin" ? "codex" : origin,
          path: `/skills/${id}`,
          pluginId: origin === "plugin" ? "fixture-plugin" : null,
          pluginName: origin === "plugin" ? "Fixture Plugin" : null,
          enabled,
          editable: false,
          fingerprint: id,
          version: null,
        },
      ],
      contentPreview: null,
      previewTruncated: false,
    });
    const catalog: SkillInventory = {
      projectId: project.id,
      scannedAt: project.updatedAt,
      issues: [],
      truncated: false,
      items: [
        makeSkill("active-codex", "codex", "personal", true),
        makeSkill("disabled-plugin", "plugin", "plugin", false),
        makeSkill("library-only", "cnerd-library", "library", false),
      ],
    };

    renderProjectSetup({
      project: { ...project, skillScopeMode: "group" },
      skillInventory: catalog,
    });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));

    expect(
      screen.getByRole("tab", { name: /^Available here 2$/ }),
    ).toBeTruthy();
    expect(screen.getByRole("tab", { name: /^CNERD Library 3$/ })).toBeTruthy();
    expect(screen.getByText("Showing 2 of 2")).toBeTruthy();

    fireEvent.change(
      screen.getByRole("combobox", { name: "Filter skills by status" }),
      { target: { value: "disabled" } },
    );
    expect(screen.getByText("Showing 1 of 2")).toBeTruthy();
    expect(screen.getAllByText("Disabled Plugin").length).toBeGreaterThan(0);
    expect(screen.queryByText("Active Codex")).toBeNull();

    fireEvent.change(
      screen.getByRole("combobox", { name: "Filter skills by status" }),
      { target: { value: "all" } },
    );
    fireEvent.change(
      screen.getByRole("combobox", { name: "Filter skills by provider" }),
      { target: { value: "plugin" } },
    );
    expect(screen.getByText("Showing 1 of 2")).toBeTruthy();
    expect(
      screen.getByRole("tab", { name: /^Available here 2$/ }),
    ).toBeTruthy();
  });

  it.each(["different-content", "unknown-equivalence"] as const)(
    "requires explicit source choice for %s and copies the selected variant",
    async (conflictState) => {
      const paths = ["/tmp/variants/review-a", "/tmp/variants/review-b"];
      const variants: LibraryInventory["items"] = paths.map(
        (sourcePath, index) => ({
          id: `review-${index}`,
          kind: "skill",
          provider: "shared",
          name: "review",
          description: "Review changes.",
          fingerprint: `fingerprint-${index}`,
          sourcePath,
          sourceLocations: [{ path: sourcePath, scope: "global" }],
          scope: "global",
          destinationPath: ".agents/skills/review",
          projectState: "missing",
          contentPreview: `# Review variant ${index === 0 ? "A" : "B"}`,
          previewTruncated: false,
          valid: true,
          fileCount: 1,
          sizeBytes: 100,
          variantCount: 2,
          bundleFiles: [{ path: "SKILL.md", sizeBytes: 100 }],
          projectUsages: [],
        }),
      );
      const library: LibraryInventory = {
        projectId: project.id,
        scanRoots: ["/tmp/variants"],
        managedRoot: "/tmp/managed",
        scannedAt: project.updatedAt,
        items: variants,
        exactCopyCount: 0,
        variantGroupCount: 1,
        warnings: [],
        truncated: false,
      };
      const catalog: SkillInventory = {
        projectId: project.id,
        scannedAt: project.updatedAt,
        issues: [],
        truncated: false,
        items: [
          {
            id: "review",
            name: "review",
            displayName: "Review",
            description: "Review changes.",
            status: "needs-attention",
            providers: ["shared"],
            version: null,
            conflictState,
            locations: paths.map((path, index) => ({
              id: path,
              scope: "library",
              origin: "cnerd-library",
              provider: "shared",
              path,
              pluginId: null,
              pluginName: null,
              enabled: false,
              editable: false,
              fingerprint:
                conflictState === "unknown-equivalence" && index === 0
                  ? null
                  : `fingerprint-${index}`,
              version: null,
            })),
            contentPreview: "# Review variant A",
            previewTruncated: false,
          },
        ],
      };
      const onImportLibraryItem = vi.fn().mockResolvedValue({
        replaced: false,
        projectPath: "/tmp/fixture/.agents/skills/review",
        fingerprint: "fingerprint-1",
      });

      const onInstallBundledSkill = vi.fn();
      const selectedIndex = conflictState === "unknown-equivalence" ? 0 : 1;
      renderProjectSetup({
        project: { ...project, skillScopeMode: "group" },
        library,
        skillInventory: catalog,
        onImportLibraryItem,
        onInstallBundledSkill,
        bundledSkills: [
          {
            name: "review",
            displayName: "Review",
            description: "Bundled variant",
            version: "1.0.0",
            core: false,
            fingerprint: "different-bundled-hash",
            license: "MIT",
            source: "bundled",
            installedState: "missing",
            destinationPath: ".agents/skills/review",
          },
        ],
      });
      fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
      fireEvent.click(screen.getByRole("tab", { name: /^CNERD Library 1$/ }));

      expect(
        screen.getByText(
          "Choose a source location to preview its exact instructions.",
        ),
      ).toBeTruthy();
      expect(
        (
          screen.getByRole("button", {
            name: "Add to project",
          }) as HTMLButtonElement
        ).disabled,
      ).toBe(true);
      expect(onImportLibraryItem).not.toHaveBeenCalled();
      fireEvent.click(
        screen.getByRole("radio", { name: `Use ${paths[selectedIndex]}` }),
      );
      expect(
        screen.getByText(`# Review variant ${selectedIndex === 0 ? "A" : "B"}`),
      ).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: "Add to project" }));

      await waitFor(() =>
        expect(onImportLibraryItem).toHaveBeenCalledWith(
          variants[selectedIndex],
          false,
        ),
      );
      expect(onInstallBundledSkill).not.toHaveBeenCalled();
    },
  );

  it("automatically rediscovers the skill library when Skills is opened", async () => {
    const onRescanLibrary = vi.fn();
    renderProjectSetup({ library: null, onRescanLibrary });

    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));

    await waitFor(() => expect(onRescanLibrary).toHaveBeenCalledOnce());
    expect(screen.getByRole("button", { name: "Rescan library" })).toBeTruthy();
  });

  it("recommends existing skills with evidence and adds only selected items", async () => {
    const recommendations: ProjectRecommendationReport = {
      projectId: project.id,
      scannedAt: "2026-09-08T12:00:00Z",
      projectFingerprint: "fixture-project-fingerprint",
      scanRoots: ["/tmp/skills"],
      warnings: [],
      truncated: false,
      skills: [
        {
          id: "skill:understand-first",
          kind: "skill",
          candidateId: "understand-first",
          name: "Understand First",
          description: "Confirm intent before implementation.",
          sourceKind: "bundled",
          sourcePath: null,
          fingerprint: "understand-fingerprint",
          score: 300,
          reason: "Clarifies intent before consequential project changes.",
          evidence: ["README.md", ".agents/agents/reviewer.md"],
        },
        {
          id: "skill:operational-integrity",
          kind: "skill",
          candidateId: "operational-integrity",
          name: "Operational Integrity",
          description: "Verify consequential operations.",
          sourceKind: "bundled",
          sourcePath: null,
          fingerprint: "operation-fingerprint",
          score: 290,
          reason: "Adds explicit verification and safe operating boundaries.",
          evidence: ["package.json"],
        },
      ],
      agents: [],
    };
    const onAddSkillRecommendation = vi.fn().mockResolvedValue(undefined);
    renderProjectSetup({ recommendations, onAddSkillRecommendation });

    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    fireEvent.click(screen.getByRole("tab", { name: "Discover/Recommend" }));

    expect(
      screen.getByText(
        "Clarifies intent before consequential project changes.",
      ),
    ).toBeTruthy();
    expect(
      screen.getByText("Evidence: README.md · .agents/agents/reviewer.md"),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole("checkbox", { name: "Select Understand First" }),
    );
    fireEvent.click(screen.getByRole("button", { name: /Add selected \(1\)/ }));

    await waitFor(() =>
      expect(onAddSkillRecommendation).toHaveBeenCalledWith(
        recommendations.skills[0],
      ),
    );
    expect(onAddSkillRecommendation).toHaveBeenCalledTimes(1);
  });

  it("keeps skipped recommendation diagnostics compact and actionable", () => {
    const recommendations: ProjectRecommendationReport = {
      projectId: project.id,
      scannedAt: "2026-09-08T12:00:00Z",
      projectFingerprint: "fixture-project-fingerprint",
      scanRoots: ["/Users/test/Documents"],
      warnings: [
        "Scan truncated for /Users/test/Documents after 20000 directories and 12 candidates.",
      ],
      truncated: true,
      libraryScanTruncated: true,
      projectScanTruncated: false,
      conflicts: [
        {
          name: "release-review",
          variants: [
            {
              sourcePath: "/Users/test/one/release-review",
              fingerprint: "aaaaaaaaaaaa",
            },
            {
              sourcePath: "/Users/test/two/release-review",
              fingerprint: "bbbbbbbbbbbb",
            },
          ],
        },
      ],
      scanRootResults: [
        {
          root: "/Users/test/Documents",
          status: "truncated",
          scannedDirectories: 20_000,
          candidateCount: 12,
          truncated: true,
          warnings: [
            "Scan truncated for /Users/test/Documents after 20000 directories and 12 candidates.",
          ],
        },
      ],
      skills: [],
      agents: [],
    };
    renderProjectSetup({ recommendations });

    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    fireEvent.click(screen.getByRole("tab", { name: "Discover/Recommend" }));

    expect(screen.getByText("Review scan details")).toBeTruthy();
    expect(
      screen.getByText("1 ambiguous skill excluded · Scan incomplete"),
    ).toBeTruthy();
    expect(
      screen.queryByText(/release-review has conflicting local variants/),
    ).toBeNull();

    fireEvent.click(screen.getByText("Review scan details"));
    expect(screen.getByText("/Users/test/one/release-review")).toBeTruthy();
    expect(screen.getByText("Broad scan sources")).toBeTruthy();
    expect(screen.getByText(/Stopped after 20,000 folders/)).toBeTruthy();

    fireEvent.click(
      screen.getByRole("button", { name: "Manage scan sources" }),
    );
    expect(
      screen.getByRole("tab", { name: "Import" }).getAttribute("aria-selected"),
    ).toBe("true");
  });

  it("gives Agents matching My, Discover/Recommend, and Import views", async () => {
    const recommendations: ProjectRecommendationReport = {
      projectId: project.id,
      scannedAt: "2026-09-08T12:00:00Z",
      projectFingerprint: "fixture-project-fingerprint",
      scanRoots: ["/tmp/agents"],
      warnings: [],
      truncated: false,
      skills: [],
      agents: [
        {
          id: "agent:frontend-reviewer",
          kind: "agent",
          candidateId: "frontend-reviewer",
          name: "Frontend Reviewer",
          description: "Review user-visible interface changes.",
          sourceKind: "library",
          sourcePath: "/tmp/agents/frontend-reviewer.toml",
          fingerprint: "agent-fingerprint",
          score: 220,
          reason: "The project contains user-interface implementation files.",
          evidence: ["src/App.tsx"],
        },
      ],
    };
    const onAddAgentRecommendation = vi.fn().mockResolvedValue(undefined);
    renderProjectSetup({ recommendations, onAddAgentRecommendation });

    fireEvent.click(screen.getByRole("tab", { name: "Agents" }));
    expect(screen.getByRole("tab", { name: /^My Agents/ })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "Import" })).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: "Discover/Recommend" }));
    expect(
      screen.getByText(
        "The project contains user-interface implementation files.",
      ),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Select recommended" }));
    fireEvent.click(screen.getByRole("button", { name: /Add selected \(1\)/ }));

    await waitFor(() =>
      expect(onAddAgentRecommendation).toHaveBeenCalledWith(
        recommendations.agents[0],
      ),
    );
  });

  it("keeps an explicit retry action when skill discovery fails", () => {
    const onRescanLibrary = vi.fn();
    renderProjectSetup({
      library: null,
      libraryError: "The saved skill folders could not be opened.",
      onRescanLibrary,
    });

    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    const retry = screen.getByRole("button", { name: "Retry library scan" });
    fireEvent.click(retry);

    expect(onRescanLibrary).toHaveBeenCalled();
  });

  it("creates a reusable skill from the Skills tab with the master prompt workflow", async () => {
    const proposedSkill =
      "---\nname: release-proof\ndescription: Verify release artifacts before deployment.\n---\n# Release proof\n\nVerify every required artifact.\n";
    const onRequestNewSkillProposal = vi.fn().mockResolvedValue({
      id: "new-skill-proposal",
      projectId: project.id,
      targetKind: "new-skill",
      targetId: null,
      baseRevision: null,
      draftFingerprint: "brief-fingerprint",
      proposedName: "release-proof",
      proposedDescription: "Verify release artifacts before deployment.",
      proposedInstructions: proposedSkill,
      rationale: "Uses deterministic artifact checks and explicit blockers.",
      runId: "run-new-skill",
      state: "proposed",
      createdAt: "2026-08-29T00:00:00Z",
      updatedAt: "2026-08-29T00:00:00Z",
    });
    const onCreateManagedSkill = vi.fn().mockResolvedValue({
      libraryPath: "/tmp/managed/.agents/skills/release-proof/SKILL.md",
      projectPath: "/tmp/fixture/.agents/skills/release-proof/SKILL.md",
      fingerprint: "release-proof-fingerprint",
    });
    const onSetDefinitionProposalState = vi.fn().mockResolvedValue(undefined);

    renderProjectSetup({
      onRequestNewSkillProposal,
      onCreateManagedSkill,
      onSetDefinitionProposalState,
    });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    fireEvent.click(screen.getByRole("button", { name: "New skill" }));
    fireEvent.change(
      screen.getByRole("textbox", { name: /^What should this skill do?/ }),
      {
        target: {
          value: "Verify every release artifact and report blockers.",
        },
      },
    );
    fireEvent.click(screen.getByRole("button", { name: "Generate skill" }));

    await waitFor(() =>
      expect(onRequestNewSkillProposal).toHaveBeenCalledWith(
        "Verify every release artifact and report blockers.",
        expect.any(String),
      ),
    );
    const skillEditor = await screen.findByRole("textbox", {
      name: "New skill SKILL.md editor",
    });
    expect((skillEditor as HTMLTextAreaElement).value).toBe(proposedSkill);

    fireEvent.click(screen.getByRole("button", { name: "Save skill" }));
    await waitFor(() =>
      expect(onCreateManagedSkill).toHaveBeenCalledWith(
        "release-proof",
        proposedSkill,
        true,
      ),
    );
    expect(onSetDefinitionProposalState).toHaveBeenCalledWith(
      "new-skill-proposal",
      "used",
    );
    expect(
      await screen.findByText("Skill created in the CNERD Library."),
    ).toBeTruthy();
  });

  it("shows only skills in the Skills tab and excludes agents from its count", () => {
    const skill: LibraryInventory["items"][number] = {
      id: "skill-1",
      kind: "skill",
      provider: "shared",
      name: "Release proof",
      description: "Verify releases.",
      fingerprint: "skill-fingerprint",
      sourcePath: "/tmp/managed/.agents/skills/release-proof",
      sourceLocations: [
        {
          path: "/tmp/managed/.agents/skills/release-proof",
          scope: "global",
        },
      ],
      scope: "global",
      destinationPath: ".agents/skills/release-proof",
      projectState: "missing",
      contentPreview:
        "---\nname: release-proof\ndescription: Verify releases.\n---\n# Release proof\n",
      previewTruncated: false,
      valid: true,
      fileCount: 1,
      sizeBytes: 100,
      variantCount: 1,
      bundleFiles: [{ path: "SKILL.md", sizeBytes: 100 }],
      projectUsages: [],
    };
    const agent: LibraryInventory["items"][number] = {
      ...skill,
      id: "agent-1",
      kind: "agent",
      provider: "codex",
      name: "Release Agent",
      sourcePath: "/tmp/managed/.codex/agents/release-agent.toml",
      sourceLocations: [
        {
          path: "/tmp/managed/.codex/agents/release-agent.toml",
          scope: "global",
        },
      ],
      destinationPath: ".codex/agents/release-agent.toml",
      contentPreview:
        'name = "Release Agent"\ndescription = "Verify releases."\ndeveloper_instructions = "Review."',
    };
    const library: LibraryInventory = {
      projectId: project.id,
      scanRoots: ["/tmp/managed"],
      managedRoot: "/tmp/managed",
      scannedAt: "2026-08-29T00:00:00Z",
      exactCopyCount: 0,
      variantGroupCount: 0,
      warnings: [],
      truncated: false,
      items: [agent, skill],
    };

    renderProjectSetup({ library });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));

    expect(screen.getAllByText("Release proof")).toHaveLength(2);
    expect(screen.queryByText("Release Agent")).toBeNull();
    expect(screen.queryByRole("option", { name: "All types" })).toBeNull();
  });

  it("switches between master prompts without discarding unsaved edits", () => {
    renderProjectSetup();

    const masterPromptsTab = screen.getByRole("tab", {
      name: /^Master Prompts/,
    });
    expect(masterPromptsTab.textContent).toContain("4");
    fireEvent.click(masterPromptsTab);
    expect(
      screen.getByRole("tablist", { name: "Master prompt list" }),
    ).toBeTruthy();
    const agentTab = screen.getByRole("tab", { name: /^Agent Creator/ });
    const skillTab = screen.getByRole("tab", { name: /^Skills Creator/ });
    const productReviewTab = screen.getByRole("tab", {
      name: /^Product Review Document Creator/,
    });
    expect(agentTab.getAttribute("aria-selected")).toBe("true");

    const agentEditor = screen.getByRole("textbox", {
      name: "Agent Creator Master Prompt instructions",
    }) as HTMLTextAreaElement;
    fireEvent.change(agentEditor, {
      target: { value: "Unsaved agent prompt" },
    });

    fireEvent.click(skillTab);
    expect(skillTab.getAttribute("aria-selected")).toBe("true");
    expect(
      screen.getByRole("textbox", {
        name: "Skills Creator Master Prompt instructions",
      }),
    ).toBeTruthy();

    fireEvent.click(productReviewTab);
    expect(productReviewTab.getAttribute("aria-selected")).toBe("true");
    expect(
      screen.getByRole("textbox", {
        name: "Product Review Document Creator Master Prompt instructions",
      }),
    ).toBeTruthy();

    fireEvent.click(agentTab);
    expect(
      (
        screen.getByRole("textbox", {
          name: "Agent Creator Master Prompt instructions",
        }) as HTMLTextAreaElement
      ).value,
    ).toBe("Unsaved agent prompt");
  });

  it("asks Codex from the Skills Creator master prompt", async () => {
    const onRequestCreatorPromptAiProposal = vi.fn().mockResolvedValue({
      id: "skill-master-proposal",
      projectId: project.id,
      targetKind: "creator-prompt",
      targetId: "skill",
      baseRevision: null,
      draftFingerprint: "skill-prompt-fingerprint",
      proposedName: "Skills Creator Master Prompt",
      proposedDescription: "Improved reusable skill guidance",
      proposedInstructions: "Improved skill architect prompt",
      rationale: "Adds a deterministic validation step.",
      runId: "run-skill-master",
      state: "proposed",
      createdAt: "2026-08-29T00:00:00Z",
      updatedAt: "2026-08-29T00:00:00Z",
    });
    renderProjectSetup({ onRequestCreatorPromptAiProposal });

    fireEvent.click(screen.getByRole("tab", { name: /^Master Prompts/ }));
    fireEvent.click(screen.getByRole("tab", { name: /^Skills Creator/ }));
    fireEvent.click(screen.getByRole("button", { name: "Ask Codex" }));
    fireEvent.change(
      screen.getByRole("textbox", {
        name: "What should Codex improve about this master prompt?",
      }),
      { target: { value: "Add deterministic validation." } },
    );
    fireEvent.click(screen.getByRole("button", { name: "Generate proposal" }));

    await waitFor(() =>
      expect(onRequestCreatorPromptAiProposal).toHaveBeenCalledWith(
        "skill",
        "Skill prompt",
        "Add deterministic validation.",
        expect.any(String),
      ),
    );
    expect(await screen.findByText("Master prompt proposal")).toBeTruthy();
  });

  it("reopens Product Review Document Creator history in the matching editor", () => {
    const askCodexReplay: AskCodexHistoryEntry = {
      id: "history-prd",
      projectId: project.id,
      projectName: project.name,
      targetKind: "creator-prompt",
      targetId: "product-review",
      targetName: "Product Review Document Creator Master Prompt",
      targetPath: null,
      question: "Strengthen Architect handoff guidance",
      state: "proposed",
      hasProposal: true,
      sessionId: "session-prd",
      runId: "run-prd",
      createdAt: "2026-08-29T00:00:00Z",
      updatedAt: "2026-08-29T00:01:00Z",
      baseName: "Product Review Document Creator Master Prompt",
      baseDescription: "Architect-ready PRD creator",
      baseInstructions: "Product review replay prompt",
      draftFingerprint: "prd-fingerprint",
      proposedName: "Product Review Document Creator Master Prompt",
      proposedDescription: "Architect-ready PRD creator",
      proposedInstructions: "Improved product review prompt",
      rationale: "Improves the handoff.",
      proposalId: "proposal-prd",
      errorSummary: null,
    };

    renderProjectSetup({ askCodexReplay });

    expect(
      screen
        .getByRole("tab", { name: /^Product Review Document Creator/ })
        .getAttribute("aria-selected"),
    ).toBe("true");
    expect(
      (
        screen.getByRole("textbox", {
          name: "Product Review Document Creator Master Prompt instructions",
        }) as HTMLTextAreaElement
      ).value,
    ).toBe("Product review replay prompt");
  });

  it("shows CNERD defaults in Project Definitions with three always on and Loopy off", async () => {
    const onInstallBundledSkill = vi.fn().mockResolvedValue({
      action: "created",
      projectPath: "/tmp/fixture/.agents/skills/loopy",
      globalPath: null,
      backupPath: null,
      fingerprint: "loopy-fingerprint",
    });
    renderProjectSetup({
      bundledSkills: [
        {
          name: "operational-integrity",
          displayName: "Operational Integrity",
          description: "Verify consequential operations.",
          version: "1.0.0",
          core: true,
          fingerprint: "operation-fingerprint",
          license: "CNERD",
          source: "bundled",
          installedState: "missing",
          destinationPath: ".agents/skills/operational-integrity",
        },
        {
          name: "understand-first",
          displayName: "Understand First",
          description: "Confirm intent before implementation.",
          version: "1.0.0",
          core: true,
          fingerprint: "understand-fingerprint",
          license: "CNERD",
          source: "bundled",
          installedState: "missing",
          destinationPath: ".agents/skills/understand-first",
        },
        {
          name: "common-sense-ui",
          displayName: "Common Sense UI",
          description: "Practical UI guidance for user-visible product work.",
          version: "1.0.0",
          core: true,
          fingerprint: "fixture-fingerprint",
          license: "CNERD",
          source: "bundled",
          installedState: "missing",
          destinationPath: ".agents/skills/common-sense-ui/SKILL.md",
        },
        {
          name: "loopy",
          displayName: "Loopy",
          description: "Build bounded repeatable loops.",
          version: "1.0.0",
          core: false,
          fingerprint: "loopy-fingerprint",
          license: "MIT",
          source: "bundled",
          installedState: "missing",
          destinationPath: ".agents/skills/loopy",
        },
      ],
      onInstallBundledSkill,
    });

    expect(
      screen.getByRole("heading", { name: "CNERD defaults" }),
    ).toBeTruthy();
    expect(
      screen.getAllByText("Available to every CNERD session"),
    ).toHaveLength(3);
    const coreCopyButtons = screen.getAllByRole("button", {
      name: "Add copy",
    });
    expect(coreCopyButtons).toHaveLength(3);
    fireEvent.click(coreCopyButtons[0]);
    await waitFor(() =>
      expect(onInstallBundledSkill).toHaveBeenCalledWith(
        expect.objectContaining({ name: "operational-integrity" }),
        false,
      ),
    );
    const loopy = screen.getByRole("switch", { name: "Loopy: off" });
    expect(loopy.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(loopy);
    await waitFor(() =>
      expect(onInstallBundledSkill).toHaveBeenCalledWith(
        expect.objectContaining({ name: "loopy" }),
        false,
      ),
    );

    fireEvent.click(screen.getByRole("tab", { name: /^Skills$/ }));
    expect(
      screen.queryByRole("heading", { name: "CNERD defaults" }),
    ).toBeNull();
    expect(
      screen.getByRole("region", { name: "Available skills" }),
    ).toBeTruthy();
  });

  it("finds a CNERD Core skill once when its source folder is also scanned", () => {
    const bundledSkill = {
      name: "understand-first",
      displayName: "Understand First",
      description: "Confirm intent before implementation.",
      version: "1.0.0",
      core: true,
      fingerprint: "catalog-fingerprint",
      license: "CNERD",
      source: "bundled",
      installedState: "missing",
      destinationPath: ".agents/skills/understand-first",
    };
    const scannedSkill: LibraryInventory["items"][number] = {
      id: "understand-first-scanned",
      kind: "skill",
      provider: "shared",
      name: "Understand First",
      description: "A scanned representation of the protected Core skill.",
      fingerprint: "scanned-variant-fingerprint",
      sourcePath: "/tmp/source/skills/understand-first",
      sourceLocations: [
        {
          path: "/tmp/source/skills/understand-first",
          scope: "global",
        },
      ],
      scope: "global",
      destinationPath: ".agents/skills/understand-first",
      projectState: "missing",
      contentPreview:
        "---\nname: understand-first\ndescription: Confirm intent.\n---\n# Understand First\n",
      previewTruncated: false,
      valid: true,
      fileCount: 1,
      sizeBytes: 100,
      variantCount: 1,
      bundleFiles: [{ path: "SKILL.md", sizeBytes: 100 }],
      projectUsages: [],
    };
    const library: LibraryInventory = {
      projectId: project.id,
      scanRoots: ["/tmp/source"],
      managedRoot: "/tmp/managed",
      scannedAt: "2026-08-31T00:00:00Z",
      exactCopyCount: 0,
      variantGroupCount: 0,
      warnings: [],
      truncated: false,
      items: [scannedSkill],
    };

    renderProjectSetup({ bundledSkills: [bundledSkill], library });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    fireEvent.change(screen.getByRole("searchbox", { name: "Search skills" }), {
      target: { value: "understand" },
    });
    const availableSkills = within(
      screen.getByRole("region", { name: "Available skills" }),
    );
    const results = availableSkills.getAllByRole("button", {
      name: /^Understand First/,
    });
    expect(results).toHaveLength(1);
    fireEvent.click(results[0]);
    expect(
      availableSkills.getByRole("heading", { name: "Understand First" }),
    ).toBeTruthy();
    expect(availableSkills.getAllByText("Always on").length).toBeGreaterThan(0);
  });

  it("turns off Loopy without depending on a matching project inventory row", async () => {
    const loopy = {
      name: "loopy",
      displayName: "Loopy",
      description: "Build bounded repeatable loops.",
      version: "1.0.0",
      core: false,
      fingerprint: "loopy-fingerprint",
      license: "MIT",
      source: "bundled",
      installedState: "exact",
      destinationPath: ".agents/skills/loopy",
    };
    const onRemoveBundledSkill = vi.fn().mockResolvedValue({
      action: "deleted",
      projectPath: "/tmp/fixture/.agents/skills/loopy/SKILL.md",
      globalPath: null,
      backupPath: null,
      fingerprint: loopy.fingerprint,
    });
    renderProjectSetup({
      inventory: { ...inventory, skills: [] },
      bundledSkills: [loopy],
      onRemoveBundledSkill,
    });

    fireEvent.click(screen.getByRole("switch", { name: "Loopy: on" }));

    await waitFor(() =>
      expect(onRemoveBundledSkill).toHaveBeenCalledWith(loopy),
    );
    expect(
      await screen.findByText("Optional CNERD skill removed from this project"),
    ).toBeTruthy();
  });

  it("explains automatic skill sources and only offers to stop scanning added folders", () => {
    const onRemoveLibraryRoot = vi.fn();
    const library: LibraryInventory = {
      projectId: project.id,
      scanRoots: [
        "/Users/test/.agents/skills",
        "/tmp/added-skills",
        "/tmp/cnerd-library",
      ],
      managedRoot: "/tmp/cnerd-library",
      scannedAt: "2026-09-02T00:00:00Z",
      exactCopyCount: 0,
      variantGroupCount: 0,
      warnings: [],
      truncated: false,
      items: [],
    };

    renderProjectSetup({ library, onRemoveLibraryRoot });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    fireEvent.click(screen.getByText("Skill sources"));

    expect(screen.getByText(/files are never deleted/)).toBeTruthy();
    expect(screen.getByText("Shared agent skills")).toBeTruthy();
    expect(screen.getByText("CNERD Library")).toBeTruthy();
    expect(screen.getByText("Automatic")).toBeTruthy();
    expect(screen.getByText("Managed by CNERD")).toBeTruthy();
    expect(
      screen.queryByRole("button", {
        name: "Stop scanning /Users/test/.agents/skills",
      }),
    ).toBeNull();

    fireEvent.click(
      screen.getByRole("button", {
        name: "Stop scanning /tmp/added-skills",
      }),
    );
    expect(onRemoveLibraryRoot).toHaveBeenCalledWith("/tmp/added-skills");
  });

  it("keeps the local skill list and selected skill preview in separate panes", () => {
    const library: LibraryInventory = {
      projectId: project.id,
      scanRoots: ["/tmp/skills"],
      managedRoot: "/tmp/skills",
      scannedAt: "2026-08-28T00:00:00Z",
      exactCopyCount: 0,
      variantGroupCount: 0,
      warnings: [],
      truncated: false,
      items: [
        {
          id: "skill-alpha",
          kind: "skill",
          provider: "shared",
          name: "Alpha skill",
          description: "First skill description",
          fingerprint: "alpha-fingerprint",
          sourcePath: "/tmp/skills/alpha/SKILL.md",
          sourceLocations: [
            { path: "/tmp/skills/alpha/SKILL.md", scope: "global" },
          ],
          scope: "global",
          destinationPath: ".agents/skills/alpha/SKILL.md",
          projectState: "missing",
          contentPreview: "# Alpha",
          previewTruncated: false,
          valid: true,
          fileCount: 1,
          sizeBytes: 100,
          variantCount: 1,
          bundleFiles: [{ path: "SKILL.md", sizeBytes: 100 }],
          projectUsages: [],
        },
        {
          id: "skill-beta",
          kind: "skill",
          provider: "shared",
          name: "Beta skill",
          description: "Second skill description",
          fingerprint: "beta-fingerprint",
          sourcePath: "/tmp/skills/beta/SKILL.md",
          sourceLocations: [
            { path: "/tmp/skills/beta/SKILL.md", scope: "global" },
          ],
          scope: "global",
          destinationPath: ".agents/skills/beta/SKILL.md",
          projectState: "missing",
          contentPreview: "# Beta",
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

    renderProjectSetup({ library });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));

    const browser = screen.getByRole("region", {
      name: "Available skills",
    });
    const list = within(browser).getByRole("navigation", {
      name: "Available skills list",
    });
    const firstPreview = within(browser).getByRole("article");
    expect(
      within(firstPreview).getByRole("heading", { name: "Alpha skill" }),
    ).toBeTruthy();

    firstPreview.scrollTop = 120;
    fireEvent.click(within(list).getByRole("button", { name: /^Beta skill/ }));

    const secondPreview = within(browser).getByRole("article");
    expect(secondPreview).not.toBe(firstPreview);
    expect(secondPreview.scrollTop).toBe(0);
    expect(
      within(secondPreview).getByRole("heading", { name: "Beta skill" }),
    ).toBeTruthy();
  });

  it("groups named variants and exposes resizable file, project, and wrap details", () => {
    const first: LibraryInventory["items"][number] = {
      id: "common-sense-ui-a",
      kind: "skill",
      provider: "shared",
      name: "common-sense-ui",
      description: "Apply practical interface judgment.",
      fingerprint: "aaa1111-fingerprint",
      sourcePath: "/tmp/managed/.agents/skills/common-sense-ui",
      sourceLocations: [
        {
          path: "/tmp/managed/.agents/skills/common-sense-ui",
          scope: "global",
        },
      ],
      scope: "global",
      destinationPath: ".agents/skills/common-sense-ui",
      projectState: "linked",
      contentPreview:
        "---\nname: common-sense-ui\ndescription: Apply practical interface judgment.\n---\n# UI\nA long line that should wrap by default.\n",
      previewTruncated: false,
      valid: true,
      fileCount: 6,
      sizeBytes: 1_200,
      variantCount: 2,
      bundleFiles: Array.from({ length: 6 }, (_, index) => ({
        path: index === 0 ? "SKILL.md" : `references/guide-${index}.md`,
        sizeBytes: 200,
      })),
      projectUsages: [
        {
          projectId: project.id,
          projectName: project.name,
          workspacePath: project.workspacePath,
          skillPath: "/tmp/fixture/.agents/skills/common-sense-ui",
          relationship: "linked",
        },
      ],
    };
    const second: LibraryInventory["items"][number] = {
      ...first,
      id: "common-sense-ui-b",
      fingerprint: "bbb2222-fingerprint",
      sourcePath: "/tmp/external/.agents/skills/common-sense-ui",
      sourceLocations: [
        {
          path: "/tmp/external/.agents/skills/common-sense-ui",
          scope: "global",
        },
      ],
      projectState: "missing",
      fileCount: 7,
      sizeBytes: 1_400,
      bundleFiles: [
        ...first.bundleFiles,
        { path: "references/accessibility.md", sizeBytes: 200 },
      ],
      projectUsages: [],
    };
    const library: LibraryInventory = {
      projectId: project.id,
      scanRoots: ["/tmp/managed", "/tmp/external"],
      managedRoot: "/tmp/managed",
      scannedAt: "2026-08-31T00:00:00Z",
      exactCopyCount: 0,
      variantGroupCount: 1,
      warnings: [],
      truncated: false,
      items: [first, second],
    };

    renderProjectSetup({ library });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));

    const group = screen.getByRole("group", {
      name: "common-sense-ui variants",
    });
    expect(
      within(group).getByRole("button", {
        name: "common-sense-ui, version aaa1111, 6 files",
      }),
    ).toBeTruthy();
    expect(
      within(group).getByRole("button", {
        name: "common-sense-ui, version bbb2222, 7 files",
      }),
    ).toBeTruthy();

    fireEvent.click(screen.getByText(/^Details · 6 files · 1 project$/));
    const bundleFiles = screen.getByRole("region", { name: "Bundle files" });
    expect(within(bundleFiles).getAllByRole("listitem")).toHaveLength(6);
    const projectUsage = screen.getByRole("region", {
      name: "Projects using this skill",
    });
    expect(within(projectUsage).getByText(project.name)).toBeTruthy();
    expect(screen.getByText(/Drag the lower-right edge/)).toBeTruthy();

    const preview = screen.getByLabelText("common-sense-ui definition preview");
    const wrapButton = screen.getByRole("button", { name: "Wrap lines" });
    expect(wrapButton.getAttribute("aria-pressed")).toBe("true");
    expect(preview.classList.contains("is-wrapped")).toBe(true);
    fireEvent.click(wrapButton);
    expect(wrapButton.getAttribute("aria-pressed")).toBe("false");
    expect(preview.classList.contains("is-wrapped")).toBe(false);
  });

  it("edits and saves a managed skill in the compact Skills Manager", async () => {
    const item: LibraryInventory["items"][number] = {
      id: "skill-android-audio",
      kind: "skill",
      provider: "shared",
      name: "android-audio-review",
      description: "Review Android audio changes for lifecycle safety.",
      fingerprint: "android-skill-fingerprint",
      sourcePath: "/tmp/managed/.agents/skills/android-audio-review",
      sourceLocations: [
        {
          path: "/tmp/managed/.agents/skills/android-audio-review",
          scope: "global",
        },
      ],
      scope: "global",
      destinationPath: ".agents/skills/android-audio-review",
      projectState: "missing",
      contentPreview:
        "---\nname: android-audio-review\ndescription: Review Android audio changes for lifecycle safety.\n---\n# Android audio review\n",
      previewTruncated: false,
      valid: true,
      fileCount: 1,
      sizeBytes: 658,
      variantCount: 1,
      bundleFiles: [{ path: "SKILL.md", sizeBytes: 658 }],
      projectUsages: [],
    };
    const library: LibraryInventory = {
      projectId: project.id,
      scanRoots: ["/tmp/managed"],
      managedRoot: "/tmp/managed",
      scannedAt: "2026-08-29T00:00:00Z",
      exactCopyCount: 1,
      variantGroupCount: 0,
      warnings: [],
      truncated: false,
      items: [item],
    };
    const onSaveManagedLibraryDefinition = vi.fn().mockResolvedValue({
      action: "saved",
      sourcePath: item.sourcePath,
      fingerprint: "saved-fingerprint",
      backupPath: "/tmp/backups/android-audio-review/SKILL.md",
    });
    const onRequestManagedLibraryDefinitionAiReview = vi
      .fn()
      .mockResolvedValue({
        id: "proposal-1",
        projectId: project.id,
        targetKind: "library-skill",
        targetId: item.sourcePath,
        baseRevision: null,
        draftFingerprint: "draft-fingerprint",
        proposedName: item.name,
        proposedDescription: item.description,
        proposedInstructions: `${item.contentPreview}\n## Verification\nConfirm lifecycle safety.\n`,
        rationale: "Adds explicit lifecycle verification.",
        runId: "run-12345678",
        state: "proposed",
        createdAt: "2026-08-29T00:00:00Z",
        updatedAt: "2026-08-29T00:00:00Z",
      });

    renderProjectSetup({
      library,
      onSaveManagedLibraryDefinition,
      onRequestManagedLibraryDefinitionAiReview,
    });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));

    expect(screen.getByText("Skills Manager")).toBeTruthy();
    expect(screen.getByText("Shared skill")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Ask Codex" }));
    fireEvent.change(
      screen.getByRole("textbox", { name: "What should Codex improve?" }),
      { target: { value: "Strengthen lifecycle verification." } },
    );
    fireEvent.click(screen.getByRole("button", { name: "Generate proposal" }));
    await waitFor(() =>
      expect(onRequestManagedLibraryDefinitionAiReview).toHaveBeenCalledWith(
        item,
        item.sourcePath,
        item.contentPreview,
        "Strengthen lifecycle verification.",
        expect.any(String),
      ),
    );
    expect(await screen.findByText("AI library proposal")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Reject" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));

    const editor = screen.getByRole("textbox", {
      name: "android-audio-review definition editor",
    });
    const updated = `${item.contentPreview}\n## Verification\nConfirm lifecycle safety.\n`;
    fireEvent.change(editor, { target: { value: updated } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() =>
      expect(onSaveManagedLibraryDefinition).toHaveBeenCalledWith(
        item,
        item.sourcePath,
        updated,
      ),
    );
    expect(
      await screen.findByText(/CNERD Library definition saved/),
    ).toBeTruthy();
  });

  it("offers location, link, duplicate, and dependency-aware delete actions for a managed skill", async () => {
    const item: LibraryInventory["items"][number] = {
      id: "managed-release-proof",
      kind: "skill",
      provider: "shared",
      name: "release-proof",
      description: "Verify release artifacts before deployment.",
      fingerprint: "release-proof-fingerprint",
      sourcePath: "/tmp/managed/.agents/skills/release-proof",
      sourceLocations: [
        {
          path: "/tmp/managed/.agents/skills/release-proof",
          scope: "global",
        },
      ],
      scope: "global",
      destinationPath: ".agents/skills/release-proof",
      projectState: "missing",
      contentPreview:
        "---\nname: release-proof\ndescription: Verify releases.\n---\n# Release proof\n",
      previewTruncated: false,
      valid: true,
      fileCount: 2,
      sizeBytes: 640,
      variantCount: 1,
      bundleFiles: [
        { path: "SKILL.md", sizeBytes: 512 },
        { path: "references/checklist.md", sizeBytes: 128 },
      ],
      projectUsages: [
        {
          projectId: project.id,
          projectName: project.name,
          workspacePath: project.workspacePath,
          skillPath: "/tmp/fixture/.agents/skills/release-proof",
          relationship: "linked",
        },
        {
          projectId: "project-copy",
          projectName: "Release sandbox",
          workspacePath: "/tmp/release-sandbox",
          skillPath: "/tmp/release-sandbox/.agents/skills/release-proof",
          relationship: "copy",
        },
      ],
    };
    const library: LibraryInventory = {
      projectId: project.id,
      scanRoots: ["/tmp/managed"],
      managedRoot: "/tmp/managed",
      scannedAt: "2026-08-29T00:00:00Z",
      exactCopyCount: 0,
      variantGroupCount: 0,
      warnings: [],
      truncated: false,
      items: [item],
    };
    const onLinkLibrarySkill = vi.fn().mockResolvedValue({
      action: "linked",
      projectPath: "/tmp/fixture/.agents/skills/release-proof",
      globalPath: item.sourcePath,
      backupPath: null,
      fingerprint: item.fingerprint,
    });
    const onDuplicateManagedSkill = vi.fn().mockResolvedValue({
      action: "duplicated",
      sourcePath: "/tmp/managed/.agents/skills/release-proof-copy",
      fingerprint: "release-proof-copy-fingerprint",
      backupPath: null,
    });
    const onDeleteManagedSkill = vi.fn().mockResolvedValue({
      action: "deleted",
      sourcePath: item.sourcePath,
      fingerprint: item.fingerprint,
      backupPath: "/tmp/backups/release-proof",
    });
    const onOpenLibrarySkillLocation = vi.fn().mockResolvedValue(undefined);
    renderProjectSetup({
      library,
      onLinkLibrarySkill,
      onDuplicateManagedSkill,
      onDeleteManagedSkill,
      onOpenLibrarySkillLocation,
    });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    const skillButton = screen.getByRole("button", { name: /^release-proof/ });

    fireEvent.contextMenu(skillButton, { clientX: 120, clientY: 180 });
    const menu = screen.getByRole("menu");
    expect(within(menu).getByText("1 linked project")).toBeTruthy();
    expect(within(menu).getByText(project.name)).toBeTruthy();
    expect(within(menu).getByText("1 independent copy")).toBeTruthy();
    fireEvent.click(screen.getByRole("menuitem", { name: "Reveal in Finder" }));
    await waitFor(() =>
      expect(onOpenLibrarySkillLocation).toHaveBeenCalledWith(
        item,
        item.sourcePath,
        "reveal",
      ),
    );

    fireEvent.contextMenu(skillButton, { clientX: 120, clientY: 180 });
    fireEvent.click(
      screen.getByRole("menuitem", { name: "Open Terminal Here" }),
    );
    await waitFor(() =>
      expect(onOpenLibrarySkillLocation).toHaveBeenCalledWith(
        item,
        item.sourcePath,
        "terminal",
      ),
    );

    fireEvent.contextMenu(skillButton, { clientX: 120, clientY: 180 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Link to project" }));
    await waitFor(() => expect(onLinkLibrarySkill).toHaveBeenCalledWith(item));

    fireEvent.contextMenu(skillButton, { clientX: 120, clientY: 180 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Duplicate skill" }));
    await waitFor(() =>
      expect(onDuplicateManagedSkill).toHaveBeenCalledWith(item),
    );

    fireEvent.contextMenu(skillButton, { clientX: 120, clientY: 180 });
    fireEvent.click(
      screen.getByRole("menuitem", { name: "Delete from CNERD Library…" }),
    );
    expect(
      screen.getByText(
        /complete master bundle will move to a recoverable backup/,
      ),
    ).toBeTruthy();
    expect(
      screen.getByText(/1 live project link will be removed/),
    ).toBeTruthy();
    expect(
      screen.getByText(/1 independent project copy will remain unchanged/),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Delete skill" }));
    await waitFor(() =>
      expect(onDeleteManagedSkill).toHaveBeenCalledWith(item),
    );
  });

  it("requires pinned skill details before review and exact-copy import", async () => {
    const item: GitHubSourceInspection["items"][number] = {
      id: "skill:src/skills/release-proof/SKILL.md",
      kind: "skill",
      provider: "shared",
      name: "release-proof",
      sourcePath: "src/skills/release-proof/SKILL.md",
      destinationPath: ".agents/skills/release-proof",
      fingerprint: "github-release-proof-fingerprint",
      fileCount: 3,
      sizeBytes: 1_024,
      projectState: "missing",
      reviewStatus: "unreviewed",
      findings: [],
      structurallyBlocked: false,
    };
    const source: GitHubSourceInspection = {
      id: "github-source-1",
      projectId: project.id,
      repositoryUrl: "https://github.com/example/skills",
      owner: "example",
      repository: "skills",
      requestedRef: "main",
      resolvedCommit: "1234567890abcdef1234567890abcdef12345678",
      selectedPath: "",
      license: "MIT",
      signatureStatus: "not-verified",
      state: "unreviewed",
      findings: [],
      items: [item],
      inspectedAt: "2026-08-29T00:00:00Z",
    };
    const reviewedSource: GitHubSourceInspection = {
      ...source,
      state: "reviewed",
      items: [{ ...item, reviewStatus: "reviewed" }],
    };
    const onLoadGitHubSourceItemDetail = vi.fn().mockResolvedValue({
      sourceId: source.id,
      itemId: item.id,
      fingerprint: item.fingerprint,
      documents: [
        {
          label: "SKILL.md",
          path: item.sourcePath,
          contents: "# Release proof\n\nVerify every release artifact.",
          truncated: false,
        },
        {
          label: "README",
          path: "README.md",
          contents: "# Example skills repository",
          truncated: false,
        },
      ],
      files: [
        { path: "SKILL.md", sizeBytes: 512 },
        { path: "agents/openai.yaml", sizeBytes: 256 },
      ],
      filesTruncated: false,
    });
    const onReviewGitHubSourceItems = vi.fn().mockResolvedValue(reviewedSource);
    const onImportGitHubSourceItem = vi.fn().mockResolvedValue({
      targetPath: "/tmp/fixture/.agents/skills/release-proof",
      fingerprint: item.fingerprint,
      replaced: false,
      backupPath: null,
    });
    const rendered = renderProjectSetup({
      githubSources: [source],
      skillInventory: {
        projectId: project.id,
        scannedAt: "2026-08-29T00:00:00Z",
        items: [],
        issues: [],
        truncated: false,
      },
      onLoadGitHubSourceItemDetail,
      onReviewGitHubSourceItems,
      onImportGitHubSourceItem,
    });

    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));
    fireEvent.click(screen.getByRole("tab", { name: "Import" }));
    fireEvent.click(screen.getByRole("checkbox"));
    const acknowledgement = screen.getByLabelText(
      /I opened the definition details/,
    ) as HTMLInputElement;
    const importButton = screen.getByRole("button", {
      name: "Import exact copy",
    }) as HTMLButtonElement;
    expect(acknowledgement.disabled).toBe(true);
    expect(importButton.disabled).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "View details" }));
    expect(
      await screen.findByText(/Verify every release artifact/),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: "README" }));
    expect(screen.getByText(/Example skills repository/)).toBeTruthy();
    expect(acknowledgement.disabled).toBe(false);

    fireEvent.click(acknowledgement);
    fireEvent.click(
      screen.getByRole("button", { name: "Mark reviewed for this version" }),
    );
    await waitFor(() =>
      expect(onReviewGitHubSourceItems).toHaveBeenCalledWith(source.id, [
        item.id,
      ]),
    );

    rendered.rerender(
      <ProjectSetupDialog
        {...rendered.props}
        githubSources={[reviewedSource]}
      />,
    );
    expect(importButton.disabled).toBe(false);
    fireEvent.click(importButton);
    await waitFor(() =>
      expect(onImportGitHubSourceItem).toHaveBeenCalledWith(
        reviewedSource,
        reviewedSource.items[0],
        false,
      ),
    );
  });

  it("requires an external definition to be copied before editing", async () => {
    const item: LibraryInventory["items"][number] = {
      id: "external-skill",
      kind: "skill",
      provider: "shared",
      name: "External skill",
      description: "A discovered definition owned by another folder.",
      fingerprint: "external-fingerprint",
      sourcePath: "/tmp/external/.agents/skills/external/SKILL.md",
      sourceLocations: [
        {
          path: "/tmp/external/.agents/skills/external/SKILL.md",
          scope: "global",
        },
      ],
      scope: "global",
      destinationPath: ".agents/skills/external/SKILL.md",
      projectState: "missing",
      contentPreview: "# External skill",
      previewTruncated: false,
      valid: true,
      fileCount: 1,
      sizeBytes: 120,
      variantCount: 1,
      bundleFiles: [{ path: "SKILL.md", sizeBytes: 120 }],
      projectUsages: [],
    };
    const library: LibraryInventory = {
      projectId: project.id,
      scanRoots: ["/tmp/managed", "/tmp/external"],
      managedRoot: "/tmp/managed",
      scannedAt: "2026-08-29T00:00:00Z",
      exactCopyCount: 0,
      variantGroupCount: 0,
      warnings: [],
      truncated: false,
      items: [item],
    };
    const onCopyLibraryItemToManaged = vi.fn().mockResolvedValue({
      action: "copied",
      sourcePath: "/tmp/managed/.agents/skills/external/SKILL.md",
      fingerprint: item.fingerprint,
      backupPath: null,
    });
    const onClose = vi.fn();

    renderProjectSetup({ library, onCopyLibraryItemToManaged, onClose });
    fireEvent.click(screen.getByRole("tab", { name: "Skills" }));

    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
    const skillButton = screen.getByRole("button", { name: /^External skill/ });
    fireEvent.contextMenu(skillButton, { clientX: 120, clientY: 180 });
    expect(
      screen.queryByRole("menuitem", {
        name: "Delete from CNERD Library…",
      }),
    ).toBeNull();
    expect(
      screen.getByRole("menuitem", { name: "Reveal in Finder" }),
    ).toBeTruthy();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.click(
      screen.getByRole("button", { name: "Copy to CNERD Library" }),
    );

    await waitFor(() =>
      expect(onCopyLibraryItemToManaged).toHaveBeenCalledWith(item),
    );
    expect(
      await screen.findByText("Editable CNERD Library copy created"),
    ).toBeTruthy();
  });

  it("unlinks a linked agent from Project Definitions without deleting its library master", async () => {
    const linkedAgent = {
      id: "agent:.codex/agents/release-reviewer.toml",
      kind: "agent",
      name: "Release Reviewer",
      description: "Review releases before shipping.",
      path: ".codex/agents/release-reviewer.toml",
      contentPreview:
        'name = "Release Reviewer"\ndescription = "Review releases before shipping."\ndeveloper_instructions = "# Role\\n\\nReview the release.\\n\\n## Verification\\n\\nRun the tests."',
      previewTruncated: false,
      valid: true,
      metadata: ["Provider: Codex"],
      scope: "linked",
      editable: false,
      linkedSource: "/tmp/library/release-reviewer.toml",
    };
    const result = {
      action: "unlinked-agent",
      projectPath: "/tmp/fixture/.codex/agents/release-reviewer.toml",
      globalPath: "/tmp/library/release-reviewer.toml",
      backupPath: null,
      fingerprint: "fixture",
    };
    const onUnlinkProjectAgent = vi.fn().mockResolvedValue(result);
    renderProjectSetup({
      inventory: { ...inventory, agents: [linkedAgent] },
      onUnlinkProjectAgent,
    });

    expect(
      screen
        .getByLabelText("Release Reviewer file preview")
        .classList.contains("project-definition-source-preview"),
    ).toBe(true);
    const preview = screen.getByLabelText("Release Reviewer file preview");
    expect(preview.textContent).toContain(
      'developer_instructions = """\n# Role\n\nReview the release.',
    );
    expect(preview.textContent).not.toContain("\\n");
    expect(screen.queryByRole("button", { name: "Ask Codex" })).toBeNull();

    fireEvent.contextMenu(
      screen.getByTitle("Project definition · right-click for actions"),
      { clientX: 120, clientY: 180 },
    );
    expect(
      screen.queryByRole("menuitem", { name: "Make project copy" }),
    ).toBeNull();
    expect(
      screen.queryByRole("menuitem", { name: /Delete from project/ }),
    ).toBeNull();
    fireEvent.click(
      screen.getByRole("menuitem", { name: "Unlink from project" }),
    );

    await waitFor(() =>
      expect(onUnlinkProjectAgent).toHaveBeenCalledWith(linkedAgent),
    );
    expect(
      await screen.findByText("Agent unlinked; library master preserved"),
    ).toBeTruthy();
  });

  it("moves a project-owned agent into the local Agent Library after confirmation", async () => {
    const projectAgent = {
      id: "agent:.codex/agents/release-reviewer.toml",
      kind: "agent",
      name: "Release Reviewer",
      description: "Review releases before shipping.",
      path: ".codex/agents/release-reviewer.toml",
      contentPreview: 'name = "Release Reviewer"',
      previewTruncated: false,
      valid: true,
      metadata: ["Provider: Codex"],
      scope: "project",
      editable: true,
      linkedSource: null,
    };
    const result = {
      action: "moved-agent",
      projectPath: "/tmp/fixture/.codex/agents/release-reviewer.toml",
      globalPath: "/tmp/library/release-reviewer.toml",
      backupPath: "/tmp/backups/release-reviewer.toml",
      fingerprint: "fixture",
    };
    const onMoveProjectAgentToLibrary = vi.fn().mockResolvedValue(result);
    renderProjectSetup({
      inventory: { ...inventory, agents: [projectAgent] },
      onMoveProjectAgentToLibrary,
    });

    fireEvent.contextMenu(
      screen.getByTitle("Project definition · right-click for actions"),
      { clientX: 120, clientY: 180 },
    );
    fireEvent.click(
      screen.getByRole("menuitem", { name: "Move to Agent Library…" }),
    );
    expect(
      screen.getByText(
        /preserves and verifies the complete source definition before removing the project copy/,
      ),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: "Move to Agent Library" }),
    );

    await waitFor(() =>
      expect(onMoveProjectAgentToLibrary).toHaveBeenCalledWith(projectAgent),
    );
    expect(
      await screen.findByText(/Agent moved to the local CNERD Library/),
    ).toBeTruthy();
  });

  it("deletes only a project-owned agent after destructive confirmation", async () => {
    const projectAgent = {
      id: "agent:.claude/agents/tester.md",
      kind: "agent",
      name: "Project Tester",
      description: "Test this project.",
      path: ".claude/agents/tester.md",
      contentPreview: "---\ndescription: Test this project.\n---\nRun tests.",
      previewTruncated: false,
      valid: true,
      metadata: ["Provider: Claude"],
      scope: "project",
      editable: true,
      linkedSource: null,
    };
    const result = {
      action: "deleted",
      projectPath: "/tmp/fixture/.claude/agents/tester.md",
      globalPath: null,
      backupPath: "/tmp/backups/tester.md",
      fingerprint: "fixture",
    };
    const onDeleteProjectAgent = vi.fn().mockResolvedValue(result);
    renderProjectSetup({
      inventory: { ...inventory, agents: [projectAgent] },
      onDeleteProjectAgent,
    });

    fireEvent.contextMenu(
      screen.getByTitle("Project definition · right-click for actions"),
      { clientX: 120, clientY: 180 },
    );
    fireEvent.click(
      screen.getByRole("menuitem", { name: "Delete from project…" }),
    );
    expect(
      screen.getByText(/Agents already in your local library are not changed/),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: "Delete project copy" }),
    );

    await waitFor(() =>
      expect(onDeleteProjectAgent).toHaveBeenCalledWith(projectAgent),
    );
  });
});

describe("portable skill navigation", () => {
  it("shows six skills once and keeps each provider file editable", async () => {
    const skills = [
      "build-deploy-install",
      "common-sense-ui",
      "context-efficiency",
      "minimal-change",
      "operational-integrity",
      "understand-first",
    ].flatMap((name) =>
      ["agents", "claude"].map((provider) => ({
        id: `${provider}-${name}`,
        kind: "skill",
        name,
        description: "Fixture skill",
        path: `.${provider}/skills/${name}/SKILL.md`,
        contentPreview: `---\nname: ${name}\ndescription: Fixture skill\n---\n${provider} instructions`,
        previewTruncated: false,
        valid: true,
        metadata: [],
        scope: "project",
        editable: true,
        linkedSource: null,
      })),
    );
    const onSaveProjectDefinition = vi.fn().mockResolvedValue({
      action: "saved",
      projectPath: skills[1].path,
      fingerprint: "updated",
    });
    renderProjectSetup({
      inventory: { ...inventory, skills },
      onSaveProjectDefinition,
    });
    const section = screen
      .getByText("Portable skill files")
      .closest("section")!;
    expect(within(section).getAllByRole("button")).toHaveLength(6);
    expect(within(section).getByText("6")).toBeTruthy();
    expect(screen.getByText(/6 portable definitions/)).toBeTruthy();
    fireEvent.click(
      within(section).getByRole("button", { name: /build-deploy-install/ }),
    );
    fireEvent.change(screen.getByLabelText("Skill file location"), {
      target: { value: skills[1].id },
    });
    expect(
      screen.getByLabelText("build-deploy-install file preview").textContent,
    ).toContain("claude instructions");
    expect(within(section).getAllByRole("button")).toHaveLength(6);
    fireEvent.click(screen.getByRole("button", { name: "Edit project skill" }));
    expect(
      (screen.getByLabelText("Skill file location") as HTMLSelectElement)
        .disabled,
    ).toBe(true);
    fireEvent.change(screen.getByLabelText("SKILL.md"), {
      target: { value: "Updated instructions" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() =>
      expect(onSaveProjectDefinition).toHaveBeenCalledWith(
        skills[1],
        "Updated instructions",
      ),
    );
  });
});
