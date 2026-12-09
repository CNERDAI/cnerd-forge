// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import type { Project } from "../modules/core/types";
import { TerminalPanel } from "./TerminalPanel";

const fixture = vi.hoisted(() => ({
  listeners: new Map<
    string,
    (event: { payload: { sessionId: string; data?: string } }) => void
  >(),
  start: vi.fn(),
  stop: vi.fn().mockResolvedValue(undefined),
  writes: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name, callback) => {
    fixture.listeners.set(name, callback);
    return () => fixture.listeners.delete(name);
  }),
}));
vi.mock("../modules/persistence/backend", () => ({
  backend: {
    startProjectTerminal: fixture.start,
    stopProjectTerminal: fixture.stop,
    resizeProjectTerminal: vi.fn().mockResolvedValue(undefined),
    writeProjectTerminal: vi.fn(),
  },
  errorMessage: String,
}));
vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    rows = 24;
    cols = 80;
    loadAddon() {}
    open() {}
    focus() {}
    clear() {}
    dispose() {}
    writeln() {}
    write = fixture.writes;
    onData() {
      return { dispose() {} };
    }
  },
}));
vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    fit() {}
  },
}));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  fixture.listeners.clear();
});
it("retains output and exit received before the native start response", async () => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  let resolve!: (value: { id: string }) => void;
  fixture.start.mockReturnValueOnce(
    new Promise((complete) => {
      resolve = complete;
    }),
  );
  render(
    <TerminalPanel
      project={
        {
          id: "project",
          name: "Fixture",
          workspacePath: "/tmp/fixture",
        } as Project
      }
      onClose={vi.fn()}
    />,
  );
  await waitFor(() => expect(fixture.start).toHaveBeenCalled());
  await act(async () => {
    fixture.listeners.get("terminal://output")?.({
      payload: { sessionId: "fast-exit", data: "日本語" },
    });
    fixture.listeners.get("terminal://exit")?.({
      payload: { sessionId: "fast-exit" },
    });
    resolve({ id: "fast-exit" });
  });
  expect(await screen.findByText("exited")).toBeTruthy();
  expect(fixture.writes).toHaveBeenCalledWith("日本語");
  expect(screen.queryByText("ready")).toBeNull();
});
