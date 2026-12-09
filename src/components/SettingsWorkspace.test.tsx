// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import type { ComponentProps } from "react";
import type {
  Project,
  ProviderConnection,
  RuntimeProvider,
} from "../modules/core/types";
import { DEFAULT_APPEARANCE_PREFERENCES } from "../modules/preferences/appearance";
import { SettingsWorkspace } from "./SettingsWorkspace";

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

const providers: RuntimeProvider[] = [
  {
    id: "codex",
    name: "Codex",
    description: "Supported Codex App Server adapter.",
    availability: "available",
    runtimeKind: "local_process",
    setupSummary: "Uses the installed Codex CLI.",
    capabilities: [
      { capability: "streaming", level: "full", reason: null },
      { capability: "approvals", level: "full", reason: null },
    ],
    recommended: true,
    unavailableReason: null,
  },
  {
    id: "local-model",
    name: "Local model",
    description: "Fixture available local adapter.",
    availability: "available",
    runtimeKind: "configurable_endpoint",
    setupSummary: "Uses a configured local endpoint.",
    capabilities: [{ capability: "streaming", level: "full", reason: null }],
    recommended: false,
    unavailableReason: null,
  },
  {
    id: "anthropic",
    name: "Anthropic",
    description: "Planned remote API adapter.",
    availability: "planned",
    runtimeKind: "remote_api",
    setupSummary: "Credentials are not collected in this build.",
    capabilities: [],
    recommended: false,
    unavailableReason: "The Anthropic adapter has not been implemented.",
  },
];

const availableAnthropicProviders = providers.map((provider) =>
  provider.id === "anthropic"
    ? {
        ...provider,
        availability: "available",
        unavailableReason: null,
        description: "Claude CLI and Anthropic Platform adapter.",
        setupSummary:
          "Uses Claude CLI login or a Platform key stored in Keychain.",
      }
    : provider,
);

const claudeConnections: ProviderConnection[] = [
  {
    id: "claude-cli",
    providerId: "anthropic",
    name: "Claude CLI",
    connectionKind: "local_cli",
    available: true,
    authenticated: false,
    isDefault: true,
    setupSummary: "Uses the installed Claude CLI.",
    statusDetail: "Installed; sign in with /login.",
  },
  {
    id: "anthropic-platform",
    providerId: "anthropic",
    name: "Anthropic Platform",
    connectionKind: "platform",
    available: true,
    authenticated: false,
    isDefault: false,
    setupSummary: "Uses a key stored in macOS Keychain.",
    statusDetail: "No key stored.",
  },
];

const compatibleProvider: RuntimeProvider = {
  id: "openai-compatible",
  name: "OpenAI-compatible endpoint",
  description: "A local or LAN OpenAI-compatible model server.",
  availability: "available",
  runtimeKind: "configurable_endpoint",
  setupSummary: "Uses a tested /v1 endpoint.",
  capabilities: [{ capability: "streaming", level: "full", reason: null }],
  recommended: false,
  unavailableReason: null,
};

const compatibleConnection: ProviderConnection = {
  id: "openai-compatible-endpoint",
  providerId: "openai-compatible",
  name: "ASUS GX10 · SparkInfer",
  connectionKind: "openai_compatible_http",
  baseUrl: "http://192.168.4.50:8000/v1",
  available: true,
  authenticated: true,
  lastTestSucceeded: true,
  isDefault: true,
  setupSummary: "Uses the configured endpoint.",
  statusDetail: "Health and model discovery passed.",
};

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

