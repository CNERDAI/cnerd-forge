# Common Sense UI — Codex Skill

A reusable Codex skill that treats presentation quality as part of software correctness.

## Recommended installation

For a personal skill available across repositories:

```bash
mkdir -p ~/.agents/skills/common-sense-ui
```

Copy this skill folder into:

```text
~/.agents/skills/common-sense-ui/
```

For a repository-scoped skill, copy it into:

```text
<repo>/.agents/skills/common-sense-ui/
```

Then invoke it explicitly with:

```text
$common-sense-ui
```

or let Codex invoke it implicitly on matching UI work.

For stronger enforcement inside a project, add the contents of `AGENTS-snippet.md` to the project's `AGENTS.md`.

## Suggested test prompts

- Build this settings screen and apply $common-sense-ui before calling it done.
- Review this frontend for typography, spacing, hierarchy, color, component consistency, and responsive problems.
- Polish this screen so it looks production-ready without changing the product's existing design language.
- Use $common-sense-ui to find and fix generated-UI patterns that make this dashboard look inconsistent.
