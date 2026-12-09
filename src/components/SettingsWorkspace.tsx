import {
  isManagerSetting,
  type WorkspaceMode,
} from "../modules/core/workspace-mode";
import { profileStorage } from "../modules/core/profile-storage";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import {
  ArrowLeft,
  ArchiveRestore,
  Check,
  CircleHelp,
  CloudCog,
  Cpu,
  ExternalLink,
  FolderCog,
  FileUp,
  FileText,
  GitBranch,
  Github,
  Globe2,
  Layers3,
  LockKeyhole,
  LoaderCircle,
  LogIn,
  Palette,
  RefreshCw,
  ServerCog,
  Settings,
  ShieldCheck,
  SquareTerminal,
  Trash2,
} from "lucide-react";
import type {
  AppearancePreferences,
  CliInstallStatus,
  Environment,
  MachinePermissionState,
  Project,
  ProjectMemoryStatus,
  ProjectStorageSummary,
  ProviderConnection,
  RuntimeCapacity,
  RuntimeProvider,
  SandboxLevel,
} from "../modules/core/types";
import { formatBytes, shortDate } from "../modules/core/format";
import { StackResizeHandle } from "./StackResizeHandle";
import { nativeLinkProps } from "./native-link";

export type SettingsView =
  | "runtime-providers"
  | "live-sessions"
  | "machine-permissions"
  | "command-line"
  | "detached-projects"
  | "appearance"
  | "help-about"
  | "runtime-assignment"
  | "project-memory"
  | "environments";

const CAPABILITY_LABELS: Record<string, string> = {
  streaming: "Streaming responses",
  approvals: "Native action approvals",
  file_changes: "Structured file changes",
  usage_reporting: "Usage telemetry",
  model_catalog: "Provider model catalog",
  per_turn_model_override: "Per-turn model selection",
  context_compaction: "Conversation compaction",
  session_resume: "Session resume",
  sandbox_enforcement: "Native sandbox enforcement",
  web_research: "Per-run web research",
  multi_agent_support: "Bounded multi-agent runs",
  structured_handoffs: "Structured handoffs",
};

const PROVIDER_SETUP_SPLIT_STORAGE_KEY = "cnerd:provider-setup-split";
const DEFAULT_PROVIDER_SETUP_SPLIT = 50;
const MIN_PROVIDER_SETUP_SPLIT = 30;
const MAX_PROVIDER_SETUP_SPLIT = 75;

interface SettingsWorkspaceProps {
  workspaceMode?: WorkspaceMode;
  initialView?: SettingsView;
  project: Project | null;
  providers: RuntimeProvider[];
  providerConnections?: ProviderConnection[];
  busy: boolean;
  error: string | null;
  runtimeChangeLocked: boolean;
  runtimeChangeLockedReason: string | null;
  appearancePreferences: AppearancePreferences;
  runtimeCapacity: RuntimeCapacity;
  capacityBusy: boolean;
  capacityError: string | null;
  detachedProjects: ProjectStorageSummary[];
  detachedLoading: boolean;
  detachedActionId: string | null;
  detachedError: string | null;
  detachedNotice: string | null;
  machinePermissionState?: MachinePermissionState | null;
  environments?: Environment[];
  cliInstallStatus?: CliInstallStatus | null;
  projectMemoryStatus?: ProjectMemoryStatus | null;
  projectMemoryBusy?: boolean;
  projectMemoryError?: string | null;
  localControlBusy?: boolean;
  localControlError?: string | null;
  onClose: () => void;
  onSetProjectDefault: (providerId: string) => Promise<void>;
  onAppearancePreferencesChange: (preferences: AppearancePreferences) => void;
  onMaxLiveSessionsChange: (value: number) => void;
  onManageLiveSessions: () => void;
  onReattachDetachedProject: (summary: ProjectStorageSummary) => void;
  onExportDetachedProject: (summary: ProjectStorageSummary) => void;
  onDeleteDetachedProject: (summary: ProjectStorageSummary) => void;
  onImportProjectArchive: () => void;
  onSetMachineCeiling?: (ceiling: SandboxLevel) => Promise<void>;
  onCreateEnvironment?: (name: string) => Promise<void>;
  onArchiveEnvironment?: (environment: Environment) => Promise<void>;
  onRemoveEnvironment?: (environment: Environment) => Promise<void>;
  onReconcileEnvironments?: () => Promise<void>;
  onInstallCli?: () => Promise<void>;
  onRemoveCli?: () => Promise<void>;
  onTestProviderConnection?: (
    connectionId: string,
    apiKey?: string,
    baseUrl?: string,
  ) => Promise<void>;
  onStartClaudeCliLogin?: () => Promise<void>;
  onSaveAnthropicPlatformKey?: (apiKey: string) => Promise<boolean>;
  onDeleteAnthropicPlatformKey?: () => Promise<boolean>;
  onSaveOpenAICompatibleConnection?: (
    connectionId: string | null,
    name: string,
    baseUrl: string,
  ) => Promise<boolean>;
  onEnableProjectMemory?: () => Promise<void>;
  onDisableProjectMemory?: () => Promise<void>;
  onPublishProjectDiscussions?: () => Promise<void>;
  onRevealProjectMemory?: () => void;
  onRemoveProjectMemory?: (confirmation: string) => Promise<boolean>;
  onOpenExternalUrl?: (url: string) => Promise<void>;
}

