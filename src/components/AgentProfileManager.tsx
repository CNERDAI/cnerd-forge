import { confirmAction } from "../modules/core/confirm";
import {
  FormEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";
import {
  Archive,
  Bot,
  Check,
  Copy,
  Crown,
  FlaskConical,
  Hammer,
  Library,
  Link2,
  LoaderCircle,
  Map,
  Plus,
  RotateCcw,
  ScanSearch,
  Search,
  ShieldCheck,
  Sparkles,
  Trash2,
  Undo2,
  Unlink,
  X,
} from "lucide-react";
import type {
  AgentLibraryEntry,
  AgentExecutionTarget,
  AgentProfile,
  AskCodexHistoryEntry,
  DefinitionProposal,
  ProviderConnection,
  RuntimeModel,
  RuntimeProvider,
} from "../modules/core/types";
import { DEFAULT_CODEX_EXECUTION_TARGET } from "../modules/core/types";
import { DefinitionQuality } from "./DefinitionQuality";
import { ExecutionTargetFields } from "./ExecutionTargetFields";

const EMPTY_AGENT_LIBRARY: AgentLibraryEntry[] = [];

export interface EditableProfileConfiguration {
  name: string;
  description: string;
  instructions: string;
  additionalInstructions: string;
  sandboxMode: AgentProfile["sandboxMode"];
  contextFileLimit: number;
  contextTokenBudget: number;
  runSeconds: number;
  toolCallLimit: number;
  defaultExecutionTarget: AgentExecutionTarget | null;
}

interface AgentProfileManagerProps {
  open?: boolean;
  embedded?: boolean;
  startCreating?: boolean;
  projectName: string;
  profiles: AgentProfile[];
  library?: AgentLibraryEntry[];
  selectedProfileId: string | null;
  busy: boolean;
  runtimeBusy?: boolean;
  error: string | null;
  providers?: RuntimeProvider[];
  connections?: ProviderConnection[];
  modelsByTarget?: Record<string, RuntimeModel[]>;
  modelCatalogErrors?: Record<string, string | null>;
  modelCatalogLoading?: Record<string, boolean>;
  onRetryModels?: (providerId: string, connectionId: string) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onReloadLibrary?: () => void;
  onClose?: () => void;
  onSelect: (profileId: string) => void;
  onSave: (
    profileId: string,
    configuration: EditableProfileConfiguration,
  ) => Promise<boolean>;
  onCreate: (configuration: EditableProfileConfiguration) => Promise<boolean>;
  onReset: (profileId: string) => Promise<void>;
  onSetState: (
    profileId: string,
    state: "active" | "archived",
  ) => Promise<void>;
  onDelete: (profileId: string) => Promise<boolean>;
  onSetDefault: (profileId: string) => Promise<void>;
  onSetLink?: (profileId: string, linked: boolean) => Promise<void>;
  onCopyToProject?: (profileId: string, replace: boolean) => Promise<void>;
  onMaterialize?: (profileId: string) => Promise<void>;
  onRequestAiProposal?: (
    profile: AgentProfile | null,
    draft: EditableProfileConfiguration,
    changeRequest: string,
    draftFingerprint: string,
  ) => Promise<DefinitionProposal>;
  onSetProposalState?: (
    proposalId: string,
    state: "used" | "rejected",
  ) => Promise<void>;
  askCodexReplay?: AskCodexHistoryEntry | null;
  onAskCodexReplayConsumed?: () => void;
}

export function AgentProfileManager(props: AgentProfileManagerProps) {
  const { open = true, embedded = false, busy, onClose } = props;
  useEffect(() => {
    if (!open || embedded) return;
    const keydown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !busy) onClose?.();
    };
    window.addEventListener("keydown", keydown);
    return () => window.removeEventListener("keydown", keydown);
  }, [busy, embedded, onClose, open]);
  if (!open) return null;
  const panel = <AgentProfilesPanel {...props} />;
  if (embedded) return panel;
  return (
    <div
      className="dialog-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !busy) onClose?.();
      }}
    >
      <section
        className="profile-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="profile-dialog-title"
      >
        <header className="decision-dialog-header profile-dialog-header">
          <div>
            <h2 id="profile-dialog-title">CNERD project profiles</h2>
            <p>
              Protected workflow roles and local CNERD Library agents for{" "}
              {props.projectName}.
            </p>
          </div>
          <button
            className="icon-button"
            type="button"
            onClick={onClose}
            disabled={busy}
            aria-label="Close project profiles"
          >
            <X size={17} />
          </button>
        </header>
        {panel}
      </section>
    </div>
  );
}

