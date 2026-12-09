import {
  AlertTriangle,
  Bot,
  Check,
  CircleDot,
  Folder,
  Gauge,
  GitBranch,
  LoaderCircle,
  Minimize2,
  ShieldCheck,
} from "lucide-react";
import type {
  AgentSession,
  ConversationCompression,
  Environment,
  Project,
  RunState,
  TokenUsage,
} from "../modules/core/types";
import { shortDate } from "../modules/core/format";
import { compactNumber } from "../modules/telemetry/format";

interface StatusBarProps {
  project: Project | null;
  runState: RunState;
  usage: TokenUsage | null;
  hasLiveSession: boolean;
  hasSession: boolean;
  session: AgentSession | null;
  environment?: Environment | null;
  compression: ConversationCompression | null;
  compactionPending: boolean;
  canCompact: boolean;
  compactDisabledReason: string;
  onCompact: () => void;
}

export function StatusBar({
  project,
  runState,
  usage,
  hasLiveSession,
  hasSession,
  session,
  environment = null,
  compression,
  compactionPending,
  canCompact,
  compactDisabledReason,
  onCompact,
}: StatusBarProps) {
  const compactionActive =
    compactionPending ||
    compression?.state === "requested" ||
    compression?.state === "running";
  const compactTitle = compactionActive
    ? "Codex is compacting this conversation"
    : canCompact
      ? "Compact the live Codex conversation"
      : compactDisabledReason;
  const providerName =
    session?.providerId === "anthropic"
      ? "Claude"
      : session?.providerId === "openai-compatible"
        ? "local model"
        : "Codex";

  return (
    <footer className="status-bar">
      <div className="status-group">
        <span
          className="status-item"
          title={
            hasLiveSession
              ? `A live ${providerName} session is active for this project`
              : "Start an agent session for this project"
          }
        >
          <Bot size={13} />
          {hasLiveSession
            ? `${providerName} session active`
            : "No active session"}
        </span>
        {project && (
          <span className="status-item">
            {project.workspaceKind === "git" ? (
              <GitBranch size={13} />
            ) : (
              <Folder size={13} />
            )}
            {project.workspaceKind === "git" ? project.branch : "Local folder"}
          </span>
        )}
        {session && (
          <span
            className="status-item"
            title={`Requested ${session.requestedSandboxMode ?? session.sandboxMode}; machine ceiling ${session.machinePermissionCeiling ?? session.sandboxMode}; effective ${session.sandboxMode}; ${session.runSeconds / 60} minutes; ${session.toolCallLimit} tool calls`}
          >
            <ShieldCheck size={13} />
            {session.agentProfileName} ·{" "}
            {session.sandboxMode === "read-only"
              ? "read-only"
              : "workspace write"}
          </span>
        )}
        {session && environment && (
          <span className="status-item" title={environment.workspacePath}>
            <GitBranch size={13} />
            {environment.name}
          </span>
        )}
      </div>
      <div className="status-group">
        {hasSession && (
          <>
            <button
              className="status-action"
              type="button"
              onClick={onCompact}
              disabled={!canCompact || compactionActive}
              title={compactTitle}
              aria-label={compactTitle}
            >
              {compactionActive ? (
                <LoaderCircle className="is-spinning" size={13} />
              ) : (
                <Minimize2 size={13} />
              )}
              <span className="compression-action-label">
                {compactionActive ? "Compacting…" : "Compact context"}
              </span>
            </button>
            <CompressionStatus compression={compression} />
          </>
        )}
        <span className={`status-item run-status run-status-${runState}`}>
          <CircleDot size={13} />
          {runStateLabel(runState)}
        </span>
        <span className="status-item">
          <Gauge size={13} />
          {usage
            ? `${compactNumber(usage.inputTokens + usage.outputTokens)} tokens`
            : hasSession
              ? "No usage recorded"
              : "No usage yet"}
        </span>
        <span
          className="status-item app-version"
          aria-label={`Application version ${__APP_VERSION__}`}
          title={`CNerd Forge v${__APP_VERSION__}`}
        >
          v{__APP_VERSION__}
        </span>
      </div>
    </footer>
  );
}

function CompressionStatus({
  compression,
}: {
  compression: ConversationCompression | null;
}) {
  if (compression?.state === "completed") {
    const completedAt = compression.completedAt ?? compression.requestedAt;
    return (
      <span
        className="status-item compression-status is-success"
        aria-live="polite"
        title={`Last context compaction completed ${shortDate(completedAt)}`}
      >
        <Check size={13} />
        Compacted {shortDate(completedAt)}
      </span>
    );
  }
  if (compression?.state === "failed") {
    return (
      <span
        className="status-item compression-status is-danger"
        aria-live="polite"
        title={compression.errorSummary ?? "Context compaction failed"}
      >
        <AlertTriangle size={13} />
        Compaction failed
      </span>
    );
  }
  return null;
}

function runStateLabel(state: RunState): string {
  switch (state) {
    case "running":
      return "Running";
    case "completed":
      return "Completed";
    case "cancelled":
      return "Cancelled";
    case "failed":
      return "Failed";
    default:
      return "Idle";
  }
}
