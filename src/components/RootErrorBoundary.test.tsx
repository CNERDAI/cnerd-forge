// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { RootErrorBoundary } from "./RootErrorBoundary";

afterEach(cleanup);

function Broken(): never {
  throw new Error("render exploded");
}

it("shows the error and a Reload button instead of a blank window", () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const reload = vi.fn();
  const original = window.location;
  Object.defineProperty(window, "location", {
    configurable: true,
    value: { ...original, reload },
  });
  try {
    render(
      <RootErrorBoundary>
        <Broken />
      </RootErrorBoundary>,
    );
    expect(screen.getByRole("alert").textContent).toContain("render exploded");
    fireEvent.click(screen.getByRole("button", { name: "Reload" }));
    expect(reload).toHaveBeenCalledOnce();
  } finally {
    Object.defineProperty(window, "location", {
      configurable: true,
      value: original,
    });
    vi.restoreAllMocks();
  }
});

it("renders children when nothing fails", () => {
  render(
    <RootErrorBoundary>
      <p>fine</p>
    </RootErrorBoundary>,
  );
  expect(screen.getByText("fine")).toBeTruthy();
});