export function AgentProfilesPanel({
  projectName,
  profiles,
  library = EMPTY_AGENT_LIBRARY,
  selectedProfileId,
  busy,
  runtimeBusy = false,
  startCreating = false,
  error,
  providers = [],
  connections = [],
  modelsByTarget = {},
  modelCatalogErrors = {},
  modelCatalogLoading = {},
  onRetryModels,
  onDirtyChange,
  onReloadLibrary,
  onSelect,
  onSave,
  onCreate,
  onReset,
  onSetState,
  onDelete,
  onSetDefault,
  onSetLink,
  onCopyToProject,
  onMaterialize,
  onRequestAiProposal,
  onSetProposalState,
  askCodexReplay = null,
  onAskCodexReplayConsumed,
}: AgentProfileManagerProps) {
  const [creating, setCreating] = useState(startCreating);
  const [listScope, setListScope] = useState<"project" | "library">(() =>
    library.some((entry) => entry.profile.id === selectedProfileId)
      ? "library"
      : "project",
  );
  const catalogProfiles = useMemo(
    () => [
      ...profiles,
      ...library
        .map((entry) => entry.profile)
        .filter(
          (libraryProfile) =>
            !profiles.some((profile) => profile.id === libraryProfile.id),
        ),
    ],
    [library, profiles],
  );
  const selectedProfile = useMemo(
    () =>
      catalogProfiles.find((profile) => profile.id === selectedProfileId) ??
      profiles.find((profile) => profile.state === "active") ??
      library.find((entry) => entry.profile.state === "active")?.profile ??
      null,
    [catalogProfiles, library, profiles, selectedProfileId],
  );
  const suggestedExecutionTarget =
    selectedProfile?.defaultExecutionTarget ??
    profiles.find((profile) => profile.isDefault)?.defaultExecutionTarget ??
    DEFAULT_CODEX_EXECUTION_TARGET;
  const [draft, setDraft] = useState<EditableProfileConfiguration>(() =>
    emptyDraft(startCreating ? suggestedExecutionTarget : null),
  );
  const [savedDraft, setSavedDraft] = useState<EditableProfileConfiguration>(
    () => emptyDraft(startCreating ? suggestedExecutionTarget : null),
  );
  const [notice, setNotice] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [confirmArchive, setConfirmArchive] = useState(false);
  const [deleteTargetId, setDeleteTargetId] = useState<string | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    profileId: string;
    scope: "project" | "library";
    x: number;
    y: number;
  } | null>(null);
  const [aiRequestOpen, setAiRequestOpen] = useState(false);
  const [changeRequest, setChangeRequest] = useState("");
  const [aiBusy, setAiBusy] = useState(false);
  const [proposal, setProposal] = useState<DefinitionProposal | null>(null);
  const [proposalError, setProposalError] = useState<string | null>(null);
  const [undoDraft, setUndoDraft] =
    useState<EditableProfileConfiguration | null>(null);
  const askCodexButtonRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!selectedProfile || creating) return;
    const next = draftForProfile(selectedProfile);
    setDraft(next);
    setSavedDraft(next);
    setConfirmArchive(false);
    setNotice(null);
    setProposal(null);
    setProposalError(null);
    setAiRequestOpen(false);
  }, [creating, selectedProfile]);

  useEffect(() => {
    if (creating) {
      setListScope("library");
    } else if (
      selectedProfileId &&
      library.some((entry) => entry.profile.id === selectedProfileId)
    ) {
      setListScope("library");
    } else if (
      selectedProfileId &&
      profiles.some((profile) => profile.id === selectedProfileId)
    ) {
      setListScope("project");
    }
  }, [creating, library, profiles, selectedProfileId]);

  useEffect(() => {
    if (!askCodexReplay || askCodexReplay.targetKind !== "session-profile") {
      return;
    }
    if (!askCodexReplay.targetId) {
      const next = {
        ...emptyDraft(suggestedExecutionTarget),
        name: askCodexReplay.baseName,
        description: askCodexReplay.baseDescription,
        instructions: askCodexReplay.baseInstructions,
      };
      setCreating(true);
      setDraft(next);
      setSavedDraft(next);
      setChangeRequest(askCodexReplay.question);
      setAiRequestOpen(true);
      setProposal(null);
      setProposalError(null);
      onAskCodexReplayConsumed?.();
      return;
    }
    const target = catalogProfiles.find(
      (profile) => profile.id === askCodexReplay.targetId,
    );
    if (!target) {
      if (!busy) {
        setNotice(
          `The original agent ${askCodexReplay.targetName} is no longer available. The question remains in History for copying.`,
        );
        onAskCodexReplayConsumed?.();
      }
      return;
    }
    if (selectedProfile?.id !== target.id) {
      onSelect(target.id);
      return;
    }
    const next = draftForProfile(target);
    setCreating(false);
    setDraft(next);
    setSavedDraft(next);
    setChangeRequest(askCodexReplay.question);
    setAiRequestOpen(true);
    setProposal(null);
    setProposalError(null);
    onAskCodexReplayConsumed?.();
  }, [
    askCodexReplay,
    busy,
    onAskCodexReplayConsumed,
    onSelect,
    catalogProfiles,
    selectedProfile,
    suggestedExecutionTarget,
  ]);

  const dirty = JSON.stringify(draft) !== JSON.stringify(savedDraft);
  const unsavedDraft =
    dirty ||
    aiBusy ||
    Boolean(proposal || (aiRequestOpen && changeRequest.trim()));
  useEffect(() => {
    onDirtyChange?.(unsavedDraft);
    return () => onDirtyChange?.(false);
  }, [unsavedDraft, onDirtyChange]);
  const activeProfiles = profiles.filter(
    (profile) => profile.state === "active",
  );
  const archivedProfiles = profiles.filter(
    (profile) => profile.state === "archived",
  );
  const normalizedSearchQuery = searchQuery.trim().toLocaleLowerCase();
  const visibleActiveProfiles = activeProfiles.filter((profile) =>
    profileMatchesSearch(profile, normalizedSearchQuery),
  );
  const visibleArchivedProfiles = archivedProfiles.filter((profile) =>
    profileMatchesSearch(profile, normalizedSearchQuery),
  );
  const visibleLibrary = library.filter((entry) =>
    profileMatchesSearch(entry.profile, normalizedSearchQuery),
  );
  const visibleProjectCount = visibleActiveProfiles.length;
  const linkedLibraryAgentCount = library.filter(
    (entry) => entry.linked,
  ).length;
  const portableLibraryAgentCount = library.filter(
    (entry) => entry.projectState === "exact",
  ).length;
  const editingProfile = creating ? null : selectedProfile;
  const editingProjectFile = editingProfile?.kind === "project-file";
  const selectedLibraryEntry = editingProfile
    ? (library.find((entry) => entry.profile.id === editingProfile.id) ?? null)
    : null;
  const selectedLibraryAttachmentState = selectedLibraryEntry
    ? (selectedLibraryEntry.projectState ??
      (selectedLibraryEntry.linked ? "linked" : "missing"))
    : null;
  const linkedToProject =
    editingProfile?.kind === "builtin" ||
    profiles.some((profile) => profile.id === editingProfile?.id);
  const deleteTarget = catalogProfiles.find(
    (profile) => profile.id === deleteTargetId,
  );

  useEffect(() => {
    if (!contextMenu) return;
    const closeOnPointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (
        !(target instanceof Element) ||
        !target.closest(".profile-context-menu")
      ) {
        setContextMenu(null);
      }
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setContextMenu(null);
      }
    };
    const closeOnBlur = () => setContextMenu(null);
    document.addEventListener("pointerdown", closeOnPointerDown);
    document.addEventListener("keydown", closeOnEscape);
    window.addEventListener("blur", closeOnBlur);
    return () => {
      document.removeEventListener("pointerdown", closeOnPointerDown);
      document.removeEventListener("keydown", closeOnEscape);
      window.removeEventListener("blur", closeOnBlur);
    };
  }, [contextMenu]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    const wasCreating = creating;
    setNotice(null);
    if (!draft.defaultExecutionTarget) {
      setNotice("Select a provider before saving this agent profile.");
      return;
    }
    const saved = wasCreating
      ? await onCreate(draft)
      : editingProfile
        ? await onSave(editingProfile.id, draft)
        : false;
    if (saved) {
      setSavedDraft(draft);
      setCreating(false);
      setNotice(
        wasCreating
          ? "Library agent created. Link it to a project when it is ready."
          : editingProfile?.kind === "custom"
            ? "Agent changes saved to the local CNERD Library."
            : "Project profile changes saved.",
      );
    }
  }

  function startCreate() {
    if (dirty || busy) return;
    const next = emptyDraft(suggestedExecutionTarget);
    setDraft(next);
    setSavedDraft(next);
    setCreating(true);
    setListScope("library");
    setContextMenu(null);
    setDeleteTargetId(null);
    setNotice(null);
  }

  function selectListScope(scope: "project" | "library") {
    if (dirty) {
      setNotice(
        "Save or discard the current edits before switching libraries.",
      );
      return;
    }
    setListScope(scope);
    setCreating(false);
    const nextProfile =
      scope === "library"
        ? (library.find((entry) => entry.profile.state === "active")?.profile ??
          library[0]?.profile)
        : (activeProfiles.find((profile) => profile.isDefault) ??
          activeProfiles[0] ??
          archivedProfiles[0]);
    if (nextProfile && nextProfile.id !== editingProfile?.id) {
      onSelect(nextProfile.id);
    }
  }

  function showProfileMenu(
    profile: AgentProfile,
    scope: "project" | "library",
    clientX: number,
    clientY: number,
  ) {
    if (dirty && profile.id !== editingProfile?.id) {
      setNotice("Save or discard the current edits before switching profiles.");
      return;
    }
    setCreating(false);
    onSelect(profile.id);
    setContextMenu({
      profileId: profile.id,
      scope,
      x: Math.max(8, Math.min(clientX, window.innerWidth - 214)),
      y: Math.max(
        8,
        Math.min(
          clientY,
          window.innerHeight - (scope === "library" ? 220 : 176),
        ),
      ),
    });
  }

  function openProfileMenu(
    profile: AgentProfile,
    scope: "project" | "library",
    event: ReactMouseEvent<HTMLButtonElement>,
  ) {
    event.preventDefault();
    event.stopPropagation();
    showProfileMenu(profile, scope, event.clientX, event.clientY);
  }

  function openProfileMenuFromKeyboard(
    profile: AgentProfile,
    scope: "project" | "library",
    event: ReactKeyboardEvent<HTMLButtonElement>,
  ) {
    if (
      event.key !== "ContextMenu" &&
      !(event.shiftKey && event.key === "F10")
    ) {
      return;
    }
    event.preventDefault();
    const bounds = event.currentTarget.getBoundingClientRect();
    showProfileMenu(profile, scope, bounds.left + 24, bounds.top + 24);
  }

  async function duplicateProfile(profile: AgentProfile) {
    setContextMenu(null);
    setDeleteTargetId(null);
    const duplicate = duplicateDraftForProfile(profile, catalogProfiles);
    const created = await onCreate(duplicate);
    if (created) {
      setCreating(false);
      setNotice(`Duplicated ${profile.name} as ${duplicate.name}.`);
    }
  }

  async function deleteProfile() {
    if (!deleteTarget) return;
    const deleted = await onDelete(deleteTarget.id);
    if (deleted) {
      setDeleteTargetId(null);
      setContextMenu(null);
    }
  }

  async function setProfileLink(profileId: string, linked: boolean) {
    if (!onSetLink) return;
    await onSetLink(profileId, linked);
    setContextMenu(null);
  }

  async function setPortableCopy(entry: AgentLibraryEntry) {
    const attachmentState =
      entry.projectState ?? (entry.linked ? "linked" : "missing");
    if (attachmentState === "exact") return;
    if (attachmentState === "linked") {
      if (!onMaterialize) return;
      await onMaterialize(entry.profile.id);
      setNotice(`${entry.profile.name} is now a portable project file.`);
      return;
    }
    const replace =
      attachmentState === "modified" || attachmentState === "update-available";
    if (
      replace &&
      !(await confirmAction(
        attachmentState === "modified"
          ? `Replace the project-owned ${entry.profile.name} file with the current CNERD Library version? A verified backup will be kept.`
          : `Install the available ${entry.profile.name} update into this project? A verified backup will be kept.`,
      ))
    ) {
      return;
    }
    if (!onCopyToProject) return;
    await onCopyToProject(entry.profile.id, replace);
    setNotice(`${entry.profile.name} was copied into the project.`);
  }

  function discardDraft() {
    setDraft(savedDraft);
    setUndoDraft(null);
    setProposal(null);
    setProposalError(null);
    setAiRequestOpen(false);
    setNotice("Unsaved changes discarded.");
  }

  function closeAiRequest() {
    askCodexButtonRef.current?.focus();
    setAiRequestOpen(false);
  }

  async function requestProposal() {
    if (!onRequestAiProposal || !changeRequest.trim()) return;
    setAiBusy(true);
    setProposalError(null);
    try {
      const fingerprint = await fingerprintDraft(draft);
      const nextProposal = await onRequestAiProposal(
        editingProfile,
        draft,
        changeRequest.trim(),
        fingerprint,
      );
      if (creating) {
        await onSetProposalState?.(nextProposal.id, "used");
        setUndoDraft(draft);
        setDraft({
          ...draft,
          name: nextProposal.proposedName,
          description: nextProposal.proposedDescription,
          instructions: nextProposal.proposedInstructions,
        });
        setProposal(null);
        setChangeRequest("");
        setNotice(
          "Codex filled the agent identity and detailed instructions. Review them, then Create profile.",
        );
      } else {
        setProposal(nextProposal);
      }
      setAiRequestOpen(false);
    } catch (requestError) {
      setProposalError(localErrorMessage(requestError));
    } finally {
      setAiBusy(false);
    }
  }

  async function applyProposal() {
    if (!proposal) return;
    const currentFingerprint = await fingerprintDraft(draft);
    if (currentFingerprint !== proposal.draftFingerprint) {
      setProposalError(
        "The draft changed while the proposal was running. Copy changes manually or request a fresh proposal.",
      );
      return;
    }
    setUndoDraft(draft);
    setDraft({
      ...draft,
      name: proposal.proposedName,
      description: proposal.proposedDescription,
      ...(editingProfile?.kind === "builtin"
        ? { additionalInstructions: proposal.proposedInstructions }
        : { instructions: proposal.proposedInstructions }),
    });
    await onSetProposalState?.(proposal.id, "used");
    setProposal(null);
    setNotice(
      editingProfile?.kind === "custom"
        ? "AI proposal added to the draft. Review it, then Save to CNERD Library."
        : "AI proposal added to the draft. Review it, then save the project profile.",
    );
  }

  async function rejectProposal() {
    if (!proposal) return;
    await onSetProposalState?.(proposal.id, "rejected");
    setProposal(null);
    setNotice("AI proposal rejected. Your draft was not changed.");
  }

  return (
    <div className="profile-dialog-body agent-center-profile-body">
      <div className="profile-compact-selector">
        <div
          className="profile-scope-tabs is-compact"
          role="tablist"
          aria-label="Agent sources"
        >
          <button
            type="button"
            role="tab"
            aria-selected={listScope === "project"}
            className={listScope === "project" ? "is-active" : undefined}
            onClick={() => selectListScope("project")}
          >
            Project <span>{activeProfiles.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={listScope === "library"}
            className={listScope === "library" ? "is-active" : undefined}
            onClick={() => selectListScope("library")}
          >
            CNERD Library <span>{library.length}</span>
          </button>
        </div>
        <AgentSearch
          value={searchQuery}
          onChange={setSearchQuery}
          resultCount={
            listScope === "project"
              ? visibleProjectCount
              : visibleLibrary.length
          }
        />
        <label>
          <span>Agent</span>
          <select
            value={creating ? "__new__" : (editingProfile?.id ?? "")}
            disabled={busy}
            onChange={(event) => {
              if (dirty) {
                setNotice(
                  "Save or discard the current edits before switching profiles.",
                );
                return;
              }
              if (event.currentTarget.value === "__new__") {
                startCreate();
              } else {
                setCreating(false);
                onSelect(event.currentTarget.value);
              }
            }}
          >
            <option value="__new__">+ New library agent</option>
            <optgroup label="Project profiles">
              {visibleActiveProfiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {profile.name}
                  {profile.isDefault ? " · default" : ""}
                </option>
              ))}
            </optgroup>
            {visibleArchivedProfiles.length > 0 && (
              <optgroup label="Archived project profiles">
                {visibleArchivedProfiles.map((profile) => (
                  <option key={profile.id} value={profile.id}>
                    {profile.name}
                  </option>
                ))}
              </optgroup>
            )}
            {visibleLibrary.length > 0 && (
              <optgroup label={`CNERD Library · ${library.length} total`}>
                {visibleLibrary.map((entry) => (
                  <option
                    key={`library-${entry.profile.id}`}
                    value={entry.profile.id}
                  >
                    {entry.profile.name}
                    {entry.profile.state === "archived"
                      ? " · archived"
                      : ` · ${agentAttachmentAction(entry).toLowerCase()}`}
                  </option>
                ))}
              </optgroup>
            )}
          </select>
        </label>
        {visibleLibrary.length > 0 && (
          <details className="profile-compact-library">
            <summary>
              CNERD Library · {library.length} agents ·{" "}
              {portableLibraryAgentCount} portable
            </summary>
            <div>
              {visibleLibrary.map((entry) => (
                <button
                  type="button"
                  key={entry.profile.id}
                  disabled={
                    busy ||
                    dirty ||
                    ((entry.projectState ??
                      (entry.linked ? "linked" : "missing")) === "linked"
                      ? !onMaterialize
                      : !onCopyToProject) ||
                    entry.profile.state === "archived" ||
                    entry.projectState === "exact"
                  }
                  title={
                    entry.profile.state === "archived"
                      ? "Restore this agent before copying it"
                      : entry.projectState === "exact"
                        ? "A portable copy is already in this project"
                        : undefined
                  }
                  onClick={() => void setPortableCopy(entry)}
                >
                  {entry.projectState === "exact" ? (
                    <Check size={12} />
                  ) : (
                    <Copy size={12} />
                  )}
                  <span>{entry.profile.name}</span>
                  <small>{agentAttachmentAction(entry)}</small>
                </button>
              ))}
            </div>
          </details>
        )}
      </div>
      <nav
        className="profile-list"
        aria-label="Project profiles and CNERD Library"
      >
        <div
          className="profile-scope-tabs is-sidebar"
          role="tablist"
          aria-label="Agent sources"
        >
          <button
            type="button"
            role="tab"
            aria-selected={listScope === "project"}
            className={listScope === "project" ? "is-active" : undefined}
            onClick={() => selectListScope("project")}
          >
            <Bot size={13} />
            Project <span>{activeProfiles.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={listScope === "library"}
            className={listScope === "library" ? "is-active" : undefined}
            onClick={() => selectListScope("library")}
          >
            <Library size={13} />
            CNERD Library <span>{library.length}</span>
          </button>
        </div>
        <AgentSearch
          value={searchQuery}
          onChange={setSearchQuery}
          resultCount={
            listScope === "project"
              ? visibleProjectCount
              : visibleLibrary.length
          }
        />
        {listScope === "project" ? (
          <>
            <div className="profile-list-heading">
              <span>Available to this project</span>
              <span>
                {normalizedSearchQuery
                  ? `${visibleProjectCount} of ${activeProfiles.length}`
                  : activeProfiles.length}
              </span>
            </div>
            {visibleActiveProfiles.map((profile) => (
              <ProfileListButton
                key={profile.id}
                profile={profile}
                selected={!creating && profile.id === editingProfile?.id}
                disabled={busy}
                menu={
                  contextMenu?.scope === "project" &&
                  contextMenu.profileId === profile.id
                    ? contextMenu
                    : null
                }
                actionsDisabled={busy || dirty}
                onContextMenu={(event) =>
                  openProfileMenu(profile, "project", event)
                }
                onContextMenuKey={(event) =>
                  openProfileMenuFromKeyboard(profile, "project", event)
                }
                onDuplicate={() => void duplicateProfile(profile)}
                onRequestUnlink={() => void setProfileLink(profile.id, false)}
                onClick={() => {
                  if (dirty) {
                    setNotice(
                      "Save or discard the current edits before switching profiles.",
                    );
                    return;
                  }
                  setCreating(false);
                  onSelect(profile.id);
                }}
              />
            ))}
            {activeProfiles.length === 0 && !normalizedSearchQuery && (
              <p className="agent-library-empty">
                No agents are linked to this project yet. Open the CNERD Library
                to link one.
              </p>
            )}
            {normalizedSearchQuery && visibleProjectCount === 0 && (
              <SearchEmptyState
                query={searchQuery}
                onClear={() => setSearchQuery("")}
              />
            )}
            {visibleArchivedProfiles.length > 0 && (
              <>
                <div className="profile-list-heading is-archived">
                  <span>Archived</span>
                  <span>{visibleArchivedProfiles.length}</span>
                </div>
                {visibleArchivedProfiles.map((profile) => (
                  <ProfileListButton
                    key={profile.id}
                    profile={profile}
                    selected={!creating && profile.id === editingProfile?.id}
                    disabled={busy}
                    menu={
                      contextMenu?.scope === "project" &&
                      contextMenu.profileId === profile.id
                        ? contextMenu
                        : null
                    }
                    actionsDisabled={busy || dirty}
                    onContextMenu={(event) =>
                      openProfileMenu(profile, "project", event)
                    }
                    onContextMenuKey={(event) =>
                      openProfileMenuFromKeyboard(profile, "project", event)
                    }
                    onDuplicate={() => void duplicateProfile(profile)}
                    onRequestUnlink={() =>
                      void setProfileLink(profile.id, false)
                    }
                    onClick={() => {
                      if (dirty) {
                        setNotice(
                          "Save or discard the current edits before switching profiles.",
                        );
                        return;
                      }
                      setCreating(false);
                      onSelect(profile.id);
                    }}
                  />
                ))}
              </>
            )}
          </>
        ) : (
          <section className="agent-library-links" aria-label="CNERD Library">
            <div className="profile-list-heading is-library">
              <span>All library agents</span>
              <button
                type="button"
                onClick={startCreate}
                disabled={busy || dirty}
                title={
                  dirty
                    ? "Save or discard edits before creating an agent"
                    : "Create a local CNERD Library agent"
                }
              >
                <Plus size={13} /> New
              </button>
            </div>
            <p>
              {normalizedSearchQuery
                ? `${visibleLibrary.length} of ${library.length}`
                : library.length}{" "}
              reusable agent{library.length === 1 ? "" : "s"}.{" "}
              {portableLibraryAgentCount} portable in {projectName}
              {linkedLibraryAgentCount > 0
                ? ` · ${linkedLibraryAgentCount} legacy link${linkedLibraryAgentCount === 1 ? "" : "s"}`
                : ""}
              .
            </p>
            {library.length === 0 ? (
              <div className="agent-library-empty">
                <p>No local library agents were found.</p>
                {onReloadLibrary && (
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={onReloadLibrary}
                    disabled={busy}
                  >
                    <RotateCcw size={13} /> Retry library load
                  </button>
                )}
              </div>
            ) : visibleLibrary.length === 0 ? (
              <SearchEmptyState
                query={searchQuery}
                onClear={() => setSearchQuery("")}
              />
            ) : (
              visibleLibrary.map((entry) => (
                <LibraryProfileListItem
                  key={entry.profile.id}
                  entry={entry}
                  projectName={projectName}
                  selected={
                    !creating && entry.profile.id === editingProfile?.id
                  }
                  disabled={busy}
                  actionsDisabled={busy || dirty}
                  menu={
                    contextMenu?.scope === "library" &&
                    contextMenu.profileId === entry.profile.id
                      ? contextMenu
                      : null
                  }
                  onContextMenu={(event) =>
                    openProfileMenu(entry.profile, "library", event)
                  }
                  onContextMenuKey={(event) =>
                    openProfileMenuFromKeyboard(entry.profile, "library", event)
                  }
                  onDuplicate={() => void duplicateProfile(entry.profile)}
                  onProjectAction={() => void setPortableCopy(entry)}
                  onSetLink={() =>
                    void setProfileLink(entry.profile.id, !entry.linked)
                  }
                  onRequestDelete={() => {
                    setContextMenu(null);
                    setDeleteTargetId(entry.profile.id);
                  }}
                  onClick={() => {
                    if (dirty && editingProfile?.id !== entry.profile.id) {
                      setNotice(
                        "Save or discard the current edits before switching profiles.",
                      );
                      return;
                    }
                    setCreating(false);
                    onSelect(entry.profile.id);
                  }}
                />
              ))
            )}
          </section>
        )}
      </nav>

      <form className="profile-editor" onSubmit={(event) => void submit(event)}>
        <div className="profile-editor-heading">
          <span className="profile-editor-icon" aria-hidden="true">
            {creating ? (
              <Bot size={16} />
            ) : (
              <ProfileIcon role={editingProfile?.role ?? "custom"} />
            )}
          </span>
          <div>
            <span className="profile-role-label">
              {creating
                ? "New local CNERD Library master"
                : editingProfile?.kind === "builtin"
                  ? `Protected ${editingProfile.baseRole ?? editingProfile.role} role`
                  : editingProjectFile
                    ? "Portable project agent file"
                    : editingProfile?.state === "archived"
                      ? "Archived local CNERD Library master"
                      : "Local CNERD Library master"}
            </span>
            <h3>
              {creating ? "Create a focused profile" : editingProfile?.name}
            </h3>
            {!creating && editingProfile && (
              <DefinitionQuality
                projectId={profiles[0]?.projectId ?? editingProfile.projectId}
                path={`agent:${editingProfile.id}`}
                configuration={JSON.stringify(
                  editingProfile.defaultExecutionTarget,
                )}
                revision={editingProfile.revision}
              />
            )}
            <p>
              {creating
                ? "Create a reusable local master. Nothing is linked to a project until you choose Link."
                : editingProfile?.description}
            </p>
          </div>
          {editingProfile?.state !== "archived" &&
            !editingProjectFile &&
            onRequestAiProposal && (
              <button
                ref={askCodexButtonRef}
                className="button button-secondary profile-editor-ai-action"
                type="button"
                aria-expanded={aiRequestOpen}
                aria-controls="profile-ai-request"
                onClick={() => {
                  setAiRequestOpen(true);
                  setProposal(null);
                  setProposalError(null);
                }}
                disabled={busy || aiBusy || runtimeBusy}
                title={
                  runtimeBusy
                    ? "Finish or cancel the active run first"
                    : undefined
                }
              >
                <Sparkles size={14} /> {creating ? "Ask Codex" : "Help me edit"}
              </button>
            )}
        </div>

        {selectedLibraryEntry && (
          <div className="profile-library-scope">
            <span aria-hidden="true">
              {selectedLibraryEntry.linked ? (
                <Link2 size={15} />
              ) : (
                <Bot size={15} />
              )}
            </span>
            <div>
              <strong>
                {agentAttachmentLabel(selectedLibraryEntry, projectName)}
              </strong>
              <p>{agentAttachmentDescription(selectedLibraryEntry)}</p>
            </div>
            <button
              className="button button-primary"
              type="button"
              disabled={
                busy ||
                dirty ||
                (!onCopyToProject &&
                  selectedLibraryAttachmentState !== "linked") ||
                (!onMaterialize &&
                  selectedLibraryAttachmentState === "linked") ||
                editingProfile?.state === "archived" ||
                selectedLibraryAttachmentState === "exact"
              }
              onClick={() => void setPortableCopy(selectedLibraryEntry)}
            >
              {selectedLibraryAttachmentState === "exact" ? (
                <Check size={14} />
              ) : (
                <Copy size={14} />
              )}
              {agentAttachmentAction(selectedLibraryEntry)}
            </button>
          </div>
        )}

        {editingProjectFile && !selectedLibraryEntry && (
          <div className="profile-library-scope">
            <span aria-hidden="true">
              <Bot size={15} />
            </span>
            <div>
              <strong>Portable project agent</strong>
              <p>
                This provider file belongs to the project and is re-read before
                every launch. Edit it in Project Definitions or with any
                compatible editor.
              </p>
            </div>
          </div>
        )}

        {editingProfile?.kind === "builtin" && (
          <div className="profile-contract">
            <ShieldCheck size={15} aria-hidden="true" />
            <div>
              <div className="profile-contract-heading">
                <strong>Built-in agent instructions</strong>
                <span>Sent to every session</span>
              </div>
              <p>
                This is the complete protected foundation for the agent.
                Project-specific additions below are appended to it; project
                guidance, selected skills, and task context are added at run
                time.
              </p>
              <pre>{editingProfile.baseInstructions}</pre>
            </div>
          </div>
        )}

        {aiRequestOpen && (
          <div id="profile-ai-request" className="profile-ai-request">
            <label>
              <span>
                {creating
                  ? "What do you want the agent to do?"
                  : "What should Codex improve?"}
              </span>
              <textarea
                value={changeRequest}
                maxLength={2_000}
                placeholder={
                  creating
                    ? "For example: Create a construction estimator that reviews plans, identifies missing inputs, prepares traceable quantity takeoffs, and validates pricing assumptions."
                    : "For example: make the instructions clearer about accessibility checks and concise evidence."
                }
                onChange={(event) =>
                  setChangeRequest(event.currentTarget.value)
                }
                disabled={aiBusy}
                autoFocus
              />
            </label>
            <div>
              <span>
                {creating
                  ? "Codex will fill Identity and Profile instructions. Nothing is saved until you create the profile."
                  : "A visible read-only Builder run will appear in session history."}
              </span>
              <button
                className="button button-secondary"
                type="button"
                onClick={closeAiRequest}
                disabled={aiBusy}
              >
                Cancel
              </button>
              <button
                className="button button-primary"
                type="button"
                onClick={() => void requestProposal()}
                disabled={aiBusy || !changeRequest.trim()}
              >
                {aiBusy ? (
                  <LoaderCircle className="is-spinning" size={14} />
                ) : (
                  <Sparkles size={14} />
                )}
                {creating ? "Create agent draft" : "Generate proposal"}
              </button>
            </div>
          </div>
        )}

        {proposalError && (
          <p className="decision-form-error profile-form-error" role="alert">
            {proposalError}
          </p>
        )}

        {proposal && (
          <div className="profile-ai-proposal" role="status">
            <header>
              <div>
                <span>AI proposal</span>
                <strong>{proposal.rationale}</strong>
              </div>
              <code>run {proposal.runId.slice(0, 8)}</code>
            </header>
            <dl>
              <div>
                <dt>Name</dt>
                <dd>
                  <del>{draft.name}</del>
                  <ins>{proposal.proposedName}</ins>
                </dd>
              </div>
              <div>
                <dt>Description</dt>
                <dd>
                  <del>{draft.description || "No description"}</del>
                  <ins>{proposal.proposedDescription || "No description"}</ins>
                </dd>
              </div>
              <div>
                <dt>Instructions</dt>
                <dd>
                  <del>
                    {(editingProfile?.kind === "builtin"
                      ? draft.additionalInstructions
                      : draft.instructions) || "No custom instructions"}
                  </del>
                  <ins>{proposal.proposedInstructions}</ins>
                </dd>
              </div>
            </dl>
            <footer>
              <span>Using this proposal updates the unsaved draft only.</span>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => void rejectProposal()}
              >
                Reject
              </button>
              <button
                className="button button-primary"
                type="button"
                onClick={() => void applyProposal()}
              >
                Use proposal
              </button>
            </footer>
          </div>
        )}

        <fieldset
          className="profile-fields"
          disabled={
            busy ||
            aiBusy ||
            editingProfile?.state === "archived" ||
            editingProjectFile
          }
        >
          <legend>Identity and instructions</legend>
          <label className="profile-field">
            <span>Name</span>
            <input
              value={draft.name}
              maxLength={80}
              onChange={(event) =>
                setDraft({ ...draft, name: event.currentTarget.value })
              }
              required
            />
          </label>
          <label className="profile-field profile-field-wide">
            <span>{creating ? "Identity" : "Description"}</span>
            <input
              value={draft.description}
              maxLength={500}
              onChange={(event) =>
                setDraft({ ...draft, description: event.currentTarget.value })
              }
            />
          </label>
          {editingProfile?.kind === "builtin" ? (
            <label className="profile-field profile-field-full">
              <span>Additional project instructions</span>
              <textarea
                value={draft.additionalInstructions}
                maxLength={20_000}
                placeholder="Add project-specific conventions without replacing the protected role contract."
                onChange={(event) =>
                  setDraft({
                    ...draft,
                    additionalInstructions: event.currentTarget.value,
                  })
                }
              />
            </label>
          ) : (
            <label className="profile-field profile-field-full">
              <span>Profile instructions</span>
              <textarea
                value={draft.instructions}
                maxLength={20_000}
                placeholder="Describe the role, boundaries, evidence, and approval points."
                onChange={(event) =>
                  setDraft({
                    ...draft,
                    instructions: event.currentTarget.value,
                  })
                }
                required
              />
            </label>
          )}
        </fieldset>

        <fieldset
          className="profile-fields"
          disabled={
            busy ||
            aiBusy ||
            editingProfile?.state === "archived" ||
            editingProjectFile
          }
        >
          <legend>Permissions and limits</legend>
          <div className="profile-execution-target profile-field-full">
            <div>
              <strong>Default execution target</strong>
              <small>
                Choose the provider explicitly. Model and reasoning begin on
                Auto and can be changed for an individual launch.
              </small>
            </div>
            <ExecutionTargetFields
              target={draft.defaultExecutionTarget}
              onChange={(defaultExecutionTarget) =>
                setDraft({ ...draft, defaultExecutionTarget })
              }
              providers={providers}
              connections={connections}
              modelsByTarget={modelsByTarget}
              modelCatalogErrors={modelCatalogErrors}
              modelCatalogLoading={modelCatalogLoading}
              onRetryModels={onRetryModels}
              providerRequired
            />
          </div>
          <label className="profile-field profile-field-wide">
            <span>Workspace access</span>
            <select
              value={draft.sandboxMode}
              onChange={(event) =>
                setDraft({ ...draft, sandboxMode: event.currentTarget.value })
              }
            >
              <option value="read-only">Read only</option>
              <option value="workspace-write">Workspace write</option>
            </select>
          </label>
          <NumberField
            label="Initial files"
            value={draft.contextFileLimit}
            min={1}
            max={24}
            onChange={(value) =>
              setDraft({ ...draft, contextFileLimit: value })
            }
          />
          <NumberField
            label="Context tokens"
            value={draft.contextTokenBudget}
            min={1_000}
            max={200_000}
            step={1_000}
            onChange={(value) =>
              setDraft({ ...draft, contextTokenBudget: value })
            }
          />
          <NumberField
            label="Run minutes"
            value={Math.round(draft.runSeconds / 60)}
            min={1}
            max={120}
            onChange={(value) => setDraft({ ...draft, runSeconds: value * 60 })}
          />
          <NumberField
            label="Tool calls"
            value={draft.toolCallLimit}
            min={1}
            max={200}
            onChange={(value) => setDraft({ ...draft, toolCallLimit: value })}
          />
        </fieldset>

        <section
          className="profile-target-review"
          aria-label="Execution target review"
        >
          <strong>Review before saving</strong>
          {draft.defaultExecutionTarget ? (
            <dl>
              <div>
                <dt>Provider</dt>
                <dd>
                  {providers.find(
                    (provider) =>
                      provider.id === draft.defaultExecutionTarget?.providerId,
                  )?.name ?? draft.defaultExecutionTarget.providerId}
                </dd>
              </div>
              <div>
                <dt>Connection</dt>
                <dd>
                  {connections.find(
                    (connection) =>
                      connection.id ===
                      draft.defaultExecutionTarget?.connectionId,
                  )?.name ?? draft.defaultExecutionTarget.connectionId}
                </dd>
              </div>
              <div>
                <dt>Model</dt>
                <dd>{draft.defaultExecutionTarget.modelId ?? "Auto"}</dd>
              </div>
              <div>
                <dt>Reasoning</dt>
                <dd>
                  {draft.defaultExecutionTarget.reasoningEffort ?? "Auto"}
                </dd>
              </div>
            </dl>
          ) : (
            <p className="decision-form-error" role="alert">
              Select a provider to complete this profile.
            </p>
          )}
        </section>

        {notice && (
          <p className="profile-notice" role="status">
            {notice}
          </p>
        )}
        {error && (
          <p className="decision-form-error profile-form-error" role="alert">
            {error}
          </p>
        )}

        {deleteTarget ? (
          <div className="profile-archive-confirm" role="alert">
            <span>
              Delete <strong>{deleteTarget.name}</strong> from the local CNERD
              Library? This also unlinks it from every project. Existing session
              snapshots remain, and GitHub is not changed automatically. This
              cannot be undone locally.
            </span>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setDeleteTargetId(null)}
              disabled={busy}
            >
              Cancel
            </button>
            <button
              className="button button-danger"
              type="button"
              onClick={() => void deleteProfile()}
              disabled={busy}
            >
              <Trash2 size={14} /> Delete permanently
            </button>
          </div>
        ) : confirmArchive && editingProfile ? (
          <div className="profile-archive-confirm" role="alert">
            <span>
              Archive this library agent for every linked project? Historical
              sessions keep their snapshots.
            </span>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setConfirmArchive(false)}
            >
              Cancel
            </button>
            <button
              className="button button-danger"
              type="button"
              onClick={() => void onSetState(editingProfile.id, "archived")}
            >
              Archive
            </button>
          </div>
        ) : (
          <div className="profile-editor-actions">
            <div className="profile-secondary-actions">
              {editingProfile?.kind === "builtin" && (
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={() => void onReset(editingProfile.id)}
                  disabled={busy}
                >
                  <RotateCcw size={14} /> Reset
                </button>
              )}
              {editingProfile?.kind === "custom" &&
                editingProfile.state === "active" && (
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={() => setConfirmArchive(true)}
                    disabled={
                      busy || dirty || editingProfile.isDefault || runtimeBusy
                    }
                  >
                    <Archive size={14} /> Archive
                  </button>
                )}
              {editingProfile?.kind === "custom" && (
                <button
                  className="button button-danger"
                  type="button"
                  onClick={() => setDeleteTargetId(editingProfile.id)}
                  disabled={busy || dirty || editingProfile.isDefault}
                  title={
                    dirty
                      ? "Save or discard changes before deleting this agent"
                      : editingProfile.isDefault
                        ? "Choose another project default before deleting this agent"
                        : "Delete this agent from the local CNERD Library"
                  }
                >
                  <Trash2 size={14} /> Delete agent…
                </button>
              )}
              {editingProfile?.kind === "custom" &&
                editingProfile.state === "archived" && (
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={() => void onSetState(editingProfile.id, "active")}
                    disabled={busy}
                  >
                    <Undo2 size={14} /> Restore
                  </button>
                )}
              {undoDraft && (
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={() => {
                    setDraft(undoDraft);
                    setUndoDraft(null);
                  }}
                  disabled={busy}
                >
                  <Undo2 size={14} /> Undo AI proposal
                </button>
              )}
              {dirty && (
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={discardDraft}
                  disabled={busy || aiBusy}
                >
                  <Undo2 size={14} /> Discard changes
                </button>
              )}
            </div>
            <div>
              {editingProfile &&
                editingProfile.state === "active" &&
                !editingProjectFile &&
                linkedToProject && (
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={() => void onSetDefault(editingProfile.id)}
                    disabled={busy || editingProfile.isDefault || dirty}
                  >
                    <Crown size={14} />{" "}
                    {editingProfile.isDefault
                      ? "Project default"
                      : "Make default"}
                  </button>
                )}
              {(creating ||
                (editingProfile?.state === "active" &&
                  !editingProjectFile)) && (
                <button
                  className="button button-primary"
                  type="submit"
                  disabled={
                    busy ||
                    aiBusy ||
                    !draft.defaultExecutionTarget ||
                    (!creating && !dirty)
                  }
                >
                  {busy ? (
                    <LoaderCircle className="is-spinning" size={15} />
                  ) : (
                    <Check size={15} />
                  )}
                  {creating
                    ? "Create in Library"
                    : editingProfile?.kind === "custom"
                      ? "Save to CNERD Library"
                      : "Save project profile"}
                </button>
              )}
            </div>
          </div>
        )}
      </form>
    </div>
  );
}

