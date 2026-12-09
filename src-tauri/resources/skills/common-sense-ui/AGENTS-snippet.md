# AGENTS.md snippet — make Common Sense UI a default frontend gate

Add this section to a repository's `AGENTS.md` when you want the skill applied consistently:

## UI quality requirement

For any task that creates or changes user-visible UI, invoke `$common-sense-ui`.

Use it in two phases:

1. Before implementation: inspect and preserve the project's existing design system, components, tokens, typography, spacing, colors, and platform conventions.
2. Before completion: run the skill's visual QA and completion gate.

Do not consider user-visible UI complete merely because it compiles or functions. When rendering/preview tooling is available, inspect the rendered result and correct obvious hierarchy, typography, spacing, alignment, color, responsive, state, and consistency problems before finishing.
