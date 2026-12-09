// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import type {
  AgentProfile,
  AgentSession,
  Project,
} from "../modules/core/types";
import type { ComponentProps } from "react";
import { Conversation } from "./Conversation";
import { initialRunViewState } from "../modules/core/run-state";

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: () => Promise.resolve(() => undefined),
  }),
}));

function bounds(top: number, height = 100): DOMRect {
  return {
    x: 0,
    y: top,
    top,
    right: 800,
    bottom: top + height,
    left: 0,
    width: 800,
    height,
    toJSON: () => ({}),
  };
}

const project: Project = {
  id: "p1",
  name: "Project",
  workspacePath: "/tmp/project",
  workspaceKind: "git",
  branch: "main",
  isDirty: false,
  createdAt: "now",
  updatedAt: "now",
  defaultProviderId: "codex",
};

const profile: AgentProfile = {
  id: "builder",
  projectId: "p1",
  role: "builder",
  kind: "builtin",
  state: "active",
  baseRole: "builder",
  name: "Builder",
  description: "Build changes",
  baseInstructions: "",
  additionalInstructions: "",
  instructions: "Build changes",
  sandboxMode: "read-only",
  contextFileLimit: 6,
  contextTokenBudget: 12_000,
  runSeconds: 900,
  toolCallLimit: 20,
  isDefault: true,
  revision: 1,
  createdAt: "now",
  updatedAt: "now",
};

const session: AgentSession = {
  id: "s1",
  projectId: "p1",
  providerId: "codex",
  providerSessionRef: "thread",
  agentProfileId: "builder",
  agentProfileName: "Builder",
  agentProfileRole: "builder",
  agentProfileDescription: "Build changes",
  agentProfileInstructions: "Build changes",
  availableSkills: [
    {
      name: "common-sense-ui",
      description: "Practical UI guidance",
      version: "1",
      fingerprint: "x",
      source: "test",
    },
  ],
  routingLock: null,
  sandboxMode: "read-only",
  contextFileLimit: 6,
  contextTokenBudget: 12_000,
  runSeconds: 900,
  toolCallLimit: 20,
  state: "ready",
  startedAt: "now",
  lastActivityAt: "now",
  endedAt: null,
  archivedAt: null,
};

function launchProps(
  overrides: Partial<ComponentProps<typeof Conversation>> = {},
): ComponentProps<typeof Conversation> {
  return {
    project,
    session: null,
    selectedProfile: profile,
    hasLiveSession: false,
    prompt: "",
    agentText: "",
    generatedImages: [],
    runState: "idle",
    activities: [],
    composerValue: "",
    attachments: [],
    submittedAttachments: [],
    submittedSkills: [],
    attachmentBusy: false,
    busy: false,
    contextCompacting: false,
    terminalRequest: 0,
    routingOverride: null,
    routingPreview: null,
    routingOptions: [],
    skillSuggestions: [],
    checkSkills: true,
    riskEscalationRecommended: false,
    availableProfiles: [profile],
    onComposerChange: vi.fn(),
    onCheckSkillsChange: vi.fn(),
    onRemoveSkillSuggestion: vi.fn(),
    onAddAttachmentPaths: vi.fn(),
    onBrowseAttachments: vi.fn(),
    onRemoveAttachment: vi.fn(),
    onChooseProject: vi.fn(),
    onStartSession: vi.fn(),
    onManageProfiles: vi.fn(),
    onRevealProject: vi.fn(),
    onSubmit: vi.fn(),
    onCancel: vi.fn(),
    onRoutingOverrideChange: vi.fn(),
    ...overrides,
  };
}

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