function ProfileListButton({
  profile,
  selected,
  disabled,
  menu,
  actionsDisabled,
  onContextMenu,
  onContextMenuKey,
  onDuplicate,
  onRequestUnlink,
  onClick,
}: {
  profile: AgentProfile;
  selected: boolean;
  disabled: boolean;
  menu: { profileId: string; x: number; y: number } | null;
  actionsDisabled: boolean;
  onContextMenu: (event: ReactMouseEvent<HTMLButtonElement>) => void;
  onContextMenuKey: (event: ReactKeyboardEvent<HTMLButtonElement>) => void;
  onDuplicate: () => void;
  onRequestUnlink: () => void;
  onClick: () => void;
}) {
  return (
    <div className="profile-list-item-shell">
      <button
        className={`profile-list-item${selected ? " is-active" : ""}${profile.state === "archived" ? " is-archived" : ""}`}
        type="button"
        onClick={onClick}
        onContextMenu={onContextMenu}
        onKeyDown={onContextMenuKey}
        disabled={disabled}
        aria-current={selected ? "true" : undefined}
        aria-haspopup="menu"
      >
        <span className="profile-list-icon" aria-hidden="true">
          <ProfileIcon role={profile.role} />
        </span>
        <span>
          <strong>{profile.name}</strong>
          <small>
            {profile.kind === "builtin"
              ? `Protected ${profile.baseRole ?? profile.role}`
              : profile.kind === "project-file"
                ? "Portable project agent"
                : "Linked library master"}
          </small>
        </span>
        {profile.isDefault && (
          <span className="profile-default-badge">
            <Crown size={11} /> Default
          </span>
        )}
      </button>
      {menu && (
        <div
          className="project-skill-context-menu profile-context-menu"
          role="menu"
          aria-label={`Actions for ${profile.name}`}
          style={{ left: menu.x, top: menu.y }}
        >
          <div className="project-skill-context-identity">
            <ProfileIcon role={profile.role} />
            <span>{profile.name}</span>
          </div>
          <button
            type="button"
            role="menuitem"
            disabled={actionsDisabled}
            onClick={onDuplicate}
          >
            <Copy size={14} /> Duplicate agent
          </button>
          <div className="project-skill-context-separator" />
          <button
            type="button"
            role="menuitem"
            disabled={
              actionsDisabled ||
              profile.kind === "builtin" ||
              profile.kind === "project-file" ||
              profile.isDefault
            }
            title={
              profile.kind === "builtin"
                ? "Protected profiles are always part of the project"
                : profile.kind === "project-file"
                  ? "Manage project-owned agents in Project Definitions"
                  : profile.isDefault
                    ? "Choose another project default before unlinking this agent"
                    : undefined
            }
            onClick={onRequestUnlink}
          >
            <Unlink size={14} /> Unlink from project
          </button>
          {profile.kind === "builtin" && (
            <small className="profile-context-note">
              Protected profiles are built into this project and cannot be
              unlinked.
            </small>
          )}
          {profile.kind === "project-file" && (
            <small className="profile-context-note">
              Manage this portable file in Project Definitions.
            </small>
          )}
          {profile.isDefault && profile.kind !== "builtin" && (
            <small className="profile-context-note">
              Choose another project default before unlinking.
            </small>
          )}
        </div>
      )}
    </div>
  );
}

