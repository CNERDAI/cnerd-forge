---
name: operational-integrity
description: "Use when building, fixing, or reviewing an application workflow that spans processes, schedulers, external services, transcripts, queues, files, or database changes and must be proven to work end to end. Enforces dependency inspection, happy- and failure-path validation, state checks, idempotency, observability, and evidence-based completion reporting."
---

# Operational Integrity

## Purpose

Make application operations function as users expect in real conditions—not merely compile, look plausible, or pass an isolated unit test. Trace each requested workflow from trigger through durable outcome, verify every consequential handoff, test realistic success and failure paths, and report completion only when supported by evidence.

Use practical judgment throughout: ask what starts the operation, what it depends on, where state changes, how downstream work knows it succeeded, what happens when it fails, and how an operator can detect and recover from trouble.

## Activation contract

Activate for requests such as:

- “Make sure this workflow actually works.”
- “Check your work end to end.”
- “Fix the scheduler/background process/import pipeline.”
- “This process says it succeeded, but the expected result is missing.”
- “Review a video, produce a transcript, and turn it into a recipe.”
- “Update records from transcripts, jobs, queues, webhooks, or external APIs.”
- “Add or change a database operation used by an application workflow.”
- “Make this reliable when it runs unattended.”
- “Why does this sometimes create duplicates, stall, or partially complete?”

Activate when a seemingly narrow change affects multiple operational stages or persistent state, even if the user does not explicitly request end-to-end validation.

Do not activate for pure writing, brainstorming, isolated visual styling, or conceptual questions with no executable workflow or operational claim. It may complement, but does not replace, specialized security, database, deployment, or UI skills.

## Scope and boundaries

### Owned outcomes

- Map the real trigger-to-outcome path.
- Identify dependencies, state transitions, handoffs, and failure boundaries.
- Implement requested operational changes when authorized.
- Verify representative happy paths and important failure paths.
- Check persistence, idempotency, retries, timeouts, observability, and recovery where applicable.
- Confirm that displayed or reported success matches durable system state.
- Produce an evidence-based completion or blocker report.

### Adjacent support

- Suggest focused tests, instrumentation, migration safeguards, runbooks, or monitoring needed to prove reliability.
- Coordinate findings across UI, service, worker, API, scheduler, storage, and database layers.
- Identify security, privacy, cost, quota, and performance risks without silently expanding into a full audit.

### Out of scope without separate authorization

- Re-architecting unrelated systems.
- Deploying, publishing, purchasing, or committing to external services.
- Running production migrations or modifying production data.
- Deleting records, queues, files, schedules, or infrastructure.
- Rotating credentials or changing access policies.
- Sending external messages or creating public content.
- Treating a local simulation as proof of production behavior.

Obtain explicit approval before destructive changes, production writes, deployment, publication, purchases, credential changes, writes outside the authorized workspace, or external commitments. Prefer reversible actions and identify exact targets first.

## Execution modes

Determine the mode from the request:

- **Review:** inspect and report; do not implement changes.
- **Diagnose:** reproduce or trace the fault and explain the cause; do not fix unless requested.
- **Build or fix:** make the smallest safe change and validate it.
- **Release verification:** verify the deployed operation only when deployment or external access is explicitly authorized.

If the request is ambiguous, choose the least mutating mode that still provides value. Ask a question only when the answer materially changes the result and cannot be discovered safely.

## Inputs and prerequisites

### Required

- The intended user-visible or operational outcome.
- An identifiable system, repository, workflow, or artifact to inspect.
- Authority appropriate to the requested mode.

### Optional

- Reproduction steps, sample input, expected output, logs, identifiers, timestamps, environment, or known failure symptoms.
- Acceptance criteria, latency expectations, retry policy, and data-retention rules.

### Discover locally when possible

- Repository instructions and source-of-truth documentation.
- Entry points, schedules, handlers, workers, queues, API clients, schemas, migrations, tests, logs, configuration names, and existing observability.
- Current working-tree state and unrelated user changes.
- Existing validation and deployment commands.

### Unsafe or impossible conditions

Stop or reduce scope when required credentials, representative test data, legal access to external content, an authoritative environment, or permission for consequential actions is missing. Never invent credentials, fabricate execution evidence, expose secrets, or bypass access controls.

## Core operational questions

For every applicable workflow, answer with evidence:

