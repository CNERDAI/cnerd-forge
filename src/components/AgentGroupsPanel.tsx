import { useEffect, useMemo, useRef, useState } from "react";
import {
  open as openDialog,
  save as saveDialog,
} from "@tauri-apps/plugin-dialog";
import {
  Archive,
  ArrowDown,
  ArrowUp,
  Bot,
  Check,
  Copy,
  Crown,
  Download,
  LoaderCircle,
  Pencil,
  Plus,
  Save,
  Sparkles,
  Trash2,
  Users,
  X,
} from "lucide-react";
import type {
  AgentGroup,
  AgentGroupApplicationPreview,
  AgentGroupDraft,
  AgentLibraryEntry,
  LibraryDefinitionMutationResult,
  LibraryInventory,
  LibraryItem,
  Project,
  SkillCatalogEntry,
  AgentTeamPackDraft,
  AgentTeamPackInspection,
  AgentTeamPackTemplateSummary,
  AskCodexHistoryEntry,
} from "../modules/core/types";
import { backend, errorMessage } from "../modules/persistence/backend";

import { AgentTeamCreationKit } from "./AgentTeamCreationKit";

const SOFTWARE_DEVELOPMENT_GROUP_ID = "cnerd:agent-group:software-development";

export interface AgentGroupResumeState {
  selectedId: string | null;
  draft: AgentGroupDraft;
  creating: boolean;
  editing: boolean;
}

interface AgentGroupsPanelProps {
  project: Project;
  agentLibrary: AgentLibraryEntry[];
  library?: LibraryInventory | null;
  resumeState?: AgentGroupResumeState | null;
  onResumeStateChange?: (state: AgentGroupResumeState) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onProjectUpdated: (project: Project) => void;
  onApplied?: () => void;
  onOpenAgents?: (state: AgentGroupResumeState) => void;
  onOpenSkills?: (state: AgentGroupResumeState) => void;
  onCopyLibraryItemToManaged?: (
    item: LibraryItem,
  ) => Promise<LibraryDefinitionMutationResult>;
  onboarding?: boolean;
  askCodexReplay?: AskCodexHistoryEntry | null;
  onAskCodexReplayConsumed?: () => void;
}

const emptyDraft = (): AgentGroupDraft => ({
  name: "",
  description: "",
  agents: [],
  skillIds: [],
  category: "Custom",
  packVersion: "1.0.0",
});

function draftFromGroup(group: AgentGroup): AgentGroupDraft {
  return {
    name: group.name,
    description: group.description,
    agents: group.agents.map((agent) => ({
      sourceKind: agent.sourceKind,
      sourceId: agent.sourceId,
      isDefault: agent.isDefault,
    })),
    skillIds: group.skills.map((skill) => skill.skillId),
    category: group.category ?? "Custom",
    packVersion: group.packVersion ?? "1.0.0",
  };
}

