import { describe, expect, it } from "vitest";
import type {
  AgentGroup,
  AgentProfile,
  BundledSkill,
  Project,
  ProjectSetupFile,
  ProjectSetupInventory,
  SkillInventory,
  SkillInventoryItem,
} from "./types";
import {
  buildProjectAssetSnapshot,
  appliedProjectTeam,
} from "./project-assets";

const project: Project = {
  id: "project-1",
  name: "Fixture",
  workspacePath: "/tmp/fixture",
  workspaceKind: "git",
  branch: "main",
  isDirty: false,
  createdAt: "2026-09-14T00:00:00Z",
  updatedAt: "2026-09-14T00:00:00Z",
  defaultProviderId: "codex",
  primaryAgentGroupId: "team-1",
  skillScopeMode: "legacy",
};

const profiles = ["Architect", "Builder", "Reviewer", "Tester"].map(
  (name, index) =>
    ({
      id: `agent-${index}`,
      projectId: project.id,
      role: name.toLocaleLowerCase(),
      kind: "builtin",
      state: "active",
      baseRole: name.toLocaleLowerCase(),
      name,
      description: `${name} role`,
      baseInstructions: "Built in",
      additionalInstructions: "",
      instructions: "Built in",
      sandboxMode: "read-only",
      contextFileLimit: 10,
      contextTokenBudget: 4_000,
      runSeconds: 300,
      toolCallLimit: 20,
      isDefault: index === 1,
      revision: 1,
      createdAt: project.createdAt,
      updatedAt: project.updatedAt,
    }) satisfies AgentProfile,
);

const bundledSkills: BundledSkill[] = [
  {
    name: "common-sense-ui",
    displayName: "Common Sense UI",
    description: "Practical interface judgment",
    version: "1.0.0",
    core: true,
    fingerprint: "core",
    license: "internal",
    source: "/core/common-sense-ui",
    installedState: "missing",
    destinationPath: ".agents/skills/common-sense-ui/SKILL.md",
  },
  {
    name: "loopy",
    displayName: "Loopy",
    description: "Repeatable loops",
    version: "1.0.0",
    core: false,
    fingerprint: "loopy",
    license: "internal",
    source: "/core/loopy",
    installedState: "missing",
    destinationPath: ".agents/skills/loopy/SKILL.md",
  },
];

const inventory: ProjectSetupInventory = {
  projectId: project.id,
  scannedAt: project.updatedAt,
  guidance: [],
  agents: [],
  skills: [],
  warnings: [],
  truncated: false,
};

const skillInventory: SkillInventory = {
  projectId: project.id,
  scannedAt: project.updatedAt,
  truncated: false,
  issues: [],
  items: [
    {
      id: "common-sense-ui",
      name: "common-sense-ui",
      displayName: "Common Sense UI",
      description: "Practical interface judgment",
      status: "available",
      providers: ["codex"],
      version: "1.0.0",
      conflictState: "none",
      locations: [
        {
          id: "core:common-sense-ui",
          scope: "core",
          origin: "cnerd-core",
          provider: "shared",
          path: "/core/common-sense-ui",
          pluginId: null,
          pluginName: null,
          enabled: true,
          editable: false,
          fingerprint: "core",
          version: "1.0.0",
        },
      ],
      contentPreview: null,
      previewTruncated: false,
    },
  ],
};

const team: AgentGroup = {
  id: "team-1",
  slug: "software-development",
  name: "Software Development",
  description: "Build software",
  kind: "builtin",
  state: "active",
  revision: 1,
  agents: [],
  skills: [
    {
      skillId: "cnerd:skill:common-sense-ui",
      name: "common-sense-ui",
      description: "Practical interface judgment",
      sourceKind: "bundled",
      position: 0,
      available: true,
    },
  ],
  valid: true,
  projectCount: 1,
  softwareDelivery: true,
  createdAt: project.createdAt,
  updatedAt: project.updatedAt,
};

function catalogSkill({
  id,
  name = id,
  origin,
  scope,
  enabled,
  fingerprint = id,
  pluginId = null,
}: {
  id: string;
  name?: string;
  origin: string;
  scope: string;
  enabled: boolean;
  fingerprint?: string | null;
  pluginId?: string | null;
}): SkillInventoryItem {
  return {
    id,
    name,
    displayName: name
      .split("-")
      .map((part) => `${part[0]?.toUpperCase() ?? ""}${part.slice(1)}`)
      .join(" "),
    description: `${name} description`,
    status: enabled ? "available" : "disabled",
    providers: [origin === "cnerd-core" ? "shared" : "codex"],
    version: null,
    conflictState: "none",
    locations: [
      {
        id: `${origin}:${id}`,
        scope,
        origin,
        provider: origin === "cnerd-core" ? "shared" : "codex",
        path: `/skills/${id}`,
        pluginId,
        pluginName: pluginId,
        enabled,
        editable: false,
        fingerprint,
        version: null,
      },
    ],
    contentPreview: null,
    previewTruncated: false,
  };
}

