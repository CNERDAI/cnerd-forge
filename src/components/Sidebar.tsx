import { profileStorage } from "../modules/core/profile-storage";
import { useEffect, useRef, useState, type CSSProperties } from "react";
import {
  Archive,
  Bot,
  ChevronRight,
  CircleStop,
  Download,
  FileDiff,
  FileText,
  Folder,
  FolderGit2,
  FolderOpen,
  GitCommit,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  SquareTerminal,
  Trash2,
  Upload,
} from "lucide-react";
import type {
  AgentSession,
  DiscussionSummary,
  LiveRuntimeSummary,
  Project,
  RepositoryStatus,
} from "../modules/core/types";
import { shortDateTime } from "../modules/core/format";
import {
  SessionActivityIndicator,
  type SessionActivityState,
} from "./SessionActivityIndicator";

const EMPTY_DISCUSSIONS: DiscussionSummary[] = [];
type ProjectSort = "recent" | "name";

interface ContextMenuState {
  id: string;
  x: number;
  y: number;
}

function storedExpanded(key: string, fallback: boolean) {
  const value = profileStorage.getItem(key);
  return value === null ? fallback : value === "true";
}

function storedProjectSort(): ProjectSort {
  return profileStorage.getItem("cnerd:sidebar-project-sort") === "name"
    ? "name"
    : "recent";
}

function storedExpandedProjectIds(selectedProjectId: string | null) {
  const expanded = new Set<string>();
  const stored = profileStorage.getItem("cnerd:sidebar-expanded-projects");
  if (stored) {
    try {
      const ids = JSON.parse(stored) as unknown;
      if (Array.isArray(ids)) {
        for (const id of ids) {
          if (typeof id === "string") expanded.add(id);
        }
      }
    } catch {
      // Ignore malformed local UI preferences.
    }
  }
  if (selectedProjectId) expanded.add(selectedProjectId);
  return expanded;
}

function clamp(value: number, minimum: number, maximum: number) {
  return Math.min(Math.max(value, minimum), maximum);
}

function ProjectName({ name, revealed }: { name: string; revealed: boolean }) {
  const viewportRef = useRef<HTMLSpanElement>(null);
  const trackRef = useRef<HTMLSpanElement>(null);
  const [overflowDistance, setOverflowDistance] = useState(0);

  useEffect(() => {
    const viewport = viewportRef.current;
    const track = trackRef.current;
    if (!viewport || !track) return;

    const measure = () => {
      setOverflowDistance(
        Math.max(0, Math.ceil(track.scrollWidth - viewport.clientWidth)),
      );
    };
    measure();

    if (typeof ResizeObserver === "undefined") {
      window.addEventListener("resize", measure);
      return () => window.removeEventListener("resize", measure);
    }

    const observer = new ResizeObserver(measure);
    observer.observe(viewport);
    observer.observe(track);
    return () => observer.disconnect();
  }, [name]);

  const overflowing = overflowDistance > 0;
  const style = {
    "--project-name-overflow": `${overflowDistance}px`,
    "--project-name-duration": `${Math.max(1.8, overflowDistance / 28)}s`,
  } as CSSProperties;

  return (
    <span
      ref={viewportRef}
      className={`nav-row-title project-name-viewport${overflowing ? " is-overflowing" : ""}${overflowing && revealed ? " is-revealing" : ""}`}
      data-overflowing={overflowing ? "true" : "false"}
    >
      <span ref={trackRef} className="project-name-track" style={style}>
        {name}
      </span>
    </span>
  );
}

interface SidebarProps {
  projects: Project[];
  selectedProjectId: string | null;
  sessions: AgentSession[];
  discussions?: DiscussionSummary[];
  discussionCatalogStatus?: "loading" | "ready" | "error";
  discussionCatalogError?: string | null;
  selectedSessionId: string | null;
  liveSessionId: string | null;
  liveRuntimes: LiveRuntimeSummary[];
  maxLiveSessions: number;
  sessionWorking: boolean;
  interactionDisabled: boolean;
  sessionActionId: string | null;
  repositoryStatus: RepositoryStatus | null;
  showSidebarRepositoryStatus: boolean;
  onAddProject: () => void;
  onSelectProject: (projectId: string) => void;
  onRevealProject: (projectId: string) => void;
  onOpenProjectTerminal: (projectId: string) => void;
  onOpenProjectRepository: (
    projectId: string,
    action: "view" | "commit" | "pull" | "push",
  ) => void;
  onRemoveProject: (project: Project) => void;
  onSelectSession: (session: AgentSession) => void;
  onReviewDiscussion?: (discussion: DiscussionSummary) => void;
  onViewDiscussionDetails?: (discussion: DiscussionSummary) => void;
  onOpenDiscussionParticipant?: (
    discussion: DiscussionSummary,
    participantId: string,
    sessionId: string | null,
  ) => void;
  onRenameDiscussion?: (
    discussion: DiscussionSummary,
    title: string,
  ) => Promise<void>;
  onRetryDiscussionSave?: (discussion: DiscussionSummary) => void;
  onRetryDiscussions?: () => void;
  onResumeSession: (session: AgentSession) => void;
  onEndSession?: (session: AgentSession) => void;
  onCancelSessionRun?: (session: AgentSession) => void;
  onSetSessionArchived: (session: AgentSession, archived: boolean) => void;
  onMoveSession?: (session: AgentSession, projectId: string) => void;
  onDeleteSession: (session: AgentSession) => void;
}