function agentAttachmentAction(entry: AgentLibraryEntry) {
  switch (entry.projectState ?? (entry.linked ? "linked" : "missing")) {
    case "linked":
      return "Make portable";
    case "exact":
      return "In project";
    case "update-available":
      return "Update copy";
    case "modified":
      return "Review copy";
    default:
      return "Add copy";
  }
}

function agentAttachmentLabel(entry: AgentLibraryEntry, projectName: string) {
  switch (entry.projectState ?? (entry.linked ? "linked" : "missing")) {
    case "linked":
      return `Live link in ${projectName}`;
    case "exact":
      return `Portable copy in ${projectName}`;
    case "update-available":
      return `Update available for ${projectName}`;
    case "modified":
      return `${projectName} has its own version`;
    default:
      return `Not in ${projectName}`;
  }
}

function agentAttachmentDescription(entry: AgentLibraryEntry) {
  switch (entry.projectState ?? (entry.linked ? "linked" : "missing")) {
    case "linked":
      return "This legacy live link still follows the CNERD Library master. Make it portable to create a project-owned file.";
    case "exact":
      return "The project owns an independent verified copy. Library changes never overwrite it.";
    case "update-available":
      return "The library master changed while the project copy stayed unchanged. Updating requires your confirmation and keeps a backup.";
    case "modified":
      return "The project file differs from the library master and remains authoritative. CNERD will not overwrite it automatically.";
    default:
      return "Add a verified project-owned copy so this agent works when the folder is opened outside CNERD.";
  }
}

