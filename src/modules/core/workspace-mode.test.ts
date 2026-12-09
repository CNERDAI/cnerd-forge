import { describe, expect, it } from "vitest";
import {
  isManagerSetting,
  isWorkspaceMode,
  managerCommands,
} from "./workspace-mode";

describe("Manager workspace boundaries", () => {
  it("accepts only the native mode values", () => {
    expect(isWorkspaceMode("manager")).toBe(true);
    expect(isWorkspaceMode("advanced")).toBe(true);
    expect(isWorkspaceMode("normal")).toBe(false);
    expect(isWorkspaceMode(undefined)).toBe(false);
  });

  it("keeps setup and recovery settings available without exposing worktrees", () => {
    expect(isManagerSetting("runtime-providers")).toBe(true);
    expect(isManagerSetting("detached-projects")).toBe(true);
    expect(isManagerSetting("machine-permissions")).toBe(true);
    expect(isManagerSetting("environments")).toBe(false);
    expect(isManagerSetting("command-line")).toBe(false);
  });

  it("removes advanced launch shortcuts but retains projects and explicit mode access", () => {
    const items = [
      "manager.agents",
      "manager.advanced",
      "project.first",
      "navigation.scheduler",
      "navigation.workflow",
      "navigation.workspace",
      "action.start-session",
      "session.previous",
      "environment.worktree",
      "settings.cli",
      "settings.providers",
    ].map((id) => ({
      id,
      label: id,
      keywords: [],
      category: "Navigation",
      onActivate: () => undefined,
    }));
    expect(managerCommands(items).map((item) => item.id)).toEqual([
      "manager.agents",
      "manager.advanced",
      "project.first",
      "settings.providers",
    ]);
  });
});
