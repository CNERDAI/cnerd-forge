// @vitest-environment jsdom

import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ProjectAttachmentDialog } from "./ProjectAttachmentDialog";

const skillPreview = {
  workspacePath: "/workspace/XRay Analysis",
  projectKind: "new",
  existingGuidance: [],
  existingAgentCount: 0,
  skills: [],
  guidance: [],
  warnings: [],
  fingerprint: "reviewed",
};
vi.mock("../modules/persistence/backend", () => ({
  backend: { previewPortableSkills: vi.fn(async () => skillPreview) },
}));
afterEach(cleanup);

describe("ProjectAttachmentDialog", () => {
  it("requires one explicit confirmation for the recommended portable record", async () => {
    const onAttach = vi.fn();
    render(
      <ProjectAttachmentDialog
        path="/workspace/XRay Analysis"
        preview={{
          found: false,
          valid: false,
          projectId: null,
          projectName: null,
          relativePath: "CNERD Analysis",
          discussionCount: 0,
          sessionCount: 0,
          lastDiscussionAt: null,
          issues: [],
        }}
        busy={false}
        error={null}
        onCancel={vi.fn()}
        onAttach={onAttach}
      />,
    );

    expect(screen.getByRole("dialog").parentElement?.className).toBe(
      "dialog-backdrop",
    );
    expect(screen.getByRole("dialog").querySelector("footer")?.className).toBe(
      "team-run-actions project-attachment-actions",
    );
    const optIn = screen.getByRole("checkbox", {
      name: /Keep CNERD analysis with this folder/,
    }) as HTMLInputElement;
    expect(optIn.checked).toBe(true);
    expect(
      screen.getByText(/\/workspace\/XRay Analysis\/CNERD Analysis/),
    ).toBeTruthy();
    await waitFor(() =>
      expect(
        (
          screen.getByRole("button", {
            name: "Attach folder",
          }) as HTMLButtonElement
        ).disabled,
      ).toBe(false),
    );
    fireEvent.click(screen.getByRole("button", { name: "Attach folder" }));
    expect(onAttach).toHaveBeenCalledWith(false, true, skillPreview);
  });

  it("restores only a verified record and explains that sessions are historical", async () => {
    const onAttach = vi.fn();
    render(
      <ProjectAttachmentDialog
        path="/workspace/XRay Analysis"
        preview={{
          found: true,
          valid: true,
          projectId: "portable-project",
          projectName: "XRay Analysis",
          relativePath: "CNERD Analysis",
          discussionCount: 2,
          sessionCount: 4,
          lastDiscussionAt: "2026-09-03T14:00:00Z",
          issues: [],
        }}
        busy={false}
        error={null}
        onCancel={vi.fn()}
        onAttach={onAttach}
      />,
    );

    expect(
      screen.getByText(
        /2 verified Discussions · 4 historical participant sessions/,
      ),
    ).toBeTruthy();
    expect(screen.getByText(/not claimed as resumable/)).toBeTruthy();
    await waitFor(() =>
      expect(
        (
          screen.getByRole("button", {
            name: "Restore project",
          }) as HTMLButtonElement
        ).disabled,
      ).toBe(false),
    );
    fireEvent.click(screen.getByRole("button", { name: "Restore project" }));
    expect(onAttach).toHaveBeenCalledWith(true, false, skillPreview);
  });

  it("identifies an invalid record and attaches without restoring or writing", async () => {
    const onAttach = vi.fn();
    render(
      <ProjectAttachmentDialog
        path="/workspace/XRay Analysis"
        preview={{
          found: true,
          valid: false,
          projectId: null,
          projectName: null,
          relativePath: "CNERD Analysis",
          discussionCount: 0,
          sessionCount: 0,
          lastDiscussionAt: null,
          issues: [
            "Portable record file was modified: collaborative-result.md.",
          ],
        }}
        busy={false}
        error={null}
        onCancel={vi.fn()}
        onAttach={onAttach}
      />,
    );

    expect(screen.getByRole("alert").textContent).toContain(
      "will not trust or execute this record",
    );
    expect(screen.getByRole("alert").textContent).toContain("was modified");
    await waitFor(() =>
      expect(
        (
          screen.getByRole("button", {
            name: "Attach folder",
          }) as HTMLButtonElement
        ).disabled,
      ).toBe(false),
    );
    fireEvent.click(screen.getByRole("button", { name: "Attach folder" }));
    expect(onAttach).toHaveBeenCalledWith(false, false, skillPreview);
  });
});
