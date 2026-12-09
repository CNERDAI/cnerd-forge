// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type {
  AgentSession,
  DiscussionSummary,
  LiveRuntimeSummary,
  Project,
  RepositoryStatus,
} from "../modules/core/types";
import { shortDateTime } from "../modules/core/format";
import { Sidebar } from "./Sidebar";

const project: Project = {
  id: "project-1",
  name: "Fixture project",
  workspacePath: "/tmp/fixture-project",
  workspaceKind: "git",
  branch: "main",
  isDirty: false,
  createdAt: "2026-08-25T00:00:00Z",
  updatedAt: "2026-08-25T00:00:00Z",
  defaultProviderId: "codex",
};

function discussion(
  id: string,
  state: string = "completed",
): DiscussionSummary {
  return {
    id,
    projectId: project.id,
    title:
      id === "discussion-1" ? "Initial X-ray review" : "Follow-up X-ray review",
    objective: "Review the available images",
    parentRunId: id === "discussion-1" ? null : "discussion-1",
    state,
    currentPhase: state === "running" ? "independent" : "completed",
    createdAt:
      id === "discussion-1" ? "2026-09-03T12:00:00Z" : "2026-09-03T14:00:00Z",
    updatedAt: "2026-09-03T14:05:00Z",
    completedAt: state === "completed" ? "2026-09-03T14:05:00Z" : null,
    resultAvailable: state === "completed",
    continuationBrief: state === "completed" ? "Compare future images." : null,
    portableState: state === "completed" ? "ready" : "pending",
    portableRelativePath: `CNERD Analysis/discussions/${id}`,
    portableError: null,
    participants: [0, 1].map((position) => ({
      id: `${id}-participant-${position}`,
      position,
      agentName: position === 0 ? "VetRay Analyst" : "Second Opinion",
      providerId: position === 0 ? "codex" : "anthropic",
      modelId: position === 0 ? "gpt-5" : "claude-sonnet",
      state: state === "completed" ? "completed" : "running",
      sessionId: `${id}-session-${position}`,
      analysisAvailable: state === "completed",
    })),
  };
}

function renderDiscussionSidebar(
  discussions: DiscussionSummary[],
  discussionCatalogStatus: "loading" | "ready" | "error" = "ready",
  discussionCatalogError: string | null = null,
  liveRuntimes: LiveRuntimeSummary[] = [],
) {
  const discussionSessions = discussions.flatMap((item) =>
    item.participants.map((participant, index) => ({
      ...session,
      id: participant.sessionId!,
      agentProfileName: participant.agentName,
      workflowRunId: item.id,
      workflowParticipantId: participant.id,
      startedAt: `2026-09-03T1${index}:00:00Z`,
    })),
  );
  const onReviewDiscussion = vi.fn();
  const onViewDiscussionDetails = vi.fn();
  const onRenameDiscussion = vi.fn().mockResolvedValue(undefined);
  const onRetryDiscussionSave = vi.fn();
  const onRetryDiscussions = vi.fn();
  render(
    <Sidebar
      projects={[project]}
      selectedProjectId={project.id}
      sessions={discussionSessions}
      discussions={discussions}
      discussionCatalogStatus={discussionCatalogStatus}
      discussionCatalogError={discussionCatalogError}
      selectedSessionId={null}
      liveSessionId={null}
      liveRuntimes={liveRuntimes}
      maxLiveSessions={4}
      sessionWorking={false}
      interactionDisabled={false}
      sessionActionId={null}
      repositoryStatus={null}
      showSidebarRepositoryStatus={false}
      onAddProject={vi.fn()}
      onSelectProject={vi.fn()}
      onRevealProject={vi.fn()}
      onOpenProjectTerminal={vi.fn()}
      onOpenProjectRepository={vi.fn()}
      onRemoveProject={vi.fn()}
      onSelectSession={vi.fn()}
      onReviewDiscussion={onReviewDiscussion}
      onViewDiscussionDetails={onViewDiscussionDetails}
      onOpenDiscussionParticipant={vi.fn()}
      onRenameDiscussion={onRenameDiscussion}
      onRetryDiscussionSave={onRetryDiscussionSave}
      onRetryDiscussions={onRetryDiscussions}
      onResumeSession={vi.fn()}
      onSetSessionArchived={vi.fn()}
      onDeleteSession={vi.fn()}
    />,
  );
  return {
    onReviewDiscussion,
    onViewDiscussionDetails,
    onRenameDiscussion,
    onRetryDiscussionSave,
    onRetryDiscussions,
  };
}

