// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { QualityPanel } from "./QualityPanel";
import type { QualityTask } from "../modules/core/quality";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const task: QualityTask = {
  id: "q1",
  projectId: "p",
  environmentId: "e",
  sessionId: "s",
  objective: "Review a fixture",
  profile: "software",
  profileReason: "Behavior change",
  stage: null,
  policyVersion: "forge-quality/1",
  revision: 1,
  state: "needs_verification",
  requirements: [
    { id: "outcome", label: "Outcome observed", review: false },
    { id: "review", label: "Independent review", review: true },
  ],
  evidence: [],
  findings: [],
  runIds: ["r"],
  correctionCount: 0,
  retryLimit: 3,
  acceptedRevision: null,
  evaluationConfiguration: "",
  closed: false,
  imported: false,
  createdAt: "now",
  updatedAt: "now",
  blockers: ["Required: Outcome observed"],
};
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});
it("keeps acceptance disabled for a finished but unverified task and labels observation controls", async () => {
  vi.mocked(invoke).mockResolvedValue(task);
  render(<QualityPanel runId="r" />);
  await screen.findByText("needs verification · revision 1");
  fireEvent.click(screen.getByText("Verify, review or decide"));
  const note = screen.getByLabelText("Observation or decision reason");
  fireEvent.change(note, { target: { value: "I inspected this result" } });
  expect(
    (
      screen.getByRole("button", {
        name: "Accept deliverable",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
  fireEvent.change(screen.getByLabelText("Check"), {
    target: { value: "review" },
  });
  expect(
    screen.getByRole("button", { name: "Record independent review" }),
  ).toBeTruthy();
});
it("preserves a pending human observation while native evidence refreshes", async () => {
  vi.mocked(invoke).mockResolvedValue(task);
  const view = render(<QualityPanel runId="r" refreshKey={1} />);
  await screen.findByText("needs verification · revision 1");
  fireEvent.click(screen.getByText("Verify, review or decide"));
  fireEvent.change(screen.getByLabelText("Observation or decision reason"), {
    target: { value: "Observed keyboard navigation" },
  });
  view.rerender(<QualityPanel runId="r" refreshKey={2} />);
  await waitFor(() =>
    expect(
      (
        screen.getByLabelText(
          "Observation or decision reason",
        ) as HTMLTextAreaElement
      ).value,
    ).toBe("Observed keyboard navigation"),
  );
});
it("does not fabricate acceptance when native confirmation is cancelled", async () => {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "quality_for_run")
      return { ...task, state: "ready_for_acceptance", blockers: [] };
    throw new Error("Quality decision cancelled; no change recorded");
  });
  render(<QualityPanel runId="r" />);
  await screen.findByText("ready for acceptance · revision 1");
  fireEvent.click(screen.getByText("Verify, review or decide"));
  fireEvent.change(screen.getByLabelText("Observation or decision reason"), {
    target: { value: "I reviewed all requirements" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Accept deliverable" }));
  await screen.findByRole("alert");
  expect(screen.getByText("ready for acceptance · revision 1")).toBeTruthy();
});
it("keeps legacy results visibly unassessed", async () => {
  vi.mocked(invoke).mockResolvedValue(null);
  render(<QualityPanel runId="legacy" />);
  await screen.findByText("Legacy — quality not assessed.");
  expect(
    screen.queryByRole("button", { name: "Accept deliverable" }),
  ).toBeNull();
});
