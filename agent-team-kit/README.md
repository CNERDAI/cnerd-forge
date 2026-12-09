# CNerd Forge Agent Team Creation Kit

Use Claude, ChatGPT, Codex, or another assistant to create a portable team, then import it into CNerd Forge. No provider integration is required.

1. Copy [the request template](REQUEST-TEMPLATE.md), replacing `{{REQUIREMENTS}}` with your team's purpose, members, constraints, and desired skills.
2. Give your assistant [the authoring instructions](AI-INSTRUCTIONS.md), [JSON Schema](team-pack.schema.json), and [complete example](examples/proposal-team.cnerd-team.json). If it cannot browse GitHub, download/attach these files or paste the instructions from the app.
3. Ask for one verified `.cnerd-team.json` file.
4. In CNerd Forge, choose **Agent Teams → Create Agent Team → Create with any AI → Choose Team Pack JSON**. Review the members, skills, warnings, and conflicts, then install. Choose **Use Team** separately when ready to apply it to a project.

## Package and validate

Download this folder (or clone the repository). Node.js 18+ is required; no dependency installation is needed. Run from this folder:

```sh
node team-pack.mjs build examples/proposal-team.draft.json my-proposal-team.cnerd-team.json
node team-pack.mjs validate my-proposal-team.cnerd-team.json
node --test team-pack.test.mjs
```

`build` accepts draft pack JSON whose embedded files may omit `bytes` and `sha256`. It calculates those fields from the exact decoded contents, validates, and writes a new output file; it never overwrites an existing file. `validate` is read-only. Errors identify the failed field or rule and return a nonzero exit status. Draft JSON is an authoring input, not an alternative import format.

The schema covers structure; the tool also checks references, the included lead, skill frontmatter, file metadata, paths, and size limits. The kit requires canonical paths and resolved shared skill references to avoid ambiguous or unusable packs. App inspection is still required for destination-specific built-in IDs, library conflicts, and risk warnings. Validation never executes embedded content.

The proposal example includes a lead, requirements analyst, writer, reviewer, and two shared skills. It uses only embedded definitions. Version 1 shares skills at team level; it does not define autonomous task routing or per-member skill mappings.

Keep the format version at 1. Give each reusable team a stable packId and increment its packVersion when editing its content. Import never grants permission to execute tasks or submit proposals.

## Client onboarding and production kit

The [CNERD Client Quality Kit](client-quality/README.md) provides an importable team with eight agents, eight skills, five production playbooks, client intake templates and bounded fresh-review instructions. Its [tutorial study](client-quality/STUDY.md) separates verified source capabilities from marketing claims. The kit is available for supervised trials; importing it does not enable native Team Runs or authorize client delivery.
