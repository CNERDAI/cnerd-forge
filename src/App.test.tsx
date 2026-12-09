// @vitest-environment jsdom

import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";

const mocks = vi.hoisted(() => {
  const project = {
    id: "project-1",
    name: "New project",
    workspacePath: "/tmp/new-project",
    workspaceKind: "git",
    branch: "main",
    isDirty: false,
    createdAt: "2026-08-31T00:00:00Z",
    updatedAt: "2026-08-31T00:00:00Z",
    defaultProviderId: "codex",
    setupState: "ready",
  };
  const profile = {
    id: "vetray-analyst",
    projectId: project.id,
    role: "vetray-analyst",
    kind: "custom",
    state: "active",
    baseRole: null,
    name: "VetRay Analyst",
    description: "Analyzes veterinary X-rays.",
    baseInstructions: "",
    additionalInstructions: "",
    instructions: "Analyze veterinary X-rays.",
    sandboxMode: "read-only",
    contextFileLimit: 8,
    contextTokenBudget: 16_000,
    runSeconds: 900,
    toolCallLimit: 20,
    defaultExecutionTarget: null,
    isDefault: true,
    revision: 1,
    createdAt: "2026-08-31T00:00:00Z",
    updatedAt: "2026-08-31T00:00:00Z",
  };
  const agentGroup = {
    id: "xray-team",
    slug: "xray-vet-tech",
    name: "XRAY Vet Tech",
    description: "Veterinary imaging specialists.",
    kind: "custom",
    state: "active",
    revision: 1,
    agents: [
      {
        sourceKind: "library",
        sourceId: profile.id,
        name: profile.name,
        description: profile.description,
        position: 0,
        isDefault: true,
        available: true,
      },
    ],
    skills: [],
    valid: true,
    projectCount: 0,
    softwareDelivery: false,
    createdAt: "2026-08-31T00:00:00Z",
    updatedAt: "2026-08-31T00:00:00Z",
  };

  return {
    project,
    profile,
    agentGroup,
    openDialog: vi.fn(),
    codexSubscribe: vi.fn().mockResolvedValue(() => undefined),
    backend: {
      getWorkspaceMode: vi.fn().mockResolvedValue("advanced"),
      setWorkspaceMode: vi.fn(async (mode: string) => mode),
      bootstrap: vi.fn().mockResolvedValue({
        projects: [],
        selectedProjectId: null,
        skillLibraryRoots: [],
      }),
      listRuntimeProviders: vi.fn().mockResolvedValue([]),
      listProviderModels: vi.fn().mockResolvedValue([]),
      listProviderConnections: vi.fn().mockResolvedValue([
        {
          id: "codex-cli",
          providerId: "codex",
          name: "Codex CLI",
          connectionKind: "local_cli",
          available: true,
          authenticated: true,
          isDefault: true,
          setupSummary: "Ready",
          statusDetail: null,
        },
      ]),
      getRuntimeCapacity: vi.fn().mockResolvedValue({
        maxLiveSessions: 2,
        liveSessions: [],
      }),
      closeRuntimeSession: vi.fn().mockResolvedValue({
        maxLiveSessions: 2,
        liveSessions: [],
      }),
      getMachinePermissionState: vi.fn().mockResolvedValue({
        ceiling: "workspace_write",
        blockingSessions: [],
      }),
      getCliInstallStatus: vi.fn().mockResolvedValue({
        bundledVersion: "0.1.70",
        installedPath: null,
        installedVersion: null,
        state: "not_installed",
        pathOnPath: false,
        pathGuidance: null,
      }),
      listProjectEnvironments: vi.fn().mockResolvedValue([]),
      createProject: vi.fn().mockResolvedValue(project),
      resolveProjectDirectory: vi.fn(async (path: string) => path),
      previewPortableSkills: vi.fn().mockResolvedValue({
        workspacePath: "/workspace",
        projectKind: "new",
        existingGuidance: [],
        existingAgentCount: 0,
        skills: [],
        guidance: [],
        warnings: [],
        fingerprint: "reviewed",
      }),
      applyPortableSkills: vi.fn().mockResolvedValue({}),
      selectProject: vi.fn().mockResolvedValue(undefined),
      listSessions: vi.fn().mockResolvedValue([]),
      getSessionHistoryPage: vi.fn().mockResolvedValue({
        runs: [],
        hasMore: false,
        nextCursor: null,
      }),
      listSessionCompressions: vi.fn().mockResolvedValue([]),
      getRepositoryStatus: vi.fn().mockResolvedValue({
        projectId: project.id,
        workspaceKind: "git",
        branch: "main",
        detached: false,
        dirty: false,
        changedFileCount: 0,
        stagedFileCount: 0,
        untrackedFileCount: 0,
        conflictedFileCount: 0,
        additions: 0,
        deletions: 0,
        upstream: "origin/main",
        remoteName: "origin",
        ahead: 0,
        behind: 0,
        canCommit: false,
        canPull: false,
        canPush: false,
        changes: [],
        truncated: false,
      }),
      getRepositoryDiff: vi.fn().mockResolvedValue({
        path: "src/App.tsx",
        diff: "",
        binary: false,
        truncated: false,
      }),
      commitRepositoryChanges: vi.fn(),
      pullRepository: vi.fn(),
      pushRepository: vi.fn(),
      listDeliveryWorkflows: vi.fn().mockResolvedValue([]),
      listWorkflowTemplates: vi.fn().mockResolvedValue([]),
      listCollaborationRuns: vi.fn().mockResolvedValue([]),
      listDiscussionSummaries: vi.fn().mockResolvedValue([]),
      getProjectMemoryStatus: vi.fn().mockResolvedValue({
        projectId: project.id,
        enabled: false,
        relativePath: "CNERD Analysis",
        state: "disabled",
        lastSyncedAt: null,
        error: null,
        eligibleBackfillCount: 0,
      }),
      inspectPortableProject: vi.fn().mockResolvedValue({
        found: false,
        valid: true,
        projectId: null,
        projectName: null,
        relativePath: "CNERD Analysis",
        discussionCount: 0,
        sessionCount: 0,
        lastDiscussionAt: null,
        issues: [],
      }),
      enableProjectMemory: vi.fn().mockResolvedValue({
        projectId: project.id,
        enabled: true,
        relativePath: "CNERD Analysis",
        state: "ready",
        lastSyncedAt: "2026-09-03T00:00:00Z",
        error: null,
        eligibleBackfillCount: 0,
      }),
      listScheduledWorkflows: vi.fn().mockResolvedValue([]),
      listAgentProfiles: vi.fn().mockResolvedValue([]),
      listAgentLibrary: vi.fn().mockResolvedValue([]),
      listAgentGroups: vi.fn().mockResolvedValue([agentGroup]),
      recommendAgentGroup: vi.fn().mockResolvedValue(agentGroup.id),
      continueWithoutAgentGroup: vi.fn().mockResolvedValue({
        ...project,
        setupState: "ready",
        primaryAgentGroupId: null,
      }),
      previewAgentGroupApplication: vi.fn().mockResolvedValue({
        projectId: project.id,
        groupId: agentGroup.id,
        groupRevision: 1,
        previewFingerprint: "preview-1",
        switching: true,
        items: [],
        warnings: [],
        blockers: [],
      }),
      applyAgentGroup: vi.fn().mockResolvedValue({
        ...project,
        setupState: "ready",
        primaryAgentGroupId: agentGroup.id,
        appliedAgentGroupRevision: 1,
      }),
      startSession: vi.fn(),
      sendTask: vi.fn(),
      prepareTaskAttachments: vi.fn().mockResolvedValue([]),
      getEfficiencyReceipts: vi.fn().mockResolvedValue(null),
      // The composer's debounced preview can fire on a slow machine before a
      // test ends. It stays pending, as it did while this method was absent.
      previewRunPlan: vi.fn(() => new Promise(() => {})),
      previewContext: vi.fn().mockResolvedValue({
        strategy: "deterministic-test",
        indexRevision: "revision-1",
        indexedAt: "2026-08-31T00:00:00Z",
        candidateFiles: 0,
        candidateBytes: 0,
        candidateDecisions: 0,
        selectedFiles: [],
        selectedDecisions: [],
        selectedBytes: 0,
        decisionCharacters: 0,
        estimatedTokens: 0,
        fileLimit: 8,
        tokenBudget: 16_000,
        budgetLimited: false,
        reductionPercent: 0,
        truncated: false,
        manifest: "No context selected.",
      }),
      refreshContextIndex: vi.fn().mockResolvedValue({
        strategy: "deterministic-test",
        indexRevision: "revision-1",
        indexedAt: "2026-08-31T00:00:00Z",
        candidateFiles: 0,
        candidateBytes: 0,
        candidateDecisions: 0,
        selectedFiles: [],
        selectedDecisions: [],
        selectedBytes: 0,
        decisionCharacters: 0,
        estimatedTokens: 0,
        fileLimit: 8,
        tokenBudget: 16_000,
        budgetLimited: false,
        reductionPercent: 0,
        truncated: false,
        manifest: "No context selected.",
      }),
      listProjectDecisions: vi.fn().mockResolvedValue([]),
      inspectProjectSetup: vi.fn().mockResolvedValue({
        projectId: project.id,
        scannedAt: "2026-08-31T00:00:00Z",
        guidance: [],
        agents: [],
        skills: [],
        warnings: [],
        truncated: false,
      }),
      getCreatorPrompts: vi.fn().mockResolvedValue({
        agent: "",
        skill: "",
        productReview: "",
      }),
      listBundledSkills: vi.fn().mockResolvedValue([]),
      removeBundledSkill: vi.fn(),
      scanSkillLibrary: vi.fn().mockResolvedValue({
        projectId: project.id,
        scanRoots: [],
        managedRoot: "/tmp/cnerd-library",
        scannedAt: "2026-08-31T00:00:00Z",
        exactCopyCount: 0,
        variantGroupCount: 0,
        warnings: [],
        truncated: false,
        items: [],
      }),
      listGitHubSources: vi.fn().mockResolvedValue([]),
    },
  };
});

vi.mock("./modules/core/app-profile", () => ({
  loadAppProfile: async () => ({
    id: "normal",
    name: "Normal",
    dataDirectory: "/fixture/normal",
    canSwitch: true,
  }),
  switchAppProfile: async () => false,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: mocks.openDialog,
  save: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined),
}));

vi.mock("./modules/persistence/backend", () => ({
  backend: mocks.backend,
  errorMessage: (error: unknown) =>
    error instanceof Error ? error.message : String(error),
}));

vi.mock("./modules/codex-adapter/provider", () => ({
  codexProvider: {
    subscribe: mocks.codexSubscribe,
  },
}));

vi.mock("./modules/scheduler/provider", () => ({
  schedulerProvider: {
    subscribe: vi.fn().mockResolvedValue(() => undefined),
  },
}));

import App from "./App";
import { normalizeOpenAICompatibleEnvelope } from "./modules/openai-compatible/normalize";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((resolvePromise, rejectPromise) => {
    resolve = resolvePromise;
    reject = rejectPromise;
  });
  return { promise, resolve, reject };
}

function repositoryStatus(
  projectId: string,
  branch: string,
  paths: string[] = [],
) {
  return {
    projectId,
    workspaceKind: "git",
    branch,
    detached: false,
    dirty: paths.length > 0,
    changedFileCount: paths.length,
    stagedFileCount: 0,
    untrackedFileCount: 0,
    conflictedFileCount: 0,
    additions: paths.length,
    deletions: 0,
    upstream: "origin/main",
    remoteName: "origin",
    pushSnapshot: {
      branch,
      upstream: "origin/main",
      headOid: "abc123def456",
      upstreamOid: "def456",
      upstreamRef: "refs/remotes/origin/main",
      remoteName: "origin",
      remoteIdentity: "fixture-remote",
      destinationRef: "refs/heads/main",
    },
    ahead: 0,
    behind: 0,
    canCommit: paths.length > 0,
    canPull: false,
    canPush: false,
    changes: paths.map((path) => ({
      path,
      status: "Modified",
      staged: false,
      unstaged: true,
      untracked: false,
      conflicted: false,
      additions: 1,
      deletions: 0,
      binary: false,
    })),
    truncated: false,
  };
}

