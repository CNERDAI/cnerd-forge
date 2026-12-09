import type { CommandPaletteItem } from "./command-palette";

export type WorkspaceMode = "manager" | "advanced";
export type ManagerView = "agents" | "library" | "groups" | "projects";

export function isWorkspaceMode(value: unknown): value is WorkspaceMode {
  return value === "manager" || value === "advanced";
}

export function isManagerSetting(view: string) {
  return [
    "runtime-providers",
    "machine-permissions",
    "detached-projects",
    "appearance",
    "help-about",
  ].includes(view);
}

export function managerCommands(items: CommandPaletteItem[]) {
  return items.filter(
    (item) =>
      item.id.startsWith("manager.") ||
      item.id.startsWith("project.") ||
      [
        "navigation.settings",
        "settings.permissions",
        "settings.providers",
        "settings.appearance",
        "settings.help-about",
        "settings.detached-projects",
        "action.refresh",
      ].includes(item.id),
  );
}
