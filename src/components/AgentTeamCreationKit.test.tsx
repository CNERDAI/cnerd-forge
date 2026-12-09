// @vitest-environment jsdom
import {
  fireEvent,
  render,
  screen,
  cleanup,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AgentTeamCreationKit, TEAM_KIT_URL } from "./AgentTeamCreationKit";
import { backend } from "../modules/persistence/backend";
vi.mock("../modules/persistence/backend", () => ({
  backend: { openExternalUrl: vi.fn() },
  errorMessage: String,
}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});
describe("external team creation", () => {
  it("copies requirements literally and opens the precise guide", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    const onImport = vi.fn();
    render(
      <AgentTeamCreationKit
        requirements="Proposal $& team"
        onRequirementsChange={vi.fn()}
        onImport={onImport}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Copy request" }));
    await screen.findByText("Request copied.");
    expect(writeText.mock.calls[0][0]).toContain("Proposal $& team");
    expect(writeText.mock.calls[0][0]).toContain(TEAM_KIT_URL);
    fireEvent.click(
      screen.getByRole("button", { name: "Copy format instructions" }),
    );
    await screen.findByText("Format instructions copied.");
    expect(writeText.mock.calls[1][0]).toContain("formatVersion: 1");
    fireEvent.click(screen.getByRole("button", { name: "Open GitHub guide" }));
    expect(backend.openExternalUrl).toHaveBeenCalledWith(TEAM_KIT_URL);
    fireEvent.click(
      screen.getByRole("button", { name: "Choose Team Pack JSON" }),
    );
    expect(onImport).toHaveBeenCalledOnce();
  });
  it("keeps the offline instructions selectable after clipboard failure", async () => {
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText: vi.fn().mockRejectedValue(new Error("denied")) },
    });
    render(
      <AgentTeamCreationKit
        requirements=""
        onRequirementsChange={vi.fn()}
        onImport={vi.fn()}
      />,
    );
    expect(
      (
        screen.getByRole("button", {
          name: "Copy request",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    fireEvent.click(
      screen.getByRole("button", { name: "Copy format instructions" }),
    );
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain(
        "Select and copy",
      ),
    );
    expect(screen.getByText("Read format instructions")).toBeTruthy();
  });
});