export function AgentGroupsPanel({
  project,
  agentLibrary,
  library = null,
  resumeState = null,
  onResumeStateChange,
  onDirtyChange,
  onProjectUpdated,
  onApplied,
  onOpenAgents,
  onOpenSkills,
  onCopyLibraryItemToManaged,
  onboarding = false,
  askCodexReplay = null,
  onAskCodexReplayConsumed,
}: AgentGroupsPanelProps) {
  const [groups, setGroups] = useState<AgentGroup[]>([]);
  const [catalog, setCatalog] = useState<SkillCatalogEntry[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(
    resumeState?.selectedId ?? null,
  );
  const [draft, setDraft] = useState<AgentGroupDraft>(
    resumeState?.draft ?? emptyDraft(),
  );
  const [creating, setCreating] = useState(resumeState?.creating ?? false);
  const [editing, setEditing] = useState(resumeState?.editing ?? false);
  const [agentPickerOpen, setAgentPickerOpen] = useState(false);
  const [skillPickerOpen, setSkillPickerOpen] = useState(false);
  const [preview, setPreview] = useState<AgentGroupApplicationPreview | null>(
    null,
  );
  const [pendingSelection, setPendingSelection] = useState<
    AgentGroup | "new" | null
  >(null);
  const [fieldErrors, setFieldErrors] = useState<{
    name?: string;
    description?: string;
  }>({});
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [teamCreatorMode, setTeamCreatorMode] = useState<
    "manual" | "ask" | "external" | "starter" | "import" | "review"
  >("manual");
  const [teamPackDraft, setTeamPackDraft] = useState<AgentTeamPackDraft | null>(
    null,
  );
  const [teamPackFingerprint, setTeamPackFingerprint] = useState<string | null>(
    null,
  );
  const [teamPackTemplates, setTeamPackTemplates] = useState<
    AgentTeamPackTemplateSummary[]
  >([]);
  const [teamPackBrief, setTeamPackBrief] = useState("");

  const [teamPackBusy, setTeamPackBusy] = useState(false);
  const [teamPackError, setTeamPackError] = useState<string | null>(null);
  const [teamPackInstalled, setTeamPackInstalled] = useState<AgentGroup | null>(
    null,
  );
  const nameRef = useRef<HTMLInputElement>(null);
  const purposeRef = useRef<HTMLTextAreaElement>(null);

  const selected = groups.find((group) => group.id === selectedId) ?? null;
  const protectedGroup = selected?.kind === "builtin";
  // Deleting a team is permanent: it takes a second, in-UI confirmation that
  // applies only to the team it was asked for.
  const [deleteTargetId, setDeleteTargetId] = useState<string | null>(null);
  const confirmingDelete = Boolean(selected && deleteTargetId === selected.id);
  const baseline = selected ? draftFromGroup(selected) : emptyDraft();
  const dirty = creating
    ? JSON.stringify(draft) !== JSON.stringify(emptyDraft()) ||
      teamPackBrief.trim().length > 0 ||
      Boolean(teamPackDraft)
    : Boolean(
        (editing &&
          selected &&
          JSON.stringify(draft) !== JSON.stringify(baseline)) ||
        teamPackDraft,
      );
  const activeLibraryAgents = useMemo(
    () =>
      agentLibrary
        .map((entry) => entry.profile)
        .filter((profile) => profile.state === "active"),
    [agentLibrary],
  );
  const assignableCatalog = catalog.filter((skill) => !skill.core);
  const scannedSkills = useMemo(() => {
    const managedRoot = library?.managedRoot ?? "";
    return (library?.items ?? []).filter(
      (item) =>
        item.kind === "skill" &&
        item.valid &&
        (!managedRoot || !item.sourcePath.startsWith(managedRoot)),
    );
  }, [library]);
  const externalOnlySkills = scannedSkills.filter(
    (item) =>
      !assignableCatalog.some(
        (skill) => skill.fingerprint === item.fingerprint,
      ),
  );
  const availableLibraryAgents = activeLibraryAgents.filter(
    (profile) => !draft.agents.some((agent) => agent.sourceId === profile.id),
  );
  const availableCatalogSkills = assignableCatalog.filter(
    (skill) => !draft.skillIds.includes(skill.id),
  );

  useEffect(() => {
    onDirtyChange?.(dirty);
  }, [dirty, onDirtyChange]);

  function currentResume(nextDraft = draft): AgentGroupResumeState {
    return { selectedId, draft: nextDraft, creating, editing };
  }

  function updateDraft(next: AgentGroupDraft) {
    setDraft(next);
    onResumeStateChange?.(currentResume(next));
  }

  async function reload(preferredId?: string, keepResume = false) {
    setBusy(true);
    setError(null);
    try {
      const [nextGroups, nextCatalog] = await Promise.all([
        backend.listAgentGroups(true),
        backend.listSkillCatalog(project.id),
      ]);
      setGroups(nextGroups);
      setCatalog(nextCatalog);
      if (keepResume && resumeState) {
        setSelectedId(resumeState.selectedId);
        setDraft(resumeState.draft);
        setCreating(resumeState.creating);
        setEditing(resumeState.editing);
        return;
      }
      const nextId =
        preferredId ??
        project.primaryAgentGroupId ??
        (nextGroups.some((group) => group.id === SOFTWARE_DEVELOPMENT_GROUP_ID)
          ? SOFTWARE_DEVELOPMENT_GROUP_ID
          : nextGroups[0]?.id) ??
        null;
      setSelectedId(nextId);
      const nextSelected = nextGroups.find((group) => group.id === nextId);
      if (nextSelected) {
        setDraft(draftFromGroup(nextSelected));
        setCreating(false);
        setEditing(false);
      }
    } catch (nextError) {
      setError(errorMessage(nextError));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    void reload(undefined, Boolean(resumeState));
    // Project identity establishes the catalog scope. Resume state is consumed once on mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project.id]);

  useEffect(() => {
    if (
      !askCodexReplay ||
      askCodexReplay.projectId !== project.id ||
      askCodexReplay.targetKind !== "agent-team-pack" ||
      !askCodexReplay.proposedInstructions
    )
      return;
    try {
      const pack = JSON.parse(
        askCodexReplay.proposedInstructions,
      ) as AgentTeamPackDraft;
      setTeamPackDraft(pack);
      setTeamCreatorMode("review");
      setTeamPackFingerprint(askCodexReplay.draftFingerprint);
      setTeamPackError(null);
      setCreating(false);
      setEditing(false);
      onAskCodexReplayConsumed?.();
    } catch {
      setTeamPackError(
        "The saved Team Pack proposal could not be replayed. Ask again to regenerate it.",
      );
    }
  }, [askCodexReplay, onAskCodexReplayConsumed, project.id]);

  function selectGroupNow(group: AgentGroup) {
    setSelectedId(group.id);
    setDraft(draftFromGroup(group));
    setCreating(false);
    setEditing(false);
    setPreview(null);
    setAgentPickerOpen(false);
    setSkillPickerOpen(false);
    setFieldErrors({});
    setError(null);
  }

  function selectGroup(group: AgentGroup) {
    if (dirty) {
      setPendingSelection(group);
      return;
    }
    selectGroupNow(group);
  }

  function beginCreateNow() {
    setSelectedId(null);
    setDraft(emptyDraft());
    setCreating(true);
    setEditing(true);
    setPreview(null);
    setAgentPickerOpen(false);
    setSkillPickerOpen(false);
    setFieldErrors({});
    setError(null);
    setTeamCreatorMode("manual");
    setTeamPackDraft(null);
    setTeamPackFingerprint(null);
    setTeamPackBrief("");
    setTeamPackError(null);
  }

  function beginCreate() {
    if (dirty) {
      setPendingSelection("new");
      return;
    }
    beginCreateNow();
  }

  function discardAndContinue() {
    const pending = pendingSelection;
    setPendingSelection(null);
    if (pending === "new") beginCreateNow();
    else if (pending) selectGroupNow(pending);
  }

  function cancelEditing() {
    setAgentPickerOpen(false);
    setSkillPickerOpen(false);
    if (creating) {
      setTeamPackBrief("");
      setTeamPackDraft(null);
      setTeamPackFingerprint(null);
      const fallback =
        groups.find((group) => group.id === project.primaryAgentGroupId) ??
        groups.find((group) => group.id === SOFTWARE_DEVELOPMENT_GROUP_ID) ??
        groups[0];
      if (fallback) selectGroupNow(fallback);
      return;
    }
    if (selected) {
      setDraft(draftFromGroup(selected));
      setEditing(false);
      setFieldErrors({});
    }
  }

  function addAgent(profileId: string) {
    if (draft.agents.some((agent) => agent.sourceId === profileId)) return;
    updateDraft({
      ...draft,
      agents: [
        ...draft.agents,
        {
          sourceKind: "library",
          sourceId: profileId,
          isDefault: draft.agents.length === 0,
        },
      ],
    });
    setAgentPickerOpen(false);
  }

  function removeAgent(profileId: string) {
    const removed = draft.agents.find((agent) => agent.sourceId === profileId);
    const remaining = draft.agents.filter(
      (agent) => agent.sourceId !== profileId,
    );
    updateDraft({
      ...draft,
      agents:
        removed?.isDefault && remaining.length > 0
          ? remaining.map((agent, index) => ({
              ...agent,
              isDefault: index === 0,
            }))
          : remaining,
    });
  }

  function moveAgent(index: number, offset: -1 | 1) {
    const destination = index + offset;
    if (destination < 0 || destination >= draft.agents.length) return;
    const agents = [...draft.agents];
    [agents[index], agents[destination]] = [agents[destination], agents[index]];
    updateDraft({ ...draft, agents });
  }

  function validateFields() {
    const nextErrors: { name?: string; description?: string } = {};
    if (!draft.name.trim()) nextErrors.name = "Enter a team name.";
    if (!draft.description.trim())
      nextErrors.description = "Enter the purpose of this team.";
    setFieldErrors(nextErrors);
    if (nextErrors.name) nameRef.current?.focus();
    else if (nextErrors.description) purposeRef.current?.focus();
    return Object.keys(nextErrors).length === 0;
  }

  async function saveGroup() {
    if (!validateFields()) return;
    setBusy(true);
    setError(null);
    try {
      const saved = creating
        ? await backend.createAgentGroup(project.id, draft)
        : await backend.updateAgentGroup(
            project.id,
            selected!.id,
            selected!.revision,
            draft,
          );
      await reload(saved.id);
    } catch (nextError) {
      setError(errorMessage(nextError));
      setBusy(false);
    }
  }

  async function requestPreviewFor(groupId: string) {
    setBusy(true);
    setError(null);
    try {
      setPreview(
        await backend.previewAgentGroupApplication(project.id, groupId),
      );
    } catch (nextError) {
      setError(errorMessage(nextError));
    } finally {
      setBusy(false);
    }
  }

  async function requestPreview() {
    if (!selected) return;
    await requestPreviewFor(selected.id);
  }

  async function applyGroup() {
    if (!preview) return;
    setBusy(true);
    setError(null);
    try {
      const updated = await backend.applyAgentGroup(
        project.id,
        preview.groupId,
        preview.previewFingerprint,
      );
      onProjectUpdated(updated);
      setPreview(null);
      onApplied?.();
    } catch (nextError) {
      setError(errorMessage(nextError));
    } finally {
      setBusy(false);
    }
  }

  async function duplicateGroup() {
    if (!selected) return;
    setBusy(true);
    setError(null);
    try {
      const copy = await backend.duplicateAgentGroup(selected.id);
      await reload(copy.id);
    } catch (nextError) {
      setError(errorMessage(nextError));
      setBusy(false);
    }
  }

  async function archiveGroup() {
    if (!selected) return;
    setBusy(true);
    try {
      await backend.archiveAgentGroup(selected.id);
      await reload();
    } catch (nextError) {
      setError(errorMessage(nextError));
      setBusy(false);
    }
  }

  async function deleteGroup() {
    if (!selected || deleteTargetId !== selected.id) return;
    setBusy(true);
    try {
      await backend.deleteAgentGroup(selected.id);
      setDeleteTargetId(null);
      await reload();
    } catch (nextError) {
      setError(errorMessage(nextError));
      setBusy(false);
    }
  }

  function addCatalogSkill(skillId: string) {
    if (draft.skillIds.includes(skillId)) return;
    updateDraft({
      ...draft,
      skillIds: [...draft.skillIds, skillId],
    });
    setSkillPickerOpen(false);
  }

  function removeCatalogSkill(skillId: string) {
    updateDraft({
      ...draft,
      skillIds: draft.skillIds.filter((id) => id !== skillId),
    });
  }

  async function copyAndAddSkill(item: LibraryItem) {
    const identical = assignableCatalog.find(
      (skill) => skill.fingerprint === item.fingerprint,
    );
    if (identical) {
      if (!draft.skillIds.includes(identical.id)) {
        updateDraft({ ...draft, skillIds: [...draft.skillIds, identical.id] });
      }
      setSkillPickerOpen(false);
      return;
    }
    if (!onCopyLibraryItemToManaged) return;
    setBusy(true);
    setError(null);
    try {
      const result = await onCopyLibraryItemToManaged(item);
      if (!result.catalogId) {
        throw new Error(
          "The skill was copied but did not return a catalog ID. Rescan Skills, then add the managed copy.",
        );
      }
      const nextCatalog = await backend.listSkillCatalog(project.id);
      if (!nextCatalog.some((skill) => skill.id === result.catalogId)) {
        throw new Error(
          "The managed copy was verified but is not in the refreshed catalog. Rescan Skills and try again.",
        );
      }
      setCatalog(nextCatalog);
      updateDraft({
        ...draft,
        skillIds: draft.skillIds.includes(result.catalogId)
          ? draft.skillIds
          : [...draft.skillIds, result.catalogId],
      });
      setSkillPickerOpen(false);
    } catch (nextError) {
      setError(errorMessage(nextError));
    } finally {
      setBusy(false);
    }
  }

  function showPackReview(inspection: AgentTeamPackInspection) {
    setTeamPackDraft(inspection.pack);
    setTeamPackFingerprint(inspection.fingerprint);
    setTeamCreatorMode("review");
    setTeamPackError(
      inspection.warnings.length > 0 ? inspection.warnings.join(" ") : null,
    );
    setCreating(false);
    setEditing(false);
  }

  function updateTeamPackDraft(next: AgentTeamPackDraft) {
    setTeamPackDraft(next);
    // An intentional review edit becomes the new candidate. The backend still
    // validates the complete draft at install time; clear the inspection hash
    // so normal edits are not mistaken for an external stale-preview change.
    setTeamPackFingerprint(null);
  }

  async function openStarterPacks() {
    setTeamCreatorMode("starter");
    setTeamPackError(null);
    setTeamPackBusy(true);
    try {
      setTeamPackTemplates(await backend.listAgentTeamPackTemplates());
    } catch (nextError) {
      setTeamPackError(errorMessage(nextError));
    } finally {
      setTeamPackBusy(false);
    }
  }

  async function chooseStarter(packId: string) {
    setTeamPackBusy(true);
    setTeamPackError(null);
    try {
      showPackReview(await backend.getAgentTeamPackTemplate(packId));
    } catch (nextError) {
      setTeamPackError(errorMessage(nextError));
    } finally {
      setTeamPackBusy(false);
    }
  }

  async function importTeamPack() {
    setTeamPackError(null);
    try {
      const selectedPath = await openDialog({
        title: "Choose a .cnerd-team.json file",
        multiple: false,
        directory: false,
        filters: [{ name: "CNERD Team Pack", extensions: ["json"] }],
      });
      if (typeof selectedPath !== "string") return;
      if (teamCreatorMode !== "external") setTeamCreatorMode("import");
      if (!selectedPath.toLowerCase().endsWith(".cnerd-team.json")) {
        setTeamPackError(
          "Choose the file ending in .cnerd-team.json. ZIP files, PACKAGE-MANIFEST.json, metadata.json, and schema files are supporting package contents, not the Team Pack import file.",
        );
        return;
      }
      setTeamPackBusy(true);
      showPackReview(await backend.inspectAgentTeamPack(selectedPath));
    } catch (nextError) {
      if (teamCreatorMode !== "external") setTeamCreatorMode("import");
      setTeamPackError(errorMessage(nextError));
    } finally {
      setTeamPackBusy(false);
    }
  }

  async function requestTeamPack() {
    if (!teamPackBrief.trim()) {
      setTeamPackError("Describe the team you want Codex to propose.");
      return;
    }
    setTeamPackBusy(true);
    setTeamPackError(null);
    try {
      const proposal = await backend.requestAgentTeamPackProposal(
        project.id,
        teamPackBrief.trim(),
        `team-brief:${teamPackBrief.trim()}`,
      );
      showPackReview({
        pack: JSON.parse(proposal.proposedInstructions) as AgentTeamPackDraft,
        fingerprint: proposal.draftFingerprint,
        warnings: [],
        blockers: [],
        source: "generated",
      });
    } catch (nextError) {
      setTeamPackError(errorMessage(nextError));
    } finally {
      setTeamPackBusy(false);
    }
  }

  async function installTeamPack(
    conflictStrategy: "default" | "copy" | "reuse" | "exclude" = "default",
  ) {
    if (!teamPackDraft) return;
    setTeamPackBusy(true);
    setTeamPackError(null);
    try {
      const result = await backend.installAgentTeamPack(
        project.id,
        teamPackDraft,
        teamPackFingerprint ?? undefined,
        conflictStrategy,
      );
      setTeamPackInstalled(result.team);
      setTeamPackDraft(null);
      setTeamPackBrief("");
      setTeamPackFingerprint(null);
      setTeamCreatorMode("manual");
      await reload(result.team.id);
    } catch (nextError) {
      setTeamPackError(errorMessage(nextError));
    } finally {
      setTeamPackBusy(false);
    }
  }

  async function exportPack(pack: AgentTeamPackDraft) {
    const path = await saveDialog({
      defaultPath: `${pack.team.name.replace(/[^a-z0-9]+/gi, "-").toLowerCase()}.cnerd-team.json`,
      filters: [{ name: "CNERD Team Pack", extensions: ["json"] }],
    });
    if (typeof path !== "string") return;
    setTeamPackBusy(true);
    try {
      await backend.exportAgentTeamPackDraft(path, pack);
    } catch (nextError) {
      setTeamPackError(errorMessage(nextError));
    } finally {
      setTeamPackBusy(false);
    }
  }

  async function exportSavedGroup() {
    if (!selected) return;
    const path = await saveDialog({
      defaultPath: `${selected.name.replace(/[^a-z0-9]+/gi, "-").toLowerCase()}.cnerd-team.json`,
      filters: [{ name: "CNERD Team Pack", extensions: ["json"] }],
    });
    if (typeof path !== "string") return;
    setBusy(true);
    setError(null);
    try {
      await backend.exportAgentTeamPack(project.id, selected.id, path);
    } catch (nextError) {
      setError(errorMessage(nextError));
    } finally {
      setBusy(false);
    }
  }

  const applied = selected?.id === project.primaryAgentGroupId;
  const updateAvailable =
    applied &&
    project.appliedAgentGroupRevision !== null &&
    project.appliedAgentGroupRevision !== selected?.revision;

  return (
    <div className={`agent-groups-panel${onboarding ? " is-onboarding" : ""}`}>
      <aside className="agent-groups-list" aria-label="Agent Teams">
        <div className="agent-groups-list-heading">
          <div>
            <span className="eyebrow">Reusable teams</span>
            <h3>Agent Teams</h3>
          </div>
          <button
            className="button button-secondary"
            type="button"
            onClick={beginCreate}
            aria-label="Create Agent Team"
          >
            <Plus size={14} /> New Team
          </button>
        </div>
        {busy && groups.length === 0 ? (
          <div className="agent-groups-empty">
            <LoaderCircle className="is-spinning" size={18} /> Loading teams…
          </div>
        ) : (
          <div className="agent-group-cards">
            {groups.map((group) => (
              <button
                key={group.id}
                type="button"
                className={`agent-group-card${selectedId === group.id ? " is-active" : ""}`}
                onClick={() => selectGroup(group)}
              >
                <span className="agent-group-card-icon">
                  <Users size={16} />
                </span>
                <span>
                  <strong>{group.name}</strong>
                  <small>
                    {group.state === "draft" ? "Draft · " : ""}
                    {group.agents.length} agent
                    {group.agents.length === 1 ? "" : "s"} ·{" "}
                    {group.skills.length} skill
                    {group.skills.length === 1 ? "" : "s"}
                  </small>
                </span>
                {group.id === project.primaryAgentGroupId && (
                  <span className="default-badge">In use</span>
                )}
              </button>
            ))}
          </div>
        )}
      </aside>

      <section className="agent-group-editor">
        {teamPackInstalled && (
          <div className="agent-team-pack-installed" role="status">
            <strong>
              Step 2 of 3 complete: {teamPackInstalled.name} installed
            </strong>
            <span>
              Its reusable agents and skills are ready. Nothing has been applied
              to this project yet.
            </span>
            <div className="agent-team-pack-actions">
              <button
                className="button button-primary"
                type="button"
                onClick={() => void requestPreviewFor(teamPackInstalled.id)}
                disabled={busy}
              >
                <Check size={14} /> Review &amp; Use Team
              </button>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => onOpenAgents?.(currentResume())}
              >
                Open Agents editor
              </button>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => onOpenSkills?.(currentResume())}
              >
                Open Skills editor
              </button>
              <button
                className="icon-button"
                type="button"
                aria-label="Dismiss installation notice"
                onClick={() => setTeamPackInstalled(null)}
              >
                <X size={14} />
              </button>
            </div>
          </div>
        )}
        {creating && !teamPackDraft && (
          <div
            className="agent-team-creator-chooser"
            aria-label="Create Agent Team"
          >
            <div>
              <span className="eyebrow">Create Agent Team</span>
              <h3>Choose how to start</h3>
              <p>
                Create with any AI, ask Codex for a bounded proposal, start from
                an editable pack, choose a Team Pack JSON file, or build
                manually.
              </p>
            </div>
            <div className="agent-team-creator-options">
              <button
                className={`button ${teamCreatorMode === "external" ? "button-primary" : "button-secondary"}`}
                aria-pressed={teamCreatorMode === "external"}
                type="button"
                onClick={() => setTeamCreatorMode("external")}
              >
                <Copy size={14} /> Create with any AI
              </button>
              <button
                className={`button ${teamCreatorMode === "ask" ? "button-primary" : "button-secondary"}`}
                aria-pressed={teamCreatorMode === "ask"}
                type="button"
                onClick={() => setTeamCreatorMode("ask")}
              >
                <Sparkles size={14} /> Ask Codex
              </button>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => void openStarterPacks()}
              >
                <Users size={14} /> Starter Packs
              </button>
              <button
                className="button button-secondary"
                type="button"
                onClick={() => void importTeamPack()}
              >
                <Download size={14} /> Choose Team Pack JSON
              </button>
              <button
                className={`button button-secondary${teamCreatorMode === "manual" ? " is-active" : ""}`}
                type="button"
                onClick={() => setTeamCreatorMode("manual")}
              >
                <Pencil size={14} /> Build Manually
              </button>
            </div>
            <p className="agent-team-pack-import-help">
              From an extracted package, select the file ending in{" "}
              <code>.cnerd-team.json</code>. The ZIP and its other JSON files
              are not imported.
            </p>
            {(teamCreatorMode === "import" || teamCreatorMode === "external") &&
              teamPackError && (
                <div className="inline-error" role="alert">
                  {teamPackError}
                </div>
              )}
          </div>
        )}
        {creating && teamCreatorMode === "external" && !teamPackDraft && (
          <AgentTeamCreationKit
            requirements={teamPackBrief}
            onRequirementsChange={setTeamPackBrief}
            onImport={() => void importTeamPack()}
          />
        )}
        {creating && teamCreatorMode === "ask" && !teamPackDraft && (
          <div className="agent-team-pack-ask-card">
            <label>
              <span>What should this team accomplish?</span>
              <textarea
                value={teamPackBrief}
                onChange={(event) => setTeamPackBrief(event.target.value)}
                rows={5}
                maxLength={2000}
                placeholder="Describe the outcome, domain, and constraints…"
                autoFocus
              />
            </label>
            {teamPackError && (
              <div className="inline-error" role="alert">
                {teamPackError}
              </div>
            )}
            <div className="agent-team-pack-actions">
              <button
                className="button button-secondary"
                type="button"
                onClick={() => setTeamCreatorMode("manual")}
                disabled={teamPackBusy}
              >
                Build manually
              </button>
              <button
                className="button button-primary"
                type="button"
                onClick={() => void requestTeamPack()}
                disabled={teamPackBusy}
              >
                {teamPackBusy ? (
                  <LoaderCircle className="is-spinning" size={14} />
                ) : (
                  <Sparkles size={14} />
                )}{" "}
                Generate proposal
              </button>
            </div>
          </div>
        )}
        {creating && teamCreatorMode === "starter" && !teamPackDraft && (
          <div className="agent-team-pack-gallery">
            <div className="agent-team-pack-gallery-heading">
              <h3>Starter Packs</h3>
              <p>
                Offline, editable templates. Nothing installs until you approve
                it.
              </p>
            </div>
            {teamPackError && (
              <div className="inline-error" role="alert">
                {teamPackError}
              </div>
            )}
            {teamPackBusy ? (
              <LoaderCircle className="is-spinning" size={18} />
            ) : (
              <div className="agent-team-pack-template-grid">
                {teamPackTemplates.map((template) => (
                  <button
                    key={template.packId}
                    type="button"
                    className="agent-team-pack-template"
                    onClick={() => void chooseStarter(template.packId)}
                  >
                    <strong>{template.name}</strong>
                    <small>
                      {template.category} · {template.memberCount} agents ·{" "}
                      {template.skillCount} skills
                    </small>
                    <span>{template.purpose}</span>
                  </button>
                ))}
              </div>
            )}
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setTeamCreatorMode("manual")}
            >
              Build manually
            </button>
          </div>
        )}
        {teamPackDraft && teamCreatorMode === "review" ? (
          <TeamPackReview
            pack={teamPackDraft}
            busy={teamPackBusy}
            error={teamPackError}
            onChange={updateTeamPackDraft}
            onInstall={(conflictStrategy) =>
              void installTeamPack(conflictStrategy)
            }
            onExport={() => void exportPack(teamPackDraft)}
            onCancel={() => {
              setTeamPackDraft(null);
              setTeamPackFingerprint(null);
              setTeamPackBrief("");
              setTeamCreatorMode("manual");
              setCreating(true);
              setEditing(true);
            }}
          />
        ) : (!creating || teamCreatorMode === "manual") &&
          (creating || selected) ? (
          <>
            <header className="agent-group-editor-heading">
              <div>
                <span className="eyebrow">
                  {creating
                    ? "New reusable team"
                    : applied
                      ? "In use"
                      : selected?.state === "draft"
                        ? "Saved draft"
                        : selected?.state === "archived"
                          ? "Archived"
                          : "Saved team"}
                </span>
                <h3>{creating ? "Create Agent Team" : selected?.name}</h3>
              </div>
              <div className="agent-group-toolbar">
                {creating || editing ? (
                  <>
                    <button
                      className="button button-secondary"
                      type="button"
                      onClick={cancelEditing}
                      disabled={busy}
                    >
                      <X size={14} /> Cancel
                    </button>
                    <button
                      className="button button-primary"
                      type="button"
                      onClick={() => void saveGroup()}
                      disabled={busy || Boolean(protectedGroup)}
                    >
                      {busy ? (
                        <LoaderCircle className="is-spinning" size={14} />
                      ) : (
                        <Save size={14} />
                      )}
                      Save Team
                    </button>
                  </>
                ) : (
                  <>
                    {!protectedGroup && (
                      <button
                        className="button button-secondary"
                        type="button"
                        onClick={() => setEditing(true)}
                      >
                        <Pencil size={14} /> Edit
                      </button>
                    )}
                    <button
                      className="button button-secondary"
                      type="button"
                      onClick={() => void duplicateGroup()}
                      disabled={busy}
                    >
                      <Copy size={14} /> Duplicate
                    </button>
                    <button
                      className="button button-secondary"
                      type="button"
                      onClick={() => void exportSavedGroup()}
                      disabled={busy}
                    >
                      <Download size={14} /> Export Pack
                    </button>
                    {applied && !updateAvailable ? (
                      <span className="button button-secondary is-disabled">
                        <Check size={14} /> In Use
                      </span>
                    ) : (
                      <button
                        className="button button-primary"
                        type="button"
                        onClick={() => void requestPreview()}
                        disabled={busy}
                      >
                        {updateAvailable ? "Review Update" : "Use Team"}
                      </button>
                    )}
                  </>
                )}
              </div>
            </header>

            {error && (
              <div className="inline-error" role="alert">
                {error}
              </div>
            )}
            {pendingSelection && (
              <div className="agent-group-switch-guard" role="alertdialog">
                <div>
                  <strong>Keep editing this team?</strong>
                  <p>Your unsaved team changes will be lost if you continue.</p>
                </div>
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={() => setPendingSelection(null)}
                >
                  Continue editing
                </button>
                <button
                  className="button button-danger"
                  type="button"
                  onClick={discardAndContinue}
                >
                  Discard changes
                </button>
              </div>
            )}

            {editing && !protectedGroup ? (
              <div className="agent-group-form-grid">
                <label className={fieldErrors.name ? "has-error" : undefined}>
                  <span className="agent-team-field-label">
                    Team name
                    <span className="agent-team-required" aria-hidden="true">
                      *
                    </span>
                  </span>
                  <input
                    ref={nameRef}
                    value={draft.name}
                    maxLength={80}
                    aria-required="true"
                    aria-invalid={fieldErrors.name ? "true" : undefined}
                    aria-describedby={
                      fieldErrors.name ? "group-name-error" : undefined
                    }
                    onChange={(event) => {
                      updateDraft({ ...draft, name: event.target.value });
                      if (fieldErrors.name)
                        setFieldErrors({ ...fieldErrors, name: undefined });
                    }}
                    disabled={busy}
                    placeholder="Legal Research"
                  />
                  {fieldErrors.name && (
                    <small id="group-name-error" className="field-error">
                      {fieldErrors.name}
                    </small>
                  )}
                </label>
                <label
                  className={fieldErrors.description ? "has-error" : undefined}
                >
                  <span className="agent-team-field-label">
                    Purpose
                    <span className="agent-team-required" aria-hidden="true">
                      *
                    </span>
                  </span>
                  <textarea
                    ref={purposeRef}
                    value={draft.description}
                    maxLength={500}
                    aria-required="true"
                    aria-invalid={fieldErrors.description ? "true" : undefined}
                    aria-describedby={
                      fieldErrors.description
                        ? "group-purpose-error"
                        : undefined
                    }
                    onChange={(event) => {
                      updateDraft({
                        ...draft,
                        description: event.target.value,
                      });
                      if (fieldErrors.description)
                        setFieldErrors({
                          ...fieldErrors,
                          description: undefined,
                        });
                    }}
                    disabled={busy}
                    rows={2}
                    placeholder="What this team is responsible for"
                  />
                  {fieldErrors.description && (
                    <small id="group-purpose-error" className="field-error">
                      {fieldErrors.description}
                    </small>
                  )}
                </label>
              </div>
            ) : (
              <dl className="agent-team-details" aria-label="Team details">
                <div>
                  <dt>Team name</dt>
                  <dd>{draft.name}</dd>
                </div>
                <div>
                  <dt>Purpose</dt>
                  <dd>{draft.description}</dd>
                </div>
              </dl>
            )}

            <div className="agent-group-section">
              <div className="agent-group-section-heading">
                <div>
                  <h4>
                    <Bot size={15} /> Agents
                  </h4>
                  <p>Agents assigned to this team.</p>
                </div>
                {editing && !protectedGroup && (
                  <button
                    className="button button-secondary"
                    type="button"
                    aria-haspopup="listbox"
                    aria-expanded={agentPickerOpen}
                    aria-controls="agent-team-agent-picker"
                    onClick={() => {
                      setAgentPickerOpen((open) => !open);
                      setSkillPickerOpen(false);
                    }}
                  >
                    <Plus size={13} /> Add Agent
                  </button>
                )}
              </div>
              {agentPickerOpen && editing && !protectedGroup && (
                <div
                  className="agent-team-picker"
                  id="agent-team-agent-picker"
                  onKeyDown={(event) => {
                    if (event.key === "Escape") {
                      event.stopPropagation();
                      setAgentPickerOpen(false);
                    }
                  }}
                >
                  <div className="agent-team-picker-heading">
                    <strong>Available agents</strong>
                    <span>Select one to add it to this team.</span>
                  </div>
                  <div
                    className="agent-team-picker-list"
                    role="listbox"
                    aria-label="Available agents"
                  >
                    {availableLibraryAgents.map((profile) => (
                      <button
                        className="agent-team-picker-option"
                        type="button"
                        role="option"
                        aria-selected="false"
                        key={profile.id}
                        onClick={() => addAgent(profile.id)}
                        disabled={busy}
                      >
                        <Bot size={15} />
                        <span>
                          <strong>{profile.name}</strong>
                          <small>{profile.description}</small>
                        </span>
                        <Plus size={14} />
                      </button>
                    ))}
                    {availableLibraryAgents.length === 0 && (
                      <p className="agent-team-picker-empty">
                        {activeLibraryAgents.length === 0
                          ? "No reusable agents are available yet."
                          : "All available agents are already on this team."}
                      </p>
                    )}
                  </div>
                  {onOpenAgents && (
                    <button
                      className="button button-ghost agent-team-picker-create"
                      type="button"
                      onClick={() => {
                        setAgentPickerOpen(false);
                        onOpenAgents(currentResume());
                      }}
                    >
                      <Plus size={13} /> Create a new agent
                    </button>
                  )}
                </div>
              )}
              {protectedGroup ? (
                <div className="agent-group-member-list">
                  {selected?.agents.map((agent) => (
                    <div className="agent-group-member" key={agent.sourceId}>
                      <span>{agent.position + 1}</span>
                      <div>
                        <strong>{agent.name}</strong>
                        <small>{agent.description}</small>
                      </div>
                      {agent.isDefault && (
                        <span className="default-badge">
                          <Crown size={12} /> Default
                        </span>
                      )}
                    </div>
                  ))}
                </div>
              ) : draft.agents.length === 0 ? (
                <div className="agent-team-section-empty">
                  <Bot size={18} />
                  <span>No agents assigned.</span>
                  {editing && <small>Use Add Agent to build this team.</small>}
                </div>
              ) : (
                <div className="agent-group-member-list">
                  {draft.agents.map((agent, index) => {
                    const profile = activeLibraryAgents.find(
                      (candidate) => candidate.id === agent.sourceId,
                    );
                    const savedAgent = selected?.agents.find(
                      (candidate) => candidate.sourceId === agent.sourceId,
                    );
                    const agentName =
                      profile?.name ?? savedAgent?.name ?? "Missing agent";
                    return (
                      <div className="agent-group-member" key={agent.sourceId}>
                        <span>{index + 1}</span>
                        <div>
                          <strong>{agentName}</strong>
                          <small>
                            {profile?.description ??
                              savedAgent?.description ??
                              "This agent is no longer available."}
                          </small>
                        </div>
                        <div className="agent-team-member-actions">
                          {agent.isDefault ? (
                            <span className="default-badge">
                              <Crown size={12} /> Default
                            </span>
                          ) : (
                            editing && (
                              <button
                                className="default-choice"
                                type="button"
                                onClick={() =>
                                  updateDraft({
                                    ...draft,
                                    agents: draft.agents.map((candidate) => ({
                                      ...candidate,
                                      isDefault:
                                        candidate.sourceId === agent.sourceId,
                                    })),
                                  })
                                }
                              >
                                <Crown size={12} /> Make default
                              </button>
                            )
                          )}
                          {editing && (
                            <>
                              <button
                                className="icon-button"
                                type="button"
                                onClick={() => moveAgent(index, -1)}
                                disabled={index === 0}
                                aria-label={`Move ${agentName} up`}
                                title="Move up"
                              >
                                <ArrowUp size={13} />
                              </button>
                              <button
                                className="icon-button"
                                type="button"
                                onClick={() => moveAgent(index, 1)}
                                disabled={index === draft.agents.length - 1}
                                aria-label={`Move ${agentName} down`}
                                title="Move down"
                              >
                                <ArrowDown size={13} />
                              </button>
                              <button
                                className="icon-button"
                                type="button"
                                onClick={() => removeAgent(agent.sourceId)}
                                aria-label={`Remove ${agentName} from team`}
                                title="Remove from team"
                              >
                                <X size={13} />
                              </button>
                            </>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            <div className="agent-group-section">
              <div className="agent-group-section-heading">
                <div>
                  <h4>
                    <Sparkles size={15} /> Shared Skills
                  </h4>
                  <p>Skills available to every agent in this team.</p>
                </div>
                {editing && !protectedGroup && (
                  <button
                    className="button button-secondary"
                    type="button"
                    aria-haspopup="listbox"
                    aria-expanded={skillPickerOpen}
                    aria-controls="agent-team-skill-picker"
                    onClick={() => {
                      setSkillPickerOpen((open) => !open);
                      setAgentPickerOpen(false);
                    }}
                  >
                    <Plus size={13} /> Add Skill
                  </button>
                )}
              </div>
              {skillPickerOpen && editing && !protectedGroup && (
                <div
                  className="agent-team-picker"
                  id="agent-team-skill-picker"
                  onKeyDown={(event) => {
                    if (event.key === "Escape") {
                      event.stopPropagation();
                      setSkillPickerOpen(false);
                    }
                  }}
                >
                  <div className="agent-team-picker-heading">
                    <strong>Available skills</strong>
                    <span>Select one to share it with this team.</span>
                  </div>
                  <div
                    className="agent-team-picker-list"
                    role="listbox"
                    aria-label="Available skills"
                  >
                    {availableCatalogSkills.map((skill) => (
                      <button
                        className="agent-team-picker-option"
                        type="button"
                        role="option"
                        aria-selected="false"
                        key={skill.id}
                        onClick={() => addCatalogSkill(skill.id)}
                        disabled={busy}
                      >
                        <Sparkles size={15} />
                        <span>
                          <strong>{skill.displayName}</strong>
                          <small>{skill.description || skill.name}</small>
                        </span>
                        <Plus size={14} />
                      </button>
                    ))}
                    {externalOnlySkills.map((item) => (
                      <button
                        className="agent-team-picker-option"
                        type="button"
                        role="option"
                        aria-selected="false"
                        key={`scanned:${item.sourcePath}`}
                        onClick={() => void copyAndAddSkill(item)}
                        disabled={busy}
                      >
                        <Sparkles size={15} />
                        <span>
                          <strong>{item.name}</strong>
                          <small>{item.description}</small>
                          <em>Copy and add</em>
                        </span>
                        <Plus size={14} />
                      </button>
                    ))}
                    {availableCatalogSkills.length === 0 &&
                      externalOnlySkills.length === 0 && (
                        <p className="agent-team-picker-empty">
                          {assignableCatalog.length === draft.skillIds.length
                            ? "All available skills are already on this team."
                            : "No reusable skills are available yet."}
                        </p>
                      )}
                  </div>
                  {onOpenSkills && (
                    <button
                      className="button button-ghost agent-team-picker-create"
                      type="button"
                      onClick={() => {
                        setSkillPickerOpen(false);
                        onOpenSkills(currentResume());
                      }}
                    >
                      <Plus size={13} /> Create a new skill
                    </button>
                  )}
                </div>
              )}
              {draft.skillIds.length === 0 ? (
                <div className="agent-team-section-empty">
                  <Sparkles size={18} />
                  <span>No shared skills assigned.</span>
                  {editing && <small>Use Add Skill to add one.</small>}
                </div>
              ) : (
                <div className="agent-group-member-list">
                  {draft.skillIds.map((skillId, index) => {
                    const catalogSkill = catalog.find(
                      (skill) => skill.id === skillId,
                    );
                    const savedSkill = selected?.skills.find(
                      (skill) => skill.skillId === skillId,
                    );
                    const skillName =
                      catalogSkill?.displayName ??
                      savedSkill?.name ??
                      "Missing skill";
                    return (
                      <div
                        className="agent-group-member agent-team-skill-member"
                        key={skillId}
                      >
                        <span>{index + 1}</span>
                        <div>
                          <strong>{skillName}</strong>
                          <small>
                            {catalogSkill?.description ||
                              savedSkill?.description ||
                              "This skill is no longer available."}
                          </small>
                        </div>
                        {editing && !protectedGroup && (
                          <button
                            className="icon-button"
                            type="button"
                            onClick={() => removeCatalogSkill(skillId)}
                            aria-label={`Remove ${skillName} from team`}
                            title="Remove from team"
                          >
                            <X size={13} />
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            {!protectedGroup && !creating && !editing && confirmingDelete && (
              <div className="profile-archive-confirm" role="alert">
                <span>
                  Delete <strong>{selected?.name}</strong> permanently? This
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
                  onClick={() => void deleteGroup()}
                  disabled={busy}
                >
                  <Trash2 size={14} /> Delete permanently
                </button>
              </div>
            )}

            {!protectedGroup && !creating && !editing && !confirmingDelete && (
              <div className="agent-group-destructive-actions">
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={() => void archiveGroup()}
                  disabled={busy || selected?.state === "archived"}
                >
                  <Archive size={14} /> Archive
                </button>
                <button
                  className="button button-danger"
                  type="button"
                  onClick={() => setDeleteTargetId(selected?.id ?? null)}
                  disabled={busy || Boolean(selected?.projectCount)}
                >
                  <Trash2 size={14} /> Delete
                </button>
              </div>
            )}

            {preview && (
              <div
                className="agent-group-apply-dialog"
                role="dialog"
                aria-modal="true"
                aria-labelledby="apply-group-title"
              >
                <div className="agent-group-apply-card">
                  <header>
                    <div>
                      <span className="eyebrow">Confirm project changes</span>
                      <h3 id="apply-group-title">Use {selected?.name}</h3>
                    </div>
                    <button
                      className="icon-button"
                      type="button"
                      onClick={() => setPreview(null)}
                      aria-label="Close team confirmation"
                    >
                      <X size={16} />
                    </button>
                  </header>
                  <div className="agent-group-preview-items">
                    {preview.items.map((item, index) => (
                      <div key={`${item.kind}-${item.name}-${index}`}>
                        <strong>{item.name}</strong>
                        <span>{item.action}</span>
                        <small>{item.detail}</small>
                      </div>
                    ))}
                  </div>
                  {preview.warnings.map((warning) => (
                    <p className="inline-warning" key={warning}>
                      {warning}
                    </p>
                  ))}
                  {preview.blockers.map((blocker) => (
                    <p className="inline-error" key={blocker}>
                      {blocker}
                    </p>
                  ))}
                  <footer>
                    <button
                      className="button button-secondary"
                      type="button"
                      onClick={() => setPreview(null)}
                    >
                      Continue reviewing
                    </button>
                    <button
                      className="button button-primary"
                      type="button"
                      onClick={() => void applyGroup()}
                      disabled={busy || preview.blockers.length > 0}
                    >
                      <Check size={14} />
                      {onApplied
                        ? "Apply and return to workspace"
                        : "Apply to project"}
                    </button>
                  </footer>
                </div>
              </div>
            )}
          </>
        ) : !creating ? (
          <div className="agent-groups-empty">
            <Users size={24} />
            <h3>Select or create an Agent Team</h3>
          </div>
        ) : null}
      </section>
    </div>
  );
}

function TeamPackReview({
  pack,
  busy,
  error,
  onChange,
  onInstall,
  onExport,
  onCancel,
}: {
  pack: AgentTeamPackDraft;
  busy: boolean;
  error: string | null;
  onChange: (pack: AgentTeamPackDraft) => void;
  onInstall: (
    conflictStrategy: "default" | "copy" | "reuse" | "exclude",
  ) => void;
  onExport: () => void;
  onCancel: () => void;
}) {
  const [warningsAcknowledged, setWarningsAcknowledged] = useState(false);
  const [conflictStrategy, setConflictStrategy] = useState<
    "default" | "copy" | "reuse" | "exclude"
  >("default");
  const updateTeam = (patch: Partial<AgentTeamPackDraft["team"]>) =>
    onChange({ ...pack, team: { ...pack.team, ...patch } });
  const setLead = (key: string) =>
    onChange({
      ...pack,
      team: {
        ...pack.team,
        leadMemberKey: key,
        members: pack.team.members.map((member) => ({
          ...member,
          isLead: member.key === key,
        })),
      },
    });
  const moveMember = (index: number, offset: number) => {
    const destination = index + offset;
    if (destination < 0 || destination >= pack.team.members.length) return;
    const members = [...pack.team.members];
    [members[index], members[destination]] = [
      members[destination],
      members[index],
    ];
    onChange({ ...pack, team: { ...pack.team, members } });
  };
  const updateAgent = (
    key: string,
    patch: Partial<AgentTeamPackDraft["agents"][number]>,
  ) =>
    onChange({
      ...pack,
      agents: pack.agents.map((agent) =>
        agent.key === key ? { ...agent, ...patch } : agent,
      ),
    });
  const includedMembers = pack.team.members.filter((member) => member.included);
  const blockers = [
    !pack.team.name.trim() ? "Team name is required." : null,
    !pack.team.purpose.trim() ? "Purpose is required." : null,
    !pack.category.trim() ? "Category is required." : null,
    !/^\d+\.\d+\.\d+$/.test(pack.packVersion.trim())
      ? "Pack version must use major.minor.patch form."
      : null,
    includedMembers.length === 0 ? "Include at least one member." : null,
    includedMembers.filter((member) => member.isLead).length !== 1
      ? "Choose exactly one included Team Lead."
      : null,
    ...pack.agents.flatMap((agent) =>
      agent.contextFileLimit > 0 &&
      agent.contextTokenBudget > 0 &&
      agent.runSeconds > 0 &&
      agent.toolCallLimit > 0 &&
      agent.instructions.trim()
        ? []
        : [
            `${agent.name || "Embedded agent"} needs valid runtime limits and instructions.`,
          ],
    ),
  ].filter((value): value is string => Boolean(value));
  return (
    <div className="agent-team-pack-review">
      <header className="agent-group-editor-heading">
        <div>
          <span className="eyebrow">Step 1 of 3 · Review Team Pack</span>
          <h3>{pack.team.name || "Untitled Team Pack"}</h3>
          <p>
            Review and edit the complete bundle before the single all-or-nothing
            install.
          </p>
        </div>
        <div className="agent-team-pack-actions">
          <button
            className="button button-secondary"
            type="button"
            onClick={onCancel}
            disabled={busy}
          >
            Cancel
          </button>
          <button
            className="button button-secondary"
            type="button"
            onClick={onExport}
            disabled={busy}
          >
            <Download size={14} /> Export Pack
          </button>
          <button
            className="button button-primary"
            type="button"
            onClick={() => onInstall(conflictStrategy)}
            disabled={
              busy ||
              Boolean(error && !warningsAcknowledged) ||
              blockers.length > 0
            }
          >
            <Check size={14} /> Install Team Pack
          </button>
        </div>
      </header>
      {error && (
        <div className="inline-warning" role="status">
          {error}
        </div>
      )}
      {error && (
        <button
          className="button button-secondary"
          type="button"
          onClick={() => setWarningsAcknowledged(true)}
          disabled={warningsAcknowledged}
        >
          Acknowledge warnings to continue
        </button>
      )}
      {blockers.length > 0 && (
        <div className="agent-team-pack-blockers" role="alert">
          <strong>Resolve these blockers before installing</strong>
          <ul>
            {blockers.map((blocker) => (
              <li key={blocker}>{blocker}</li>
            ))}
          </ul>
        </div>
      )}
      <div className="agent-team-pack-conflict-note" role="note">
        <strong>Conflict policy</strong>
        <span>
          Exact fingerprint matches reuse an existing library master. Different
          content is installed as a safely renamed Copy; no definition is
          overwritten.
        </span>
        <label>
          Conflict choice
          <select
            value={conflictStrategy}
            onChange={(event) =>
              setConflictStrategy(
                event.target.value as "default" | "copy" | "reuse" | "exclude",
              )
            }
          >
            <option value="default">Reuse exact; copy different content</option>
            <option value="copy">Create copies for name conflicts</option>
            <option value="reuse">Reuse existing definitions by name</option>
            <option value="exclude">Exclude conflicting definitions</option>
          </select>
        </label>
      </div>
      <div className="agent-team-pack-identity">
        <label>
          Team name
          <input
            value={pack.team.name}
            maxLength={80}
            onChange={(event) => updateTeam({ name: event.target.value })}
          />
        </label>
        <label>
          Category
          <input
            value={pack.category}
            maxLength={80}
            onChange={(event) =>
              onChange({ ...pack, category: event.target.value })
            }
          />
        </label>
        <label>
          Pack version
          <input
            value={pack.packVersion}
            maxLength={24}
            onChange={(event) =>
              onChange({ ...pack, packVersion: event.target.value })
            }
          />
        </label>
        <label className="is-wide">
          Purpose
          <textarea
            value={pack.team.purpose}
            maxLength={500}
            rows={3}
            onChange={(event) => updateTeam({ purpose: event.target.value })}
          />
        </label>
      </div>
      <div className="agent-team-pack-review-grid">
        <section className="agent-group-section">
          <div className="agent-group-section-heading">
            <div>
              <h4>
                <Bot size={15} /> Ordered members
              </h4>
              <p>Choose inclusion and exactly one Team Lead.</p>
            </div>
          </div>
          <div className="agent-group-member-list">
            {pack.team.members.map((member, index) => (
              <div
                className={`agent-group-member${member.included ? "" : " is-excluded"}`}
                key={member.key}
              >
                <span>{index + 1}</span>
                <label className="agent-team-pack-member-toggle">
                  <input
                    type="checkbox"
                    checked={member.included}
                    onChange={(event) =>
                      onChange({
                        ...pack,
                        team: {
                          ...pack.team,
                          members: pack.team.members.map((candidate) =>
                            candidate.key === member.key
                              ? {
                                  ...candidate,
                                  included: event.target.checked,
                                  isLead: event.target.checked
                                    ? candidate.isLead
                                    : false,
                                }
                              : candidate,
                          ),
                        },
                      })
                    }
                  />
                  <strong>{member.name}</strong>
                </label>
                <div className="agent-team-member-actions">
                  {member.included && (
                    <button
                      className={`default-choice${member.isLead ? " is-selected" : ""}`}
                      type="button"
                      onClick={() => setLead(member.key)}
                    >
                      <Crown size={12} />{" "}
                      {member.isLead ? "Team Lead" : "Make lead"}
                    </button>
                  )}
                  <button
                    className="icon-button"
                    type="button"
                    aria-label={`Move ${member.name} up`}
                    onClick={() => moveMember(index, -1)}
                    disabled={index === 0}
                  >
                    <ArrowUp size={13} />
                  </button>
                  <button
                    className="icon-button"
                    type="button"
                    aria-label={`Move ${member.name} down`}
                    onClick={() => moveMember(index, 1)}
                    disabled={index === pack.team.members.length - 1}
                  >
                    <ArrowDown size={13} />
                  </button>
                </div>
                {member.sourceKind === "embedded-agent" && member.agentKey && (
                  <details className="agent-team-pack-runtime-details">
                    <summary>Advanced runtime limits</summary>
                    {(() => {
                      const agent = pack.agents.find(
                        (candidate) => candidate.key === member.agentKey,
                      );
                      if (!agent) {
                        return (
                          <p className="field-error">
                            Embedded agent is missing.
                          </p>
                        );
                      }
                      return (
                        <div className="agent-team-pack-runtime-grid">
                          <label>
                            Sandbox
                            <select
                              value={agent.sandboxMode}
                              onChange={(event) =>
                                updateAgent(agent.key, {
                                  sandboxMode: event.target.value,
                                })
                              }
                            >
                              <option value="read-only">Read-only</option>
                              <option value="workspace-write">
                                Workspace write
                              </option>
                            </select>
                          </label>
                          <label>
                            Context files
                            <input
                              type="number"
                              min={1}
                              max={256}
                              value={agent.contextFileLimit}
                              onChange={(event) =>
                                updateAgent(agent.key, {
                                  contextFileLimit: Number(event.target.value),
                                })
                              }
                            />
                          </label>
                          <label>
                            Context tokens
                            <input
                              type="number"
                              min={1}
                              max={200000}
                              value={agent.contextTokenBudget}
                              onChange={(event) =>
                                updateAgent(agent.key, {
                                  contextTokenBudget: Number(
                                    event.target.value,
                                  ),
                                })
                              }
                            />
                          </label>
                          <label>
                            Run seconds
                            <input
                              type="number"
                              min={1}
                              max={7200}
                              value={agent.runSeconds}
                              onChange={(event) =>
                                updateAgent(agent.key, {
                                  runSeconds: Number(event.target.value),
                                })
                              }
                            />
                          </label>
                          <label>
                            Tool calls
                            <input
                              type="number"
                              min={1}
                              max={500}
                              value={agent.toolCallLimit}
                              onChange={(event) =>
                                updateAgent(agent.key, {
                                  toolCallLimit: Number(event.target.value),
                                })
                              }
                            />
                          </label>
                          <label className="is-wide">
                            Instructions
                            <textarea
                              rows={4}
                              maxLength={10000}
                              value={agent.instructions}
                              onChange={(event) =>
                                updateAgent(agent.key, {
                                  instructions: event.target.value,
                                })
                              }
                            />
                          </label>
                        </div>
                      );
                    })()}
                  </details>
                )}
              </div>
            ))}
          </div>
        </section>
        <section className="agent-group-section">
          <div className="agent-group-section-heading">
            <div>
              <h4>
                <Sparkles size={15} /> Shared skills
              </h4>
              <p>Editable SKILL.md files bundled for every member.</p>
            </div>
          </div>
          <div className="agent-team-pack-skill-list">
            {pack.skills.map((skill) => (
              <details key={skill.key}>
                <summary>
                  <strong>{skill.name}</strong>
                  <span>
                    {skill.files.length} file
                    {skill.files.length === 1 ? "" : "s"}
                  </span>
                </summary>
                <div>
                  {skill.files.map((file) => (
                    <div
                      className="agent-team-pack-file"
                      key={`${skill.key}-${file.path}`}
                    >
                      <code>{file.path}</code>
                      <small>
                        {file.bytes} bytes · {file.sha256.slice(0, 12)}…
                      </small>
                      <pre>
                        {file.path === "SKILL.md"
                          ? file.contents
                          : "Binary or supporting bundle file"}
                      </pre>
                    </div>
                  ))}
                </div>
              </details>
            ))}
          </div>
        </section>
      </div>
      <footer className="agent-team-pack-install-footer">
        <span>
          Pack {pack.packVersion} ·{" "}
          {pack.team.members.filter((member) => member.included).length} members
          · {pack.skills.length} skills
        </span>
        <span>
          Next: install the reusable library masters, then review and use the
          team in this project.
        </span>
      </footer>
    </div>
  );
}
