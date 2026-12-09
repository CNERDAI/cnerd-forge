// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AgentLaunchDialog } from "./AgentLaunchDialog";
import type { AgentProfile } from "../modules/core/types";
import { buildFirstTaskSnapshot } from "../modules/core/first-task-launch";

const profile: AgentProfile = {
  id: "architect",
  projectId: "project-1",
  name: "Architect",
  role: "architect",
  baseRole: "architect",
  description: "Plans work",
  instructions: "Plan carefully",
  baseInstructions: "Plan carefully",
  additionalInstructions: "",
  sandboxMode: "read-only",
  contextFileLimit: 8,
  contextTokenBudget: 16000,
  runSeconds: 900,
  toolCallLimit: 20,
  state: "active",
  kind: "builtin",
  isDefault: true,
  revision: 1,
  createdAt: "2026-01-01",
  updatedAt: "2026-01-01",
  defaultExecutionTarget: {
    providerId: "codex",
    connectionId: "codex-cli",
    modelPolicy: "auto",
    modelId: null,
    reasoningEffort: null,
  },
};

const baseProps = {
  projectId: "project-1",
  projectName: "Example",
  initialProfileId: profile.id,
  profiles: [profile],
  connections: [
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
    {
      id: "claude-cli",
      providerId: "anthropic",
      name: "Claude CLI",
      connectionKind: "local_cli",
      available: true,
      authenticated: true,
      isDefault: true,
      setupSummary: "Ready",
      statusDetail: null,
    },
  ],
  modelsByProvider: { codex: [], anthropic: [] },
  busy: false,
  error: null,
  onClose: vi.fn(),
  onStartSingle: vi.fn().mockResolvedValue(true),
  onStartCollaboration: vi.fn().mockResolvedValue(true),
};

const firstTask = buildFirstTaskSnapshot({
  rawText: "Review the release candidate.",
  attachments: [],
  routingOverride: null,
  checkSkills: true,
  excludedSkillNames: [],
  previewSkillNames: [],
  webResearchEnabled: false,
  draftRevision: 3,
});

afterEach(cleanup);

