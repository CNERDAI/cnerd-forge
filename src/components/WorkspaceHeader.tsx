import type { GuardVerdict } from "../modules/core/navigation-guard";
import { ClientOnboarding } from "./ClientOnboarding";
import { ProfileSwitcher } from "./ProfileSwitcher";
import { useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Bot,
  CalendarClock,
  ChevronDown,
  Command,
  Flag,
  FolderCog,
  FolderOpen,
  GitBranch,
  Library,
  LoaderCircle,
  PanelLeftClose,
  PanelLeftOpen,
  PanelRightClose,
  PanelRightOpen,
  Play,
  RefreshCw,
  Route,
  Settings,
  ShieldCheck,
  Users,
} from "lucide-react";
import type {
  AgentProfile,
  AgentSession,
  AppearancePreferences,
  DeliveryWorkflow,
  Project,
  ProjectSetupInventory,
  RepositoryStatus,
  RunState,
} from "../modules/core/types";
import type { AgentCatalogStatus } from "../modules/core/agent-selection";
import type {
  ManagerView,
  WorkspaceMode,
} from "../modules/core/workspace-mode";
import { SessionActivityIndicator } from "./SessionActivityIndicator";
import "./ManagerNavigation.css";

const managerNavigation = [
  { view: "agents", label: "Agents", icon: Bot },
  { view: "library", label: "Skills", icon: Library },
  { view: "groups", label: "Teams", icon: Users },
  { view: "projects", label: "Projects", icon: FolderOpen },
] as const;

interface WorkspaceHeaderProps {
  workspaceMode?: WorkspaceMode;
  modeBusy?: boolean;
  onWorkspaceModeChange?: (mode: WorkspaceMode) => void;
  onOpenManager?: (view: ManagerView) => void;
  managerView?: ManagerView | null;
  onBeforeProfileSwitch?: () => GuardVerdict;
  project: Project | null;
  activeAgentGroupName?: string | null;
  repositoryStatus: RepositoryStatus | null;
  appearancePreferences: AppearancePreferences;
  projectSetup: ProjectSetupInventory | null;
  projectSetupBusy: boolean;
  profiles: AgentProfile[];
  profilesLoading?: boolean;
  agentCatalogStatus?: AgentCatalogStatus;
  selectedProfile: AgentProfile | null;
  session: AgentSession | null;
  hasLiveSession: boolean;
  runState: RunState;
  startingSession: boolean;
  refreshing: boolean;
  interactionBusy: boolean;
  overallWorking: boolean;
  activeWorkflow: DeliveryWorkflow | null;
  pendingScheduleCount: number;
  pendingApprovalCount: number;
  showScheduler?: boolean;
  showWorkflow?: boolean;
  collaborationWorkingCount?: number;
  schedulerOpen: boolean;
  workflowOpen: boolean;
  projectSetupOpen: boolean;
  settingsOpen: boolean;
  approvalOpen: boolean;
  repositoryOpen: boolean;
  leftPaneOpen: boolean;
  rightPaneOpen: boolean;
  canNavigateBack: boolean;
  canNavigateForward: boolean;
  onToggleLeftPane: () => void;
  onToggleRightPane: () => void;
  onNavigateBack: () => void;
  onNavigateForward: () => void;
  onOpenApproval: () => void;
  onOpenRepository: () => void;
  onOpenSettings: () => void;
  onOpenCommandPalette?: () => void;
  onStartSession: () => void;
  onRefresh: () => void;
  onOpenProjectSetup: () => void;
  onSelectProfile: (profileId: string) => void;
  onStartProfileSession: (profileId: string) => void;
  onOpenWorkflow: () => void;
  onOpenScheduler: () => void;
}

