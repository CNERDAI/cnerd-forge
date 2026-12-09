import { CircleAlert } from "lucide-react";

export type SessionActivityState =
  "working" | "ready" | "awaiting_approval" | "stopped" | "failed";

export function SessionActivityIndicator({
  state,
  compact = false,
}: {
  state: SessionActivityState;
  compact?: boolean;
}) {
  const label =
    state === "working"
      ? "Session working"
      : state === "ready"
        ? "Session ready"
        : state === "awaiting_approval"
          ? "Session awaiting approval"
          : state === "failed"
            ? "Session stopped with an error"
            : "Session stopped";
  return (
    <span
      className={`session-activity-indicator is-${state}${compact ? " is-compact" : ""}`}
      role="img"
      aria-label={label}
      title={label}
    >
      {state === "working" ? (
        <span className="session-activity-bars" aria-hidden="true">
          <i />
          <i />
          <i />
        </span>
      ) : state === "awaiting_approval" ? (
        <CircleAlert size={compact ? 11 : 13} aria-hidden="true" />
      ) : (
        <span className="session-activity-static" aria-hidden="true" />
      )}
    </span>
  );
}