const session: AgentSession = {
  id: "session-1",
  projectId: project.id,
  providerId: "codex",
  providerSessionRef: "provider-session-1",
  agentProfileId: "builder",
  agentProfileName: "Builder",
  agentProfileRole: "builder",
  agentProfileDescription: "Build a focused change.",
  agentProfileInstructions: "Keep the change bounded.",
  availableSkills: [],
  sandboxMode: "workspace-write",
  contextFileLimit: 8,
  contextTokenBudget: 24_000,
  runSeconds: 1_800,
  toolCallLimit: 50,
  state: "ready",
  startedAt: "2026-08-25T00:00:00Z",
  lastActivityAt: "2026-08-25T00:10:00Z",
  endedAt: "2026-08-25T00:10:00Z",
  archivedAt: null,
};

function renderSidebar(
  liveSessionId: string | null = null,
  repositoryStatus: RepositoryStatus | null = null,
  liveRuntimes: LiveRuntimeSummary[] = [],
  displayedSession: AgentSession | AgentSession[] = session,
  displayedProjects: Project[] = [project],
) {
  const displayedSessions = Array.isArray(displayedSession)
    ? displayedSession
    : [displayedSession];
  const onResumeSession = vi.fn();
  const onMoveSession = vi.fn();
  const onEndSession = vi.fn();
  const onCancelSessionRun = vi.fn();
  const onOpenProjectRepository = vi.fn();
  const onSelectProject = vi.fn();
  const onSelectSession = vi.fn();
  const sidebar = (
    selectedProjectId: string | null,
    selectedSessionId: string | null = displayedSessions[0]?.id ?? null,
  ) => (
    <Sidebar
      projects={displayedProjects}
      selectedProjectId={selectedProjectId}
      sessions={displayedSessions}
      selectedSessionId={selectedSessionId}
      liveSessionId={liveSessionId}
      liveRuntimes={liveRuntimes}
      maxLiveSessions={2}
      sessionWorking={false}
      interactionDisabled={false}
      sessionActionId={null}
      repositoryStatus={repositoryStatus}
      showSidebarRepositoryStatus={true}
      onAddProject={vi.fn()}
      onSelectProject={onSelectProject}
      onRevealProject={vi.fn()}
      onOpenProjectTerminal={vi.fn()}
      onOpenProjectRepository={onOpenProjectRepository}
      onRemoveProject={vi.fn()}
      onSelectSession={onSelectSession}
      onResumeSession={onResumeSession}
      onMoveSession={onMoveSession}
      onEndSession={onEndSession}
      onCancelSessionRun={onCancelSessionRun}
      onSetSessionArchived={vi.fn()}
      onDeleteSession={vi.fn()}
    />
  );
  const view = render(sidebar(project.id));
  return {
    ...view,
    onSelectProject,
    onSelectSession,
    rerenderSelection: (projectId: string | null, sessionId: string | null) =>
      view.rerender(sidebar(projectId, sessionId)),
    rerenderSelectedProject: (projectId: string | null) =>
      view.rerender(sidebar(projectId)),
    onResumeSession,
    onMoveSession,
    onEndSession,
    onCancelSessionRun,
    onOpenProjectRepository,
  };
}

afterEach(() => {
  cleanup();
  window.localStorage.clear();
  vi.unstubAllGlobals();
});