beforeEach(() => {
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    value: 1024,
  });
  window.localStorage.clear();
  window.localStorage.setItem("cnerd:right-pane-open", "true");
  mocks.openDialog.mockResolvedValue("/tmp/new-project");
  mocks.backend.listAgentProfiles.mockResolvedValue([]);
  mocks.backend.listAgentLibrary.mockResolvedValue([]);
  mocks.backend.listAgentGroups.mockResolvedValue([mocks.agentGroup]);
  mocks.backend.recommendAgentGroup.mockResolvedValue(mocks.agentGroup.id);
  mocks.backend.previewAgentGroupApplication.mockResolvedValue({
    projectId: mocks.project.id,
    groupId: mocks.agentGroup.id,
    groupRevision: 1,
    previewFingerprint: "preview-1",
    switching: true,
    items: [],
    warnings: [],
    blockers: [],
  });
  mocks.backend.applyAgentGroup.mockResolvedValue({
    ...mocks.project,
    setupState: "ready",
    primaryAgentGroupId: mocks.agentGroup.id,
    appliedAgentGroupRevision: 1,
  });
  mocks.backend.startSession.mockReset();
  mocks.backend.sendTask.mockReset();
  mocks.backend.listSessions.mockReset().mockResolvedValue([]);
  mocks.backend.getRuntimeCapacity.mockReset().mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [],
  });
  mocks.backend.closeRuntimeSession.mockReset().mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [],
  });
  mocks.backend.prepareTaskAttachments.mockResolvedValue([]);
  mocks.codexSubscribe.mockClear();
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

it("closes the inspector after a new project is added", async () => {
  render(<App />);

  const addProjectButton = await screen.findByRole("button", {
    name: "Open project folder",
  });
  expect(
    screen.getByLabelText("Session and repository inspector"),
  ).toBeTruthy();

  fireEvent.click(addProjectButton);

  const attach = await screen.findByRole("button", { name: "Attach folder" });
  await waitFor(() =>
    expect((attach as HTMLButtonElement).disabled).toBe(false),
  );
  fireEvent.click(attach);

  await waitFor(() =>
    expect(mocks.backend.createProject).toHaveBeenCalledWith(
      "/tmp/new-project",
    ),
  );
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Show inspector" })).toBeTruthy(),
  );
  expect(
    screen.queryByLabelText("Session and repository inspector"),
  ).toBeNull();
  expect(window.localStorage.getItem("cnerd:right-pane-open")).toBe("false");
});

it("loads local projects and Codex models without waiting for other provider discovery", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: ["/tmp/skills"],
  });
  mocks.backend.listProviderConnections.mockImplementationOnce(
    () => new Promise(() => undefined),
  );

  render(<App />);

  expect(
    await screen.findByRole("heading", { name: mocks.project.name }),
  ).toBeTruthy();
  expect(screen.queryByText("Loading local projects…")).toBeNull();
  await waitFor(() =>
    expect(mocks.backend.listProviderModels).toHaveBeenCalledWith(
      "codex",
      "codex-cli",
    ),
  );
});

it("rescans project files and CNERD default states together", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });

  render(<App />);

  fireEvent.click(
    await screen.findByRole("button", {
      name: "Open Project Setup — Agent & Skill Managers",
    }),
  );
  await screen.findByRole("heading", {
    name: "Project Setup — Agent & Skill Managers",
  });
  await waitFor(() =>
    expect(mocks.backend.listBundledSkills).toHaveBeenCalledTimes(1),
  );

  fireEvent.click(screen.getByRole("button", { name: "Rescan" }));

  await waitFor(() =>
    expect(mocks.backend.listBundledSkills).toHaveBeenCalledTimes(2),
  );
  expect(mocks.backend.inspectProjectSetup).toHaveBeenCalledTimes(2);
});

it("shows an unavailable project folder and retries setup and agents after reconnecting", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.inspectProjectSetup.mockRejectedValueOnce(
    new Error(
      "Project setup could not open this folder: No such file or directory",
    ),
  );
  mocks.backend.listAgentProfiles.mockRejectedValueOnce(
    new Error("The project folder is unavailable"),
  );

  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Open Project Setup — Agent & Skill Managers",
    }),
  );

  expect(
    await screen.findByText(/Project setup could not open this folder/),
  ).toBeTruthy();
  expect(
    screen.queryByText("Examining project guidance, agents, and skills…"),
  ).toBeNull();
  expect(
    (
      screen.getByRole("button", {
        name: "Back to workspace",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(false);
  expect(
    (
      screen.getByRole("button", {
        name: "Connect project skills",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
  const rescan = screen.getByRole("button", { name: "Rescan" });
  expect((rescan as HTMLButtonElement).disabled).toBe(false);
  fireEvent.click(rescan);

  await waitFor(() => {
    expect(mocks.backend.inspectProjectSetup).toHaveBeenCalledTimes(2);
    expect(mocks.backend.listAgentProfiles).toHaveBeenCalledTimes(2);
    expect(
      screen.queryByText(/Project setup could not open this folder/),
    ).toBeNull();
    expect(
      (screen.getByRole("button", { name: "Rescan" }) as HTMLButtonElement)
        .disabled,
    ).toBe(false);
    expect(
      (
        screen.getByRole("button", {
          name: "Connect project skills",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(false);
  });
});

it("keeps Rescan busy until the folder scan settles when retrying agents fails", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.inspectProjectSetup.mockRejectedValueOnce(
    new Error("Project setup could not open this folder"),
  );
  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Open Project Setup — Agent & Skill Managers",
    }),
  );
  await screen.findByText(/Project setup could not open this folder/);

  const scan = deferred<never>();
  mocks.backend.inspectProjectSetup.mockReturnValueOnce(scan.promise);
  mocks.backend.listAgentProfiles.mockRejectedValueOnce(
    new Error("Agents are still unavailable"),
  );
  fireEvent.click(screen.getByRole("button", { name: "Rescan" }));
  await screen.findAllByText(/could not load this project's agents/);
  expect(
    (screen.getByRole("button", { name: "Rescan" }) as HTMLButtonElement)
      .disabled,
  ).toBe(true);

  await act(async () =>
    scan.reject(new Error("The drive is still disconnected")),
  );
  await waitFor(() =>
    expect(
      (screen.getByRole("button", { name: "Rescan" }) as HTMLButtonElement)
        .disabled,
    ).toBe(false),
  );
  expect(screen.getByText(/The drive is still disconnected/)).toBeTruthy();
});

it("starts narrow workspaces with full-width content and opens one overlay pane at a time", async () => {
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    value: 820,
  });
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });

  render(<App />);

  const showProjects = await screen.findByRole("button", {
    name: "Show projects and sessions",
  });
  expect(screen.queryByLabelText("Projects and sessions")).toBeNull();
  expect(
    screen.queryByLabelText("Session and repository inspector"),
  ).toBeNull();

  fireEvent.click(showProjects);
  expect(screen.getByLabelText("Projects and sessions")).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Hide projects and sessions" }),
  ).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Show inspector" }));
  expect(screen.queryByLabelText("Projects and sessions")).toBeNull();
  expect(
    screen.getByLabelText("Session and repository inspector"),
  ).toBeTruthy();
});

async function applyXrayTeam() {
  fireEvent.click(await screen.findByRole("button", { name: /XRAY Vet Tech/ }));
  fireEvent.click(screen.getByRole("button", { name: "Use selected team" }));
  await waitFor(() =>
    expect(mocks.backend.applyAgentGroup).toHaveBeenCalledOnce(),
  );
}

function configuredProject() {
  return {
    ...mocks.project,
    primaryAgentGroupId: mocks.agentGroup.id,
    appliedAgentGroupRevision: 1,
  };
}

function runtimeSession() {
  return {
    sessionId: "session-first-task",
    projectId: mocks.project.id,
    providerId: "codex",
    providerSessionRef: "thread-first-task",
    executionTarget: {
      providerId: "codex",
      connectionId: "codex-cli",
      modelPolicy: "auto",
      modelId: null,
      reasoningEffort: null,
    },
  };
}

function persistedSession() {
  return {
    id: "session-first-task",
    projectId: mocks.project.id,
    providerId: "codex",
    providerSessionRef: "thread-first-task",
    executionTarget: runtimeSession().executionTarget,
    agentProfileId: mocks.profile.id,
    agentProfileName: mocks.profile.name,
    agentProfileRole: mocks.profile.role,
    agentProfileDescription: mocks.profile.description,
    agentProfileInstructions: mocks.profile.instructions,
    availableSkills: [],
    sandboxMode: "read-only",
    contextFileLimit: 8,
    contextTokenBudget: 16_000,
    runSeconds: 900,
    toolCallLimit: 20,
    state: "active",
    startedAt: "2026-09-09T10:00:00Z",
    endedAt: null,
    archivedAt: null,
  };
}

function acceptedDispatch() {
  return {
    run: {
      id: "run-first-task",
      startedAt: "2026-09-09T10:00:01Z",
      endedAt: null,
      appliedSkills: [],
      webResearchMode: "disabled",
    },
    contextAudit: {
      id: "audit-first-task",
      runId: "run-first-task",
      projectId: mocks.project.id,
      selection: {
        strategy: "deterministic-test",
        indexRevision: "revision-1",
        indexedAt: "2026-09-09T10:00:01Z",
        candidateFiles: 0,
        candidateBytes: 0,
        candidateDecisions: 0,
        selectedFiles: [],
        selectedDecisions: [],
        selectedBytes: 0,
        decisionCharacters: 0,
        estimatedTokens: 0,
        fileLimit: 8,
        tokenBudget: 16_000,
        budgetLimited: false,
        reductionPercent: 0,
        truncated: false,
        manifest: "No context selected.",
      },
      createdAt: "2026-09-09T10:00:01Z",
    },
    routingDecision: null,
  };
}

async function renderConfiguredFirstTask() {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  render(<App />);
  await screen.findByRole("heading", {
    name: "What would you like to work on?",
  });
}

it("submits a normal live-session task through the shared explicit-session path", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue([persistedSession()]);
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: "session-first-task",
        projectId: mocks.project.id,
        providerId: "codex",
        state: "ready",
        activeRunId: null,
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  mocks.backend.sendTask.mockResolvedValue(acceptedDispatch());

  render(<App />);
  const task = await screen.findByLabelText("Project task");
  await waitFor(() =>
    expect((task as HTMLTextAreaElement).disabled).toBe(false),
  );
  fireEvent.change(task, { target: { value: "Continue this session" } });
  fireEvent.click(screen.getByRole("button", { name: "Send task" }));

  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledOnce());
  expect(mocks.backend.sendTask).toHaveBeenCalledWith(
    "session-first-task",
    "Continue this session",
    [],
    null,
    true,
    [],
    "disabled",
  );
  expect(mocks.backend.startSession).not.toHaveBeenCalled();
});

it("keeps a first-task draft when review is cancelled without provider calls", async () => {
  await renderConfiguredFirstTask();
  const task = screen.getByLabelText("Task");
  fireEvent.change(task, { target: { value: "Inspect the release flow" } });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  expect(
    await screen.findByRole("dialog", { name: "Review and start" }),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Back" }));
  expect(screen.queryByRole("dialog", { name: "Review and start" })).toBeNull();
  expect((screen.getByLabelText("Task") as HTMLTextAreaElement).value).toBe(
    "Inspect the release flow",
  );
  await waitFor(() =>
    expect(screen.getByLabelText("Task")).toBe(document.activeElement),
  );
  expect(mocks.backend.startSession).not.toHaveBeenCalled();
  expect(mocks.backend.sendTask).not.toHaveBeenCalled();
});

it("starts and submits a reviewed first task exactly once with captured input", async () => {
  let started = false;
  mocks.backend.startSession.mockImplementation(async () => {
    started = true;
    return runtimeSession();
  });
  mocks.backend.listSessions.mockImplementation(async () =>
    started ? [persistedSession()] : [],
  );
  mocks.backend.sendTask.mockResolvedValue(acceptedDispatch());
  await renderConfiguredFirstTask();
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Inspect the release flow" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  const start = await screen.findByRole("button", { name: "Start task" });
  fireEvent.click(start);
  fireEvent.click(start);
  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledOnce());
  expect(mocks.backend.startSession).toHaveBeenCalledOnce();
  expect(mocks.backend.sendTask).toHaveBeenCalledWith(
    "session-first-task",
    "Inspect the release flow",
    [],
    null,
    true,
    [],
    "disabled",
  );
});

it("preserves a saved pinned execution target in the confirmed first-task snapshot", async () => {
  const pinnedTarget = {
    providerId: "codex",
    connectionId: "codex-cli",
    modelPolicy: "pinned",
    modelId: "gpt-6-astra",
    reasoningEffort: "high",
  };
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([
    { ...mocks.profile, defaultExecutionTarget: pinnedTarget },
  ]);
  mocks.backend.listProviderModels.mockResolvedValueOnce([
    {
      id: "gpt-6-astra",
      displayName: "GPT-6 Astra",
      description: "Complex work",
      inputModalities: ["text"],
      supportedEfforts: ["high"],
      isDefault: true,
    },
  ]);
  mocks.backend.startSession.mockResolvedValue(runtimeSession());
  mocks.backend.sendTask.mockResolvedValue(acceptedDispatch());

  render(<App />);
  await screen.findByRole("heading", {
    name: "What would you like to work on?",
  });
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Use the pinned target" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  const start = await screen.findByRole("button", { name: "Start task" });
  await waitFor(() =>
    expect((start as HTMLButtonElement).disabled).toBe(false),
  );
  fireEvent.click(start);

  await waitFor(() =>
    expect(mocks.backend.startSession).toHaveBeenCalledOnce(),
  );
  expect(mocks.backend.startSession).toHaveBeenCalledWith(
    mocks.project.id,
    mocks.profile.id,
    pinnedTarget,
    null,
    "manual",
  );
});

