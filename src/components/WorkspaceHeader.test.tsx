// @vitest-environment jsdom

import { afterEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import type { ComponentProps } from "react";
import type {
  AgentProfile,
  Project,
  RepositoryStatus,
} from "../modules/core/types";
import { switchAppProfile } from "../modules/core/app-profile";
import { DEFAULT_APPEARANCE_PREFERENCES } from "../modules/preferences/appearance";
import { WorkspaceHeader } from "./WorkspaceHeader";

vi.mock("../modules/core/app-profile", () => ({
  loadAppProfile: async () => ({
    id: "normal",
    name: "Normal",
    dataDirectory: "/fixture/normal",
    canSwitch: true,
  }),
  switchAppProfile: vi.fn().mockResolvedValue(false),
}));

const project: Project = {
  id: "project-1",
  name: "CNERD",
  workspacePath: "/tmp/cnerd",
  workspaceKind: "git",
  branch: "main",
  isDirty: false,
  createdAt: "now",
  updatedAt: "now",
  defaultProviderId: "codex",
};

const profile: AgentProfile = {
  id: "builder",
  projectId: project.id,
  role: "builder",
  kind: "builtin",
  state: "active",
  baseRole: "builder",
  name: "Builder",
  description: "Build changes",
  baseInstructions: "",
  additionalInstructions: "",
  instructions: "Build changes",
  sandboxMode: "workspace-write",
  contextFileLimit: 8,
  contextTokenBudget: 16_000,
  runSeconds: 900,
  toolCallLimit: 20,
  isDefault: true,
  revision: 1,
  createdAt: "now",
  updatedAt: "now",
};

const repositoryStatus: RepositoryStatus = {
  projectId: project.id,
  workspaceKind: "git",
  branch: "main",
  detached: false,
  dirty: true,
  changedFileCount: 24,
  stagedFileCount: 3,
  untrackedFileCount: 2,
  conflictedFileCount: 0,
  additions: 1284,
  deletions: 416,
  upstream: "origin/main",
  remoteName: "origin",
  ahead: 4,
  behind: 0,
  canCommit: true,
  canPull: false,
  canPush: true,
  changes: [],
  truncated: false,
};

afterEach(cleanup);

function headerProps(
  overrides: Partial<ComponentProps<typeof WorkspaceHeader>> = {},
): ComponentProps<typeof WorkspaceHeader> {
  return {
    project,
    repositoryStatus: null,
    appearancePreferences: DEFAULT_APPEARANCE_PREFERENCES,
    projectSetup: null,
    projectSetupBusy: false,
    profiles: [profile],
    selectedProfile: profile,
    session: null,
    hasLiveSession: false,
    runState: "idle",
    startingSession: false,
    refreshing: false,
    interactionBusy: false,
    overallWorking: false,
    activeWorkflow: null,
    pendingScheduleCount: 0,
    pendingApprovalCount: 0,
    schedulerOpen: false,
    workflowOpen: false,
    projectSetupOpen: false,
    settingsOpen: false,
    approvalOpen: false,
    repositoryOpen: false,
    leftPaneOpen: true,
    rightPaneOpen: false,
    canNavigateBack: false,
    canNavigateForward: false,
    onToggleLeftPane: vi.fn(),
    onToggleRightPane: vi.fn(),
    onNavigateBack: vi.fn(),
    onNavigateForward: vi.fn(),
    onOpenApproval: vi.fn(),
    onOpenRepository: vi.fn(),
    onOpenSettings: vi.fn(),
    onStartSession: vi.fn(),
    onRefresh: vi.fn(),
    onOpenProjectSetup: vi.fn(),
    onSelectProfile: vi.fn(),
    onStartProfileSession: vi.fn(),
    onOpenWorkflow: vi.fn(),
    onOpenScheduler: vi.fn(),
    ...overrides,
  };
}

it("shows a counted approval flag only while approval is required", () => {
  const onOpenApproval = vi.fn();
  const { rerender } = render(
    <WorkspaceHeader {...headerProps({ onOpenApproval })} />,
  );

  expect(
    screen.queryByRole("button", { name: /approval.*required/i }),
  ).toBeNull();

  rerender(
    <WorkspaceHeader
      {...headerProps({ pendingApprovalCount: 2, onOpenApproval })}
    />,
  );

  const approvalButton = screen.getByRole("button", {
    name: "2 approvals required, open approval panel",
  });
  expect(within(approvalButton).getByText("2")).not.toBeNull();
  fireEvent.click(approvalButton);
  expect(onOpenApproval).toHaveBeenCalledOnce();
});

it("distinguishes an empty project agent list from loading", () => {
  const { rerender } = render(
    <WorkspaceHeader
      {...headerProps({
        profiles: [],
        selectedProfile: null,
        profilesLoading: false,
      })}
    />,
  );

  expect(
    screen.getByRole("option", { name: "No active project agents" }),
  ).toBeTruthy();

  rerender(
    <WorkspaceHeader
      {...headerProps({
        profiles: [],
        selectedProfile: null,
        profilesLoading: true,
      })}
    />,
  );
  expect(screen.getByRole("option", { name: "Loading agents…" })).toBeTruthy();
});

it("does not display the first profile when no profile is actually selected", () => {
  render(
    <WorkspaceHeader
      {...headerProps({
        profiles: [profile],
        selectedProfile: null,
      })}
    />,
  );

  const select = screen.getByRole("combobox", {
    name: "Agent profile for the new session",
  }) as HTMLSelectElement;
  expect(select.value).toBe("");
  expect(select.selectedOptions[0]?.textContent).toBe("Select an agent");
});

it("reports a catalog failure in the profile selector", () => {
  render(
    <WorkspaceHeader
      {...headerProps({
        profiles: [],
        selectedProfile: null,
        agentCatalogStatus: "error",
      })}
    />,
  );

  expect(
    screen.getByRole("option", { name: "Agents unavailable" }),
  ).toBeTruthy();
});

it("keeps global Settings available without a selected project", () => {
  const onOpenSettings = vi.fn();
  render(
    <WorkspaceHeader
      {...headerProps({
        project: null,
        profiles: [],
        selectedProfile: null,
        settingsOpen: true,
        onOpenSettings,
      })}
    />,
  );

  const settings = screen.getByRole("button", {
    name: "Return to workspace from Settings",
  });
  expect(settings.getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(settings);
  expect(onOpenSettings).toHaveBeenCalledOnce();
  expect(screen.queryByRole("button", { name: /Start .* session/ })).toBeNull();
});

it("keeps local project identity on one title line without the app label", () => {
  const localProject = {
    ...project,
    name: "AIAskMap",
    workspaceKind: "folder",
  };
  const { container } = render(
    <WorkspaceHeader
      {...headerProps({
        project: localProject,
        repositoryStatus: null,
      })}
    />,
  );

  expect(screen.getByRole("heading", { name: "AIAskMap" })).toBeTruthy();
  expect(screen.getByText("Local")).toBeTruthy();
  expect(screen.queryByText("CNerd Forge")).toBeNull();
  expect(container.querySelector(".workspace-app-title")).toBeNull();
  expect(container.querySelector(".titlebar-project-meta")).toBeNull();
});

it("marks title-bar destinations as active toggles", () => {
  const { rerender } = render(
    <WorkspaceHeader {...headerProps({ schedulerOpen: true })} />,
  );

  expect(
    screen
      .getByRole("button", {
        name: "Return to workspace from scheduled workflows",
      })
      .getAttribute("aria-pressed"),
  ).toBe("true");

  rerender(<WorkspaceHeader {...headerProps({ workflowOpen: true })} />);
  expect(
    screen
      .getByRole("button", {
        name: "Return to workspace from delivery workflow",
      })
      .getAttribute("aria-pressed"),
  ).toBe("true");

  rerender(<WorkspaceHeader {...headerProps({ projectSetupOpen: true })} />);
  expect(
    screen
      .getByRole("button", {
        name: "Return to workspace from Project Setup",
      })
      .getAttribute("aria-pressed"),
  ).toBe("true");
});

it("keeps Workflow visible when Scheduler is unavailable and labels collaboration work", () => {
  const { container } = render(
    <WorkspaceHeader
      {...headerProps({
        showScheduler: false,
        showWorkflow: true,
        overallWorking: true,
        collaborationWorkingCount: 2,
      })}
    />,
  );
  expect(
    screen.getByRole("button", {
      name: "Open workflow and collaboration history",
    }),
  ).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: /scheduled workflows/i }),
  ).toBeNull();
  expect(
    container.querySelector(".titlebar-activity")?.getAttribute("data-tooltip"),
  ).toBe("2 collaborators working");
});

