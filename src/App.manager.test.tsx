// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import type { ReactNode } from "react";
import type {
  UpdateCopy,
  UpdatePreview,
} from "./modules/persistence/forge-simple";

const fixture = vi.hoisted(() => {
  const projects = ["First", "Second"].map((name, index) => ({
    id: `project-${index}`,
    name,
    workspacePath: `/fixture/${name}`,
    workspaceKind: "directory",
    branch: "",
    isDirty: false,
    createdAt: "now",
    updatedAt: "now",
    defaultProviderId: "codex",
    setupState: "ready",
  }));
  const calls = new Map<string, ReturnType<typeof vi.fn>>();
  return {
    projects,
    noProjects: false,
    invoke: vi.fn(),
    publishStatus: "conflict",
    emptyScan: false,
    updateCopies: undefined as UpdateCopy[] | undefined,
    updateFiles: undefined as UpdatePreview["files"] | undefined,
    reviewVersion: "1",
    calls,
    mode: "manager",
    failModeChange: false,
    selected: projects[0].id,
  };
});

vi.mock("./modules/persistence/backend", () => ({
  errorMessage: (error: unknown) => String(error),
  backend: new Proxy(
    {},
    {
      get: (_, name: string) => {
        if (!fixture.calls.has(name))
          fixture.calls.set(
            name,
            vi.fn(async (...args: unknown[]) => {
              if (name === "bootstrap")
                return {
                  projects: fixture.noProjects ? [] : fixture.projects,
                  selectedProjectId: fixture.noProjects
                    ? null
                    : fixture.selected,
                  skillLibraryRoots: [],
                };
              if (name === "getWorkspaceMode") return fixture.mode;
              if (name === "setWorkspaceMode") {
                if (fixture.failModeChange)
                  throw new Error(
                    "Close live sessions before switching modes.",
                  );
                fixture.mode = args[0] as string;
                return fixture.mode;
              }
              if (name === "selectProject") {
                fixture.selected = args[0] as string;
                return;
              }
              if (name === "getRuntimeCapacity")
                return { maxLiveSessions: 2, liveSessions: [] };
              if (name === "getProjectMemoryStatus")
                return { enabled: false, state: "disabled" };
              if (name === "inspectProjectSetup")
                return {
                  projectId: args[0],
                  guidance: [],
                  agents: [],
                  skills: [],
                  warnings: [],
                };
              if (name === "getCreatorPrompts")
                return { agent: "", skill: "", team: "", productReview: "" };
              if (name === "getMachinePermissionState")
                return { ceiling: "read_only" };
              if (name === "getCliInstallStatus")
                return { state: "not-installed" };
              if (name === "listSkillInventory")
                return { items: [], issues: [], projectId: args[0] };
              if (name === "scanSkillLibrary")
                return {
                  items: [],
                  warnings: [],
                  scanRoots: [],
                  scanRootResults: [],
                };
              return [];
            }),
          );
        return fixture.calls.get(name);
      },
    },
  ),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));
const nativeConfirm = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => null),
  save: vi.fn(async () => null),
  confirm: nativeConfirm,
}));
vi.mock("./modules/codex-adapter/provider", () => ({
  codexProvider: { subscribe: async () => () => undefined },
}));
vi.mock("./modules/scheduler/provider", () => ({
  schedulerProvider: { subscribe: async () => () => undefined },
}));
vi.mock("./components/WorkspaceHeader", () => ({
  WorkspaceHeader: (props: Record<string, unknown>) => (
    <header>
      <span>{String(props.workspaceMode)}</span>
      <button
        disabled={Boolean(props.modeBusy)}
        onClick={() =>
          (props.onWorkspaceModeChange as (mode: string) => void)("advanced")
        }
      >
        Advanced
      </button>
      <button
        disabled={Boolean(props.modeBusy)}
        onClick={() =>
          (props.onWorkspaceModeChange as (mode: string) => void)("manager")
        }
      >
        Simple
      </button>
      <button onClick={() => (props.onOpenSettings as () => void)()}>
        Settings
      </button>
      <button
        onClick={() =>
          (props.onOpenManager as (view: string) => void)("library")
        }
      >
        Skills
      </button>
      <button
        onClick={() =>
          (props.onOpenManager as (view: string) => void)("projects")
        }
      >
        Projects
      </button>
      <button
        onClick={() =>
          (props.onOpenManager as (view: string) => void)("groups")
        }
      >
        Teams
      </button>
    </header>
  ),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: fixture.invoke }));