describe("Conversation prompt controls", () => {
  it("keeps pre-session Enter multiline and reviews only a non-composing shortcut", () => {
    const review = vi.fn();
    render(
      <Conversation
        {...launchProps({
          composerValue: "First line",
          onReviewFirstTask: review,
          accessCanConfirm: true,
        })}
      />,
    );

    const task = screen.getByLabelText("Task");
    expect(fireEvent.keyDown(task, { key: "Enter" })).toBe(true);
    expect(review).not.toHaveBeenCalled();
    expect(fireEvent.keyDown(task, { key: "Enter", ctrlKey: true })).toBe(
      false,
    );
    expect(review).toHaveBeenCalledOnce();
    fireEvent.keyDown(task, {
      key: "Enter",
      metaKey: true,
      isComposing: true,
    });
    expect(review).toHaveBeenCalledOnce();
  });

  it("exposes web research as a disabled-by-default per-run opt-in", () => {
    const onWebResearchEnabledChange = vi.fn();
    render(
      <Conversation
        {...launchProps({
          session,
          hasLiveSession: true,
          webResearchEnabled: false,
          onWebResearchEnabledChange,
        })}
      />,
    );

    const toggle = screen.getByRole("checkbox", { name: "Web research" });
    expect((toggle as HTMLInputElement).checked).toBe(false);
    fireEvent.click(toggle);
    expect(onWebResearchEnabledChange).toHaveBeenCalledWith(true);
  });

  it("shows limits, the locked session target, and removable skill hints", () => {
    const removeSkill = vi.fn();
    render(
      <Conversation
        project={project}
        session={session}
        selectedProfile={profile}
        hasLiveSession
        prompt=""
        agentText=""
        generatedImages={[]}
        runState="idle"
        activities={[]}
        composerValue="Fix the responsive UI"
        attachments={[]}
        submittedAttachments={[]}
        submittedSkills={[]}
        attachmentBusy={false}
        busy={false}
        contextCompacting={false}
        terminalRequest={0}
        routingOverride={null}
        routingPreview={null}
        routingOptions={[]}
        skillSuggestions={[
          {
            name: "common-sense-ui",
            description: "Practical UI guidance",
            source: "test",
            automatic: true,
          },
        ]}
        checkSkills
        riskEscalationRecommended={false}
        availableProfiles={[profile]}
        onComposerChange={vi.fn()}
        onCheckSkillsChange={vi.fn()}
        onRemoveSkillSuggestion={removeSkill}
        onAddAttachmentPaths={vi.fn()}
        onBrowseAttachments={vi.fn()}
        onRemoveAttachment={vi.fn()}
        onChooseProject={vi.fn()}
        onStartSession={vi.fn()}
        onManageProfiles={vi.fn()}
        onRevealProject={vi.fn()}
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
        onRoutingOverrideChange={vi.fn()}
      />,
    );

    expect(
      screen.getByText(
        "Requested read-only · ceiling read-only · effective read-only · 15 min · 20 tools",
      ),
    ).not.toBeNull();
    expect(
      screen
        .getByText(
          "Drop files or photos · Enter to send · Shift+Enter for a new line",
        )
        .closest(".composer-box"),
    ).not.toBeNull();
    expect(
      screen.getByRole("button", { name: "Builder · OpenAI · Auto" }),
    ).not.toBeNull();
    expect(screen.getByText("✦ @common-sense-ui")).not.toBeNull();
    fireEvent.click(
      screen.getByRole("button", {
        name: "Remove common-sense-ui skill suggestion",
      }),
    );
    expect(removeSkill).toHaveBeenCalledWith("common-sense-ui");
  });

  it("shows chronological turns, pagination, and a visible resume action", () => {
    const loadEarlier = vi.fn();
    const resume = vi.fn();
    const exportResponse = vi.fn();
    const exportConversation = vi.fn();
    const branchConversation = vi.fn();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    render(
      <Conversation
        project={project}
        session={{ ...session, endedAt: "2026-08-31T12:00:00Z" }}
        selectedProfile={profile}
        hasLiveSession={false}
        prompt="second prompt"
        agentText="second response"
        generatedImages={[]}
        runState="completed"
        activities={[]}
        historyTurns={[
          {
            runId: "run-1",
            startedAt: "2026-08-31T10:00:00Z",
            endedAt: "2026-08-31T10:05:00Z",
            providerTurnId: "turn-1",
            submittedSkills: [],
            view: {
              ...initialRunViewState,
              prompt: "first prompt",
              activities: [
                {
                  id: "first-command",
                  timestamp: "2026-08-31T10:01:00Z",
                  event: {
                    type: "command.started",
                    itemId: "first",
                    command: "first-turn-only",
                  },
                },
              ],
              agentText: "first response",
              runState: "completed",
              teamAgents: [
                {
                  id: "researcher",
                  threadId: "researcher-thread",
                  parentThreadId: "thread",
                  name: "Researcher",
                  role: "researcher",
                  status: "completed",
                  readOnly: true,
                  model: null,
                  reasoningEffort: null,
                  prompt: "Inspect the implementation",
                  startedAt: "2026-08-31T10:00:00Z",
                  endedAt: "2026-08-31T10:04:00Z",
                  lastMessage: "Review complete",
                },
                {
                  id: "builder-agent",
                  threadId: "builder-thread",
                  parentThreadId: "thread",
                  name: "Builder",
                  role: "builder",
                  status: "completed",
                  readOnly: true,
                  model: null,
                  reasoningEffort: null,
                  prompt: "Check the proposed fix",
                  startedAt: "2026-08-31T10:01:00Z",
                  endedAt: "2026-08-31T10:04:30Z",
                  lastMessage: "Fix verified",
                },
              ],
              teamHandoffs: [
                {
                  id: "handoff-1",
                  runId: "run-1",
                  fromAgentId: "researcher",
                  toAgentId: "builder-agent",
                  purpose: "finding",
                  summary: "Shared the review finding",
                  evidenceReferences: [],
                  openQuestions: [],
                  createdAt: "2026-08-31T10:03:00Z",
                },
              ],
            },
          },
          {
            runId: "run-2",
            startedAt: "2026-08-31T11:00:00Z",
            endedAt: "2026-08-31T11:05:00Z",
            providerTurnId: "turn-2",
            submittedSkills: [],
            view: {
              ...initialRunViewState,
              prompt: "second prompt",
              activities: [
                {
                  id: "second-command",
                  timestamp: "2026-08-31T11:01:00Z",
                  event: {
                    type: "command.started",
                    itemId: "second",
                    command: "second-turn-only",
                  },
                },
              ],
              agentText: JSON.stringify({
                description: "Use when operational integrity matters.",
                instructions:
                  "---\nname: operational-integrity\n---\n\n# Operational Integrity\n\nVerify the workflow end to end.",
                rationale: "Keeps validation evidence-based.",
              }),
              runState: "completed",
            },
          },
        ]}
        selectedRunId="run-2"
        hasEarlierTurns
        historyBusy={false}
        composerValue=""
        attachments={[]}
        submittedAttachments={[]}
        submittedSkills={[]}
        attachmentBusy={false}
        busy={false}
        contextCompacting={false}
        terminalRequest={0}
        routingOverride={null}
        routingPreview={null}
        routingOptions={[]}
        skillSuggestions={[]}
        checkSkills
        riskEscalationRecommended={false}
        availableProfiles={[profile]}
        onComposerChange={vi.fn()}
        onCheckSkillsChange={vi.fn()}
        onRemoveSkillSuggestion={vi.fn()}
        onAddAttachmentPaths={vi.fn()}
        onBrowseAttachments={vi.fn()}
        onRemoveAttachment={vi.fn()}
        onChooseProject={vi.fn()}
        onStartSession={vi.fn()}
        onManageProfiles={vi.fn()}
        onRevealProject={vi.fn()}
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
        onResumeSession={resume}
        onLoadEarlierTurns={loadEarlier}
        onExportResponse={exportResponse}
        onExportConversation={exportConversation}
        onBranchConversation={branchConversation}
        onRoutingOverrideChange={vi.fn()}
      />,
    );

    const prompts = Array.from(
      document.querySelectorAll(".message-user .message-body > p"),
    );
    expect(prompts.map((node) => node.textContent)).toEqual([
      "first prompt",
      "second prompt",
    ]);
    const minimap = screen.getByRole("navigation", {
      name: "Conversation minimap",
    });
    expect(minimap.parentElement?.classList).toContain(
      "conversation-stream-region",
    );
    expect(document.querySelector(".stream-scroll")?.parentElement).toBe(
      minimap.parentElement,
    );
    expect(
      within(minimap).getByRole("button", {
        name: "Jump to top of conversation",
      }),
    ).not.toBeNull();
    expect(
      within(minimap).getByRole("button", {
        name: "Jump to prompt 1: first prompt",
      }),
    ).not.toBeNull();
    expect(
      within(minimap).getByRole("button", {
        name: "Jump to prompt 2: second prompt",
      }),
    ).not.toBeNull();
    expect(
      within(minimap).getByText("Agent-to-agent collaboration"),
    ).not.toBeNull();
    expect(within(minimap).getByText("Researcher ↔ Builder")).not.toBeNull();
    expect(within(minimap).getByText("Builder session")).not.toBeNull();
    expect(
      within(minimap).queryByRole("button", { name: /activity/i }),
    ).toBeNull();
    expect(
      within(minimap).getByRole("button", {
        name: "Jump to bottom of conversation",
      }),
    ).not.toBeNull();
    const proposal = screen.getByLabelText("Structured proposal response");
    expect(proposal.textContent).toContain("name: operational-integrity");
    expect(proposal.textContent).not.toContain('"instructions"');
    expect(proposal.textContent).not.toContain("\\n");
    expect(screen.getByText("Description")).not.toBeNull();
    expect(screen.getByText("Instructions")).not.toBeNull();
    expect(screen.getByText("Rationale")).not.toBeNull();
    expect(screen.queryByText("Turn 1")).toBeNull();
    expect(screen.queryByRole("button", { name: "Select turn 1" })).toBeNull();
    fireEvent.click(
      within(minimap).getByRole("button", {
        name: "Load earlier conversation turns",
      }),
    );
    expect(loadEarlier).toHaveBeenCalled();

    const stream = document.querySelector(".stream-scroll") as HTMLDivElement;
    const scrollTo = vi.fn();
    stream.scrollTo = scrollTo;
    Object.defineProperty(stream, "scrollHeight", {
      configurable: true,
      value: 1_200,
    });
    Object.defineProperty(stream, "clientHeight", {
      configurable: true,
      value: 500,
    });
    fireEvent.click(
      within(minimap).getByRole("button", {
        name: "Jump to bottom of conversation",
      }),
    );
    expect(scrollTo).toHaveBeenLastCalledWith({
      top: 1_200,
      behavior: "smooth",
    });
    fireEvent.click(
      within(minimap).getByRole("button", {
        name: "Jump to top of conversation",
      }),
    );
    expect(scrollTo).toHaveBeenLastCalledWith({ top: 0, behavior: "smooth" });

    const turnElements = Array.from(
      document.querySelectorAll<HTMLElement>(".transcript-turn"),
    );
    const activitySection = document.querySelector(
      ".activity-section",
    ) as HTMLElement;
    stream.getBoundingClientRect = () => bounds(0, 500);
    turnElements[0].getBoundingClientRect = () => bounds(-200, 260);
    turnElements[1].getBoundingClientRect = () => bounds(400, 260);
    activitySection.getBoundingClientRect = () => bounds(800, 100);
    stream.scrollTop = 300;
    fireEvent.scroll(stream);
    expect(
      within(minimap)
        .getByRole("button", { name: "Jump to prompt 1: first prompt" })
        .getAttribute("aria-current"),
    ).toBe("location");

    turnElements[1].getBoundingClientRect = () => bounds(100, 260);
    fireEvent.scroll(stream);
    expect(
      within(minimap)
        .getByRole("button", { name: "Jump to prompt 2: second prompt" })
        .getAttribute("aria-current"),
    ).toBe("location");

    const activityDisclosure = within(turnElements[0]).getByRole("button", {
      name: /Worked for|Activity/,
    });
    expect(activityDisclosure.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(activityDisclosure);
    expect(activityDisclosure.getAttribute("aria-expanded")).toBe("true");
    expect(within(turnElements[0]).getByText("first-turn-only")).toBeTruthy();
    expect(screen.queryByText("second-turn-only")).toBeNull();
    expect(
      turnElements[0].querySelector(".message-user")?.nextElementSibling,
    ).toBe(activitySection);
    expect(
      activitySection.nextElementSibling?.classList.contains("message-agent"),
    ).toBe(true);
    fireEvent.click(
      within(turnElements[1]).getByRole("button", {
        name: /Worked for|Activity/,
      }),
    );
    expect(within(turnElements[1]).getByText("second-turn-only")).toBeTruthy();
    expect(within(turnElements[1]).queryByText("first-turn-only")).toBeNull();
    expect(document.querySelectorAll(".activity-section")).toHaveLength(2);
    expect(
      screen.getByRole("button", { name: "Terminal" }).closest(".composer"),
    ).toBeTruthy();
    const resumeButton = screen.getByRole("button", {
      name: "Resume session",
    });
    expect(resumeButton.classList.contains("session-target-badge")).toBe(true);
    fireEvent.click(resumeButton);
    expect(resume).toHaveBeenCalled();

    fireEvent.click(
      screen.getAllByRole("button", { name: "Copy your message" })[0],
    );
    expect(writeText).toHaveBeenCalledWith("first prompt");
    fireEvent.click(
      screen.getAllByRole("button", {
        name: "Export agent response as Markdown",
      })[1],
    );
    expect(exportResponse).toHaveBeenCalledWith(
      "run-2",
      expect.stringContaining("## Instructions"),
    );
    fireEvent.click(
      screen.getAllByRole("button", {
        name: "Export entire conversation as Markdown",
      })[0],
    );
    expect(exportConversation).toHaveBeenCalledTimes(1);
    fireEvent.click(
      screen.getAllByRole("button", { name: "Good response" })[1],
    );
    expect(
      JSON.parse(
        window.localStorage.getItem("cnerd:response-feedback") ?? "{}",
      ),
    ).toEqual({ "run-2": "good" });
    fireEvent.click(
      screen.getAllByRole("button", {
        name: "Branch conversation from this response",
      })[1],
    );
    expect(branchConversation).toHaveBeenCalledWith("run-2", "turn-2");
    expect(screen.getAllByText(/Completed 8\/31\/2026/)).toHaveLength(2);
  });

  it("explains the pre-session workspace and per-task limits before launch", () => {
    const onStartSession = vi.fn();
    const onManageProfiles = vi.fn();
    const onRevealProject = vi.fn();
    render(
      <Conversation
        project={{ ...project, name: "Testing", workspaceKind: "folder" }}
        session={null}
        selectedProfile={{
          ...profile,
          name: "Project Builder",
          description:
            "Elite U.S. trademark-law research specialist. Reviews clearance and disputes. It supports—but does not impersonate or replace—licensed counsel.",
          sandboxMode: "workspace-write",
          contextFileLimit: 8,
          runSeconds: 1_800,
          toolCallLimit: 50,
        }}
        hasLiveSession={false}
        prompt=""
        agentText=""
        generatedImages={[]}
        runState="idle"
        activities={[]}
        composerValue=""
        attachments={[]}
        submittedAttachments={[]}
        submittedSkills={[]}
        attachmentBusy={false}
        busy={false}
        contextCompacting={false}
        terminalRequest={0}
        routingOverride={null}
        routingPreview={null}
        routingOptions={[]}
        skillSuggestions={[]}
        checkSkills
        riskEscalationRecommended={false}
        availableProfiles={[profile]}
        onComposerChange={vi.fn()}
        onCheckSkillsChange={vi.fn()}
        onRemoveSkillSuggestion={vi.fn()}
        onAddAttachmentPaths={vi.fn()}
        onBrowseAttachments={vi.fn()}
        onRemoveAttachment={vi.fn()}
        onChooseProject={vi.fn()}
        onStartSession={onStartSession}
        accessSummary="Project Builder · Can edit this project · Sensitive actions require review"
        accessCanConfirm
        onManageProfiles={onManageProfiles}
        onRevealProject={onRevealProject}
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
        onRoutingOverrideChange={vi.fn()}
      />,
    );

    expect(screen.getByText("What would you like to work on?")).not.toBeNull();
    expect(
      screen.getByText("Elite U.S. trademark-law research specialist."),
    ).not.toBeNull();
    expect(
      screen.getByText(
        "It supports—but does not impersonate or replace—licensed counsel.",
      ),
    ).not.toBeNull();
    expect(screen.getByText("Testing")).not.toBeNull();
    expect(
      screen.getByText(
        "Local folder · Project Builder · Can edit this project · Sensitive actions require review",
      ),
    ).not.toBeNull();
    expect(
      screen.getByText(/Initial focus: up to 8 suggested files/),
    ).not.toBeNull();
    expect(screen.getByText("Stops a task after 30 minutes")).not.toBeNull();
    expect(
      screen.getByText("Stops a task after 50 tool actions"),
    ).not.toBeNull();
    expect(
      screen
        .getByRole("button", { name: "Open Terminal" })
        .getAttribute("aria-pressed"),
    ).toBe("false");

    fireEvent.click(screen.getByRole("button", { name: "Review profile" }));
    fireEvent.click(screen.getByRole("button", { name: "Reveal folder" }));
    fireEvent.click(
      screen.getByRole("button", { name: "Start empty session" }),
    );
    expect(onManageProfiles).toHaveBeenCalledOnce();
    expect(onRevealProject).toHaveBeenCalledOnce();
    expect(onStartSession).toHaveBeenCalledOnce();
  });

  it("shows a truthful loading state while the project agent is verified", () => {
    render(
      <Conversation
        {...launchProps({
          selectedProfile: null,
          agentCatalogStatus: "loading",
        })}
      />,
    );

    expect(
      screen.getByRole("heading", { name: "Loading project agent" }),
    ).toBeTruthy();
    const loading = screen.getByRole("button", { name: "Loading agent…" });
    expect(loading.hasAttribute("disabled")).toBe(true);
    expect(
      screen.getByText("Git workspace · Agent access is being verified"),
    ).toBeTruthy();
  });

  it("offers retry and agent review after a catalog failure", () => {
    const retry = vi.fn();
    const review = vi.fn();
    render(
      <Conversation
        {...launchProps({
          selectedProfile: null,
          agentCatalogStatus: "error",
          profileCatalogError:
            "CNERD could not load this project's agents. Database busy.",
          onRetryAgentCatalog: retry,
          onManageProfiles: review,
        })}
      />,
    );

    expect(screen.getByRole("alert").textContent).toContain("Database busy");
    fireEvent.click(screen.getByRole("button", { name: "Retry agents" }));
    fireEvent.click(screen.getByRole("button", { name: "Review agents" }));
    expect(retry).toHaveBeenCalledOnce();
    expect(review).toHaveBeenCalledOnce();
    expect(
      screen.queryByRole("button", { name: "Start agent session" }),
    ).toBeNull();
  });

  it("explains when a loaded catalog has no active agents", () => {
    render(
      <Conversation
        {...launchProps({
          selectedProfile: null,
          agentCatalogStatus: "ready",
          availableProfiles: [],
        })}
      />,
    );

    expect(
      screen.getByRole("heading", { name: "Agent setup needs attention" }),
    ).toBeTruthy();
    expect(
      screen.getByText(
        "This project has no active agent. Link or activate an agent before starting a session.",
      ),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Retry agents" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Review agents" })).toBeTruthy();
  });
});
