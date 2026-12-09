import type { RoutingOverride, TaskAttachment } from "./types";

export interface ProjectComposerDraft {
  revision: number;
  composerValue: string;
  attachments: TaskAttachment[];
  checkSkills: boolean;
  excludedSkillNames: string[];
  routingOverride: RoutingOverride;
  webResearchEnabled: boolean;
}

export const EMPTY_PROJECT_DRAFT: ProjectComposerDraft = {
  revision: 0,
  composerValue: "",
  attachments: [],
  checkSkills: true,
  excludedSkillNames: [],
  routingOverride: null,
  webResearchEnabled: false,
};

export function storeProjectDraft(
  drafts: Map<string, ProjectComposerDraft>,
  projectId: string,
  draft: ProjectComposerDraft,
) {
  drafts.set(projectId, {
    ...draft,
    attachments: [...draft.attachments],
    excludedSkillNames: [...draft.excludedSkillNames],
  });
}

export function loadProjectDraft(
  drafts: Map<string, ProjectComposerDraft>,
  projectId: string,
): ProjectComposerDraft {
  const draft = drafts.get(projectId) ?? EMPTY_PROJECT_DRAFT;
  return {
    ...draft,
    attachments: [...draft.attachments],
    excludedSkillNames: [...draft.excludedSkillNames],
  };
}
