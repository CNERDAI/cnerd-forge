// @vitest-environment jsdom
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { TeamRunDialog } from "./TeamRunDialog";

it("explains the unavailable capability and cannot dispatch a native team", () => {
  const start = vi.fn().mockResolvedValue(true);
  render(
    <TeamRunDialog
      projectName="Fixture"
      agents={[]}
      busy={false}
      error={null}
      onClose={vi.fn()}
      onStart={start}
    />,
  );
  const launch = screen.getByRole("button", { name: "Start collaboration" });
  expect((launch as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(launch);
  expect(start).not.toHaveBeenCalled();
  expect(screen.getByText(/Use supervised Discussions/)).toBeTruthy();
});