function LibraryProfileListItem({
  entry,
  projectName,
  selected,
  disabled,
  actionsDisabled,
  menu,
  onContextMenu,
  onContextMenuKey,
  onDuplicate,
  onProjectAction,
  onSetLink,
  onRequestDelete,
  onClick,
}: {
  entry: AgentLibraryEntry;
  projectName: string;
  selected: boolean;
  disabled: boolean;
  actionsDisabled: boolean;
  menu: { profileId: string; x: number; y: number } | null;
  onContextMenu: (event: ReactMouseEvent<HTMLButtonElement>) => void;
  onContextMenuKey: (event: ReactKeyboardEvent<HTMLButtonElement>) => void;
  onDuplicate: () => void;
  onProjectAction: () => void;
  onSetLink: () => void;
  onRequestDelete: () => void;
  onClick: () => void;
}) {
  const { profile } = entry;
  const attachmentState =
    entry.projectState ?? (entry.linked ? "linked" : "missing");
  const linkDisabled =
    actionsDisabled || profile.state === "archived" || profile.isDefault;
  const projectActionDisabled =
    actionsDisabled ||
    profile.state === "archived" ||
    attachmentState === "exact";
  return (
    <div className="agent-library-link profile-list-item-shell">
      <button
        className={`agent-library-profile${selected ? " is-active" : ""}${profile.state === "archived" ? " is-archived" : ""}`}
        type="button"
        onClick={onClick}
        onContextMenu={onContextMenu}
        onKeyDown={onContextMenuKey}
        disabled={disabled}
        aria-current={selected ? "true" : undefined}
        aria-haspopup="menu"
      >
        <span className="profile-list-icon" aria-hidden="true">
          <ProfileIcon role={profile.role} />
        </span>
        <span>
          <strong>{profile.name}</strong>
          <small>
            {profile.state === "archived"
              ? "Archived local master"
              : agentAttachmentLabel(entry, projectName)}
          </small>
        </span>
      </button>
      <button
        type="button"
        className={`agent-library-link-action${attachmentState === "exact" ? " is-linked" : ""}`}
        disabled={projectActionDisabled}
        title={
          profile.state === "archived"
            ? "Restore this agent before copying it"
            : attachmentState === "exact"
              ? `A portable copy is already in ${projectName}`
              : undefined
        }
        onClick={onProjectAction}
      >
        {attachmentState === "exact" ? <Check size={12} /> : <Copy size={12} />}
        {agentAttachmentAction(entry)}
      </button>
      {menu && (
        <div
          className="project-skill-context-menu profile-context-menu"
          role="menu"
          aria-label={`Library actions for ${profile.name}`}
          style={{ left: menu.x, top: menu.y }}
        >
          <div className="project-skill-context-identity">
            <ProfileIcon role={profile.role} />
            <span>{profile.name}</span>
          </div>
          <button
            type="button"
            role="menuitem"
            disabled={projectActionDisabled}
            onClick={onProjectAction}
          >
            <Copy size={14} /> {agentAttachmentAction(entry)}
          </button>
          {(attachmentState === "missing" || attachmentState === "linked") && (
            <button
              type="button"
              role="menuitem"
              disabled={linkDisabled}
              onClick={onSetLink}
            >
              {entry.linked ? <Unlink size={14} /> : <Link2 size={14} />}
              {entry.linked ? "Remove live link" : "Use live link (advanced)"}
            </button>
          )}
          <button
            type="button"
            role="menuitem"
            disabled={actionsDisabled}
            onClick={onDuplicate}
          >
            <Copy size={14} /> Duplicate agent
          </button>
          <div className="project-skill-context-separator" />
          <button
            className="is-danger"
            type="button"
            role="menuitem"
            disabled={actionsDisabled || profile.isDefault}
            title={
              profile.isDefault
                ? "Choose another project default before deleting this master"
                : undefined
            }
            onClick={onRequestDelete}
          >
            <Trash2 size={14} /> Delete from CNERD Library…
          </button>
          {profile.isDefault && (
            <small className="profile-context-note">
              Choose another project default before deleting this master.
            </small>
          )}
        </div>
      )}
    </div>
  );
}

