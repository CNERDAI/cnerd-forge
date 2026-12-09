import type {
  AgentExecutionTarget,
  AgentProfile,
  MachinePermissionState,
  RoutingOverride,
  RuntimeSession,
  TaskAttachment,
} from "./types";

export interface FirstTaskSnapshot {
  rawText: string;
  prompt: string;
  attachments: TaskAttachment[];
  routingOverride: RoutingOverride;
  checkSkills: boolean;
  excludedSkillNames: string[];
  previewSkillNames: string[];
  webResearchEnabled: boolean;
  draftRevision: number;
}

export interface FirstTaskIntent {
  id: string;
  projectId: string;
  environmentId: string | null;
  profileId: string;
  profileRevision: number;
  executionTarget: AgentExecutionTarget;
  approvalPolicy: "manual" | "yolo";
  task: FirstTaskSnapshot;
}

export type SessionStartOutcome =
  | { kind: "started"; runtime: RuntimeSession; warning?: string }
  | { kind: "capacity_blocked" }
  | { kind: "failed"; message: string }
  | { kind: "uncertain"; message: string; sessionId?: string };

export type TaskSubmitOutcome =
  | { kind: "accepted"; runId: string; warning?: string }
  | { kind: "failed"; message: string; sessionId: string }
  | { kind: "uncertain"; message: string; sessionId: string };

export type FirstTaskProgress =
  | "idle"
  | "reviewing"
  | "starting_session"
  | "submitting_task"
  | "accepted"
  | "capacity_blocked"
  | "failed"
  | "uncertain";

export interface AccessSummary {
  canConfirm: boolean;
  effectiveSandbox: "read-only" | "workspace-write" | null;
  text: string;
}

export function buildFirstTaskSnapshot(input: {
  rawText: string;
  attachments: TaskAttachment[];
  routingOverride: RoutingOverride;
  checkSkills: boolean;
  excludedSkillNames: string[];
  previewSkillNames: string[];
  webResearchEnabled: boolean;
  draftRevision: number;
}): FirstTaskSnapshot {
  const rawText = input.rawText;
  const prompt =
    rawText.trim() ||
    (input.attachments.length === 1
      ? "Review the attached file."
      : "Review the attached files.");
  return {
    ...input,
    rawText,
    prompt,
    attachments: input.attachments.map((attachment) => ({ ...attachment })),
    excludedSkillNames: [...input.excludedSkillNames],
    previewSkillNames: [...input.previewSkillNames],
  };
}

export function summarizeAccess(
  profile: AgentProfile | null,
  machine: MachinePermissionState | null,
): AccessSummary {
  if (!profile || !machine) {
    return {
      canConfirm: false,
      effectiveSandbox: null,
      text: "Checking access…",
    };
  }
  const effectiveSandbox =
    profile.sandboxMode === "workspace-write" &&
    machine.ceiling === "workspace_write"
      ? "workspace-write"
      : "read-only";
  return {
    canConfirm: true,
    effectiveSandbox,
    text:
      effectiveSandbox === "workspace-write"
        ? "Can edit this project · Sensitive actions require review"
        : "Can read this project · Changes require a different access level",
  };
}

export function isUncertainLaunchError(message: string): boolean {
  return /could not be confirmed|uncertain|response channel closed/i.test(
    message,
  );
}