describe("Sidebar", () => {
  it("shows explicit loading and retryable error states for Discussion summaries", async () => {
    renderDiscussionSidebar([], "loading");
    expect(screen.getByRole("status").textContent).toContain(
      "Loading discussions",
    );
    cleanup();

    const { onRetryDiscussions } = renderDiscussionSidebar(
      [],
      "error",
      "History database unavailable.",
    );
    expect(screen.getByRole("alert").textContent).toContain(
      "History database unavailable",
    );
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(onRetryDiscussions).toHaveBeenCalledOnce();
  });

  it("summarizes Discussions, then reveals two participants and a distinct result row", async () => {
    const user = userEvent.setup();
    renderDiscussionSidebar([
      discussion("discussion-2"),
      discussion("discussion-1"),
    ]);

    expect(screen.getByText("2 discussions · 4 sessions")).toBeTruthy();
    expect(
      screen.queryByRole("separator", {
        name: "Resize projects and sessions",
      }),
    ).toBeNull();
    expect(screen.queryByText("Collaborative result")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Expand all" }));
    expect(screen.getAllByText("Collaborative result")).toHaveLength(2);
    expect(screen.getAllByText("VetRay Analyst")).toHaveLength(2);
    expect(screen.getAllByText("Second Opinion")).toHaveLength(2);
    expect(screen.getAllByText("Ready")).toHaveLength(2);

    await user.click(screen.getByRole("button", { name: "Collapse all" }));
    expect(screen.queryByText("Collaborative result")).toBeNull();
  });

  it("keeps active Discussions expanded and routes Review and Details separately", async () => {
    const user = userEvent.setup();
    const ready = discussion("discussion-1");
    const running = discussion("discussion-2", "running");
    const callbacks = renderDiscussionSidebar([running, ready]);

    expect(screen.getByText("Running")).toBeTruthy();
    expect(screen.getByText("Collaborative result")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Review" }));
    expect(callbacks.onReviewDiscussion).toHaveBeenCalledWith(ready);
    await user.click(screen.getByRole("button", { name: "Details" }));
    expect(callbacks.onViewDiscussionDetails).toHaveBeenCalledWith(running);
  });

  it("shows live activity and approval indicators for sessions inside Discussions", () => {
    const running = discussion("discussion-2", "running");
    renderDiscussionSidebar([running], "ready", null, [
      {
        sessionId: running.participants[0].sessionId!,
        projectId: project.id,
        providerId: "codex",
        state: "working",
        activeRunId: "run-1",
        lastActivityAt: "2026-09-03T14:05:00Z",
      },
      {
        sessionId: running.participants[1].sessionId!,
        projectId: project.id,
        providerId: "anthropic",
        state: "awaiting_approval",
        activeRunId: "run-2",
        lastActivityAt: "2026-09-03T14:06:00Z",
      },
    ]);

    expect(screen.getByLabelText("Session working")).toBeTruthy();
    expect(screen.getByLabelText("Session awaiting approval")).toBeTruthy();
  });

  it("preserves the stable portable path when a Discussion title is edited", async () => {
    const user = userEvent.setup();
    const item = discussion("discussion-1");
    const { onRenameDiscussion } = renderDiscussionSidebar([item]);
    expect(
      screen.queryByRole("button", { name: "Rename Initial X-ray review" }),
    ).toBeNull();
    await user.dblClick(screen.getByText(item.title));
    const input = screen.getByRole("textbox", { name: "Discussion name" });
    await user.clear(input);
    await user.type(input, "Updated clinical review{Enter}");
    expect(onRenameDiscussion).toHaveBeenCalledWith(
      expect.objectContaining({
        id: item.id,
        portableRelativePath: item.portableRelativePath,
      }),
      "Updated clinical review",
    );
  });

  it("uses delayed app tooltips for complete discussion and participant labels", async () => {
    const user = userEvent.setup();
    const item = discussion("discussion-1");
    renderDiscussionSidebar([item]);

    const title = screen.getByText(item.title);
    expect(title.closest("div")?.hasAttribute("title")).toBe(false);
    expect(title.closest("header")?.dataset.tooltip).toBe(item.title);
    expect(
      title.closest("header")?.classList.contains("sidebar-delayed-tooltip"),
    ).toBe(true);
    await user.click(
      screen.getByRole("button", { name: `Expand ${item.title}` }),
    );
    expect(screen.getByText("VetRay Analyst").hasAttribute("title")).toBe(
      false,
    );
    expect(screen.getByText("OpenAI / gpt-5").hasAttribute("title")).toBe(
      false,
    );
    const participant = screen.getByRole("button", {
      name: /VetRay Analyst OpenAI \/ gpt-5/,
    });
    expect(participant.dataset.tooltip).toBe("VetRay Analyst · OpenAI / gpt-5");
    expect(participant.classList.contains("sidebar-delayed-tooltip")).toBe(
      true,
    );
  });

  it("uses a delayed app tooltip for project paths", () => {
    const { container } = renderSidebar();
    const projectRow = container.querySelector(".project-row");

    expect(projectRow?.getAttribute("data-tooltip")).toContain(
      project.workspacePath,
    );
    expect(projectRow?.getAttribute("data-tooltip")).toContain(project.branch);
    expect(projectRow?.hasAttribute("title")).toBe(false);
    expect(projectRow?.classList.contains("sidebar-delayed-tooltip")).toBe(
      true,
    );
  });

  it("keeps Review available when portable saving fails and offers a non-model retry", async () => {
    const user = userEvent.setup();
    const failed = {
      ...discussion("discussion-1"),
      portableState: "sync-error",
      portableError: "The portable folder is read-only.",
    };
    const { onReviewDiscussion, onRetryDiscussionSave } =
      renderDiscussionSidebar([failed]);

    expect(screen.getByText("Save failed")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Review" }));
    expect(onReviewDiscussion).toHaveBeenCalledWith(failed);
    await user.click(screen.getByRole("button", { name: "Retry save" }));
    expect(onRetryDiscussionSave).toHaveBeenCalledWith(failed);
  });

  it("offers discussion actions from the right-click menu", () => {
    const item = discussion("discussion-1");
    const callbacks = renderDiscussionSidebar([item]);
    fireEvent.contextMenu(screen.getByText(item.title), {
      clientX: 120,
      clientY: 180,
    });

    expect(
      screen.getByRole("menu", { name: `Actions for ${item.title}` }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("menuitem", { name: "View details" }));
    expect(callbacks.onViewDiscussionDetails).toHaveBeenCalledWith(item);
  });

  it("labels restored Discussions without implying that provider sessions resumed", () => {
    renderDiscussionSidebar([
      {
        ...discussion("discussion-1"),
        state: "recovered",
        participants: discussion("discussion-1").participants.map(
          (participant) => ({ ...participant, sessionId: null }),
        ),
      },
    ]);
    expect(screen.getByText("Recovered")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Review" })).toBeTruthy();
  });

  it("shows a restored session's date and time without exposing its internal agent role", () => {
    const restoredCustomSession = {
      ...session,
      agentProfileName: "Dell GB10 Sales Architect",
      agentProfileRole: "custom:8be50aec-8e85-4a9d-a832-c38587a05db9",
      startedAt: "2026-08-26T20:44:35.396379+00:00",
      lastActivityAt: "2026-08-26T20:44:35.396379+00:00",
    };

    renderSidebar(null, null, [], restoredCustomSession);

    expect(
      screen.getByRole("button", {
        name: /Dell GB10 Sales Architect session/,
      }),
    ).toBeTruthy();
    expect(
      screen.getByText(shortDateTime(restoredCustomSession.startedAt)),
    ).toBeTruthy();
    expect(screen.queryByText(/custom:8be50aec/)).toBeNull();
  });

  it("always orders sessions by latest activity", () => {
    const older = {
      ...session,
      id: "older-session",
      agentProfileName: "Older",
      lastActivityAt: "2026-08-25T10:00:00Z",
    };
    const newer = {
      ...session,
      id: "newer-session",
      agentProfileName: "Newer",
      lastActivityAt: "2026-08-27T10:00:00Z",
    };
    const { container } = renderSidebar(null, null, [], [older, newer]);
    const titles = Array.from(
      container.querySelectorAll(".session-row .nav-row-title"),
    ).map((element) => element.textContent);
    expect(titles).toEqual(["Newer session", "Older session"]);
  });

  it("offers discoverable repository shortcuts from the project menu", () => {
    const { onOpenProjectRepository } = renderSidebar();
    fireEvent.contextMenu(
      screen.getByRole("button", { name: /^Fixture project/ }),
      { clientX: 120, clientY: 140 },
    );

    expect(
      screen.getByRole("menuitem", { name: "View repository changes" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("menuitem", { name: "Commit changes…" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("menuitem", { name: "Pull from remote…" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("menuitem", { name: "Push commits…" }));
    expect(onOpenProjectRepository).toHaveBeenCalledWith(project.id, "push");
  });

  it("offers guarded project removal from the project menu", () => {
    const onRemoveProject = vi.fn();
    render(
      <Sidebar
        projects={[project]}
        selectedProjectId={project.id}
        sessions={[session]}
        selectedSessionId={session.id}
        liveSessionId={null}
        liveRuntimes={[]}
        maxLiveSessions={2}
        sessionWorking={false}
        interactionDisabled={false}
        sessionActionId={null}
        repositoryStatus={null}
        showSidebarRepositoryStatus={true}
        onAddProject={vi.fn()}
        onSelectProject={vi.fn()}
        onRevealProject={vi.fn()}
        onOpenProjectTerminal={vi.fn()}
        onOpenProjectRepository={vi.fn()}
        onRemoveProject={onRemoveProject}
        onSelectSession={vi.fn()}
        onResumeSession={vi.fn()}
        onSetSessionArchived={vi.fn()}
        onDeleteSession={vi.fn()}
      />,
    );
    fireEvent.contextMenu(
      screen.getByRole("button", { name: /^Fixture project/ }),
    );
    fireEvent.click(screen.getByRole("menuitem", { name: "Remove project…" }));
    expect(onRemoveProject).toHaveBeenCalledWith(project);
  });

  it("maps repository capabilities to the matching project shortcuts", () => {
    renderSidebar(null, {
      projectId: project.id,
      workspaceKind: "git",
      branch: "main",
      detached: false,
      dirty: true,
      changedFileCount: 1,
      stagedFileCount: 0,
      untrackedFileCount: 0,
      conflictedFileCount: 0,
      additions: 2,
      deletions: 1,
      upstream: "origin/main",
      remoteName: "origin",
      ahead: 2,
      behind: 0,
      canCommit: true,
      canPull: false,
      canPush: true,
      changes: [],
      truncated: false,
    });
    fireEvent.contextMenu(
      screen.getByRole("button", { name: /^Fixture project/ }),
    );

    expect(
      screen
        .getByRole("menuitem", { name: "Commit changes…" })
        .hasAttribute("disabled"),
    ).toBe(false);
    expect(
      screen
        .getByRole("menuitem", { name: "Pull from remote…" })
        .hasAttribute("disabled"),
    ).toBe(true);
    expect(
      screen
        .getByRole("menuitem", { name: "Push commits…" })
        .hasAttribute("disabled"),
    ).toBe(false);
  });

  it("opens session actions from right-click without a permanent overflow button", () => {
    const { onResumeSession } = renderSidebar();

    expect(screen.queryByLabelText("Session actions for Builder")).toBeNull();
    fireEvent.contextMenu(
      screen.getByRole("button", { name: /Builder session/ }),
      { clientX: 120, clientY: 180 },
    );

    expect(
      screen.getByRole("menu", { name: "Actions for Builder session" }),
    ).not.toBeNull();
    const resume = screen.getByRole("menuitem", { name: "Resume session" });
    expect(resume).not.toBeNull();
    expect(screen.getByRole("menuitem", { name: "Archive" })).not.toBeNull();
    expect(
      screen.getByRole("menuitem", { name: "Delete permanently" }),
    ).not.toBeNull();

    fireEvent.click(resume);
    expect(onResumeSession).toHaveBeenCalledWith(session);
  });

  it("keeps opened project sessions visible and highlights only the selected item", async () => {
    const user = userEvent.setup();
    const destination = {
      ...project,
      id: "destination",
      name: "Destination project",
    };
    const destinationSession = {
      ...session,
      id: "destination-session",
      projectId: destination.id,
      agentProfileName: "Destination Agent",
    };
    const {
      container,
      onSelectProject,
      onSelectSession,
      rerenderSelection,
      unmount,
    } = renderSidebar(
      null,
      null,
      [],
      [session, destinationSession],
      [project, destination],
    );

    const projectsToggle = screen.getByRole("button", { name: /Projects/ });
    expect(projectsToggle.getAttribute("aria-expanded")).toBe("true");
    expect(container.querySelector(".project-tree-toggle")).toBeNull();
    expect(screen.queryByText(/^Sessions$/)).toBeNull();
    expect(
      screen.getByRole("button", { name: /Builder session/ }),
    ).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: /^Fixture project/ })
        .classList.contains("is-active"),
    ).toBe(false);
    expect(
      screen
        .getByRole("button", { name: /Builder session/ })
        .classList.contains("is-active"),
    ).toBe(true);
    expect(
      screen.queryByRole("button", { name: /Destination Agent session/ }),
    ).toBeNull();
    expect(container.querySelector(".project-row .nav-row-meta")).toBeNull();

    await user.click(
      screen.getByRole("button", { name: /^Destination project/ }),
    );
    expect(onSelectProject).toHaveBeenCalledWith(destination.id);
    rerenderSelection(destination.id, null);
    expect(
      screen.getByRole("button", { name: /Builder session/ }),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: /Destination Agent session/ }),
    ).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: /^Destination project/ })
        .classList.contains("is-active"),
    ).toBe(true);
    expect(container.querySelectorAll(".nav-row.is-active")).toHaveLength(1);

    await user.click(
      screen.getByRole("button", { name: /Destination Agent session/ }),
    );
    expect(onSelectSession).toHaveBeenCalledWith(destinationSession);
    rerenderSelection(destination.id, destinationSession.id);
    expect(
      screen
        .getByRole("button", { name: /^Destination project/ })
        .classList.contains("is-active"),
    ).toBe(false);
    expect(
      screen
        .getByRole("button", { name: /Destination Agent session/ })
        .classList.contains("is-active"),
    ).toBe(true);
    expect(container.querySelectorAll(".nav-row.is-active")).toHaveLength(1);

    unmount();
    renderSidebar(
      null,
      null,
      [],
      [session, destinationSession],
      [project, destination],
    );
    expect(
      screen.getByRole("button", { name: /Builder session/ }),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: /Destination Agent session/ }),
    ).toBeTruthy();
  });

  it("reveals only overflowing project names on hover or keyboard focus", () => {
    vi.stubGlobal("ResizeObserver", undefined);
    const longProject = {
      ...project,
      name: "A very long project name that needs to reveal its ending",
    };
    const { container } = renderSidebar(null, null, [], session, [longProject]);
    const row = screen.getByRole("button", {
      name: new RegExp(longProject.name),
    });
    const viewport = container.querySelector<HTMLElement>(
      ".project-name-viewport",
    )!;
    const track = container.querySelector<HTMLElement>(".project-name-track")!;

    Object.defineProperty(viewport, "clientWidth", {
      configurable: true,
      value: 100,
    });
    Object.defineProperty(track, "scrollWidth", {
      configurable: true,
      value: 240,
    });
    fireEvent(window, new Event("resize"));

    expect(viewport.dataset.overflowing).toBe("true");
    expect(track.style.getPropertyValue("--project-name-overflow")).toBe(
      "140px",
    );
    fireEvent.mouseEnter(row);
    expect(viewport.classList.contains("is-revealing")).toBe(true);
    fireEvent.mouseLeave(row);
    expect(viewport.classList.contains("is-revealing")).toBe(false);
    fireEvent.focus(row);
    expect(viewport.classList.contains("is-revealing")).toBe(true);
    fireEvent.blur(row);
    expect(viewport.classList.contains("is-revealing")).toBe(false);

    Object.defineProperty(track, "scrollWidth", {
      configurable: true,
      value: 90,
    });
    fireEvent(window, new Event("resize"));
    expect(viewport.dataset.overflowing).toBe("false");
    fireEvent.mouseEnter(row);
    expect(viewport.classList.contains("is-revealing")).toBe(false);
  });

  it("does not offer resume for the session that is already live", () => {
    renderSidebar(session.id);

    fireEvent.contextMenu(
      screen.getByRole("button", { name: /Builder session/ }),
    );

    expect(
      screen.queryByRole("menuitem", { name: "Resume session" }),
    ).toBeNull();
    expect(screen.queryByRole("menuitem", { name: "Archive" })).toBeNull();
    expect(
      screen.getByRole("menuitem", { name: "End session" }),
    ).not.toBeNull();
    expect(
      screen.getByRole("menuitem", { name: "Delete permanently" }),
    ).not.toBeNull();
  });

  it("requires cancellation before a working session can end or delete", () => {
    const runtime: LiveRuntimeSummary = {
      sessionId: session.id,
      projectId: project.id,
      providerId: "anthropic",
      state: "working",
      activeRunId: "run-1",
      lastActivityAt: "2026-08-31T12:00:00Z",
    };
    const { onCancelSessionRun } = renderSidebar(session.id, null, [runtime], {
      ...session,
      providerId: "anthropic",
    });
    fireEvent.contextMenu(
      screen.getByRole("button", { name: /Builder session/ }),
    );

    const cancel = screen.getByRole("menuitem", {
      name: "Cancel current run",
    });
    expect(cancel.hasAttribute("disabled")).toBe(false);
    expect(
      screen
        .getByRole("menuitem", { name: "End session" })
        .hasAttribute("disabled"),
    ).toBe(true);
    expect(
      screen
        .getByRole("menuitem", { name: "Delete permanently" })
        .hasAttribute("disabled"),
    ).toBe(true);
    fireEvent.click(cancel);
    expect(onCancelSessionRun).toHaveBeenCalledWith(
      expect.objectContaining({ id: session.id }),
    );
  });

  it("uses the compact project sort control and persists the selection", async () => {
    const user = userEvent.setup();
    const alphaProject = {
      ...project,
      id: "alpha-project",
      name: "Alpha project",
      updatedAt: "2026-08-20T00:00:00Z",
    };
    const zetaProject = {
      ...project,
      id: "zeta-project",
      name: "Zeta project",
      updatedAt: "2026-08-30T00:00:00Z",
    };
    const { container } = renderSidebar(null, null, [], session, [
      alphaProject,
      zetaProject,
      project,
    ]);
    const sort = screen.getByRole("combobox", {
      name: "Sort projects",
    }) as HTMLSelectElement;
    expect(sort.value).toBe("recent");
    expect(
      container.querySelector(".project-row .nav-row-title")?.textContent,
    ).toBe("Zeta project");
    await user.selectOptions(sort, "name");
    expect(sort.value).toBe("name");
    expect(
      container.querySelector(".project-row .nav-row-title")?.textContent,
    ).toBe("Alpha project");
    expect(window.localStorage.getItem("cnerd:sidebar-project-sort")).toBe(
      "name",
    );
  });

  it("shows global live usage and a non-color project state", () => {
    renderSidebar(null, null, [
      {
        sessionId: session.id,
        projectId: project.id,
        providerId: "codex",
        state: "awaiting_approval",
        activeRunId: "run-1",
        lastActivityAt: "2026-08-28T10:00:00Z",
      },
    ]);

    expect(screen.getByText("1/2 live")).toBeTruthy();
    expect(
      screen.getByLabelText("Live session: Awaiting approval"),
    ).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: /Fixture project/ })
        .getAttribute("data-tooltip"),
    ).toContain("Awaiting approval");
    expect(screen.getByLabelText("Session awaiting approval")).toBeTruthy();
  });
});