export function Sidebar({
  projects,
  selectedProjectId,
  sessions,
  discussions = EMPTY_DISCUSSIONS,
  discussionCatalogStatus = "ready",
  discussionCatalogError = null,
  selectedSessionId,
  liveSessionId,
  liveRuntimes,
  maxLiveSessions,
  interactionDisabled,
  sessionActionId,
  sessionWorking,
  repositoryStatus,
  showSidebarRepositoryStatus,
  onAddProject,
  onSelectProject,
  onRevealProject,
  onOpenProjectTerminal,
  onOpenProjectRepository,
  onRemoveProject,
  onSelectSession,
  onReviewDiscussion = () => undefined,
  onViewDiscussionDetails = () => undefined,
  onOpenDiscussionParticipant = () => undefined,
  onRenameDiscussion = async () => undefined,
  onRetryDiscussionSave = () => undefined,
  onRetryDiscussions = () => undefined,
  onResumeSession,
  onEndSession = () => undefined,
  onCancelSessionRun = () => undefined,
  onSetSessionArchived,
  onDeleteSession,
  onMoveSession,
}: SidebarProps) {
  const dragRef = useRef<{
    session: AgentSession;
    x: number;
    y: number;
    active: boolean;
  } | null>(null);
  const suppressClick = useRef(false);
  const [dragTarget, setDragTarget] = useState<string | null>(null);
  const [revealedProjectNameId, setRevealedProjectNameId] = useState<
    string | null
  >(null);
  const [dragLabel, setDragLabel] = useState<{
    x: number;
    y: number;
    name: string;
  } | null>(null);
  useEffect(() => {
    function targetAt(event: PointerEvent) {
      const id = document
        .elementFromPoint(event.clientX, event.clientY)
        ?.closest<HTMLElement>("[data-session-drop-project]")
        ?.dataset.sessionDropProject;
      return projects.find(
        (project) =>
          project.id === id &&
          project.id !== dragRef.current?.session.projectId,
      );
    }
    function move(event: PointerEvent) {
      const drag = dragRef.current;
      if (!drag || interactionDisabled || sessionActionId) return;
      if (
        !drag.active &&
        Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 6
      )
        return;
      drag.active = true;
      suppressClick.current = true;
      event.preventDefault();
      const target = targetAt(event);
      setDragTarget(target?.id ?? null);
      setDragLabel({
        x: event.clientX,
        y: event.clientY,
        name: target ? `Move to ${target.name}` : "Drop on another project",
      });
    }
    function cancel() {
      dragRef.current = null;
      setDragTarget(null);
      setDragLabel(null);
    }
    function drop(event: PointerEvent) {
      const drag = dragRef.current;
      const target = drag?.active ? targetAt(event) : undefined;
      cancel();
      if (drag && target && !interactionDisabled && !sessionActionId) {
        onMoveSession?.(drag.session, target.id);
      }
    }
    function key(event: KeyboardEvent) {
      if (event.key === "Escape") cancel();
    }
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", drop);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("blur", cancel);
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", drop);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", cancel);
      window.removeEventListener("keydown", key);
    };
  }, [projects, interactionDisabled, sessionActionId, onMoveSession]);

  const [projectMenu, setProjectMenu] = useState<ContextMenuState | null>(null);
  const [sessionMenu, setSessionMenu] = useState<ContextMenuState | null>(null);
  const [discussionMenu, setDiscussionMenu] = useState<ContextMenuState | null>(
    null,
  );
  const [projectsExpanded, setProjectsExpanded] = useState(() =>
    storedExpanded("cnerd:sidebar-projects-expanded", true),
  );
  const [expandedProjectIds, setExpandedProjectIds] = useState<Set<string>>(
    () => storedExpandedProjectIds(selectedProjectId),
  );
  const [projectSort, setProjectSort] =
    useState<ProjectSort>(storedProjectSort);
  const [expandedDiscussionIds, setExpandedDiscussionIds] = useState<
    Set<string>
  >(new Set());
  const [editingDiscussionId, setEditingDiscussionId] = useState<string | null>(
    null,
  );
  const [discussionTitleDraft, setDiscussionTitleDraft] = useState("");

  const sortedProjects = [...projects].sort((left, right) => {
    if (projectSort === "name") {
      return left.name.localeCompare(right.name, undefined, {
        sensitivity: "base",
        numeric: true,
      });
    }
    return projectActivityTime(right) - projectActivityTime(left);
  });

  useEffect(() => {
    if (!selectedProjectId) return;
    setExpandedProjectIds((current) => {
      if (current.has(selectedProjectId)) return current;
      const next = new Set(current);
      next.add(selectedProjectId);
      return next;
    });
  }, [selectedProjectId]);

  useEffect(() => {
    profileStorage.setItem(
      "cnerd:sidebar-expanded-projects",
      JSON.stringify(Array.from(expandedProjectIds)),
    );
  }, [expandedProjectIds]);

  function contextMenuAt(
    id: string,
    clientX: number,
    clientY: number,
    estimatedHeight = 104,
  ): ContextMenuState {
    return {
      id,
      x: clamp(clientX, 8, Math.max(8, window.innerWidth - 196)),
      y: clamp(
        clientY,
        8,
        Math.max(8, window.innerHeight - estimatedHeight - 8),
      ),
    };
  }

  function closeContextMenus() {
    setProjectMenu(null);
    setSessionMenu(null);
    setDiscussionMenu(null);
  }

  function openProjectMenu(project: Project, x: number, y: number) {
    setSessionMenu(null);
    setDiscussionMenu(null);
    setProjectMenu(
      contextMenuAt(
        project.id,
        x,
        y,
        project.workspaceKind === "git" ? 280 : 144,
      ),
    );
  }

  function openSessionMenu(session: AgentSession, x: number, y: number) {
    setProjectMenu(null);
    setDiscussionMenu(null);
    setSessionMenu(contextMenuAt(session.id, x, y, 190));
  }

  function openDiscussionMenu(
    discussion: DiscussionSummary,
    x: number,
    y: number,
  ) {
    setProjectMenu(null);
    setSessionMenu(null);
    setDiscussionMenu(contextMenuAt(discussion.id, x, y, 156));
  }

  useEffect(() => {
    if (!projectMenu && !sessionMenu && !discussionMenu) return;
    const closeOnPointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (
        !(target instanceof Element) ||
        !target.closest(".sidebar-context-menu")
      ) {
        closeContextMenus();
      }
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") closeContextMenus();
    };
    document.addEventListener("pointerdown", closeOnPointerDown);
    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("pointerdown", closeOnPointerDown);
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [discussionMenu, projectMenu, sessionMenu]);

  useEffect(() => {
    profileStorage.setItem(
      "cnerd:sidebar-projects-expanded",
      String(projectsExpanded),
    );
    profileStorage.setItem("cnerd:sidebar-project-sort", projectSort);
  }, [projectSort, projectsExpanded]);

  useEffect(() => {
    if (!selectedProjectId) {
      setExpandedDiscussionIds(new Set());
      return;
    }
    const key = `cnerd:discussion-expansion:${selectedProjectId}`;
    const stored = profileStorage.getItem(key);
    let restored = new Set<string>();
    if (stored) {
      try {
        restored = new Set(JSON.parse(stored) as string[]);
      } catch {
        restored = new Set();
      }
    }
    for (const discussion of discussions) {
      if (discussion.projectId !== selectedProjectId) continue;
      if (
        !["completed", "recovered", "cancelled"].includes(discussion.state) ||
        ["sync-error", "conflict"].includes(discussion.portableState)
      ) {
        restored.add(discussion.id);
      }
    }
    setExpandedDiscussionIds(restored);
  }, [discussions, selectedProjectId]);

  useEffect(() => {
    if (!selectedProjectId) return;
    profileStorage.setItem(
      `cnerd:discussion-expansion:${selectedProjectId}`,
      JSON.stringify(Array.from(expandedDiscussionIds)),
    );
  }, [expandedDiscussionIds, selectedProjectId]);

  function setAllDiscussions(
    projectDiscussions: DiscussionSummary[],
    expanded: boolean,
  ) {
    setExpandedDiscussionIds(
      new Set(
        expanded ? projectDiscussions.map((discussion) => discussion.id) : [],
      ),
    );
  }

  function toggleDiscussion(discussionId: string) {
    setExpandedDiscussionIds((current) => {
      const next = new Set(current);
      if (next.has(discussionId)) next.delete(discussionId);
      else next.add(discussionId);
      return next;
    });
  }

  async function saveDiscussionTitle(discussion: DiscussionSummary) {
    const title = discussionTitleDraft.trim();
    if (title.length < 1 || title.length > 80 || title === discussion.title) {
      setEditingDiscussionId(null);
      return;
    }
    await onRenameDiscussion(discussion, title);
    setEditingDiscussionId(null);
  }

  function beginDiscussionTitleEdit(discussion: DiscussionSummary) {
    setDiscussionTitleDraft(discussion.title);
    setEditingDiscussionId(discussion.id);
  }

  function renderSessionRow(session: AgentSession, archived = false) {
    const liveRuntime = liveRuntimes.find(
      (runtime) => runtime.sessionId === session.id,
    );
    return (
      <SessionRow
        key={session.id}
        session={session}
        active={session.id === selectedSessionId}
        live={Boolean(liveRuntime) || liveSessionId === session.id}
        activityState={sessionActivityState(
          session,
          liveRuntime,
          liveSessionId,
          sessionWorking,
        )}
        interactionDisabled={interactionDisabled}
        actionBusy={sessionActionId === session.id}
        archived={archived}
        menu={sessionMenu?.id === session.id ? sessionMenu : null}
        onOpenMenu={(x, y) => openSessionMenu(session, x, y)}
        onCloseMenu={closeContextMenus}
        onSelect={(selected) => {
          if (!suppressClick.current) onSelectSession(selected);
        }}
        onPointerDown={(event) => {
          suppressClick.current = false;
          if (
            event.button !== 0 ||
            !onMoveSession ||
            interactionDisabled ||
            sessionActionId ||
            liveRuntime ||
            liveSessionId === session.id ||
            !session.endedAt ||
            session.workflowRunId ||
            session.workflowParticipantId
          )
            return;
          closeContextMenus();
          dragRef.current = {
            session,
            x: event.clientX,
            y: event.clientY,
            active: false,
          };
        }}
        onResume={onResumeSession}
        onEnd={onEndSession}
        onCancel={onCancelSessionRun}
        onSetArchived={onSetSessionArchived}
        onDelete={onDeleteSession}
      />
    );
  }

  function renderDiscussion(
    discussion: DiscussionSummary,
    projectSessions: AgentSession[],
  ) {
    const expanded = expandedDiscussionIds.has(discussion.id);
    const editing = editingDiscussionId === discussion.id;
    const status = discussionStatus(discussion);
    const menu = discussionMenu?.id === discussion.id ? discussionMenu : null;
    return (
      <section
        className={`discussion-sidebar-group is-${status.tone}`}
        key={discussion.id}
        onContextMenu={(event) => {
          event.preventDefault();
          openDiscussionMenu(discussion, event.clientX, event.clientY);
        }}
      >
        <header
          className={`discussion-sidebar-header${editing ? "" : " has-tooltip sidebar-full-label-tooltip sidebar-delayed-tooltip"}`}
          data-tooltip={editing ? undefined : discussion.title}
        >
          <button
            type="button"
            className="discussion-sidebar-toggle"
            aria-expanded={expanded}
            aria-label={`${expanded ? "Collapse" : "Expand"} ${discussion.title}`}
            onClick={() => toggleDiscussion(discussion.id)}
          >
            <ChevronRight size={13} aria-hidden="true" />
          </button>
          <div
            className="discussion-sidebar-copy"
            tabIndex={editing ? -1 : 0}
            aria-haspopup="menu"
            onDoubleClick={() => {
              if (!editing) {
                beginDiscussionTitleEdit(discussion);
              }
            }}
            onKeyDown={(event) => {
              if (
                event.key !== "ContextMenu" &&
                !(event.shiftKey && event.key === "F10")
              ) {
                return;
              }
              event.preventDefault();
              const bounds = event.currentTarget.getBoundingClientRect();
              openDiscussionMenu(discussion, bounds.left + 24, bounds.top + 24);
            }}
          >
            {editing ? (
              <input
                value={discussionTitleDraft}
                maxLength={80}
                aria-label="Discussion name"
                autoFocus
                onChange={(event) =>
                  setDiscussionTitleDraft(event.currentTarget.value)
                }
                onBlur={() => void saveDiscussionTitle(discussion)}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    void saveDiscussionTitle(discussion);
                  } else if (event.key === "Escape") {
                    setEditingDiscussionId(null);
                  }
                }}
              />
            ) : (
              <strong>{discussion.title}</strong>
            )}
            <small>
              <span className={`discussion-status is-${status.tone}`}>
                {status.label}
              </span>
              {` · ${discussion.participants.length} sessions · ${shortDateTime(discussion.updatedAt)}`}
            </small>
          </div>
          {discussion.resultAvailable && (
            <button
              className="discussion-review-button"
              type="button"
              onClick={() => onReviewDiscussion(discussion)}
            >
              Review
            </button>
          )}
        </header>
        {expanded && (
          <div className="discussion-sidebar-children">
            {discussion.participants.map((participant) => {
              const session = participant.sessionId
                ? projectSessions.find(
                    (candidate) => candidate.id === participant.sessionId,
                  )
                : null;
              const liveRuntime = session
                ? liveRuntimes.find(
                    (runtime) => runtime.sessionId === session.id,
                  )
                : null;
              return (
                <div className="discussion-child-shell" key={participant.id}>
                  <button
                    type="button"
                    className={`discussion-child-row has-tooltip sidebar-full-label-tooltip sidebar-delayed-tooltip${session?.id === selectedSessionId ? " is-active" : ""}`}
                    data-tooltip={`${participant.agentName} · ${providerLabel(participant.providerId)} / ${participant.modelId ?? "Auto"}`}
                    aria-haspopup={session ? "menu" : undefined}
                    onClick={() =>
                      onOpenDiscussionParticipant(
                        discussion,
                        participant.id,
                        session?.id ?? null,
                      )
                    }
                    onContextMenu={(event) => {
                      if (!session) return;
                      event.preventDefault();
                      event.stopPropagation();
                      openSessionMenu(session, event.clientX, event.clientY);
                    }}
                    onKeyDown={(event) => {
                      if (
                        !session ||
                        (event.key !== "ContextMenu" &&
                          !(event.shiftKey && event.key === "F10"))
                      ) {
                        return;
                      }
                      event.preventDefault();
                      const bounds =
                        event.currentTarget.getBoundingClientRect();
                      openSessionMenu(
                        session,
                        bounds.left + 24,
                        bounds.top + 24,
                      );
                    }}
                  >
                    <Bot size={14} aria-hidden="true" />
                    <span className="discussion-child-copy">
                      <strong>{participant.agentName}</strong>
                      <small>
                        {providerLabel(participant.providerId)} /{" "}
                        {participant.modelId ?? "Auto"}
                      </small>
                    </span>
                    <SessionActivityIndicator
                      state={sessionActivityState(
                        session,
                        liveRuntime,
                        liveSessionId,
                        sessionWorking,
                      )}
                      compact
                    />
                  </button>
                  {session && sessionMenu?.id === session.id && (
                    <SessionActionsMenu
                      session={session}
                      live={
                        Boolean(liveRuntime) || liveSessionId === session.id
                      }
                      archived={false}
                      activityState={sessionActivityState(
                        session,
                        liveRuntime,
                        liveSessionId,
                        sessionWorking,
                      )}
                      interactionDisabled={interactionDisabled}
                      actionBusy={sessionActionId === session.id}
                      menu={sessionMenu}
                      onClose={closeContextMenus}
                      onSelect={onSelectSession}
                      onResume={onResumeSession}
                      onEnd={onEndSession}
                      onCancel={onCancelSessionRun}
                      onSetArchived={onSetSessionArchived}
                      onDelete={onDeleteSession}
                    />
                  )}
                </div>
              );
            })}
            <button
              type="button"
              className={`discussion-child-row is-result${discussion.resultAvailable ? " is-ready" : ""}`}
              disabled={!discussion.resultAvailable}
              onClick={() => onReviewDiscussion(discussion)}
            >
              <FileText size={14} aria-hidden="true" />
              <span className="discussion-child-copy">
                <strong>Collaborative result</strong>
                <small>
                  {discussion.resultAvailable ? "Ready" : "Pending"}
                </small>
              </span>
            </button>
            <button
              type="button"
              className="discussion-details-button"
              onClick={() => onViewDiscussionDetails(discussion)}
            >
              Details
            </button>
            {["sync-error", "conflict"].includes(discussion.portableState) && (
              <button
                type="button"
                className="discussion-retry-button"
                onClick={() => onRetryDiscussionSave(discussion)}
              >
                <RefreshCw size={12} aria-hidden="true" />
                Retry save
              </button>
            )}
          </div>
        )}
        {menu && (
          <div
            className="session-actions-menu sidebar-context-menu"
            style={{ left: menu.x, top: menu.y }}
            role="menu"
            aria-label={`Actions for ${discussion.title}`}
          >
            {discussion.resultAvailable && (
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  closeContextMenus();
                  onReviewDiscussion(discussion);
                }}
              >
                <FileText size={13} aria-hidden="true" />
                Review result
              </button>
            )}
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                closeContextMenus();
                onViewDiscussionDetails(discussion);
              }}
            >
              <FileDiff size={13} aria-hidden="true" />
              View details
            </button>
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                closeContextMenus();
                beginDiscussionTitleEdit(discussion);
              }}
            >
              <Pencil size={13} aria-hidden="true" />
              Rename…
            </button>
            {["sync-error", "conflict"].includes(discussion.portableState) && (
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  closeContextMenus();
                  onRetryDiscussionSave(discussion);
                }}
              >
                <RefreshCw size={13} aria-hidden="true" />
                Retry save
              </button>
            )}
          </div>
        )}
      </section>
    );
  }

  return (
    <aside
      id="project-sidebar"
      className="sidebar"
      aria-label="Projects and sessions"
    >
      {dragLabel && (
        <div
          className="session-drag-label"
          role="status"
          style={{
            left: Math.min(dragLabel.x + 14, window.innerWidth - 240),
            top: Math.min(dragLabel.y + 14, window.innerHeight - 42),
          }}
        >
          {dragLabel.name}
        </div>
      )}
      <nav className="sidebar-content">
        <section
          className={`sidebar-section-panel sidebar-projects-panel${projectsExpanded ? " is-expanded" : " is-collapsed"}`}
        >
          <div className="sidebar-section-heading sidebar-projects-heading">
            <button
              className="sidebar-section-toggle"
              type="button"
              aria-expanded={projectsExpanded}
              aria-controls="sidebar-project-list"
              onClick={() => {
                closeContextMenus();
                setProjectsExpanded((expanded) => !expanded);
              }}
            >
              <ChevronRight size={13} aria-hidden="true" />
              <span>Projects</span>
              <span className="sidebar-section-count">
                {liveRuntimes.length}/{maxLiveSessions} live
              </span>
            </button>
            <label className="sidebar-sort-control">
              <span className="sr-only">Sort projects</span>
              <select
                aria-label="Sort projects"
                value={projectSort}
                onChange={(event) =>
                  setProjectSort(event.currentTarget.value as ProjectSort)
                }
              >
                <option value="recent">Recent</option>
                <option value="name">Name</option>
              </select>
            </label>
            <button
              className="icon-button has-tooltip sidebar-add-project"
              type="button"
              onClick={onAddProject}
              aria-label="Open project folder"
              data-tooltip="Open project folder"
              disabled={interactionDisabled}
            >
              <Plus size={15} />
            </button>
          </div>

          {projectsExpanded && (
            <div
              id="sidebar-project-list"
              className="sidebar-section-scroll project-tree-scroll"
              onScroll={closeContextMenus}
            >
              <div className="nav-list project-tree">
                {sortedProjects.length === 0 ? (
                  <button
                    className="sidebar-empty-action"
                    onClick={onAddProject}
                    type="button"
                  >
                    <Folder size={17} />
                    Open a folder
                  </button>
                ) : (
                  sortedProjects.map((project) => {
                    const selected = project.id === selectedProjectId;
                    const highlighted = selected && selectedSessionId === null;
                    const expanded = expandedProjectIds.has(project.id);
                    const projectSessions = sessions.filter(
                      (session) => session.projectId === project.id,
                    );
                    const projectDiscussions = discussions.filter(
                      (discussion) => discussion.projectId === project.id,
                    );
                    const currentSessions = projectSessions.filter(
                      (session) => !session.archivedAt,
                    );
                    const archivedSessions = projectSessions
                      .filter((session) => session.archivedAt)
                      .sort(
                        (left, right) =>
                          sessionActivityTime(right) -
                          sessionActivityTime(left),
                      );
                    const discussionIds = new Set(
                      projectDiscussions.map((discussion) => discussion.id),
                    );
                    const standaloneSessions = currentSessions.filter(
                      (session) =>
                        !session.workflowRunId ||
                        !discussionIds.has(session.workflowRunId),
                    );
                    const navigationItems = [
                      ...projectDiscussions.map((discussion) => ({
                        kind: "discussion" as const,
                        id: discussion.id,
                        activityAt: Date.parse(discussion.updatedAt),
                        discussion,
                      })),
                      ...standaloneSessions.map((session) => ({
                        kind: "session" as const,
                        id: session.id,
                        activityAt: sessionActivityTime(session),
                        session,
                      })),
                    ].sort((left, right) => right.activityAt - left.activityAt);
                    const liveRuntime = liveRuntimes.find(
                      (runtime) => runtime.projectId === project.id,
                    );
                    const liveStateLabel = liveRuntime
                      ? runtimeStateLabel(liveRuntime.state)
                      : null;
                    const projectStatus =
                      (project.setupState ?? "ready") !== "ready"
                        ? "Setup needed"
                        : project.workspaceKind === "git"
                          ? selected && repositoryStatus
                            ? `${repositoryStatus.branch}${showSidebarRepositoryStatus && repositoryStatus.dirty ? ` · ${repositoryStatus.changedFileCount} changes` : ""}`
                            : `${project.branch}${showSidebarRepositoryStatus && project.isDirty ? " · Changes" : ""}`
                          : "Local folder";
                    const projectTooltip = [
                      project.workspacePath,
                      projectStatus,
                      liveStateLabel,
                    ]
                      .filter(Boolean)
                      .join(" · ");
                    return (
                      <section
                        className={`project-tree-node${highlighted ? " is-active" : ""}`}
                        key={project.id}
                      >
                        <div
                          className={`project-row-shell${dragTarget === project.id ? " is-session-drop-target" : ""}`}
                          data-session-drop-project={project.id}
                          onContextMenu={(event) => {
                            event.preventDefault();
                            openProjectMenu(
                              project,
                              event.clientX,
                              event.clientY,
                            );
                          }}
                        >
                          <button
                            className={`nav-row project-row has-tooltip sidebar-full-label-tooltip sidebar-delayed-tooltip${highlighted ? " is-active" : ""}`}
                            type="button"
                            aria-haspopup="menu"
                            aria-expanded={expanded}
                            aria-controls={`project-tree-children-${project.id}`}
                            aria-current={highlighted ? "page" : undefined}
                            data-tooltip={projectTooltip}
                            onMouseEnter={() =>
                              setRevealedProjectNameId(project.id)
                            }
                            onMouseLeave={() =>
                              setRevealedProjectNameId((current) =>
                                current === project.id ? null : current,
                              )
                            }
                            onFocus={() => setRevealedProjectNameId(project.id)}
                            onBlur={() =>
                              setRevealedProjectNameId((current) =>
                                current === project.id ? null : current,
                              )
                            }
                            onKeyDown={(event) => {
                              if (
                                event.key !== "ContextMenu" &&
                                !(event.shiftKey && event.key === "F10")
                              ) {
                                return;
                              }
                              event.preventDefault();
                              const bounds =
                                event.currentTarget.getBoundingClientRect();
                              openProjectMenu(
                                project,
                                bounds.left + 24,
                                bounds.top + 24,
                              );
                            }}
                            onClick={() => {
                              closeContextMenus();
                              setExpandedProjectIds((current) => {
                                if (current.has(project.id)) return current;
                                const next = new Set(current);
                                next.add(project.id);
                                return next;
                              });
                              onSelectProject(project.id);
                            }}
                          >
                            {project.workspaceKind === "git" ? (
                              <FolderGit2 size={17} aria-hidden="true" />
                            ) : (
                              <Folder size={17} aria-hidden="true" />
                            )}
                            {liveRuntime && (
                              <span
                                className={`runtime-state-dot is-${liveRuntime.state}`}
                                aria-label={`Live session: ${liveStateLabel}`}
                                title={`Live session: ${liveStateLabel}`}
                              />
                            )}
                            <span className="nav-row-copy">
                              <ProjectName
                                name={project.name}
                                revealed={revealedProjectNameId === project.id}
                              />
                            </span>
                          </button>
                          {projectMenu?.id === project.id && (
                            <ProjectActionsMenu
                              project={project}
                              liveRuntime={liveRuntime}
                              selected={selected}
                              interactionDisabled={interactionDisabled}
                              repositoryStatus={repositoryStatus}
                              menu={projectMenu}
                              onClose={closeContextMenus}
                              onReveal={onRevealProject}
                              onOpenTerminal={onOpenProjectTerminal}
                              onOpenRepository={onOpenProjectRepository}
                              onRemove={onRemoveProject}
                            />
                          )}
                        </div>

                        {expanded && (
                          <div
                            id={`project-tree-children-${project.id}`}
                            className="project-tree-children"
                          >
                            {projectDiscussions.length > 0 && (
                              <div className="project-tree-tools">
                                <span>
                                  {projectDiscussions.length} discussion
                                  {projectDiscussions.length === 1
                                    ? ""
                                    : "s"} · {currentSessions.length} session
                                  {currentSessions.length === 1 ? "" : "s"}
                                </span>
                                <button
                                  type="button"
                                  onClick={() =>
                                    setAllDiscussions(
                                      projectDiscussions,
                                      expandedDiscussionIds.size <
                                        projectDiscussions.length,
                                    )
                                  }
                                >
                                  {expandedDiscussionIds.size ===
                                  projectDiscussions.length
                                    ? "Collapse all"
                                    : "Expand all"}
                                </button>
                              </div>
                            )}
                            {discussionCatalogStatus === "loading" && (
                              <p className="sidebar-empty-copy" role="status">
                                Loading discussions…
                              </p>
                            )}
                            {discussionCatalogStatus === "error" && (
                              <div
                                className="sidebar-history-error"
                                role="alert"
                              >
                                <span>
                                  Discussions could not be loaded.
                                  {discussionCatalogError
                                    ? ` ${discussionCatalogError}`
                                    : ""}
                                </span>
                                <button
                                  type="button"
                                  onClick={onRetryDiscussions}
                                >
                                  Retry
                                </button>
                              </div>
                            )}
                            {currentSessions.length === 0 &&
                            projectDiscussions.length === 0 ? (
                              <p className="sidebar-empty-copy">
                                {discussionCatalogStatus !== "ready"
                                  ? "Session history remains available while discussions reload."
                                  : archivedSessions.length > 0
                                    ? "No active sessions"
                                    : "No sessions yet"}
                              </p>
                            ) : (
                              <div className="nav-list session-list">
                                {navigationItems.map((item) =>
                                  item.kind === "discussion"
                                    ? renderDiscussion(
                                        item.discussion,
                                        projectSessions,
                                      )
                                    : renderSessionRow(item.session),
                                )}
                              </div>
                            )}
                            {archivedSessions.length > 0 && (
                              <details className="archived-session-group">
                                <summary>
                                  <ChevronRight size={13} aria-hidden="true" />
                                  Archived
                                  <span>{archivedSessions.length}</span>
                                </summary>
                                <div className="nav-list session-list archived-session-list">
                                  {archivedSessions.map((session) =>
                                    renderSessionRow(session, true),
                                  )}
                                </div>
                              </details>
                            )}
                          </div>
                        )}
                      </section>
                    );
                  })
                )}
              </div>
            </div>
          )}
        </section>
      </nav>

      <div className="sidebar-footer">
        <span className="local-dot" aria-hidden="true" />
        Local data only
      </div>
    </aside>
  );
}