it("retains review and the draft when first-task session creation fails", async () => {
  mocks.backend.startSession.mockRejectedValueOnce(
    new Error("provider offline"),
  );
  await renderConfiguredFirstTask();
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Inspect the release flow" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  fireEvent.click(await screen.findByRole("button", { name: "Start task" }));
  expect((await screen.findByRole("alert")).textContent).toContain(
    "provider offline",
  );
  expect(screen.getByRole("dialog", { name: "Review and start" })).toBeTruthy();
  expect(mocks.backend.sendTask).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Back" }));
  expect((screen.getByLabelText("Task") as HTMLTextAreaElement).value).toBe(
    "Inspect the release flow",
  );
});

it("retries a rejected first task on its created session without starting another", async () => {
  let started = false;
  mocks.backend.startSession.mockImplementation(async () => {
    started = true;
    return runtimeSession();
  });
  mocks.backend.listSessions.mockImplementation(async () =>
    started ? [persistedSession()] : [],
  );
  mocks.backend.sendTask
    .mockRejectedValueOnce(new Error("dispatch rejected"))
    .mockResolvedValueOnce(acceptedDispatch());
  await renderConfiguredFirstTask();
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Inspect the release flow" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  fireEvent.click(await screen.findByRole("button", { name: "Start task" }));
  const retry = await screen.findByRole("button", { name: "Retry task" });
  fireEvent.click(retry);
  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledTimes(2));
  expect(mocks.backend.startSession).toHaveBeenCalledOnce();
  expect(mocks.backend.sendTask.mock.calls[1]?.[0]).toBe("session-first-task");
});

it("keeps first-task events that arrive before sendTask returns", async () => {
  let started = false;
  const pendingDispatch = deferred<ReturnType<typeof acceptedDispatch>>();
  mocks.backend.startSession.mockImplementation(async () => {
    started = true;
    return runtimeSession();
  });
  mocks.backend.listSessions.mockImplementation(async () =>
    started ? [persistedSession()] : [],
  );
  mocks.backend.sendTask.mockReturnValueOnce(pendingDispatch.promise);
  await renderConfiguredFirstTask();
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Inspect early events" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  fireEvent.click(await screen.findByRole("button", { name: "Start task" }));
  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledOnce());
  const subscriber = mocks.codexSubscribe.mock.calls[0]?.[0];
  expect(subscriber).toBeTypeOf("function");
  act(() => {
    subscriber({
      sessionId: "session-first-task",
      projectId: mocks.project.id,
      events: [
        { type: "message.delta", itemId: "answer", text: "Finished early." },
        { type: "run.completed", state: "completed" },
      ],
    });
  });
  await act(async () => {
    pendingDispatch.resolve(acceptedDispatch());
    await pendingDispatch.promise;
  });
  expect(await screen.findByText("Finished early.")).toBeTruthy();
  expect(mocks.backend.startSession).toHaveBeenCalledOnce();
  expect(mocks.backend.sendTask).toHaveBeenCalledOnce();
});

it.each([
  "accepted",
  "rejected",
  "stale-known-capacity",
  "stale-unseen-capacity",
])(
  "keeps successive prompts and early responses owned by their own run when dispatch is %s",
  async (outcome) => {
    let started = false;
    const secondDispatch = deferred<ReturnType<typeof acceptedDispatch>>();
    mocks.backend.startSession.mockImplementation(async () => {
      started = true;
      return runtimeSession();
    });
    mocks.backend.listSessions.mockImplementation(async () =>
      started ? [persistedSession()] : [],
    );
    const capacitySnapshot = (
      activeRunId = mocks.backend.sendTask.mock.calls.length > 1
        ? "run-second-task"
        : "run-first-task",
    ) => ({
      maxLiveSessions: 2,
      liveSessions: started
        ? [
            {
              sessionId: "session-first-task",
              projectId: mocks.project.id,
              providerId: "codex",
              state: "ready",
              activeRunId,
              lastActivityAt: "2026-09-09T10:00:00Z",
            },
          ]
        : [],
    });
    let delayCapacity = false;
    let capacityDeferred = false;
    const staleCapacity = deferred<ReturnType<typeof capacitySnapshot>>();
    mocks.backend.getRuntimeCapacity.mockImplementation(() => {
      if (delayCapacity) {
        capacityDeferred = true;
        return staleCapacity.promise;
      }
      return Promise.resolve(capacitySnapshot());
    });
    mocks.backend.sendTask
      .mockResolvedValueOnce(acceptedDispatch())
      .mockReturnValueOnce(secondDispatch.promise);
    await renderConfiguredFirstTask();
    fireEvent.change(screen.getByLabelText("Task"), {
      target: { value: "Summarize the handover" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
    fireEvent.click(await screen.findByRole("button", { name: "Start task" }));
    await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledOnce());
    await screen.findByLabelText("Project task");
    const subscriber = mocks.codexSubscribe.mock.calls[0][0];
    act(() =>
      subscriber({
        sessionId: "session-first-task",
        projectId: mocks.project.id,
        events: [
          {
            type: "message.completed",
            itemId: "first-answer",
            text: "Original answer.",
          },
          { type: "run.completed", state: "completed" },
        ],
      }),
    );
    expect(await screen.findByText("Original answer.")).toBeTruthy();
    await waitFor(() =>
      expect(
        (screen.getByLabelText("Project task") as HTMLTextAreaElement).disabled,
      ).toBe(false),
    );
    if (outcome.startsWith("stale-")) {
      delayCapacity = true;
      act(() =>
        subscriber({
          sessionId: "session-first-task",
          projectId: mocks.project.id,
          events: [],
        }),
      );
      await waitFor(() => expect(capacityDeferred).toBe(true));
    }
    fireEvent.change(screen.getByLabelText("Project task"), {
      target: { value: "Correct the handover" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Send task" }));
    await waitFor(() =>
      expect(mocks.backend.sendTask).toHaveBeenCalledTimes(2),
    );
    act(() =>
      subscriber({
        sessionId: "session-first-task",
        projectId: mocks.project.id,
        events: [
          {
            type: "message.completed",
            itemId: "second-answer",
            text: "Corrected answer.",
          },
          { type: "run.completed", state: "completed" },
        ],
      }),
    );
    await act(async () => {
      if (outcome === "rejected") {
        secondDispatch.reject(
          new Error("Second dispatch was not acknowledged"),
        );
        await secondDispatch.promise.catch(() => undefined);
      } else {
        const dispatch = acceptedDispatch();
        secondDispatch.resolve({
          ...dispatch,
          run: { ...dispatch.run, id: "run-second-task" },
        });
        await secondDispatch.promise;
      }
    });
    if (outcome === "rejected") {
      expect(screen.getByText("Original answer.")).toBeTruthy();
      const originalTurn = screen
        .getByLabelText("Task conversation")
        .querySelector(".transcript-turn");
      expect(originalTurn?.textContent).toContain("Summarize the handover");
      expect(originalTurn?.textContent).not.toContain("Corrected answer.");
      expect(screen.getByRole("alert").textContent).toContain(
        "Second dispatch was not acknowledged",
      );
      return;
    }
    if (outcome.startsWith("stale-")) {
      delayCapacity = false;
      await act(async () => {
        staleCapacity.resolve(
          capacitySnapshot(
            outcome === "stale-known-capacity"
              ? "run-first-task"
              : "unseen-old-external-run",
          ),
        );
        await staleCapacity.promise;
      });
      // Deliver after the old observation resolves, before a fresh capacity read
      // can repair ownership. Even an unfamiliar stale ID must be ignored.
      act(() =>
        subscriber({
          sessionId: "session-first-task",
          projectId: mocks.project.id,
          events: [
            {
              type: "message.completed",
              itemId: "second-answer",
              text: "Corrected answer.",
            },
          ],
        }),
      );
    }
    expect(await screen.findAllByText("Correct the handover")).toHaveLength(2);
    expect(screen.getAllByText("Summarize the handover")).toHaveLength(2);
    expect(screen.getByText("Original answer.")).toBeTruthy();
    expect(screen.getByText("Corrected answer.")).toBeTruthy();
    expect(
      screen.getByRole("button", {
        name: "Jump to prompt 2: Correct the handover",
      }),
    ).toBeTruthy();
    const turns = screen
      .getByLabelText("Task conversation")
      .querySelectorAll(".transcript-turn");
    expect(turns).toHaveLength(2);
    expect(turns[0].textContent).toContain("Original answer.");
    expect(turns[0].textContent).not.toContain("Corrected answer.");
    expect(turns[1].textContent).toContain("Correct the handover");
    const originalClipboard = Object.getOwnPropertyDescriptor(
      navigator,
      "clipboard",
    );
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    try {
      fireEvent.click(
        turns[1].querySelector('button[aria-label="Copy your message"]')!,
      );
      await waitFor(() =>
        expect(writeText).toHaveBeenCalledWith("Correct the handover"),
      );
    } finally {
      if (originalClipboard)
        Object.defineProperty(navigator, "clipboard", originalClipboard);
      else Reflect.deleteProperty(navigator, "clipboard");
    }
  },
);

it("keeps a newer project draft while a captured first task finishes in its original project", async () => {
  const secondProject = {
    ...configuredProject(),
    id: "project-2",
    name: "Second project",
    workspacePath: "/tmp/second-project",
  };
  const secondProfile = {
    ...mocks.profile,
    id: "second-profile",
    projectId: secondProject.id,
  };
  const pendingStart = deferred<ReturnType<typeof runtimeSession>>();
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject(), secondProject],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockImplementation((projectId: string) =>
    Promise.resolve(
      projectId === secondProject.id ? [secondProfile] : [mocks.profile],
    ),
  );
  mocks.backend.startSession.mockReturnValueOnce(pendingStart.promise);
  mocks.backend.sendTask.mockResolvedValue(acceptedDispatch());

  render(<App />);
  await screen.findByRole("heading", {
    name: "What would you like to work on?",
  });
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Captured first-project task" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  fireEvent.click(await screen.findByRole("button", { name: "Start task" }));
  await waitFor(() =>
    expect(mocks.backend.startSession).toHaveBeenCalledOnce(),
  );

  fireEvent.click(
    screen.getByRole("button", { name: /^Second project/, hidden: true }),
  );
  await waitFor(() =>
    expect(
      (
        screen.getByLabelText("Task", {
          selector: "textarea",
        }) as HTMLTextAreaElement
      ).value,
    ).toBe(""),
  );
  fireEvent.change(screen.getByLabelText("Task", { selector: "textarea" }), {
    target: { value: "Newer second-project draft" },
  });

  await act(async () => {
    pendingStart.resolve(runtimeSession());
    await pendingStart.promise;
  });
  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledOnce());
  expect(mocks.backend.startSession).toHaveBeenCalledWith(
    mocks.project.id,
    mocks.profile.id,
    expect.anything(),
    null,
    "manual",
  );
  expect(mocks.backend.sendTask.mock.calls[0]?.[0]).toBe("session-first-task");
  expect((screen.getByLabelText("Task") as HTMLTextAreaElement).value).toBe(
    "Newer second-project draft",
  );
});

it("returns a capacity-blocked first task to review before starting exactly once", async () => {
  const occupied = {
    sessionId: "occupied-session",
    projectId: mocks.project.id,
    providerId: "codex",
    state: "ready",
    activeRunId: null,
    lastActivityAt: "2026-09-09T09:00:00Z",
  };
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 1,
    liveSessions: [occupied],
  });
  mocks.backend.closeRuntimeSession.mockResolvedValue({
    maxLiveSessions: 1,
    liveSessions: [],
  });
  let started = false;
  mocks.backend.startSession.mockImplementation(async () => {
    started = true;
    return runtimeSession();
  });
  mocks.backend.listSessions.mockImplementation(async () =>
    started ? [persistedSession()] : [],
  );
  mocks.backend.sendTask.mockResolvedValue(acceptedDispatch());

  await renderConfiguredFirstTask();
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Keep this draft through capacity management" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  fireEvent.click(await screen.findByRole("button", { name: "Start task" }));

  expect(
    await screen.findByRole("dialog", { name: "Choose a session to close" }),
  ).toBeTruthy();
  expect(mocks.backend.startSession).not.toHaveBeenCalled();
  expect(mocks.backend.sendTask).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Close Session" }));
  expect(
    await screen.findByRole("dialog", { name: "Review and start" }),
  ).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toContain(
    "Capacity is available",
  );
  expect(
    screen.getAllByText("Keep this draft through capacity management").length,
  ).toBeGreaterThan(0);

  fireEvent.click(screen.getByRole("button", { name: "Start task" }));
  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledOnce());
  expect(mocks.backend.startSession).toHaveBeenCalledOnce();
});