export function SettingsWorkspace({
  workspaceMode = "advanced",
  initialView = "runtime-providers",
  project,
  providers,
  providerConnections = [],
  busy,
  error,
  runtimeChangeLocked,
  runtimeChangeLockedReason,
  appearancePreferences,
  runtimeCapacity,
  capacityBusy,
  capacityError,
  detachedProjects,
  detachedLoading,
  detachedActionId,
  detachedError,
  detachedNotice,
  machinePermissionState = null,
  environments = [],
  cliInstallStatus = null,
  projectMemoryStatus = null,
  projectMemoryBusy = false,
  projectMemoryError = null,
  localControlBusy = false,
  localControlError = null,
  onClose,
  onSetProjectDefault,
  onAppearancePreferencesChange,
  onMaxLiveSessionsChange,
  onManageLiveSessions,
  onReattachDetachedProject,
  onExportDetachedProject,
  onDeleteDetachedProject,
  onImportProjectArchive,
  onSetMachineCeiling = async () => undefined,
  onCreateEnvironment = async () => undefined,
  onArchiveEnvironment = async () => undefined,
  onRemoveEnvironment = async () => undefined,
  onReconcileEnvironments = async () => undefined,
  onInstallCli = async () => undefined,
  onRemoveCli = async () => undefined,
  onTestProviderConnection = async () => undefined,
  onStartClaudeCliLogin = async () => undefined,
  onSaveAnthropicPlatformKey = async () => false,
  onDeleteAnthropicPlatformKey = async () => false,
  onSaveOpenAICompatibleConnection = async () => false,
  onEnableProjectMemory = async () => undefined,
  onDisableProjectMemory = async () => undefined,
  onPublishProjectDiscussions = async () => undefined,
  onRevealProjectMemory = () => undefined,
  onRemoveProjectMemory = async () => false,
  onOpenExternalUrl = async () => undefined,
}: SettingsWorkspaceProps) {
  const [selectedView, setView] = useState<SettingsView>(initialView);
  const view =
    workspaceMode === "manager" && !isManagerSetting(selectedView)
      ? "runtime-providers"
      : selectedView;
  const [globalProviderId, setGlobalProviderId] = useState(
    () => preferredProvider(providers)?.id ?? "",
  );
  const [projectProviderId, setProjectProviderId] = useState(
    project?.defaultProviderId ?? "",
  );
  const [providerSetupSplit, setProviderSetupSplit] = useState(
    loadProviderSetupSplit,
  );
  const availableProviders = useMemo(
    () => providers.filter((provider) => provider.availability === "available"),
    [providers],
  );
  const globalProvider =
    providers.find((provider) => provider.id === globalProviderId) ??
    preferredProvider(providers);
  const projectProvider =
    availableProviders.find((provider) => provider.id === projectProviderId) ??
    availableProviders.find(
      (provider) => provider.id === project?.defaultProviderId,
    ) ??
    availableProviders[0] ??
    null;

  useEffect(() => {
    setView(initialView);
  }, [initialView]);

  useEffect(() => {
    if (!globalProviderId && providers.length > 0) {
      setGlobalProviderId(preferredProvider(providers)?.id ?? providers[0].id);
    }
  }, [globalProviderId, providers]);

  useEffect(() => {
    setProjectProviderId(project?.defaultProviderId ?? "");
    if (!project && view === "runtime-assignment") setView("runtime-providers");
  }, [project, view]);

  useEffect(() => {
    profileStorage.setItem(
      PROVIDER_SETUP_SPLIT_STORAGE_KEY,
      String(Math.round(providerSetupSplit)),
    );
  }, [providerSetupSplit]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !busy) onClose();
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [busy, onClose]);

  const projectScopeLabel = project
    ? `Project Settings · ${project.name}`
    : "Project Settings · No project selected";

  return (
    <div className="settings-workspace">
      <section
        className="settings-dialog"
        role="main"
        aria-labelledby="settings-title"
      >
        <header className="decision-dialog-header settings-header">
          <div className="settings-heading">
            <button
              className="icon-button settings-back"
              type="button"
              onClick={onClose}
              disabled={busy}
              aria-label="Back to workspace"
              title="Back to workspace"
            >
              <ArrowLeft size={18} />
            </button>
            <div>
              <h2 id="settings-title">Settings</h2>
              <p>
                {view === "runtime-providers"
                  ? "Runtime availability for this CNerd Forge installation."
                  : view === "live-sessions"
                    ? "Control how many project sessions can remain live at the same time."
                    : view === "machine-permissions"
                      ? "Set the native upper bound for every provider and agent session."
                      : view === "command-line"
                        ? "Install the authenticated, human-operated cnerd command."
                        : view === "detached-projects"
                          ? "Review every project history CNERD is retaining outside the sidebar."
                          : view === "appearance"
                            ? "Control interface density without hiding the meaning of repository status."
                            : view === "help-about"
                              ? "Version, developer details, official links, and the open-source project."
                              : view === "project-memory"
                                ? `Control portable Discussion records for ${project?.name ?? "the selected project"}.`
                                : view === "environments"
                                  ? `Manage opt-in Git worktrees for ${project?.name ?? "the selected project"}.`
                                  : `Default runtime for new sessions in ${project?.name ?? "the selected project"}.`}
              </p>
            </div>
          </div>
        </header>

        <div className="settings-body">
          <nav className="settings-nav" aria-label="Settings categories">
            <section className="settings-nav-section">
              <h3>Global Settings</h3>
              <button
                type="button"
                className={`settings-nav-item${view === "live-sessions" ? " is-active" : ""}`}
                hidden={workspaceMode === "manager"}
                onClick={() => setView("live-sessions")}
                aria-current={view === "live-sessions" ? "page" : undefined}
              >
                <Layers3 size={16} aria-hidden="true" />
                <span>
                  <strong>Live Sessions</strong>
                  <small>
                    {runtimeCapacity.liveSessions.length}/
                    {runtimeCapacity.maxLiveSessions} currently live
                  </small>
                </span>
              </button>
              <button
                type="button"
                className={`settings-nav-item${view === "machine-permissions" ? " is-active" : ""}`}
                onClick={() => setView("machine-permissions")}
                aria-current={
                  view === "machine-permissions" ? "page" : undefined
                }
              >
                <LockKeyhole size={16} aria-hidden="true" />
                <span>
                  <strong>Machine Permissions</strong>
                  <small>
                    {machinePermissionState?.ceiling === "read_only"
                      ? "Read-only ceiling"
                      : "Workspace-write ceiling"}
                  </small>
                </span>
              </button>
              <button
                type="button"
                className={`settings-nav-item${view === "command-line" ? " is-active" : ""}`}
                hidden={workspaceMode === "manager"}
                onClick={() => setView("command-line")}
                aria-current={view === "command-line" ? "page" : undefined}
              >
                <SquareTerminal size={16} aria-hidden="true" />
                <span>
                  <strong>Command Line</strong>
                  <small>
                    {cliInstallStatus?.state === "installed"
                      ? `Installed v${cliInstallStatus.installedVersion}`
                      : "Explicit, user-selected install"}
                  </small>
                </span>
              </button>
              <button
                type="button"
                className={`settings-nav-item${view === "detached-projects" ? " is-active" : ""}`}
                onClick={() => setView("detached-projects")}
                aria-current={view === "detached-projects" ? "page" : undefined}
              >
                <ArchiveRestore size={16} aria-hidden="true" />
                <span>
                  <strong>Detached Projects</strong>
                  <small>
                    {detachedProjects.length === 0
                      ? "No retained projects"
                      : `${detachedProjects.length} retaining history`}
                  </small>
                </span>
              </button>
              <button
                type="button"
                className={`settings-nav-item${view === "runtime-providers" ? " is-active" : ""}`}
                onClick={() => setView("runtime-providers")}
                aria-current={view === "runtime-providers" ? "page" : undefined}
              >
                <Settings size={16} aria-hidden="true" />
                <span>
                  <strong>Runtime Providers</strong>
                  <small>Available and planned adapters</small>
                </span>
              </button>
              <button
                type="button"
                className={`settings-nav-item${view === "appearance" ? " is-active" : ""}`}
                onClick={() => setView("appearance")}
                aria-current={view === "appearance" ? "page" : undefined}
              >
                <Palette size={16} aria-hidden="true" />
                <span>
                  <strong>Appearance</strong>
                  <small>Repository status and interface density</small>
                </span>
              </button>
              <button
                type="button"
                className={`settings-nav-item${view === "help-about" ? " is-active" : ""}`}
                onClick={() => setView("help-about")}
                aria-current={view === "help-about" ? "page" : undefined}
              >
                <CircleHelp size={16} aria-hidden="true" />
                <span>
                  <strong>Help &amp; About</strong>
                  <small>Version, links, and credits</small>
                </span>
              </button>
            </section>

            <section
              className="settings-nav-section"
              hidden={workspaceMode === "manager"}
            >
              <h3 title={project?.workspacePath}>{projectScopeLabel}</h3>
              <button
                type="button"
                className={`settings-nav-item${view === "environments" ? " is-active" : ""}`}
                onClick={() => setView("environments")}
                disabled={!project}
                aria-current={view === "environments" ? "page" : undefined}
              >
                <GitBranch size={16} aria-hidden="true" />
                <span>
                  <strong>Environments</strong>
                  <small>
                    {project
                      ? `${environments.length} checkout${environments.length === 1 ? "" : "s"}`
                      : "Select a project first"}
                  </small>
                </span>
              </button>
              <button
                type="button"
                className={`settings-nav-item${view === "project-memory" ? " is-active" : ""}`}
                onClick={() => setView("project-memory")}
                disabled={!project}
                aria-current={view === "project-memory" ? "page" : undefined}
              >
                <FileText size={16} aria-hidden="true" />
                <span>
                  <strong>Project Memory</strong>
                  <small>
                    {projectMemoryStatus?.enabled
                      ? projectMemoryStatus.state === "ready"
                        ? "Portable Discussions enabled"
                        : `Portable save: ${projectMemoryStatus.state}`
                      : "Portable records disabled"}
                  </small>
                </span>
              </button>
              <button
                type="button"
                className={`settings-nav-item${view === "runtime-assignment" ? " is-active" : ""}`}
                onClick={() => setView("runtime-assignment")}
                disabled={!project}
                aria-current={
                  view === "runtime-assignment" ? "page" : undefined
                }
              >
                <FolderCog size={16} aria-hidden="true" />
                <span>
                  <strong>Runtime Assignment</strong>
                  <small>
                    {project
                      ? "Default for new sessions"
                      : "Select a project first"}
                  </small>
                </span>
              </button>
            </section>
          </nav>

          <section
            className="settings-content"
            aria-labelledby={`${view}-title`}
          >
            {view === "runtime-providers" ? (
              <ProviderSettingsPage
                id="runtime-providers"
                title="Runtime Providers"
                description="Inspect the provider adapters known to this installation. Planned adapters are visible for roadmap clarity but cannot run sessions yet."
                providers={providers}
                selectedProvider={globalProvider}
                selectedProviderId={globalProvider?.id ?? ""}
                busy={busy}
                onSelectProvider={setGlobalProviderId}
              >
                {globalProvider && (
                  <div
                    className="provider-settings-stack"
                    style={{
                      gridTemplateRows: `minmax(200px, ${providerSetupSplit}%) 9px minmax(0, 1fr)`,
                    }}
                  >
                    <ProviderDetails
                      provider={globalProvider}
                      scope="global"
                      connections={providerConnections.filter(
                        (connection) =>
                          connection.providerId === globalProvider.id,
                      )}
                      busy={busy}
                      error={error}
                      onTestProviderConnection={onTestProviderConnection}
                      onStartClaudeCliLogin={onStartClaudeCliLogin}
                      onSaveAnthropicPlatformKey={onSaveAnthropicPlatformKey}
                      onDeleteAnthropicPlatformKey={
                        onDeleteAnthropicPlatformKey
                      }
                      onSaveOpenAICompatibleConnection={
                        onSaveOpenAICompatibleConnection
                      }
                    />
                    <StackResizeHandle
                      label="Resize provider setup and capability matrix"
                      value={providerSetupSplit}
                      min={MIN_PROVIDER_SETUP_SPLIT}
                      max={MAX_PROVIDER_SETUP_SPLIT}
                      defaultValue={DEFAULT_PROVIDER_SETUP_SPLIT}
                      onResize={setProviderSetupSplit}
                    />
                    <div className="provider-capability-pane">
                      <ProviderCapabilityMatrix
                        providers={providers}
                        connections={providerConnections}
                      />
                    </div>
                  </div>
                )}
              </ProviderSettingsPage>
            ) : view === "live-sessions" ? (
              <LiveSessionsSettingsPage
                capacity={runtimeCapacity}
                busy={capacityBusy}
                error={capacityError}
                onChange={onMaxLiveSessionsChange}
                onManage={onManageLiveSessions}
              />
            ) : view === "machine-permissions" ? (
              <MachinePermissionSettingsPage
                state={machinePermissionState}
                busy={localControlBusy}
                error={localControlError}
                onChange={onSetMachineCeiling}
              />
            ) : view === "command-line" ? (
              <CommandLineSettingsPage
                status={cliInstallStatus}
                busy={localControlBusy}
                error={localControlError}
                onInstall={onInstallCli}
                onRemove={onRemoveCli}
              />
            ) : view === "detached-projects" ? (
              <DetachedProjectsSettingsPage
                projects={detachedProjects}
                loading={detachedLoading}
                actionId={detachedActionId}
                error={detachedError}
                notice={detachedNotice}
                onReattach={onReattachDetachedProject}
                onExport={onExportDetachedProject}
                onDelete={onDeleteDetachedProject}
                onImport={onImportProjectArchive}
              />
            ) : view === "appearance" ? (
              <AppearanceSettingsPage
                preferences={appearancePreferences}
                onChange={onAppearancePreferencesChange}
              />
            ) : view === "help-about" ? (
              <HelpAboutSettingsPage onOpenExternalUrl={onOpenExternalUrl} />
            ) : view === "environments" ? (
              <EnvironmentSettingsPage
                project={project}
                environments={environments}
                busy={localControlBusy}
                error={localControlError}
                onCreate={onCreateEnvironment}
                onArchive={onArchiveEnvironment}
                onRemove={onRemoveEnvironment}
                onReconcile={onReconcileEnvironments}
              />
            ) : view === "project-memory" ? (
              <ProjectMemorySettingsPage
                project={project}
                status={projectMemoryStatus}
                busy={projectMemoryBusy}
                error={projectMemoryError}
                onEnable={onEnableProjectMemory}
                onDisable={onDisableProjectMemory}
                onPublish={onPublishProjectDiscussions}
                onReveal={onRevealProjectMemory}
                onRemove={onRemoveProjectMemory}
              />
            ) : (
              <ProviderSettingsPage
                id="runtime-assignment"
                title="Runtime Assignment"
                description={`Choose the provider used by new sessions in ${project?.name ?? "the selected project"}. Existing sessions and saved history keep their original provider.`}
                providers={availableProviders}
                selectedProvider={projectProvider}
                selectedProviderId={projectProvider?.id ?? ""}
                currentProviderId={project?.defaultProviderId}
                busy={busy}
                onSelectProvider={setProjectProviderId}
              >
                {projectProvider && project && (
                  <ProviderDetails
                    provider={projectProvider}
                    scope="project"
                    current={projectProvider.id === project.defaultProviderId}
                    busy={busy}
                    locked={runtimeChangeLocked}
                    lockedReason={runtimeChangeLockedReason}
                    error={error}
                    onSetDefault={onSetProjectDefault}
                  />
                )}
              </ProviderSettingsPage>
            )}
          </section>
        </div>
      </section>
    </div>
  );
}

