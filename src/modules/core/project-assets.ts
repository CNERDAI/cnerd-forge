import type {
  AgentGroup,
  AgentLibraryEntry,
  AgentProfile,
  BundledSkill,
  Project,
  ProjectSetupInventory,
  SkillInventory,
  SkillInventoryItem,
  SkillLocation,
} from "./types";

export type ProjectAssetStatus =
  "available" | "disabled" | "needs-attention" | "unknown";

export interface ProjectAgentAsset {
  id: string;
  name: string;
  description: string;
  status: ProjectAssetStatus;
  needsAttention: boolean;
  origins: string[];
  references: string[];
  portable: boolean;
}

export interface ProjectSkillAsset {
  id: string;
  name: string;
  displayName: string;
  description: string;
  status: ProjectAssetStatus;
  needsAttention: boolean;
  origins: string[];
  references: string[];
  portable: boolean;
  inventoryItem: SkillInventoryItem;
}

export interface ProjectAssetSnapshot {
  agents: ProjectAgentAsset[];
  skills: ProjectSkillAsset[];
  libraryAgentCount: number;
  librarySkillCount: number;
  agentNeedsAttentionCount: number;
  skillNeedsAttentionCount: number;
  coverageComplete: boolean;
}

function canonicalName(value: string): string {
  const normalized = value
    .toLocaleLowerCase()
    .replace(/[-_]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return normalized === "operation integrity"
    ? "operational integrity"
    : normalized;
}

function titleFromIdentifier(value: string): string {
  return value
    .split(/[-_\s]+/)
    .filter(Boolean)
    .map((part) => `${part[0]?.toLocaleUpperCase() ?? ""}${part.slice(1)}`)
    .join(" ");
}

function unique(values: string[]): string[] {
  return [...new Set(values.filter(Boolean))];
}

function syntheticLocation(
  id: string,
  origin: string,
  scope: string,
  path: string | null,
  fingerprint: string | null,
  options: {
    enabled?: boolean;
    editable?: boolean;
    provider?: string;
    pluginId?: string | null;
    pluginName?: string | null;
    valid?: boolean;
  } = {},
): SkillLocation {
  return {
    id,
    scope,
    origin,
    provider:
      options.provider ?? (origin === "cnerd-core" ? "shared" : "cnerd"),
    path,
    pluginId: options.pluginId ?? null,
    pluginName: options.pluginName ?? null,
    enabled: options.enabled ?? true,
    editable: options.editable ?? false,
    fingerprint,
    version: null,
    valid: options.valid,
  };
}

function syntheticSkill(
  id: string,
  name: string,
  displayName: string,
  description: string,
  location: SkillLocation,
  status: ProjectAssetStatus,
): SkillInventoryItem {
  return {
    id,
    name,
    displayName,
    description,
    status,
    providers: [location.provider],
    version: location.version,
    conflictState: "none",
    locations: [location],
    contentPreview: null,
    previewTruncated: false,
  };
}

function isProjectSkillLocation(location: SkillLocation): boolean {
  return (
    location.origin === "cnerd-core" ||
    location.scope === "project" ||
    location.scope === "core" ||
    location.origin === "applied-team" ||
    location.origin === "legacy-runtime" ||
    location.origin === "project-file" ||
    location.origin === "codex" ||
    location.origin === "plugin"
  );
}

function projectSkillStatus(item: SkillInventoryItem): ProjectAssetStatus {
  const projectLocations = item.locations.filter(isProjectSkillLocation);
  if (projectLocations.length === 0) return "unknown";
  if (item.status === "needs-attention") return "needs-attention";
  if (
    projectLocations.some(
      (location) =>
        location.valid !== false &&
        (location.enabled ||
          location.origin === "cnerd-core" ||
          location.origin === "legacy-runtime"),
    )
  ) {
    return "available";
  }
  if (projectLocations.every((location) => location.valid === false)) {
    return "needs-attention";
  }
  return "disabled";
}

function agentOrigins(profile: AgentProfile, portable: boolean): string[] {
  return unique([
    profile.kind === "builtin" ? "CNERD role" : "Project profile",
    portable ? "Portable project file" : "",
  ]);
}

export function buildProjectAssetSnapshot({
  project,
  profiles,
  agentLibrary,
  bundledSkills,
  skillInventory,
  inventory,
  appliedGroup,
}: {
  project: Project;
  profiles: AgentProfile[];
  agentLibrary: AgentLibraryEntry[];
  bundledSkills: BundledSkill[];
  skillInventory: SkillInventory | null;
  inventory: ProjectSetupInventory | null;
  appliedGroup: AgentGroup | null;
}): ProjectAssetSnapshot {
  const portableAgents = inventory?.agents ?? [];
  const activeProfiles = profiles.filter(
    (profile) => profile.state === "active",
  );
  const activeProfileNames = new Set(
    activeProfiles.map((profile) => canonicalName(profile.name)),
  );
  const agents = activeProfiles
    .map((profile) => {
      const matchingPortable = portableAgents.filter(
        (item) => canonicalName(item.name) === canonicalName(profile.name),
      );
      const portable =
        profile.kind === "project-file" || matchingPortable.length > 0;
      const healthy = Boolean(
        profile.name.trim() &&
        profile.instructions.trim() &&
        matchingPortable.every((item) => item.valid),
      );
      return {
        id: profile.id,
        name: profile.name,
        description: profile.description,
        status: healthy ? "available" : "needs-attention",
        needsAttention: !healthy,
        origins: unique([
          ...agentOrigins(profile, portable),
          appliedGroup?.agents.some(
            (member) =>
              member.sourceId === profile.id ||
              (member.sourceKind === "builtin-role" &&
                member.sourceId === profile.role),
          )
            ? "Applied team"
            : "",
        ]),
        references: matchingPortable.map((item) => item.path),
        portable,
      } satisfies ProjectAgentAsset;
    })
    .concat(
      portableAgents
        .filter((item) => !activeProfileNames.has(canonicalName(item.name)))
        .map(
          (item) =>
            ({
              id: item.id,
              name: item.name,
              description: item.description,
              status: item.valid ? "available" : "needs-attention",
              needsAttention: !item.valid,
              origins: ["Portable project file"],
              references: [item.path],
              portable: true,
            }) satisfies ProjectAgentAsset,
        ),
    )
    .sort((left, right) => left.name.localeCompare(right.name));

  const catalogItems = skillInventory?.items ?? [];
  const portableSkills = inventory?.skills ?? [];
  const skillScopeMode = project.skillScopeMode ?? "legacy";
  type WorkingSkill = {
    item: SkillInventoryItem;
    portable: boolean;
    needsAttention: boolean;
    references: string[];
  };
  const working = new Map<string, WorkingSkill>();

  const ensureWorking = (source: SkillInventoryItem): WorkingSkill => {
    const current = working.get(source.id);
    if (current) return current;
    const next = {
      item: { ...source, locations: [...source.locations] },
      portable: false,
      needsAttention: false,
      references: [],
    };
    working.set(source.id, next);
    return next;
  };
  const addLocation = (target: WorkingSkill, location: SkillLocation) => {
    const duplicate = target.item.locations.some(
      (current) =>
        current.id === location.id ||
        (current.path !== null &&
          location.path !== null &&
          current.path === location.path),
    );
    if (!duplicate) target.item.locations.push(location);
  };
  const namedCandidates = (name: string) =>
    catalogItems.filter(
      (item) =>
        canonicalName(item.name || item.displayName) === canonicalName(name),
    );
  const associationCandidate = (name: string, preferredId?: string) => {
    const candidates = [
      ...namedCandidates(name),
      ...[...working.values()]
        .map((entry) => entry.item)
        .filter((item) => canonicalName(item.name) === canonicalName(name)),
    ];
    const candidate = [...candidates].sort((left, right) => {
      const score = (item: SkillInventoryItem) => {
        let value = item.id === preferredId ? 1_000 : 0;
        if (item.locations.some((location) => location.origin === "cnerd-core"))
          value += 200;
        if (item.locations.some((location) => location.origin !== "plugin"))
          value += 100;
        if (item.locations.every((location) => location.origin === "plugin"))
          value -= 500;
        return value;
      };
      return score(right) - score(left) || left.id.localeCompare(right.id);
    })[0];
    if (
      candidate &&
      candidate.id !== preferredId &&
      candidate.locations.every((location) => location.origin === "plugin")
    ) {
      return undefined;
    }
    return candidate;
  };

  for (const item of catalogItems) {
    if (item.locations.some(isProjectSkillLocation)) ensureWorking(item);
  }

  for (const bundled of bundledSkills) {
    if (
      !bundled.core &&
      (skillScopeMode !== "legacy" || bundled.optInOnly) &&
      bundled.installedState === "missing"
    ) {
      continue;
    }
    const location = syntheticLocation(
      `bundled:${bundled.name}`,
      bundled.core ? "cnerd-core" : "legacy-runtime",
      bundled.core ? "core" : "project",
      bundled.source,
      bundled.fingerprint,
    );
    location.version = bundled.version;
    const candidate = associationCandidate(bundled.name);
    const target = candidate
      ? ensureWorking(candidate)
      : ensureWorking(
          syntheticSkill(
            `cnerd:skill:${bundled.name}`,
            bundled.name,
            bundled.displayName,
            bundled.description,
            location,
            "available",
          ),
        );
    addLocation(target, location);
  }

  for (const teamSkill of appliedGroup?.skills ?? []) {
    const candidate = associationCandidate(
      teamSkill.name || teamSkill.skillId,
      teamSkill.skillId,
    );
    const location = syntheticLocation(
      `team:${appliedGroup?.id ?? "unknown"}:${teamSkill.skillId}`,
      "applied-team",
      "project",
      null,
      null,
      { enabled: teamSkill.available, valid: teamSkill.available },
    );
    const target = candidate
      ? ensureWorking(candidate)
      : ensureWorking(
          syntheticSkill(
            teamSkill.skillId,
            teamSkill.name || teamSkill.skillId,
            teamSkill.name || titleFromIdentifier(teamSkill.skillId),
            teamSkill.description || "Project-associated team skill",
            location,
            teamSkill.available ? "available" : "needs-attention",
          ),
        );
    addLocation(target, location);
    target.references.push(`Team reference: ${teamSkill.skillId}`);
    target.needsAttention ||= !teamSkill.available;
  }

  for (const portableSkill of portableSkills) {
    const pathCandidate = catalogItems.find((item) =>
      item.locations.some(
        (location) =>
          location.path === portableSkill.path ||
          location.path?.endsWith(`/${portableSkill.path}`),
      ),
    );
    const candidate =
      [...working.values()].find(
        (entry) =>
          canonicalName(entry.item.name) ===
            canonicalName(portableSkill.name) &&
          entry.item.locations.some((location) => location.origin !== "plugin"),
      )?.item ??
      pathCandidate ??
      associationCandidate(portableSkill.name);
    const location = syntheticLocation(
      portableSkill.id,
      "project-file",
      "project",
      portableSkill.path,
      portableSkill.metadata
        .find((entry) => entry.startsWith("Bundle fingerprint: "))
        ?.slice("Bundle fingerprint: ".length) ?? null,
      {
        enabled: portableSkill.valid,
        editable: portableSkill.editable,
        provider:
          portableSkill.metadata
            .find((entry) => entry.startsWith("Provider:"))
            ?.slice("Provider:".length)
            .trim()
            .toLocaleLowerCase() ?? "shared",
        valid: portableSkill.valid,
      },
    );
    const target = candidate
      ? ensureWorking(candidate)
      : ensureWorking(
          syntheticSkill(
            `project-skill:${portableSkill.id}`,
            portableSkill.name,
            titleFromIdentifier(portableSkill.name),
            portableSkill.description,
            location,
            portableSkill.valid ? "available" : "needs-attention",
          ),
        );
    addLocation(target, location);
    target.portable ||=
      portableSkill.valid &&
      portableSkill.scope === "project" &&
      !portableSkill.linkedSource;
    target.references.push(portableSkill.path);
    target.needsAttention ||= !portableSkill.valid;
  }

  const skills = [...working.values()]
    .map(({ item, portable, needsAttention: definitionIssue, references }) => {
      const status = projectSkillStatus(item);
      // Library variants are not defects in a connected project skill.
      const projectHashes = new Set(
        item.locations
          .filter(
            (location) =>
              location.origin === "project-file" && location.fingerprint,
          )
          .map((location) => location.fingerprint),
      );
      const projectConflict = projectHashes.size > 1;
      const needsAttention =
        definitionIssue || status === "needs-attention" || projectConflict;
      const origins = unique(
        item.locations
          .filter(isProjectSkillLocation)
          .map((location) => location.origin),
      );
      return {
        id: item.id,
        name: item.name,
        displayName: item.displayName,
        description: item.description,
        status,
        needsAttention,
        origins,
        references: unique([
          ...references,
          ...item.locations
            .filter(isProjectSkillLocation)
            .map((location) => location.path ?? location.id),
        ]),
        portable,
        inventoryItem: {
          ...item,
          conflictState: projectConflict
            ? "different-content"
            : item.conflictState,
          status: needsAttention ? "needs-attention" : status,
        },
      } satisfies ProjectSkillAsset;
    })
    .sort((left, right) => left.displayName.localeCompare(right.displayName));

  return {
    agents,
    skills,
    libraryAgentCount: new Set(
      agentLibrary
        .filter((entry) => entry.profile.state === "active")
        .map((entry) => entry.profile.id),
    ).size,
    librarySkillCount: skillInventory?.items.length ?? 0,
    agentNeedsAttentionCount: agents.filter((agent) => agent.needsAttention)
      .length,
    skillNeedsAttentionCount: skills.filter((skill) => skill.needsAttention)
      .length,
    coverageComplete: Boolean(
      inventory &&
      skillInventory &&
      !inventory.truncated &&
      !skillInventory.truncated &&
      !skillInventory.issues.some(
        (issue) =>
          issue.severity === "error" ||
          issue.source === "codex" ||
          issue.source === "skills/list",
      ),
    ),
  };
}

/** The applied snapshot belongs to the project; library edits are not automatic updates. */
export function appliedProjectTeam(
  project: Project,
  groups: AgentGroup[],
): AgentGroup | null {
  if (!project.primaryAgentGroupId) return null;
  if (project.appliedAgentGroupSnapshot) {
    try {
      const snapshot = JSON.parse(
        project.appliedAgentGroupSnapshot,
      ) as AgentGroup;
      if (
        snapshot.id === project.primaryAgentGroupId &&
        Array.isArray(snapshot.agents) &&
        Array.isArray(snapshot.skills)
      )
        return snapshot;
    } catch {
      /* Older projects may not have a usable snapshot. */
    }
  }
  return (
    groups.find((group) => group.id === project.primaryAgentGroupId) ?? null
  );
}

export interface ConnectionRemovalPreview {
  projectId: string;
  kind: "team" | "agent" | "skill";
  id: string;
  name: string;
  connections: string[];
  files: string[];
  preserved: string[];
  filesToAdd: string[];
  optionalAgentFiles: string[];
  includeExistingAgentFiles: boolean;
  migrateLegacySkills: boolean;
  blockers: string[];
  fingerprint: string;
}
