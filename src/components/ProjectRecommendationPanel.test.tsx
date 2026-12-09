// @vitest-environment jsdom

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type {
  ProjectAssetRecommendation,
  ProjectRecommendationReport,
} from "../modules/core/types";
import { ProjectRecommendationPanel } from "./ProjectRecommendationPanel";

afterEach(cleanup);

function item(
  id: string,
  name: string,
  capability = "frontend-development",
): ProjectAssetRecommendation {
  return {
    id,
    kind: "skill",
    candidateId: id,
    name,
    description: `Provides ${capability}.`,
    sourceKind: "bundled",
    sourcePath: null,
    fingerprint: `${id}-fingerprint`,
    score: 200,
    matchClass: "direct",
    capability,
    reason: `Matches the project's ${capability} need.`,
    evidence: ["Saved project purpose"],
    ruleId: "fixture",
    sourceRevision: null,
  };
}

function report(
  overrides: Partial<ProjectRecommendationReport> = {},
): ProjectRecommendationReport {
  return {
    reportId: "report-1",
    projectId: "project-1",
    scannedAt: "2026-09-09T12:00:00Z",
    projectFingerprint: "1234567890abcdef",
    scanRoots: [],
    warnings: [],
    truncated: false,
    skills: [item("frontend", "Frontend")],
    agents: [],
    generalPractices: [
      item("understand-first", "Understand First", "general-practice"),
    ],
    excluded: [],
    context: {
      purpose: "Build the application interface",
      activity: "software-development",
      domain: "",
      capabilities: ["frontend-development"],
      requestedOutputs: [],
      excludedCapabilities: [],
      provenance: "user-confirmed",
      status: "ready",
      evidence: ["Saved project purpose"],
    },
    status: "ready",
    ruleVersion: "fixture-v1",
    ...overrides,
  };
}

function renderPanel(
  options: {
    report?: ProjectRecommendationReport | null;
    error?: string | null;
    onRefresh?: () => Promise<unknown>;
    onAdd?: (item: ProjectAssetRecommendation) => Promise<unknown>;
  } = {},
) {
  return render(
    <ProjectRecommendationPanel
      kind="skill"
      projectId="project-1"
      projectName="Fixture"
      report={options.report === undefined ? report() : options.report}
      busy={false}
      error={options.error ?? null}
      onRefresh={options.onRefresh ?? vi.fn().mockResolvedValue(report())}
      onAdd={options.onAdd ?? vi.fn().mockResolvedValue(undefined)}
      onSavePreferences={vi.fn().mockResolvedValue(undefined)}
      onClearPreferences={vi.fn().mockResolvedValue(undefined)}
    />,
  );
}

describe("ProjectRecommendationPanel", () => {
  it("attempts the automatic scan once after an initial failure", async () => {
    const onRefresh = vi.fn().mockRejectedValue(new Error("scan failed"));
    const view = renderPanel({ report: null, onRefresh });
    await waitFor(() => expect(onRefresh).toHaveBeenCalledTimes(1));
    view.rerender(
      <ProjectRecommendationPanel
        kind="skill"
        projectId="project-1"
        projectName="Fixture"
        report={null}
        busy={false}
        error="scan failed"
        onRefresh={onRefresh}
        onAdd={vi.fn()}
        onSavePreferences={vi.fn()}
        onClearPreferences={vi.fn()}
      />,
    );
    await Promise.resolve();
    expect(onRefresh).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Retry" })).toBeTruthy();
  });

  it("marks previous results stale and disables their selection", () => {
    renderPanel({ error: "The rescan failed." });
    expect(screen.getByText(/Previous results are stale/)).toBeTruthy();
    expect(
      (
        screen.getByRole("checkbox", {
          name: "Select Frontend",
        }) as HTMLInputElement
      ).disabled,
    ).toBe(true);
  });

  it("keeps general practices outside Select recommended", () => {
    renderPanel();
    fireEvent.click(screen.getByRole("button", { name: "Select recommended" }));
    expect(
      (
        screen.getByRole("checkbox", {
          name: "Select Frontend",
        }) as HTMLInputElement
      ).checked,
    ).toBe(true);
    expect(
      (
        screen.getByRole("checkbox", {
          name: "Select Understand First",
        }) as HTMLInputElement
      ).checked,
    ).toBe(false);
  });

  it("retains exact failed rows and reports refresh failure separately", async () => {
    const first = item("first", "First");
    const second = item("second", "Second");
    const onAdd = vi.fn(async (candidate: ProjectAssetRecommendation) => {
      if (candidate.id === "second") throw new Error("source changed");
    });
    const onRefresh = vi
      .fn()
      .mockRejectedValue(new Error("inventory unavailable"));
    renderPanel({
      report: report({ skills: [first, second], generalPractices: [] }),
      onAdd,
      onRefresh,
    });
    fireEvent.click(screen.getByRole("button", { name: "Select recommended" }));
    fireEvent.click(screen.getByRole("button", { name: "Add selected (2)" }));
    await waitFor(() => expect(onAdd).toHaveBeenCalledTimes(2));
    expect(await screen.findByText(/1 added\. 1 failed/)).toBeTruthy();
    expect(screen.getByText(/Inventory refresh failed/)).toBeTruthy();
    expect(
      (
        screen.getByRole("checkbox", {
          name: "Select First",
        }) as HTMLInputElement
      ).checked,
    ).toBe(false);
    expect(
      (
        screen.getByRole("checkbox", {
          name: "Select Second",
        }) as HTMLInputElement
      ).checked,
    ).toBe(true);
  });
});
