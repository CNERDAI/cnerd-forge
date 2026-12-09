---
name: common-sense-ui
description: >
  Build, modify, review, or polish user-visible interfaces with practical UI
  judgment, existing components, accessibility, and rendered visual QA. Use for
  screens, forms, navigation, layout, styling, and responsive behavior. Does not
  apply to backend-only work.
metadata:
  version: "1.0.2"
  updated_at: "2026-09-17T09:00:00-04:00"
---

# Common Sense UI

## Build and deployment handoff

When this skill is invoked, also load `$build-deploy-install` from the available
skill catalog. For portable project copies, use
[Build, Deploy, and Install](../build-deploy-install/SKILL.md). Apply delivery
after authorized software implementation; review-only work, planning, and skill
editing do not start a deployment. Preserve the user's scope and authorization.
Load the handoff once without recursive invocation.

Version: 1.0.2 · Updated: 2026-09-17 09:00:00 EDT (UTC-0400)

Treat presentation and interaction quality as part of correctness. Preserve the
product's existing design language and the user's requested behavior.

## Inspect and reuse

Inspect the affected screen, nearby components, tokens, and platform conventions.
Search locally before inventing controls or styles; expand inspection when shared
behavior or inconsistent patterns require it.

Prefer a suitable existing component or native control when it meets the actual
interaction, accessibility, formatting, and platform requirements. Check those
requirements before replacing a custom control. Reuse a sound installed library
when native behavior falls short. Do not add speculative abstractions or redesign
the system for an isolated fix.

## Load details when needed

- For typography, color, spacing, component states, microcopy, AI interfaces, or
  platform-specific decisions, read the relevant section of
  [design details](references/design-details.md).
- When no coherent design system exists, use the
  [practical baseline](references/practical-ui-baseline.md).
- For a detailed critique or scoring, use the
  [UI quality rubric](references/ui-quality-rubric.md).

Do not load every reference for a routine change. Keep the essential checks below
even when no reference is needed.

## Visual QA and completion

Open the affected interface when rendering tools are available. Use an existing
preview when adequate; build only when needed or required by the project. Inspect
the rendered result and exercise relevant interactions at supported sizes.
Compare with the user's reference and existing product language.

Verify the changed behavior and affected shared states:

- clear purpose, primary action, hierarchy, and concise labels;
- consistent typography, semantic colors, spacing, alignment, icons, and controls;
- usable labels, keyboard navigation, visible focus, contrast, and touch targets;
- appropriate loading, empty, error, success, disabled, and destructive states;
- preserved user input and edits across errors or regeneration;
- responsive layout without clipping, overlap, overflow, or awkward wrapping.

Remove decoration that obscures the task. Keep design constants centralized and
avoid isolated styling hacks. Preserve consistency across affected sibling screens.

Fix blockers and major issues, then reinspect the changed states. Stop when the
requested behavior and relevant quality checks pass; avoid unrelated polishing.
If rendering is unavailable or verification is blocked, state the gap rather than
claiming visual completion. Source inspection or a successful build alone does
not establish a usable interface.

Report what changed, which components or tokens were reused, visual and
interaction checks performed, and remaining limitations. Do not claim production
readiness or pixel accuracy beyond the evidence.
