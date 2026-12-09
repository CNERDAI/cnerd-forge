import { useState } from "react";
import {
  Bot,
  ChevronDown,
  CircleCheck,
  CircleDot,
  CircleX,
  MessageSquareText,
} from "lucide-react";
import type { AgentNode, HandoffEnvelope } from "../modules/core/types";

interface TeamRunPanelProps {
  agents: AgentNode[];
  handoffs: HandoffEnvelope[];
}

export function TeamRunPanel({
  agents = [],
  handoffs = [],
}: TeamRunPanelProps) {
  const [expanded, setExpanded] = useState(true);
  if (agents.length === 0 && handoffs.length === 0) return null;

  return (
    <section className="team-run-panel" aria-labelledby="team-run-heading">
      <div className="team-run-panel-header">
        <button
          type="button"
          className="activity-disclosure"
          onClick={() => setExpanded((current) => !current)}
          aria-expanded={expanded}
        >
          <ChevronDown size={14} aria-hidden="true" />
          <span id="team-run-heading" className="activity-heading-label">
            Team Run
          </span>
          <span className="section-count">{agents.length}</span>
        </button>
        <span className="team-run-policy">
          supervised · read-only specialists
        </span>
      </div>
      {expanded && (
        <div className="team-run-panel-body">
          <div className="team-agent-list">
            {agents.map((agent) => (
              <article className="team-agent-card" key={agent.id}>
                <span className="team-agent-icon">
                  {statusIcon(agent.status)}
                </span>
                <div className="team-agent-copy">
                  <strong>{agent.name}</strong>
                  <span>
                    {agent.role} · {statusLabel(agent.status)}
                    {agent.model ? ` · ${agent.model}` : ""}
                  </span>
                  {agent.lastMessage && <p>{agent.lastMessage}</p>}
                </div>
              </article>
            ))}
          </div>
          {handoffs.length > 0 && (
            <div className="team-handoff-list" aria-label="Agent handoffs">
              {handoffs.slice(-4).map((handoff) => (
                <div className="team-handoff" key={handoff.id}>
                  <MessageSquareText size={13} aria-hidden="true" />
                  <span>
                    <strong>{handoff.purpose}</strong> · {handoff.summary}
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  );
}

function statusIcon(status: AgentNode["status"]) {
  if (status === "completed") return <CircleCheck size={15} />;
  if (["errored", "interrupted", "not_found"].includes(status)) {
    return <CircleX size={15} />;
  }
  return status === "running" ? <Bot size={15} /> : <CircleDot size={15} />;
}

function statusLabel(status: AgentNode["status"]): string {
  return status.replace(/_/g, " ");
}