function portableDefinition(
  kind: "agent" | "skill",
  name: string,
  valid: boolean,
): ProjectSetupFile {
  return {
    id: `${kind}:.agents/${name}`,
    kind,
    name,
    description: valid ? `${name} description` : `${name} is invalid`,
    path:
      kind === "skill"
        ? `.agents/skills/${name}/SKILL.md`
        : `.codex/agents/${name}.toml`,
    contentPreview: "",
    previewTruncated: false,
    valid,
    metadata: ["Provider: Codex"],
    scope: "project",
    editable: true,
    linkedSource: null,
  };
}

describe("buildProjectAssetSnapshot", () => {
  it("keeps new add-ons opt-in for legacy projects while retaining legacy defaults", () => {
    const addon: BundledSkill = {
      ...bundledSkills[1],
      name: "reverse-engineer-anything",
      displayName: "REA",
      optInOnly: true,
    };
    const snapshot = (installedState: string) =>
      buildProjectAssetSnapshot({
        project,
        profiles: [],
        agentLibrary: [],
        bundledSkills: [...bundledSkills, { ...addon, installedState }],
        skillInventory: { ...skillInventory, items: [] },
        inventory,
        appliedGroup: null,
      });
    expect(snapshot("missing").skills.map((skill) => skill.name)).toContain(
      "loopy",
    );
    expect(snapshot("missing").skills.map((skill) => skill.name)).not.toContain(
      addon.name,
    );
    expect(snapshot("exact").skills.map((skill) => skill.name)).toContain(
      addon.name,
    );
  });

  it("counts connected runtime assets instead of only portable files", () => {
    const snapshot = buildProjectAssetSnapshot({
      project,
      profiles,
      agentLibrary: [],
      bundledSkills,
      skillInventory,
      inventory,
      appliedGroup: team,
    });

    expect(snapshot.agents).toHaveLength(4);
    expect(snapshot.skills.map((skill) => skill.displayName)).toEqual([
      "Common Sense UI",
      "Loopy",
    ]);
    expect(snapshot.skills[0].origins).toEqual(["cnerd-core", "applied-team"]);
    expect(snapshot.coverageComplete).toBe(true);
  });

  it("keeps healthy project skills available when other saved contents differ", () => {
    const conflicting = structuredClone(skillInventory);
    conflicting.items[0].conflictState = "different-content";
    const snapshot = buildProjectAssetSnapshot({
      project: { ...project, skillScopeMode: "group" },
      profiles,
      agentLibrary: [],
      bundledSkills,
      skillInventory: conflicting,
      inventory,
      appliedGroup: team,
    });

    expect(snapshot.skills).toHaveLength(1);
    expect(snapshot.skills[0].status).toBe("available");
    expect(snapshot.skills[0].needsAttention).toBe(false);
    expect(snapshot.skillNeedsAttentionCount).toBe(0);
    expect(snapshot.skills[0].inventoryItem.status).toBe("available");
  });

  it.each(["different-content", "unknown-equivalence"] as const)(
    "preserves an active runtime conflict warning (%s)",
    (conflictState) => {
      const conflicting = structuredClone(skillInventory);
      conflicting.items[0].conflictState = conflictState;
      conflicting.items[0].status = "needs-attention";
      const snapshot = buildProjectAssetSnapshot({
        project: { ...project, skillScopeMode: "group" },
        profiles,
        agentLibrary: [],
        bundledSkills,
        skillInventory: conflicting,
        inventory,
        appliedGroup: team,
      });
      expect(snapshot.skills[0].status).toBe("needs-attention");
      expect(snapshot.skills[0].needsAttention).toBe(true);
      expect(snapshot.skillNeedsAttentionCount).toBe(1);
      expect(snapshot.skills[0].inventoryItem.status).toBe("needs-attention");
    },
  );

  it("associates a retired integrity team name with the canonical core skill", () => {
    const core = {
      ...bundledSkills[0],
      name: "operational-integrity",
      displayName: "Operational Integrity",
    };
    const legacyTeam = {
      ...team,
      skills: [
        {
          ...team.skills[0],
          skillId: "cnerd:skill:operation-integrity",
          name: "Operation Integrity",
        },
      ],
    };
    const snapshot = buildProjectAssetSnapshot({
      project,
      profiles,
      agentLibrary: [],
      bundledSkills: [core],
      skillInventory: { ...skillInventory, items: [] },
      inventory,
      appliedGroup: legacyTeam,
    });
    expect(snapshot.skills).toHaveLength(1);
    expect(snapshot.skills[0].origins).toContain("applied-team");
    expect(snapshot.skills[0].origins).toContain("cnerd-core");
  });

  it("counts every current Core skill without requiring a portable copy", () => {
    const coreNames = [
      "common-sense-ui",
      "context-efficiency",
      "evidence-integrity",
      "minimal-change",
      "operational-integrity",
    ];
    const currentCore = coreNames.map((name) => ({
      ...bundledSkills[0],
      name,
      displayName: name,
      source: `/core/${name}`,
      fingerprint: `fingerprint:${name}`,
    }));
    const snapshot = buildProjectAssetSnapshot({
      project: { ...project, skillScopeMode: "group" },
      profiles,
      agentLibrary: [],
      bundledSkills: currentCore,
      skillInventory: { ...skillInventory, items: [] },
      inventory,
      appliedGroup: null,
    });

    expect(snapshot.skills).toHaveLength(5);
    expect(snapshot.skills.every((skill) => skill.status === "available")).toBe(
      true,
    );
    expect(snapshot.skills.every((skill) => !skill.portable)).toBe(true);
  });

  it("keeps library-only skills out of the Project scope", () => {
    const libraryOnly = catalogSkill({
      id: "library-only",
      origin: "cnerd-library",
      scope: "library",
      enabled: false,
    });
    const snapshot = buildProjectAssetSnapshot({
      project: { ...project, skillScopeMode: "group" },
      profiles: [],
      agentLibrary: [],
      bundledSkills: [],
      skillInventory: { ...skillInventory, items: [libraryOnly] },
      inventory,
      appliedGroup: null,
    });

    expect(snapshot.skills).toEqual([]);
    expect(snapshot.librarySkillCount).toBe(1);
  });

  it("keeps disabled provider associations visible but unavailable", () => {
    const disabled = catalogSkill({
      id: "plugin:one:release-review",
      name: "release-review",
      origin: "plugin",
      scope: "plugin",
      enabled: false,
      pluginId: "one",
    });
    const snapshot = buildProjectAssetSnapshot({
      project: { ...project, skillScopeMode: "group" },
      profiles: [],
      agentLibrary: [],
      bundledSkills: [],
      skillInventory: { ...skillInventory, items: [disabled] },
      inventory,
      appliedGroup: null,
    });

    expect(snapshot.skills).toHaveLength(1);
    expect(snapshot.skills[0]).toMatchObject({
      id: disabled.id,
      status: "disabled",
      needsAttention: false,
      origins: ["plugin"],
    });
  });

  it("shows unresolved team references and invalid project files as needing attention", () => {
    const brokenTeam: AgentGroup = {
      ...team,
      skills: [
        {
          ...team.skills[0],
          skillId: "missing:legal-review",
          name: "legal-review",
          available: false,
        },
      ],
    };
    const invalidInventory: ProjectSetupInventory = {
      ...inventory,
      agents: [portableDefinition("agent", "broken-agent", false)],
      skills: [portableDefinition("skill", "broken-skill", false)],
    };
    const snapshot = buildProjectAssetSnapshot({
      project: { ...project, skillScopeMode: "group" },
      profiles: [],
      agentLibrary: [],
      bundledSkills: [],
      skillInventory: { ...skillInventory, items: [] },
      inventory: invalidInventory,
      appliedGroup: brokenTeam,
    });

    expect(snapshot.agents[0]).toMatchObject({
      status: "needs-attention",
      references: [".codex/agents/broken-agent.toml"],
    });
    expect(snapshot.skills).toHaveLength(2);
    expect(snapshot.skills.every((skill) => skill.needsAttention)).toBe(true);
    expect(
      snapshot.skills.find((skill) => skill.name === "legal-review")
        ?.references,
    ).toContain("Team reference: missing:legal-review");
    expect(
      snapshot.skills.find((skill) => skill.name === "broken-skill")
        ?.references,
    ).toContain(".agents/skills/broken-skill/SKILL.md");
  });

  it("preserves independently namespaced same-name plugin skills", () => {
    const first = catalogSkill({
      id: "plugin:first:review",
      name: "review",
      origin: "plugin",
      scope: "plugin",
      enabled: true,
      pluginId: "first",
    });
    const second = catalogSkill({
      id: "plugin:second:review",
      name: "review",
      origin: "plugin",
      scope: "plugin",
      enabled: true,
      pluginId: "second",
    });
    const snapshot = buildProjectAssetSnapshot({
      project: { ...project, skillScopeMode: "group" },
      profiles: [],
      agentLibrary: [],
      bundledSkills: [],
      skillInventory: { ...skillInventory, items: [first, second] },
      inventory,
      appliedGroup: null,
    });

    expect(snapshot.skills.map((skill) => skill.id).sort()).toEqual([
      first.id,
      second.id,
    ]);
  });

  it("merges Core, team, and scanned aliases without losing their sources", () => {
    const aliased = structuredClone(skillInventory.items[0]);
    aliased.locations.push({
      ...aliased.locations[0],
      id: "library:common-sense-ui",
      scope: "library",
      origin: "cnerd-library",
      path: "/library/common-sense-ui",
      enabled: false,
    });
    aliased.conflictState = "identical-copies";
    const snapshot = buildProjectAssetSnapshot({
      project: { ...project, skillScopeMode: "group" },
      profiles,
      agentLibrary: [],
      bundledSkills: [bundledSkills[0]],
      skillInventory: { ...skillInventory, items: [aliased] },
      inventory,
      appliedGroup: team,
    });

    expect(snapshot.skills).toHaveLength(1);
    expect(snapshot.skills[0].origins).toEqual(["cnerd-core", "applied-team"]);
    expect(snapshot.skills[0].inventoryItem.locations).toHaveLength(3);
  });
});