1. What starts it: user action, schedule, webhook, queue, CLI, or service call?
2. Are inputs present, valid, authorized, and traceable to their source?
3. Can each dependency be reached, and are timeout, quota, and authentication failures handled?
4. What state changes at each stage, and which state is authoritative?
5. Does each producer create exactly what its consumer expects?
6. Can retries create duplicates, corrupt state, or repeat external side effects?
7. Can the workflow resume or safely restart after partial failure?
8. Is success recorded only after the durable outcome exists?
9. Can operators distinguish pending, running, succeeded, failed, and stale work?
10. Does a representative end-to-end run produce the expected user-visible result?

Apply only relevant questions to simple changes; do not create ceremony without risk.

## Deterministic-first workflow

### 1. Establish the operational contract

**Trigger:** The skill activates.

**Action:** Restate the intended outcome as a compact contract: trigger, representative input, required stages, durable output, user-visible result, and unacceptable failure. Record material assumptions.

**Evidence:** User request, authoritative specifications, repository instructions, existing behavior, and schemas.

**Verification:** The contract describes an observable result rather than an implementation detail such as “the function runs.”

**Failure path:** Inspect local authoritative context. Ask one focused question only if competing interpretations would materially change implementation or safety.

**Stop condition:** Success and failure can both be recognized from observable evidence.

### 2. Inspect the actual path and current state

**Trigger:** The contract is known.

**Action:** Trace the smallest complete path from trigger to outcome. Search targeted symbols and configuration before opening large files. Identify entry point, stage boundaries, data contracts, persistence, error handling, tests, and operator-visible status. Check repository status before editing.

**Evidence:** Code references, configuration, schema, migrations, tests, logs, and runtime state available within authorization.

**Verification:** Every consequential stage has an identified producer, consumer, input, output, and failure signal. Confirm the running path is not dead, legacy, or bypassed.

**Failure path:** If evidence conflicts, prefer the executable path and current authoritative configuration; report unresolved discrepancies. Do not infer runtime behavior solely from filenames or comments.

**Stop condition:** The relevant path and likely failure boundaries are mapped without loading unrelated subsystems.

### 3. Build a risk-weighted check matrix

**Trigger:** The workflow crosses a stage boundary, external dependency, scheduler, queue, or persistent store.

**Action:** Select the minimum checks needed from:

- trigger registration and scheduler timezone;
- input validation and source identity;
- authentication, permissions, and tenant scope;
- request/response contract compatibility;
- timeout, retry, backoff, quota, and rate limits;
- idempotency and duplicate suppression;
- transaction boundaries and partial writes;
- ordering, concurrency, locking, and stale work;
- durable status transitions and error capture;
- downstream consumption and user-visible output;
- cancellation, recovery, replay, and cleanup;
- logs, metrics, alerts, correlation identifiers, and secret redaction.

**Evidence:** Actual architecture and consequence of failure.

**Verification:** High-impact or likely failures have checks; irrelevant checks are omitted.

**Failure path:** If production characteristics are unknown, use conservative assumptions and label them. Do not invent service guarantees.

**Stop condition:** The matrix is sufficient to distinguish “code exists” from “operation works.”

### 4. Reproduce or establish a baseline

**Trigger:** A defect is reported or behavior is being changed.

**Action:** Run the narrowest safe deterministic reproduction, test, dry run, or read-only trace. Capture inputs, stage reached, observed output, and durable state. Redact secrets and personal data.

**Evidence:** Command results, test output, logs, HTTP status, database rows, queue state, generated artifacts, or UI result.

**Verification:** The baseline either reproduces the fault or demonstrates exactly which environment or dependency prevents reproduction.

**Failure path:** Diagnose before retrying. Check invocation, environment, configuration, fixtures, permissions, and dependency availability. Change the method or report the blocker instead of repeating the same failing action.

**Stop condition:** There is a trustworthy before-state or a concrete evidence gap.

### 5. Make the smallest complete change

**Trigger:** The user authorized a build or fix and the cause or required behavior is sufficiently understood.

**Action:** Modify only the files and interfaces required for the operational contract. Preserve existing conventions and unrelated work. Include necessary handling for state transitions, errors, retries, idempotency, and observability when those are part of the failure boundary.

**Evidence:** Trace findings, specifications, existing patterns, and focused test expectations.

**Verification:** Review the diff for scope, data flow, failure handling, secret exposure, tenant boundaries, and accidental unrelated changes.

**Failure path:** If the correct fix requires a schema change, production action, credential, or architectural decision outside authority, stop before that action and present the exact dependency and safest next step.

