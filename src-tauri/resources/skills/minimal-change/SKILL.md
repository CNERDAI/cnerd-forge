---
name: minimal-change
description: >
  Implement a focused fix or feature, or review a change for unnecessary
  complexity. Reuse existing capabilities and choose the smallest maintainable
  change that satisfies the approved behavior. Use for scoped coding and
  simplification work, not automatic repository-wide cleanup.
metadata:
  version: "1.0.0"
  updated_at: "2026-09-13T19:22:34-04:00"
---

# Minimal Change

Version: 1.0.0 · Updated: 2026-09-13 19:22:34 EDT (UTC-0400)

Optimize for a correctly completed task and maintainable code. Line count is
not an acceptance criterion, and this skill does not reduce the requested scope.

## Establish the relevant flow

Use the approved outcome and acceptance criteria. Inspect the affected symbols,
callers, data flow, and relevant tests before editing. Start with targeted search;
expand when evidence shows shared behavior or hidden dependencies. Disclose
coverage gaps instead of claiming every path was checked.

For a bug, find the cause and the boundary that owns the behavior. A shared fix
is appropriate only if it preserves caller contracts; similar symptoms can have
different causes. Avoid patching only the reported symptom or broadening the fix
into unrelated cleanup.

## Choose a proportionate implementation

Check whether the required capability already exists. Reuse or extend sound
project code, standard-library facilities, native platform features, or installed
dependencies when they satisfy the actual requirements. Compare relevant options
briefly and stop when one is clearly adequate. Add a dependency or custom
implementation only for a demonstrated gap.

Keep explicit architectural boundaries, including provider interfaces even with
one implementation. Preserve trust-boundary validation, permissions, error
handling, recoverability, accessibility, and requested behavior. Prefer readable
code over compressed expressions; neither fewer files nor one-liners justify
weaker correctness or a harder-to-maintain design.

Avoid speculative features and abstractions. Document a deliberate limitation
only when it matters, with its concrete ceiling and the condition for revisiting
it. Do not manufacture a debt ledger or defer an acceptance requirement to make
the diff smaller.

## Verify and report

Use relevant existing checks and mandatory project validation. Add a focused
regression check when it materially protects changed behavior. For a shared fix,
cover affected caller differences. Recheck after meaningful changes; do not repeat
passing checks without a reason. Stop when the requested outcome is verified.

For review-only requests, return evidence-backed findings without modifying files:
location, unnecessary complexity, suitable replacement, preserved behavior, and
verification needed. Report no actionable simplification when that is the result.
A complexity review does not establish overall correctness or security; surface
material issues encountered and state the review's limits.

For implementation, report the outcome, why the approach fits, validation, and
material limitations. Do not claim token or monetary savings without a comparable
measured baseline. This skill authorizes neither external actions nor additional
agents and does not override a requested alignment gate.