vi.mock("./components/SettingsWorkspace", () => ({
  SettingsWorkspace: () => (
    <main>
      <h1>Settings page</h1>
    </main>
  ),
}));
vi.mock("./components/Conversation", () => ({
  Conversation: () => (
    <main>
      <h1>Advanced conversation</h1>
    </main>
  ),
}));
vi.mock("./components/DefinitionQuality", () => ({
  DefinitionQualityScope: ({ children }: { children: ReactNode }) => children,
}));
vi.mock("./components/RuntimeCapacityDialog", () => ({
  RuntimeCapacityDialog: () => null,
}));
vi.mock("./components/StatusBar", () => ({ StatusBar: () => null }));

import App from "./App";

const agent = {
  id: "agent-1",
  name: "Documentation reviewer",
  description: "Review guide changes",
  instructions: "Check examples for clarity.",
  state: "active",
  revision: 1,
};

beforeEach(() => {
  fixture.calls.clear();
  fixture.mode = "manager";
  fixture.noProjects = false;
  fixture.selected = fixture.projects[0].id;
  fixture.failModeChange = false;
  fixture.publishStatus = "conflict";
  fixture.emptyScan = false;
  fixture.updateCopies = undefined;
  fixture.updateFiles = undefined;
  fixture.reviewVersion = "1";
  fixture.invoke.mockReset();
  let savedAgent: typeof agent | undefined;
  let savedTeam: Record<string, unknown> | undefined;
  fixture.invoke.mockImplementation(
    async (name: string, args: Record<string, unknown>) => {
      if (name === "list_master_library")
        return {
          agents: savedAgent ? [savedAgent] : [],
          teams: savedTeam ? [savedTeam] : [],
          skills: [],
          teamSkillCatalog: [],
        };
      if (name === "save_master_agent") {
        savedAgent = { ...agent, ...(args.draft as Partial<typeof agent>) };
        return savedAgent;
      }
      if (name === "save_master_team") {
        const draft = args.draft as {
          agents: Record<string, unknown>[];
          name: string;
          description: string;
        };
        savedTeam = {
          ...draft,
          id: "team-1",
          revision: 1,
          kind: "custom",
          skills: [],
          agents: draft.agents.map((member) => ({
            ...member,
            name: agent.name,
          })),
        };
        return savedTeam;
      }
      if (name === "list_master_revisions")
        return [
          {
            id: "revision-1",
            action: "created",
            createdAt: "2026-11-18T12:00:00Z",
          },
        ];
      if (name === "read_master_revision")
        return {
          title: agent.name,
          summary: agent.description,
          contents: "Review guides for style.",
          files: [],
        };
      if (
        name === "restore_master_revision" ||
        name === "open_forge_project_in_codex"
      )
        return;
      if (name === "list_forge_updates")
        return {
          writable: true,
          warnings: ["Offline project: folder unavailable."],
          copies:
            fixture.updateCopies ??
            fixture.projects.map((project) => ({
              projectId: project.id,
              projectName: project.name,
              path:
                args.kind === "agent"
                  ? ".codex/agents/review.toml"
                  : ".agents/skills/review/SKILL.md",
              name: agent.name,
              status: "update",
              masters: [{ id: agent.id, name: agent.name }],
              issue: null,
              canImport: false,
              canPromote: true,
              needsRecovery: false,
            })),
        };
      if (name === "preview_forge_update") {
        const { path } = args.target as { path: string };
        return {
          token: "update-token",
          status:
            fixture.updateCopies?.find((copy) => copy.path === path)?.status ??
            "update",
          masterPath: ".codex/agents/review.toml",
          projectPath: path,
          files: fixture.updateFiles ?? [],
        };
      }
      if (name === "apply_forge_update") return {};
      if (name === "scan_forge_project")
        return {
          inventory: {
            projectId: args.projectId,
            agents: fixture.emptyScan
              ? []
              : [
                  {
                    id: "a",
                    name: "Local reviewer",
                    path: ".codex/agents/local.toml",
                    valid: true,
                    kind: "agent",
                    scope: "project",
                  },
                ],
            skills: [],
            guidance: [],
            warnings: [],
          },
          published: [],
        };
      if (name === "preview_forge_publish")
        return {
          token: "reviewed",
          entries: [
            {
              path: ".codex/agents/editor.toml",
              status: fixture.publishStatus,
              before: "local edits",
              after: "master instructions",
              files: [],
            },
          ],
        };
      if (name === "apply_forge_publish") return {};
      if (name === "preview_forge_import")
        return {
          token: "import-token",
          name: "Local reviewer",
          files: [".codex/agents/local.toml"],
        };
      if (name === "apply_forge_import") {
        savedAgent = { ...agent, id: "imported-agent", name: "Local reviewer" };
        return { id: savedAgent.id };
      }
      if (name === "list_forge_models")
        return [
          { id: "review-model", displayName: "Review model", isDefault: true },
        ];
      if (name === "draft_forge_definition")
        return {
          name: "example",
          description: "Check examples.",
          instructions:
            args?.kind === "skill"
              ? "---\nname: example\ndescription: Check examples.\n---\nCheck examples."
              : "Check examples.",
          rationale: "Focus on concrete examples.",
        };
      if (name === "draft_forge_team")
        return {
          name: "Example review team",
          description: "Review examples.",
          agents: [
            { sourceKind: "library", sourceId: agent.id, isDefault: true },
          ],
          defaultAgentId: agent.id,
          skillIds: [],
          rationale: "Start with the available reviewer.",
          missingRoles: ["Accessibility specialist"],
        };
      if (name === "revise_forge_definition")
        return {
          text:
            args?.kind === "skill" && args?.field === "instructions"
              ? "---\nname: example\ndescription: Check examples.\n---\nCheck examples and document the results."
              : "Check examples and document the results.",
          rationale: "Make the verification step explicit.",
        };
      if (name === "review_forge_model")
        return {
          status: "change-proposed",
          source: "https://learn.chatgpt.com/docs/models",
          checked_at: "2026-11-18T12:00:00Z",
          rationale: "Shorten the instruction.",
          base_version: fixture.reviewVersion,
          proposal: {
            ...agent,
            instructions: "Check examples.",
            rationale: "Shorten the instruction.",
          },
        };
      throw new Error(`Unexpected invoke ${name}`);
    },
  );
  window.localStorage.clear();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

async function fillAgent() {
  fireEvent.click(await screen.findByRole("button", { name: "New agent" }));
  fireEvent.change(screen.getByLabelText("Name"), {
    target: { value: agent.name },
  });
  fireEvent.change(screen.getByLabelText("Description"), {
    target: { value: agent.description },
  });
  fireEvent.change(screen.getByLabelText("Instructions"), {
    target: { value: agent.instructions },
  });
}

async function saveAgent() {
  fireEvent.click(screen.getByRole("button", { name: "Create agent" }));
  await screen.findByText("Agent created.");
  await screen.findByRole("heading", { name: agent.name });
}

it("creates and restores an agent master with zero projects", async () => {
  fixture.noProjects = true;
  render(<App />);
  await fillAgent();
  await saveAgent();
  expect(fixture.invoke).toHaveBeenCalledWith("save_master_agent", {
    id: undefined,
    expectedRevision: undefined,
    draft: {
      name: agent.name,
      description: agent.description,
      instructions: agent.instructions,
    },
  });
  fireEvent.click(screen.getByRole("button", { name: "Version history" }));
  vi.spyOn(window, "confirm").mockReturnValue(true);
  fireEvent.click(
    await screen.findByRole("button", { name: /Review created version/ }),
  );
  const comparison = await screen.findByRole("region", {
    name: "Version comparison",
  });
  expect(within(comparison).getByText(agent.instructions)).toBeTruthy();
  expect(within(comparison).getByText("Review guides for style.")).toBeTruthy();
  expect(fixture.invoke).toHaveBeenCalledWith("read_master_revision", {
    kind: "agent",
    id: agent.id,
    revisionId: "revision-1",
  });
  expect(
    fixture.invoke.mock.calls.some(
      ([name]) => name === "restore_master_revision",
    ),
  ).toBe(false);
  fireEvent.click(
    within(comparison).getByRole("button", {
      name: "Restore reviewed version",
    }),
  );
  await screen.findByText("Version restored.");
  expect(fixture.invoke).toHaveBeenCalledWith("restore_master_revision", {
    kind: "agent",
    id: agent.id,
    revisionId: "revision-1",
    expectedVersion: "1",
  });
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  await screen.findByRole("button", { name: "Choose project folder" });
});

it("retains unsaved master edits on canceled section, settings, and mode changes", async () => {
  render(<App />);
  await fillAgent();
  const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(screen.getByRole("button", { name: "Advanced" }));
  expect(confirm).toHaveBeenCalledTimes(3);
  expect(
    (screen.getByLabelText("Instructions") as HTMLTextAreaElement).value,
  ).toBe(agent.instructions);
  expect(fixture.calls.get("setWorkspaceMode")?.mock.calls ?? []).toEqual([]);
  confirm.mockReturnValue(true);
  fireEvent.click(screen.getByRole("button", { name: "Skills" }));
  await screen.findByRole("heading", { name: "Skills" });
});

it("waits for the async native confirm before leaving unsaved master edits", async () => {
  // Packaged app: the dialog plugin answers asynchronously.
  Object.defineProperty(window, "__TAURI_INTERNALS__", {
    value: {},
    configurable: true,
  });
  try {
    render(<App />);
    await fillAgent();
    let answer: (value: boolean) => void = () => undefined;
    nativeConfirm.mockImplementation(
      () =>
        new Promise<boolean>((resolve) => {
          answer = resolve;
        }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Skills" }));
    expect(nativeConfirm).toHaveBeenCalledOnce();
    // Still asking: nothing has been discarded.
    expect(screen.queryByRole("heading", { name: "Skills" })).toBeNull();
    answer(false);
    await waitFor(() => expect(nativeConfirm).toHaveBeenCalledOnce());
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.queryByRole("heading", { name: "Skills" })).toBeNull();
    expect(
      (screen.getByLabelText("Instructions") as HTMLTextAreaElement).value,
    ).toBe(agent.instructions);
    fireEvent.click(screen.getByRole("button", { name: "Skills" }));
    expect(nativeConfirm).toHaveBeenCalledTimes(2);
    answer(true);
    await screen.findByRole("heading", { name: "Skills" });
  } finally {
    delete (window as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
    nativeConfirm.mockReset();
  }
});

it("keeps an unfinished AI brief when navigation is canceled", async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New agent" }));
  fireEvent.change(screen.getByLabelText("Describe the agent you want"), {
    target: { value: "Review new documentation." },
  });
  vi.spyOn(window, "confirm").mockReturnValue(false);
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  expect(
    (
      screen.getByLabelText(
        "Describe the agent you want",
      ) as HTMLTextAreaElement
    ).value,
  ).toBe("Review new documentation.");
});

it("saves a team with the selected master agent and a native library membership", async () => {
  fixture.noProjects = true;
  render(<App />);
  await fillAgent();
  await saveAgent();
  fireEvent.click(screen.getByRole("button", { name: "Teams" }));
  fireEvent.click(screen.getByRole("button", { name: "New team" }));
  fireEvent.change(screen.getByLabelText("Name"), {
    target: { value: "Documentation team" },
  });
  fireEvent.click(screen.getByRole("checkbox", { name: agent.name }));
  fireEvent.click(screen.getByRole("button", { name: "Create team" }));
  await screen.findByRole("heading", { name: "Documentation team" });
  expect(fixture.invoke).toHaveBeenCalledWith("save_master_team", {
    id: undefined,
    expectedRevision: undefined,
    draft: expect.objectContaining({
      name: "Documentation team",
      agents: [{ sourceKind: "library", sourceId: agent.id, isDefault: true }],
      skillIds: [],
    }),
  });
});

it("scans the selected project and prevents publishing over a project conflict", async () => {
  render(<App />);
  await fillAgent();
  await saveAgent();
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  fireEvent.click(screen.getByRole("button", { name: "Second" }));
  await screen.findByRole("heading", { name: "Second" });
  fireEvent.click(screen.getByRole("button", { name: "Scan project" }));
  await screen.findByText("Local reviewer");
  expect(fixture.invoke).toHaveBeenCalledWith("scan_forge_project", {
    projectId: "project-1",
  });
  fireEvent.change(screen.getByLabelText("Library item to copy"), {
    target: { value: "agent:agent-1" },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Preview project changes…" }),
  );
  await screen.findByText(/File conflict/);
  const publish = screen.getByRole("button", {
    name: "Confirm and copy to project",
  }) as HTMLButtonElement;
  expect(publish.disabled).toBe(true);
  fireEvent.click(publish);
  expect(
    fixture.invoke.mock.calls.some(([name]) => name === "apply_forge_publish"),
  ).toBe(false);
  fireEvent.click(screen.getByRole("button", { name: "Open in Codex" }));
  expect(fixture.invoke).toHaveBeenCalledWith("open_forge_project_in_codex", {
    projectId: "project-1",
  });
});

it("copies a project definition only after preview explicitly authorizes it", async () => {
  render(<App />);
  await screen.findByRole("button", { name: "New agent" });
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  fireEvent.click(screen.getByRole("button", { name: "Scan project" }));
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Copy Local reviewer into my library…",
    }),
  );
  await screen.findByRole("heading", {
    name: "Review library copy of Local reviewer",
  });
  expect(fixture.invoke).toHaveBeenCalledWith("preview_forge_import", {
    kind: "agent",
    path: ".codex/agents/local.toml",
    projectId: "project-0",
  });
  expect(
    fixture.invoke.mock.calls.some(([name]) => name === "apply_forge_import"),
  ).toBe(false);
  fireEvent.click(
    screen.getByRole("button", { name: "Confirm and copy into library" }),
  );
  await screen.findByText("Copied to your Forge library.");
  expect(fixture.invoke).toHaveBeenCalledWith("apply_forge_import", {
    kind: "agent",
    path: ".codex/agents/local.toml",
    projectId: "project-0",
    token: "import-token",
  });
  await waitFor(() =>
    expect(
      screen.getByRole("option", { name: "Local reviewer (agent)" }),
    ).toBeTruthy(),
  );
});

it("publishes a safe preview with its exact token", async () => {
  fixture.publishStatus = "new";
  render(<App />);
  await fillAgent();
  await saveAgent();
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  fireEvent.change(screen.getByLabelText("Library item to copy"), {
    target: { value: "agent:agent-1" },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Preview project changes…" }),
  );
  const confirm = await screen.findByRole("button", {
    name: "Confirm and copy to project",
  });
  expect(
    fixture.invoke.mock.calls.some(([name]) => name === "apply_forge_publish"),
  ).toBe(false);
  fireEvent.click(confirm);
  await screen.findByText("Published to this project.");
  expect(fixture.invoke).toHaveBeenCalledWith("apply_forge_publish", {
    kind: "agent",
    id: "agent-1",
    projectId: "project-0",
    token: "reviewed",
  });
});

it("blocks stale model proposals and stages an eligible proposal for explicit saving", async () => {
  fixture.reviewVersion = "2";
  render(<App />);
  await fillAgent();
  await saveAgent();
  fireEvent.click(screen.getByText("Model review"));
  fireEvent.click(
    screen.getByRole("button", { name: "Load available models" }),
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Review saved version" }),
  );
  const rejected = (await screen.findByRole("button", {
    name: "Use proposed edits",
  })) as HTMLButtonElement;
  expect(rejected.disabled).toBe(true);
  fixture.reviewVersion = "1";
  fireEvent.click(screen.getByRole("button", { name: "Review saved version" }));
  await waitFor(() =>
    expect(
      (
        screen.getByRole("button", {
          name: "Use proposed edits",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(false),
  );
  fireEvent.click(screen.getByRole("button", { name: "Use proposed edits" }));
  expect(
    (screen.getByLabelText("Instructions") as HTMLTextAreaElement).value,
  ).toBe("Check examples.");
  expect(
    fixture.invoke.mock.calls.filter(([name]) => name === "save_master_agent"),
  ).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Save changes" }));
  await waitFor(() =>
    expect(fixture.invoke).toHaveBeenCalledWith("save_master_agent", {
      id: agent.id,
      expectedRevision: 1,
      draft: {
        name: agent.name,
        description: agent.description,
        instructions: "Check examples.",
      },
    }),
  );
});

it("keeps the previous workspace and surfaces native mode refusal above Advanced Settings", async () => {
  fixture.mode = "advanced";
  fixture.failModeChange = true;
  render(<App />);
  await screen.findByRole("heading", { name: "Advanced conversation" });
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  await screen.findByRole("heading", { name: "Settings page" });
  fireEvent.click(screen.getByRole("button", { name: "Simple" }));
  await waitFor(() =>
    expect(screen.getByRole("alert").textContent).toContain(
      "Close live sessions",
    ),
  );
  expect(screen.getByRole("heading", { name: "Settings page" })).toBeTruthy();
});

it("switches back to the existing advanced workspace without modifying project definitions", async () => {
  render(<App />);
  await screen.findByRole("button", { name: "New agent" });
  fireEvent.click(screen.getByRole("button", { name: "Advanced" }));
  await screen.findByRole("heading", { name: "Advanced conversation" });
  expect(fixture.calls.get("setWorkspaceMode")).toHaveBeenCalledWith(
    "advanced",
  );
  expect(fixture.calls.get("saveProjectDefinition")).toBeUndefined();
  expect(within(screen.getByRole("banner")).getByText("advanced")).toBeTruthy();
});

it("explains project actions and distinguishes an unscanned project from an empty scan", async () => {
  fixture.emptyScan = true;
  fixture.updateCopies = [];
  render(<App />);
  await screen.findByRole("button", { name: "New agent" });
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  expect(
    screen.getByText(/Keep this project’s agent and skill files in step/),
  ).toBeTruthy();
  expect(
    screen.getByRole("button", {
      name: "Scan project",
      description: /Look for guidance, agents, skills/,
    }),
  ).toBeTruthy();
  expect(
    screen.getByRole("button", {
      name: "Agent Updater",
      description: /Compare agent instructions/,
    }),
  ).toBeTruthy();
  expect(
    screen.getByRole("button", {
      name: "Skills Updater",
      description: /Compare skill instructions and supporting files/,
    }),
  ).toBeTruthy();
  expect(
    screen.getByRole("button", {
      name: "Open in Codex",
      description: /Open this project folder in the Codex desktop app/,
    }),
  ).toBeTruthy();
  expect(
    screen.getByText(/Scan this project to see its guidance/),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Scan project" }));
  await screen.findByText(
    /Scan complete. No guidance, agents, skills, or tracked library copies/,
  );
  expect(
    screen.queryByText(/Scan this project to see its guidance/),
  ).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Skills Updater" }));
  await screen.findByText("No skills to compare were found in this project.");
});

function skillCopy(
  root: string,
  name: string,
  status: UpdateCopy["status"],
): UpdateCopy {
  return {
    projectId: fixture.projects[0].id,
    projectName: fixture.projects[0].name,
    name,
    path: `${root}/skills/${name}/SKILL.md`,
    status,
    masters: status === "independent" ? [] : [{ id: name, name }],
    issue: null,
    canImport: status === "independent" || status === "match",
    canPromote: status === "current",
    needsRecovery: false,
  };
}

it("puts actionable skills first and groups same-name locations while keeping their exact status and review paths", async () => {
  const agentsCopy = skillCopy(".agents", "checks", "match");
  const claudeCopy = skillCopy(".claude", "checks", "current");
  fixture.updateCopies = [
    skillCopy(".agents", "already-matching", "current"),
    skillCopy(".agents", "project-only", "independent"),
    claudeCopy,
    agentsCopy,
  ];
  fixture.updateFiles = [
    {
      path: "SKILL.md",
      status: "changed",
      master: "Use the library checklist.",
      project: "Use the project checklist.",
      masterMode: 0o644,
      projectMode: 0o644,
    },
  ];
  render(<App />);
  await screen.findByRole("button", { name: "New agent" });
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  fireEvent.click(screen.getByRole("button", { name: "Skills Updater" }));
  const panel = await screen.findByRole("region", { name: "Skill updates" });
  expect(
    within(panel).getByText(
      /copy a library version to a project or save a project version to the library/,
    ),
  ).toBeTruthy();
  expect(
    within(panel)
      .getAllByRole("heading", { level: 3 })
      .map((heading) => heading.textContent),
  ).toEqual([
    "Needs attention 1 skill · 2 folders",
    "Available to copy into your library 1 skill · 1 folder",
    "Matches your library 1 skill · 1 folder",
    "Related copies in your library 2 skills",
  ]);
  const attention = within(
    within(panel).getByRole("region", {
      name: "Needs attention 1 skill · 2 folders",
    }),
  );
  expect(attention.getAllByRole("heading", { name: "checks" })).toHaveLength(1);
  expect(attention.getByText(claudeCopy.path)).toBeTruthy();
  expect(attention.getByText("Files match the library copy")).toBeTruthy();
  expect(attention.getByText(agentsCopy.path)).toBeTruthy();
  expect(attention.getByText(/Same name in your library/)).toBeTruthy();
  expect(within(panel).getByText("Only in this project")).toBeTruthy();
  const compare = attention.getByRole("button", {
    name: "Compare with library copy…",
  });
  fireEvent.click(compare);
  const review = within(
    await screen.findByRole("region", { name: "Review update" }),
  );
  expect(review.getByText("The files differ from your library.")).toBeTruthy();
  expect(fixture.invoke).toHaveBeenCalledWith("preview_forge_update", {
    target: {
      projectId: agentsCopy.projectId,
      path: agentsCopy.path,
      kind: "skill",
      masterId: agentsCopy.name,
    },
  });
  expect(
    fixture.invoke.mock.calls.filter(([name]) => name === "apply_forge_update"),
  ).toHaveLength(0);
  fireEvent.click(review.getByRole("button", { name: "Close review" }));
  expect(
    fixture.invoke.mock.calls.filter(([name]) => name === "apply_forge_update"),
  ).toHaveLength(0);
  fireEvent.click(compare);
  fireEvent.click(
    await screen.findByRole("button", { name: "Confirm and track this copy" }),
  );
  expect(fixture.invoke).toHaveBeenCalledWith("apply_forge_update", {
    target: {
      projectId: agentsCopy.projectId,
      path: agentsCopy.path,
      kind: "skill",
      masterId: agentsCopy.name,
    },
    token: "update-token",
    action: "link",
  });
  await screen.findByText(/Forge is now tracking this project copy/);
});

it("shows when tracked copies already match and offers no write action for them", async () => {
  fixture.updateCopies = [skillCopy(".agents", "already-matching", "current")];
  render(<App />);
  await screen.findByRole("button", { name: "New agent" });
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  fireEvent.click(screen.getByRole("button", { name: "Skills Updater" }));
  const panel = within(
    await screen.findByRole("region", { name: "Skill updates" }),
  );
  expect(
    panel.getByText(
      "The tracked copies match your library. No file updates are needed.",
    ),
  ).toBeTruthy();
  expect(
    panel.queryByRole("button", {
      name: /Compare with library copy|Choose projects to update/,
    }),
  ).toBeNull();
});

it("opens the updater before scanning and publishes only to the checked destination", async () => {
  render(<App />);
  await screen.findByRole("button", { name: "New agent" });
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  const toolbar = within(
    await screen.findByRole("group", { name: "Project actions" }),
  );
  expect(
    toolbar.getAllByRole("button").map((button) => button.textContent),
  ).toEqual([
    "Scan project",
    "Agent Updater",
    "Skills Updater",
    "Open in Codex",
  ]);
  const agentUpdater = toolbar.getByRole("button", { name: "Agent Updater" });
  agentUpdater.focus();
  expect(document.activeElement).toBe(agentUpdater);
  fireEvent.click(agentUpdater);
  const panel = await screen.findByRole("region", {
    name: "Agent updates",
  });
  expect(fixture.invoke).toHaveBeenCalledWith("list_forge_updates", {
    projectId: "project-0",
    kind: "agent",
  });
  expect(
    fixture.invoke.mock.calls.some(([name]) => name === "scan_forge_project"),
  ).toBe(false);
  expect(within(panel).getAllByText("Library copy has changed")).toHaveLength(
    2,
  );
  expect(agentUpdater.getAttribute("aria-expanded")).toBe("true");
  expect(
    document
      .getElementById(agentUpdater.getAttribute("aria-controls")!)
      ?.contains(panel),
  ).toBe(true);
  expect(
    within(panel).getByText("Offline project: folder unavailable."),
  ).toBeTruthy();
  fireEvent.click(
    within(panel).getByRole("button", {
      name: "Choose projects to update… (2)",
    }),
  );
  const selection = await screen.findByRole("region", {
    name: "Review update",
  });
  expect(document.activeElement).toBe(selection);
  const publish = within(selection).getByRole("button", {
    name: "Confirm and update selected projects",
  });
  expect((publish as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(within(selection).getByRole("checkbox", { name: /Second/ }));
  expect(
    fixture.invoke.mock.calls.some(([name]) => name === "apply_forge_update"),
  ).toBe(false);
  fireEvent.click(publish);
  await within(panel).findByText(/Second.*Published/);
  const writes = fixture.invoke.mock.calls.filter(
    ([name]) => name === "apply_forge_update",
  );
  expect(writes).toEqual([
    [
      "apply_forge_update",
      {
        target: {
          projectId: "project-1",
          path: ".codex/agents/review.toml",
          kind: "agent",
          masterId: agent.id,
        },
        action: "publish",
        token: "update-token",
      },
    ],
  ]);
  fireEvent.click(toolbar.getByRole("button", { name: "Skills Updater" }));
  await screen.findByRole("region", { name: "Skill updates" });
  expect(agentUpdater.getAttribute("aria-expanded")).toBe("false");
  expect(fixture.invoke).toHaveBeenCalledWith("list_forge_updates", {
    projectId: "project-0",
    kind: "skill",
  });
});

it("declines an updater AI proposal or saves it as a master revision before destination review", async () => {
  render(<App />);
  await screen.findByRole("button", { name: "New agent" });
  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  fireEvent.click(await screen.findByRole("button", { name: "Agent Updater" }));

  async function requestReview() {
    fireEvent.click(
      await screen.findByRole("button", {
        name: "Review library instructions with AI…",
      }),
    );
    fireEvent.click(
      await screen.findByRole("button", { name: "Review saved version" }),
    );
    await screen.findByText("Shorten the instruction.");
  }

  await requestReview();
  fireEvent.click(screen.getByRole("button", { name: "Decline proposal" }));
  expect(
    fixture.invoke.mock.calls.some(([name]) => name === "save_master_agent"),
  ).toBe(false);
  await requestReview();
  fireEvent.click(
    screen.getByRole("button", {
      name: "Confirm and save proposal to library",
    }),
  );
  await screen.findByRole("heading", {
    name: `Copy ${agent.name} to projects`,
  });
  expect(fixture.invoke).toHaveBeenCalledWith("save_master_agent", {
    id: agent.id,
    expectedRevision: 1,
    draft: expect.objectContaining({ instructions: "Check examples." }),
  });
  expect(
    fixture.invoke.mock.calls.some(([name]) => name === "apply_forge_update"),
  ).toBe(false);
});