function NumberField({
  label,
  value,
  min,
  max,
  step = 1,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
}) {
  return (
    <label className="profile-field">
      <span>{label}</span>
      <input
        type="number"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(event) => onChange(event.currentTarget.valueAsNumber)}
      />
    </label>
  );
}

function AgentSearch({
  value,
  onChange,
  resultCount,
}: {
  value: string;
  onChange: (value: string) => void;
  resultCount: number;
}) {
  return (
    <div className="profile-search" role="search">
      <Search size={14} aria-hidden="true" />
      <input
        type="search"
        value={value}
        aria-label="Search agents"
        placeholder="Search agents"
        onChange={(event) => onChange(event.currentTarget.value)}
      />
      {value ? (
        <button
          type="button"
          onClick={() => onChange("")}
          aria-label="Clear agent search"
          title="Clear search"
        >
          <X size={13} />
        </button>
      ) : null}
      <span className="profile-search-count" aria-live="polite">
        {value.trim() ? resultCount : ""}
      </span>
    </div>
  );
}

function SearchEmptyState({
  query,
  onClear,
}: {
  query: string;
  onClear: () => void;
}) {
  return (
    <div className="agent-library-empty is-search-result">
      <p>No agents match “{query.trim()}”.</p>
      <button
        className="button button-secondary"
        type="button"
        onClick={onClear}
      >
        Clear search
      </button>
    </div>
  );
}