it("keeps accepted first-task work successful when secondary refreshes fail", async () => {
  mocks.backend.startSession.mockResolvedValue(runtimeSession());
  mocks.backend.sendTask.mockResolvedValue(acceptedDispatch());
  await renderConfiguredFirstTask();
  mocks.backend.getRuntimeCapacity.mockRejectedValueOnce(
    new Error("capacity refresh unavailable"),
  );
  mocks.backend.getEfficiencyReceipts.mockRejectedValueOnce(
    new Error("receipt refresh unavailable"),
  );
  mocks.backend.listSessions.mockRejectedValueOnce(
    new Error("session refresh unavailable"),
  );

  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Submit despite secondary refresh failures" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Review and start" }));
  fireEvent.click(await screen.findByRole("button", { name: "Start task" }));

  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledOnce());
  expect(mocks.backend.startSession).toHaveBeenCalledOnce();
  expect(screen.queryByRole("dialog", { name: "Review and start" })).toBeNull();
});

it("ignores attachment validation that finishes after the selected project changes", async () => {
  const secondProject = {
    ...configuredProject(),
    id: "project-2",
    name: "Second project",
    workspacePath: "/tmp/second-project",
  };
  const secondProfile = {
    ...mocks.profile,
    id: "second-profile",
    projectId: secondProject.id,
  };
  const prepared = deferred<
    Array<{
      path: string;
      name: string;
      kind: string;
      sizeBytes: number;
    }>
  >();
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject(), secondProject],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockImplementation((projectId: string) =>
    Promise.resolve(
      projectId === secondProject.id ? [secondProfile] : [mocks.profile],
    ),
  );
  mocks.backend.prepareTaskAttachments.mockReturnValueOnce(prepared.promise);
  mocks.openDialog.mockResolvedValueOnce("/tmp/new-project/evidence.png");

  render(<App />);
  await screen.findByRole("heading", {
    name: "What would you like to work on?",
  });
  fireEvent.click(screen.getByRole("button", { name: "Attach files" }));
  await waitFor(() =>
    expect(mocks.backend.prepareTaskAttachments).toHaveBeenCalledOnce(),
  );
  fireEvent.click(screen.getByRole("button", { name: /^Second project/ }));
  await screen.findByRole("heading", {
    name: "What would you like to work on?",
  });

  await act(async () => {
    prepared.resolve([
      {
        path: "/tmp/new-project/evidence.png",
        name: "evidence.png",
        kind: "image",
        sizeBytes: 128,
      },
    ]);
    await prepared.promise;
  });
  expect(screen.queryByText("evidence.png")).toBeNull();
});

it("restores each first-task draft after project navigation", async () => {
  const secondProject = {
    ...configuredProject(),
    id: "project-2",
    name: "Second project",
    workspacePath: "/tmp/second-project",
  };
  const secondProfile = {
    ...mocks.profile,
    id: "second-profile",
    projectId: secondProject.id,
  };
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject(), secondProject],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockImplementation((projectId: string) =>
    Promise.resolve(
      projectId === secondProject.id ? [secondProfile] : [mocks.profile],
    ),
  );

  render(<App />);
  await screen.findByRole("heading", {
    name: "What would you like to work on?",
  });
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "First project draft" },
  });
  fireEvent.click(screen.getByRole("button", { name: /^Second project/ }));
  await waitFor(() =>
    expect((screen.getByLabelText("Task") as HTMLTextAreaElement).value).toBe(
      "",
    ),
  );
  fireEvent.change(screen.getByLabelText("Task"), {
    target: { value: "Second project draft" },
  });
  fireEvent.click(screen.getByRole("button", { name: /^New project/ }));
  await waitFor(() =>
    expect((screen.getByLabelText("Task") as HTMLTextAreaElement).value).toBe(
      "First project draft",
    ),
  );
});

it("selects the applied team's default agent before opening execution setup", async () => {
  const setupProject = {
    ...mocks.project,
    setupState: "setup-needed",
    primaryAgentGroupId: null,
  };
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [setupProject],
    selectedProjectId: setupProject.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles
    .mockResolvedValueOnce([])
    .mockResolvedValue([mocks.profile]);

  render(<App />);
  await applyXrayTeam();

  expect(
    await screen.findByRole("heading", {
      name: "What would you like to work on?",
    }),
  ).toBeTruthy();
  const start = screen.getByRole("button", { name: "Advanced setup…" });
  expect(start.hasAttribute("disabled")).toBe(false);

  fireEvent.click(start);
  expect(
    await screen.findByRole("dialog", { name: "Start work in New project" }),
  ).toBeTruthy();
  expect(mocks.backend.startSession).not.toHaveBeenCalled();
});

it("recovers when the applied team's agent catalog initially fails to load", async () => {
  const setupProject = {
    ...mocks.project,
    setupState: "setup-needed",
    primaryAgentGroupId: null,
  };
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [setupProject],
    selectedProjectId: setupProject.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles
    .mockResolvedValueOnce([])
    .mockRejectedValueOnce(new Error("database busy"))
    .mockResolvedValue([mocks.profile]);

  render(<App />);
  await applyXrayTeam();

  expect((await screen.findByRole("alert")).textContent).toContain(
    "database busy",
  );
  fireEvent.click(screen.getByRole("button", { name: "Retry agents" }));
  expect(
    await screen.findByRole("heading", {
      name: "What would you like to work on?",
    }),
  ).toBeTruthy();
});

it("continues without a team and starts a standard chat directly", async () => {
  const setupProject = {
    ...mocks.project,
    setupState: "setup-needed",
    primaryAgentGroupId: null,
  };
  const standardChat = {
    ...mocks.profile,
    id: "cnerd:standard-chat",
    role: "standard-chat",
    kind: "standard-chat",
    name: "Standard chat",
    description: "A regular Codex conversation without an applied Agent Team.",
    instructions: "",
    baseInstructions: "",
  };
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [setupProject],
    selectedProjectId: setupProject.id,
    skillLibraryRoots: [],
  });
  let resolveInitialProfiles!: (profiles: (typeof standardChat)[]) => void;
  const initialProfiles = new Promise<(typeof standardChat)[]>((resolve) => {
    resolveInitialProfiles = resolve;
  });
  let teamless = false;
  mocks.backend.continueWithoutAgentGroup.mockImplementationOnce(async () => {
    teamless = true;
    return {
      ...setupProject,
      setupState: "ready",
      primaryAgentGroupId: null,
    };
  });
  mocks.backend.listAgentProfiles
    .mockImplementationOnce(() => initialProfiles)
    .mockImplementation(async () => (teamless ? [standardChat] : []));
  mocks.backend.startSession.mockResolvedValueOnce({
    sessionId: "standard-session",
  });

  render(<App />);
  await waitFor(() =>
    expect(mocks.backend.listAgentProfiles).toHaveBeenCalledTimes(1),
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Continue with no agents" }),
  );

  expect(
    await screen.findByRole(
      "heading",
      { name: "What would you like to work on?" },
      { timeout: 3_000 },
    ),
  ).toBeTruthy();
  await act(async () => {
    resolveInitialProfiles([]);
    await initialProfiles;
  });
  expect(
    screen.getByRole("heading", {
      name: "What would you like to work on?",
    }),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Start empty session" }));
  await waitFor(() =>
    expect(mocks.backend.startSession).toHaveBeenCalledWith(
      setupProject.id,
      standardChat.id,
      null,
      null,
      "manual",
    ),
  );
  expect(screen.queryByRole("dialog", { name: /Start work/ })).toBeNull();
});

it("ignores an applied-team catalog response after the user switches projects", async () => {
  const setupProject = {
    ...mocks.project,
    setupState: "setup-needed",
    primaryAgentGroupId: null,
  };
  const secondProject = {
    ...mocks.project,
    id: "project-2",
    name: "Second project",
    workspacePath: "/tmp/second-project",
    workspaceKind: "folder",
    setupState: "ready",
  };
  const secondProfile = {
    ...mocks.profile,
    id: "second-agent",
    projectId: secondProject.id,
    name: "Second Agent",
  };
  let resolveAppliedProfiles: (
    profiles: Array<typeof mocks.profile>,
  ) => void = () => undefined;
  const appliedProfiles = new Promise<Array<typeof mocks.profile>>(
    (resolve) => {
      resolveAppliedProfiles = resolve;
    },
  );
  let firstProjectLoad = true;
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [setupProject, secondProject],
    selectedProjectId: setupProject.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockImplementation((projectId: string) => {
    if (projectId === secondProject.id) return Promise.resolve([secondProfile]);
    if (firstProjectLoad) {
      firstProjectLoad = false;
      return Promise.resolve([]);
    }
    return appliedProfiles;
  });

  render(<App />);
  await applyXrayTeam();
  expect(
    await screen.findByRole("heading", { name: "Loading project agent" }),
  ).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: /^Second project/ }));
  expect(
    await screen.findByRole("heading", {
      name: "What would you like to work on?",
    }),
  ).toBeTruthy();
  resolveAppliedProfiles([mocks.profile]);
  await waitFor(() =>
    expect(
      screen.getByRole("heading", {
        name: "What would you like to work on?",
      }),
    ).toBeTruthy(),
  );
});

it("keeps a late repository status result out of the newly selected project", async () => {
  const secondProject = {
    ...mocks.project,
    id: "project-2",
    name: "Second project",
    workspacePath: "/tmp/second-project",
    branch: "feature-b",
  };
  const firstStatus = deferred<ReturnType<typeof repositoryStatus>>();
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project, secondProject],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.getRepositoryStatus.mockImplementation(
    (projectId: string, environmentId: string | null) => {
      expect(environmentId).toBeNull();
      return projectId === mocks.project.id
        ? firstStatus.promise
        : Promise.resolve(repositoryStatus(secondProject.id, "feature-b"));
    },
  );

  render(<App />);
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledWith(
      mocks.project.id,
      null,
    ),
  );
  fireEvent.click(
    await screen.findByRole("button", { name: /^Second project/ }),
  );
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledWith(
      secondProject.id,
      null,
    ),
  );
  fireEvent.click(screen.getByRole("tab", { name: "Repository" }));
  expect((await screen.findAllByText("feature-b")).length).toBeGreaterThan(0);

  await act(async () => {
    firstStatus.resolve(repositoryStatus(mocks.project.id, "stale-a"));
    await firstStatus.promise;
  });
  expect(screen.getAllByText("feature-b").length).toBeGreaterThan(0);
  expect(screen.queryByText("stale-a")).toBeNull();
});

it("isolates repository reads when sessions switch environments in one project", async () => {
  const environmentOne = {
    id: "environment-1",
    projectId: mocks.project.id,
    name: "Environment One",
    kind: "worktree",
    workspacePath: "/tmp/new-project-env-1",
    baseCommit: "abc",
    branch: "env-one",
    state: "ready",
    createdAt: "2026-09-01T00:00:00Z",
    updatedAt: "2026-09-01T00:00:00Z",
    archivedAt: null,
    removedAt: null,
    lastError: null,
  };
  const environmentTwo = {
    ...environmentOne,
    id: "environment-2",
    name: "Environment Two",
    workspacePath: "/tmp/new-project-env-2",
    branch: "env-two",
  };
  const session = (id: string, name: string, environmentId: string) => ({
    id,
    projectId: mocks.project.id,
    providerId: "codex",
    providerSessionRef: `thread-${id}`,
    environmentId,
    agentProfileId: null,
    agentProfileName: name,
    agentProfileRole: "assistant",
    agentProfileDescription: "",
    agentProfileInstructions: "",
    availableSkills: [],
    sandboxMode: "workspace-write",
    contextFileLimit: 8,
    contextTokenBudget: 16_000,
    runSeconds: 900,
    toolCallLimit: 20,
    state: "ready",
    startedAt:
      id === "session-1" ? "2026-09-01T10:00:00Z" : "2026-09-01T11:00:00Z",
    endedAt: null,
    archivedAt: null,
  });
  const firstEnvironmentStatus =
    deferred<ReturnType<typeof repositoryStatus>>();
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listSessions.mockResolvedValueOnce([
    session("session-1", "Environment One", environmentOne.id),
    session("session-2", "Environment Two", environmentTwo.id),
  ]);
  mocks.backend.listProjectEnvironments.mockResolvedValueOnce([
    environmentOne,
    environmentTwo,
  ]);
  mocks.backend.getRepositoryStatus.mockImplementation(
    (_projectId: string, environmentId: string | null) => {
      if (environmentId === environmentOne.id) {
        return firstEnvironmentStatus.promise;
      }
      return Promise.resolve(
        repositoryStatus(
          mocks.project.id,
          environmentId === environmentTwo.id ? "env-two" : "main",
        ),
      );
    },
  );

  render(<App />);
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledWith(
      mocks.project.id,
      environmentOne.id,
    ),
  );
  fireEvent.click(
    await screen.findByRole("button", { name: /Environment Two session/ }),
  );
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledWith(
      mocks.project.id,
      environmentTwo.id,
    ),
  );
  fireEvent.click(screen.getByRole("tab", { name: "Repository" }));
  expect((await screen.findAllByText("env-two")).length).toBeGreaterThan(0);

  await act(async () => {
    firstEnvironmentStatus.resolve(
      repositoryStatus(mocks.project.id, "stale-env-one"),
    );
    await firstEnvironmentStatus.promise;
  });
  expect(screen.getAllByText("env-two").length).toBeGreaterThan(0);
  expect(screen.queryByText("stale-env-one")).toBeNull();
});