**Stop condition:** The implementation covers the complete relevant path, not only the first failing function.

### 6. Validate each stage and handoff

**Trigger:** A workflow is implemented, changed, or under review.

**Action:** Validate stages individually using deterministic checks, then verify their handoffs. Confirm produced formats, identifiers, status values, timestamps, ownership, and persisted data match downstream expectations.

**Evidence:** Focused unit or integration tests, schema validation, fixture comparisons, database queries, artifact inspection, and structured logs.

**Verification:** Each stage accepts representative input, emits valid output, reports failure honestly, and does not mark success early.

**Failure path:** Localize the first broken handoff. Fix or report that boundary before testing later stages. Do not mask failure with fallback data unless fallback behavior is explicitly required and visible.

**Stop condition:** All in-scope stages and contracts pass independently.

### 7. Prove representative end-to-end behavior

**Trigger:** The workflow has multiple stages or the user asked whether it actually works.

**Action:** Run the closest safe end-to-end path available, using representative non-production input when possible. Inspect both the final user-visible result and authoritative durable state.

For a video-to-recipe pipeline, verify at least:

1. The submitted URL is supported and resolves to the intended video.
2. Metadata and source identifiers are retained.
3. Transcript acquisition completes or produces an actionable failure.
4. Transcript content is nonempty, associated with the correct video, and not merely placeholder text.
5. Recipe extraction produces structurally valid ingredients and steps grounded in the transcript.
6. The recipe is persisted with correct status and source linkage.
7. The application can retrieve and display the saved recipe.
8. Reprocessing the same source follows the intended update or deduplication policy.

**Evidence:** One correlated execution across logs, records, artifacts, and the final interface.

**Verification:** The expected outcome is usable, traceable, and consistent with persisted state; a second run is safe when retries or duplicate triggers are plausible.

**Failure path:** State precisely where execution stopped, what succeeded, what remains incomplete, and whether partial state needs authorized cleanup. Never convert partial completion into success.

**Stop condition:** A representative trigger reaches the intended durable and user-visible outcome, or a concrete external blocker is proven.

### 8. Exercise consequential failure and recovery paths

**Trigger:** The operation runs unattended, changes persistent data, calls external services, handles retries, or has costly failure modes.

**Action:** Test the smallest safe set of realistic failures: malformed input, dependency rejection or timeout, duplicate delivery, interrupted execution, and retry or resume. Prefer mocks or controlled test environments when live failure injection is unsafe.

**Evidence:** Test results and observed state transitions.

**Verification:** Failures are visible and actionable; partial data is consistent; retries do not duplicate side effects; recovery follows the documented policy.

**Failure path:** If a failure cannot be safely induced, inspect the handler deterministically and report the path as unverified rather than claiming it works.

**Stop condition:** The highest-risk failures are either validated or explicitly listed as remaining limitations.

### 9. Run layered quality checks

**Trigger:** Implementation or configuration changed.

**Action:** Run the narrowest relevant checks first, then broaden in proportion to risk: syntax/format validation, focused tests, static analysis, affected integration tests, build, and authorized environment verification. Validate migrations structurally before considering execution.

**Evidence:** Actual command output and exit status.

**Verification:** Checks pass without hiding failures through disabled assertions, swallowed errors, or inappropriate exclusions. Review the final diff and working-tree status to ensure unrelated work remains intact.

**Failure path:** Diagnose failures and distinguish pre-existing issues from introduced regressions. Do not rewrite unrelated code to obtain a green check. Report any check that could not run.

**Stop condition:** The narrowest convincing validation passes and remaining uncertainty is proportional and disclosed.

### 10. Report and stop honestly

**Trigger:** Work is complete, partially complete, or blocked.

**Action:** Lead with the outcome. Name the important path or changes, evidence gathered, checks run, and remaining limitations. Include exact affected identifiers or files when available without exposing secrets.

**Evidence:** Only observed tool, file, runtime, or test results.

**Verification:** Every completion claim maps to evidence. “Implemented” is distinguished from “executed,” “tested,” and “verified in production.”

**Failure path:** Report partial success or failure, the first unresolved blocker, retained partial state, and the safest next action requiring user authority.

**Stop condition:** The operational contract is proven or the unresolved blocker is concrete and no safe in-scope progress remains.

## Context strategy

Maintain four context layers:

- **Hot task context:** operational contract, relevant stage map, current hypothesis, focused diffs, recent test output, and unresolved blockers.
- **Durable project facts:** repository instructions, source-of-truth paths, schemas, architecture rules, and accepted decisions.
- **References:** external API or framework documentation loaded only for the affected interface.
- **Disposable evidence:** verbose logs, temporary responses, generated fixtures, and exploratory output summarized after use.

Search for targeted files and symbols before opening content. Read only the ranges needed to understand the path. Do not reload unchanged large files. Preserve stage names, record IDs, correlation IDs, timestamps, environment, assumptions, and unresolved issues in concise notes. When delegating is explicitly permitted, provide a bounded packet containing the objective, owned files or stage, constraints, expected evidence, and stop condition.

## Tool strategy

Never assume a tool exists or claim success without its output.

### Repository and shell tools

Use for targeted search, status inspection, focused tests, static analysis, builds, and read-only diagnostics. Prefer repository-native commands and purpose-built parsers. Validate exit status and meaningful output. Do not use shell write tricks when a structured editor is available.

### Database tools

Use for schema inspection, migrations, and state verification. Confirm environment and tenant scope before any query. Prefer read-only queries first. Never run production migrations, destructive SQL, or data repair without explicit approval. Verify both affected row count and resulting invariants.

### External APIs and services

Use when the workflow genuinely depends on them and access is authorized. Confirm endpoint, authentication source, timeout, response status, rate limits, and returned identity. Do not print tokens or send sensitive data unnecessarily. If unavailable, use a documented fixture or mock and label live integration unverified.

### Browser or UI control

Use only when final behavior depends on rendered or interactive state and a direct API or automated test cannot provide equivalent evidence. Verify visible result and underlying persisted state when possible. A screenshot alone does not prove backend completion.

### Schedulers, queues, and workers

Inspect registration, timezone, enabled state, payload contract, concurrency, retry policy, dead-letter behavior, and last-run evidence. Do not wait indefinitely for a schedule; use an authorized manual trigger or deterministic handler test where possible.

### Editing tools

Use scoped patches that preserve unrelated changes. Inspect before editing and review the final diff. Generated or bulk edits require structural validation and focused tests.

If a capability is unavailable, state the limitation and use the best safe alternative. Do not simulate tool success in prose.

## Research protocol

Use local authoritative specifications, code, schemas, and configuration first. Browse only when freshness, external behavior, or verification requires it. Prefer official API documentation, standards, source repositories, and provider status pages. Check version and publication date when behavior can change. Cross-check consequential claims when practical, distinguish observed fact from inference, and place sources near supported claims. Never use research as a substitute for inspecting the actual configured integration.

## Safety and authorization

Apply least privilege and read-only discovery before mutation. Preserve unrelated user work and existing data. Never expose secrets, invent credentials, silently broaden scope, bypass access controls, or use production as an uncontrolled test environment.

Before a consequential operation:

1. Resolve the exact environment and target.
2. State the expected effect and material risk.
3. Confirm authorization.
4. Prefer a dry run, backup, transaction, versioned migration, or other reversible mechanism.
5. Verify the result and explain recovery when material data was changed or removed.

Treat tenant isolation, user identity, payment state, private media, transcripts, and generated customer-visible content as sensitive boundaries.

## Domain-specific quality gate

Before claiming completion, confirm all applicable statements:

- The requested trigger reaches the intended durable outcome.
- The final user-visible result matches authoritative state.
- Each consequential handoff was tested or explicitly marked unverified.
- Invalid input and dependency failures do not become false success.
- Retry or duplicate behavior is safe and defined.
- Partial failure leaves consistent, detectable state.
- Schedulers use the intended timezone and can run unattended.
- Database changes preserve schema, tenant, and historical-data invariants.
- Generated content is nonempty, traceable to its source, and structurally valid.
- Logs and errors are actionable without exposing secrets.
- Repository instructions and explicit requirements were followed.
- Syntax, structure, focused tests, and relevant broader checks passed.
- No unrelated work was overwritten.
- Material assumptions and remaining risks are disclosed.

Successful code generation alone does not satisfy this gate.

## Failure recovery