function draftForProfile(profile: AgentProfile): EditableProfileConfiguration {
  return {
    name: profile.name,
    description: profile.description,
    instructions:
      profile.kind === "custom"
        ? profile.baseInstructions
        : profile.instructions,
    additionalInstructions: profile.additionalInstructions,
    sandboxMode: profile.sandboxMode,
    contextFileLimit: profile.contextFileLimit,
    contextTokenBudget: profile.contextTokenBudget,
    runSeconds: profile.runSeconds,
    toolCallLimit: profile.toolCallLimit,
    defaultExecutionTarget:
      profile.defaultExecutionTarget ?? DEFAULT_CODEX_EXECUTION_TARGET,
  };
}

function duplicateDraftForProfile(
  profile: AgentProfile,
  profiles: AgentProfile[],
): EditableProfileConfiguration {
  const existingNames = new Set(
    profiles.map((candidate) => candidate.name.trim().toLocaleLowerCase()),
  );
  let copyNumber = 1;
  let name = duplicateProfileName(profile.name, copyNumber);
  while (existingNames.has(name.toLocaleLowerCase())) {
    copyNumber += 1;
    name = duplicateProfileName(profile.name, copyNumber);
  }
  return {
    name,
    description: profile.description,
    instructions: profile.instructions,
    additionalInstructions: "",
    sandboxMode: profile.sandboxMode,
    contextFileLimit: profile.contextFileLimit,
    contextTokenBudget: profile.contextTokenBudget,
    runSeconds: profile.runSeconds,
    toolCallLimit: profile.toolCallLimit,
    defaultExecutionTarget:
      profile.defaultExecutionTarget ?? DEFAULT_CODEX_EXECUTION_TARGET,
  };
}

