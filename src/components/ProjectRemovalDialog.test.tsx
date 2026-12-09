// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { ProjectRemovalDialog } from "./ProjectRemovalDialog";
import type { ProjectStorageSummary } from "../modules/core/types";

const summary: ProjectStorageSummary = {
  project: {
    id: "project-1",
    name: "Fixture Project",
    workspacePath: "/tmp/fixture",
    workspaceKind: "git",
    branch: "main",
    isDirty: false,
    createdAt: "2026-08-28T10:00:00Z",
    updatedAt: "2026-08-28T11:00:00Z",
    defaultProviderId: "codex",
  },
  detachedAt: null,
  sessionCount: 3,
  runCount: 12,
  decisionCount: 2,
  activeScheduleCount: 1,
  estimatedStorageBytes: 1536,
};

afterEach(cleanup);

describe("ProjectRemovalDialog", () => {
  it("presents retention, export, and permanent deletion as separate actions", () => {
    const onDetach = vi.fn();
    const onExportAndDelete = vi.fn();
    render(
      <ProjectRemovalDialog
        summary={summary}
        loading={false}
        busy={false}
        error={null}
        onClose={vi.fn()}
        onDetach={onDetach}
        onExportAndDelete={onExportAndDelete}
        onDelete={vi.fn()}
      />,
    );

    expect(screen.getByText("3")).toBeTruthy();
    expect(screen.getByText("1.5 KB")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Detach Project" }));
    expect(onDetach).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Export & Delete…" }));
    expect(onExportAndDelete).toHaveBeenCalledOnce();
  });

  it("requires the project name but ignores capitalization and outer whitespace", () => {
    const onDelete = vi.fn();
    render(
      <ProjectRemovalDialog
        summary={summary}
        loading={false}
        busy={false}
        error={null}
        onClose={vi.fn()}
        onDetach={vi.fn()}
        onExportAndDelete={vi.fn()}
        onDelete={onDelete}
      />,
    );

    fireEvent.click(
      screen.getByRole("button", { name: "Delete Permanently…" }),
    );
    const confirm = screen.getByRole("button", {
      name: "Delete CNERD Data",
    });
    expect(confirm.hasAttribute("disabled")).toBe(true);
    fireEvent.change(screen.getByLabelText("Project name"), {
      target: { value: "another project" },
    });
    expect(confirm.hasAttribute("disabled")).toBe(true);
    expect(
      screen.getByText("Enter Fixture Project to enable permanent deletion."),
    ).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Project name"), {
      target: { value: "  fixture project  " },
    });
    expect(confirm.hasAttribute("disabled")).toBe(false);
    fireEvent.click(confirm);
    expect(onDelete).toHaveBeenCalledOnce();
  });

  it("does not offer a second detach action for retained projects", () => {
    render(
      <ProjectRemovalDialog
        summary={{ ...summary, detachedAt: "2026-08-28T12:00:00Z" }}
        loading={false}
        busy={false}
        error={null}
        onClose={vi.fn()}
        onDetach={vi.fn()}
        onExportAndDelete={vi.fn()}
        onDelete={vi.fn()}
      />,
    );
    expect(screen.queryByRole("button", { name: "Detach Project" })).toBeNull();
    expect(screen.getByText("Manage stored project data")).toBeTruthy();
  });
});