function ProjectActionsMenu({
  project,
  liveRuntime,
  selected,
  interactionDisabled,
  repositoryStatus,
  menu,
  onClose,
  onReveal,
  onOpenTerminal,
  onOpenRepository,
  onRemove,
}: {
  project: Project;
  liveRuntime: LiveRuntimeSummary | undefined;
  selected: boolean;
  interactionDisabled: boolean;
  repositoryStatus: RepositoryStatus | null;
  menu: ContextMenuState;
  onClose: () => void;
  onReveal: (projectId: string) => void;
  onOpenTerminal: (projectId: string) => void;
  onOpenRepository: (
    projectId: string,
    action: "view" | "commit" | "pull" | "push",
  ) => void;
  onRemove: (project: Project) => void;
}) {
  return (
    <div
      className="session-actions-menu sidebar-context-menu"
      style={{ left: menu.x, top: menu.y }}
      role="menu"
      aria-label={`Actions for ${project.name}`}
    >
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          onReveal(project.id);
        }}
      >
        <FolderOpen size={13} aria-hidden="true" /> Reveal folder
      </button>
      <button
        type="button"
        role="menuitem"
        disabled={interactionDisabled && !selected}
        title={
          interactionDisabled && !selected
            ? "Finish or cancel the active run before switching projects"
            : undefined
        }
        onClick={() => {
          onClose();
          onOpenTerminal(project.id);
        }}
      >
        <SquareTerminal size={13} aria-hidden="true" /> Start terminal here
      </button>
      {project.workspaceKind === "git" && (
        <>
          <div className="sidebar-context-separator" />
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              onClose();
              onOpenRepository(project.id, "view");
            }}
          >
            <FileDiff size={13} aria-hidden="true" /> View repository changes
          </button>
          <button
            type="button"
            role="menuitem"
            disabled={
              selected &&
              Boolean(repositoryStatus) &&
              !repositoryStatus?.canCommit
            }
            title={
              selected && repositoryStatus && !repositoryStatus.canCommit
                ? repositoryStatus.dirty
                  ? "Resolve conflicts or use the terminal for changes CNERD cannot safely review"
                  : "No local files are ready to commit"
                : undefined
            }
            onClick={() => {
              onClose();
              onOpenRepository(project.id, "commit");
            }}
          >
            <GitCommit size={13} aria-hidden="true" /> Commit changes…
          </button>
          <button
            type="button"
            role="menuitem"
            disabled={
              selected &&
              Boolean(repositoryStatus) &&
              !repositoryStatus?.canPull
            }
            title={
              selected && repositoryStatus && !repositoryStatus.canPull
                ? !repositoryStatus.upstream
                  ? "No upstream branch is configured"
                  : repositoryStatus.dirty
                    ? "Commit or clear local changes before pulling"
                    : "Pull is unavailable until conflicts are resolved"
                : undefined
            }
            onClick={() => {
              onClose();
              onOpenRepository(project.id, "pull");
            }}
          >
            <Download size={13} aria-hidden="true" /> Pull from remote…
          </button>
          <button
            type="button"
            role="menuitem"
            disabled={
              selected &&
              Boolean(repositoryStatus) &&
              !repositoryStatus?.canPush
            }
            title={
              selected && repositoryStatus && !repositoryStatus.canPush
                ? !repositoryStatus.upstream
                  ? "No upstream branch is configured"
                  : repositoryStatus.behind > 0
                    ? "Pull and review newer remote commits before pushing"
                    : "No local commits are ready to push"
                : undefined
            }
            onClick={() => {
              onClose();
              onOpenRepository(project.id, "push");
            }}
          >
            <Upload size={13} aria-hidden="true" /> Push commits…
          </button>
        </>
      )}
      <div className="sidebar-context-separator" />
      <button
        type="button"
        role="menuitem"
        disabled={Boolean(liveRuntime)}
        title={
          liveRuntime
            ? "Close this project's live session before removing it"
            : undefined
        }
        onClick={() => {
          onClose();
          onRemove(project);
        }}
      >
        <Archive size={13} aria-hidden="true" /> Remove project…
      </button>
    </div>
  );
}