const ABOUT_WEBSITES = [
  { label: "cnerd.us", href: "https://cnerd.us" },
  { label: "cnerd.ai", href: "https://cnerd.ai" },
  { label: "michaelkintner.com", href: "https://michaelkintner.com" },
];

const ABOUT_SOCIAL_LINKS = [
  {
    label: "Facebook",
    href: "https://www.facebook.com/michael.kintner",
  },
  {
    label: "LinkedIn",
    href: "https://www.linkedin.com/in/michaelkintner/",
  },
  { label: "X", href: "https://x.com/mkintner" },
];

function AboutLink({
  label,
  href,
  onOpen,
}: {
  label: string;
  href: string;
  onOpen: (href: string) => void;
}) {
  return (
    <a {...nativeLinkProps(href, () => onOpen(href))}>
      <span>{label}</span>
      <ExternalLink size={13} aria-hidden="true" />
    </a>
  );
}

function HelpAboutSettingsPage({
  onOpenExternalUrl,
}: {
  onOpenExternalUrl: (url: string) => Promise<void>;
}) {
  const [openingHref, setOpeningHref] = useState<string | null>(null);
  const [linkError, setLinkError] = useState<string | null>(null);

  function openExternalUrl(url: string) {
    setOpeningHref(url);
    setLinkError(null);
    void onOpenExternalUrl(url)
      .catch((error) => {
        setLinkError(
          error instanceof Error
            ? error.message
            : "The link could not be opened in your default browser.",
        );
      })
      .finally(() => setOpeningHref(null));
  }

  return (
    <>
      <header className="settings-page-header">
        <span className="project-setup-eyebrow">Help</span>
        <h2 id="help-about-title">About CNerd Forge</h2>
        <p>
          Product details, official CNERD destinations, and the open-source
          project behind this installation.
        </p>
      </header>

      <div className="about-settings">
        <section
          className="local-control-card"
          aria-labelledby="about-app-title"
        >
          <div className="local-control-card-heading">
            <CircleHelp size={18} aria-hidden="true" />
            <div>
              <h3 id="about-app-title">CNerd Forge</h3>
              <p>Developed by CNERD — Michael Kintner</p>
            </div>
          </div>
          <dl className="local-control-facts about-product-facts">
            <div>
              <dt>Version</dt>
              <dd>v{__APP_VERSION__}</dd>
            </div>
            <div>
              <dt>Product</dt>
              <dd>CNerd Forge</dd>
            </div>
          </dl>
        </section>

        <section
          className="local-control-card"
          aria-labelledby="about-websites-title"
        >
          <div className="local-control-card-heading">
            <Globe2 size={18} aria-hidden="true" />
            <div>
              <h3 id="about-websites-title">Websites &amp; Connect</h3>
              <p>Official websites and Michael Kintner’s public profiles.</p>
            </div>
          </div>
          <div className="about-link-groups">
            <div>
              <h4>Websites</h4>
              <div className="about-link-list">
                {ABOUT_WEBSITES.map((link) => (
                  <AboutLink
                    key={link.href}
                    {...link}
                    onOpen={openExternalUrl}
                  />
                ))}
              </div>
            </div>
            <div>
              <h4>Connect</h4>
              <div className="about-link-list">
                {ABOUT_SOCIAL_LINKS.map((link) => (
                  <AboutLink
                    key={link.href}
                    {...link}
                    onOpen={openExternalUrl}
                  />
                ))}
              </div>
            </div>
          </div>
        </section>

        <section
          className="local-control-card"
          aria-labelledby="about-open-source-title"
        >
          <div className="local-control-card-heading">
            <Github size={18} aria-hidden="true" />
            <div>
              <h3 id="about-open-source-title">Open source</h3>
              <p>
                Explore the source, follow development, or contribute on GitHub.
              </p>
            </div>
          </div>
          <div className="about-featured-link">
            <AboutLink
              label="CNerd Forge Source Code"
              href="https://github.com/CNERDAI/cnerd-forge"
              onOpen={openExternalUrl}
            />
          </div>
        </section>
        <div className="settings-link-status" aria-live="polite">
          {openingHref && "Opening the selected destination…"}
          {linkError && (
            <span role="alert">
              {linkError} Try again or copy the address from the link.
            </span>
          )}
        </div>
      </div>
    </>
  );
}

function loadProviderSetupSplit() {
  const stored = Number(
    profileStorage.getItem(PROVIDER_SETUP_SPLIT_STORAGE_KEY),
  );
  return Number.isFinite(stored) &&
    stored >= MIN_PROVIDER_SETUP_SPLIT &&
    stored <= MAX_PROVIDER_SETUP_SPLIT
    ? stored
    : DEFAULT_PROVIDER_SETUP_SPLIT;
}

