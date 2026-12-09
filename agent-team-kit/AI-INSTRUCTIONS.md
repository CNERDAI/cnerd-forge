# Create a CNerd Forge Agent Team with any AI

Create a reusable, supervised team for the user's requested outcome. Return one downloadable `NAME.cnerd-team.json` file using `format: "cnerd-agent-team-pack"` and `formatVersion: 1`.

Canonical guide: https://github.com/CNERDAI/cnerd-forge/tree/main/agent-team-kit
Read `team-pack.schema.json` and `examples/proposal-team.cnerd-team.json` in that folder. Match the schema exactly; unknown fields are rejected. Do not add `$schema` to the import document. Do not return a ZIP, schema, or package manifest as the import file.

## Design the team

Translate the request into a purpose, one lead, bounded specialist responsibilities, and reusable shared skills. Include useful instructions, evidence requirements, handoff expectations, and human approval boundaries. Do not invent user facts, credentials, pricing, or commitments. These packs describe supervised teams, not autonomous workflow graphs.

Use embedded agents and embedded skills by default. Built-in role and bundled skill references require real IDs known to exist in the destination app; never invent them. Skills are shared by the team in version 1; do not invent per-member skill-assignment fields.

## Required shape

Top level: `format`, `formatVersion`, `packId` (stable identifier), `packVersion` (numeric major.minor.patch), `category`, `team`, `agents`, `skills`.

`team`: `name`, `purpose`, `leadMemberKey`, ordered `members`, `sharedSkillKeys`, `bundledSkillIds` (normally empty).

Each member: unique `key`, `sourceKind: "embedded-agent"`, `sourceId: ""`, `agentKey` matching an agent, `name`, `isLead`, `included`. Exactly one included member is the lead and its key matches `leadMemberKey`.

Each agent: unique `key`, `name`, `description`, `instructions`, `sandboxMode` (`read-only` or `workspace-write`), positive integer `contextFileLimit`, `contextTokenBudget`, `runSeconds`, `toolCallLimit`. Start with read-only, 12 files, 12000 tokens, 300 seconds, and 20 calls unless the task requires different bounds. Creating a pack does not grant permission to act.

Each skill: unique `key`, `name`, `description`, `files`. Every embedded skill needs `SKILL.md`. Each file has `path`, `encoding` (`utf8` or `base64`), `contents`, `bytes`, `sha256`. Use canonical relative paths; no absolute paths, traversal, backslashes, empty segments, or duplicate paths. `sharedSkillKeys` must reference actual skills.

`SKILL.md` must be UTF-8 and begin with `---`, then plain `name:` and `description:` lines, a closing `---`, and substantive instructions. The name must equal the skill's display name lowercased with non-ASCII-alphanumeric runs replaced by hyphens and edge hyphens removed (fallback `team-skill`). Use a plain, unquoted, single-line description. See the example.

Import limits: 32 members, 64 shared skill references, 500 embedded files, 16 MiB total decoded content AND 16 MiB serialized JSON. The built-in Ask Codex generator has additional limits: 10 agents, 8 skills, 10000 characters per agent instruction set, 12000 characters per generated SKILL.md, 256 KiB structured output. Prefer similarly compact external teams.

## Produce a verified file

Use code to calculate byte counts and SHA-256 over the exact decoded file bytes. UTF-8 byte count is not character count. Base64 metadata describes decoded bytes. Use `sha256:` followed by 64 lowercase hex digits. Do not guess hashes or leave placeholders.

With Node.js 18 or newer and this folder downloaded:

1. Write a draft matching the schema, except embedded files may omit `bytes` and `sha256`.
2. Run `node team-pack.mjs build draft.json NAME.cnerd-team.json`.
3. Run `node team-pack.mjs validate NAME.cnerd-team.json`.
4. Return that file, a brief list of members/skills, and any assumptions.

The build command creates a new file and refuses to overwrite an existing output. Draft files are not importable. If you cannot execute code, provide the draft and the exact build command; explicitly say packaging and validation remain pending. Do not claim an untested file is verified.

The app remains the final authority: import inspects the pack, surfaces conflicts and risks, and lets the user review before installation. Installation creates reusable library definitions. Use Team is a separate action to apply the team to a project. No pack should execute scripts or send messages during creation/import.