function SessionRow(props: SessionRowProps) {
  const {
    session,
    active,
    archived = false,
    menu,
    onOpenMenu,
    onCloseMenu,
    onSelect,
  } = props;
  return (
    <div
      className={`session-row-shell${archived ? " is-archived" : ""}`}
      onContextMenu={(event) => {
        event.preventDefault();
        onOpenMenu(event.clientX, event.clientY);
      }}
    >
      <button
        className={`nav-row session-row${active ? " is-active" : ""}`}
        onPointerDown={props.onPointerDown}
        onDragStart={(event) => event.preventDefault()}
        title={
          !props.live && session.endedAt && !session.workflowRunId
            ? "Drag to another project to move this session"
            : undefined
        }
        type="button"
        aria-haspopup="menu"
        onClick={() => {
          onCloseMenu();
          onSelect(session);
        }}
        onKeyDown={(event) => {
          if (
            event.key !== "ContextMenu" &&
            !(event.shiftKey && event.key === "F10")
          )
            return;
          event.preventDefault();
          const bounds = event.currentTarget.getBoundingClientRect();
          onOpenMenu(bounds.left + 24, bounds.top + 24);
        }}
        disabled={props.interactionDisabled && !active}
      >
        <Bot size={16} aria-hidden="true" />
        <span className="nav-row-copy">
          <span className="nav-row-title">
            {session.agentProfileName || "Codex"} session
          </span>
          <time className="nav-row-meta" dateTime={session.lastActivityAt}>
            {shortDateTime(session.lastActivityAt)}
          </time>
        </span>
        <SessionActivityIndicator state={props.activityState} compact />
      </button>
      {menu && (
        <SessionActionsMenu
          session={session}
          live={props.live}
          archived={archived}
          activityState={props.activityState}
          interactionDisabled={props.interactionDisabled}
          actionBusy={props.actionBusy}
          menu={menu}
          onClose={onCloseMenu}
          onSelect={onSelect}
          onResume={props.onResume}
          onEnd={props.onEnd}
          onCancel={props.onCancel}
          onSetArchived={props.onSetArchived}
          onDelete={props.onDelete}
        />
      )}
    </div>
  );
}