function duplicateProfileName(name: string, copyNumber: number) {
  const suffix = copyNumber === 1 ? " Copy" : ` Copy ${copyNumber}`;
  return `${name.trim().slice(0, 80 - suffix.length)}${suffix}`;
}

function emptyDraft(
  defaultExecutionTarget: AgentExecutionTarget | null = null,
): EditableProfileConfiguration {
  return {
    name: "",
    description: "",
    instructions: "",
    additionalInstructions: "",
    sandboxMode: "workspace-write",
    contextFileLimit: 8,
    contextTokenBudget: 24_000,
    runSeconds: 1_800,
    toolCallLimit: 50,
    defaultExecutionTarget: defaultExecutionTarget
      ? { ...defaultExecutionTarget }
      : null,
  };
}

function profileMatchesSearch(profile: AgentProfile, normalizedQuery: string) {
  if (!normalizedQuery) return true;
  return [
    profile.name,
    profile.description,
    profile.role,
    profile.baseRole ?? "",
    profile.state,
  ].some((value) => value.toLocaleLowerCase().includes(normalizedQuery));
}

async function fingerprintDraft(
  draft: EditableProfileConfiguration,
): Promise<string> {
  const serialized = JSON.stringify({
    name: draft.name,
    description: draft.description,
    instructions: draft.instructions,
    additionalInstructions: draft.additionalInstructions,
    sandboxMode: draft.sandboxMode,
    contextFileLimit: draft.contextFileLimit,
    contextTokenBudget: draft.contextTokenBudget,
    runSeconds: draft.runSeconds,
    toolCallLimit: draft.toolCallLimit,
    defaultExecutionTarget: draft.defaultExecutionTarget,
  });
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(serialized),
  );
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
}

function localErrorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

function ProfileIcon({ role }: { role: string }) {
  if (role === "architect") return <Map size={16} />;
  if (role === "reviewer") return <ScanSearch size={16} />;
  if (role === "tester") return <FlaskConical size={16} />;
  if (role === "builder") return <Hammer size={16} />;
  return <Bot size={16} />;
}
