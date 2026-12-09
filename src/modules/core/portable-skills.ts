export interface SetupSkill {
  name: string;
  description: string;
  reason: string;
  state: "connected" | "recommended" | "needs-attention";
  selected: boolean;
  recommendationKind?: "core" | "project" | "existing";
  existingPaths: string[];
  addPaths: string[];
  fingerprint: string;
  issue: string | null;
}

export interface SkillSetupPreview {
  workspacePath: string;
  projectKind: "new" | "existing";
  existingGuidance: string[];
  existingAgentCount: number;
  skills: SetupSkill[];
  guidance: { path: string; before: string; after: string }[];
  warnings: string[];
  fingerprint: string;
}
