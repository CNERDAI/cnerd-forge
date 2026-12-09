import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { RoutedAgentEvents, RuntimeEventEnvelope } from "../core/types";
import { normalizeClaudeEnvelope } from "../claude-adapter/normalize";
import { normalizeOpenAICompatibleEnvelope } from "../openai-compatible/normalize";
import { normalizeCodexEnvelope } from "./normalize";

export interface AgentRuntimeProvider {
  readonly id: string;
  subscribe(onEvents: (events: RoutedAgentEvents) => void): Promise<UnlistenFn>;
}

function isRuntimeEnvelope(value: unknown): value is RuntimeEventEnvelope {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<RuntimeEventEnvelope>;
  return (
    typeof candidate.sessionId === "string" &&
    typeof candidate.projectId === "string" &&
    typeof candidate.providerId === "string" &&
    "payload" in candidate
  );
}

export function normalizeRuntimeEventEnvelope(
  payload: unknown,
): RoutedAgentEvents | null {
  if (!isRuntimeEnvelope(payload)) return null;
  const events =
    payload.providerId === "anthropic"
      ? normalizeClaudeEnvelope(payload.payload)
      : payload.providerId === "openai-compatible"
        ? normalizeOpenAICompatibleEnvelope(payload.payload)
        : normalizeCodexEnvelope(payload.payload);
  if (events.length === 0) return null;
  return {
    sessionId: payload.sessionId,
    projectId: payload.projectId,
    providerId: payload.providerId,
    runId: typeof payload.runId === "string" ? payload.runId : null,
    sequence:
      typeof payload.sequence === "number" && Number.isFinite(payload.sequence)
        ? payload.sequence
        : null,
    events,
  };
}

export const codexProvider: AgentRuntimeProvider = {
  id: "multi-provider",
  subscribe: async (onEvents) => {
    const route = ({ payload }: { payload: unknown }) => {
      const routed = normalizeRuntimeEventEnvelope(payload);
      if (routed) onEvents(routed);
    };
    const unlisten = await Promise.all([
      listen<unknown>("codex://event", route),
      listen<unknown>("runtime://event", route),
    ]);
    return () => unlisten.forEach((stop) => stop());
  },
};
