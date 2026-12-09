import { describe, expect, it } from "vitest";
import {
  initialWorkspaceNavigationState,
  pushWorkspaceNavigationEntry,
  toggleWorkspaceDestination,
} from "./workspace-navigation";

describe("workspace navigation history", () => {
  it("deduplicates the current destination", () => {
    const entry = {
      projectId: "project-1",
      sessionId: "session-1",
      screen: "workspace" as const,
    };
    const state = pushWorkspaceNavigationEntry(
      initialWorkspaceNavigationState,
      entry,
    );

    expect(pushWorkspaceNavigationEntry(state, entry)).toBe(state);
  });

  it("drops forward destinations after branching", () => {
    const workspace = {
      projectId: "project-1",
      sessionId: "session-1",
      screen: "workspace" as const,
    };
    const setup = { ...workspace, screen: "project-setup" as const };
    const settings = { ...workspace, screen: "settings" as const };
    let state = pushWorkspaceNavigationEntry(
      initialWorkspaceNavigationState,
      workspace,
    );
    state = pushWorkspaceNavigationEntry(state, setup);
    state = { ...state, index: 0 };
    state = pushWorkspaceNavigationEntry(state, settings);

    expect(state.entries).toEqual([workspace, settings]);
    expect(state.index).toBe(1);
  });

  it("opens a different destination and returns from the active destination", () => {
    expect(toggleWorkspaceDestination("workspace", "scheduler")).toBe(
      "scheduler",
    );
    expect(toggleWorkspaceDestination("workflow", "scheduler")).toBe(
      "scheduler",
    );
    expect(toggleWorkspaceDestination("scheduler", "scheduler")).toBe(
      "workspace",
    );
  });
});
