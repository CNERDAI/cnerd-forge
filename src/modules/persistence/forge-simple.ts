import { invoke } from "@tauri-apps/api/core";
import type {
  AgentGroup,
  AgentGroupDraft,
  AgentProfile,
  LibraryItem,
  ProjectSetupInventory,
  RuntimeModel,
  SkillCatalogEntry,
} from "../core/types";

export type MasterKind = "agent" | "skill" | "team";
export type ForgeDefinitionKind = Exclude<MasterKind, "team">;
export type ForgeRevisionField = "description" | "instructions";

export interface MasterLibrary {
  agents: AgentProfile[];
  skills: (LibraryItem & { masterId: string })[];
  teams: AgentGroup[];
  teamSkillCatalog: SkillCatalogEntry[];
}

interface MasterRevision {
  id: string;
  createdAt: string;
  action: string;
}

export interface ForgeDefinitionContent {
  name: string;
  description: string;
  instructions: string;
}

export interface ForgeDefinitionProposal extends ForgeDefinitionContent {
  rationale: string;
}

export interface ForgeTeamProposal {
  name: string;
  description: string;
  agents: { sourceKind: "library"; sourceId: string; isDefault: boolean }[];
  defaultAgentId: string | null;
  skillIds: string[];
  rationale: string;
  missingRoles: string[];
}

export interface ForgeRevisionProposal {
  text: string;
  rationale: string;
}

export interface ModelReview {
  status: string;
  source: string;
  checked_at: string;
  rationale: string;
  proposal?: ForgeDefinitionProposal | null;
  base_version?: string | null;
  guidance_version?: string | null;
}

export interface ImportPreview {
  token: string;
  name: string;
  files: string[];
}

interface PublishItem {
  kind: MasterKind;
  id: string;
  path: string;
  status: string;
}

interface ProjectScan {
  inventory: ProjectSetupInventory;
  published: PublishItem[];
  recovery_needed?: boolean;
}

export interface PublishPreview {
  token: string;
  entries: {
    path: string;
    status: string;
    before?: string | null;
    after?: string | null;
    files: string[];
    changes?: { path: string; status: string }[];
  }[];
}

export type UpdateKind = "agent" | "skill";
export type UpdateAction =
  "link" | "publish" | "replace" | "promote" | "record-shared-version";
export type UpdateStatus =
  | "current"
  | "update"
  | "edited"
  | "conflict"
  | "missing"
  | "shared-version"
  | "match"
  | "independent"
  | "needs-review";

export interface UpdateMaster {
  id: string;
  name: string;
}

export interface UpdateCopy {
  projectId: string;
  projectName: string;
  name: string;
  path: string;
  status: UpdateStatus;
  masters: UpdateMaster[];
  issue: string | null;
  canImport: boolean;
  canPromote: boolean;
  needsRecovery: boolean;
}

export interface UpdateInventory {
  copies: UpdateCopy[];
  warnings: string[];
  writable: boolean;
}

export interface UpdateTarget {
  projectId: string;
  kind: UpdateKind;
  masterId: string;
  path: string;
}

export interface UpdatePreview {
  token: string;
  status: UpdateStatus;
  masterPath: string;
  projectPath: string;
  files: {
    path: string;
    status: string;
    master: string | null;
    project: string | null;
    masterMode: number | null;
    projectMode: number | null;
  }[];
}

