import { ExternalWebLink } from "./ExternalWebLink";
import { isWebUrl } from "../modules/core/web-url";
import { useEffect, useId, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  ArrowRight,
  Bot,
  Check,
  ChevronDown,
  CircleStop,
  Clock3,
  Globe2,
  Image as ImageIcon,
  Minimize2,
  Play,
  ShieldAlert,
  TerminalSquare,
  Users,
  X,
} from "lucide-react";
import type {
  ActivityEntry,
  NormalizedAgentEvent,
  ResearchSource,
  RunState,
} from "../modules/core/types";
import { shortDate } from "../modules/core/format";

interface ActivityTimelineProps {
  activities: ActivityEntry[];
  startedAt?: string;
  endedAt?: string | null;
  runState?: RunState;
}

interface ActivityPresentation {
  title: string;
  detail?: string;
  detailIsCode?: boolean;
  tone: string;
  icon: ReactNode;
  sources?: ResearchSource[];
}

export function ActivityTimeline({
  activities,
  startedAt,
  endedAt,
  runState = "idle",
}: ActivityTimelineProps) {
  const [expanded, setExpanded] = useState(false);
  const id = useId();
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (runState !== "running") return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [runState]);
  const start = Date.parse(
    startedAt ||
      activities.find((entry) => entry.event.type === "run.started")
        ?.timestamp ||
      "",
  );
  const end =
    runState === "running"
      ? now
      : Date.parse(
          endedAt ||
            [...activities]
              .reverse()
              .find(
                (entry) =>
                  entry.event.type === "run.completed" ||
                  entry.event.type === "run.failed",
              )?.timestamp ||
            "",
        );
  const duration =
    Number.isFinite(start) && Number.isFinite(end) && end >= start
      ? formatWorkDuration(end - start)
      : null;
  const label =
    runState === "running"
      ? `Working${duration ? ` for ${duration}` : "…"}`
      : duration
        ? `Worked for ${duration}`
        : "Activity";
  const outcome =
    runState === "failed"
      ? "Failed"
      : runState === "cancelled"
        ? "Cancelled"
        : null;

  return (
    <section
      className={`activity-section${expanded ? " is-expanded" : " is-collapsed"}`}
      aria-labelledby={`${id}-heading`}
    >
      <div className="section-title-row">
        <button
          className="activity-disclosure"
          type="button"
          aria-expanded={expanded}
          aria-controls={`${id}-content`}
          onClick={() => setExpanded((current) => !current)}
        >
          <ChevronDown size={14} aria-hidden="true" />
          <span
            id={`${id}-heading`}
            className="activity-heading-label"
            role="heading"
            aria-level={2}
          >
            {label}
          </span>
          {activities.length > 0 && (
            <span className="sr-only">
              {" "}
              · {activities.length} activity events
            </span>
          )}
        </button>
        {outcome && (
          <span className={`activity-outcome is-${runState}`}>{outcome}</span>
        )}
      </div>
      {expanded && (
        <div id={`${id}-content`}>
          {activities.length === 0 ? (
            <div className="activity-empty">
              <Clock3 size={17} aria-hidden="true" />
              Runtime actions will appear here.
            </div>
          ) : (
            <ol className="activity-list">
              {activities.map((entry) => {
                const presentation = describeActivity(entry.event);
                return (
                  <li
                    className={`activity-row ${presentation.tone}`}
                    key={entry.id}
                  >
                    <span className="activity-icon">{presentation.icon}</span>
                    <span className="activity-copy">
                      <span className="activity-title">
                        {presentation.title}
                      </span>
                      {presentation.detail && (
                        <>
                          {presentation.detailIsCode === false ? (
                            <span className="activity-detail is-prose">
                              {presentation.detail}
                            </span>
                          ) : (
                            <code className="activity-detail">
                              {presentation.detail}
                            </code>
                          )}
                        </>
                      )}
                      {presentation.sources &&
                        presentation.sources.length > 0 && (
                          <span
                            className="activity-sources"
                            aria-label="Research sources"
                          >
                            {presentation.sources.map((source) =>
                              isWebUrl(source.url) ? (
                                <ExternalWebLink
                                  key={source.url}
                                  href={source.url}
                                  title={source.url}
                                >
                                  {researchSourceLabel(source)}
                                </ExternalWebLink>
                              ) : (
                                <span key={source.url} title={source.url}>
                                  {researchSourceLabel(source)}
                                </span>
                              ),
                            )}
                          </span>
                        )}
                    </span>
                    <time dateTime={entry.timestamp}>
                      {shortDate(entry.timestamp)}
                    </time>
                  </li>
                );
              })}
            </ol>
          )}
        </div>
      )}
    </section>
  );
}