function MachinePermissionSettingsPage({
  state,
  busy,
  error,
  onChange,
}: {
  state: MachinePermissionState | null;
  busy: boolean;
  error: string | null;
  onChange: (ceiling: SandboxLevel) => Promise<void>;
}) {
  return (
    <>
      <header className="settings-page-header">
        <span className="project-setup-eyebrow">Global Settings</span>
        <h2 id="machine-permissions-title">Machine Permissions</h2>
        <p>
          This native ceiling is the hard upper bound for provider-driven
          sessions. A profile can request less access, never more; manual
          terminal commands remain explicitly human-operated.
        </p>
      </header>
      <section
        className="local-control-card"
        aria-labelledby="permission-ceiling-title"
      >
        <div className="local-control-card-heading">
          <ShieldCheck size={20} aria-hidden="true" />
          <div>
            <h3 id="permission-ceiling-title">Agent execution ceiling</h3>
            <p>
              This controls what an agent session may do automatically. Manual
              commands typed into CNERD’s human terminal are outside this
              ceiling and always stay under your direct control.
            </p>
          </div>
        </div>
        <fieldset
          className="permission-ceiling-options"
          disabled={busy || !state}
        >
          <legend>Maximum permission for new sessions</legend>
          <label>
            <input
              type="radio"
              name="machine-permission-ceiling"
              checked={state?.ceiling === "read_only"}
              onChange={() => void onChange("read_only")}
            />
            <span>
              <strong>Read-only</strong>
              <small>
                Agents may inspect files and run bounded read-only checks, but
                cannot write, delete, or change the selected environment.
              </small>
            </span>
          </label>
          <label>
            <input
              type="radio"
              name="machine-permission-ceiling"
              checked={state?.ceiling === "workspace_write"}
              onChange={() => void onChange("workspace_write")}
            />
            <span>
              <strong>Workspace write</strong>
              <small>
                Agents may write only inside the selected environment. Network,
                credentials, external services, and destructive actions still
                require an approval.
              </small>
            </span>
          </label>
        </fieldset>
        {state && state.blockingSessionIds.length > 0 && (
          <div className="settings-warning" role="status">
            <strong>Read-only is blocked by live writer sessions.</strong>
            <span>{state.blockingSessionIds.join(", ")}</span>
          </div>
        )}
        {error && (
          <p className="settings-inline-error" role="alert">
            {error}
          </p>
        )}
        <p className="settings-note">
          Lowering is refused while a workspace-write session is live. Raising
          this setting affects only sessions created afterward. Every profile is
          clamped to this ceiling, and a live writer keeps read-only unavailable
          until it finishes.
        </p>
      </section>
    </>
  );
}

function CommandLineSettingsPage({
  status,
  busy,
  error,
  onInstall,
  onRemove,
}: {
  status: CliInstallStatus | null;
  busy: boolean;
  error: string | null;
  onInstall: () => Promise<void>;
  onRemove: () => Promise<void>;
}) {
  const installed =
    status?.state === "installed" || status?.state === "update_available";
  return (
    <>
      <header className="settings-page-header">
        <span className="project-setup-eyebrow">Global Settings</span>
        <h2 id="command-line-title">Command Line</h2>
        <p>
          Install the version-locked <code>cnerd</code> command into a directory
          you choose. CNERD never edits your shell profile or PATH.
        </p>
      </header>
      <section
        className="local-control-card"
        aria-labelledby="cli-install-title"
      >
        <div className="local-control-card-heading">
          <SquareTerminal size={20} aria-hidden="true" />
          <div>
            <h3 id="cli-install-title">Human-operated local control</h3>
            <p>
              This is the bundled, authenticated CNERD control command—not a
              Codex or provider installation. Mutations require a controlling
              terminal and interactive confirmation.
            </p>
          </div>
        </div>
        <dl className="local-control-facts">
          <div>
            <dt>Bundled</dt>
            <dd>v{status?.bundledVersion ?? "0.1.70"}</dd>
          </div>
          <div>
            <dt>Installed</dt>
            <dd>
              {status?.installedVersion
                ? `v${status.installedVersion}`
                : "Not installed"}
            </dd>
          </div>
          <div>
            <dt>Location</dt>
            <dd title={status?.installedPath ?? undefined}>
              {status?.installedPath ?? "Choose during installation"}
            </dd>
          </div>
          <div>
            <dt>PATH</dt>
            <dd>{status?.pathOnPath ? "Available" : "Not detected"}</dd>
          </div>
        </dl>
        {status?.pathGuidance && (
          <pre className="cli-path-guidance">{status.pathGuidance}</pre>
        )}
        {error && (
          <p className="settings-inline-error" role="alert">
            {error}
          </p>
        )}
        <div className="settings-action-row">
          <button
            className="button button-primary"
            type="button"
            disabled={busy}
            onClick={() => void onInstall()}
          >
            {busy ? (
              <LoaderCircle className="spin" size={14} />
            ) : (
              <SquareTerminal size={14} />
            )}
            {installed ? "Update or Move…" : "Install…"}
          </button>
          <button
            className="button button-danger"
            type="button"
            disabled={busy || !installed}
            onClick={() => void onRemove()}
          >
            Remove
          </button>
        </div>
        <p className="settings-note">
          Choose a directory already on PATH, or add the displayed directory to
          PATH yourself. The installer never overwrites an existing command or
          edits shell profiles. The app must be running for application
          commands; only <code>cnerd app open</code> launches it explicitly.
        </p>
      </section>
    </>
  );
}

function EnvironmentSettingsPage({
  project,
  environments,
  busy,
  error,
  onCreate,
  onArchive,
  onRemove,
  onReconcile,
}: {
  project: Project | null;
  environments: Environment[];
  busy: boolean;
  error: string | null;
  onCreate: (name: string) => Promise<void>;
  onArchive: (environment: Environment) => Promise<void>;
  onRemove: (environment: Environment) => Promise<void>;
  onReconcile: () => Promise<void>;
}) {
  const [name, setName] = useState("");
  const canCreate = project?.workspaceKind === "git" && name.trim().length > 0;
  return (
    <>
      <header className="settings-page-header environments-settings-header">
        <span className="project-setup-eyebrow">Project Settings</span>
        <h2 id="environments-title">Environments</h2>
        <p>
          The primary checkout remains the default. A managed worktree is an
          isolated directory for a task: it starts at the current HEAD, uses a
          dedicated branch, and is stored in application data. Creation requires
          a completely clean Git repository so existing edits are never moved.
        </p>
        <button
          className="button button-secondary"
          type="button"
          disabled={busy || !project}
          onClick={() => void onReconcile()}
        >
          <RefreshCw className={busy ? "spin" : ""} size={14} /> Reconcile
        </button>
      </header>
      {error && (
        <p className="settings-inline-error" role="alert">
          {error}
        </p>
      )}
      {project?.workspaceKind === "git" ? (
        <form
          className="environment-create-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (!canCreate) return;
            const nextName = name.trim();
            setName("");
            void onCreate(nextName);
          }}
        >
          <label>
            <span>Managed worktree name</span>
            <input
              value={name}
              onChange={(event) => setName(event.currentTarget.value)}
              placeholder="Feature or task name"
              disabled={busy}
            />
          </label>
          <button
            className="button button-primary"
            type="submit"
            disabled={busy || !canCreate}
          >
            <GitBranch size={14} /> Create Worktree
          </button>
        </form>
      ) : (
        <section className="environment-git-requirement" role="status">
          <GitBranch size={18} aria-hidden="true" />
          <div>
            <strong>Managed environments require a Git project</strong>
            <p>
              This project is not a Git checkout, so CNERD cannot create a safe
              branch or worktree here. Open a Git project to use Reconcile,
              Create Worktree, Archive, and Remove; the primary files remain
              available without any conversion.
            </p>
          </div>
        </section>
      )}
      <section className="environment-list" aria-label="Project environments">
        {environments.map((environment) => (
          <article className="environment-row" key={environment.id}>
            <GitBranch size={18} aria-hidden="true" />
            <div>
              <strong>{environment.name}</strong>
              <span title={environment.workspacePath}>
                {environment.workspacePath}
              </span>
              <small>
                {environment.kind === "primary"
                  ? "Primary checkout"
                  : (environment.branch ?? "Managed worktree")}
                {" · "}
                {environment.state.replace(/_/g, " ")}
              </small>
              {environment.lastError && (
                <small className="environment-error">
                  {environment.lastError}
                </small>
              )}
            </div>
            <div className="environment-row-actions">
              {environment.kind === "managed_worktree" &&
                environment.state === "ready" && (
                  <button
                    className="button button-secondary"
                    type="button"
                    disabled={busy}
                    onClick={() => void onArchive(environment)}
                  >
                    Archive…
                  </button>
                )}
              {environment.kind === "managed_worktree" &&
                !["removed", "creating"].includes(environment.state) && (
                  <button
                    className="button button-danger"
                    type="button"
                    disabled={busy}
                    onClick={() => void onRemove(environment)}
                  >
                    Remove…
                  </button>
                )}
            </div>
          </article>
        ))}
        {environments.length === 0 && (
          <p className="detached-projects-empty">
            No environment data is available for this project.
          </p>
        )}
      </section>
    </>
  );
}