it("provides Back and Forward navigation before a history destination exists", () => {
  const onNavigateBack = vi.fn();
  const onNavigateForward = vi.fn();
  const { rerender } = render(
    <WorkspaceHeader {...headerProps({ onNavigateBack, onNavigateForward })} />,
  );

  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Go back" }).disabled,
  ).toBe(true);
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Go forward" })
      .disabled,
  ).toBe(true);

  rerender(
    <WorkspaceHeader
      {...headerProps({
        canNavigateBack: true,
        canNavigateForward: true,
        onNavigateBack,
        onNavigateForward,
      })}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Go back" }));
  fireEvent.click(screen.getByRole("button", { name: "Go forward" }));
  expect(onNavigateBack).toHaveBeenCalledOnce();
  expect(onNavigateForward).toHaveBeenCalledOnce();
});

it("consolidates manager access under Project Setup", () => {
  render(<WorkspaceHeader {...headerProps()} />);

  expect(
    screen.getByRole("button", {
      name: "Open Project Setup — Agent & Skill Managers",
    }),
  ).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "Manage agent profiles" }),
  ).toBeNull();
});

it("starts a new profile session from the active-agent control", () => {
  const onStartProfileSession = vi.fn();
  render(
    <WorkspaceHeader
      {...headerProps({
        session: {
          id: "session-1",
          projectId: project.id,
          providerId: "codex",
          providerSessionRef: "thread-1",
          agentProfileId: profile.id,
          agentProfileName: profile.name,
          agentProfileRole: profile.role,
          agentProfileDescription: profile.description,
          agentProfileInstructions: profile.instructions,
          availableSkills: [],
          routingLock: null,
          sandboxMode: profile.sandboxMode,
          contextFileLimit: profile.contextFileLimit,
          contextTokenBudget: profile.contextTokenBudget,
          runSeconds: profile.runSeconds,
          toolCallLimit: profile.toolCallLimit,
          state: "ready",
          startedAt: "now",
          lastActivityAt: "now",
          endedAt: null,
          archivedAt: null,
        },
        hasLiveSession: true,
        onStartProfileSession,
      })}
    />,
  );

  fireEvent.click(
    screen.getByRole("button", {
      name: "Active agent Builder; start a new agent session",
    }),
  );
  fireEvent.click(screen.getByRole("menuitem", { name: /Builder/ }));
  expect(onStartProfileSession).toHaveBeenCalledWith(profile.id);
});

