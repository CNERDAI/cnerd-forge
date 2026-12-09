// @vitest-environment jsdom
import { render, screen, waitFor, cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, it, expect, vi } from "vitest";
import { ClientOnboarding } from "./ClientOnboarding";
const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
}));
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute("open");
    this.dispatchEvent(new Event("close"));
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) =>
    command === "read_client_onboarding_brief"
      ? "Fictional coffee shop; planning only."
      : null,
  );
});
afterEach(cleanup);
describe("automatic client onboarding", () => {
  it("starts from one brief and displays authoritative readiness without approval", async () => {
    const user = userEvent.setup();
    render(<ClientOnboarding projectId="p" projectName="Client" />);
    await user.click(screen.getByRole("button", { name: "Client onboarding" }));
    await waitFor(() =>
      expect(
        (screen.getByLabelText("Client brief") as HTMLTextAreaElement).value,
      ).toBe("Fictional coffee shop; planning only."),
    );
    const result = {
      id: "r",
      state: "ready-for-review",
      phase: "Human decision",
      directory: "/client/onboarding/runs/r",
      calls: 3,
      observedTokens: 4000,
      decision: "# Plan\nHuman acceptance pending.",
      error: null,
    };
    invoke.mockImplementation(async (command: string) =>
      command === "start_client_onboarding" ||
      command === "get_client_onboarding"
        ? result
        : null,
    );
    await user.click(screen.getByRole("button", { name: "Start onboarding" }));
    expect(invoke).toHaveBeenCalledWith("start_client_onboarding", {
      projectId: "p",
      brief: "Fictional coffee shop; planning only.",
    });
    await screen.findByText("Ready for your plan review");
    expect(screen.getByText("Human acceptance pending.")).toBeTruthy();
  });
  it("restores a running workflow and sends cancellation", async () => {
    invoke.mockImplementation(async (command: string) =>
      command === "get_client_onboarding"
        ? {
            id: "r",
            state: "running",
            phase: "Independent review 1.1",
            directory: "/client/run",
            calls: 2,
            observedTokens: 2000,
            decision: "",
            error: null,
          }
        : command === "read_client_onboarding_brief"
          ? "fixture brief"
          : "",
    );
    const user = userEvent.setup();
    render(<ClientOnboarding projectId="p" projectName="Client" />);
    await user.click(screen.getByRole("button", { name: "Client onboarding" }));
    await user.click(
      await screen.findByRole("button", { name: "Cancel onboarding" }),
    );
    expect(invoke).toHaveBeenCalledWith("cancel_client_onboarding", {
      projectId: "p",
    });
  });
  it("shows backend failures instead of a success page", async () => {
    const user = userEvent.setup();
    render(<ClientOnboarding projectId="p" projectName="Client" />);
    await user.click(screen.getByRole("button", { name: "Client onboarding" }));
    await waitFor(() =>
      expect(
        (screen.getByLabelText("Client brief") as HTMLTextAreaElement).value,
      ).toBe("Fictional coffee shop; planning only."),
    );
    invoke.mockImplementation(async (command: string) => {
      if (command === "start_client_onboarding")
        throw new Error("CLI capability unavailable");
      return null;
    });
    await user.click(screen.getByRole("button", { name: "Start onboarding" }));
    await screen.findByRole("alert");
    expect(screen.queryByText("Ready for your plan review")).toBeNull();
  });
});
