import type { CollaborationRun, RunHistory, SessionHistoryPage } from "./types";

export interface ConversationExportTurn {
  prompt: string;
  response: string;
}

export interface StructuredProposal {
  name?: string;
  description?: string;
  instructions: string;
  rationale?: string;
}

type GetSessionHistoryPage = (
  sessionId: string,
  beforeRunId: string | null,
  limit: number,
) => Promise<SessionHistoryPage>;

export async function loadCompleteSessionHistory(
  sessionId: string,
  getPage: GetSessionHistoryPage,
): Promise<RunHistory[]> {
  const runs: RunHistory[] = [];
  let beforeRunId: string | null = null;

  while (true) {
    const page = await getPage(sessionId, beforeRunId, 100);
    runs.unshift(...page.runs);
    if (!page.hasMore) return runs;

    const nextBeforeRunId = page.runs[0]?.run.id;
    if (!nextBeforeRunId || nextBeforeRunId === beforeRunId) {
      throw new Error("The complete conversation history could not be loaded.");
    }
    beforeRunId = nextBeforeRunId;
  }
}

export function buildConversationMarkdown(
  agentName: string,
  turns: ConversationExportTurn[],
) {
  const displayName = agentName.trim() || "Codex";
  const sections = turns.flatMap((turn) => {
    const messages: string[] = [];
    const prompt = turn.prompt.trim();
    const response = turn.response.trim();
    if (prompt) messages.push(`## You\n\n${prompt}`);
    if (response) messages.push(`## ${displayName}\n\n${response}`);
    return messages;
  });

  return [`# ${displayName} conversation`, ...sections].join("\n\n");
}

export function buildCollaborationMarkdown(run: CollaborationRun): string {
  const finalizer = run.participants.find(
    (participant) => participant.id === run.finalizerParticipantId,
  );
  const inputs = collaborationInputNames(run.inputSnapshotJson);
  const participants = run.participants.map((participant) => {
    const provider =
      participant.executionTarget.providerId === "anthropic"
        ? "Claude"
        : participant.executionTarget.providerId === "codex"
          ? "OpenAI"
          : participant.executionTarget.providerId;
    const final =
      participant.id === run.finalizerParticipantId
        ? " — Final synthesizer"
        : "";
    return `- ${participant.agentName} — ${provider} / ${participant.executionTarget.modelId ?? "Auto"}${final}`;
  });
  const artifacts = new Map(
    run.artifacts.map((artifact) => [artifact.id, artifact]),
  );
  const emittedArtifacts = new Set<string>();
  const discussion: string[] = [];
  for (const event of [...run.timeline].sort(
    (a, b) => a.sequence - b.sequence,
  )) {
    const artifact =
      event.eventType === "artifact-saved" && event.artifactId
        ? artifacts.get(event.artifactId)
        : undefined;
    if (artifact) {
      if (emittedArtifacts.has(artifact.id)) continue;
      emittedArtifacts.add(artifact.id);
      const source = run.participants.find(
        (participant) => participant.id === artifact.participantId,
      );
      discussion.push(
        `### ${source ? collaborationParticipantExportName(source) : "Workflow"} — ${artifactExportLabel(artifact.artifactKind, artifact.round)}\n\n${artifact.content.trim()}`,
      );
      continue;
    }
    if (
      [
        "handoff-delivered",
        "participant-failed",
        "retry-started",
        "run-needs-attention",
        "run-completed",
        "history-reconstructed",
      ].includes(event.eventType)
    ) {
      discussion.push(`- ${event.summary}`);
    }
  }
  for (const artifact of run.artifacts) {
    if (emittedArtifacts.has(artifact.id)) continue;
    const source = run.participants.find(
      (participant) => participant.id === artifact.participantId,
    );
    discussion.push(
      `### ${source ? collaborationParticipantExportName(source) : "Workflow"} — ${artifactExportLabel(artifact.artifactKind, artifact.round)}\n\n${artifact.content.trim()}`,
    );
  }
  return [
    "# Model collaboration",
    `## Objective\n\n${run.objective.trim()}`,
    `## Shared inputs\n\n${inputs.length > 0 ? inputs.map((name) => `- ${name}`).join("\n") : "No pinned shared inputs."}`,
    `## Participants\n\n${participants.join("\n")}`,
    `## Collaboration setup\n\n- Peer-review rounds: ${run.reviewRounds}\n- Final synthesizer: ${finalizer ? collaborationParticipantExportName(finalizer) : "Not recorded"}\n- Final state: ${run.state.replace(/-/g, " ")}`,
    `## Ordered discussion\n\n${discussion.join("\n\n") || "No saved discussion yet."}`,
  ].join("\n\n");
}

function collaborationParticipantExportName(
  participant: CollaborationRun["participants"][number],
): string {
  const provider =
    participant.executionTarget.providerId === "anthropic"
      ? "Claude"
      : participant.executionTarget.providerId === "codex"
        ? "OpenAI"
        : participant.executionTarget.providerId;
  return `${participant.agentName} (${provider})`;
}

function collaborationInputNames(snapshot: string): string[] {
  try {
    const parsed: unknown = JSON.parse(snapshot);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .map((value) => {
        if (!value || typeof value !== "object") return null;
        const input = value as { name?: unknown; path?: unknown };
        if (typeof input.name === "string") return input.name;
        if (typeof input.path !== "string") return null;
        return input.path.split(/[\\/]/).filter(Boolean).pop() ?? input.path;
      })
      .filter((value): value is string => Boolean(value));
  } catch {
    return [];
  }
}

function artifactExportLabel(kind: string, round: number): string {
  if (kind === "initial") return "Independent analysis";
  if (kind === "revision") return `Peer-review revision ${round}`;
  if (kind === "final-synthesis") return "Final synthesis";
  return kind.replace(/-/g, " ");
}

export function parseStructuredProposal(
  text: string,
): StructuredProposal | null {
  const trimmed = text.trim();
  const candidate =
    trimmed.startsWith("```json") && trimmed.endsWith("```")
      ? trimmed.slice(7, -3).trim()
      : trimmed;
  if (!candidate.startsWith("{") || !candidate.endsWith("}")) return null;

  try {
    const parsed: unknown = JSON.parse(candidate);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      return null;
    }
    const record = parsed as Record<string, unknown>;
    if (
      typeof record.instructions !== "string" ||
      ![record.name, record.description, record.rationale].some(
        (value) => typeof value === "string",
      )
    ) {
      return null;
    }
    return {
      name: stringField(record.name),
      description: stringField(record.description),
      instructions: record.instructions.trim(),
      rationale: stringField(record.rationale),
    };
  } catch {
    return null;
  }
}

export function responseMarkdown(text: string) {
  const proposal = parseStructuredProposal(text);
  if (!proposal) return text;
  return [
    proposal.name ? `## Name\n\n${proposal.name}` : null,
    proposal.description ? `## Description\n\n${proposal.description}` : null,
    `## Instructions\n\n${proposal.instructions}`,
    proposal.rationale ? `## Rationale\n\n${proposal.rationale}` : null,
  ]
    .filter((section): section is string => Boolean(section))
    .join("\n\n");
}

function stringField(value: unknown) {
  return typeof value === "string" && value.trim() ? value.trim() : undefined;
}
