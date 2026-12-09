// @vitest-environment jsdom

import { afterEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import type { RepositoryStatus } from "../modules/core/types";
import { RepositoryPanel } from "./RepositoryPanel";

const status: RepositoryStatus = {
  projectId: "project-1",
  workspaceKind: "git",
  branch: "main",
  detached: false,
  dirty: true,
  changedFileCount: 1,
  stagedFileCount: 0,
  untrackedFileCount: 0,
  conflictedFileCount: 0,
  additions: 12,
  deletions: 3,
  upstream: "origin/main",
  remoteName: "origin",
  pushSnapshot: {
    branch: "main",
    upstream: "origin/main",
    headOid: "abc123def456",
    upstreamOid: "def456",
    upstreamRef: "refs/remotes/origin/main",
    remoteName: "origin",
    remoteIdentity: "fixture-remote",
    destinationRef: "refs/heads/main",
  },
  ahead: 4,
  behind: 0,
  canCommit: true,
  canPull: false,
  canPush: true,
  changes: [
    {
      path: "src/App.tsx",
      status: "Modified",
      staged: false,
      unstaged: true,
      untracked: false,
      conflicted: false,
      additions: 12,
      deletions: 3,
      binary: false,
    },
  ],
  truncated: false,
};

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

it("reviews and commits selected project-wide changes", async () => {
  const onCommit = vi.fn().mockResolvedValue(true);
  render(
    <RepositoryPanel
      projectName="CNerd Forge"
      status={status}
      selectedPath="src/App.tsx"
      selectedDiff={{
        path: "src/App.tsx",
        diff: "@@ -1 +1 @@\n-old\n+new\n",
        binary: false,
        truncated: false,
      }}
      loading={false}
      busy={false}
      error={null}
      notice={null}
      actionRequest={null}
      onRefresh={vi.fn()}
      onSelectPath={vi.fn()}
      onCommit={onCommit}
      onPull={vi.fn().mockResolvedValue(true)}
      onPush={vi.fn().mockResolvedValue(true)}
    />,
  );

  expect(
    screen.getByText("Shared by every session using this project folder."),
  ).toBeTruthy();
  expect(screen.getAllByText("+12").length).toBeGreaterThan(0);
  expect(screen.getAllByText("−3").length).toBeGreaterThan(0);
  const separator = screen.getByRole("separator", {
    name: "Resize repository files and details",
  });
  const splitBefore = Number(separator.getAttribute("aria-valuenow"));
  fireEvent.keyDown(separator, { key: "ArrowUp" });
  expect(Number(separator.getAttribute("aria-valuenow"))).toBe(splitBefore - 2);
  fireEvent.change(screen.getByLabelText("Commit message"), {
    target: { value: "Add repository panel" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Commit 1" }));

  await waitFor(() => {
    expect(onCommit).toHaveBeenCalledWith(
      ["src/App.tsx"],
      "Add repository panel",
    );
  });
});

it("requires an explicit confirmation before pushing", async () => {
  const onPush = vi.fn().mockResolvedValue(true);
  render(
    <RepositoryPanel
      projectName="CNerd Forge"
      status={status}
      selectedPath={null}
      selectedDiff={null}
      loading={false}
      busy={false}
      error={null}
      notice={null}
      actionRequest={null}
      onRefresh={vi.fn()}
      onSelectPath={vi.fn()}
      onCommit={vi.fn().mockResolvedValue(true)}
      onPull={vi.fn().mockResolvedValue(true)}
      onPush={onPush}
    />,
  );

  fireEvent.click(screen.getByRole("button", { name: "Push 4" }));
  expect(onPush).not.toHaveBeenCalled();
  expect(
    screen.getByRole("alertdialog", { name: "Push 4 commits?" }),
  ).toBeTruthy();
  expect(screen.getByText(/main will be pushed to origin\/main/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Approve push" }));

  await waitFor(() => expect(onPush).toHaveBeenCalledOnce());
});

it("waits for the file preview to settle before focusing a commit shortcut", () => {
  const props = {
    projectName: "CNerd Forge",
    status,
    selectedPath: "src/App.tsx",
    selectedDiff: null,
    busy: false,
    error: null,
    notice: null,
    actionRequest: {
      id: 7,
      projectId: status.projectId,
      action: "commit" as const,
    },
    onRefresh: vi.fn(),
    onSelectPath: vi.fn(),
    onCommit: vi.fn().mockResolvedValue(true),
    onPull: vi.fn().mockResolvedValue(true),
    onPush: vi.fn().mockResolvedValue(true),
  };
  const view = render(<RepositoryPanel {...props} loading={true} />);
  const commitMessage = screen.getByLabelText("Commit message");

  expect(document.activeElement).not.toBe(commitMessage);
  view.rerender(<RepositoryPanel {...props} loading={false} />);
  expect(document.activeElement).toBe(commitMessage);
});

it("distinguishes a repository read error from a non-Git folder", () => {
  const baseProps = {
    projectName: "Project",
    selectedPath: null,
    selectedDiff: null,
    loading: false,
    busy: false,
    notice: null,
    actionRequest: null,
    onRefresh: vi.fn(),
    onSelectPath: vi.fn(),
    onCommit: vi.fn().mockResolvedValue(true),
    onPull: vi.fn().mockResolvedValue(true),
    onPush: vi.fn().mockResolvedValue(true),
  };
  const view = render(
    <RepositoryPanel {...baseProps} status={null} error="Git status failed" />,
  );

  expect(screen.getByRole("alert").textContent).toContain("Git status failed");
  expect(screen.queryByText("Git is not enabled for this folder")).toBeNull();

  view.rerender(
    <RepositoryPanel
      {...baseProps}
      status={{ ...status, workspaceKind: "folder", changes: [] }}
      error={null}
    />,
  );
  expect(screen.getByText("Git is not enabled for this folder")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});
