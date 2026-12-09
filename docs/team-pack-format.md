# Portable Agent Team Pack format

`*.cnerd-team.json` files are transport/proposal documents for reusable Agent Teams. Version 1 uses `format: "cnerd-agent-team-pack"` and `formatVersion: 1`, a stable `packId`, semantic `packVersion`, category, purpose, ordered members, exactly one included lead, embedded custom agents, and shared skill bundles or stable bundled-skill references.

Skill files use safe relative paths only. Each file carries `encoding` (`utf8` or `base64`), `contents`, byte count, and SHA-256 fingerprint. Import performs inspection without execution or writes and rejects traversal/absolute/duplicate paths, unsupported versions, malformed definitions, missing `SKILL.md`, invalid lead references, bad hashes, and excessive content. Risk checks surface executable, credential, network, install-hook, and destructive-command warnings for acknowledgement.

Limits are 32 members, 64 shared skills, 500 files, and 16 MiB per pack. Ask Codex proposals are additionally limited to 10 agents, 8 generated skills, 10,000 characters per agent instruction set, 12,000 characters per generated `SKILL.md`, and 256 KiB structured output. Conflicts never overwrite existing definitions: exact fingerprints reuse by default, while different content receives a safe copy suggestion. The review also offers explicit copy, reuse-by-name, or exclusion choices. Installation stages files, verifies fingerprints, writes reusable library masters, creates normalized `AgentGroup` rows, and rolls back on failure. Installing does not apply the team to a project; **Use Team** remains a separate approval boundary.

Starter packs are registered in `src-tauri/resources/team-packs/catalog.json` and remain uninstalled templates. Adding a starter should require only a catalog entry and pack JSON. Agent Teams are reusable supervised bundles; they are distinct from the future Team Engine workflow graph and do not add autonomous routing, artifacts, findings, gates, or Patent workflow execution.

## Create with any AI

The [Agent Team Creation Kit](../agent-team-kit/README.md) provides provider-neutral instructions, the version-1 schema, a proposal-team example, and deterministic packaging/validation tools. The app bundles its authoring instructions for offline copying.
