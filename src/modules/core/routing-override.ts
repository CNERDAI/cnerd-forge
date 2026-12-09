import type { RoutingTier } from "./types";

export type RoutingOverrideAction =
  | { type: "select"; tier: RoutingTier | null }
  | { type: "reset"; reason: "sent" | "project" | "session" | "history" };

export function routingOverrideReducer(
  state: RoutingTier | null,
  action: RoutingOverrideAction,
): RoutingTier | null {
  if (action.type === "select") return action.tier;
  return action.reason === "sent" ? state : null;
}