function renderSettings(
  overrides: Partial<ComponentProps<typeof SettingsWorkspace>> = {},
) {
  const onSetProjectDefault = vi.fn().mockResolvedValue(undefined);
  const onMaxLiveSessionsChange = vi.fn();
  const result = render(
    <SettingsWorkspace
      project={project}
      providers={providers}
      busy={false}
      error={null}
      runtimeChangeLocked={false}
      runtimeChangeLockedReason={null}
      appearancePreferences={DEFAULT_APPEARANCE_PREFERENCES}
      runtimeCapacity={{ maxLiveSessions: 2, liveSessions: [] }}
      capacityBusy={false}
      capacityError={null}
      detachedProjects={[]}
      detachedLoading={false}
      detachedActionId={null}
      detachedError={null}
      detachedNotice={null}
      onClose={vi.fn()}
      onSetProjectDefault={onSetProjectDefault}
      onAppearancePreferencesChange={vi.fn()}
      onMaxLiveSessionsChange={onMaxLiveSessionsChange}
      onManageLiveSessions={vi.fn()}
      onReattachDetachedProject={vi.fn()}
      onExportDetachedProject={vi.fn()}
      onDeleteDetachedProject={vi.fn()}
      onImportProjectArchive={vi.fn()}
      {...overrides}
    />,
  );
  return { ...result, onSetProjectDefault, onMaxLiveSessionsChange };
}