export const simpleForge = {
  listLibrary: () => invoke<MasterLibrary>("list_master_library"),
  readSkill: (id: string) =>
    invoke<{ contents: string; fingerprint: string }>("get_master_skill", {
      id,
    }),
  saveAgent: (
    id: string | undefined,
    expectedRevision: number | undefined,
    draft: Pick<
      ForgeDefinitionProposal,
      "name" | "description" | "instructions"
    >,
  ) =>
    invoke<AgentProfile>("save_master_agent", { id, expectedRevision, draft }),
  saveSkill: (
    id: string | undefined,
    expectedFingerprint: string | undefined,
    name: string,
    contents: string,
  ) =>
    invoke<string>("save_master_skill", {
      id,
      expectedFingerprint,
      name,
      contents,
    }),
  saveTeam: (
    id: string | undefined,
    expectedRevision: number | undefined,
    draft: AgentGroupDraft,
  ) => invoke<AgentGroup>("save_master_team", { id, expectedRevision, draft }),
  duplicate: (kind: MasterKind, id: string) =>
    invoke<string>("duplicate_master_item", { kind, id }),
  revisions: (kind: MasterKind, id: string) =>
    invoke<MasterRevision[]>("list_master_revisions", { kind, id }),
  readRevision: (kind: MasterKind, id: string, revisionId: string) =>
    invoke<{
      title: string;
      summary: string;
      contents: string;
      files: string[];
    }>("read_master_revision", { kind, id, revisionId }),
  restore: (
    kind: MasterKind,
    id: string,
    revisionId: string,
    expectedVersion: string,
  ) =>
    invoke<void>("restore_master_revision", {
      kind,
      id,
      revisionId,
      expectedVersion,
    }),
  draft: (kind: ForgeDefinitionKind, brief: string, model?: string) =>
    invoke<ForgeDefinitionProposal>("draft_forge_definition", {
      kind,
      brief,
      model,
    }),
  draftTeam: (brief: string, model?: string) =>
    invoke<ForgeTeamProposal>("draft_forge_team", { brief, model }),
  revise: (
    kind: ForgeDefinitionKind,
    field: ForgeRevisionField,
    { name, description, instructions }: ForgeDefinitionContent,
    request: string,
    model?: string,
  ) =>
    invoke<ForgeRevisionProposal>("revise_forge_definition", {
      kind,
      field,
      current: { name, description, instructions },
      request,
      model,
    }),
  listModels: () => invoke<RuntimeModel[]>("list_forge_models"),
  reviewModel: (model: string, kind: "agent" | "skill", id: string) =>
    invoke<ModelReview>("review_forge_model", { model, kind, id }),
  scanProject: (projectId: string) =>
    invoke<ProjectScan>("scan_forge_project", { projectId }),
  listUpdates: (projectId: string, kind: UpdateKind) =>
    invoke<UpdateInventory>("list_forge_updates", { projectId, kind }),
  previewUpdate: (target: UpdateTarget) =>
    invoke<UpdatePreview>("preview_forge_update", { target }),
  applyUpdate: (target: UpdateTarget, token: string, action: UpdateAction) =>
    invoke<{ warning: string | null }>("apply_forge_update", {
      target,
      token,
      action,
    }),
  previewPublish: (projectId: string, kind: MasterKind, id: string) =>
    invoke<PublishPreview>("preview_forge_publish", { projectId, kind, id }),
  applyPublish: (
    projectId: string,
    kind: MasterKind,
    id: string,
    token: string,
  ) =>
    invoke<PublishPreview>("apply_forge_publish", {
      projectId,
      kind,
      id,
      token,
    }),
  previewImport: (projectId: string, kind: "agent" | "skill", path: string) =>
    invoke<ImportPreview>("preview_forge_import", { projectId, kind, path }),
  applyImport: (
    projectId: string,
    kind: "agent" | "skill",
    path: string,
    token: string,
    newName?: string,
  ) =>
    invoke<{ id: string }>("apply_forge_import", {
      projectId,
      kind,
      path,
      token,
      ...(newName === undefined ? {} : { newName }),
    }),
  recoverPublish: (projectId: string) =>
    invoke<{ recovered: number }>("recover_forge_publish", { projectId }),
  cancelPublish: (projectId: string) =>
    invoke<{ canceled: boolean; restored?: number }>("cancel_forge_publish", {
      projectId,
    }),
  openProject: (projectId: string) =>
    invoke<void>("open_forge_project_in_codex", { projectId }),
};