it("keeps the newest same-target repository refresh when reads finish in reverse order", async () => {
  const older = deferred<ReturnType<typeof repositoryStatus>>();
  const newer = deferred<ReturnType<typeof repositoryStatus>>();
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.getRepositoryStatus
    .mockReturnValueOnce(older.promise)
    .mockReturnValueOnce(newer.promise);

  render(<App />);
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledTimes(1),
  );
  fireEvent.click(screen.getByTitle("Open project repository"));
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledTimes(2),
  );
  await act(async () => {
    newer.resolve(repositoryStatus(mocks.project.id, "newest"));
    await newer.promise;
  });
  expect((await screen.findAllByText("newest")).length).toBeGreaterThan(0);

  await act(async () => {
    older.resolve(repositoryStatus(mocks.project.id, "older"));
    await older.promise;
  });
  expect(screen.getAllByText("newest").length).toBeGreaterThan(0);
  expect(screen.queryByText("older")).toBeNull();
});

it("ignores a stale repository failure and its loading cleanup", async () => {
  const older = deferred<ReturnType<typeof repositoryStatus>>();
  const newer = deferred<ReturnType<typeof repositoryStatus>>();
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.getRepositoryStatus
    .mockReturnValueOnce(older.promise)
    .mockReturnValueOnce(newer.promise);

  render(<App />);
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledTimes(1),
  );
  fireEvent.click(screen.getByTitle("Open project repository"));
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledTimes(2),
  );
  await act(async () => {
    newer.resolve(repositoryStatus(mocks.project.id, "current"));
    await newer.promise;
  });
  await screen.findByRole("button", { name: "Refresh repository status" });

  await act(async () => {
    older.reject(new Error("stale status failure"));
    await older.promise.catch(() => undefined);
  });
  expect(screen.queryByText("stale status failure")).toBeNull();
  expect(
    screen
      .getByRole("button", { name: "Refresh repository status" })
      .hasAttribute("disabled"),
  ).toBe(false);
});

it("keeps the newest selected file diff when an older preview finishes last", async () => {
  const firstDiff = deferred<{
    path: string;
    diff: string;
    binary: boolean;
    truncated: boolean;
  }>();
  const secondDiff = deferred<{
    path: string;
    diff: string;
    binary: boolean;
    truncated: boolean;
  }>();
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.getRepositoryStatus.mockResolvedValueOnce(
    repositoryStatus(mocks.project.id, "main", ["src/x.ts", "src/y.ts"]),
  );
  mocks.backend.getRepositoryDiff.mockImplementation(
    (_projectId: string, _environmentId: string | null, path: string) =>
      path === "src/x.ts" ? firstDiff.promise : secondDiff.promise,
  );

  render(<App />);
  fireEvent.click(await screen.findByRole("tab", { name: /Repository/ }));
  await waitFor(() =>
    expect(mocks.backend.getRepositoryDiff).toHaveBeenCalledWith(
      mocks.project.id,
      null,
      "src/x.ts",
    ),
  );
  fireEvent.click(screen.getByRole("button", { name: /src\/y\.ts/ }));
  await waitFor(() =>
    expect(mocks.backend.getRepositoryDiff).toHaveBeenCalledWith(
      mocks.project.id,
      null,
      "src/y.ts",
    ),
  );
  await act(async () => {
    secondDiff.resolve({
      path: "src/y.ts",
      diff: "@@ y @@\n+new y",
      binary: false,
      truncated: false,
    });
    await secondDiff.promise;
  });
  expect(screen.getByText("+new y")).toBeTruthy();

  await act(async () => {
    firstDiff.resolve({
      path: "src/x.ts",
      diff: "@@ x @@\n+stale x",
      binary: false,
      truncated: false,
    });
    await firstDiff.promise;
  });
  expect(screen.getByText("+new y")).toBeTruthy();
  expect(screen.queryByText("+stale x")).toBeNull();
});

it("finishes a captured repository mutation without repainting another project", async () => {
  const secondProject = {
    ...mocks.project,
    id: "project-2",
    name: "Second project",
    workspacePath: "/tmp/second-project",
    branch: "feature-b",
  };
  const commit = deferred<{
    status: ReturnType<typeof repositoryStatus>;
    summary: string;
  }>();
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project, secondProject],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.getRepositoryStatus.mockImplementation((projectId: string) =>
    Promise.resolve(
      projectId === mocks.project.id
        ? repositoryStatus(mocks.project.id, "main", ["src/a.ts"])
        : repositoryStatus(secondProject.id, "feature-b"),
    ),
  );
  mocks.backend.getRepositoryDiff.mockResolvedValue({
    path: "src/a.ts",
    diff: "@@ a @@\n+new a",
    binary: false,
    truncated: false,
  });
  mocks.backend.commitRepositoryChanges.mockReturnValueOnce(commit.promise);

  render(<App />);
  fireEvent.click(await screen.findByRole("tab", { name: /Repository/ }));
  expect((await screen.findAllByText("src/a.ts")).length).toBeGreaterThan(0);
  fireEvent.change(screen.getByLabelText("Commit message"), {
    target: { value: "Commit project A" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Commit 1" }));
  await waitFor(() =>
    expect(mocks.backend.commitRepositoryChanges).toHaveBeenCalledWith(
      mocks.project.id,
      null,
      ["src/a.ts"],
      "Commit project A",
    ),
  );

  fireEvent.click(screen.getByRole("button", { name: /^Second project/ }));
  expect((await screen.findAllByText("feature-b")).length).toBeGreaterThan(0);
  await act(async () => {
    commit.resolve({
      status: repositoryStatus(mocks.project.id, "main"),
      summary: "Committed project A",
    });
    await commit.promise;
  });

  expect(screen.getAllByText("feature-b").length).toBeGreaterThan(0);
  expect(screen.queryByText("Committed project A")).toBeNull();
  expect(mocks.backend.commitRepositoryChanges).toHaveBeenCalledTimes(1);
});

it("clears repository drafts and remote confirmation when the target changes", async () => {
  const secondProject = {
    ...mocks.project,
    id: "project-2",
    name: "Second project",
    workspacePath: "/tmp/second-project",
  };
  const statusFor = (projectId: string, branch: string) => ({
    ...repositoryStatus(projectId, branch, ["src/shared.ts"]),
    ahead: 1,
    canPush: true,
  });
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project, secondProject],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.getRepositoryStatus.mockImplementation((projectId: string) =>
    Promise.resolve(
      projectId === mocks.project.id
        ? statusFor(mocks.project.id, "main")
        : statusFor(secondProject.id, "feature-b"),
    ),
  );
  mocks.backend.getRepositoryDiff.mockResolvedValue({
    path: "src/shared.ts",
    diff: "@@ shared @@\n+change",
    binary: false,
    truncated: false,
  });

  render(<App />);
  fireEvent.click(await screen.findByRole("tab", { name: /Repository/ }));
  await screen.findByRole("button", { name: "Push 1" });
  fireEvent.change(screen.getByLabelText("Commit message"), {
    target: { value: "Only for project A" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Push 1" }));
  expect(
    screen.getByRole("alertdialog", { name: "Push 1 commit?" }),
  ).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: /^Second project/ }));
  await waitFor(() =>
    expect(mocks.backend.getRepositoryStatus).toHaveBeenCalledWith(
      secondProject.id,
      null,
    ),
  );
  await screen.findByLabelText("Commit message");
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(
    (screen.getByLabelText("Commit message") as HTMLTextAreaElement).value,
  ).toBe("");
  expect(mocks.backend.pushRepository).not.toHaveBeenCalled();
});

it("refuses repository data returned for another project", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.getRepositoryStatus.mockResolvedValueOnce(
    repositoryStatus("wrong-project", "wrong"),
  );

  render(<App />);
  fireEvent.click(await screen.findByRole("tab", { name: /Repository/ }));
  expect(
    await screen.findByText(
      "Repository details did not match the requested project. Refresh before continuing.",
    ),
  ).toBeTruthy();
  expect(mocks.backend.commitRepositoryChanges).not.toHaveBeenCalled();
  expect(mocks.backend.pullRepository).not.toHaveBeenCalled();
  expect(mocks.backend.pushRepository).not.toHaveBeenCalled();
});

it("keeps a background approval visible above Settings", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: "background-session",
        projectId: mocks.project.id,
        providerId: "codex",
        state: "awaiting_approval",
        activeRunId: "run-background",
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });

  const { container } = render(<App />);
  await screen.findByText("Approval needed");
  fireEvent.click(await screen.findByRole("button", { name: "Open Settings" }));
  await screen.findByRole("button", {
    name: "Return to workspace from Settings",
  });

  const overlay = container.querySelector(".app-overlay-alerts");
  expect(overlay).not.toBeNull();
  expect(overlay?.textContent).toContain("Approval needed");
  expect(overlay?.closest(".app-content")).toBeNull();
  expect(container.querySelector(".app-content")?.textContent).not.toContain(
    "Approval needed",
  );
});

it("keeps a live approval that arrives while session history is loading", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue([persistedSession()]);
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: "session-first-task",
        projectId: mocks.project.id,
        providerId: "codex",
        state: "working",
        activeRunId: "run-live",
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  const history = deferred<unknown>();
  mocks.backend.getSessionHistoryPage.mockReturnValueOnce(history.promise);

  render(<App />);
  await waitFor(() =>
    expect(mocks.backend.getSessionHistoryPage).toHaveBeenCalled(),
  );
  await waitFor(() =>
    expect(mocks.backend.getRuntimeCapacity).toHaveBeenCalled(),
  );
  await act(async () => undefined);
  const subscriber = mocks.codexSubscribe.mock.calls[0]?.[0];
  expect(subscriber).toBeTypeOf("function");
  act(() => {
    subscriber({
      sessionId: "session-first-task",
      projectId: mocks.project.id,
      events: [
        {
          type: "approval.required",
          approval: {
            requestId: 41,
            actionType: "command",
            title: "Run the test suite",
            summary: "pnpm test",
            command: "pnpm test",
          },
        },
      ],
    });
  });
  // The snapshot was read before the approval was recorded.
  await act(async () => {
    history.resolve({
      runs: [
        {
          run: {
            id: "run-live",
            sessionId: "session-first-task",
            prompt: "Run the tests",
            assembledPrompt: null,
            appliedSkills: [],
            skillCheckEnabled: false,
            webResearchMode: "disabled",
            attachments: [],
            runPurpose: "standard",
            state: "running",
            startedAt: "2026-09-09T10:00:01Z",
            endedAt: null,
            errorSummary: null,
          },
          events: [],
          approvals: [],
          usage: null,
          contextAudit: null,
          routingDecision: null,
        },
      ],
      hasMore: false,
    });
    await history.promise;
  });

  expect(
    await screen.findByRole("region", {
      name: "Pending approval: Run the test suite",
    }),
  ).toBeTruthy();
});

it("blocks with a Retry button when startup cannot load projects", async () => {
  mocks.backend.bootstrap.mockRejectedValueOnce(new Error("database locked"));
  render(<App />);
  const failure = await screen.findByRole("alert");
  expect(failure.textContent).toContain("Forge could not load your projects");
  expect(failure.textContent).toContain("database locked");
  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  await waitFor(() => expect(mocks.backend.bootstrap).toHaveBeenCalledTimes(2));
  await waitFor(() =>
    expect(screen.queryByText("Forge could not load your projects")).toBeNull(),
  );
});

it("shows a missing Codex CLI on the main screen at startup", async () => {
  mocks.backend.listProviderConnections.mockResolvedValueOnce([
    {
      id: "codex-cli",
      providerId: "codex",
      name: "Codex CLI",
      connectionKind: "local_cli",
      available: false,
      authenticated: false,
      isDefault: true,
      setupSummary: "Not installed",
      statusDetail: null,
    },
  ]);
  render(<App />);
  const notice = await screen.findByText("Codex is not ready.");
  expect(notice.closest(".app-content")).not.toBeNull();
  expect(notice.parentElement?.textContent).toContain(
    "Forge could not find the Codex CLI.",
  );
  expect(notice.parentElement?.textContent).toContain("sign in");
});