interface SessionRowProps {
  onPointerDown?: React.PointerEventHandler<HTMLButtonElement>;
  session: AgentSession;
  active: boolean;
  live: boolean;
  activityState: SessionActivityState;
  archived?: boolean;
  interactionDisabled: boolean;
  actionBusy: boolean;
  menu: ContextMenuState | null;
  onOpenMenu: (x: number, y: number) => void;
  onCloseMenu: () => void;
  onSelect: (session: AgentSession) => void;
  onResume: (session: AgentSession) => void;
  onEnd: (session: AgentSession) => void;
  onCancel: (session: AgentSession) => void;
  onSetArchived: (session: AgentSession, archived: boolean) => void;
  onDelete: (session: AgentSession) => void;
}

function SessionActionsMenu({
  session,
  live,
  archived,
  activityState,
  interactionDisabled,
  actionBusy,
  menu,
  onClose,
  onSelect,
  onResume,
  onEnd,
  onCancel,
  onSetArchived,
  onDelete,
}: {
  session: AgentSession;
  live: boolean;
  archived: boolean;
  activityState: SessionActivityState;
  interactionDisabled: boolean;
  actionBusy: boolean;
  menu: ContextMenuState;
  onClose: () => void;
  onSelect: (session: AgentSession) => void;
  onResume: (session: AgentSession) => void;
  onEnd: (session: AgentSession) => void;
  onCancel: (session: AgentSession) => void;
  onSetArchived: (session: AgentSession, archived: boolean) => void;
  onDelete: (session: AgentSession) => void;
}) {
  const actionsDisabled = interactionDisabled || actionBusy;
  const working = ["working", "awaiting_approval"].includes(activityState);
  return (
    <div
      className="session-actions-menu sidebar-context-menu"
      style={{ left: menu.x, top: menu.y }}
      role="menu"
      aria-label={`Actions for ${session.agentProfileName || "Codex"} session`}
    >
      {live && (
        <button
          type="button"
          role="menuitem"
          disabled={actionsDisabled}
          onClick={() => {
            onClose();
            onSelect(session);
          }}
        >
          <Bot size={13} aria-hidden="true" />
          View session
        </button>
      )}
      {!live && !archived && (
        <button
          type="button"
          role="menuitem"
          disabled={actionsDisabled}
          title={
            interactionDisabled
              ? "Finish or cancel the active task before resuming another session"
              : actionBusy
                ? "Wait for the current session action to finish"
                : undefined
          }
          onClick={() => {
            onClose();
            onResume(session);
          }}
        >
          <Play size={13} aria-hidden="true" />
          Resume session
        </button>
      )}
      {live && working && (
        <button
          type="button"
          role="menuitem"
          disabled={actionsDisabled}
          onClick={() => {
            onClose();
            onCancel(session);
          }}
        >
          <CircleStop size={13} aria-hidden="true" />
          Cancel current run
        </button>
      )}
      {live && (
        <button
          type="button"
          role="menuitem"
          disabled={actionsDisabled || working}
          title={
            working
              ? "Cancel the current run before ending this session"
              : undefined
          }
          onClick={() => {
            onClose();
            onEnd(session);
          }}
        >
          <CircleStop size={13} aria-hidden="true" />
          End session
        </button>
      )}
      {!live && (
        <button
          type="button"
          role="menuitem"
          disabled={actionsDisabled}
          onClick={() => {
            onClose();
            onSetArchived(session, !archived);
          }}
        >
          {archived ? <RotateCcw size={13} /> : <Archive size={13} />}
          {archived ? "Restore" : "Archive"}
        </button>
      )}
      <button
        className="is-danger"
        type="button"
        role="menuitem"
        disabled={actionsDisabled || working}
        title={
          working
            ? "Cancel the current run before deleting this session"
            : undefined
        }
        onClick={() => {
          onClose();
          onDelete(session);
        }}
      >
        <Trash2 size={13} />
        Delete permanently
      </button>
      {working && <small>Cancellation must finish before End or Delete.</small>}
    </div>
  );
}