export function WorkspaceHeader({
  workspaceMode = "advanced",
  modeBusy = false,
  onWorkspaceModeChange,
  onOpenManager,
  managerView = null,
  onBeforeProfileSwitch,
  project,
  activeAgentGroupName = null,
  repositoryStatus,
  appearancePreferences,
  projectSetup,
  projectSetupBusy,
  profiles,
  profilesLoading = false,
  agentCatalogStatus = "ready",
  selectedProfile,
  session,
  hasLiveSession,
  runState,
  startingSession,
  refreshing,
  interactionBusy,
  overallWorking,
  activeWorkflow,
  pendingScheduleCount,
  pendingApprovalCount,
  showScheduler = true,
  showWorkflow = true,
  collaborationWorkingCount = 0,
  schedulerOpen,
  workflowOpen,
  projectSetupOpen,
  settingsOpen,
  approvalOpen,
  repositoryOpen,
  leftPaneOpen,
  rightPaneOpen,
  canNavigateBack,
  canNavigateForward,
  onToggleLeftPane,
  onToggleRightPane,
  onNavigateBack,
  onNavigateForward,
  onOpenApproval,
  onOpenRepository,
  onOpenSettings,
  onOpenCommandPalette = () => undefined,
  onStartSession,
  onRefresh,
  onOpenProjectSetup,
  onSelectProfile,
  onStartProfileSession,
  onOpenWorkflow,
  onOpenScheduler,
}: WorkspaceHeaderProps) {
  const managerMode = workspaceMode === "manager";
  const [agentMenuOpen, setAgentMenuOpen] = useState(false);
  const agentMenuRef = useRef<HTMLDivElement>(null);
  const launchProfiles = profiles.filter(
    (profile) => profile.state === "active",
  );
  const isGit = project?.workspaceKind === "git";
  const setupCount = projectSetup
    ? projectSetup.guidance.length +
      projectSetup.agents.length +
      projectSetup.skills.length
    : null;

  useEffect(() => {
    if (!agentMenuOpen) return;
    const closeOnPointerDown = (event: PointerEvent) => {
      if (!agentMenuRef.current?.contains(event.target as Node)) {
        setAgentMenuOpen(false);
      }
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setAgentMenuOpen(false);
    };
    document.addEventListener("pointerdown", closeOnPointerDown);
    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("pointerdown", closeOnPointerDown);
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [agentMenuOpen]);

  useEffect(() => {
    if (!hasLiveSession || managerMode) setAgentMenuOpen(false);
  }, [hasLiveSession, managerMode]);

  return (
    <header
      className={`workspace-header${managerMode ? " is-manager" : ""}`}
      data-tauri-drag-region="deep"
    >
      <div className="titlebar-leading">
        {pendingApprovalCount > 0 && (
          <button
            className={`icon-button titlebar-icon approval-needed-button has-tooltip${approvalOpen ? " is-active" : ""}`}
            type="button"
            onClick={onOpenApproval}
            aria-label={`${pendingApprovalCount} ${pendingApprovalCount === 1 ? "approval" : "approvals"} required, ${approvalOpen ? "hide" : "open"} approval panel`}
            aria-pressed={approvalOpen}
            data-tooltip={
              approvalOpen
                ? "Hide approval panel"
                : pendingApprovalCount === 1
                  ? "Approval required"
                  : `${pendingApprovalCount} approvals required`
            }
            data-tauri-drag-region="false"
          >
            <Flag size={16} aria-hidden="true" />
            <span className="titlebar-count approval-count" aria-hidden="true">
              {pendingApprovalCount}
            </span>
          </button>
        )}
        {managerMode ? (
          <div className="manager-brand" data-tauri-drag-region>
            <h1 data-tauri-drag-region>
              CNerd Forge
              <span
                className="manager-brand-version"
                aria-hidden="true"
                data-tauri-drag-region
              >
                {__APP_VERSION__}
              </span>
            </h1>
          </div>
        ) : (
          <>
            <span
              className="titlebar-activity has-tooltip"
              data-tooltip={
                overallWorking
                  ? collaborationWorkingCount > 0
                    ? `${collaborationWorkingCount} collaborator${collaborationWorkingCount === 1 ? "" : "s"} working`
                    : "Agent work is running"
                  : "No task running"
              }
              data-tauri-drag-region
            >
              <SessionActivityIndicator
                state={
                  overallWorking
                    ? "working"
                    : hasLiveSession
                      ? "ready"
                      : "stopped"
                }
              />
            </span>
            <button
              className="icon-button titlebar-icon has-tooltip"
              type="button"
              onClick={onToggleLeftPane}
              aria-controls="project-sidebar"
              aria-expanded={leftPaneOpen}
              aria-label={
                leftPaneOpen
                  ? "Hide projects and sessions"
                  : "Show projects and sessions"
              }
              data-tooltip={
                leftPaneOpen
                  ? "Hide projects and sessions"
                  : "Show projects and sessions"
              }
              data-tauri-drag-region="false"
            >
              {leftPaneOpen ? (
                <PanelLeftClose size={16} />
              ) : (
                <PanelLeftOpen size={16} />
              )}
            </button>

            <div
              className="titlebar-navigation"
              aria-label="Navigation history"
            >
              <button
                className="icon-button titlebar-icon has-tooltip"
                type="button"
                onClick={onNavigateBack}
                disabled={!canNavigateBack}
                aria-label="Go back"
                data-tooltip="Back"
                data-tauri-drag-region="false"
              >
                <ArrowLeft size={16} aria-hidden="true" />
              </button>
              <button
                className="icon-button titlebar-icon has-tooltip"
                type="button"
                onClick={onNavigateForward}
                disabled={!canNavigateForward}
                aria-label="Go forward"
                data-tooltip="Forward"
                data-tauri-drag-region="false"
              >
                <ArrowRight size={16} aria-hidden="true" />
              </button>
            </div>

            <div className="workspace-identity" data-tauri-drag-region>
              <div className="workspace-heading" data-tauri-drag-region>
                <div className="workspace-title-row" data-tauri-drag-region>
                  <h1 title={project?.workspacePath} data-tauri-drag-region>
                    {project?.name ?? "CNerd Forge"}
                  </h1>
                  {activeAgentGroupName && (
                    <span
                      className="workspace-active-group"
                      title={`Active Agent Team: ${activeAgentGroupName}`}
                      data-tauri-drag-region
                    >
                      <Users size={11} /> {activeAgentGroupName}
                    </span>
                  )}
                  {project &&
                  isGit &&
                  appearancePreferences.repositoryStatusDensity !== "hidden" ? (
                    <button
                      className={`repository-title-status is-${appearancePreferences.repositoryStatusDensity}${repositoryOpen ? " is-active" : ""}`}
                      type="button"
                      onClick={onOpenRepository}
                      aria-label={repositoryStatusLabel(
                        repositoryStatus,
                        project,
                        repositoryOpen,
                      )}
                      aria-pressed={repositoryOpen}
                      title={
                        repositoryOpen
                          ? "Hide project repository"
                          : "Open project repository"
                      }
                      data-tauri-drag-region="false"
                    >
                      <GitBranch size={11} aria-hidden="true" />
                      <span className="repository-title-branch">
                        {repositoryStatus?.branch || project.branch}
                      </span>
                      <span aria-hidden="true">·</span>
                      <span
                        className={
                          repositoryStatus?.dirty || project.isDirty
                            ? "repository-title-changes"
                            : "repository-title-clean"
                        }
                      >
                        {repositoryStatus?.dirty || project.isDirty
                          ? repositoryStatus
                            ? `${repositoryStatus.changedFileCount}${appearancePreferences.repositoryStatusDensity === "compact" ? "" : " changes"}`
                            : "Changes"
                          : "Clean"}
                      </span>
                      {appearancePreferences.repositoryStatusDensity ===
                        "detailed" &&
                        appearancePreferences.showRepositoryLineTotals &&
                        repositoryStatus?.dirty && (
                          <span className="repository-title-lines">
                            <span className="diff-add">
                              +{repositoryStatus.additions.toLocaleString()}
                            </span>
                            <span className="diff-remove">
                              −{repositoryStatus.deletions.toLocaleString()}
                            </span>
                          </span>
                        )}
                      {Boolean(repositoryStatus?.ahead) && (
                        <span className="repository-title-ahead">
                          ↑{repositoryStatus?.ahead}
                        </span>
                      )}
                      {Boolean(repositoryStatus?.behind) && (
                        <span className="repository-title-behind">
                          ↓{repositoryStatus?.behind}
                        </span>
                      )}
                    </button>
                  ) : project && !isGit ? (
                    <span className="repo-state is-folder">Local</span>
                  ) : null}
                </div>
              </div>
            </div>
          </>
        )}
      </div>

      {managerMode && (
        <nav
          className="manager-navigation"
          aria-label="Simple workspace"
          data-tauri-drag-region="false"
        >
          {managerNavigation.map(({ view, label, icon: Icon }) => (
            <button
              key={view}
              type="button"
              className="manager-header-button"
              aria-current={managerView === view ? "page" : undefined}
              disabled={modeBusy || !onOpenManager}
              onClick={() => onOpenManager?.(view)}
              data-tauri-drag-region="false"
            >
              <Icon size={15} aria-hidden="true" />
              {label}
            </button>
          ))}
        </nav>
      )}

      <div className="titlebar-drag-space" data-tauri-drag-region />

      <div className="header-actions" data-tauri-drag-region="false">
        <ProfileSwitcher onBeforeSwitch={onBeforeProfileSwitch} />
        {!managerMode && project && (
          <>
            <ClientOnboarding
              key={project.id}
              projectId={project.id}
              projectName={project.name}
            />
            {showScheduler && (
              <button
                type="button"
                className={`icon-button titlebar-icon has-tooltip scheduler-header-button${schedulerOpen ? " is-active" : ""}`}
                onClick={onOpenScheduler}
                aria-label={
                  schedulerOpen
                    ? "Return to workspace from scheduled workflows"
                    : pendingScheduleCount > 0
                      ? `Open scheduled workflows, ${pendingScheduleCount} pending approval`
                      : "Open scheduled workflows"
                }
                aria-pressed={schedulerOpen}
                data-tooltip={
                  schedulerOpen ? "Back to workspace" : "Scheduled workflows"
                }
              >
                <CalendarClock size={16} />
                {pendingScheduleCount > 0 && (
                  <span className="titlebar-count">{pendingScheduleCount}</span>
                )}
              </button>
            )}
            {showWorkflow && (
              <button
                type="button"
                className={`icon-button titlebar-icon has-tooltip workflow-header-button${workflowOpen ? " is-active" : ""}`}
                onClick={onOpenWorkflow}
                aria-label={
                  workflowOpen
                    ? "Return to workspace from delivery workflow"
                    : "Open workflow and collaboration history"
                }
                aria-pressed={workflowOpen}
                data-tooltip={
                  workflowOpen ? "Back to workspace" : "Workflow history"
                }
              >
                <Route size={16} />
                {activeWorkflow && (
                  <span className="titlebar-count">
                    {
                      activeWorkflow.steps.filter(
                        (step) => step.state === "completed",
                      ).length
                    }
                  </span>
                )}
              </button>
            )}
            <button
              type="button"
              className={`icon-button titlebar-icon has-tooltip header-setup-button${projectSetupOpen ? " is-active" : ""}`}
              onClick={onOpenProjectSetup}
              aria-label={
                projectSetupOpen
                  ? "Return to workspace from Project Setup"
                  : "Open Project Setup — Agent & Skill Managers"
              }
              aria-pressed={projectSetupOpen}
              data-tooltip={
                projectSetupOpen
                  ? "Back to workspace"
                  : "Project Setup — Agent & Skill Managers"
              }
            >
              {projectSetupBusy ? (
                <LoaderCircle className="is-spinning" size={16} />
              ) : (
                <FolderCog size={16} />
              )}
              {setupCount !== null && (
                <span className="titlebar-count">{setupCount}</span>
              )}
            </button>
            {hasLiveSession && session ? (
              <div className="header-agent-control" ref={agentMenuRef}>
                <button
                  type="button"
                  className="header-profile-current"
                  onClick={() => setAgentMenuOpen((open) => !open)}
                  aria-haspopup="menu"
                  aria-expanded={agentMenuOpen}
                  aria-label={`Active agent ${session.agentProfileName}; start a new agent session`}
                  title={`${session.agentProfileName} · ${session.sandboxMode}`}
                >
                  <ShieldCheck size={14} aria-hidden="true" />
                  <span>{session.agentProfileName}</span>
                  <ChevronDown size={13} aria-hidden="true" />
                </button>
                {agentMenuOpen && (
                  <div
                    className="header-agent-menu"
                    role="menu"
                    aria-label="Start a new agent session"
                  >
                    <div className="header-agent-menu-heading">
                      <strong>New agent session</strong>
                      <small>The current session stays in history.</small>
                    </div>
                    {launchProfiles.map((profile) => (
                      <button
                        key={profile.id}
                        type="button"
                        role="menuitem"
                        disabled={
                          startingSession ||
                          runState === "running" ||
                          interactionBusy
                        }
                        onClick={() => {
                          setAgentMenuOpen(false);
                          onStartProfileSession(profile.id);
                        }}
                      >
                        <Play size={13} aria-hidden="true" />
                        <span>
                          <strong>{profile.name}</strong>
                          <small>
                            {profile.isDefault
                              ? "Default profile"
                              : profile.description}
                          </small>
                        </span>
                      </button>
                    ))}
                  </div>
                )}
              </div>
            ) : (
              <label
                className="header-profile-select has-tooltip"
                data-tooltip={
                  agentCatalogStatus === "loading"
                    ? "Loading project agents"
                    : agentCatalogStatus === "error"
                      ? "Project agents are unavailable"
                      : "Agent profile for the next session"
                }
              >
                <span className="sr-only">
                  Agent profile for the new session
                </span>
                <select
                  value={selectedProfile?.id ?? ""}
                  onChange={(event) =>
                    onSelectProfile(event.currentTarget.value)
                  }
                  disabled={
                    launchProfiles.length === 0 ||
                    agentCatalogStatus !== "ready" ||
                    runState === "running" ||
                    interactionBusy
                  }
                  aria-label="Agent profile for the new session"
                >
                  {!selectedProfile && (
                    <option value="">
                      {agentCatalogStatus === "error"
                        ? "Agents unavailable"
                        : profilesLoading || agentCatalogStatus === "loading"
                          ? "Loading agents…"
                          : launchProfiles.length === 0
                            ? "No active project agents"
                            : "Select an agent"}
                    </option>
                  )}
                  {launchProfiles.map((profile) => (
                    <option key={profile.id} value={profile.id}>
                      {profile.name}
                      {profile.isDefault ? " · default" : ""}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <button
              type="button"
              className="icon-button titlebar-icon has-tooltip"
              onClick={onRefresh}
              disabled={refreshing || runState === "running" || interactionBusy}
              aria-label="Refresh project status"
              data-tooltip="Refresh project status"
            >
              <RefreshCw
                className={refreshing ? "is-spinning" : ""}
                size={16}
              />
            </button>
            {!hasLiveSession && session && (
              <button
                className="button button-primary header-start-button has-tooltip tooltip-right"
                type="button"
                onClick={onStartSession}
                disabled={startingSession || interactionBusy}
                aria-label={
                  startingSession
                    ? "Starting Codex session"
                    : (project.setupState ?? "ready") !== "ready"
                      ? "Select or create an agent"
                      : `Start ${selectedProfile?.name ?? "Codex"} session`
                }
                data-tooltip={
                  startingSession
                    ? "Starting Codex session"
                    : (project.setupState ?? "ready") !== "ready"
                      ? "Select or create an agent"
                      : `Start ${selectedProfile?.name ?? "Codex"} session`
                }
              >
                {startingSession ? (
                  <LoaderCircle className="is-spinning" size={16} />
                ) : (
                  <Play size={15} fill="currentColor" />
                )}
                <span>
                  {startingSession
                    ? "Starting…"
                    : (project.setupState ?? "ready") !== "ready"
                      ? "Set up project"
                      : `Start ${selectedProfile?.name ?? "session"}`}
                </span>
              </button>
            )}
            <button
              className="icon-button titlebar-icon has-tooltip tooltip-right"
              type="button"
              onClick={onToggleRightPane}
              aria-controls="workspace-inspector"
              aria-expanded={rightPaneOpen}
              aria-label={rightPaneOpen ? "Hide inspector" : "Show inspector"}
              data-tooltip={rightPaneOpen ? "Hide inspector" : "Show inspector"}
            >
              {rightPaneOpen ? (
                <PanelRightClose size={16} />
              ) : (
                <PanelRightOpen size={16} />
              )}
            </button>
          </>
        )}
        {!managerMode && (
          <button
            type="button"
            className="icon-button titlebar-icon has-tooltip tooltip-right"
            onClick={onOpenCommandPalette}
            aria-label="Open command palette"
            data-tooltip="Command palette · ⌘K"
          >
            <Command size={16} />
          </button>
        )}
        <button
          type="button"
          className={`icon-button titlebar-icon settings-header-button has-tooltip tooltip-right${settingsOpen ? " is-active" : ""}`}
          onClick={onOpenSettings}
          aria-label={
            settingsOpen ? "Return to workspace from Settings" : "Open Settings"
          }
          aria-pressed={settingsOpen}
          data-tooltip={settingsOpen ? "Back to workspace" : "Settings"}
        >
          <Settings size={16} />
        </button>
        {onWorkspaceModeChange && (
          <div
            className="workspace-mode-switch"
            role="group"
            aria-label="Workspace mode"
            data-tauri-drag-region="false"
          >
            {(["manager", "advanced"] as const).map((mode) => (
              <button
                key={mode}
                className="manager-header-button manager-mode-button"
                type="button"
                aria-pressed={workspaceMode === mode}
                disabled={modeBusy}
                onClick={() => onWorkspaceModeChange(mode)}
                data-tauri-drag-region="false"
              >
                {mode === "manager" ? "Simple" : "Advanced"}
              </button>
            ))}
          </div>
        )}
      </div>
    </header>
  );
}

function repositoryStatusLabel(
  status: RepositoryStatus | null,
  project: Project,
  open: boolean,
) {
  const action = open
    ? "Hide the project repository inspector."
    : "Open the project repository.";
  if (!status) {
    return `${project.branch}, ${project.isDirty ? "uncommitted changes" : "clean"}. ${action}`;
  }
  const parts = [
    status.branch,
    status.dirty
      ? `${status.changedFileCount} uncommitted ${status.changedFileCount === 1 ? "file" : "files"}`
      : "clean working tree",
  ];
  if (status.ahead > 0) {
    parts.push(
      `${status.ahead} ${status.ahead === 1 ? "commit" : "commits"} ready to push`,
    );
  }
  if (status.behind > 0) {
    parts.push(
      `${status.behind} ${status.behind === 1 ? "commit" : "commits"} behind the remote`,
    );
  }
  return `${parts.join(", ")}. ${action}`;
}