it("ignores a late session list from a project the user already left", async () => {
  const secondProject = {
    ...configuredProject(),
    id: "project-2",
    name: "Second project",
    workspacePath: "/tmp/second-project",
  };
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject(), secondProject],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  const secondSessions = deferred<unknown[]>();
  mocks.backend.listSessions.mockImplementation((projectId: string) =>
    projectId === secondProject.id
      ? secondSessions.promise
      : Promise.resolve([]),
  );

  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", { name: /^Second project/ }),
  );
  await waitFor(() =>
    expect(mocks.backend.listSessions).toHaveBeenCalledWith(secondProject.id),
  );
  fireEvent.click(screen.getByRole("button", { name: /^New project/ }));
  await waitFor(() =>
    expect(mocks.backend.selectProject).toHaveBeenLastCalledWith(
      mocks.project.id,
    ),
  );
  await act(async () => {
    secondSessions.resolve([
      { ...persistedSession(), id: "session-second", projectId: "project-2" },
    ]);
    await secondSessions.promise;
  });
  await act(async () => undefined);
  expect(
    mocks.backend.getSessionHistoryPage.mock.calls.some(
      ([sessionId]) => sessionId === "session-second",
    ),
  ).toBe(false);
  // The current project's session list must not be replaced by the late
  // result for the project the user left.
  fireEvent.keyDown(window, { key: "k", ctrlKey: true });
  await screen.findByRole("listbox", { name: "Commands" });
  expect(screen.queryByText(/Open Session:/)).toBeNull();
});

function historyRun(
  id: string,
  sessionId: string,
  prompt: string,
  state = "running",
) {
  return {
    run: {
      id,
      sessionId,
      prompt,
      assembledPrompt: null,
      appliedSkills: [],
      skillCheckEnabled: false,
      webResearchMode: "disabled",
      attachments: [],
      runPurpose: "standard",
      state,
      startedAt: "2026-09-09T10:00:01Z",
      endedAt: state === "running" ? null : "2026-09-09T10:00:02Z",
      errorSummary: null,
    },
    events: [],
    approvals: [],
    usage: null,
    contextAudit: null,
    routingDecision: null,
  };
}

function historyRunWithText(
  id: string,
  sessionId: string,
  prompt: string,
  text: string,
) {
  return {
    ...historyRun(id, sessionId, prompt),
    events: [
      {
        id: `${id}-event-1`,
        runId: id,
        sequence: 1,
        eventType: "item/agentMessage/delta",
        payload: {
          method: "item/agentMessage/delta",
          params: { itemId: "answer", delta: text },
        },
        createdAt: "2026-09-09T10:00:01Z",
      },
    ],
  };
}

/** A run whose persisted history holds `deltas` as events 1..n. */
function historyRunWithDeltas(
  id: string,
  sessionId: string,
  prompt: string,
  deltas: string[],
  providerId = "codex",
) {
  return historyRunWithPayloads(
    id,
    sessionId,
    prompt,
    deltas.map((delta) =>
      providerId === "openai-compatible"
        ? { type: "openai_compatible_chunk", message_id: "answer", delta }
        : {
            method: "item/agentMessage/delta",
            params: { itemId: "answer", delta },
          },
    ),
  );
}

function historyRunWithPayloads(
  id: string,
  sessionId: string,
  prompt: string,
  payloads: Record<string, unknown>[],
) {
  return {
    ...historyRun(id, sessionId, prompt),
    events: payloads.map((payload, index) => ({
      id: `${id}-event-${index + 1}`,
      runId: id,
      sequence: index + 1,
      eventType: String(payload.method ?? payload.type),
      payload,
      createdAt: "2026-09-09T10:00:01Z",
    })),
    lastSequence: payloads.length,
  };
}

async function waitForArmDelay() {
  await act(async () => {
    await new Promise((resolve) => window.setTimeout(resolve, 600));
  });
}

async function openSessionFromPalette(name: string) {
  fireEvent.keyDown(window, { key: "k", ctrlKey: true });
  fireEvent.click(
    await screen.findByRole("option", {
      name: new RegExp(`Open Session: ${name}`),
    }),
  );
}

function sessionNamed(id: string, agentProfileName: string) {
  return {
    ...persistedSession(),
    id,
    agentProfileName,
    startedAt: "2026-09-08T10:00:00Z",
  };
}

it("keeps approvals blocked until the newest history load finishes", async () => {
  const thirdSession = sessionNamed("session-third", "Third Agent");
  const otherSession = sessionNamed("session-other", "Other Agent");
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue([
    persistedSession(),
    thirdSession,
    otherSession,
  ]);
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        providerId: "codex",
        state: "working",
        activeRunId: "run-other",
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  const thirdHistory = deferred<unknown>();
  const otherHistory = deferred<unknown>();
  mocks.backend.getSessionHistoryPage.mockImplementation((sessionId: string) =>
    sessionId === otherSession.id
      ? otherHistory.promise
      : sessionId === thirdSession.id
        ? thirdHistory.promise
        : Promise.resolve({ runs: [], hasMore: false }),
  );

  try {
    render(<App />);
    await screen.findByLabelText("Project task");
    await waitFor(() =>
      expect(mocks.backend.getRuntimeCapacity).toHaveBeenCalled(),
    );
    await act(async () => undefined);
    const subscriber = mocks.codexSubscribe.mock.calls[0]?.[0];
    act(() => {
      subscriber({
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        events: [
          {
            type: "approval.required",
            approval: {
              requestId: 7,
              actionType: "command",
              title: "Run the linter",
              summary: "pnpm lint",
              command: "pnpm lint",
            },
          },
        ],
      });
    });

    await openSessionFromPalette("Third Agent");
    await waitFor(() =>
      expect(mocks.backend.getSessionHistoryPage).toHaveBeenCalledWith(
        thirdSession.id,
      ),
    );
    await openSessionFromPalette("Other Agent");
    await screen.findByRole("region", {
      name: "Pending approval: Run the linter",
    });

    // The superseded load finishes first; the newer load is still running,
    // so the approval on screen must stay blocked.
    await act(async () => {
      thirdHistory.resolve({ runs: [], hasMore: false });
      await thirdHistory.promise;
    });
    await waitForArmDelay();
    const approve = () =>
      screen.getByRole("button", { name: "Approve once" }) as HTMLButtonElement;
    expect(approve().disabled).toBe(true);

    // The backend records each event before emitting it, so the snapshot
    // holds the approval that arrived before the read started.
    await act(async () => {
      otherHistory.resolve({
        runs: [
          {
            ...historyRun("run-other", otherSession.id, "Lint it"),
            events: [
              {
                id: "run-other-event-1",
                runId: "run-other",
                sequence: 1,
                eventType: "item/commandExecution/requestApproval",
                payload: {
                  id: 7,
                  method: "item/commandExecution/requestApproval",
                  params: { command: "pnpm lint" },
                },
                createdAt: "2026-09-09T10:00:01Z",
              },
            ],
          },
        ],
        hasMore: false,
      });
      await otherHistory.promise;
    });
    await waitForArmDelay();
    expect(approve().disabled).toBe(false);
  } finally {
    mocks.backend.getSessionHistoryPage.mockReset().mockResolvedValue({
      runs: [],
      hasMore: false,
      nextCursor: null,
    });
  }
});

it("keeps streamed text that arrives while session history is loading", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue([persistedSession()]);
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: "session-first-task",
        projectId: mocks.project.id,
        providerId: "openai-compatible",
        state: "working",
        activeRunId: "run-live",
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  const history = deferred<unknown>();
  mocks.backend.getSessionHistoryPage.mockReturnValueOnce(history.promise);

  render(<App />);
  await waitFor(() =>
    expect(mocks.backend.getSessionHistoryPage).toHaveBeenCalled(),
  );
  await waitFor(() =>
    expect(mocks.backend.getRuntimeCapacity).toHaveBeenCalled(),
  );
  await act(async () => undefined);
  const subscriber = mocks.codexSubscribe.mock.calls[0]?.[0];
  act(() => {
    subscriber({
      sessionId: "session-first-task",
      projectId: mocks.project.id,
      events: [
        { type: "message.delta", itemId: "answer", text: "Streamed while " },
        { type: "message.delta", itemId: "answer", text: "loading." },
      ],
    });
  });
  // The snapshot was read before the deltas were recorded, and holds the
  // prompt and the output persisted before the read started.
  await act(async () => {
    history.resolve({
      runs: [
        historyRunWithText(
          "run-live",
          "session-first-task",
          "Explain it",
          "Earlier output. ",
        ),
      ],
      hasMore: false,
    });
    await history.promise;
  });

  expect(
    (await screen.findAllByText("Earlier output. Streamed while loading."))
      .length,
  ).toBeGreaterThan(0);
  expect(screen.getAllByText("Explain it").length).toBeGreaterThan(0);
  // Later events build on the merged view, not on a headless partial one.
  act(() => {
    subscriber({
      sessionId: "session-first-task",
      projectId: mocks.project.id,
      events: [{ type: "message.delta", itemId: "answer", text: " More." }],
    });
  });
  expect(
    (
      await screen.findAllByText(
        "Earlier output. Streamed while loading. More.",
      )
    ).length,
  ).toBeGreaterThan(0);
  expect(screen.getAllByText("Explain it").length).toBeGreaterThan(0);
});

/**
 * Opens the persisted session at boot while its run is live, holding the
 * first history read open. Returns the live-event subscriber and the read.
 */
async function startLiveHistoryLoad(
  providerId = "codex",
  otherSessions: ReturnType<typeof persistedSession>[] = [],
) {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue([
    { ...persistedSession(), providerId },
    ...otherSessions,
  ]);
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: "session-first-task",
        projectId: mocks.project.id,
        providerId,
        state: "working",
        activeRunId: "run-live",
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  const history = deferred<unknown>();
  mocks.backend.getSessionHistoryPage.mockReturnValueOnce(history.promise);
  const view = render(<App />);
  await waitFor(() =>
    expect(mocks.backend.getSessionHistoryPage).toHaveBeenCalled(),
  );
  await waitFor(() =>
    expect(mocks.backend.getRuntimeCapacity).toHaveBeenCalled(),
  );
  await act(async () => undefined);
  const subscriber = mocks.codexSubscribe.mock.calls[0]?.[0];
  expect(subscriber).toBeTypeOf("function");
  const deliver = (
    sequence: number | null,
    events: unknown[],
    runId: string | null = "run-live",
  ) =>
    act(() => {
      subscriber({
        sessionId: "session-first-task",
        projectId: mocks.project.id,
        providerId,
        runId,
        sequence,
        events,
      });
    });
  const resolve = async (history_: unknown, read = history) => {
    await act(async () => {
      read.resolve(history_);
      await read.promise;
    });
  };
  return { view, deliver, history, resolve };
}

function agentResponses() {
  return [...document.querySelectorAll(".agent-response")].map(
    (node) => node.textContent ?? "",
  );
}

async function expectAgentText(text: string) {
  await waitFor(() => expect(agentResponses()).toContain(text));
}

const liveDelta = (text: string) => ({
  type: "message.delta",
  itemId: "answer",
  text,
});

it("keeps a delta that arrives during a history load and equals the end of the snapshot text", async () => {
  const { deliver, resolve } = await startLiveHistoryLoad();
  deliver(2, [liveDelta("\n")]);
  deliver(3, [liveDelta("Line two.")]);
  await resolve({
    runs: [
      historyRunWithDeltas("run-live", "session-first-task", "Explain it", [
        "Line one.\n",
      ]),
    ],
    hasMore: false,
  });
  await expectAgentText("Line one.\n\nLine two.");
});

it("keeps a repeated table token that arrives during a history load", async () => {
  const { deliver, resolve } = await startLiveHistoryLoad();
  deliver(2, [liveDelta("---|")]);
  await resolve({
    runs: [
      historyRunWithDeltas("run-live", "session-first-task", "Draw it", [
        "|---|---|",
      ]),
    ],
    hasMore: false,
  });
  await expectAgentText("|---|---|---|");
});

it("does not apply an event twice when it is delivered after the history read that holds it", async () => {
  const { deliver, resolve } = await startLiveHistoryLoad();
  await resolve({
    runs: [
      historyRunWithDeltas("run-live", "session-first-task", "Greet", [
        "Hello ",
        "world.",
      ]),
    ],
    hasMore: false,
  });
  await expectAgentText("Hello world.");
  // Recorded before the read, delivered after it: already in the view.
  deliver(2, [liveDelta("world.")]);
  deliver(3, [liveDelta(" Bye.")]);
  await expectAgentText("Hello world. Bye.");
});