function runtimeStateLabel(state: string) {
  if (state === "working") return "Working";
  if (state === "awaiting_approval") return "Awaiting approval";
  if (state === "compacting") return "Compacting";
  if (state === "failed") return "Failed";
  return "Ready";
}

function discussionStatus(discussion: DiscussionSummary) {
  if (["sync-error", "conflict"].includes(discussion.portableState))
    return {
      label:
        discussion.portableState === "conflict"
          ? "Save conflict"
          : "Save failed",
      tone: "attention",
    };
  if (
    ["failed", "paused", "waiting", "needs-attention"].includes(
      discussion.state,
    )
  )
    return { label: "Needs attention", tone: "attention" };
  if (["completed", "recovered"].includes(discussion.state))
    return {
      label: discussion.state === "recovered" ? "Recovered" : "Result ready",
      tone: "ready",
    };
  return { label: "Running", tone: "running" };
}

function providerLabel(providerId: string) {
  if (providerId === "anthropic") return "Claude";
  if (providerId === "codex") return "OpenAI";
  if (providerId === "openai-compatible") return "Local model";
  return providerId;
}

function sessionActivityTime(session: AgentSession) {
  return Date.parse(
    session.lastActivityAt || session.endedAt || session.startedAt,
  );
}

function projectActivityTime(project: Project) {
  return Date.parse(project.updatedAt);
}

function sessionActivityState(
  session: AgentSession | null | undefined,
  liveRuntime: LiveRuntimeSummary | null | undefined,
  liveSessionId: string | null,
  sessionWorking: boolean,
): SessionActivityState {
  if (liveRuntime?.state === "awaiting_approval") return "awaiting_approval";
  if (
    liveRuntime?.state === "working" ||
    liveRuntime?.state === "compacting" ||
    (session?.id === liveSessionId && sessionWorking)
  )
    return "working";
  if (liveRuntime?.state === "failed" || session?.state === "failed")
    return "failed";
  if (liveRuntime || session?.id === liveSessionId) return "ready";
  return "stopped";
}
