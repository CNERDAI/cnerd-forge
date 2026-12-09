// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { RuntimeCapacityDialog } from "./RuntimeCapacityDialog";

afterEach(cleanup);

const projects = [
  {
    id: "project-a",
    name: "Project A",
    workspacePath: "/tmp/project-a",
    workspaceKind: "git",
    branch: "main",
    isDirty: false,
    createdAt: "2026-08-28T09:00:00Z",
    updatedAt: "2026-08-28T09:00:00Z",
    defaultProviderId: "codex",
  },
  {
    id: "project-b",
    name: "Project B",
    workspacePath: "/tmp/project-b",
    workspaceKind: "git",
    branch: "main",
    isDirty: false,
    createdAt: "2026-08-28T09:00:00Z",
    updatedAt: "2026-08-28T09:00:00Z",
    defaultProviderId: "codex",
  },
];

const capacity = {
  maxLiveSessions: 2,
  liveSessions: [
    {
      sessionId: "session-a",
      projectId: "project-a",
      providerId: "codex",
      state: "ready",
      activeRunId: null,
      lastActivityAt: "2026-08-28T10:00:00Z",
    },
    {
      sessionId: "session-b",
      projectId: "project-b",
      providerId: "codex",
      state: "working",
      activeRunId: "run-b",
      lastActivityAt: "2026-08-28T10:01:00Z",
    },
  ],
};

describe("RuntimeCapacityDialog", () => {
  it("allows closing idle sessions and viewing busy sessions", () => {
    const onCloseSession = vi.fn();
    const onViewSession = vi.fn();
    render(
      <RuntimeCapacityDialog
        open
        capacity={capacity}
        projects={projects}
        targetLimit={null}
        busySessionId={null}
        error={null}
        onClose={vi.fn()}
        onCloseSession={onCloseSession}
        onViewSession={onViewSession}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Close Session" }));
    expect(onCloseSession).toHaveBeenCalledWith(capacity.liveSessions[0]);
    fireEvent.click(screen.getByRole("button", { name: "View Session" }));
    expect(onViewSession).toHaveBeenCalledWith(capacity.liveSessions[1]);
  });

  it("explains how many sessions must close before lowering the limit", () => {
    render(
      <RuntimeCapacityDialog
        open
        capacity={capacity}
        projects={projects}
        targetLimit={1}
        busySessionId={null}
        error={null}
        onClose={vi.fn()}
        onCloseSession={vi.fn()}
        onViewSession={vi.fn()}
      />,
    );

    expect(
      screen.getByText(
        "Close 1 idle session before the new limit can be saved.",
      ),
    ).toBeTruthy();
  });
});