describe("session project dragging", () => {
  function pointer(
    type: string,
    target: Element | Window,
    x: number,
    y: number,
  ) {
    fireEvent(
      target,
      new MouseEvent(type, {
        bubbles: true,
        button: 0,
        clientX: x,
        clientY: y,
      }),
    );
  }
  it("highlights the target and moves a saved session only on release", () => {
    const destination = { ...project, id: "destination", name: "Agent Center" };
    const { container, onMoveSession } = renderSidebar(
      null,
      null,
      [],
      session,
      [project, destination],
    );
    const row = container.querySelector(".session-row")!;
    const target = container.querySelector(
      '[data-session-drop-project="destination"]',
    )!;
    Object.defineProperty(document, "elementFromPoint", {
      configurable: true,
      value: () => target,
    });
    pointer("pointerdown", row, 20, 20);
    pointer("pointermove", window, 40, 60);
    expect(target.classList.contains("is-session-drop-target")).toBe(true);
    expect(screen.getByRole("status").textContent).toBe("Move to Agent Center");
    expect(onMoveSession).not.toHaveBeenCalled();
    pointer("pointerup", window, 40, 60);
    expect(onMoveSession).toHaveBeenCalledWith(session, "destination");
    expect(target.classList.contains("is-session-drop-target")).toBe(false);
  });
  it("cancels on Escape and does not drag a live session", () => {
    const destination = { ...project, id: "destination", name: "Agent Center" };
    const view = renderSidebar(null, null, [], session, [project, destination]);
    const target = view.container.querySelector(
      '[data-session-drop-project="destination"]',
    )!;
    Object.defineProperty(document, "elementFromPoint", {
      configurable: true,
      value: () => target,
    });
    pointer(
      "pointerdown",
      view.container.querySelector(".session-row")!,
      20,
      20,
    );
    pointer("pointermove", window, 40, 60);
    fireEvent.keyDown(window, { key: "Escape" });
    pointer("pointerup", window, 40, 60);
    expect(view.onMoveSession).not.toHaveBeenCalled();
    view.unmount();
    const live = renderSidebar(session.id, null, [], session, [
      project,
      destination,
    ]);
    pointer(
      "pointerdown",
      live.container.querySelector(".session-row")!,
      20,
      20,
    );
    pointer("pointermove", window, 40, 60);
    pointer("pointerup", window, 40, 60);
    expect(live.onMoveSession).not.toHaveBeenCalled();
  });
});