- **Missing input:** discover it locally; otherwise ask one decision-focused question.
- **Failed command:** inspect the error, invocation, environment, and prerequisites before retrying.
- **Malformed file or response:** retain diagnostic evidence, validate against the expected contract, and stop downstream processing.
- **Conflicting evidence:** identify the authoritative source and report the conflict if it cannot be resolved.
- **Unavailable service:** verify whether the problem is credentials, network, quota, provider status, or configuration; use a fixture only with explicit disclosure.
- **Permission denial:** do not bypass it; request the narrowest needed authority.
- **Test failure:** localize the regression, distinguish pre-existing failures, and avoid unrelated rewrites.
- **Partial completion:** preserve recoverable state, prevent false success, identify cleanup or resume steps, and obtain approval before destructive cleanup.
- **Repeated failure:** change the diagnostic method or surface the concrete blocker. Never repeat the same failing action without new evidence.

## Supporting resources

This skill is intentionally self-contained. Do not create support files by default.

Add a `scripts/` helper only when a deterministic check is repeated, error-prone by hand, and specific enough to test. Add `references/` only for stable domain contracts or operational checklists too detailed for this file. Add `assets/` only for reusable, non-sensitive fixtures or expected-output templates. Each resource must have a named consumer, validation method, and maintenance purpose.

## Output contract

### Success

“Verified: [trigger] now produces [durable and user-visible outcome]. Changed [important components]. Validated with [focused checks and representative end-to-end evidence]. Remaining limitations: [none or concise list].”

### Partial success

“Partially verified: [working stages]. The workflow stops at [boundary] because [evidence-backed reason]. Partial state is [status]. Next safe action: [action and required authority].”

### Failure or blocker

“Not complete: [specific contract] could not be proven because [concrete blocker]. Tried [distinct diagnostics]. No claim of [unverified behavior] is being made.”

### Review finding

“Review result: [overall assessment]. Confirmed [evidence]. Risks or defects: [prioritized findings with locations]. Recommended minimum fix and verification: [actions].”

### Handoff

Include the operational contract, affected stages, decisions, exact pending action, relevant identifiers, validation already performed, remaining risks, and authority still needed.

## Examples

### Simple activation

Request: “Fix the nightly cleanup scheduler and check that it works.”

Apply the skill: inspect scheduler registration and timezone, reproduce the handler directly, verify eligible records are selected, check idempotency and deletion boundaries, run focused tests, and confirm one controlled trigger updates the intended records without touching unrelated data.

### Complex activation

Request: “Import a YouTube cooking video, transcribe it, generate a recipe, and save it in CueSAGE.”

Apply the skill: trace URL submission through metadata retrieval, transcript acquisition, structured extraction, persistence, and display. Validate source linkage, nonempty transcript, recipe schema, grounding, retry behavior, durable status, and retrieval using one correlated run. Do not claim completion if only the transcript or generated JSON exists.

### Ambiguous request

Request: “Make the processor reliable.”

Apply the skill in read-only discovery mode. Identify the actual processor, triggers, downstream result, and observed symptoms. If several processors or success definitions remain plausible, ask which user-visible outcome matters rather than requesting a full design from the user.

### Tool- or research-heavy request

Request: “Our transcript provider changed its API; update the integration and prove retries work.”

Apply the skill: inspect the configured client and version, consult current official provider documentation, compare the response contract, implement the smallest adaptation, validate fixtures, safely simulate timeout and rate-limit responses, and run an authorized test call. Separate mocked retry evidence from live-provider verification.

### Should not activate

Request: “Rewrite this recipe introduction in a friendlier tone.”

Do not activate. This is a writing task with no operational workflow to trace or verify.

## Anti-patterns

- Declaring success because code compiles or a single function returned.
- Testing a producer without checking that its output is consumed.
- Marking work complete before durable state is written.
- Using placeholder, stale, or mismatched transcript data as successful output.
- Ignoring scheduler timezone, disabled state, or worker registration.
- Retrying non-idempotent operations without duplicate protection.
- Swallowing dependency errors and presenting empty output as success.
- Loading an entire repository when targeted search can identify the path.
- Asking users for information already available in code or configuration.
- Repeating a failed command without diagnosing it.
- Using screenshots as the only evidence of backend completion.
- Claiming production verification from mocks or local tests.
- Expanding a narrow fix into an unrelated redesign.
- Running production migrations, cleanup, deployment, or publication without approval.
- Reporting vague deliverables such as “improved reliability” without observable evidence.

## Final standard

Before finishing, ask: “Would this skill produce a more reliable and efficient workflow than ordinary agent instructions?”

If the answer is not clearly yes, strengthen the activation contract, reduce unnecessary context, add a missing stage or failure check, improve deterministic verification, or narrow the boundaries. Stop only when the requested operational outcome is proven, honestly limited, or blocked by a concrete dependency that requires user action.