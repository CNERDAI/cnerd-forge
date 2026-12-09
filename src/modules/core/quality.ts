import type { QualityTask, QualityRequirement } from "./application-contract";
export type {
  QualityTask,
  QualityRequirement,
  QualityEvidence,
  QualityProfile,
} from "./application-contract";
export function requirementStatus(
  task: QualityTask,
  requirement: QualityRequirement,
) {
  const evidence = [...task.evidence]
    .reverse()
    .find(
      (e) =>
        e.revision === task.revision &&
        e.requirementId === requirement.id &&
        e.source !== "agent_claim",
    );
  if (!evidence) return "Not verified";
  if (requirement.review && evidence.source !== "independent_review")
    return "Independent review needed";
  return evidence.passed ? "Passed" : "Failed";
}