describe("SettingsWorkspace", () => {
  it("shows complete Help and About details with safe external links", () => {
    renderSettings({ initialView: "help-about" });

    expect(
      screen.getByRole("heading", { name: "About CNerd Forge" }),
    ).toBeTruthy();
    expect(
      screen.getByText("Developed by CNERD — Michael Kintner"),
    ).toBeTruthy();
    expect(screen.getByText(`v${__APP_VERSION__}`)).toBeTruthy();

    const destinations = [
      ["cnerd.us", "https://cnerd.us"],
      ["cnerd.ai", "https://cnerd.ai"],
      ["michaelkintner.com", "https://michaelkintner.com"],
      ["Facebook", "https://www.facebook.com/michael.kintner"],
      ["LinkedIn", "https://www.linkedin.com/in/michaelkintner/"],
      ["X", "https://x.com/mkintner"],
      ["CNerd Forge Source Code", "https://github.com/CNERDAI/cnerd-forge"],
    ] as const;
    for (const [name, href] of destinations) {
      const link = screen.getByRole("link", { name });
      // No href: the webview's own context menu must have nothing to follow.
      expect(link.hasAttribute("href")).toBe(false);
      expect(link.getAttribute("title")).toBe(href);
      expect(link.tabIndex).toBe(0);
    }

    expect(
      screen
        .getByRole("button", { name: /Help & About/ })
        .getAttribute("aria-current"),
    ).toBe("page");
  });

  it("delegates Help and About links to the native browser bridge", async () => {
    const onOpenExternalUrl = vi.fn().mockResolvedValue(undefined);
    renderSettings({ initialView: "help-about", onOpenExternalUrl });

    fireEvent.click(screen.getByRole("link", { name: "Facebook" }));
    await waitFor(() =>
      expect(onOpenExternalUrl).toHaveBeenCalledWith(
        "https://www.facebook.com/michael.kintner",
      ),
    );
    fireEvent.keyDown(screen.getByRole("link", { name: "LinkedIn" }), {
      key: "Enter",
    });
    await waitFor(() =>
      expect(onOpenExternalUrl).toHaveBeenLastCalledWith(
        "https://www.linkedin.com/in/michaelkintner/",
      ),
    );
    fireEvent(
      screen.getByRole("link", { name: "X" }),
      new MouseEvent("auxclick", { bubbles: true, button: 1 }),
    );
    await waitFor(() =>
      expect(onOpenExternalUrl).toHaveBeenLastCalledWith(
        "https://x.com/mkintner",
      ),
    );
    expect(onOpenExternalUrl).toHaveBeenCalledTimes(3);
  });

  it("explains why managed environments are unavailable for non-Git projects", () => {
    renderSettings({
      initialView: "environments",
      project: { ...project, workspaceKind: "folder" },
    });

    expect(
      screen.getByText("Managed environments require a Git project"),
    ).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Create Worktree" }),
    ).toBeNull();
  });

  it("shows portable Project Memory status and requires typed removal confirmation", async () => {
    const onPublishProjectDiscussions = vi.fn().mockResolvedValue(undefined);
    const onRemoveProjectMemory = vi.fn().mockResolvedValue(true);
    renderSettings({
      initialView: "project-memory",
      projectMemoryStatus: {
        projectId: project.id,
        enabled: true,
        relativePath: "CNERD Analysis",
        state: "ready",
        lastSyncedAt: "2026-09-03T14:00:00Z",
        error: null,
        eligibleBackfillCount: 2,
      },
      onPublishProjectDiscussions,
      onRemoveProjectMemory,
    });

    expect(
      screen.getByRole("heading", { name: "Project Memory" }),
    ).toBeTruthy();
    expect(screen.getByText("CNERD Analysis/")).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: "Publish existing Discussions (2)" }),
    );
    expect(onPublishProjectDiscussions).toHaveBeenCalledOnce();

    fireEvent.click(
      screen.getByRole("button", { name: "Remove portable record…" }),
    );
    const remove = screen.getByRole("button", {
      name: "Move verified record to Trash",
    }) as HTMLButtonElement;
    expect(remove.disabled).toBe(true);
    fireEvent.change(screen.getByRole("textbox"), {
      target: { value: "REMOVE PORTABLE MEMORY" },
    });
    expect(remove.disabled).toBe(false);
    fireEvent.click(remove);
    await waitFor(() =>
      expect(onRemoveProjectMemory).toHaveBeenCalledWith(
        "REMOVE PORTABLE MEMORY",
      ),
    );
  });

  it("keeps provider setup usable with a persistent accessible resize handle", async () => {
    window.localStorage.setItem("cnerd:provider-setup-split", "58");
    renderSettings();

    const separator = screen.getByRole("separator", {
      name: "Resize provider setup and capability matrix",
    });
    expect(separator.getAttribute("aria-valuenow")).toBe("58");

    fireEvent.keyDown(separator, { key: "ArrowDown" });
    expect(separator.getAttribute("aria-valuenow")).toBe("60");
    await waitFor(() =>
      expect(window.localStorage.getItem("cnerd:provider-setup-split")).toBe(
        "60",
      ),
    );

    fireEvent.doubleClick(separator);
    expect(separator.getAttribute("aria-valuenow")).toBe("50");

    Object.defineProperty(separator.parentElement, "clientHeight", {
      configurable: true,
      value: 400,
    });
    Object.assign(separator, {
      setPointerCapture: vi.fn(),
      hasPointerCapture: vi.fn(() => true),
      releasePointerCapture: vi.fn(),
    });
    const pointerEvent = window.PointerEvent;
    Object.defineProperty(window, "PointerEvent", {
      configurable: true,
      value: MouseEvent,
    });
    try {
      fireEvent.pointerDown(separator, {
        button: 0,
        clientY: 200,
        pointerId: 1,
      });
      fireEvent.pointerMove(separator, { clientY: 240, pointerId: 1 });
      expect(separator.getAttribute("aria-valuenow")).toBe("60");
      fireEvent.pointerUp(separator, { pointerId: 1 });
    } finally {
      Object.defineProperty(window, "PointerEvent", {
        configurable: true,
        value: pointerEvent,
      });
    }
  });

  it("separates global provider availability from project assignment", () => {
    renderSettings();

    expect(
      screen.getByRole("heading", { name: "Global Settings" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("heading", { name: "Project Settings · CNERD" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("heading", { name: "Runtime Providers" }),
    ).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /Anthropic/ }));
    expect(screen.getByText("Not available in this build")).toBeTruthy();
    expect(
      screen.getByText(
        "This roadmap entry is informational until its adapter and setup flow are implemented.",
      ),
    ).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /Runtime Assignment/ }));
    expect(
      screen.getByRole("heading", { name: "Runtime Assignment" }),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Anthropic/ })).toBeNull();
    expect(screen.getByRole("button", { name: /Codex/ })).toBeTruthy();
  });

  it("keeps retained project history visible and manageable", () => {
    const detachedProject = {
      project: {
        ...project,
        id: "detached-project",
        name: "Detached Fixture",
        workspacePath: "/tmp/detached-fixture",
      },
      detachedAt: "2026-08-28T10:00:00Z",
      sessionCount: 4,
      runCount: 9,
      decisionCount: 2,
      activeScheduleCount: 0,
      estimatedStorageBytes: 2048,
    };
    const onReattachDetachedProject = vi.fn();
    const onDeleteDetachedProject = vi.fn();
    renderSettings({
      detachedProjects: [detachedProject],
      onReattachDetachedProject,
      onDeleteDetachedProject,
    });

    fireEvent.click(screen.getByRole("button", { name: /Detached Projects/ }));
    expect(screen.getByText("Detached Fixture")).toBeTruthy();
    expect(screen.getByText(/About 2.0 KB retained in SQLite/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Reattach…" }));
    expect(onReattachDetachedProject).toHaveBeenCalledWith(detachedProject);
    fireEvent.click(screen.getByRole("button", { name: "Delete Data…" }));
    expect(onDeleteDetachedProject).toHaveBeenCalledWith(detachedProject);
  });

  it("assigns an available provider as the project default", () => {
    const { onSetProjectDefault } = renderSettings();
    fireEvent.click(screen.getByRole("button", { name: /Runtime Assignment/ }));
    fireEvent.click(screen.getByRole("button", { name: /Local model/ }));
    fireEvent.click(
      screen.getByRole("button", { name: "Use for new sessions" }),
    );

    expect(onSetProjectDefault).toHaveBeenCalledWith("local-model");
  });

  it("keeps assignment visible but locks mutation during a run", () => {
    renderSettings({
      runtimeChangeLocked: true,
      runtimeChangeLockedReason:
        "Finish the current task before changing this project's runtime.",
    });
    fireEvent.click(screen.getByRole("button", { name: /Runtime Assignment/ }));
    fireEvent.click(screen.getByRole("button", { name: /Local model/ }));

    const assign = screen.getByRole("button", { name: "Run in progress" });
    expect((assign as HTMLButtonElement).disabled).toBe(true);
    expect(
      screen.getByText(
        "Finish the current task before changing this project's runtime.",
      ),
    ).toBeTruthy();
  });

  it("keeps Global Settings available without a project", () => {
    renderSettings({ project: null });

    expect(
      screen.getByRole("heading", {
        name: "Project Settings · No project selected",
      }),
    ).toBeTruthy();
    const assignment = screen.getByRole("button", {
      name: /Runtime Assignment/,
    });
    expect((assignment as HTMLButtonElement).disabled).toBe(true);
    expect(
      screen.getByRole("heading", { name: "Runtime Providers" }),
    ).toBeTruthy();
  });

  it("offers focused repository display preferences under Appearance", () => {
    const onAppearancePreferencesChange = vi.fn();
    renderSettings({ onAppearancePreferencesChange });

    fireEvent.click(screen.getByRole("button", { name: /Appearance/ }));
    expect(screen.getByRole("heading", { name: "Appearance" })).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: /Compact/ }));
    expect(onAppearancePreferencesChange).toHaveBeenCalledWith({
      ...DEFAULT_APPEARANCE_PREFERENCES,
      repositoryStatusDensity: "compact",
    });

    fireEvent.click(
      screen.getByRole("checkbox", {
        name: /Show repository status in the project sidebar/,
      }),
    );
    expect(onAppearancePreferencesChange).toHaveBeenCalledWith({
      ...DEFAULT_APPEARANCE_PREFERENCES,
      showSidebarRepositoryStatus: false,
    });
  });

  it("shows live-project usage and requests an exact limit", () => {
    const { onMaxLiveSessionsChange } = renderSettings({
      runtimeCapacity: {
        maxLiveSessions: 2,
        liveSessions: [
          {
            sessionId: "session-1",
            projectId: project.id,
            providerId: "codex",
            state: "working",
            activeRunId: "run-1",
            lastActivityAt: "2026-08-28T10:00:00Z",
          },
        ],
      },
    });

    fireEvent.click(screen.getByRole("button", { name: /Live Sessions/ }));
    expect(
      screen.getByText(
        "1 of 2 live now. New installations default to 2; the maximum is 5.",
      ),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "4" }));
    expect(onMaxLiveSessionsChange).toHaveBeenCalledWith(4);
  });

  it("stores an Anthropic Platform key through the credential boundary", async () => {
    const onSaveAnthropicPlatformKey = vi.fn().mockResolvedValue(true);
    renderSettings({
      providers: availableAnthropicProviders,
      providerConnections: claudeConnections,
      onSaveAnthropicPlatformKey,
    });

    fireEvent.click(screen.getByRole("button", { name: /Anthropic/ }));
    fireEvent.change(screen.getByLabelText("Anthropic Platform API key"), {
      target: { value: "sk-ant-test-only" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save to Keychain" }));

    await waitFor(() =>
      expect(onSaveAnthropicPlatformKey).toHaveBeenCalledWith(
        "sk-ant-test-only",
      ),
    );
    expect(
      (screen.getByLabelText("Anthropic Platform API key") as HTMLInputElement)
        .value,
    ).toBe("");
  });

  it("tests both Claude connection modes from the provider screen", async () => {
    const onTestProviderConnection = vi.fn().mockResolvedValue(undefined);
    const onStartClaudeCliLogin = vi.fn().mockResolvedValue(undefined);
    renderSettings({
      providers: availableAnthropicProviders,
      providerConnections: claudeConnections,
      onTestProviderConnection,
      onStartClaudeCliLogin,
    });

    fireEvent.click(screen.getByRole("button", { name: /Anthropic/ }));
    fireEvent.click(
      screen.getByRole("button", { name: "Sign in to Claude CLI" }),
    );
    await waitFor(() => expect(onStartClaudeCliLogin).toHaveBeenCalledOnce());

    fireEvent.click(screen.getByRole("button", { name: "Test Claude CLI" }));
    await waitFor(() =>
      expect(onTestProviderConnection).toHaveBeenCalledWith("claude-cli"),
    );

    const platformTest = screen.getByRole("button", {
      name: "Test Anthropic Platform",
    });
    expect((platformTest as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Anthropic Platform API key"), {
      target: { value: "sk-ant-entered-key" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Test Anthropic Platform" }),
    );
    await waitFor(() =>
      expect(onTestProviderConnection).toHaveBeenCalledWith(
        "anthropic-platform",
        "sk-ant-entered-key",
      ),
    );
    expect(
      (screen.getByLabelText("Anthropic Platform API key") as HTMLInputElement)
        .value,
    ).toBe("sk-ant-entered-key");
  });

  it("tests and saves a LAN OpenAI-compatible endpoint without credentials", async () => {
    const onTestProviderConnection = vi.fn().mockResolvedValue(undefined);
    const onSaveOpenAICompatibleConnection = vi.fn().mockResolvedValue(true);
    renderSettings({
      providers: [...providers, compatibleProvider],
      providerConnections: [compatibleConnection],
      onTestProviderConnection,
      onSaveOpenAICompatibleConnection,
    });

    fireEvent.click(
      screen.getByRole("button", { name: /OpenAI-compatible endpoint/ }),
    );
    const name = screen.getByLabelText("Connection name");
    const baseUrl = screen.getByLabelText("Base URL");
    await waitFor(() =>
      expect((baseUrl as HTMLInputElement).value).toBe(
        "http://192.168.4.50:8000/v1",
      ),
    );

    fireEvent.click(screen.getByRole("button", { name: "Test connection" }));
    await waitFor(() =>
      expect(onTestProviderConnection).toHaveBeenCalledWith(
        "openai-compatible-endpoint",
        undefined,
        "http://192.168.4.50:8000/v1",
      ),
    );

    fireEvent.change(name, { target: { value: "GX10 DeepSeek" } });
    fireEvent.click(screen.getByRole("button", { name: "Save and verify" }));
    await waitFor(() =>
      expect(onSaveOpenAICompatibleConnection).toHaveBeenCalledWith(
        "openai-compatible-endpoint",
        "GX10 DeepSeek",
        "http://192.168.4.50:8000/v1",
      ),
    );
  });

  it("adds a second named compatible connection without replacing the first", async () => {
    const onSaveOpenAICompatibleConnection = vi.fn().mockResolvedValue(true);
    renderSettings({
      providers: [...providers, compatibleProvider],
      providerConnections: [compatibleConnection],
      onSaveOpenAICompatibleConnection,
    });
    fireEvent.click(
      screen.getByRole("button", { name: /OpenAI-compatible endpoint/ }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Add connection" }));
    fireEvent.change(screen.getByLabelText("Connection name"), {
      target: { value: "GX10 Quinn" },
    });
    fireEvent.change(screen.getByLabelText("Base URL"), {
      target: { value: "http://192.168.4.50:9000/v1" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save and verify" }));
    await waitFor(() =>
      expect(onSaveOpenAICompatibleConnection).toHaveBeenCalledWith(
        null,
        "GX10 Quinn",
        "http://192.168.4.50:9000/v1",
      ),
    );
  });

  it("explains the native ceiling and names sessions blocking a reduction", () => {
    const onSetMachineCeiling = vi.fn().mockResolvedValue(undefined);
    renderSettings({
      initialView: "machine-permissions",
      machinePermissionState: {
        ceiling: "workspace_write",
        blockingSessionIds: ["session-writer"],
      },
      onSetMachineCeiling,
    });

    expect(
      screen.getByRole("heading", { name: "Machine Permissions" }),
    ).toBeTruthy();
    expect(screen.getByText("session-writer")).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: /Read-only/ }));
    expect(onSetMachineCeiling).toHaveBeenCalledWith("read_only");
  });

  it("shows CLI identity and environment lifecycle actions without editing PATH", () => {
    const onArchiveEnvironment = vi.fn().mockResolvedValue(undefined);
    const managed = {
      id: "environment-managed",
      projectId: project.id,
      name: "Feature",
      kind: "managed_worktree" as const,
      workspacePath: "/tmp/cnerd-worktrees/feature",
      baseCommit: "abc1234",
      branch: "cnerd/feature-abcd1234",
      state: "ready" as const,
      createdAt: "now",
      updatedAt: "now",
      archivedAt: null,
      removedAt: null,
      lastError: null,
    };
    renderSettings({
      initialView: "command-line",
      cliInstallStatus: {
        bundledVersion: "0.1.70",
        installedPath: "/tmp/bin/cnerd",
        installedVersion: "0.1.70",
        state: "installed",
        pathOnPath: false,
        pathGuidance: 'export PATH="/tmp/bin:$PATH"',
      },
      environments: [managed],
      onArchiveEnvironment,
    });
    expect(screen.getByRole("heading", { name: "Command Line" })).toBeTruthy();
    expect(
      screen.getByText(/never edits your shell profile or PATH/),
    ).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /Environments/ }));
    expect(screen.getByText(/cnerd\/feature-abcd1234/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Archive…" }));
    expect(onArchiveEnvironment).toHaveBeenCalledWith(managed);
  });
});

it("keeps recovery and setup visible in Manager while advanced settings stay hidden", () => {
  renderSettings({ workspaceMode: "manager", initialView: "environments" });
  expect(screen.queryByRole("button", { name: /^Environments/ })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Command Line/ })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Live Sessions/ })).toBeNull();
  expect(
    screen.getByRole("button", { name: /^Detached Projects/ }),
  ).toBeTruthy();
  expect(
    screen.getByRole("button", { name: /^Machine Permissions/ }),
  ).toBeTruthy();
  expect(
    screen.getByRole("heading", { name: "Runtime Providers" }),
  ).toBeTruthy();
});
