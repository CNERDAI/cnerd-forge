// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { SchedulerDialog } from "./SchedulerDialog";
import { WorkflowDialog } from "./WorkflowDialog";
import type {
  CollaborationRun,
  DeliveryWorkflow,
  Environment,
} from "../modules/core/types";

afterEach(cleanup);

function environment(
  id: string,
  kind: Environment["kind"],
  state: Environment["state"],
): Environment {
  return {
    id,
    projectId: "project-1",
    name: kind === "primary" ? "Primary checkout" : `Worktree ${id}`,
    kind,
    workspacePath: `/workspace/${id}`,
    baseCommit: null,
    branch: kind === "primary" ? "main" : `cnerd/${id}`,
    state,
    createdAt: "2026-09-02T12:00:00Z",
    updatedAt: "2026-09-02T12:00:00Z",
    archivedAt: state === "archived" ? "2026-09-02T12:00:00Z" : null,
    removedAt: null,
    lastError: null,
  };
}

describe("workflow workspaces", () => {
  it("renders Workflow as a main screen with workspace navigation", () => {
    const onClose = vi.fn();
    render(
      <WorkflowDialog
        projectName="CNERD"
        workflows={[]}
        busy={false}
        runtimeBusy={false}
        error={null}
        onClose={onClose}
        onCreate={vi.fn().mockResolvedValue(false)}
        onStart={vi.fn().mockResolvedValue(undefined)}
        onApprove={vi.fn().mockResolvedValue(false)}
        onRetry={vi.fn().mockResolvedValue(undefined)}
        onCancel={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(screen.getByRole("main").classList.contains("workflow-dialog")).toBe(
      true,
    );
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Back to workspace" }));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("offers an explicit way to cancel an unsaved workflow draft", () => {
    const onClose = vi.fn();
    const onCreate = vi.fn().mockResolvedValue(false);
    render(
      <WorkflowDialog
        projectName="CNERD"
        workflows={[]}
        busy={false}
        runtimeBusy={false}
        error={null}
        onClose={onClose}
        onCreate={onCreate}
        onStart={vi.fn().mockResolvedValue(undefined)}
        onApprove={vi.fn().mockResolvedValue(false)}
        onRetry={vi.fn().mockResolvedValue(undefined)}
        onCancel={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    fireEvent.change(screen.getByRole("textbox", { name: "Objective" }), {
      target: { value: "Draft a workflow that should be discarded" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onClose).toHaveBeenCalledOnce();
    expect(onCreate).not.toHaveBeenCalled();
  });

  it("defaults a workflow to the ready primary environment and disables archived choices", async () => {
    const onCreate = vi.fn().mockResolvedValue(true);
    render(
      <WorkflowDialog
        projectName="CNERD"
        workflows={[]}
        environments={[
          environment("archived", "managed_worktree", "archived"),
          environment("primary", "primary", "ready"),
        ]}
        busy={false}
        runtimeBusy={false}
        error={null}
        onClose={vi.fn()}
        onCreate={onCreate}
        onStart={vi.fn().mockResolvedValue(undefined)}
        onApprove={vi.fn().mockResolvedValue(false)}
        onRetry={vi.fn().mockResolvedValue(undefined)}
        onCancel={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    const selector = screen.getByLabelText("Environment") as HTMLSelectElement;
    expect(selector.value).toBe("primary");
    expect(
      screen.getByRole("option", {
        name: "Worktree archived · archived",
      }),
    ).toHaveProperty("disabled", true);
    fireEvent.change(screen.getByRole("textbox", { name: "Objective" }), {
      target: { value: "Test the selected environment" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Create workflow" }));
    await waitFor(() =>
      expect(onCreate).toHaveBeenCalledWith(
        "Test the selected environment",
        1,
        "primary",
      ),
    );
  });

  it("blocks a ready Builder stage while the machine ceiling is read-only", () => {
    const workflow: DeliveryWorkflow = {
      id: "writer-workflow",
      projectId: "project-1",
      name: "Writer workflow",
      objective: "Apply a bounded change",
      state: "active",
      retryLimit: 1,
      createdAt: "2026-09-02T12:00:00Z",
      updatedAt: "2026-09-02T12:00:00Z",
      completedAt: null,
      steps: [
        {
          id: "builder-step",
          workflowId: "writer-workflow",
          position: 1,
          role: "builder",
          name: "Builder",
          instructions: "Apply the reviewed implementation.",
          state: "ready",
          sessionId: null,
          runId: null,
          retryCount: 0,
          autoContinue: false,
          handoffNote: null,
          startedAt: null,
          completedAt: null,
          attempts: [],
        },
      ],
    };
    render(
      <WorkflowDialog
        projectName="CNERD"
        workflows={[workflow]}
        machineReadOnly
        busy={false}
        runtimeBusy={false}
        error={null}
        onClose={vi.fn()}
        onCreate={vi.fn().mockResolvedValue(false)}
        onStart={vi.fn().mockResolvedValue(undefined)}
        onApprove={vi.fn().mockResolvedValue(false)}
        onRetry={vi.fn().mockResolvedValue(undefined)}
        onCancel={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(
      (
        screen.getByRole("button", {
          name: "Start Builder",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    expect(
      screen.getByText(
        "This stage needs workspace-write access. Raise the machine ceiling before starting it.",
      ),
    ).toBeTruthy();
  });

  it("makes the current delivery stage primary and exposes per-handoff automation", async () => {
    const onAutoContinueChange = vi.fn().mockResolvedValue(undefined);
    const onOpenCollaborate = vi.fn();
    const onCancel = vi.fn().mockResolvedValue(undefined);
    const onDelete = vi.fn().mockResolvedValue(undefined);
    const workflow: DeliveryWorkflow = {
      id: "workflow-1",
      projectId: "project-1",
      name: "Delivery workflow",
      objective: "Ship the reviewed feature",
      state: "active",
      retryLimit: 1,
      createdAt: "2026-08-29T20:00:00Z",
      updatedAt: "2026-08-29T20:10:00Z",
      completedAt: null,
      steps: ["Architect", "Builder", "Reviewer", "Tester"].map(
        (name, position) => ({
          id: `step-${position}`,
          workflowId: "workflow-1",
          position,
          role: name.toLowerCase(),
          name,
          instructions: `${name} instructions`,
          state:
            position < 2 ? "completed" : position === 2 ? "ready" : "blocked",
          sessionId: position < 2 ? `session-${position}` : null,
          runId: position < 2 ? `run-${position}` : null,
          retryCount: 0,
          autoContinue: false,
          handoffNote: position < 2 ? `${name} handoff` : null,
          startedAt: position < 2 ? "2026-08-29T20:00:00Z" : null,
          completedAt: position < 2 ? "2026-08-29T20:05:00Z" : null,
          attempts: [],
        }),
      ),
    };

    render(
      <WorkflowDialog
        projectName="CNERD"
        workflows={[workflow]}
        busy={false}
        runtimeBusy={false}
        error={null}
        onClose={vi.fn()}
        onCreate={vi.fn().mockResolvedValue(false)}
        onStart={vi.fn().mockResolvedValue(undefined)}
        onApprove={vi.fn().mockResolvedValue(false)}
        onAutoContinueChange={onAutoContinueChange}
        onRetry={vi.fn().mockResolvedValue(undefined)}
        onCancel={onCancel}
        onDelete={onDelete}
        onOpenCollaborate={onOpenCollaborate}
      />,
    );

    expect(screen.getByRole("button", { name: "Start Reviewer" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Start Workflow" })).toBeNull();
    fireEvent.click(
      screen.getByRole("checkbox", {
        name: "Auto-continue from Reviewer to Tester",
      }),
    );
    expect(onAutoContinueChange).toHaveBeenCalledWith(workflow.steps[2], true);
    fireEvent.click(
      screen.getByRole("button", { name: "Start New Agent Run" }),
    );
    expect(onOpenCollaborate).toHaveBeenCalledOnce();

    fireEvent.click(screen.getByRole("button", { name: "Cancel workflow…" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel workflow" }));
    expect(onCancel).toHaveBeenCalledWith(workflow);

    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "Delete workflow…" }),
      ).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: "Delete workflow…" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete permanently" }));
    expect(onDelete).toHaveBeenCalledWith(workflow);
  });

  it("renders collaboration-only history as an ordered discussion with final synthesis", async () => {
    const onExportCollaboration = vi.fn().mockResolvedValue(undefined);
    const onOpenInMeReader = vi
      .fn()
      .mockResolvedValue({ status: "opened", reason: null });
    const target = {
      providerId: "codex",
      connectionId: "codex-cli",
      modelPolicy: "auto",
      modelId: null,
      reasoningEffort: null,
    };
    const participants = ["Codex Analyst", "Claude Analyst"].map(
      (agentName, position) => ({
        id: `p${position + 1}`,
        workflowRunId: "collaboration-1",
        position,
        agentProfileId: "analyst",
        agentName,
        agentRole: "analyst",
        agentRevision: 1,
        executionTarget:
          position === 0
            ? target
            : {
                ...target,
                providerId: "anthropic",
                connectionId: "claude-cli",
              },
        effectiveSandboxMode: "read-only",
        state: "ready",
        sessionId: null,
        activeRunId: null,
        completedRounds: 1,
        errorSummary: null,
        startedAt: "2026-09-01T12:00:00Z",
        completedAt: "2026-09-01T12:03:00Z",
      }),
    );
    const collaboration = {
      id: "collaboration-1",
      projectId: "project-1",
      templateSlug: "model-collaboration",
      templateRevision: 1,
      objective: "Compare both findings",
      state: "completed",
      currentPhase: "completed",
      reviewRounds: 1,
      approvalPolicy: "manual",
      finalizerParticipantId: "p1",
      writerParticipantId: null,
      contextSnapshotJson: "{}",
      inputSnapshotJson: "[]",
      errorSummary: null,
      createdAt: "2026-09-01T12:00:00Z",
      updatedAt: "2026-09-01T12:03:00Z",
      completedAt: "2026-09-01T12:03:00Z",
      portableState: "ready",
      portableRelativePath:
        "CNERD Analysis/discussions/example/collaborative-result.md",
      portableContentSha256: "hash",
      portableSyncedAt: "2026-09-01T12:03:00Z",
      portableError: null,
      participants,
      artifacts: [
        {
          id: "initial",
          workflowRunId: "collaboration-1",
          participantId: "p1",
          artifactKind: "initial",
          round: 0,
          content: "Independent source answer",
          contentSha256: "initial-hash",
          sourceRunId: "task-initial",
          createdAt: "2026-09-01T12:00:30Z",
        },
        {
          id: "final",
          workflowRunId: "collaboration-1",
          participantId: "p1",
          artifactKind: "final-synthesis",
          round: 2,
          content: "The final team answer",
          contentSha256: "hash",
          sourceRunId: "task-final",
          createdAt: "2026-09-01T12:03:00Z",
        },
      ],
      timeline: [
        {
          id: "initial-event",
          workflowRunId: "collaboration-1",
          sequence: 1,
          eventType: "artifact-saved",
          phase: "independent",
          round: 0,
          participantId: "p1",
          sourceParticipantId: null,
          targetParticipantId: null,
          artifactId: "initial",
          sourceRunId: "task-initial",
          summary: "Independent analysis saved.",
          createdAt: "2026-09-01T12:00:30Z",
        },
        {
          id: "handoff",
          workflowRunId: "collaboration-1",
          sequence: 2,
          eventType: "handoff-delivered",
          phase: "peer-review",
          round: 1,
          participantId: "p2",
          sourceParticipantId: "p1",
          targetParticipantId: "p2",
          artifactId: "initial",
          sourceRunId: "task-initial",
          summary:
            "Codex independent analysis delivered to Claude for peer round 1.",
          createdAt: "2026-09-01T12:01:00Z",
        },
        {
          id: "final-event",
          workflowRunId: "collaboration-1",
          sequence: 3,
          eventType: "artifact-saved",
          phase: "synthesis",
          round: 2,
          participantId: "p1",
          sourceParticipantId: null,
          targetParticipantId: null,
          artifactId: "final",
          sourceRunId: "task-final",
          summary: "Final synthesis saved.",
          createdAt: "2026-09-01T12:03:00Z",
        },
        {
          id: "completed-event",
          workflowRunId: "collaboration-1",
          sequence: 4,
          eventType: "run-completed",
          phase: "completed",
          round: 2,
          participantId: "p1",
          sourceParticipantId: null,
          targetParticipantId: null,
          artifactId: "final",
          sourceRunId: "task-final",
          summary: "Collaboration completed with a final team answer.",
          createdAt: "2026-09-01T12:03:00Z",
        },
      ],
    } as CollaborationRun;

    render(
      <WorkflowDialog
        projectName="CNERD"
        workflows={[]}
        collaborationRuns={[collaboration]}
        readOnly
        busy={false}
        runtimeBusy={false}
        error={null}
        onClose={vi.fn()}
        onCreate={vi.fn().mockResolvedValue(false)}
        onStart={vi.fn().mockResolvedValue(undefined)}
        onApprove={vi.fn().mockResolvedValue(false)}
        onRetry={vi.fn().mockResolvedValue(undefined)}
        onCancel={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(undefined)}
        onExportCollaboration={onExportCollaboration}
        onOpenInMeReader={onOpenInMeReader}
      />,
    );

    expect(screen.getByText("Model collaboration")).toBeTruthy();
    expect(
      screen
        .getByRole("tab", { name: "Analysis" })
        .getAttribute("aria-selected"),
    ).toBe("true");
    expect(screen.getByText("AI-generated content")).toBeTruthy();
    expect(screen.getByText("The final team answer")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open in meReader" }));
    await waitFor(() =>
      expect(onOpenInMeReader).toHaveBeenCalledWith(collaboration, false),
    );
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "Open in meReader" }),
      ).not.toHaveProperty("disabled", true),
    );

    fireEvent.click(screen.getByRole("tab", { name: "Details" }));
    expect(screen.getByText("Independent")).toBeTruthy();
    expect(screen.getByText("Peer round 1")).toBeTruthy();
    expect(screen.getByText("Final synthesis")).toBeTruthy();
    expect(
      screen.getByText(
        "Codex independent analysis delivered to Claude for peer round 1.",
      ),
    ).toBeTruthy();
    expect(screen.getAllByText("Independent source answer")).toHaveLength(1);
    expect(screen.getAllByText("The final team answer")).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Open in meReader" }));
    await waitFor(() => expect(onOpenInMeReader).toHaveBeenCalledTimes(2));
    expect(
      screen.queryByText("Software workflow history is read-only"),
    ).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Export Markdown" }));
    expect(onExportCollaboration).toHaveBeenCalledWith(collaboration);

    cleanup();
    onOpenInMeReader.mockClear();
    const disabledMemoryRun = {
      ...collaboration,
      portableState: "disabled",
      portableRelativePath: null,
      portableContentSha256: null,
      portableSyncedAt: null,
    };
    render(
      <WorkflowDialog
        projectName="CNERD"
        workflows={[]}
        collaborationRuns={[disabledMemoryRun]}
        readOnly
        busy={false}
        runtimeBusy={false}
        error={null}
        onClose={vi.fn()}
        onCreate={vi.fn().mockResolvedValue(false)}
        onStart={vi.fn().mockResolvedValue(undefined)}
        onApprove={vi.fn().mockResolvedValue(false)}
        onRetry={vi.fn().mockResolvedValue(undefined)}
        onCancel={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(undefined)}
        onOpenInMeReader={onOpenInMeReader}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Open in meReader" }));
    expect(screen.getByText("Create the Markdown copy?")).toBeTruthy();
    expect(onOpenInMeReader).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Enable and open" }));
    await waitFor(() =>
      expect(onOpenInMeReader).toHaveBeenCalledWith(disabledMemoryRun, true),
    );

    cleanup();
    onOpenInMeReader.mockReset().mockResolvedValue({
      status: "notInstalled",
      reason: null,
    });
    const onOpenMeReaderWebsite = vi
      .fn()
      .mockResolvedValueOnce(undefined)
      .mockRejectedValueOnce(new Error("No default browser is available"));
    render(
      <WorkflowDialog
        projectName="CNERD"
        workflows={[]}
        collaborationRuns={[collaboration]}
        readOnly
        busy={false}
        runtimeBusy={false}
        error={null}
        onClose={vi.fn()}
        onCreate={vi.fn().mockResolvedValue(false)}
        onStart={vi.fn().mockResolvedValue(undefined)}
        onApprove={vi.fn().mockResolvedValue(false)}
        onRetry={vi.fn().mockResolvedValue(undefined)}
        onCancel={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(undefined)}
        onOpenInMeReader={onOpenInMeReader}
        onOpenMeReaderWebsite={onOpenMeReaderWebsite}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Open in meReader" }));
    await waitFor(() => expect(onOpenMeReaderWebsite).toHaveBeenCalledOnce());
    expect(
      screen.getByRole("heading", { name: "Install meReader" }),
    ).toBeTruthy();
    expect(
      screen.getByText(/meReader\.us opened in your default browser/),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open website again" }));
    await waitFor(() => expect(onOpenMeReaderWebsite).toHaveBeenCalledTimes(2));
    expect(
      await screen.findByText(
        /meReader\.us could not be opened: No default browser is available/,
      ),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Open meReader.us" }),
    ).toBeTruthy();
  });

  it("renders Scheduler as a main screen with workspace navigation", () => {
    const onClose = vi.fn();
    render(
      <SchedulerDialog
        projectName="CNERD"
        isGitProject
        schedules={[]}
        activeWorkflow={null}
        busy={false}
        refreshing={false}
        error={null}
        onClose={onClose}
        onCreate={vi.fn().mockResolvedValue(false)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onRunNow={vi.fn().mockResolvedValue(undefined)}
        onDispatch={vi.fn().mockResolvedValue(undefined)}
        onSkip={vi.fn().mockResolvedValue(undefined)}
        onRefresh={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(
      screen.getByRole("main").classList.contains("scheduler-dialog"),
    ).toBe(true);
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Back to workspace" }));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("pins a new schedule to the ready primary environment", async () => {
    const onCreate = vi.fn().mockResolvedValue(true);
    render(
      <SchedulerDialog
        projectName="CNERD"
        isGitProject
        schedules={[]}
        environments={[
          environment("managed", "managed_worktree", "ready"),
          environment("primary", "primary", "ready"),
        ]}
        activeWorkflow={null}
        busy={false}
        refreshing={false}
        error={null}
        onClose={vi.fn()}
        onCreate={onCreate}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onRunNow={vi.fn().mockResolvedValue(undefined)}
        onDispatch={vi.fn().mockResolvedValue(undefined)}
        onSkip={vi.fn().mockResolvedValue(undefined)}
        onRefresh={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(
      (screen.getByLabelText("Environment") as HTMLSelectElement).value,
    ).toBe("primary");
    fireEvent.change(
      screen.getByPlaceholderText("Example: Review after delivery"),
      { target: { value: "Primary environment review" } },
    );
    fireEvent.change(
      screen.getByPlaceholderText(
        "Describe the outcome to queue. The scheduler will not send it to Codex.",
      ),
      { target: { value: "Verify the primary environment" } },
    );
    fireEvent.click(screen.getByRole("button", { name: "Create schedule" }));
    await waitFor(() => expect(onCreate).toHaveBeenCalledOnce());
    expect(onCreate.mock.calls[0][0]).toMatchObject({
      environmentId: "primary",
      name: "Primary environment review",
      objective: "Verify the primary environment",
    });
  });

  it("shows a local-time preview and future-time validation", () => {
    render(
      <SchedulerDialog
        projectName="CNERD"
        isGitProject
        schedules={[]}
        activeWorkflow={null}
        busy={false}
        refreshing={false}
        error={null}
        onClose={vi.fn()}
        onCreate={vi.fn().mockResolvedValue(false)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onRunNow={vi.fn().mockResolvedValue(undefined)}
        onDispatch={vi.fn().mockResolvedValue(undefined)}
        onSkip={vi.fn().mockResolvedValue(undefined)}
        onRefresh={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(screen.getByText(/Local time ·/)).toBeTruthy();
    expect(screen.getByText(/Scheduled for/)).toBeTruthy();
    expect(screen.getByText("Date · Hour : Minute · AM/PM")).toBeTruthy();
  });
});
