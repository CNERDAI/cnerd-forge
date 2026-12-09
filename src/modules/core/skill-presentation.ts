import type { SkillInventoryItem, SkillLocation } from "./types";

export function projectSkillCopy(
  item: SkillInventoryItem,
): SkillLocation | null {
  return (
    item.locations.find(
      (location) => location.scope === "project" && location.path !== null,
    ) ??
    item.locations.find((location) => location.origin === "cnerd-core") ??
    item.locations.find(
      (location) => location.enabled && location.path !== null,
    ) ??
    null
  );
}

export function skillCopyGroups(item: SkillInventoryItem): SkillLocation[][] {
  const groups = new Map<string, SkillLocation[]>();
  for (const location of item.locations) {
    if (!location.path) continue;
    const key = location.fingerprint ?? location.id;
    groups.set(key, [...(groups.get(key) ?? []), location]);
  }
  return [...groups.values()];
}

export function skillDate(value: string | null | undefined): string {
  if (!value || Number.isNaN(Date.parse(value))) return "Unknown";
  return new Date(value).toLocaleString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}