describe("applied project team", () => {
  it("keeps project member removals independent of the library template", () => {
    const library = {
      id: "team-1",
      name: "Library team",
      agents: [{ sourceId: "removed-member" }],
      skills: [{ skillId: "removed-skill" }],
    } as AgentGroup;
    const snapshot = {
      ...library,
      name: "Applied team",
      agents: [],
      skills: [],
    };
    expect(
      appliedProjectTeam(
        { ...project, appliedAgentGroupSnapshot: JSON.stringify(snapshot) },
        [library],
      ),
    ).toEqual(snapshot);
    expect(library.agents).toHaveLength(1);
  });
  it("falls back for old snapshots but never resurrects a removed team", () => {
    const library = {
      id: "team-1",
      agents: [],
      skills: [],
    } as unknown as AgentGroup;
    expect(
      appliedProjectTeam({ ...project, appliedAgentGroupSnapshot: "{}" }, [
        library,
      ]),
    ).toBe(library);
    expect(
      appliedProjectTeam(
        {
          ...project,
          primaryAgentGroupId: null,
          appliedAgentGroupSnapshot: JSON.stringify(library),
        },
        [library],
      ),
    ).toBeNull();
  });
});

describe("verified portable skill connections", () => {
  const projectFile = (
    path: string,
    hash: string,
    valid = true,
    scope = "project",
  ): ProjectSetupFile => ({
    id: `skill:${path}`,
    kind: "skill",
    name: "owner-review",
    description: "Project review",
    path,
    contentPreview: "---\ndescription: Project review\n---\nRead the project.",
    previewTruncated: false,
    valid,
    metadata: [`Bundle fingerprint: ${hash}`],
    scope,
    editable: scope === "project",
    linkedSource: scope === "linked" ? "/external/owner-review" : null,
  });
  const snapshot = (skills: ProjectSetupFile[]) =>
    buildProjectAssetSnapshot({
      project,
      profiles: [],
      agentLibrary: [],
      bundledSkills: [],
      skillInventory: { ...skillInventory, items: [] },
      inventory: { ...inventory, skills },
      appliedGroup: null,
    });
  it("counts matching Codex and Claude bundles as one verified project skill", () => {
    const state = snapshot([
      projectFile(".agents/skills/owner-review/SKILL.md", "same"),
      projectFile(".claude/skills/owner-review/SKILL.md", "same"),
    ]);
    expect(state.skills).toHaveLength(1);
    expect(state.skills[0].portable).toBe(true);
    expect(state.skills[0].needsAttention).toBe(false);
  });
  it("keeps conflicting local variants out of the connected count", () => {
    const state = snapshot([
      projectFile(".agents/skills/owner-review/SKILL.md", "first"),
      projectFile(".claude/skills/owner-review/SKILL.md", "second"),
    ]);
    expect(state.skills).toHaveLength(1);
    expect(state.skills[0].needsAttention).toBe(true);
    expect(
      state.skills.filter((skill) => skill.portable && !skill.needsAttention),
    ).toHaveLength(0);
  });
  it("does not claim links or incomplete bundles as project-owned connections", () => {
    expect(
      snapshot([
        projectFile(
          ".agents/skills/owner-review/SKILL.md",
          "same",
          true,
          "linked",
        ),
      ]).skills[0].portable,
    ).toBe(false);
    expect(
      snapshot([
        projectFile(".agents/skills/owner-review/SKILL.md", "same", false),
      ]).skills[0].portable,
    ).toBe(false);
  });
});