function ProviderCapabilityMatrix({
  providers,
  connections,
}: {
  providers: RuntimeProvider[];
  connections: ProviderConnection[];
}) {
  const available = providers.filter(
    (provider) => provider.capabilities.length > 0,
  );
  const columns: Array<{
    provider: RuntimeProvider;
    connection: ProviderConnection | null;
  }> = available.flatMap(
    (
      provider,
    ): Array<{
      provider: RuntimeProvider;
      connection: ProviderConnection | null;
    }> => {
      const providerConnections = connections.filter(
        (connection) => connection.providerId === provider.id,
      );
      return providerConnections.length > 0
        ? providerConnections.map((connection) => ({ provider, connection }))
        : [{ provider, connection: null }];
    },
  );
  return (
    <section
      className="provider-capability-matrix"
      aria-labelledby="provider-capability-title"
    >
      <div className="local-control-card-heading">
        <ServerCog size={20} aria-hidden="true" />
        <div>
          <h3 id="provider-capability-title">Capability matrix</h3>
          <p>
            Support is enforced before launch; runtime health is reported
            separately above.
          </p>
        </div>
      </div>
      <div className="capability-table-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Capability</th>
              {columns.map(({ provider, connection }) => (
                <th
                  scope="col"
                  key={`${provider.id}:${connection?.id ?? "provider"}`}
                >
                  <span>{provider.name}</span>
                  {connection && <small>{connection.name}</small>}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {Object.entries(CAPABILITY_LABELS).map(([capability, label]) => (
              <tr key={capability}>
                <th scope="row">{label}</th>
                {columns.map(({ provider, connection }) => {
                  const support = provider.capabilities.find(
                    (entry) => entry.capability === capability,
                  );
                  return (
                    <td
                      key={`${provider.id}:${connection?.id ?? "provider"}`}
                      data-level={support?.level ?? "unsupported"}
                      data-provider={
                        connection
                          ? `${provider.name} · ${connection.name}`
                          : provider.name
                      }
                      title={support?.reason ?? undefined}
                    >
                      <strong>
                        {support?.level === "full"
                          ? "Full"
                          : support?.level === "limited"
                            ? "Limited"
                            : "Unsupported"}
                      </strong>
                      {support?.reason && <small>{support.reason}</small>}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function ProjectMemorySettingsPage({
  project,
  status,
  busy,
  error,
  onEnable,
  onDisable,
  onPublish,
  onReveal,
  onRemove,
}: {
  project: Project | null;
  status: ProjectMemoryStatus | null;
  busy: boolean;
  error: string | null;
  onEnable: () => Promise<void>;
  onDisable: () => Promise<void>;
  onPublish: () => Promise<void>;
  onReveal: () => void;
  onRemove: (confirmation: string) => Promise<boolean>;
}) {
  const [removing, setRemoving] = useState(false);
  const [confirmation, setConfirmation] = useState("");
  return (
    <>
      <header className="settings-page-header">
        <span className="project-setup-eyebrow">Project Settings</span>
        <h2 id="project-memory-title">Project Memory</h2>
        <p>
          Keep approved Project Decisions and collaborative Discussion results
          with the project folder so they survive detachment or a new CNERD
          installation.
        </p>
      </header>

      <section
        className="settings-page-body project-memory-settings"
        aria-labelledby="project-memory-title"
      >
        {!project || !status ? (
          <p className="settings-empty">
            Select a project to manage its portable record.
          </p>
        ) : (
          <>
            <div className="project-memory-status-card">
              <div>
                <span className={`workflow-state is-${status.state}`}>
                  {status.enabled
                    ? status.state.replace(/-/g, " ")
                    : "Disabled"}
                </span>
                <strong>{status.relativePath}/</strong>
                <small>
                  {status.lastSyncedAt
                    ? `Last saved ${shortDate(status.lastSyncedAt)}`
                    : "No portable write has completed"}
                </small>
              </div>
              <button
                className="button button-secondary"
                type="button"
                onClick={onReveal}
                disabled={busy || !status.enabled}
              >
                Reveal folder
              </button>
            </div>

            {project.workspaceKind === "git" && !status.enabled && (
              <p className="settings-notice">
                Enabling visible portable memory creates repository changes.
                CNERD will not edit .gitignore, commit, or publish them.
              </p>
            )}
            {(error || status.error) && (
              <p className="workflow-error" role="alert">
                {error ?? status.error}
              </p>
            )}

            <div className="settings-action-row">
              {!status.enabled ? (
                <button
                  className="button button-primary"
                  type="button"
                  onClick={() => void onEnable()}
                  disabled={busy}
                >
                  Enable portable memory
                </button>
              ) : (
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={() => void onDisable()}
                  disabled={busy}
                >
                  Disable future writes
                </button>
              )}
              <button
                className="button button-secondary"
                type="button"
                onClick={() => void onPublish()}
                disabled={
                  busy || !status.enabled || status.eligibleBackfillCount === 0
                }
              >
                Publish existing Discussions
                {status.eligibleBackfillCount > 0
                  ? ` (${status.eligibleBackfillCount})`
                  : ""}
              </button>
            </div>

            <section className="project-memory-danger-zone">
              <h3>Remove portable record</h3>
              <p>
                This moves only the verified {status.relativePath} directory and
                .cnerd/project-memory.v1.json to Trash. Source images,
                documents, AGENTS.md, and other .cnerd files stay in place.
              </p>
              {!removing ? (
                <button
                  className="button button-secondary"
                  type="button"
                  disabled={busy}
                  onClick={() => setRemoving(true)}
                >
                  Remove portable record…
                </button>
              ) : (
                <div className="typed-confirmation">
                  <label>
                    Type <strong>REMOVE PORTABLE MEMORY</strong>
                    <input
                      value={confirmation}
                      onChange={(event) =>
                        setConfirmation(event.currentTarget.value)
                      }
                      autoFocus
                    />
                  </label>
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={() => {
                      setRemoving(false);
                      setConfirmation("");
                    }}
                    disabled={busy}
                  >
                    Cancel
                  </button>
                  <button
                    className="button button-danger"
                    type="button"
                    disabled={busy || confirmation !== "REMOVE PORTABLE MEMORY"}
                    onClick={() =>
                      void onRemove(confirmation).then((removed) => {
                        if (removed) {
                          setRemoving(false);
                          setConfirmation("");
                        }
                      })
                    }
                  >
                    Move verified record to Trash
                  </button>
                </div>
              )}
            </section>
          </>
        )}
      </section>
    </>
  );
}

function DetachedProjectsSettingsPage({
  projects,
  loading,
  actionId,
  error,
  notice,
  onReattach,
  onExport,
  onDelete,
  onImport,
}: {
  projects: ProjectStorageSummary[];
  loading: boolean;
  actionId: string | null;
  error: string | null;
  notice: string | null;
  onReattach: (summary: ProjectStorageSummary) => void;
  onExport: (summary: ProjectStorageSummary) => void;
  onDelete: (summary: ProjectStorageSummary) => void;
  onImport: () => void;
}) {
  const totalBytes = projects.reduce(
    (total, project) => total + project.estimatedStorageBytes,
    0,
  );
  return (
    <>
      <header className="settings-page-header detached-projects-header">
        <span className="project-setup-eyebrow">Global Settings</span>
        <h2 id="detached-projects-title">Detached Projects</h2>
        <p>
          Retained history is always visible here. Reattach it, export it, or
          permanently reclaim its database storage.
        </p>
        <button
          className="button button-secondary"
          type="button"
          onClick={onImport}
          disabled={loading || actionId !== null}
        >
          <FileUp size={15} aria-hidden="true" />
          Import History Archive…
        </button>
      </header>

      {error && (
        <p className="settings-inline-error" role="alert">
          {error}
        </p>
      )}
      {notice && (
        <p className="settings-inline-notice" role="status">
          {notice}
        </p>
      )}

      {loading ? (
        <div className="detached-projects-empty" aria-live="polite">
          <LoaderCircle className="spin" size={18} />
          Measuring retained project history…
        </div>
      ) : projects.length === 0 ? (
        <div className="detached-projects-empty">
          <ArchiveRestore size={24} aria-hidden="true" />
          <strong>No detached projects</strong>
          <span>
            Removing a project with retained history will list it here.
          </span>
        </div>
      ) : (
        <section
          className="detached-projects-list"
          aria-label="Retained detached projects"
        >
          <div className="detached-projects-total">
            <strong>{projects.length} detached</strong>
            <span>About {formatBytes(totalBytes)} retained in SQLite</span>
          </div>
          {projects.map((summary) => {
            const working = actionId === summary.project.id;
            return (
              <article
                className="detached-project-row"
                key={summary.project.id}
              >
                <ArchiveRestore size={18} aria-hidden="true" />
                <div className="detached-project-copy">
                  <strong>{summary.project.name}</strong>
                  <span title={summary.project.workspacePath}>
                    {summary.project.workspacePath}
                  </span>
                  <small>
                    Detached{" "}
                    {summary.detachedAt
                      ? shortDate(summary.detachedAt)
                      : "recently"}
                    {" · "}
                    {summary.sessionCount} sessions · {summary.runCount} runs ·
                    about {formatBytes(summary.estimatedStorageBytes)}
                  </small>
                </div>
                <div className="detached-project-actions">
                  <button
                    className="button button-primary"
                    type="button"
                    disabled={actionId !== null}
                    onClick={() => onReattach(summary)}
                  >
                    {working ? (
                      <LoaderCircle className="spin" size={14} />
                    ) : null}
                    Reattach…
                  </button>
                  <button
                    className="button button-secondary"
                    type="button"
                    disabled={actionId !== null}
                    onClick={() => onExport(summary)}
                  >
                    Export…
                  </button>
                  <button
                    className="button button-danger"
                    type="button"
                    disabled={actionId !== null}
                    onClick={() => onDelete(summary)}
                  >
                    <Trash2 size={14} aria-hidden="true" />
                    Delete Data…
                  </button>
                </div>
              </article>
            );
          })}
        </section>
      )}
    </>
  );
}

function LiveSessionsSettingsPage({
  capacity,
  busy,
  error,
  onChange,
  onManage,
}: {
  capacity: RuntimeCapacity;
  busy: boolean;
  error: string | null;
  onChange: (value: number) => void;
  onManage: () => void;
}) {
  return (
    <>
      <header className="settings-page-header">
        <span className="project-setup-eyebrow">Global Settings</span>
        <h2 id="live-sessions-title">Live Sessions</h2>
        <p>
          Keep multiple OpenAI or Claude sessions running, including sessions
          from the same project. Saved history does not count toward this limit.
        </p>
      </header>

      <section
        className="appearance-settings live-project-settings"
        aria-labelledby="live-session-limit-title"
      >
        <div className="appearance-setting-heading">
          <div>
            <h3 id="live-session-limit-title">Simultaneous sessions</h3>
            <p>
              {capacity.liveSessions.length} of {capacity.maxLiveSessions} live
              now. New installations default to 2; the maximum is 5.
            </p>
          </div>
        </div>

        <fieldset className="live-project-limit-options" disabled={busy}>
          <legend>Maximum live sessions</legend>
          {[1, 2, 3, 4, 5].map((value) => (
            <label key={value}>
              <input
                type="radio"
                name="maximum-live-sessions"
                value={value}
                checked={capacity.maxLiveSessions === value}
                onChange={() => onChange(value)}
              />
              <span>{value}</span>
            </label>
          ))}
        </fieldset>

        {error && (
          <p className="settings-inline-error" role="alert">
            {error}
          </p>
        )}
        <p className="settings-note">
          CNERD closes only completed delivery-workflow sessions when advancing
          to the next stage. For every other session—and when lowering this
          limit—you choose which idle session to close.
        </p>
        <button
          className="button button-secondary live-project-manage-button"
          type="button"
          onClick={onManage}
          disabled={busy || capacity.liveSessions.length === 0}
        >
          Manage Live Sessions
        </button>
      </section>
    </>
  );
}

function AppearanceSettingsPage({
  preferences,
  onChange,
}: {
  preferences: AppearancePreferences;
  onChange: (preferences: AppearancePreferences) => void;
}) {
  const update = (change: Partial<AppearancePreferences>) =>
    onChange({ ...preferences, ...change });
  return (
    <>
      <header className="settings-page-header">
        <span className="project-setup-eyebrow">Global Settings</span>
        <h2 id="appearance-title">Appearance</h2>
        <p>
          Choose how much repository information appears in the title bar and
          project list. Labels and symbols remain available alongside color.
        </p>
      </header>

      <section
        className="appearance-settings"
        aria-labelledby="repository-display-title"
      >
        <div className="appearance-setting-heading">
          <div>
            <h3 id="repository-display-title">Repository status</h3>
            <p>Detailed is recommended for clear Git and GitHub awareness.</p>
          </div>
        </div>

        <fieldset className="appearance-density-options">
          <legend>Title-bar detail</legend>
          {(
            [
              [
                "detailed",
                "Detailed",
                "Branch, changed files, line totals, and synchronization.",
              ],
              [
                "compact",
                "Compact",
                "Branch, changed-file count, and synchronization.",
              ],
              [
                "hidden",
                "Hidden",
                "Hide repository status from the title bar.",
              ],
            ] as const
          ).map(([value, label, description]) => (
            <label key={value}>
              <input
                type="radio"
                name="repository-status-density"
                value={value}
                checked={preferences.repositoryStatusDensity === value}
                onChange={() => update({ repositoryStatusDensity: value })}
              />
              <span>
                <strong>{label}</strong>
                <small>{description}</small>
              </span>
            </label>
          ))}
        </fieldset>

        <div className="appearance-toggle-list">
          <label>
            <span>
              <strong>Show addition and deletion totals</strong>
              <small>
                Display green +XX and red −XX totals in Detailed mode.
              </small>
            </span>
            <input
              type="checkbox"
              checked={preferences.showRepositoryLineTotals}
              onChange={(event) =>
                update({
                  showRepositoryLineTotals: event.currentTarget.checked,
                })
              }
              disabled={preferences.repositoryStatusDensity !== "detailed"}
            />
          </label>
          <label>
            <span>
              <strong>Show repository status in the project sidebar</strong>
              <small>
                Append an explicit change count instead of an unexplained
                warning dot.
              </small>
            </span>
            <input
              type="checkbox"
              checked={preferences.showSidebarRepositoryStatus}
              onChange={(event) =>
                update({
                  showSidebarRepositoryStatus: event.currentTarget.checked,
                })
              }
            />
          </label>
        </div>
      </section>
    </>
  );
}

interface ProviderSettingsPageProps {
  id: SettingsView;
  title: string;
  description: string;
  providers: RuntimeProvider[];
  selectedProvider: RuntimeProvider | null;
  selectedProviderId: string;
  currentProviderId?: string;
  busy: boolean;
  onSelectProvider: (providerId: string) => void;
  children: ReactNode;
}

function ProviderSettingsPage({
  id,
  title,
  description,
  providers,
  selectedProvider,
  selectedProviderId,
  currentProviderId,
  busy,
  onSelectProvider,
  children,
}: ProviderSettingsPageProps) {
  return (
    <>
      <header className="settings-page-header">
        <span className="project-setup-eyebrow">
          {id === "runtime-providers" ? "Global Settings" : "Project Settings"}
        </span>
        <h2 id={`${id}-title`}>{title}</h2>
        <p>{description}</p>
      </header>

      <div className="settings-provider-layout">
        <nav className="profile-list settings-provider-list" aria-label={title}>
          {providers.length > 0 ? (
            providers.map((provider) => {
              const active = provider.id === selectedProviderId;
              const current = provider.id === currentProviderId;
              return (
                <button
                  className={`profile-list-item provider-list-item${active ? " is-active" : ""}`}
                  type="button"
                  key={provider.id}
                  onClick={() => onSelectProvider(provider.id)}
                  disabled={busy}
                  aria-current={active ? "true" : undefined}
                >
                  <span className="profile-list-icon" aria-hidden="true">
                    <ProviderIcon runtimeKind={provider.runtimeKind} />
                  </span>
                  <span>
                    <strong>{provider.name}</strong>
                    <small>{provider.description}</small>
                  </span>
                  <span
                    className={`provider-list-status${current ? " is-current" : provider.availability === "available" ? " is-available" : " is-planned"}`}
                  >
                    {current
                      ? "Current"
                      : provider.availability === "available"
                        ? "Available"
                        : "Planned"}
                  </span>
                </button>
              );
            })
          ) : (
            <div className="settings-provider-empty">
              No runtime providers are available for this scope.
            </div>
          )}
        </nav>

        {selectedProvider ? (
          children
        ) : (
          <div className="profile-editor profile-editor-empty">
            No runtime provider is selected.
          </div>
        )}
      </div>
    </>
  );
}

interface ProviderDetailsProps {
  provider: RuntimeProvider;
  scope: "global" | "project";
  current?: boolean;
  busy?: boolean;
  locked?: boolean;
  lockedReason?: string | null;
  error?: string | null;
  onSetDefault?: (providerId: string) => Promise<void>;
  connections?: ProviderConnection[];
  onTestProviderConnection?: (
    connectionId: string,
    apiKey?: string,
    baseUrl?: string,
  ) => Promise<void>;
  onStartClaudeCliLogin?: () => Promise<void>;
  onSaveAnthropicPlatformKey?: (apiKey: string) => Promise<boolean>;
  onDeleteAnthropicPlatformKey?: () => Promise<boolean>;
  onSaveOpenAICompatibleConnection?: (
    connectionId: string | null,
    name: string,
    baseUrl: string,
  ) => Promise<boolean>;
}

function ProviderDetails({
  provider,
  scope,
  current = false,
  busy = false,
  locked = false,
  lockedReason,
  error,
  onSetDefault,
  connections = [],
  onTestProviderConnection,
  onStartClaudeCliLogin,
  onSaveAnthropicPlatformKey,
  onDeleteAnthropicPlatformKey,
  onSaveOpenAICompatibleConnection,
}: ProviderDetailsProps) {
  const available = provider.availability === "available";
  const [platformKey, setPlatformKey] = useState("");
  const [testingConnectionId, setTestingConnectionId] = useState<string | null>(
    null,
  );
  const [startingClaudeLogin, setStartingClaudeLogin] = useState(false);
  const platformConnection = connections.find(
    (connection) => connection.id === "anthropic-platform",
  );
  const compatibleConnections = connections.filter(
    (connection) => connection.providerId === "openai-compatible",
  );
  const [selectedCompatibleId, setSelectedCompatibleId] = useState<
    string | null
  >(compatibleConnections[0]?.id ?? null);
  const [editingNewCompatible, setEditingNewCompatible] = useState(false);
  const compatibleConnection = compatibleConnections.find(
    (connection) => connection.id === selectedCompatibleId,
  );
  const [compatibleName, setCompatibleName] = useState("");
  const [compatibleBaseUrl, setCompatibleBaseUrl] = useState("");

  useEffect(() => {
    if (provider.id !== "openai-compatible") return;
    if (editingNewCompatible) return;
    if (
      (!selectedCompatibleId && compatibleConnections.length > 0) ||
      (selectedCompatibleId &&
        !compatibleConnections.some(
          (connection) => connection.id === selectedCompatibleId,
        ))
    ) {
      setSelectedCompatibleId(compatibleConnections[0]?.id ?? null);
    }
  }, [
    provider.id,
    selectedCompatibleId,
    compatibleConnections,
    editingNewCompatible,
  ]);

  useEffect(() => {
    if (provider.id !== "openai-compatible") return;
    setCompatibleName(
      compatibleConnection?.name ?? "OpenAI-compatible endpoint",
    );
    setCompatibleBaseUrl(compatibleConnection?.baseUrl ?? "");
  }, [
    provider.id,
    selectedCompatibleId,
    compatibleConnection?.name,
    compatibleConnection?.baseUrl,
  ]);

  function addCompatibleConnection() {
    setEditingNewCompatible(true);
    setSelectedCompatibleId(null);
    setCompatibleName("");
    setCompatibleBaseUrl("");
  }

  async function savePlatformKey() {
    if (!platformKey.trim() || !onSaveAnthropicPlatformKey) return;
    if (await onSaveAnthropicPlatformKey(platformKey)) setPlatformKey("");
  }

  async function saveCompatibleConnection() {
    if (
      !compatibleName.trim() ||
      !compatibleBaseUrl.trim() ||
      !onSaveOpenAICompatibleConnection
    ) {
      return;
    }
    await onSaveOpenAICompatibleConnection(
      selectedCompatibleId,
      compatibleName.trim(),
      compatibleBaseUrl.trim(),
    );
  }

  async function testConnection(connectionId: string) {
    if (!onTestProviderConnection || testingConnectionId) return;
    setTestingConnectionId(connectionId);
    try {
      if (connectionId === "anthropic-platform") {
        await onTestProviderConnection(
          connectionId,
          platformKey.trim() || undefined,
        );
      } else if (connectionId.startsWith("openai-compatible-")) {
        await onTestProviderConnection(
          connectionId,
          undefined,
          compatibleBaseUrl.trim() || undefined,
        );
      } else {
        await onTestProviderConnection(connectionId);
      }
    } finally {
      setTestingConnectionId(null);
    }
  }

  async function startClaudeLogin() {
    if (!onStartClaudeCliLogin || startingClaudeLogin) return;
    setStartingClaudeLogin(true);
    try {
      await onStartClaudeCliLogin();
    } finally {
      setStartingClaudeLogin(false);
    }
  }

  return (
    <section className="profile-editor provider-editor settings-provider-detail">
      <div className="profile-editor-heading">
        <span className="profile-editor-icon" aria-hidden="true">
          <ProviderIcon runtimeKind={provider.runtimeKind} />
        </span>
        <div>
          <span className="profile-role-label">
            {available ? "Available adapter" : "Planned adapter"}
          </span>
          <h3>{provider.name}</h3>
          <p>{provider.description}</p>
        </div>
      </div>

      <div
        className={`profile-contract provider-status-panel${available ? " is-available" : " is-planned"}`}
      >
        {available ? (
          <ShieldCheck size={15} aria-hidden="true" />
        ) : (
          <CloudCog size={15} aria-hidden="true" />
        )}
        <div>
          <strong>
            {available
              ? "Implemented in this build"
              : "Not available in this build"}
          </strong>
          <p>{provider.unavailableReason ?? provider.setupSummary}</p>
        </div>
      </div>

      <dl className="provider-metadata">
        <div>
          <dt>Runtime</dt>
          <dd>{runtimeKindLabel(provider.runtimeKind)}</dd>
        </div>
        <div>
          <dt>Setup boundary</dt>
          <dd>{provider.setupSummary}</dd>
        </div>
      </dl>

      <section
        className="provider-capabilities"
        aria-labelledby={`${scope}-${provider.id}-capabilities-title`}
      >
        <h4 id={`${scope}-${provider.id}-capabilities-title`}>
          Capability contract
        </h4>
        {provider.capabilities.length > 0 ? (
          <ul>
            {provider.capabilities.map((support) => (
              <li
                key={support.capability}
                className={`is-${support.level}`}
                title={support.reason ?? undefined}
              >
                {support.level === "full" ? (
                  <Check size={13} aria-hidden="true" />
                ) : (
                  <CloudCog size={13} aria-hidden="true" />
                )}
                <span>
                  {CAPABILITY_LABELS[support.capability] ?? support.capability}
                  <small>
                    {support.level === "full"
                      ? "Full"
                      : support.level === "limited"
                        ? `Limited${support.reason ? ` — ${support.reason}` : ""}`
                        : `Unavailable${support.reason ? ` — ${support.reason}` : ""}`}
                  </small>
                </span>
              </li>
            ))}
          </ul>
        ) : (
          <p>
            Capabilities will appear after this adapter is implemented and
            verified.
          </p>
        )}
      </section>

      {scope === "global" && provider.id === "anthropic" && (
        <section
          className="provider-connection-settings"
          aria-labelledby="anthropic-connections-title"
        >
          <div>
            <h4 id="anthropic-connections-title">Claude connections</h4>
            <p>
              Claude CLI uses its existing local login. Platform keys are stored
              only in macOS Keychain and are never written to SQLite.
            </p>
          </div>
          <div className="provider-connection-statuses">
            {connections.map((connection) => {
              const isCli = connection.id === "claude-cli";
              const isPlatform = connection.id === "anthropic-platform";
              const displayedReady =
                connection.lastTestSucceeded ?? connection.authenticated;
              const testNeedsKey =
                isPlatform &&
                !platformKey.trim() &&
                !platformConnection?.authenticated;
              return (
                <article
                  key={connection.id}
                  aria-busy={
                    testingConnectionId === connection.id ||
                    (isCli && startingClaudeLogin)
                  }
                >
                  <span
                    className={`runtime-state-dot ${
                      displayedReady ? "is-ready" : "is-failed"
                    }`}
                    aria-hidden="true"
                  />
                  <div aria-live="polite">
                    <strong>{connection.name}</strong>
                    <small>
                      {connection.statusDetail ?? connection.setupSummary}
                    </small>
                  </div>
                  <div className="provider-connection-actions">
                    {isCli && !connection.authenticated && (
                      <button
                        className="button button-secondary provider-connection-test"
                        type="button"
                        aria-label="Sign in to Claude CLI"
                        disabled={
                          busy ||
                          startingClaudeLogin ||
                          testingConnectionId !== null
                        }
                        onClick={() => void startClaudeLogin()}
                      >
                        {startingClaudeLogin ? (
                          <LoaderCircle className="is-spinning" size={13} />
                        ) : (
                          <LogIn size={13} />
                        )}
                        Sign in
                      </button>
                    )}
                    <button
                      className="button button-secondary provider-connection-test"
                      type="button"
                      aria-label={`Test ${connection.name}`}
                      title={
                        testNeedsKey
                          ? "Enter a Platform API key below before testing."
                          : undefined
                      }
                      disabled={
                        busy ||
                        startingClaudeLogin ||
                        testingConnectionId !== null ||
                        testNeedsKey
                      }
                      onClick={() => void testConnection(connection.id)}
                    >
                      {testingConnectionId === connection.id ? (
                        <LoaderCircle className="is-spinning" size={13} />
                      ) : (
                        <RefreshCw size={13} />
                      )}
                      Test
                    </button>
                  </div>
                </article>
              );
            })}
          </div>
          <div className="provider-key-field">
            <label htmlFor="anthropic-platform-key">
              Anthropic Platform API key
            </label>
            <input
              id="anthropic-platform-key"
              type="password"
              value={platformKey}
              onChange={(event) => setPlatformKey(event.currentTarget.value)}
              placeholder="sk-ant-…"
              autoComplete="off"
              spellCheck={false}
              disabled={busy}
              aria-describedby="anthropic-platform-key-help"
            />
            <small id="anthropic-platform-key-help">
              Enter a key to test it without saving. Save it to Keychain only
              when you want CNERD to use it for sessions.
            </small>
          </div>
          {error && (
            <p className="settings-inline-error" role="alert">
              {error}
            </p>
          )}
          <div className="provider-key-actions">
            <button
              className="button button-secondary"
              type="button"
              disabled={
                busy ||
                !platformConnection?.authenticated ||
                !onDeleteAnthropicPlatformKey
              }
              onClick={() => void onDeleteAnthropicPlatformKey?.()}
            >
              Remove stored key
            </button>
            <button
              className="button button-primary"
              type="button"
              disabled={busy || !platformKey.trim()}
              onClick={() => void savePlatformKey()}
            >
              {busy ? (
                <LoaderCircle className="is-spinning" size={15} />
              ) : (
                <ShieldCheck size={15} />
              )}
              Save to Keychain
            </button>
          </div>
        </section>
      )}

      {scope === "global" && provider.id === "openai-compatible" && (
        <section
          className="provider-connection-settings"
          aria-labelledby="openai-compatible-connection-title"
        >
          <div>
            <h4 id="openai-compatible-connection-title">Model connections</h4>
            <p>
              Enter the API base URL ending in /v1. CNerd Forge verifies both
              /health and /v1/models before saving it. No API key is stored.
            </p>
          </div>
          {compatibleConnections.length > 0 && (
            <label className="provider-key-field">
              <span>Connection</span>
              <select
                value={selectedCompatibleId ?? ""}
                onChange={(event) => {
                  setEditingNewCompatible(false);
                  setSelectedCompatibleId(event.currentTarget.value);
                }}
                disabled={busy}
              >
                {compatibleConnections.map((connection) => (
                  <option key={connection.id} value={connection.id}>
                    {connection.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          {compatibleConnection && (
            <div className="provider-connection-statuses is-single">
              <article
                aria-busy={
                  testingConnectionId === compatibleConnection.id || busy
                }
              >
                <span
                  className={`runtime-state-dot ${
                    (compatibleConnection.lastTestSucceeded ??
                    compatibleConnection.authenticated)
                      ? "is-ready"
                      : "is-failed"
                  }`}
                  aria-hidden="true"
                />
                <div aria-live="polite">
                  <strong>{compatibleConnection.name}</strong>
                  <small>
                    {compatibleConnection.statusDetail ??
                      compatibleConnection.setupSummary}
                  </small>
                </div>
              </article>
            </div>
          )}
          <div className="provider-compatible-fields">
            <div className="provider-key-field">
              <label htmlFor="openai-compatible-name">Connection name</label>
              <input
                id="openai-compatible-name"
                type="text"
                value={compatibleName}
                onChange={(event) =>
                  setCompatibleName(event.currentTarget.value)
                }
                placeholder="ASUS GX10 · SparkInfer"
                autoComplete="off"
                disabled={busy}
              />
            </div>
            <div className="provider-key-field">
              <label htmlFor="openai-compatible-base-url">Base URL</label>
              <input
                id="openai-compatible-base-url"
                type="url"
                inputMode="url"
                value={compatibleBaseUrl}
                onChange={(event) =>
                  setCompatibleBaseUrl(event.currentTarget.value)
                }
                placeholder="http://192.168.4.50:8000/v1"
                autoComplete="url"
                spellCheck={false}
                disabled={busy}
                aria-describedby="openai-compatible-base-url-help"
              />
              <small id="openai-compatible-base-url-help">
                For the tested GX10: http://192.168.4.50:8000/v1
              </small>
            </div>
          </div>
          {error && (
            <p className="settings-inline-error" role="alert">
              {error}
            </p>
          )}
          <div className="provider-key-actions">
            <button
              className="button button-secondary"
              type="button"
              disabled={
                busy ||
                testingConnectionId !== null ||
                !compatibleBaseUrl.trim()
              }
              onClick={() =>
                void testConnection(
                  selectedCompatibleId ?? "openai-compatible-draft",
                )
              }
            >
              {testingConnectionId ===
              (selectedCompatibleId ?? "openai-compatible-draft") ? (
                <LoaderCircle className="is-spinning" size={15} />
              ) : (
                <RefreshCw size={15} />
              )}
              Test connection
            </button>
            <button
              className="button button-primary"
              type="button"
              disabled={
                busy || !compatibleName.trim() || !compatibleBaseUrl.trim()
              }
              onClick={() => void saveCompatibleConnection()}
            >
              {busy ? (
                <LoaderCircle className="is-spinning" size={15} />
              ) : (
                <ShieldCheck size={15} />
              )}
              Save and verify
            </button>
            <button
              className="button button-secondary"
              type="button"
              disabled={busy}
              onClick={addCompatibleConnection}
            >
              Add connection
            </button>
          </div>
        </section>
      )}

      {scope === "project" && (
        <>
          {locked && lockedReason && (
            <p className="settings-runtime-lock" role="status">
              {lockedReason}
            </p>
          )}
          {error && (
            <p className="decision-form-error profile-form-error" role="alert">
              {error}
            </p>
          )}
          <div className="profile-editor-actions provider-editor-actions">
            <span>
              Changes affect new sessions only. Existing history is never
              rewritten.
            </span>
            <button
              className="button button-primary"
              type="button"
              onClick={() => void onSetDefault?.(provider.id)}
              disabled={busy || locked || current || !available}
            >
              {busy ? (
                <LoaderCircle className="is-spinning" size={15} />
              ) : (
                <Check size={15} />
              )}
              {busy
                ? "Saving…"
                : current
                  ? "Current project default"
                  : locked
                    ? "Run in progress"
                    : "Use for new sessions"}
            </button>
          </div>
        </>
      )}

      {scope === "global" && (
        <p className="settings-provider-scope-note">
          {available
            ? "This provider can be assigned from Project Settings."
            : "This roadmap entry is informational until its adapter and setup flow are implemented."}
        </p>
      )}
    </section>
  );
}

function preferredProvider(providers: RuntimeProvider[]) {
  return (
    providers.find((provider) => provider.recommended) ?? providers[0] ?? null
  );
}

function ProviderIcon({ runtimeKind }: { runtimeKind: string }) {
  if (runtimeKind === "local_process") return <Cpu size={16} />;
  if (runtimeKind === "configurable_endpoint") return <ServerCog size={16} />;
  return <CloudCog size={16} />;
}

function runtimeKindLabel(runtimeKind: string) {
  switch (runtimeKind) {
    case "local_process":
      return "Local process";
    case "configurable_endpoint":
      return "Configurable endpoint";
    case "remote_api":
      return "Remote API";
    default:
      return runtimeKind;
  }
}
