import { ArrowDownToLine, ArrowUpToLine, History } from "lucide-react";
import { type ReactNode } from "react";
import type {
  AgentNode,
  HandoffEnvelope,
  RunState,
} from "../modules/core/types";

export type ConversationMinimapTarget = "top" | "bottom" | `turn:${string}`;

export interface ConversationMinimapTurn {
  runId: string;
  prompt: string;
  startedAt: string;
  runState: RunState;
  agents: AgentNode[];
  handoffs: HandoffEnvelope[];
}

interface ConversationMinimapProps {
  turns: ConversationMinimapTurn[];
  sessionName: string;
  sessionRole: string;
  activeTarget: ConversationMinimapTarget;
  hasEarlierTurns: boolean;
  historyBusy: boolean;
  onLoadEarlierTurns: () => void;
  onSelect: (target: ConversationMinimapTarget) => void;
}

function conversationTurnTarget(runId: string): ConversationMinimapTarget {
  return `turn:${runId}`;
}

export function ConversationMinimap({
  turns,
  sessionName,
  sessionRole,
  activeTarget,
  hasEarlierTurns,
  historyBusy,
  onLoadEarlierTurns,
  onSelect,
}: ConversationMinimapProps) {
  if (turns.length === 0) return null;

  return (
    <nav className="conversation-minimap" aria-label="Conversation minimap">
      <MinimapEndpoint
        active={activeTarget === "top"}
        label="Jump to top of conversation"
        title="Top"
        detail="First loaded conversation turn"
        onClick={() => onSelect("top")}
      >
        <ArrowUpToLine size={13} aria-hidden="true" />
      </MinimapEndpoint>

      {hasEarlierTurns && (
        <button
          className="conversation-minimap-control is-history"
          type="button"
          disabled={historyBusy}
          aria-label="Load earlier conversation turns"
          onClick={onLoadEarlierTurns}
        >
          <History size={12} aria-hidden="true" />
          <MinimapTooltip
            title={historyBusy ? "Loading earlier turns…" : "Earlier turns"}
            detail="Load the conversation before the first visible prompt"
          />
        </button>
      )}

      <div className="conversation-minimap-turns">
        {turns.map((turn, index) => {
          const target = conversationTurnTarget(turn.runId);
          const presentation = describeTurn(turn, sessionName, sessionRole);
          return (
            <button
              key={turn.runId}
              className={`conversation-minimap-turn${
                presentation.collaboration ? " is-collaboration" : ""
              }${activeTarget === target ? " is-active" : ""}`}
              type="button"
              aria-current={activeTarget === target ? "location" : undefined}
              aria-label={`Jump to prompt ${index + 1}: ${promptSummary(turn.prompt)}`}
              onClick={() => onSelect(target)}
            >
              <span className="conversation-minimap-line" aria-hidden="true" />
              <MinimapTooltip
                title={presentation.title}
                detail={promptSummary(turn.prompt, 120)}
                meta={`${index + 1} of ${turns.length} · ${runStateLabel(turn.runState)}`}
                agents={presentation.agents}
              />
            </button>
          );
        })}
      </div>

      <MinimapEndpoint
        active={activeTarget === "bottom"}
        label="Jump to bottom of conversation"
        title="Bottom"
        detail="Newest conversation turn and composer"
        onClick={() => onSelect("bottom")}
      >
        <ArrowDownToLine size={13} aria-hidden="true" />
      </MinimapEndpoint>
    </nav>
  );
}

function MinimapEndpoint({
  active,
  className = "",
  label,
  title,
  detail,
  onClick,
  children,
}: {
  active: boolean;
  className?: string;
  label: string;
  title: string;
  detail: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      className={`conversation-minimap-control ${className}${
        active ? " is-active" : ""
      }`}
      type="button"
      aria-label={label}
      aria-current={active ? "location" : undefined}
      onClick={onClick}
    >
      {children}
      <MinimapTooltip title={title} detail={detail} />
    </button>
  );
}

function MinimapTooltip({
  title,
  detail,
  meta,
  agents,
}: {
  title: string;
  detail: string;
  meta?: string;
  agents?: string;
}) {
  return (
    <span className="conversation-minimap-tooltip" role="tooltip">
      <strong>{title}</strong>
      {agents && <span className="conversation-minimap-agents">{agents}</span>}
      <span>{detail}</span>
      {meta && <small>{meta}</small>}
    </span>
  );
}

function describeTurn(
  turn: ConversationMinimapTurn,
  sessionName: string,
  sessionRole: string,
) {
  const agentNames = Array.from(
    new Set(turn.agents.map((agent) => agent.name.trim()).filter(Boolean)),
  );
  const collaboration = turn.handoffs.length > 0 || agentNames.length > 0;
  if (collaboration) {
    return {
      collaboration: true,
      title:
        turn.handoffs.length > 0
          ? "Agent-to-agent collaboration"
          : "Team collaboration",
      agents:
        agentNames.length > 0
          ? agentNames.slice(0, 3).join(" ↔ ")
          : "Agent handoff recorded",
    };
  }

  return {
    collaboration: false,
    title: sessionTypeLabel(sessionName, sessionRole),
    agents: undefined,
  };
}

function sessionTypeLabel(name: string, role: string) {
  const normalizedRole = role.trim();
  if (!normalizedRole || normalizedRole.startsWith("custom:")) {
    return name.trim() ? `${name.trim()} session` : "General session";
  }
  return `${normalizedRole
    .replace(/[-_]+/g, " ")
    .replace(/\b\w/g, (character) => character.toUpperCase())} session`;
}

function promptSummary(prompt: string, limit = 72) {
  const summary = prompt.replace(/\s+/g, " ").trim() || "Untitled prompt";
  return summary.length > limit
    ? `${summary.slice(0, limit - 1).trimEnd()}…`
    : summary;
}

function runStateLabel(state: RunState) {
  if (state === "idle") return "Ready";
  return state.charAt(0).toUpperCase() + state.slice(1);
}
