import { describe, expect, it, vi } from "vitest";
import type { RunHistory } from "./types";
import {
  buildCollaborationMarkdown,
  buildConversationMarkdown,
  loadCompleteSessionHistory,
} from "./conversation-export";

function history(runId: string): RunHistory {
  return {
    run: {
      id: runId,
      sessionId: "session-1",
      prompt: `${runId} prompt`,
      assembledPrompt: null,
      attachments: [],
      appliedSkills: [],
      skillCheckEnabled: true,
      webResearchMode: "disabled",
      runPurpose: "standard",
      state: "completed",
      startedAt: "2026-09-01T12:00:00Z",
      endedAt: "2026-09-01T12:01:00Z",
      errorSummary: null,
    },
    events: [],
    approvals: [],
    usage: null,
    contextAudit: null,
    routingDecision: null,
  };
}

describe("conversation export", () => {
  it("loads every history page in chronological order", async () => {
    const getPage = vi
      .fn()
      .mockResolvedValueOnce({
        runs: [history("run-3"), history("run-4")],
        hasMore: true,
      })
      .mockResolvedValueOnce({
        runs: [history("run-1"), history("run-2")],
        hasMore: false,
      });

    const runs = await loadCompleteSessionHistory("session-1", getPage);

    expect(runs.map((entry) => entry.run.id)).toEqual([
      "run-1",
      "run-2",
      "run-3",
      "run-4",
    ]);
    expect(getPage).toHaveBeenNthCalledWith(1, "session-1", null, 100);
    expect(getPage).toHaveBeenNthCalledWith(2, "session-1", "run-3", 100);
  });

  it("exports only the user and agent messages", () => {
    expect(
      buildConversationMarkdown("Builder", [
        { prompt: "First prompt", response: "First response" },
        { prompt: "Second prompt", response: "Second response" },
      ]),
    ).toBe(
      "# Builder conversation\n\n## You\n\nFirst prompt\n\n## Builder\n\nFirst response\n\n## You\n\nSecond prompt\n\n## Builder\n\nSecond response",
    );
  });

  it("exports an ordered collaboration without raw machine context", () => {
    const markdown = buildCollaborationMarkdown({
      id: "run-1",
      projectId: "project-1",
      templateSlug: "model-collaboration",
      templateRevision: 1,
      title: "Compare the evidence",
      objective: "Compare the evidence",
      parentRunId: null,
      continuationBrief: null,
      state: "completed",
      currentPhase: "completed",
      reviewRounds: 1,
      approvalPolicy: "manual",
      finalizerParticipantId: "p1",
      writerParticipantId: null,
      contextSnapshotJson: '{"private":"machine context"}',
      inputSnapshotJson: '[{"name":"evidence.txt","path":"/tmp/evidence.txt"}]',
      errorSummary: null,
      createdAt: "2026-09-01T12:00:00Z",
      updatedAt: "2026-09-01T12:03:00Z",
      completedAt: "2026-09-01T12:03:00Z",
      portableState: "disabled",
      portableRelativePath: null,
      portableContentSha256: null,
      portableSyncedAt: null,
      portableError: null,
      participants: [
        {
          id: "p1",
          workflowRunId: "run-1",
          position: 0,
          agentProfileId: "agent",
          agentName: "Analyst",
          agentRole: "analyst",
          agentRevision: 1,
          executionTarget: {
            providerId: "codex",
            connectionId: "codex-cli",
            modelPolicy: "auto",
            modelId: null,
            reasoningEffort: null,
          },
          effectiveSandboxMode: "read-only",
          state: "ready",
          sessionId: null,
          activeRunId: null,
          completedRounds: 1,
          errorSummary: null,
          startedAt: null,
          completedAt: null,
        },
      ],
      artifacts: [
        {
          id: "artifact-1",
          workflowRunId: "run-1",
          participantId: "p1",
          artifactKind: "final-synthesis",
          round: 2,
          content: "Final supported answer.",
          contentSha256: "hash",
          sourceRunId: "task-1",
          createdAt: "2026-09-01T12:03:00Z",
        },
      ],
      timeline: [
        {
          id: "event-1",
          workflowRunId: "run-1",
          sequence: 1,
          eventType: "handoff-delivered",
          phase: "peer-review",
          round: 1,
          participantId: "p1",
          sourceParticipantId: "p2",
          targetParticipantId: "p1",
          artifactId: "artifact-1",
          sourceRunId: "task-1",
          summary: "Peer analysis delivered to Analyst.",
          createdAt: "2026-09-01T12:02:00Z",
        },
        {
          id: "event-2",
          workflowRunId: "run-1",
          sequence: 2,
          eventType: "artifact-saved",
          phase: "synthesis",
          round: 2,
          participantId: "p1",
          sourceParticipantId: null,
          targetParticipantId: null,
          artifactId: "artifact-1",
          sourceRunId: "task-1",
          summary: "Final synthesis saved.",
          createdAt: "2026-09-01T12:03:00Z",
        },
        {
          id: "event-3",
          workflowRunId: "run-1",
          sequence: 3,
          eventType: "run-completed",
          phase: "completed",
          round: 2,
          participantId: "p1",
          sourceParticipantId: null,
          targetParticipantId: null,
          artifactId: "artifact-1",
          sourceRunId: "task-1",
          summary: "Collaboration completed with a final team answer.",
          createdAt: "2026-09-01T12:03:00Z",
        },
      ],
    });
    expect(markdown).toContain("Peer analysis delivered to Analyst.");
    expect(markdown).toContain(
      "Collaboration completed with a final team answer.",
    );
    expect(markdown).toContain("Final supported answer.");
    expect(markdown.match(/Final supported answer\./g)).toHaveLength(1);
    expect(markdown).toContain("Analyst (OpenAI) — Final synthesis");
    expect(markdown).toContain("evidence.txt");
    expect(markdown).not.toContain("machine context");
  });
});