it("keeps the pre-session header clear without duplicating the launch action", () => {
  render(<WorkspaceHeader {...headerProps()} />);

  expect(
    screen.getByLabelText("Agent profile for the new session"),
  ).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "Start Builder session" }),
  ).toBeNull();
  expect(screen.getByRole("button", { name: "Show inspector" })).toBeTruthy();
});

it("shows explicit colored repository totals and opens the Repository inspector", () => {
  const onOpenRepository = vi.fn();
  render(
    <WorkspaceHeader
      {...headerProps({ repositoryStatus, onOpenRepository })}
    />,
  );

  const status = screen.getByRole("button", {
    name: /main, 24 uncommitted files, 4 commits ready to push/i,
  });
  expect(within(status).getByText("24 changes")).toBeTruthy();
  expect(within(status).getByText("+1,284").className).toContain("diff-add");
  expect(within(status).getByText("−416").className).toContain("diff-remove");
  expect(within(status).getByText("↑4")).toBeTruthy();
  fireEvent.click(status);
  expect(onOpenRepository).toHaveBeenCalledOnce();
});

it("exposes repository and approval inspector controls as pressed toggles", () => {
  const { rerender } = render(
    <WorkspaceHeader
      {...headerProps({
        repositoryStatus,
        repositoryOpen: true,
      })}
    />,
  );

  expect(
    screen
      .getByRole("button", { name: /hide the project repository inspector/i })
      .getAttribute("aria-pressed"),
  ).toBe("true");

  rerender(
    <WorkspaceHeader
      {...headerProps({
        pendingApprovalCount: 1,
        approvalOpen: true,
      })}
    />,
  );
  expect(
    screen
      .getByRole("button", {
        name: "1 approval required, hide approval panel",
      })
      .getAttribute("aria-pressed"),
  ).toBe("true");
});

