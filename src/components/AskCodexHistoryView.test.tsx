// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type {
  AskCodexHistoryEntry,
  AskCodexHistorySummary,
} from "../modules/core/types";
import { AskCodexHistoryView } from "./AskCodexHistoryView";

const summary: AskCodexHistorySummary = {
  id: "history-1",
  projectId: "project-1",
  projectName: "Fixture",
  targetKind: "project-skill",
  targetId: ".agents/skills/common-sense-ui/SKILL.md",
  targetName: "common-sense-ui",
  targetPath: ".agents/skills/common-sense-ui/SKILL.md",
  question: "Make Common Sense UI better at checking responsive layouts.",
  state: "used",
  hasProposal: true,
  sessionId: "session-1",
  runId: "run-1",
  createdAt: "2026-08-27T12:00:00Z",
  updatedAt: "2026-08-27T12:10:00Z",
};

const detail: AskCodexHistoryEntry = {
  ...summary,
  baseName: "common-sense-ui",
  baseDescription: "",
  baseInstructions: "Check desktop layouts.",
  draftFingerprint: "fingerprint",
  proposedName: "common-sense-ui",
  proposedDescription: "Responsive UI review",
  proposedInstructions: "Check desktop and compact layouts.",
  rationale: "Adds a compact-layout verification gate.",
  proposalId: "proposal-1",
  errorSummary: null,
};

afterEach(cleanup);

describe("AskCodexHistoryView", () => {
  it("makes the exact question searchable and opens its saved details", async () => {
    const user = userEvent.setup();
    const onLoadEntry = vi.fn().mockResolvedValue(detail);
    renderHistory({ entries: [summary], onLoadEntry });

    expect(
      screen.getByText(
        "Make Common Sense UI better at checking responsive layouts.",
      ),
    ).toBeTruthy();
    await waitFor(() => expect(onLoadEntry).toHaveBeenCalledWith("history-1"));
    expect(await screen.findByText("Saved proposal")).toBeTruthy();

    await user.type(
      screen.getByRole("searchbox", { name: "Search Ask Codex history" }),
      "unrelated request",
    );
    expect(screen.getByText("No matching questions")).toBeTruthy();
  });

  it("reuses the selected history entry without submitting it automatically", async () => {
    const user = userEvent.setup();
    const onAskAgain = vi.fn().mockResolvedValue(undefined);
    renderHistory({ entries: [summary], onAskAgain });

    await user.click(await screen.findByRole("button", { name: "Ask again" }));
    expect(onAskAgain).toHaveBeenCalledWith(detail);
  });
  it("moves a selected team discussion and preserves errors when a move fails", async () => {
    const user = userEvent.setup();
    const team = { ...summary, targetKind: "agent-team-pack", state: "failed" };
    const entry = { ...detail, ...team, errorSummary: "invalid_json_schema" };
    const onMove = vi
      .fn()
      .mockRejectedValueOnce(new Error("Destination unavailable"))
      .mockResolvedValueOnce({
        ...entry,
        projectId: "project-2",
        projectName: "Legal",
      });
    render(
      <AskCodexHistoryView
        entries={[team]}
        busy={false}
        error={null}
        activeProjectId="project-1"
        destinationProjects={[
          { id: "project-1", name: "Fixture" },
          { id: "project-2", name: "Legal" },
        ]}
        onMove={onMove}
        onRefresh={vi.fn()}
        onLoadEntry={async () => entry}
        onAskAgain={vi.fn()}
        onOpenRun={vi.fn()}
      />,
    );
    await user.click(
      await screen.findByRole("button", { name: "Move to project…" }),
    );
    await user.click(screen.getByRole("button", { name: "Legal" }));
    expect(await screen.findByRole("alert")).toHaveProperty(
      "textContent",
      "Destination unavailable",
    );
    expect(screen.getByText("invalid_json_schema")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Legal" }));
    expect(await screen.findByText("Discussion moved to Legal.")).toBeTruthy();
    expect(onMove).toHaveBeenLastCalledWith(team, "project-2");
  });

  it("moves the dragged entry rather than the currently selected entry", async () => {
    const team = { ...summary, targetKind: "agent-team-pack", state: "failed" };
    const other = { ...team, id: "history-2", question: "Another team" };
    const onMove = vi.fn().mockResolvedValue({
      ...detail,
      ...other,
      projectId: "project-2",
      projectName: "Legal",
    });
    render(
      <AskCodexHistoryView
        entries={[team, other]}
        busy={false}
        error={null}
        activeProjectId="project-1"
        destinationProjects={[{ id: "project-2", name: "Legal" }]}
        onMove={onMove}
        onRefresh={vi.fn()}
        onLoadEntry={async () => ({ ...detail, ...team })}
        onAskAgain={vi.fn()}
        onOpenRun={vi.fn()}
      />,
    );
    const transfer = {
      types: ["application/x-cnerd-history"],
      setData: vi.fn(),
      getData: () => "history-2",
      effectAllowed: "",
      dropEffect: "",
    };
    fireEvent.dragStart(screen.getByRole("button", { name: /Another team/ }), {
      dataTransfer: transfer,
    });
    fireEvent.drop(await screen.findByRole("button", { name: "Legal" }), {
      dataTransfer: transfer,
    });
    await waitFor(() =>
      expect(onMove).toHaveBeenCalledWith(other, "project-2"),
    );
  });
});

function renderHistory({
  entries,
  onLoadEntry = vi.fn().mockResolvedValue(detail),
  onAskAgain = vi.fn().mockResolvedValue(undefined),
}: {
  entries: AskCodexHistorySummary[];
  onLoadEntry?: (historyId: string) => Promise<AskCodexHistoryEntry>;
  onAskAgain?: (entry: AskCodexHistoryEntry) => Promise<void>;
}) {
  return render(
    <AskCodexHistoryView
      entries={entries}
      busy={false}
      error={null}
      activeProjectId="project-1"
      onRefresh={vi.fn().mockResolvedValue(undefined)}
      onLoadEntry={onLoadEntry}
      onAskAgain={onAskAgain}
      onOpenRun={vi.fn().mockResolvedValue(undefined)}
    />,
  );
}