it("shows a command start and a sub-agent completion that arrive during a history load", async () => {
  const { deliver, resolve } = await startLiveHistoryLoad();
  deliver(2, [
    { type: "command.started", itemId: "cmd-1", command: "pnpm test" },
  ]);
  deliver(3, [
    {
      type: "agent.updated",
      agentId: "child-1",
      name: "Reviewer",
      status: "completed",
    },
  ]);
  await resolve({
    runs: [
      historyRunWithDeltas("run-live", "session-first-task", "Test it", [
        "Working.",
      ]),
    ],
    hasMore: false,
  });
  fireEvent.click(
    await screen.findByRole("button", { name: /· 2 activity events/ }),
  );
  expect(screen.getByText("Command started")).toBeTruthy();
  expect(screen.getByText("Reviewer completed")).toBeTruthy();
});

it("does not add a second approval row for an approval the history read holds", async () => {
  const { deliver, resolve } = await startLiveHistoryLoad();
  deliver(1, [
    {
      type: "approval.required",
      approval: {
        requestId: 7,
        actionType: "command",
        title: "Run the linter",
        summary: "pnpm lint",
        command: "pnpm lint",
      },
    },
  ]);
  await resolve({
    runs: [
      historyRunWithPayloads("run-live", "session-first-task", "Lint it", [
        {
          id: 7,
          method: "item/commandExecution/requestApproval",
          params: { command: "pnpm lint" },
        },
      ]),
    ],
    hasMore: false,
  });
  expect(
    await screen.findByRole("region", {
      name: /Pending approval/,
    }),
  ).toBeTruthy();
  expect(
    screen.getByRole("button", { name: /· 1 activity events/ }),
  ).toBeTruthy();
});

it("keeps OpenAI-compatible text through a history load and ends on the complete reply", async () => {
  const { deliver, resolve } = await startLiveHistoryLoad("openai-compatible");
  const chunk = (delta: string) =>
    normalizeOpenAICompatibleEnvelope({
      type: "openai_compatible_chunk",
      message_id: "answer",
      delta,
    });
  deliver(2, chunk("\n"));
  deliver(3, chunk("Line two."));
  await resolve({
    runs: [
      historyRunWithDeltas(
        "run-live",
        "session-first-task",
        "Explain it",
        ["Line one.\n"],
        "openai-compatible",
      ),
    ],
    hasMore: false,
  });
  await expectAgentText("Line one.\n\nLine two.");
  deliver(
    4,
    normalizeOpenAICompatibleEnvelope({
      type: "openai_compatible_message",
      message_id: "answer",
      text: "Line one.\n\nLine two. Final.",
    }),
  );
  deliver(
    null,
    normalizeOpenAICompatibleEnvelope({ type: "cnerd_run_completed" }),
  );
  await expectAgentText("Line one.\n\nLine two. Final.");
  expect(screen.queryByText(/Line two\.Line two\./)).toBeNull();
});

it("merges only the newest of two overlapping history loads of a session", async () => {
  const otherSession = sessionNamed("session-other", "Other Agent");
  const second = deferred<unknown>();
  const reads = [second];
  mocks.backend.getSessionHistoryPage.mockImplementation((sessionId: string) =>
    sessionId === "session-first-task"
      ? (reads.shift()?.promise ??
        Promise.resolve({ runs: [], hasMore: false }))
      : Promise.resolve({ runs: [], hasMore: false }),
  );
  try {
    const {
      deliver,
      history: first,
      resolve,
    } = await startLiveHistoryLoad("codex", [otherSession]);
    // Reopen the session while its first read is still running.
    fireEvent.click(
      await screen.findByRole("button", { name: /Other Agent session/ }),
    );
    await waitFor(() =>
      expect(mocks.backend.getSessionHistoryPage).toHaveBeenCalledWith(
        otherSession.id,
      ),
    );
    fireEvent.click(
      (
        await screen.findAllByRole("button", {
          name: new RegExp(`^${mocks.profile.name} session`),
        })
      )[0]!,
    );
    await waitFor(() => expect(reads).toHaveLength(0));
    deliver(2, [liveDelta("---|")]);
    await resolve(
      {
        runs: [
          historyRunWithDeltas("run-live", "session-first-task", "Draw it", [
            "|---|---|",
          ]),
        ],
        hasMore: false,
      },
      second,
    );
    // The superseded read finishes last with an older snapshot; it is ignored.
    await resolve(
      {
        runs: [historyRun("run-live", "session-first-task", "Draw it")],
        hasMore: false,
      },
      first,
    );
    await expectAgentText("|---|---|---|");
    deliver(3, [liveDelta(" Done.")]);
    await expectAgentText("|---|---|---| Done.");
  } finally {
    mocks.backend.getSessionHistoryPage.mockReset().mockResolvedValue({
      runs: [],
      hasMore: false,
      nextCursor: null,
    });
  }
});

it("shows the full history of a run the UI did not submit when its events arrived first", async () => {
  const otherSession = sessionNamed("session-other", "Other Agent");
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue([
    persistedSession(),
    otherSession,
  ]);
  // A scheduled run the UI never submitted is live in the other session.
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        providerId: "codex",
        state: "working",
        activeRunId: "run-scheduled",
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  const history = deferred<unknown>();
  mocks.backend.getSessionHistoryPage.mockImplementation((sessionId: string) =>
    sessionId === otherSession.id
      ? history.promise
      : Promise.resolve({ runs: [], hasMore: false }),
  );

  try {
    render(<App />);
    await screen.findByLabelText("Project task");
    await waitFor(() =>
      expect(mocks.backend.getRuntimeCapacity).toHaveBeenCalled(),
    );
    await act(async () => undefined);
    const subscriber = mocks.codexSubscribe.mock.calls[0]?.[0];
    // Events stream while the session is not open; all are recorded.
    act(() => {
      subscriber({
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        runId: "run-scheduled",
        sequence: 1,
        events: [
          { type: "message.delta", itemId: "answer", text: "Scheduled " },
        ],
      });
    });
    await openSessionFromPalette("Other Agent");
    await waitFor(() =>
      expect(mocks.backend.getSessionHistoryPage).toHaveBeenCalledWith(
        otherSession.id,
      ),
    );
    // Recorded and emitted while the read is in flight: the snapshot below
    // already holds "work " (sequence 2), so it must not be appended twice.
    act(() => {
      subscriber({
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        runId: "run-scheduled",
        sequence: 2,
        events: [{ type: "message.delta", itemId: "answer", text: "work " }],
      });
      subscriber({
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        runId: "run-scheduled",
        sequence: 3,
        events: [
          { type: "message.delta", itemId: "answer", text: "continues." },
        ],
      });
    });
    await act(async () => {
      history.resolve({
        runs: [
          historyRunWithDeltas(
            "run-scheduled",
            otherSession.id,
            "Nightly audit",
            ["Scheduled ", "work "],
          ),
        ],
        hasMore: false,
      });
      await history.promise;
    });

    expect(
      (await screen.findAllByText("Scheduled work continues.")).length,
    ).toBeGreaterThan(0);
    expect(screen.getAllByText("Nightly audit").length).toBeGreaterThan(0);
  } finally {
    mocks.backend.getSessionHistoryPage.mockReset().mockResolvedValue({
      runs: [],
      hasMore: false,
      nextCursor: null,
    });
  }
});

/** Renders the app on a ready live session and sends one task as run-first-task. */
async function submitFirstLiveTask(sessions = [persistedSession()]) {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue(sessions);
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: "session-first-task",
        projectId: mocks.project.id,
        providerId: "codex",
        state: "ready",
        activeRunId: null,
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  mocks.backend.sendTask.mockResolvedValueOnce(acceptedDispatch());
  render(<App />);
  const task = await screen.findByLabelText("Project task");
  await waitFor(() =>
    expect((task as HTMLTextAreaElement).disabled).toBe(false),
  );
  fireEvent.change(task, { target: { value: "First task" } });
  fireEvent.click(screen.getByRole("button", { name: "Send task" }));
  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledOnce());
  await act(async () => undefined);
  const subscriber = mocks.codexSubscribe.mock.calls[0]?.[0];
  expect(subscriber).toBeTypeOf("function");
  const deliver = (
    runId: string | null,
    sequence: number | null,
    events: unknown[],
    sessionId = "session-first-task",
  ) =>
    act(() => {
      subscriber({
        sessionId,
        projectId: mocks.project.id,
        runId,
        sequence,
        events,
      });
    });
  return { deliver };
}

function endedHistoryRun<
  T extends { run: ReturnType<typeof historyRun>["run"] },
>(history: T, state = "completed"): T {
  return {
    ...history,
    run: { ...history.run, state, endedAt: "2026-09-09T10:00:02Z" },
  };
}

it("never applies a run started elsewhere to the previous run's view, or the previous run's late event to it", async () => {
  try {
    const { deliver } = await submitFirstLiveTask();
    deliver("run-first-task", 1, [liveDelta("Run A answer.")]);
    deliver("run-first-task", 2, [
      { type: "run.completed", state: "completed" },
    ]);
    await expectAgentText("Run A answer.");

    // A scheduled run starts in the same session without a submission here.
    mocks.backend.getSessionHistoryPage.mockResolvedValue({
      runs: [
        endedHistoryRun(
          historyRunWithDeltas(
            "run-first-task",
            "session-first-task",
            "First task",
            ["Run A answer."],
          ),
        ),
        historyRunWithDeltas("run-b", "session-first-task", "Nightly audit", [
          "Run B output.",
        ]),
      ],
      hasMore: false,
    });
    deliver("run-b", 1, [liveDelta("Run B output.")]);
    await expectAgentText("Run B output.");
    expect(agentResponses()).toContain("Run A answer.");
    expect(
      agentResponses().some((text) => text.includes("A answer.Run B")),
    ).toBe(false);

    // A late event of run A never lands on run B's view.
    deliver("run-first-task", 3, [liveDelta(" Late.")]);
    deliver("run-b", 2, [liveDelta(" More.")]);
    await expectAgentText("Run B output. More.");
    expect(agentResponses().some((text) => text.includes("Late."))).toBe(false);
  } finally {
    mocks.backend.getSessionHistoryPage.mockReset().mockResolvedValue({
      runs: [],
      hasMore: false,
      nextCursor: null,
    });
  }
});

