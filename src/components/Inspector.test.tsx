// @vitest-environment jsdom

import { afterEach, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { Inspector } from "./Inspector";

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

it("collapses every right-panel section independently", () => {
  const onModeChange = vi.fn();
  render(
    <Inspector
      mode="run"
      projectName="Fixture project"
      diff=""
      pendingApproval={null}
      usage={null}
      efficiencyReceipts={null}
      previewDecision={null}
      efficiencyPreviewActive={false}
      approvalBusy={false}
      approvalFocusRequest={0}
      contextSelection={null}
      contextBusy={false}
      contextError={null}
      contextIsAudit={false}
      hasContextPrompt={false}
      contextHistoryMissing={false}
      decisionCount={0}
      contextRefreshDisabled={false}
      repositoryStatus={null}
      repositoryDiff={null}
      repositorySelectedPath={null}
      repositoryLoading={false}
      repositoryBusy={false}
      repositoryError={null}
      repositoryNotice={null}
      repositoryActionRequest={null}
      onModeChange={onModeChange}
      onRefreshRepository={vi.fn()}
      onSelectRepositoryPath={vi.fn()}
      onCommitRepository={vi.fn().mockResolvedValue(true)}
      onPullRepository={vi.fn().mockResolvedValue(true)}
      onPushRepository={vi.fn().mockResolvedValue(true)}
      onResolveApproval={vi.fn()}
      onRefreshContext={vi.fn()}
      onManageDecisions={vi.fn()}
    />,
  );

  const disclosures = ["Approval", "Efficiency", "Context", "Turn changes"].map(
    (name) => screen.getByRole("button", { name }),
  );
  const separator = screen.getByRole("separator", {
    name: "Resize current run overview and turn changes",
  });
  const splitBefore = Number(separator.getAttribute("aria-valuenow"));

  fireEvent.keyDown(separator, { key: "ArrowDown" });
  expect(Number(separator.getAttribute("aria-valuenow"))).toBe(splitBefore + 2);

  disclosures.forEach((disclosure) => {
    expect(disclosure.getAttribute("aria-expanded")).toBe("true");
    fireEvent.click(disclosure);
    expect(disclosure.getAttribute("aria-expanded")).toBe("false");
  });

  expect(screen.queryByText("No action needs approval.")).toBeNull();
  expect(screen.queryByRole("tab", { name: "Run" })).toBeNull();
  fireEvent.click(screen.getByRole("tab", { name: "Repository" }));
  expect(onModeChange).toHaveBeenCalledWith("repository");
  expect(screen.queryByText("Indexing project files…")).toBeNull();
  expect(screen.queryByText("No file changes yet")).toBeNull();

  const saved = JSON.parse(
    window.localStorage.getItem("cnerd:inspector-expanded-sections") ?? "{}",
  );
  expect(saved).toEqual({
    approval: false,
    efficiency: false,
    context: false,
    changes: false,
  });
});

it("expands and focuses a pending approval on request", async () => {
  const onAutoSafeEnabledChange = vi.fn();
  window.localStorage.setItem(
    "cnerd:inspector-expanded-sections",
    JSON.stringify({
      approval: false,
      efficiency: true,
      context: true,
      changes: true,
    }),
  );

  render(
    <Inspector
      mode="run"
      projectName="Fixture project"
      diff=""
      pendingApproval={{
        requestId: 7,
        actionType: "command",
        title: "Command approval",
        summary: "Run the formatter",
        command: "pnpm format",
        cwd: "/tmp/project",
        autoApprovalRefusal: "Formatters can rewrite many files.",
      }}
      usage={null}
      efficiencyReceipts={null}
      previewDecision={null}
      efficiencyPreviewActive={false}
      approvalBusy={false}
      approvalFocusRequest={1}
      autoSafeEnabled
      autoSafeAvailable
      contextSelection={null}
      contextBusy={false}
      contextError={null}
      contextIsAudit={false}
      hasContextPrompt={false}
      contextHistoryMissing={false}
      decisionCount={0}
      contextRefreshDisabled={false}
      repositoryStatus={null}
      repositoryDiff={null}
      repositorySelectedPath={null}
      repositoryLoading={false}
      repositoryBusy={false}
      repositoryError={null}
      repositoryNotice={null}
      repositoryActionRequest={null}
      onModeChange={vi.fn()}
      onRefreshRepository={vi.fn()}
      onSelectRepositoryPath={vi.fn()}
      onCommitRepository={vi.fn().mockResolvedValue(true)}
      onPullRepository={vi.fn().mockResolvedValue(true)}
      onPushRepository={vi.fn().mockResolvedValue(true)}
      onResolveApproval={vi.fn()}
      onAutoSafeEnabledChange={onAutoSafeEnabledChange}
      onRefreshContext={vi.fn()}
      onManageDecisions={vi.fn()}
    />,
  );

  const disclosure = screen.getByRole("button", { name: "Approval" });
  const approval = await screen.findByRole("region", {
    name: "Pending approval: Command approval",
  });

  await waitFor(() => {
    expect(disclosure.getAttribute("aria-expanded")).toBe("true");
    expect(document.activeElement).toBe(approval);
  });
  // Why automatic approval left the request for a person.
  expect(
    screen.getByText("Not auto-approved: Formatters can rewrite many files."),
  ).toBeTruthy();
  const autoSafe = screen.getByRole("checkbox", { name: "Auto-safe" });
  expect((autoSafe as HTMLInputElement).checked).toBe(true);
  expect(
    screen.getByText(/Network, shell, destructive, and external-write/),
  ).toBeTruthy();
  fireEvent.click(autoSafe);
  expect(onAutoSafeEnabledChange).toHaveBeenCalledWith(false);
});

it("resolves only the displayed approval and re-arms after it changes", () => {
  vi.useFakeTimers();
  try {
    const onResolveApproval = vi.fn();
    const approval = (requestId: number, title: string) => ({
      requestId,
      actionType: "command" as const,
      title,
      summary: title,
      command: `echo ${requestId}`,
      cwd: "/tmp/project",
    });
    const props = {
      mode: "run" as const,
      projectName: "Fixture project",
      diff: "",
      usage: null,
      efficiencyReceipts: null,
      previewDecision: null,
      efficiencyPreviewActive: false,
      approvalBusy: false,
      approvalFocusRequest: 0,
      contextSelection: null,
      contextBusy: false,
      contextError: null,
      contextIsAudit: false,
      hasContextPrompt: false,
      contextHistoryMissing: false,
      decisionCount: 0,
      contextRefreshDisabled: false,
      repositoryStatus: null,
      repositoryDiff: null,
      repositorySelectedPath: null,
      repositoryLoading: false,
      repositoryBusy: false,
      repositoryError: null,
      repositoryNotice: null,
      repositoryActionRequest: null,
      onModeChange: vi.fn(),
      onRefreshRepository: vi.fn(),
      onSelectRepositoryPath: vi.fn(),
      onCommitRepository: vi.fn().mockResolvedValue(true),
      onPullRepository: vi.fn().mockResolvedValue(true),
      onPushRepository: vi.fn().mockResolvedValue(true),
      onResolveApproval,
      onRefreshContext: vi.fn(),
      onManageDecisions: vi.fn(),
    };
    const { rerender } = render(
      <Inspector {...props} pendingApproval={approval(1, "First request")} />,
    );
    const approve = () => screen.getByRole("button", { name: "Approve once" });
    expect((approve() as HTMLButtonElement).disabled).toBe(true);
    act(() => {
      vi.advanceTimersByTime(500);
    });
    fireEvent.click(approve());
    expect(onResolveApproval).toHaveBeenLastCalledWith("accept", 1);

    // The first request resolves and the second takes its place under the
    // cursor: the second click of a double-click must not approve it unread.
    rerender(
      <Inspector {...props} pendingApproval={approval(2, "Second request")} />,
    );
    expect((approve() as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(approve());
    expect(onResolveApproval).toHaveBeenCalledTimes(1);
    act(() => {
      vi.advanceTimersByTime(500);
    });
    fireEvent.click(screen.getByRole("button", { name: "Reject" }));
    expect(onResolveApproval).toHaveBeenLastCalledWith("decline", 2);

    // Request ids are per provider connection: another session presenting the
    // same id is a different request and must wait out the delay again.
    rerender(
      <Inspector
        {...props}
        approvalScope="session-b:run-b"
        pendingApproval={approval(2, "Other session request")}
      />,
    );
    expect((approve() as HTMLButtonElement).disabled).toBe(true);
    act(() => {
      vi.advanceTimersByTime(500);
    });
    expect((approve() as HTMLButtonElement).disabled).toBe(false);

    // Once nothing is pending, a later request that reuses the same scope and
    // id is not armed immediately.
    rerender(
      <Inspector
        {...props}
        approvalScope="session-b:run-b"
        pendingApproval={null}
      />,
    );
    rerender(
      <Inspector
        {...props}
        approvalScope="session-b:run-b"
        pendingApproval={approval(2, "Reused id")}
      />,
    );
    expect((approve() as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(approve());
    expect(onResolveApproval).toHaveBeenCalledTimes(2);
  } finally {
    vi.useRealTimers();
  }
});
