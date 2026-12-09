// @vitest-environment jsdom

import { afterEach, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { ActivityTimeline } from "./ActivityTimeline";

const backendMocks = vi.hoisted(() => ({
  openWebUrl: vi.fn(async () => undefined),
}));
vi.mock("../modules/persistence/backend", () => ({
  backend: backendMocks,
  errorMessage: (error: unknown) => String(error),
}));

afterEach(cleanup);

it("starts collapsed and reveals the full executed command on demand", () => {
  const command =
    "pnpm exec prettier --write src/components/ActivityTimeline.tsx src/components/Inspector.tsx src/App.css";

  render(
    <ActivityTimeline
      activities={[
        {
          id: "activity-1",
          timestamp: "2026-08-25T18:00:00.000Z",
          event: {
            type: "command.started",
            itemId: "command-1",
            command,
          },
        },
      ]}
    />,
  );

  const disclosure = screen.getByRole("button", { name: /Activity/ });
  expect(disclosure.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByText(command)).toBeNull();

  fireEvent.click(disclosure);

  expect(disclosure.getAttribute("aria-expanded")).toBe("true");
  expect(screen.getByText(command).textContent).toBe(command);
});

it("presents known runtime warnings with plain-language recovery context", () => {
  render(
    <ActivityTimeline
      activities={[
        {
          id: "warning-1",
          timestamp: "2026-08-26T21:19:36.000Z",
          event: {
            type: "system.warning",
            code: "edit.patch_duplicate_target",
            message:
              "Codex rejected an edit because one patch targeted index.html more than once.",
          },
        },
      ]}
    />,
  );

  fireEvent.click(screen.getByRole("button", { name: /Activity/ }));

  expect(screen.getByText("Edit retry needed")).toBeTruthy();
  expect(screen.getByText(/one patch targeted index\.html/).tagName).toBe(
    "SPAN",
  );
});

it("shows research queries and safe source links", () => {
  render(
    <ActivityTimeline
      activities={[
        {
          id: "research-1",
          timestamp: "2026-09-04T12:00:00.000Z",
          event: {
            type: "research.completed",
            itemId: "web-1",
            action: "search",
            query: "latest Tauri release",
            sources: [
              { title: "Tauri releases", url: "https://tauri.app/release/" },
            ],
            status: "completed",
          },
        },
      ]}
    />,
  );

  fireEvent.click(screen.getByRole("button", { name: /Activity/ }));

  expect(screen.getByText("Web search completed")).toBeTruthy();
  expect(screen.getByText("latest Tauri release")).toBeTruthy();
  const source = screen.getByRole("link", { name: "Tauri releases" });
  // No href: the webview's own context menu must have nothing to follow.
  expect(source.hasAttribute("href")).toBe(false);
  expect(source.getAttribute("title")).toBe("https://tauri.app/release/");
  // The webview must not navigate; the native http(s)-only opener does.
  const click = new MouseEvent("click", { bubbles: true, cancelable: true });
  source.dispatchEvent(click);
  expect(click.defaultPrevented).toBe(true);
  expect(backendMocks.openWebUrl).toHaveBeenCalledWith(
    "https://tauri.app/release/",
  );
});

it("keeps each turn collapsed independently with its recorded duration", () => {
  render(
    <>
      <ActivityTimeline
        activities={[]}
        startedAt="2026-09-16T12:00:00Z"
        endedAt="2026-09-16T12:01:40Z"
        runState="completed"
      />
      <ActivityTimeline
        activities={[]}
        startedAt="2026-09-16T12:05:00Z"
        endedAt="2026-09-16T12:05:12Z"
        runState="failed"
      />
    </>,
  );
  const first = screen.getByRole("button", { name: "Worked for 1m 40s" });
  const second = screen.getByRole("button", { name: "Worked for 12s" });
  expect(first.getAttribute("aria-controls")).not.toBe(
    second.getAttribute("aria-controls"),
  );
  fireEvent.click(first);
  expect(first.getAttribute("aria-expanded")).toBe("true");
  expect(second.getAttribute("aria-expanded")).toBe("false");
  expect(screen.getByText("Failed")).toBeTruthy();
});

it("updates elapsed time while running and freezes it at completion", () => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date("2026-09-16T12:00:10Z"));
  try {
    const { rerender } = render(
      <ActivityTimeline
        activities={[]}
        startedAt="2026-09-16T12:00:00Z"
        runState="running"
      />,
    );
    expect(
      screen.getByRole("button", { name: "Working for 10s" }),
    ).toBeTruthy();
    act(() => vi.advanceTimersByTime(2000));
    expect(
      screen.getByRole("button", { name: "Working for 12s" }),
    ).toBeTruthy();
    rerender(
      <ActivityTimeline
        activities={[]}
        startedAt="2026-09-16T12:00:00Z"
        endedAt="2026-09-16T12:00:11Z"
        runState="completed"
      />,
    );
    act(() => vi.advanceTimersByTime(5000));
    expect(screen.getByRole("button", { name: "Worked for 11s" })).toBeTruthy();
  } finally {
    vi.useRealTimers();
  }
});

it("does not invent a duration for missing or invalid saved timestamps", () => {
  render(
    <ActivityTimeline
      activities={[]}
      startedAt="invalid"
      runState="completed"
    />,
  );
  expect(screen.getByRole("button", { name: "Activity" })).toBeTruthy();
});

it("tells automatic approvals and refusals apart from a person's approval", () => {
  render(
    <ActivityTimeline
      activities={[
        {
          id: "activity-auto",
          timestamp: "2026-08-25T18:00:00.000Z",
          event: {
            type: "approval.resolved",
            requestId: 1,
            decision: "accept",
            automatic: true,
            reason: "Reads files inside the workspace.",
          },
        },
        {
          id: "activity-person",
          timestamp: "2026-08-25T18:00:01.000Z",
          event: {
            type: "approval.resolved",
            requestId: 2,
            decision: "accept",
          },
        },
        {
          id: "activity-refused",
          timestamp: "2026-08-25T18:00:02.000Z",
          event: {
            type: "approval.auto_refused",
            requestId: 3,
            reason: "Writes outside the workspace.",
          },
        },
      ]}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: /Activity/ }));

  expect(screen.getByText("Approved automatically")).toBeTruthy();
  expect(screen.getByText("Reads files inside the workspace.")).toBeTruthy();
  expect(screen.getByText("Action approved")).toBeTruthy();
  expect(screen.getByText("Not auto-approved")).toBeTruthy();
  expect(screen.getByText("Writes outside the workspace.")).toBeTruthy();
});