function describeActivity(event: NormalizedAgentEvent): ActivityPresentation {
  switch (event.type) {
    case "command.started":
      return {
        title: "Command started",
        detail: event.command,
        tone: "is-running",
        icon: <TerminalSquare size={15} />,
      };
    case "command.completed":
      return {
        title:
          event.status === "failed" || (event.exitCode ?? 0) !== 0
            ? "Command failed"
            : "Command completed",
        detail: event.command,
        tone: event.status === "failed" ? "is-danger" : "is-success",
        icon: event.status === "failed" ? <X size={15} /> : <Check size={15} />,
      };
    case "tool.started":
      return {
        title: `${event.toolName} started`,
        detail: event.summary,
        detailIsCode: false,
        tone: "is-running",
        icon: <TerminalSquare size={15} />,
      };
    case "tool.completed":
      return {
        title:
          event.status === "failed"
            ? `${event.toolName ?? "Tool"} blocked or failed`
            : `${event.toolName ?? "Tool"} completed`,
        detail: event.summary,
        detailIsCode: false,
        tone: event.status === "failed" ? "is-danger" : "is-success",
        icon: event.status === "failed" ? <X size={15} /> : <Check size={15} />,
      };
    case "research.started":
      return {
        title:
          event.action === "open"
            ? "Opening web source"
            : event.action === "find"
              ? "Finding on web page"
              : "Searching the web",
        detail: event.query ?? event.url,
        tone: "is-running",
        icon: <Globe2 size={15} />,
      };
    case "research.completed":
      return {
        title:
          event.status === "failed"
            ? "Web research failed"
            : event.action === "open"
              ? "Web source opened"
              : "Web search completed",
        detail: event.query ?? event.url,
        tone: event.status === "failed" ? "is-danger" : "is-success",
        icon: <Globe2 size={15} />,
        sources: event.sources,
      };
    case "approval.required":
      return {
        title: event.approval.title,
        detail: event.approval.command ?? event.approval.summary,
        tone: "is-warning",
        icon: <ShieldAlert size={15} />,
      };
    case "approval.resolved":
      return {
        title:
          event.decision === "accept"
            ? event.automatic
              ? "Approved automatically"
              : "Action approved"
            : event.automatic
              ? "Rejected automatically"
              : "Action rejected",
        detail: event.reason,
        detailIsCode: false,
        tone: event.decision === "accept" ? "is-success" : "is-danger",
        icon:
          event.decision === "accept" ? <Check size={15} /> : <X size={15} />,
      };
    case "approval.auto_refused":
      return {
        title: "Not auto-approved",
        detail: event.reason,
        detailIsCode: false,
        tone: "is-warning",
        icon: <ShieldAlert size={15} />,
      };
    case "run.started":
      return {
        title: "Run started",
        tone: "is-running",
        icon: <Play size={14} />,
      };
    case "image.started":
      return {
        title: "Generating image",
        tone: "is-running",
        icon: <ImageIcon size={15} />,
      };
    case "image.completed":
      return {
        title: "Image generated",
        tone: "is-success",
        icon: <ImageIcon size={15} />,
      };
    case "run.completed":
      return {
        title: event.state === "cancelled" ? "Run cancelled" : "Run completed",
        tone: event.state === "cancelled" ? "is-muted" : "is-success",
        icon:
          event.state === "cancelled" ? (
            <CircleStop size={15} />
          ) : (
            <Check size={15} />
          ),
      };
    case "run.failed":
      return {
        title: "Run failed",
        detail: event.message,
        tone: "is-danger",
        icon: <X size={15} />,
      };
    case "agent.updated":
      return {
        title: `${event.name ?? "Subagent"} ${agentStatusLabel(event.status)}`,
        detail: event.prompt ?? event.role,
        detailIsCode: false,
        tone: event.status === "errored" ? "is-danger" : "is-running",
        icon: <Bot size={15} />,
      };
    case "agent.handoff":
      return {
        title: `Handoff · ${event.purpose}`,
        detail: event.summary,
        detailIsCode: false,
        tone: "is-running",
        icon: <ArrowRight size={15} />,
      };
    case "collaboration.event":
      return {
        title:
          event.eventType === "handoff-delivered"
            ? "Collaboration handoff"
            : event.eventType === "participant-failed"
              ? "Collaboration participant failed"
              : "Collaboration update",
        detail: event.summary,
        detailIsCode: false,
        tone:
          event.status === "failed"
            ? "is-danger"
            : event.status === "completed"
              ? "is-success"
              : event.status === "running"
                ? "is-running"
                : "is-muted",
        icon:
          event.eventType === "handoff-delivered" ? (
            <ArrowRight size={15} />
          ) : event.status === "failed" ? (
            <X size={15} />
          ) : event.status === "completed" ? (
            <Check size={15} />
          ) : (
            <Users size={15} />
          ),
      };
    case "compression.started":
      return {
        title: "Context compaction started",
        tone: "is-running",
        icon: <Minimize2 size={15} />,
      };
    case "compression.completed":
      return {
        title: "Context compaction completed",
        tone: "is-success",
        icon: <Check size={15} />,
      };
    case "compression.failed":
      return {
        title: "Context compaction failed",
        detail: event.message,
        tone: "is-danger",
        icon: <X size={15} />,
      };
    case "system.warning":
      return {
        title:
          event.code === "edit.patch_duplicate_target"
            ? "Edit retry needed"
            : event.code === "context.skills_truncated"
              ? "Skills context shortened"
              : "Runtime warning",
        detail: event.message,
        detailIsCode: false,
        tone: "is-warning",
        icon: <AlertTriangle size={15} />,
      };
    default:
      return {
        title: "Runtime update",
        tone: "is-muted",
        icon: <Clock3 size={15} />,
      };
  }
}

function researchSourceLabel(source: ResearchSource): string {
  if (source.title?.trim()) return source.title.trim();
  try {
    return new URL(source.url).hostname;
  } catch {
    return "Source";
  }
}

function agentStatusLabel(status: string): string {
  switch (status) {
    case "queued":
      return "queued";
    case "running":
      return "started";
    case "waiting":
      return "waiting";
    case "completed":
      return "completed";
    case "interrupted":
      return "interrupted";
    case "errored":
      return "failed";
    default:
      return status.replace(/_/g, " ");
  }
}

function formatWorkDuration(milliseconds: number): string {
  const seconds = Math.floor(milliseconds / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  return hours > 0
    ? `${hours}h ${minutes}m ${seconds % 60}s`
    : minutes > 0
      ? `${minutes}m ${seconds % 60}s`
      : `${seconds}s`;
}