describe("AgentLaunchDialog", () => {
  it("opens first-task review compactly, focuses editing, and closes with Escape", () => {
    const onClose = vi.fn();
    render(
      <AgentLaunchDialog
        {...baseProps}
        firstTask={firstTask}
        machinePermissionState={{
          ceiling: "workspace_write",
          blockingSessionIds: [],
        }}
        onClose={onClose}
      />,
    );

    expect(
      screen.getByRole("dialog", { name: "Review and start" }),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Edit task" })).toBe(
      document.activeElement,
    );
    expect(
      screen
        .getByRole("button", { name: "Advanced settings" })
        .getAttribute("aria-expanded"),
    ).toBe("false");
    expect(
      (screen.getByRole("button", { name: "Start task" }) as HTMLButtonElement)
        .disabled,
    ).toBe(false);

    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("keeps first-task execution disabled while access is unknown", () => {
    render(
      <AgentLaunchDialog
        {...baseProps}
        firstTask={firstTask}
        machinePermissionState={null}
      />,
    );

    expect(screen.getAllByText("Checking access…").length).toBeGreaterThan(0);
    expect(
      (screen.getByRole("button", { name: "Start task" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Advanced settings" }));
    expect(
      screen
        .getByRole("button", { name: "Advanced settings" })
        .getAttribute("aria-expanded"),
    ).toBe("true");
  });

  it("prevents resubmission when first-task delivery is uncertain", () => {
    render(
      <AgentLaunchDialog
        {...baseProps}
        firstTask={firstTask}
        firstTaskProgress="uncertain"
        error="Task delivery could not be confirmed."
        machinePermissionState={{
          ceiling: "workspace_write",
          blockingSessionIds: [],
        }}
      />,
    );

    const uncertain = screen.getByRole("button", { name: "Status uncertain" });
    expect((uncertain as HTMLButtonElement).disabled).toBe(true);
  });

  it("blocks an unavailable saved connection and opens its recovery controls", () => {
    render(
      <AgentLaunchDialog
        {...baseProps}
        connections={baseProps.connections.map((connection) =>
          connection.id === "codex-cli"
            ? { ...connection, available: false, authenticated: false }
            : connection,
        )}
        firstTask={firstTask}
        machinePermissionState={{
          ceiling: "workspace_write",
          blockingSessionIds: [],
        }}
      />,
    );

    expect(
      screen.getByText(
        "The selected provider connection needs setup before this task can start.",
      ),
    ).toBeTruthy();
    expect(
      (screen.getByRole("button", { name: "Start task" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Review target" }));
    expect(
      screen
        .getByRole("button", { name: "Advanced settings" })
        .getAttribute("aria-expanded"),
    ).toBe("true");
  });

  it("blocks a pinned model that disappeared from the selected catalog", () => {
    render(
      <AgentLaunchDialog
        {...baseProps}
        profiles={[
          {
            ...profile,
            defaultExecutionTarget: {
              providerId: "codex",
              connectionId: "codex-cli",
              modelPolicy: "pinned",
              modelId: "removed-model",
              reasoningEffort: "high",
            },
          },
        ]}
        modelsByProvider={{
          codex: [
            {
              id: "available-model",
              displayName: "Available model",
              description: "Still available",
              inputModalities: ["text"],
              supportedEfforts: ["high"],
              isDefault: true,
            },
          ],
        }}
        firstTask={firstTask}
        machinePermissionState={{
          ceiling: "workspace_write",
          blockingSessionIds: [],
        }}
      />,
    );

    expect(
      screen.getByText(
        "The pinned model is no longer available on this connection.",
      ),
    ).toBeTruthy();
    expect(
      (screen.getByRole("button", { name: "Start task" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
  });

  it("selects Single on every newly mounted launch sheet", () => {
    const first = render(<AgentLaunchDialog {...baseProps} />);
    expect(
      (screen.getByRole("radio", { name: /Single/ }) as HTMLInputElement)
        .checked,
    ).toBe(true);
    first.unmount();
    render(<AgentLaunchDialog {...baseProps} />);
    expect(
      (screen.getByRole("radio", { name: /Single/ }) as HTMLInputElement)
        .checked,
    ).toBe(true);
  });

  it("places keyboard focus on the selected run mode when the sheet opens", () => {
    render(<AgentLaunchDialog {...baseProps} initialMode="collaborate" />);
    const collaborate = screen.getByRole("radio", { name: /Collaborate/ });
    expect(document.activeElement).toBe(collaborate);
  });

  it("allows the same agent on OpenAI and Claude", () => {
    const onStartCollaboration = vi.fn().mockResolvedValue(true);
    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective="Compare the document"
        onStartCollaboration={onStartCollaboration}
      />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: /Start Collaboration/ }),
    );
    expect(onStartCollaboration).toHaveBeenCalledOnce();
    const request = onStartCollaboration.mock.calls[0][0];
    expect(
      request.participants.map(
        (participant: { agentProfileId: string }) => participant.agentProfileId,
      ),
    ).toEqual(["architect", "architect"]);
    expect(
      request.participants.map(
        (participant: { executionTarget: { providerId: string } }) =>
          participant.executionTarget.providerId,
      ),
    ).toEqual(["codex", "anthropic"]);
    expect(request.finalizerParticipantId).toBe(
      request.participants[0].participantId,
    );
    expect(request.reviewRounds).toBe(1);
  });

  it("lets the user change the final synthesizer and keeps that choice when adding participants", () => {
    const onStartCollaboration = vi.fn().mockResolvedValue(true);
    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective="Compare the document"
        onStartCollaboration={onStartCollaboration}
      />,
    );
    const finalizers = screen.getAllByRole("radio", { name: "Final" });
    expect((finalizers[0] as HTMLInputElement).checked).toBe(true);
    fireEvent.click(finalizers[1]);
    fireEvent.click(screen.getByRole("button", { name: "Add participant" }));
    expect(
      (screen.getAllByRole("radio", { name: "Final" })[1] as HTMLInputElement)
        .checked,
    ).toBe(true);
    fireEvent.click(
      screen.getByRole("button", { name: "Remove participant 3" }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: /Start Collaboration/ }),
    );
    const request = onStartCollaboration.mock.calls[0][0];
    expect(request.finalizerParticipantId).toBe(
      request.participants[1].participantId,
    );
  });

  it("falls back to the first remaining participant when the selected synthesizer is removed", () => {
    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective="Compare the document"
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Add participant" }));
    fireEvent.click(screen.getAllByRole("radio", { name: "Final" })[1]);
    fireEvent.click(
      screen.getByRole("button", { name: "Remove participant 2" }),
    );
    expect(
      (screen.getAllByRole("radio", { name: "Final" })[0] as HTMLInputElement)
        .checked,
    ).toBe(true);
  });

  it("shows pinned shared inputs and allows objective-only collaboration", () => {
    const first = render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        attachmentPaths={["/tmp/evidence/summary.txt"]}
      />,
    );
    expect(screen.getByText("summary.txt")).toBeTruthy();
    expect(screen.queryByText(/No pinned shared inputs/)).toBeNull();
    first.unmount();

    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective="Inspect the project independently"
      />,
    );
    expect(screen.getByText(/No pinned shared inputs/)).toBeTruthy();
  });

  it("suggests an editable Discussion name from the first meaningful objective line", () => {
    const onStartCollaboration = vi.fn().mockResolvedValue(true);
    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective={"\n  Review the latest X-rays  \nwith prior evidence"}
        onStartCollaboration={onStartCollaboration}
      />,
    );
    const name = screen.getByRole("textbox", {
      name: /^Discussion name/,
    }) as HTMLInputElement;
    expect(name.value).toBe("Review the latest X-rays");
    fireEvent.change(name, { target: { value: "Follow-up image review" } });
    fireEvent.click(
      screen.getByRole("button", { name: /Start Collaboration/ }),
    );
    expect(onStartCollaboration.mock.calls[0][0]).toEqual(
      expect.objectContaining({
        title: "Follow-up image review",
        parentRunId: null,
      }),
    );
  });

  it("requires review of the parent brief and changed files before a follow-up starts", () => {
    const onStartCollaboration = vi.fn().mockResolvedValue(true);
    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective="Compare the new scan"
        initialDiscussionTitle="Follow-up — Initial X-ray review"
        parentRunId="discussion-1"
        initialContinuationBrief="Compare any new abdominal image with the prior uncertainty."
        followUpCandidates={[
          {
            path: "images/new-scan.png",
            name: "new-scan.png",
            kind: "image",
            sizeBytes: 512,
            changeKind: "new",
          },
          {
            path: "notes/history.md",
            name: "history.md",
            kind: "markdown",
            sizeBytes: 256,
            changeKind: "changed",
          },
        ]}
        attachmentPaths={[
          "/workspace/images/new-scan.png",
          "/workspace/notes/history.md",
        ]}
        onStartCollaboration={onStartCollaboration}
      />,
    );

    expect(
      (
        screen.getByRole("textbox", {
          name: /^Discussion name/,
        }) as HTMLInputElement
      ).value,
    ).toBe("Follow-up — Initial X-ray review");
    expect(
      (
        screen.getByRole("textbox", {
          name: /^Continuation brief/,
        }) as HTMLTextAreaElement
      ).value,
    ).toContain("prior uncertainty");
    const candidates = screen.getAllByRole("checkbox", {
      name: /new-scan\.png|history\.md/,
    });
    expect(
      candidates.every((candidate) => (candidate as HTMLInputElement).checked),
    ).toBe(true);
    fireEvent.click(candidates[1]);
    fireEvent.click(
      screen.getByRole("button", { name: /Start Collaboration/ }),
    );

    expect(onStartCollaboration).toHaveBeenCalledWith(
      expect.objectContaining({
        parentRunId: "discussion-1",
        continuationBrief:
          "Compare any new abdominal image with the prior uncertainty.",
        attachmentPaths: ["/workspace/images/new-scan.png"],
      }),
    );
  });

  it("does not launch a follow-up without a user-reviewed continuation brief", () => {
    const onStartCollaboration = vi.fn().mockResolvedValue(true);
    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective="Continue the review"
        parentRunId="discussion-1"
        onStartCollaboration={onStartCollaboration}
      />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: /Start Collaboration/ }),
    );
    expect(onStartCollaboration).not.toHaveBeenCalled();
    expect(screen.getByRole("alert").textContent).toContain(
      "add a continuation brief",
    );
  });

  it("blocks an exact duplicate agent, connection, and model", () => {
    const onStartCollaboration = vi.fn().mockResolvedValue(true);
    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective="Compare the document"
        onStartCollaboration={onStartCollaboration}
      />,
    );
    const providerSelects = screen.getAllByLabelText("Provider");
    fireEvent.change(providerSelects[1], { target: { value: "codex" } });
    fireEvent.click(
      screen.getByRole("button", { name: /Start Collaboration/ }),
    );
    expect(onStartCollaboration).not.toHaveBeenCalled();
    expect(screen.getByRole("alert").textContent).toContain(
      "duplicate participant",
    );
  });

  it("keeps an auto-safe collaboration disabled when a provider cannot approve", () => {
    const onStartCollaboration = vi.fn().mockResolvedValue(true);
    render(
      <AgentLaunchDialog
        {...baseProps}
        initialMode="collaborate"
        initialObjective="Compare the document"
        providers={[
          {
            id: "codex",
            name: "Codex",
            description: "Codex adapter",
            availability: "available",
            runtimeKind: "local_process",
            setupSummary: "Ready",
            capabilities: [
              { capability: "approvals", level: "full", reason: null },
              {
                capability: "multi_agent_support",
                level: "full",
                reason: null,
              },
              {
                capability: "structured_handoffs",
                level: "full",
                reason: null,
              },
            ],
            recommended: true,
            unavailableReason: null,
          },
          {
            id: "anthropic",
            name: "Claude",
            description: "Claude adapter",
            availability: "available",
            runtimeKind: "local_process",
            setupSummary: "Ready",
            capabilities: [
              {
                capability: "approvals",
                level: "unsupported",
                reason: "Claude approvals are not available.",
              },
              {
                capability: "multi_agent_support",
                level: "full",
                reason: null,
              },
              {
                capability: "structured_handoffs",
                level: "full",
                reason: null,
              },
            ],
            recommended: false,
            unavailableReason: null,
          },
        ]}
        onStartCollaboration={onStartCollaboration}
      />,
    );

    fireEvent.click(screen.getByRole("checkbox", { name: /Auto-safe/ }));
    expect(screen.getByRole("alert").textContent).toContain(
      "Claude approvals are not available.",
    );
    const start = screen.getByRole("button", { name: /Start Collaboration/ });
    expect((start as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(start);
    expect(onStartCollaboration).not.toHaveBeenCalled();
  });
});
