export type WorkspaceScreen =
  "workspace" | "project-setup" | "settings" | "workflow" | "scheduler";

export type WorkspaceDestination = Exclude<WorkspaceScreen, "workspace">;

export interface WorkspaceNavigationEntry {
  projectId: string | null;
  sessionId: string | null;
  screen: WorkspaceScreen;
}

export interface WorkspaceNavigationState {
  entries: WorkspaceNavigationEntry[];
  index: number;
}

export const initialWorkspaceNavigationState: WorkspaceNavigationState = {
  entries: [],
  index: -1,
};

export function sameWorkspaceNavigationEntry(
  left: WorkspaceNavigationEntry,
  right: WorkspaceNavigationEntry,
) {
  return (
    left.projectId === right.projectId &&
    left.sessionId === right.sessionId &&
    left.screen === right.screen
  );
}

export function pushWorkspaceNavigationEntry(
  state: WorkspaceNavigationState,
  entry: WorkspaceNavigationEntry,
): WorkspaceNavigationState {
  const current = state.entries[state.index];
  if (current && sameWorkspaceNavigationEntry(current, entry)) return state;

  const entries = [...state.entries.slice(0, state.index + 1), entry].slice(
    -50,
  );
  return { entries, index: entries.length - 1 };
}

export function toggleWorkspaceDestination(
  current: WorkspaceScreen,
  destination: WorkspaceDestination,
): WorkspaceScreen {
  return current === destination ? "workspace" : destination;
}
