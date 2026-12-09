---
name: operational-integrity
description: >
  Preserve correctness, recoverability, and evidence when work changes durable
  state or crosses a fragile operational boundary. Use for migrations,
  deployments, releases, destructive cleanup, bulk moves, configuration
  changes, synchronization, or multi-step mutations that can partially fail.
  Do not add this workflow to ordinary read-only investigation or small,
  naturally reversible edits unless explicitly requested.
metadata:
  version: "1.1.1"
  updated_at: "2026-09-17T09:00:00-04:00"
---

# Operational Integrity

## Build and deployment handoff

When this skill is invoked, also load `$build-deploy-install` from the available
skill catalog. For portable project copies, use
[Build, Deploy, and Install](../build-deploy-install/SKILL.md). Apply delivery
after authorized software implementation; review-only work, planning, and skill
editing do not start a deployment. Preserve the user's scope and authorization.
Load the handoff once without recursive invocation.

Version: 1.1.0 · Updated: 2026-09-17 09:00:00 EDT (UTC-0400)

## Outcome

Complete consequential operations without silently losing state, widening the
authorized scope, or claiming success without evidence.

Use the lightest controls proportional to the actual risk. A bounded local
change may need only a precondition and a verification check. A multi-system or
destructive operation needs an explicit target, recovery path, staged mutation,
and postcondition evidence.

## Detailed workflow verification

For multi-stage workflows, schedulers, queues, imports, retries, or missing
results, read the relevant sections of
[workflow verification](references/workflow-verification.md). This preserves the
former long-form Operational Integrity guidance without loading it for every task.
The entrypoint's current scope and build/deploy handoff remain authoritative.

`operation-integrity` and “Operation Integrity” are retired names for this skill.
Use `operational-integrity` in new references. Do not run both as separate skills.

## Integrity model

Before changing state, identify the few invariants that must remain true:

- the exact target and authorized scope;
- the source of truth and expected starting state;
- data, files, links, metadata, or versions that must be preserved;
- operations that require approval;
- the observable condition that proves completion;
- the recovery path if any stage fails.

Prefer deterministic inspection for these facts. Do not infer state that a
filesystem, database, API, version check, checksum, or status command can
report directly.

## Mutation discipline

For an operation that can partially fail:

1. Resolve and validate exact targets before the first write.
2. Reject ambiguous, stale, out-of-scope, or unsafe inputs.
3. Capture a recoverable backup or rollback point when practical.
4. Stage or prepare the replacement before removing the current state.
5. Perform the smallest authorized mutation.
6. Verify the resulting state against the declared invariants.
7. If verification fails, stop and restore or provide the exact recovery
   artifact and blocker. Do not continue compounding the failure.

Use fingerprints, counts, version checks, manifests, transaction boundaries,
or read-after-write verification when they materially prove integrity. Avoid
ceremonial checks that do not test the changed behavior.

## Efficient verification

Simplification must retain trust-boundary validation, permission checks,
data-loss protection, recovery, and evidence of completion. Fewer tokens or
lines do not justify weakening an invariant.

Reuse evidence only while its target, revision, inputs, and relevant conditions
remain valid. Keep a compact result and source location instead of repeating
large logs. Refresh affected evidence after changes and recheck live preconditions
immediately before consequential actions. An earlier successful check cannot
prove the postcondition of a later mutation.

Use the smallest checks that cover the actual failure modes, plus required
project checks. Repeat or broaden them when a change, failure, or unresolved
risk warrants it; do not repeat successful checks merely to fill a workflow.

## Approval and scope boundary

This skill does not grant authority. Preserve the user's requested scope and
the runtime's approval policy.

Require the applicable approval immediately before destructive actions,
external writes, credential-sensitive work, irreversible publication, or any
other operation the environment marks as gated. Reconfirmation is warranted if
the resolved target or impact differs materially from what the user approved.

Do not hide consequential work inside a broad command, retry loop, background
task, or cleanup step.

## Failure handling

Classify failures by what is now true:

- **No mutation:** report the failed precondition and leave state untouched.
- **Rolled back:** verify restoration and report the original failure.
- **Recoverable:** preserve the backup or staged artifact and give its exact
  location plus the remaining action.
- **Partially applied:** stop further mutation, enumerate verified and unknown
  state, and request direction when recovery changes scope or requires new
  authority.

Bound retries. Retry only transient operations with an unchanged target and a
clear success check; otherwise a retry can amplify damage or conceal drift.

## Completion evidence

Report the outcome first, followed by compact evidence appropriate to the
operation:

- what changed and what remained untouched;
- the exact target, release version, or destination when relevant;
- checks that passed;
- backup or rollback location for material mutations;
- approvals honored and consequential actions intentionally not taken;
- any remaining uncertainty or manual follow-up.

Never report completion merely because a command exited successfully. Confirm
the user-visible or durable postcondition.