it("keeps a late event of the previous run off a pending submission's view", async () => {
  const { deliver } = await submitFirstLiveTask();
  deliver("run-first-task", 1, [liveDelta("Run A answer.")]);
  deliver("run-first-task", 2, [{ type: "run.completed", state: "completed" }]);
  await expectAgentText("Run A answer.");
  await waitFor(() =>
    expect(
      (screen.getByLabelText("Project task") as HTMLTextAreaElement).disabled,
    ).toBe(false),
  );

  const secondDispatch = deferred<ReturnType<typeof acceptedDispatch>>();
  mocks.backend.sendTask.mockReturnValueOnce(secondDispatch.promise);
  fireEvent.change(screen.getByLabelText("Project task"), {
    target: { value: "Second task" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Send task" }));
  await waitFor(() => expect(mocks.backend.sendTask).toHaveBeenCalledTimes(2));

  // Before dispatch returns: a late event of run A, then run B's first event.
  deliver("run-first-task", 3, [
    { type: "message.completed", itemId: "late", text: "Late A." },
  ]);
  deliver("run-second-task", 1, [liveDelta("Run B answer.")]);
  await act(async () => {
    const dispatch = acceptedDispatch();
    secondDispatch.resolve({
      ...dispatch,
      run: { ...dispatch.run, id: "run-second-task" },
    });
    await secondDispatch.promise;
  });
  deliver("run-second-task", 2, [liveDelta(" Done.")]);

  await expectAgentText("Run B answer. Done.");
  expect(agentResponses().some((text) => text.includes("Late A."))).toBe(false);
});

it("shows the database's end of a cached run and no approval saved after it ended", async () => {
  const otherSession = sessionNamed("session-other", "Other Agent");
  let reopened = false;
  mocks.backend.getSessionHistoryPage.mockImplementation(
    async (sessionId: string) =>
      sessionId === "session-first-task" && reopened
        ? {
            runs: [
              endedHistoryRun(
                historyRunWithPayloads(
                  "run-first-task",
                  "session-first-task",
                  "First task",
                  [
                    {
                      method: "item/agentMessage/delta",
                      params: { itemId: "answer", delta: "Partial." },
                    },
                    // Saved after the run was cancelled; never actionable.
                    {
                      id: 7,
                      method: "item/commandExecution/requestApproval",
                      params: { command: "pnpm lint" },
                    },
                  ],
                ),
                "cancelled",
              ),
            ],
            hasMore: false,
          }
        : { runs: [], hasMore: false },
  );
  try {
    const { deliver } = await submitFirstLiveTask([
      persistedSession(),
      otherSession,
    ]);
    // The live view caches the run as running; its end is never delivered.
    deliver("run-first-task", 1, [liveDelta("Partial.")]);
    await expectAgentText("Partial.");

    await openSessionFromPalette("Other Agent");
    await waitFor(() =>
      expect(mocks.backend.getSessionHistoryPage).toHaveBeenCalledWith(
        otherSession.id,
      ),
    );
    reopened = true;
    await openSessionFromPalette(mocks.profile.name);
    await waitFor(() =>
      expect(
        mocks.backend.getSessionHistoryPage.mock.calls.filter(
          ([sessionId]) => sessionId === "session-first-task",
        ).length,
      ).toBeGreaterThan(1),
    );
    await expectAgentText("Partial.");
    await act(async () => undefined);

    expect(
      screen.queryByRole("region", { name: /Pending approval/ }),
    ).toBeNull();
    expect(
      screen.queryByRole("button", { name: /Stop|Cancel run/ }),
    ).toBeNull();
  } finally {
    mocks.backend.getSessionHistoryPage.mockReset().mockResolvedValue({
      runs: [],
      hasMore: false,
      nextCursor: null,
    });
  }
});

it("keeps live events that arrive while a session's receipts are read", async () => {
  const otherSession = sessionNamed("session-other", "Other Agent");
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue([
    persistedSession(),
    otherSession,
  ]);
  // The runtime capacity read has not reported the run started elsewhere.
  const receipts = deferred<null>();
  mocks.backend.getEfficiencyReceipts.mockImplementation(
    (_projectId: string, sessionId: string) =>
      sessionId === otherSession.id ? receipts.promise : Promise.resolve(null),
  );
  mocks.backend.getSessionHistoryPage.mockImplementation(
    async (sessionId: string) =>
      sessionId === otherSession.id
        ? {
            runs: [
              historyRunWithDeltas(
                "run-scheduled",
                otherSession.id,
                "Nightly audit",
                ["Hello "],
              ),
            ],
            hasMore: false,
          }
        : { runs: [], hasMore: false },
  );
  try {
    render(<App />);
    await screen.findByLabelText("Project task");
    await act(async () => undefined);
    const subscriber = mocks.codexSubscribe.mock.calls[0]?.[0];
    await openSessionFromPalette("Other Agent");
    await waitFor(() =>
      expect(mocks.backend.getEfficiencyReceipts).toHaveBeenCalledWith(
        mocks.project.id,
        otherSession.id,
        "run-scheduled",
      ),
    );
    act(() => {
      subscriber({
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        runId: "run-scheduled",
        sequence: 2,
        events: [liveDelta("world")],
      });
    });
    await act(async () => {
      receipts.resolve(null);
      await receipts.promise;
    });

    await expectAgentText("Hello world");
    act(() => {
      subscriber({
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        runId: "run-scheduled",
        sequence: 3,
        events: [liveDelta("!")],
      });
    });
    await expectAgentText("Hello world!");
  } finally {
    mocks.backend.getEfficiencyReceipts.mockReset().mockResolvedValue(null);
    mocks.backend.getSessionHistoryPage.mockReset().mockResolvedValue({
      runs: [],
      hasMore: false,
      nextCursor: null,
    });
  }
});

it("does not let an older history load replace a task submitted during it", async () => {
  const otherSession = sessionNamed("session-other", "Other Agent");
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [configuredProject()],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listAgentProfiles.mockResolvedValue([mocks.profile]);
  mocks.backend.listSessions.mockResolvedValue([
    persistedSession(),
    otherSession,
  ]);
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: otherSession.id,
        projectId: mocks.project.id,
        providerId: "codex",
        state: "ready",
        activeRunId: null,
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  const history = deferred<unknown>();
  mocks.backend.getSessionHistoryPage.mockImplementation((sessionId: string) =>
    sessionId === otherSession.id
      ? history.promise
      : Promise.resolve({ runs: [], hasMore: false }),
  );
  mocks.backend.sendTask.mockResolvedValue(acceptedDispatch());

  try {
    render(<App />);
    await screen.findByLabelText("Project task");
    await openSessionFromPalette("Other Agent");
    await waitFor(() =>
      expect(mocks.backend.getSessionHistoryPage).toHaveBeenCalledWith(
        otherSession.id,
      ),
    );
    const task = screen.getByLabelText("Project task") as HTMLTextAreaElement;
    await waitFor(() => expect(task.disabled).toBe(false));
    fireEvent.change(task, { target: { value: "Continue this session" } });
    fireEvent.click(screen.getByRole("button", { name: "Send task" }));
    await waitFor(() =>
      expect(mocks.backend.sendTask).toHaveBeenCalledWith(
        otherSession.id,
        "Continue this session",
        [],
        null,
        true,
        [],
        "disabled",
      ),
    );
    await act(async () => undefined);

    // The history read started before the submission and finishes after it.
    await act(async () => {
      history.resolve({
        runs: [
          historyRun("run-old", otherSession.id, "Earlier prompt", "completed"),
        ],
        hasMore: false,
      });
      await history.promise;
    });
    await act(async () => undefined);

    expect(screen.getAllByText("Earlier prompt").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Continue this session").length).toBeGreaterThan(
      0,
    );
    expect(mocks.backend.getEfficiencyReceipts).not.toHaveBeenCalledWith(
      mocks.project.id,
      otherSession.id,
      "run-old",
    );
  } finally {
    mocks.backend.getSessionHistoryPage.mockReset().mockResolvedValue({
      runs: [],
      hasMore: false,
      nextCursor: null,
    });
  }
});

it("keeps the history position when Back is refused by an unsaved setup draft", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Open Project Setup — Agent & Skill Managers",
    }),
  );
  await screen.findByRole("heading", {
    name: "Project Setup — Agent & Skill Managers",
  });
  const back = () =>
    screen.getByRole("button", { name: "Go back" }) as HTMLButtonElement;
  await waitFor(() => expect(back().disabled).toBe(false));

  fireEvent.click(screen.getByRole("tab", { name: "Agents" }));
  fireEvent.click(screen.getAllByRole("tab", { name: /CNERD Library 0/ })[1]);
  fireEvent.click(screen.getByRole("button", { name: "New" }));
  fireEvent.click(screen.getByRole("button", { name: "Ask Codex" }));
  const brief = screen.getByRole<HTMLTextAreaElement>("textbox", {
    name: "What do you want the agent to do?",
  });
  fireEvent.change(brief, { target: { value: "Check a release manifest" } });

  fireEvent.click(back());
  await act(async () => undefined);
  await act(async () => undefined);
  // Refused: Setup and its draft stay, and Back still leads to the workspace.
  expect(
    screen.getByRole("heading", {
      name: "Project Setup — Agent & Skill Managers",
    }),
  ).toBeTruthy();
  expect(brief.value).toBe("Check a release manifest");
  expect(back().disabled).toBe(false);
});

it("does not switch sessions under Project Setup when leaving it is refused", async () => {
  const backgroundSession = sessionNamed("background-session", "Background");
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [mocks.project],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  // Startup opens the first session; the banner names the other one.
  mocks.backend.listSessions.mockResolvedValue([
    persistedSession(),
    backgroundSession,
  ]);
  mocks.backend.getRuntimeCapacity.mockResolvedValue({
    maxLiveSessions: 2,
    liveSessions: [
      {
        sessionId: backgroundSession.id,
        projectId: mocks.project.id,
        providerId: "codex",
        state: "awaiting_approval",
        activeRunId: "run-background",
        lastActivityAt: "2026-09-09T10:00:00Z",
      },
    ],
  });
  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Open Project Setup — Agent & Skill Managers",
    }),
  );
  await screen.findByRole("heading", {
    name: "Project Setup — Agent & Skill Managers",
  });
  fireEvent.click(screen.getByRole("tab", { name: "Agents" }));
  fireEvent.click(screen.getAllByRole("tab", { name: /CNERD Library 0/ })[1]);
  fireEvent.click(screen.getByRole("button", { name: "New" }));
  fireEvent.click(screen.getByRole("button", { name: "Ask Codex" }));
  fireEvent.change(
    screen.getByRole("textbox", { name: "What do you want the agent to do?" }),
    { target: { value: "Check a release manifest" } },
  );
  const historyCalls = mocks.backend.getSessionHistoryPage.mock.calls.length;
  const listCalls = mocks.backend.listSessions.mock.calls.length;

  fireEvent.click(await screen.findByText("Approval needed"));
  await act(async () => undefined);
  await act(async () => undefined);

  expect(
    screen.getByRole("heading", {
      name: "Project Setup — Agent & Skill Managers",
    }),
  ).toBeTruthy();
  expect(mocks.backend.listSessions.mock.calls.length).toBe(listCalls);
  expect(mocks.backend.getSessionHistoryPage.mock.calls.length).toBe(
    historyCalls,
  );
});

function providerConnection(
  providerId: string,
  ready: boolean,
  overrides: Record<string, unknown> = {},
) {
  return {
    id: `${providerId}-connection`,
    providerId,
    name: providerId,
    connectionKind: providerId === "codex" ? "local_cli" : "platform",
    available: ready,
    authenticated: ready,
    isDefault: true,
    setupSummary: ready ? "Ready" : "Not installed",
    statusDetail: null,
    ...overrides,
  };
}

async function settleProviderDiscovery() {
  await waitFor(() =>
    expect(mocks.backend.listProviderConnections).toHaveBeenCalled(),
  );
  await act(async () => undefined);
  await act(async () => undefined);
}

it("keeps the startup failure screen up while Retry runs and reruns provider discovery", async () => {
  mocks.backend.bootstrap.mockRejectedValueOnce(new Error("database locked"));
  render(<App />);
  await screen.findByText("Forge could not load your projects");
  await settleProviderDiscovery();
  expect(mocks.backend.listProviderConnections).toHaveBeenCalledTimes(1);

  const retry = deferred<unknown>();
  mocks.backend.bootstrap.mockReturnValueOnce(retry.promise);
  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  await waitFor(() => expect(mocks.backend.bootstrap).toHaveBeenCalledTimes(2));
  // Still blocked, with Retry disabled, until the retry succeeds.
  expect(screen.getByText("Forge could not load your projects")).toBeTruthy();
  expect(
    (screen.getByRole("button", { name: "Retry" }) as HTMLButtonElement)
      .disabled,
  ).toBe(true);
  await waitFor(() =>
    expect(mocks.backend.listProviderConnections).toHaveBeenCalledTimes(2),
  );
  expect(mocks.backend.listRuntimeProviders).toHaveBeenCalledTimes(2);

  await act(async () => {
    retry.resolve({
      projects: [],
      selectedProjectId: null,
      skillLibraryRoots: [],
    });
    await retry.promise;
  });
  await waitFor(() =>
    expect(screen.queryByText("Forge could not load your projects")).toBeNull(),
  );
});

it("shows no setup notice when another provider is ready without Codex", async () => {
  mocks.backend.listProviderConnections.mockResolvedValueOnce([
    providerConnection("codex", false),
    providerConnection("claude", true),
  ]);
  render(<App />);
  await settleProviderDiscovery();
  expect(screen.queryByText("Codex is not ready.")).toBeNull();
  expect(screen.queryByText("No AI provider is ready.")).toBeNull();
});

it("does not assume Codex when no provider is ready and Codex is not the default", async () => {
  mocks.backend.bootstrap.mockResolvedValueOnce({
    projects: [{ ...configuredProject(), defaultProviderId: "claude" }],
    selectedProjectId: mocks.project.id,
    skillLibraryRoots: [],
  });
  mocks.backend.listProviderConnections.mockResolvedValueOnce([
    providerConnection("codex", false),
    providerConnection("claude", false),
  ]);
  render(<App />);
  const notice = await screen.findByText("No AI provider is ready.");
  expect(notice.parentElement?.textContent).not.toContain("Codex");
});

it("reports a failed provider read as an error, not as a Codex setup problem", async () => {
  mocks.backend.listProviderConnections.mockRejectedValueOnce(
    new Error("provider registry unavailable"),
  );
  render(<App />);
  const alert = await screen.findByText("provider registry unavailable");
  expect(alert.closest('[role="alert"]')).not.toBeNull();
  expect(screen.queryByText("Codex is not ready.")).toBeNull();
  expect(screen.queryByText("No AI provider is ready.")).toBeNull();
});

it("clears the setup notice once Settings finds a ready provider", async () => {
  const defaultConnections =
    await mocks.backend.listProviderConnections.getMockImplementation()?.();
  mocks.backend.listProviderConnections
    .mockResolvedValueOnce([providerConnection("codex", false)])
    .mockResolvedValue([providerConnection("codex", true)]);
  try {
    render(<App />);
    await screen.findByText("Codex is not ready.");
    fireEvent.click(
      await screen.findByRole("button", { name: "Open Settings" }),
    );
    await waitFor(() =>
      expect(mocks.backend.listProviderConnections).toHaveBeenCalledTimes(2),
    );
    fireEvent.click(
      await screen.findByRole("button", {
        name: "Return to workspace from Settings",
      }),
    );
    await act(async () => undefined);
    expect(screen.queryByText("Codex is not ready.")).toBeNull();
  } finally {
    mocks.backend.listProviderConnections.mockResolvedValue(defaultConnections);
  }
});
