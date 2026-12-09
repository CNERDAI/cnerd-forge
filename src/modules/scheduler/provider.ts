import { listen } from "@tauri-apps/api/event";

const SCHEDULER_EVENT = "scheduler://changed";

export const schedulerProvider = {
  subscribe: (onChanged: (error?: string) => void) =>
    listen<{ error?: string }>(SCHEDULER_EVENT, (event) =>
      onChanged(event.payload?.error),
    ),
};
