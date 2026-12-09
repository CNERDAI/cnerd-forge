---
name: context-efficiency
description: >
  Diagnose excessive context use or prepare compact context for a substantial
  task or agent handoff. Select relevant evidence, avoid duplicate instructions,
  and distinguish estimated context size from measured usage. Use for token
  optimization and context preparation, not routine factual answers.
metadata:
  version: "1.0.0"
  updated_at: "2026-09-13T19:22:34-04:00"
---

# Context Efficiency

Version: 1.0.0 · Updated: 2026-09-13 19:22:34 EDT (UTC-0400)

Minimize unnecessary context while preserving the information needed for a
correct, verifiable result. Missing requirements, lost evidence, and repeated
work can cost more than a longer initial brief.

## Select evidence

Start from the current outcome, authorized scope, constraints, and known evidence.
Separate working context from durable project decisions, reference material, and
archived history. Search file names, symbols, manifests, or structured records
before reading broad content. Use deterministic indexing, counts, hashes, and
status checks where available; do not ask a model to recreate those facts.

Read relevant ranges with enough surrounding context to understand contracts and
failure paths. Expand when an unresolved dependency or ambiguity could change the
answer. Exclude unrelated generated output and archives from ordinary discovery;
include them when they are the evidence the task needs. Disclose truncation and
uninspected areas rather than presenting a partial search as complete.

Reuse evidence with a source location and revision, timestamp, or other meaningful
freshness condition. Refresh it when the target, inputs, or relevant state changes.
Never replace a live precondition check with a stale summary.

## Load instructions selectively

Use precise skill descriptions to select relevant capabilities, then load their
entrypoints and only the references needed for the assignment. Avoid duplicating
shared policy in every role or handoff. Do not remove mandatory instructions or
assume a file pointer gives an agent knowledge it has not received or retrieved.
After context loss or compaction, restore the constraints needed to continue.

Keep recommendations separate from runtime behavior: this skill does not change
model selection, context limits, caching, or billing. Respect user-selected models
and existing budgets; do not claim a switch or a hard ceiling without runtime
evidence. Do not add a routing call solely to decide how to save a few tokens.

## Prepare a handoff only when needed

Delegation requires an authorized workflow and a concrete independent contribution.
Prefer continuing locally when coordination would duplicate the investigation.
For an actual handoff, provide one compact packet:

- outcome, acceptance criteria, assigned question, and permitted actions;
- relevant files, symbols, evidence locations, and freshness conditions;
- confirmed decisions, essential constraints, unresolved facts, and stop limits;
- required result: findings with evidence, checks performed, and remaining gaps.

Include necessary excerpts when the recipient cannot access the sources.
Do not pass full history or all skills by default. A handoff does not expand
authority, initiate a team, or authorize writing persistent memory.

## Assess cost honestly

Use available provider usage records for measured tokens. Keep input, cached input,
output, and reasoning categories separate according to the provider's accounting;
do not double-count included categories. Label character or word counts as size
proxies, not billed tokens. If pricing or usage is unavailable, leave cost unknown.

Compare equivalent tasks, starting state, model settings, and acceptance checks.
Include failed attempts, retries, and workers in total cost, alongside success rate
and quality. Do not infer savings from removed code or smaller skill files alone,
and do not start paid experiments without authorization. Report the context change,
evidence, measured or estimated result, and unresolved coverage in a compact form.