it("honors compact and hidden repository title preferences", () => {
  const { rerender } = render(
    <WorkspaceHeader
      {...headerProps({
        repositoryStatus,
        appearancePreferences: {
          ...DEFAULT_APPEARANCE_PREFERENCES,
          repositoryStatusDensity: "compact",
        },
      })}
    />,
  );

  const compact = screen.getByRole("button", {
    name: /24 uncommitted files/i,
  });
  expect(within(compact).getByText("24")).toBeTruthy();
  expect(within(compact).queryByText("+1,284")).toBeNull();

  rerender(
    <WorkspaceHeader
      {...headerProps({
        repositoryStatus,
        appearancePreferences: {
          ...DEFAULT_APPEARANCE_PREFERENCES,
          repositoryStatusDensity: "hidden",
        },
      })}
    />,
  );
  expect(
    screen.queryByRole("button", { name: /uncommitted files/i }),
  ).toBeNull();
});

it("shows manager navigation and retains project, settings, profile and approval access", async () => {
  const onWorkspaceModeChange = vi.fn();
  const onOpenManager = vi.fn();
  const onToggleLeftPane = vi.fn();
  const onOpenSettings = vi.fn();
  const onOpenApproval = vi.fn();
  const props = headerProps({
    workspaceMode: "manager",
    managerView: "agents",
    onWorkspaceModeChange,
    onOpenManager,
    onToggleLeftPane,
    onOpenSettings,
    onOpenApproval,
    repositoryStatus,
    pendingApprovalCount: 1,
  });
  const { rerender } = render(<WorkspaceHeader {...props} />);

  expect(screen.getByRole("heading", { name: "CNerd Forge" })).toBeTruthy();
  expect(screen.getByText(__APP_VERSION__).className).toBe(
    "manager-brand-version",
  );
  await waitFor(() => {
    expect(
      screen.getByRole<HTMLSelectElement>("combobox", { name: "App profile" })
        .value,
    ).toBe("normal");
  });
  const navigation = within(
    screen.getByRole("navigation", { name: "Simple workspace" }),
  );
  expect(
    navigation
      .getByRole("button", { name: "Agents" })
      .getAttribute("aria-current"),
  ).toBe("page");
  fireEvent.click(navigation.getByRole("button", { name: "Skills" }));
  fireEvent.click(navigation.getByRole("button", { name: "Teams" }));
  expect(onOpenManager.mock.calls).toEqual([["library"], ["groups"]]);

  fireEvent.click(navigation.getByRole("button", { name: "Projects" }));
  expect(onOpenManager).toHaveBeenLastCalledWith("projects");
  fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
  fireEvent.click(screen.getByRole("button", { name: /1 approval required/ }));
  expect(onToggleLeftPane).not.toHaveBeenCalled();
  expect(onOpenSettings).toHaveBeenCalledOnce();
  expect(onOpenApproval).toHaveBeenCalledOnce();
  expect(
    screen.queryByRole("combobox", {
      name: /agent profile for the new session/i,
    }),
  ).toBeNull();
  for (const name of [
    /project repository/i,
    /client onboarding/i,
    /scheduled workflows/i,
    /workflow and collaboration history/i,
    /inspector/i,
    /command palette/i,
  ]) {
    expect(screen.queryByRole("button", { name })).toBeNull();
  }

  fireEvent.click(screen.getByRole("button", { name: "Advanced" }));
  expect(onWorkspaceModeChange).toHaveBeenLastCalledWith("advanced");
  rerender(<WorkspaceHeader {...props} workspaceMode="advanced" />);
  expect(
    screen.getByRole("button", { name: "Client onboarding" }),
  ).toBeTruthy();
  expect(
    screen.getByRole("combobox", {
      name: /agent profile for the new session/i,
    }),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Simple" }));
  expect(onWorkspaceModeChange).toHaveBeenLastCalledWith("manager");
});

it("keeps the current profile when the manager navigation guard blocks a switch", async () => {
  vi.mocked(switchAppProfile).mockClear();
  const onBeforeProfileSwitch = vi.fn().mockReturnValue(false);
  render(
    <WorkspaceHeader
      {...headerProps({ workspaceMode: "manager", onBeforeProfileSwitch })}
    />,
  );
  const selector = screen.getByRole<HTMLSelectElement>("combobox", {
    name: "App profile",
  });
  await waitFor(() => expect(selector.value).toBe("normal"));

  fireEvent.change(selector, { target: { value: "test" } });
  expect(onBeforeProfileSwitch).toHaveBeenCalledOnce();
  expect(switchAppProfile).not.toHaveBeenCalled();
  expect(selector.value).toBe("normal");
});
