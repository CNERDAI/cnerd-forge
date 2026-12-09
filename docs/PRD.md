# CNerd Forge — Product Requirements Document

**Navigation:** [Overview and users](#2-executive-summary) · [Goals and scope](#5-goals-success-metrics-and-non-goals) · [User journeys](#7-user-journeys-and-edge-cases) · [Functional requirements](#8-functional-requirements) · [Permissions and limits](#9-business-rules-and-permissions) · [Data](#11-data-and-domain-expectations) · [Quality and safety](#13-non-functional-requirements) · [Release](#15-delivery-rollout-and-operations) · [Open decisions](#19-open-questions-and-decisions) · [Acceptance and sources](#21-traceability-and-final-validation)

## 1. Document control

| Field             | Value                                                                                                 |
| ----------------- | ----------------------------------------------------------------------------------------------------- |
| Product           | CNerd Forge                                                                                           |
| Document revision | 1.0 — consolidated product baseline                                                                   |
| Updated           | September 18, 2026                                                                                    |
| Source baseline   | Working checkout declaring v0.1.133                                                                   |
| Status            | Review-ready requirements baseline; not a release certification                                       |
| Product owner     | Repository owner; specific release and scope decisions require owner approval                         |
| Audience          | Product owner, architects, implementers, designers, QA, release maintainers, and contributors         |
| Delivery scope    | Local-first desktop application, supported runtime adapters, bundled CLI, and portable project assets |

This document consolidates the original [Project Brief](PROJECT_BRIEF.md), historical [Alpha scope](ALPHA_0_01.md), implementation, and subsequent feature specifications. No standalone product PRD existed in the inspected repository. The Product Review Document Creator in `prompts/` is an authoring template, not this product's specification.

**Evidence boundary:** “Source baseline” means a behavior is represented in the inspected code or explicitly identified feature documentation. It does not mean that this review executed that behavior, verified an installed application, published an installer, or certified every platform. Existing uncommitted implementation work is preserved and identified where material. This documentation change does not bump the application version or authorize new features.

Use these status labels throughout:

- **Baseline:** represented in source; preserve and validate against the requirements below.
- **Working-tree addition:** present in uncommitted source; requires its own implementation and release evidence.
- **Acceptance target:** required quality or behavior to validate; not a claim of complete coverage today.
- **Deferred:** outside the current commitment; requires a separately approved scope.
- **Open decision:** unresolved product choice; do not silently implement an assumed answer.

Requirement priorities are **Must** for safety, data integrity, and the essential execution loop; **Should** for supported productivity capabilities; and **Deferred** for unapproved expansion. These priorities do not permit removing existing supported functionality without review.

### 1.1 Documentation conflicts and authority

The repository contains historical statements that no longer describe the full source baseline:

| Historical statement                                         | Source evidence and treatment in this PRD                                                                                                                       |
| ------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Alpha has no scheduler or alternate provider implementation  | Scheduler, Claude, and OpenAI-compatible adapters exist. Describe their actual bounded scope, while retaining the original Alpha document as history.           |
| Only one live session is allowed per project                 | Current runtime admission counts live sessions globally and permits multiple sessions in the same project. Do not repeat the old per-project cap.               |
| All local-model attachments are just filesystem paths        | The compatible adapter materializes supported image and text inputs. Transport support does not establish a model's vision capability.                          |
| “Connected” includes every available runtime skill           | Portable setup verifies project-owned bundles. Available defaults, external sources, legacy associations, and portable connections must remain distinguishable. |
| README source/download version equals current source version | README headings and links lag the v0.1.133 metadata. Publication and installation must be independently verified for a release.                                 |
| All scheduler dispatches require an immediate manual click   | Source also supports explicitly selected YOLO scheduling while the app runs. High-impact gates still apply.                                                     |

This PRD records observed product behavior; it does not override repository engineering instructions or retroactively authorize scope expansion. Where `AGENTS.md` retains narrower Alpha restrictions, future implementation must resolve that conflict with the owner rather than treating this document as permission. Current source is evidence of implementation, not proof of approval or delivery.

### 1.2 Installed interface illustrations

The [October 15, 2026 screenshot gallery](images/README.md) shows the installed macOS CNerd Forge v0.1.152 workspace, scheduler form, permission ceiling, and About screen with captions. It supplements the historical requirements baseline above; it does not revise that baseline or establish functional acceptance. Use the [documentation maintenance checklist](DOCUMENTATION_MAINTENANCE.md) for future refreshes.

## 2. Executive summary

CNerd Forge is a local-first desktop workspace for running and supervising AI-assisted work against real projects. Codex/OpenAI is the first-class experience. Provider-neutral contracts also support the existing constrained Claude and OpenAI-compatible integrations without presenting them as equivalent runtimes.

The product helps a user understand what will run, where it will run, which model and instructions it will use, what context is selected, what it may change, when approval is needed, and what happened afterward. Projects, conversations, reusable agents, skills, team definitions, discussions, execution history, and compact decisions remain understandable and recoverable.

The central promise is useful work with the least necessary AI computation and explicit user control. Deterministic software handles indexing, Git inspection, permissions, scheduling, persistence, identity, hashing, and routine selection. Model calls perform tasks that benefit from model reasoning. Collaboration remains bounded and supervised; it is not a self-directed organization of autonomous agents.

## 3. Problem and current state

Users must otherwise coordinate provider CLIs, repositories, prompts, terminal activity, custom agents, model choices, and saved conversations themselves. Common failures include sending excessive context, losing the reason behind an action, modifying the wrong workspace, confusing a reusable library with a project copy, misreading a cost estimate, and assuming a successful model response means a deployed or verified outcome.

CNerd Forge already contains a Tauri desktop shell, React/TypeScript UI, Rust services, SQLite persistence, provider bridges, deterministic ContextGuard, permission enforcement, reusable definitions, supervised workflows, and local scheduling. The product documentation has accumulated across successive releases and needs a single requirements baseline.

The remaining product challenge is consistency: identical ownership and capability concepts must mean the same thing across launch, settings, definitions, history, CLI, and recovery. UI success must reflect durable outcomes, and partially supported or unverified behavior must be explicit.

## 4. Users and stakeholders

| User                                     | Primary job                                                             | Needed outcome                                                                             |
| ---------------------------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| Developer using Codex                    | Investigate, implement, review, and test a change in a local repository | Inspectable context, correct workspace, controlled changes, evidence of validation         |
| Technical founder or independent builder | Work across multiple products without losing task state                 | Persistent projects, drafts, history, capacity visibility, and isolated runtime events     |
| Advanced local-model user                | Ask questions or analyze selected material through a local/LAN endpoint | Explicit endpoint/model identity, bounded input, honest capability limits                  |
| Profession-specific user                 | Apply reusable roles and skills to a non-software project               | Neutral onboarding, optional teams, useful Standard chat, no imposed coding workflow       |
| Team/skill author                        | Create reusable definitions and share portable bundles                  | Reviewable content, deterministic validation, provenance, safe installation                |
| Maintainer or contributor                | Extend and release the product safely                                   | Provider boundaries, reproducible contracts, tests, migration evidence, release discipline |

These are roles on a local installation, not cloud organizations or a new role-based account system. “Team” primarily means a reusable agent configuration, not a group of human users with shared cloud access.

## 5. Goals, success metrics, and non-goals

### 5.1 Goals and measurement

The following measures are acceptance targets and a proposed local measurement framework. No adoption, reliability, cost, or time-saving baseline is asserted by this PRD.

| Goal                               | Measure                                                                    | Acceptance or reporting rule                                                                                    |
| ---------------------------------- | -------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| G1: Reliable first useful task     | Valid reviewed launches accepted; launch failures categorized by cause     | Every supported launch scenario in the release matrix passes; unavailable providers show actionable recovery    |
| G2: User control                   | Gated actions resolved with correct action/session identity                | Zero approval bypasses or cross-session approvals in required tests                                             |
| G3: Durable ownership and recovery | Restart, detach/reattach, import, and rollback invariants                  | Zero lost or silently reassigned records/files in required recovery fixtures                                    |
| G4: Context efficiency             | Candidate versus selected footprint, selection reasons, preflight overhead | Every applicable run retains an auditable selection; estimates never masquerade as measured savings             |
| G5: Execution transparency         | Provider/model/environment attribution, terminal state, usage coverage     | Missing values are labeled unavailable; unknown delivery is not reported as success or safely retryable failure |
| G6: Portable reuse                 | Complete valid bundles discoverable from a relocated project               | Compatibility fixture works with CNerd Forge closed for each specifically claimed external tool/version         |
| G7: Practical interaction          | First-task completion, blocked-action clarity, responsive controls         | Keyboard and narrow-window acceptance scenarios pass; performance targets are approved after measurement        |

Production adoption funnels, satisfaction targets, and performance percentiles require a defined dataset and owner-approved targets. Do not add remote analytics solely to measure this PRD.

### 5.2 Non-goals

The current product commitment excludes cloud sync, hosted collaboration, mobile applications, marketplace commerce, billing, full semantic RAG, arbitrary cyclic workflow graphs, unlimited agent discussion, autonomous Git push/merge, silent installation of runtimes, and a remote unauthenticated control server. Gemini, xAI, and OpenRouter entries are roadmap placeholders, not working adapters. A general-purpose Team Engine is not implied by Team Pack support.

## 6. Scope and release boundary

### 6.1 Current baseline

- Local-folder and Git projects; optional managed Git worktrees; durable sessions, runs, and project decisions.
- Review-first task launch; streaming, cancellation, approvals, history, resume, attachments, and provider-specific web research.
- Codex-first execution, constrained Claude analysis, and tool-free OpenAI-compatible sessions.
- Deterministic context selection, visible model routing, optional bounded Auto preflight, and qualified usage/cost receipts.
- Project definitions, agent/skill libraries, reviewed proposals, Team Packs, portable copies, source inspection, and evidence-based recommendations.
- Fixed delivery workflows, bounded collaboration and Team Runs, local schedules, and portable Discussion memory.
- Local terminal, guarded repository actions, command palette, authenticated local CLI, appearance/settings, and Help & About.
- Platform-specific build and release paths for macOS, Windows, and Linux ARM64/GX10, each requiring separate evidence.

### 6.2 Working-tree additions

The inspected checkout contains uncommitted session-move handling and navigation changes alongside v0.1.133 metadata. Closed standalone history can be reassigned to another project through guarded source paths; associated proposal history uses its dedicated move transaction. This PRD captures the intended preservation contract in FR-06 without calling the addition published, installed, or fully validated.

### 6.3 Release acceptance boundary

A release consists of a declared version, a precisely identified source state, validated functionality, and named artifacts. A feature's presence in the PRD or source is insufficient evidence of shipment. Documentation-only updates require document checks; they do not require an otherwise unnecessary compile, installer, version bump, or deployment.

## 7. User journeys and edge cases

| Journey                          | Main flow                                                                                                                               | Required edge-case behavior                                                                                                                              | Requirements             |
| -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------ |
| J1: Attach and prepare a project | Select folder → inspect existing guidance/skills → review selected connections → choose team or teamless setup                          | Invalid path, Git-root normalization, existing owner text, conflicts, and cancelled review preserve source files                                         | FR-01, FR-13–FR-19       |
| J2: Start useful work            | Write task → attach inputs → review target/context/access → Start task → inspect stream and result                                      | Stale project, unavailable model, changed attachment, full capacity, or uncertain delivery produces an explicit recovery state                           | FR-02–FR-04, FR-07–FR-11 |
| J3: Supervise a change           | Inspect action/diff → approve once or reject → inspect validation and repository                                                        | Approval must match the waiting request; rejection and runtime termination remain in history                                                             | FR-03, FR-12, FR-27      |
| J4: Switch projects and resume   | Leave active work → open another project/session → return or reopen app → manually resume saved history                                 | Drafts/events stay correctly scoped; a missing provider thread does not erase local history or create an invisible duplicate                             | FR-04–FR-06              |
| J5: Reuse a team                 | Author/import pack → inspect definitions/conflicts → install library masters → separately Use Team                                      | Invalid pack performs no install; edited project copies and independently connected assets survive team updates/removal                                  | FR-14–FR-19              |
| J6: Compare specialists/models   | Choose bounded participants → independent analysis → bounded revisions → choose synthesis → optional single-writer apply → verification | Exact duplicate targets, unsupported writer, exhausted capacity, failed lane, and cancellation remain attributable and recoverable                       | FR-20–FR-22              |
| J7: Schedule work                | Choose workflow, trigger, dependencies, and policy → review local time → queue occurrence → dispatch under selected gates               | Closed app is not an always-on worker; duplicate occurrence, detached project, non-Git trigger, and blocked work cannot cause silent duplicate execution | FR-23                    |
| J8: Preserve and relocate work   | Enable portable memory or export → verify artifact → detach/reattach or import elsewhere                                                | Unknown versions, changed hashes, interrupted writes, and conflicting local records preserve evidence and avoid automatic execution                      | FR-24–FR-25, FR-30       |
| J9: Use a local model            | Test endpoint → choose reported model → attach supported content → submit read-only task                                                | Path strings cannot substitute for bytes; unsupported documents/vision/tool requests receive truthful limitations                                        | FR-07–FR-08              |
| J10: Remove or reorganize assets | Preview affected ownership → confirm permitted removal/move → refresh                                                                   | Active work, stale preview, library originals, independent project additions, and partial persistence failures are handled without data loss             | FR-06, FR-19, FR-30      |

## 8. Functional requirements

Every acceptance statement below is a testable target. Source references identify the relevant implementation area; they are not a claim that this documentation task reran those tests.

### FR-01 — Project attachment and onboarding

**Must · Baseline.** Accept ordinary local folders and Git repositories, normalize the selected workspace consistently, and persist project identity, name, path, setup state, and purpose. Git enriches the project rather than being mandatory. Onboarding offers explicit team selection, Finish later, and persistent teamless Standard chat. Inspecting an existing folder is read-only; guidance or skill writes happen through the reviewed setup action.

**Acceptance:** Attach an empty folder and an existing repository; cancel preparation without filesystem changes; reopen the saved project; reject unavailable paths with remediation; preserve existing `AGENTS.md`, custom definitions, and user text.

**Sources:** `workspace.rs`, `project_setup.rs`, `ProjectAttachmentDialog.tsx`, `ProjectOnboarding.tsx`.

### FR-02 — Review-first task launch

**Must · Baseline.** Present the raw task, provider/connection, model/effort, agent, environment, effective access, attachments, selected context, web mode, and applicable budgets before the first launch. Capture an immutable reviewed request and correlate it through admission and provider dispatch. Disable or explain unsupported combinations. A stale review cannot silently launch against a newly selected project.

**Acceptance:** A single explicit Start task accepts at most one logical launch; rapid repeated actions, project switches, failed refreshes, and delayed results do not duplicate or misroute it. Teamless and configured projects both complete the flow.

**Sources:** `first-task-launch.ts`, `AgentLaunchDialog.tsx`, `App.tsx`, `lib.rs`; reliability record.

### FR-03 — Streaming, activity, cancellation, and outcome

**Must · Baseline.** Normalize text, commands, diffs, searches, approvals, usage, failures, and generated artifacts into provider-neutral activity. Associate every event with its project, session, and run. Provide cancellation and detect provider termination. Bound rendered history without silently dropping durable evidence. Separate completed output, interrupted execution, and an unknown delivery outcome.

**Acceptance:** Malformed events cannot crash the workspace; cancellation targets the correct run; late events cannot revive a terminated operation; a successful provider submission followed by refresh failure is not resubmitted automatically.

**Sources:** Provider adapters, `run-state.ts`, `ActivityTimeline.tsx`, `Conversation.tsx`, `persistence.rs`.

### FR-04 — Live sessions and capacity

**Must · Baseline.** Enforce the global live-session limit atomically, including pending admissions and external adapters. Current configuration permits 1–5 sessions, default 2, including multiple sessions in one project. Prevent duplicate activation of the same session. A full capacity state offers inspectable recovery rather than silent eviction. Pending collaboration lanes obey the same capacity accounting where applicable.

**Acceptance:** Concurrent admissions cannot exceed the limit; failed launches release reservations; lowering capacity below occupied slots is blocked; switching projects preserves drafts and background events. Same-project concurrent write protection must be validated separately from capacity; admission alone is not a writer lock.

**Sources:** `codex_adapter.rs` runtime registry, `persistence.rs`, `RuntimeCapacityDialog.tsx`.

### FR-05 — History, resume, archive, and deletion

**Must · Baseline.** Persist original provider references, execution targets, agent/skill snapshots, permissions, routing locks, prompts, attachments, and run evidence. Stopped history remains read-only until explicit resume. Archive is reversible. Permanent deletion requires confirmation, is unavailable for live sessions, and removes only the scoped application records.

**Acceptance:** Restart and resume preserve local identity and provider attribution; archived-session resume restores visibility; missing provider history produces a recoverable explanation. Editing a library agent cannot rewrite the instructions historically used by a completed session.

**Sources:** `persistence.rs`, provider resume paths, `Sidebar.tsx`, `conversation-export.ts`.

### FR-06 — History organization and moves

**Should · Baseline for proposal-history moves; Working-tree addition for standalone session moves.** Move eligible closed history without recreating its session, provider reference, events, or usage. Validate expected source ownership and a usable destination; assign the destination environment deliberately. Keep proposal-linked history together. Block live work, independent movement of collaboration/workflow participants, stale sources, and unsupported project-specific proposals.

**Acceptance:** A successful move changes only intended ownership/environment fields; runs and historical snapshots remain intact. A failed transaction leaves the original ownership intact. Moving history does not copy workspace files or prove the provider thread has been safely rebound for future execution; cross-workspace resume needs separate verification.

**Sources:** `persistence.rs` move methods, `lib.rs`, `Sidebar.tsx`, `AskCodexHistoryView.tsx`.

### FR-07 — Provider connections and capability truth

**Must · Baseline.** Validate provider, connection, model, authentication readiness, and required capabilities before launch. Keep the adapter's full/limited/unsupported matrix visible to the product. Codex uses the installed App Server runtime. Claude uses its supported CLI/connection in read-only plan mode. Compatible endpoints expose bounded chat without agent execution tools. Planned providers cannot be selected as working services.

**Acceptance:** An unavailable pin fails visibly; Claude cannot become a workspace writer through a generic control; a compatible endpoint cannot receive shell, write, web, or handoff tools. Test endpoint health and model discovery before saving a working connection; distinguish saved configuration from fresh reachability.

**Sources:** `providers.rs`, `application_contract.rs`, `ExecutionTargetFields.tsx`, provider adapters.

### FR-08 — Attachments and generated media

**Must · Baseline with capability acceptance gap.** Accept validated local attachments, show them before submission, allow removal, and preserve attribution in history. Current common limits are eight files and 25 MiB per file. Codex receives native image inputs or explicit file references as appropriate. Compatible endpoints receive supported image bytes and bounded UTF-8 text, with stricter combined limits; they cannot read arbitrary local paths. Generated images render inline when available and remain attributable after reopen.

**Acceptance:** Missing, oversized, changed, invalid-image, and unsupported binary inputs fail before a misleading success state. Image transport is not described as successful image understanding without evidence that the selected model supports vision. Explicit attachment selection authorizes those inputs, not directory-wide access. Compatible history currently omits earlier attachment payloads and tells the model to request reattachment when needed; stored attachment metadata must not be presented as replayed content.

**Sources:** `codex_adapter.rs`, `openai_compatible_adapter.rs`, `Conversation.tsx`.

### FR-09 — ContextGuard and explicit project decisions

**Must · Baseline.** Build a bounded deterministic index of file metadata and lightweight symbols, excluding irrelevant generated/dependency trees. Rank task-relevant paths and user-authored decisions with visible reasons and budgets. Persist selection, index revision, candidate footprint, selected footprint, and limitations. The index contains metadata, not a full repository-content copy. Codex's advisory manifest does not expand permissions or prohibit authorized further inspection.

**Acceptance:** A large or non-Git folder reports scan bounds; unchanged inputs produce explainable selections; archived decisions are excluded. Decisions support constraint, architecture, convention, and preference categories, with a 320-character summary limit and at most six selected per run.

**Sources:** `context_guard.rs`, `decisions.rs`, `ContextPanel.tsx`, `DecisionManager.tsx`.

### FR-10 — Model routing and skill selection

**Must · Baseline.** Support explicit target selection and explainable Auto routing. Apply deterministic risk rules and live-catalog validation. Where the existing first-task Auto preflight makes a bounded read-only model call, disclose it and include its usage; do not call that entire path model-free. Preserve the resulting session model/effort lock until deliberate user action. Surface suggested skills, allow removal/manual mentions, and persist raw versus assembled prompts separately.

**Acceptance:** Explicit pins take precedence; unsupported effort or image combinations fail or resolve with an explicit supported explanation; session resume preserves its lock. Preflight cannot add invisible skills, silently grant permissions, or trigger unbounded analysis. Catalog identifiers and pricing are release data, not permanent PRD constants.

**Sources:** `model_router.rs`, `skill_router.rs`, `codex_adapter.rs`, `routing-override.ts`.

### FR-11 — Usage, efficiency receipts, and compaction

**Must · Baseline.** Show run/session/project usage with source, coverage, finalization state, and unknown values. Separate provider-reported estimates, local rate-card estimates, routing/cache effects, and ContextGuard footprint reduction. Avoid cumulative/per-turn double counting and exclude unrecoverable legacy usage from totals with disclosure. Offer manual provider-native compaction only where supported, with its own persisted lifecycle.

**Acceptance:** Missing usage is not zero; failed compaction unlocks a recoverable state; cost estimates do not claim invoice reconciliation. Compaction and preflight usage are not hidden or counted twice. Skill-file word reduction is never presented as proven task-token or monetary savings.

**Sources:** `efficiency.rs`, `telemetry.rs`, `EfficiencyPanel.tsx`, `StatusBar.tsx`; [measurement methodology](marketing/efficiency-methodology.md).

### FR-12 — Permissions and approvals

**Must · Baseline.** Compute requested, machine-ceiling, and effective access in native code. Approval modes do not enlarge sandbox permissions. Correlate approve-once/reject decisions to the exact live request, preserving numeric versus textual provider identities. Revalidate immediately before action delivery. Surface pending requests from navigation and history.

**Acceptance:** Stale or cross-session approval attempts fail; destructive actions, outside-workspace writes, credential actions, Git pushes, unknown high-risk actions, and writer selection are never silently auto-approved. A read-only machine ceiling clamps broader requests with a visible reason.

**Sources:** `permissions.rs`, `approvals.rs`, `application_contract.rs`, `approval-policy.ts`, `Inspector.tsx`.

### FR-13 — Project Definitions and truthful inventory

**Must · Baseline.** Provide a project overview of team, agents, skills, guidance, origins, conflicts, and portability. Use consistent identities and source selection across overview, manager lists, badges, and mutation previews. Distinguish project-owned portable connections from library availability, provider/plugin sources, always-on defaults, and legacy runtime associations. Never count an invalid or linked library bundle as a verified portable project copy.

**Acceptance:** Filters do not change the meaning of totals; choosing variant B acts on B; same-name independent definitions are not merged without identity evidence. Partial scans and stale inventories remain visible, and late refreshes cannot replace another project's view.

**Sources:** `project-assets.ts`, `project_setup.rs`, `skill_catalog.rs`; [portable skill specification](portable-project-skills.md).

### FR-14 — Agent profiles and reusable libraries

**Should · Baseline.** Maintain protected built-in role contracts and editable custom agents. Keep role/instructions independent from provider execution targets. Support reusable library masters and explicit project copies; existing links are an advanced relationship. Re-read authoritative project definitions for new launches and snapshot the actual configuration into each session. Preserve manual changes during updates.

**Acceptance:** Editing a library master cannot rewrite an existing project copy or historical session. Built-in reset affects only permitted customization. Invalid provider definitions remain visible for repair and cannot launch as valid profiles.

**Sources:** `agent_profiles.rs`, `agent_library.rs`, `AgentProfileManager.tsx`, `project_setup.rs`.

### FR-15 — Skills and portable project preparation

**Must · Baseline.** Review existing project skills before installing complete selected bundles into supported project-local discovery roots. The portable setup workflow uses `.agents/skills` and `.claude/skills`, preserves custom copies, stages outside discovery roots, verifies support files/hashes, and records provenance in `.cnerd/portable-skills.json`. Maintain compact managed guidance sections without replacing owner text. Load detailed references only when needed.

**Acceptance:** A moved project remains usable with CNerd Forge closed; repeat application is idempotent; stale reviews, external links, missing support files, and conflicts block unsafe replacement. A failed partial apply identifies what completed and allows a reviewed retry.

**Sources:** `portable_skills.rs`, `PortableSkillSetupReview.tsx`; [specification and historical compatibility evidence](portable-project-skills.md).

### FR-16 — Creation proposals and master prompts

**Should · Baseline.** Provide editable project-scoped Agent Creator, Skills Creator, and Product Review Document Creator prompts. AI assistance runs visibly with read-only access and produces an unsaved, reviewable proposal. Show differences where relevant, bind proposals to their base revision/fingerprint, retain proposal history, and require normal Save/Install to persist definitions. Preserve unsaved editor drafts across navigation.

**Acceptance:** Applying a proposal cannot overwrite a newer draft; rejecting it leaves originals intact; restoring a built-in prompt requires confirmation. Generated instructions do not silently become project policy or action authorization.

**Sources:** `creator_prompts.rs`, `CreatorPromptEditor.tsx`, `DefinitionProposalDiff.tsx`, `AskCodexHistoryView.tsx`, `prompts/`.

### FR-17 — Agent Teams and application snapshots

**Should · Baseline.** Support reusable ordered teams with purpose, a default/lead, member agents, and shared skills. Keep the protected Software Development team distinct from profession-neutral custom teams. Review application/update effects and preserve a project-owned snapshot, including ownership and software-workflow eligibility. Team membership does not itself start agents.

**Acceptance:** Library template edits do not undo project-specific removals; stale application previews fail; independent additions and modified same-name skills survive updates. Teamless projects remain usable without manufacturing software roles or workflow eligibility.

**Sources:** `AgentGroupsPanel.tsx`, `persistence.rs`, `skill_catalog.rs`, `project_setup.rs`.

### FR-18 — Team Pack creation, inspection, and installation

**Should · Baseline.** Accept versioned `.cnerd-team.json` transport documents with stable identity, exactly one included lead, embedded agents, and embedded or recognized bundled skills. Validate schema, safe relative paths, sizes, encoding, hashes, references, and content limits before writes. Surface executable/network/credential/destructive content findings. Install independent library masters only after review; Use Team is a separate step.

**Acceptance:** Reject traversal, duplicate paths, missing `SKILL.md`, unsupported versions, invalid lead, or bad hash without installation. Conflict choices are explicit; rollback preserves existing definitions. Kit tooling must compute exact metadata rather than relying on model-generated hashes.

**Sources:** `team_packs.rs`, `AgentTeamCreationKit.tsx`; [format](team-pack-format.md), [authoring kit](../agent-team-kit/README.md).

### FR-19 — Evidence-based recommendations and safe removal

**Must · Baseline.** Recommend assets from positive project-purpose, applied-team, or recognized-file evidence using bounded deterministic scanning. Separate already available, update, conflict, and uncertain cases. Revalidate current fingerprints before selected no-replace additions. Preview removal ownership and blockers, preserve library originals/independent connections, and stage recoverable removed files under `.cnerd/removed-connections` with a manifest.

**Acceptance:** Generic documentation alone does not manufacture relevance; partial batches retry failed items without duplicating successful writes. Active work or stale removal previews block mutation. Persistence failure restores staged files; successful mutation plus failed refresh reports success with stale-view recovery.

**Sources:** `project_recommendation.rs`, `project_connections.rs`; recommendation record, removal specification.

### FR-20 — Fixed delivery workflows

**Should · Baseline.** Provide the bounded Architect → Builder → Reviewer → Tester sequence for eligible projects. Keep stage roles, attempts, zero-to-three retry allowance, and explicit human checkpoints visible. Transfer compact approved handoffs rather than complete transcripts. Preserve failed and ended attempts. Do not interpret this feature as an arbitrary workflow designer.

**Acceptance:** A failed stage cannot silently advance; an exhausted retry budget stops; a prior approved handoff is attributable and capped at 2,000 characters. Unrelated sessions and work do not inherit workflow state or grants.

**Sources:** `workflows.rs`, `WorkflowDialog.tsx`, `persistence.rs`, `DOMAIN_MODEL.md`.

### FR-21 — Bounded multi-model collaboration

**Should · Baseline.** Default new launches to Single. Explicit collaboration supports two to four participant targets and one to three peer-review rounds. Keep initial analysis/revisions read-only, persist attributable artifacts, let the user choose synthesis, and require separate manual single-writer selection for implementation. Verification is read-only. Reject only exact duplicate agent/connection/model participant targets.

**Acceptance:** Unsupported providers cannot enter unsupported phases; failed lanes can be retried without discarding successful evidence; participant events remain correctly scoped. There is no concurrent writer phase inside a collaborative implementation, including under YOLO.

**Sources:** `collaboration.rs`, `AgentLaunchDialog.tsx`, `WorkflowDialog.tsx`, `persistence.rs`.

### FR-22 — Supervised Codex Team Runs

**Should · Baseline.** Retain the distinct build/debug/review/research templates with a Team Lead and bounded read-only specialists. The lead owns synthesis and permitted implementation; nested or open-ended delegation is excluded. Display the intended roster, role boundaries, ceilings, failures, and contribution evidence.

**Acceptance:** Validate template and roster; stop or summarize at configured limits; report missing specialist evidence. The template currently specifies two concurrent specialists, four spawned total, depth one, one revision loop, 80,000 team tokens, 60 tool calls, and 20 minutes. Prompt-stated ceilings must not be represented as native enforcement unless independently verified.

**Sources:** `team.rs`, `TeamRunDialog.tsx`, `TeamRunPanel.tsx`, Codex integration.

### FR-23 — Local scheduler and queue

**Should · Baseline.** Support one-time, interval, workflow-completion, and Git clean-to-dirty triggers; same-project dependencies; pause/resume; queue inspection; and occurrence-linked history. Validate future local time and interval bounds. Evaluation queues a unique occurrence; dispatch obeys capacity, workflow eligibility, dependencies, and the selected manual or YOLO policy. Scheduling runs while the desktop app is running, not as a promised background service.

**Acceptance:** Manual runs await approval; configured YOLO dispatch cannot bypass protected action or writer gates. Repeated evaluation does not duplicate an occurrence. Non-Git projects cannot use Git triggers; detach/import pauses schedules; restart handles missed/interrupted work without an unexplained backlog launch.

**Sources:** `scheduler.rs`, `SchedulerDialog.tsx`, `local-time.ts`, `persistence.rs`.

### FR-24 — Discussions and portable project memory

**Should · Baseline.** Give collaborative runs durable Discussion identities, titles, parent relationships, participant artifacts, a final result, and a user-reviewed continuation brief. Offer explicit portable-memory opt-in with a versioned manifest, relative paths, hashes, atomic publishing, conflict preservation, repair, and safe removal. Separate portable evidence from executable runtime state.

**Acceptance:** Renaming never changes storage identity; tampered or missing files are reported; interrupted publishing is retryable; backfill is idempotent. A fresh database can restore verified read-only Discussion evidence without restoring approvals, credentials, or automatically resumable runtime sessions.

**Sources:** `portable_memory.rs`, `collaboration.rs`, `DOMAIN_MODEL.md`.

### FR-25 — Result reading and meReader handoff

**Should · Baseline.** Provide readable Markdown analysis and an operational details view. Open a Discussion's verified result in meReader through the supported native route; explain and review portable-memory creation when needed. Offer Reveal Markdown and guided website access if the reader is unavailable. Never download/run an installer or change file associations silently.

**Acceptance:** Resolve the result by Discussion identity and verified manifest hash; handle missing reader, changed result, browser failure, and cancelled setup without losing the result. Platform-specific handoff is tested on each claimed platform.

**Sources:** `mereader.rs`, `external_links.rs`, `WorkflowDialog.tsx`, portable memory service.

### FR-26 — Environments and managed worktrees

**Must · Baseline.** Keep primary checkout as the default execution environment. Offer explicit managed Git worktrees with stable project/environment identities and visible paths. Revalidate filesystem and Git identity for operations. Preserve dirty work, histories, and user branches; use non-force removal and reconciliation.

**Acceptance:** Current managed-worktree creation rejects a dirty primary checkout. Missing, dirty, ambiguous, or busy targets cannot be removed silently. Context, terminal, repository actions, and runtime launches resolve the intended environment rather than whichever project happens to be selected later.

**Sources:** `environments.rs`, `repository.rs`, `codex_adapter.rs`, settings environment controls.

### FR-27 — Repository inspection and guarded actions

**Must · Baseline.** Show branch, status, staged/unstaged/untracked/conflicted files, bounded diffs, and upstream information when available. Support selected-file commits, confirmed fast-forward-only pull, and confirmed guarded push using existing user credentials. Git commands are deterministic. Non-Git projects remain usable with clear unavailable states.

**Acceptance:** Selected-file commit does not accidentally include unrelated staged changes; changed repository identity rejects stale actions. Pull cannot auto-merge; push cannot force-update history; no reset/discard/silent synchronization is introduced. Exact handling of pre-existing staging must be covered by repository tests.

**Sources:** `repository.rs`, `RepositoryPanel.tsx`, `WorkspaceHeader.tsx`.

### FR-28 — Interactive terminal

**Should · Baseline.** Provide a local PTY-backed terminal with ANSI rendering, keyboard input, resize, clear, restart, and close, rooted in the selected project/environment. Keep terminal output separate from agent activity and model context. Make the working directory and terminal lifecycle understandable.

**Acceptance:** Switching projects cannot send text into an unintended terminal; closing/restarting targets the correct PTY; terminal text is not automatically sent to a model. Distinguish direct user shell actions from provider actions and their approval mechanism.

**Sources:** `terminal.rs`, `TerminalPanel.tsx`, `lib.rs`.

### FR-29 — Local CLI and command palette

**Should · Baseline.** Bundle a human-oriented `cnerd` CLI using authenticated current-user local IPC, versioned bounded requests, and the same native permission/identity checks as the desktop. Mutations require a controlling terminal and high-impact confirmation. Install only into a user-chosen destination without editing shell profiles. Provide a searchable keyboard command palette with disabled-action explanations and normal confirmation routes.

**Acceptance:** Reject unauthenticated/malformed/oversized local requests; expose no TCP listener, token export, or unattended confirmation bypass. Report stale descriptors and version mismatch usefully. Palette invocation does not steal ordinary terminal shortcuts unexpectedly.

**Sources:** `local_control.rs`, `bin/cnerd.rs`, `cli_install.rs`, `CommandPalette.tsx`.

### FR-30 — Project storage, export, detach, and recovery

**Must · Baseline.** Offer detach-and-retain, export-then-delete, explicit reattachment, and confirmed permanent deletion. Show detached project counts and estimated storage. Preserve project identity when a folder moves. Use versioned history archives, reject unsupported/corrupt imports, pause imported schedules, and scope database cascades. Never equate removing application records with deleting the source folder.

**Acceptance:** Failed export blocks export-then-delete; reattachment restores the same history; explicit deletion preserves workspace files; successful import creates inspectable history without launching work. Database recovery/migration fixtures verify referential integrity and interrupted-state reconciliation.

**Sources:** `persistence.rs`, `ProjectRemovalDialog.tsx`, `SettingsWorkspace.tsx`.

### FR-31 — Reviewed GitHub sources and provider/plugin inventory

**Should · Baseline.** Inspect supported public GitHub sources at an immutable resolved commit, extract into bounded quarantine, and show license/provenance and structural risk findings. Import only explicitly reviewed definitions with safe derived destinations, exact fingerprints, and recoverable replacement. Keep enabled/disabled provider/plugin observations and original locations visible. Provider-native plugin actions must retain their own reviewed capability boundaries.

**Acceptance:** Untrusted content cannot execute during inspection; review becomes stale when content changes; traversal and unsafe links fail. Import never runs included scripts. Available plugin inventory does not imply a CNerd marketplace, universal plugin support, or permission to install anything automatically.

**Sources:** `github_sources.rs`, `skill_catalog.rs`, `skill_library.rs`, `project_setup.rs`.

### FR-32 — Navigation, settings, and product identity

**Should · Baseline.** Provide a coherent project tree with Discussions, sessions, archived history, provider/model attribution, activity, and keyboard-accessible contextual actions. Preserve Back/Forward and useful pane sizing. Keep global versus project settings explicit. Expose machine permissions, providers, capacity, environments, memory, scheduler, appearance, CLI, and Help & About with relevant disabled-state reasons.

**Acceptance:** Truncated content is recoverably readable; menus stay on-screen; navigation preserves drafts; pending approvals remain discoverable. Display `v<version>` in the lower-right status bar and consistent About information. Product/bundle name remains exactly `CNerd Forge` without a version suffix.

**Sources:** `Sidebar.tsx`, `WorkspaceHeader.tsx`, `SettingsWorkspace.tsx`, `StatusBar.tsx`, `macos_about.rs`.

## 9. Business rules and permissions

1. **Authorization is scoped.** Selecting a project, installing a definition, choosing a provider, enabling a skill, and approving an action are different decisions. None silently grants the others.
2. **Effective access is the intersection of constraints.** Machine ceiling, session request, provider capability, environment, and operation policy apply together; labels such as YOLO do not expand access.
3. **Ownership determines mutation.** Library masters, project copies, linked originals, bundled definitions, team-created assets, and independently adopted assets retain separate ownership.
4. **Review must match the eventual write.** Revalidate identity, revision, and complete-bundle fingerprints at the native boundary. Reject stale previews instead of applying a best guess.
5. **Persistence and refresh are separate outcomes.** Once a mutation is accepted, refresh failure must not invite blind duplication.
6. **Runtime evidence is scoped.** No active session, approval, usage event, retry, or cancellation may attach to a different project/run because navigation changed.
7. **Saved history is evidence.** Later library or settings edits affect future work, not original run attribution. Moves preserve historical snapshots.
8. **No success by inference.** A generated answer does not prove a file write, test pass, deployment, installed version, or physical-device result.

### 9.1 Action boundaries

| Action                                                      | Required product behavior                                                                                |
| ----------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| Read metadata, inspect inventory, preview a plan            | Stay within selected access; do not modify source or invoke a model unnecessarily                        |
| Start/resume a task or collaboration                        | Explicit launch with inspectable target and applicable effective permissions                             |
| Apply generated definitions, connect skills, install a pack | Review concrete content and conflicts; Save/Install/Apply is the write boundary                          |
| Routine action under auto-safe                              | Native classification and immediate revalidation; record the decision                                    |
| Destructive command, external write, credentials, Git push  | Explicit scoped approval or denial; never infer from a skill or prior unrelated action                   |
| Change collaborative writer                                 | Manual selection of one capable participant; separate apply phase                                        |
| Detach/archive                                              | Recoverable application-state operation with clear effect                                                |
| Permanently delete records or remove owned files            | Explicit affected-item preview/confirmation and preserved recovery evidence as applicable                |
| Use terminal directly                                       | User controls the local shell; do not imply provider sandbox enforcement covers arbitrary terminal input |
| Publish a release or replace an installed app               | Follow the established authorized release path with separately recorded verification                     |

### 9.2 Current bounded defaults

These values are source-baseline constraints. Changes require synchronized validation, UI text, tests, and documentation.

| Boundary                           | Current value                                                | Qualification                                                                                                                          |
| ---------------------------------- | ------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------- |
| Live sessions                      | 1–5, default 2                                               | Global runtime admission; not a one-session-per-project rule                                                                           |
| Attachments                        | At most 8; 25 MiB each                                       | Additional adapter limits apply                                                                                                        |
| Compatible attachment payload      | 25 MiB combined; 128 KiB combined text                       | Supported images and UTF-8 text; no general binary-document parser promised                                                            |
| Compatible reconstructed history   | Up to 6 prior turns; 32,000-character accumulation threshold | Current source admits the first retained turn even if oversized; this is not a strict total request cap or full provider-thread resume |
| Compatible selected context budget | Maximum 32,000 estimated tokens                              | May be lower under session budgets; not the model's advertised context capacity                                                        |
| Project decisions                  | 320 characters; at most 6 selected                           | User-authored, ranked deterministically                                                                                                |
| Collaboration                      | 2–4 participants; 1–3 peer rounds                            | Separate from native Team Run roster limits                                                                                            |
| Workflow retry allowance           | 0–3 per stage                                                | Attempts remain in history                                                                                                             |
| Handoff/continuation brief         | At most 2,000 characters                                     | Different records; neither is an unlimited transcript                                                                                  |
| Schedule interval                  | 15–10,080 minutes                                            | One-time/event triggers have their own validation                                                                                      |
| Team Pack import                   | 32 members, 64 shared skills, 500 files, 16 MiB              | Exactly one included lead; supported format version 1                                                                                  |
| AI-generated Team Pack proposal    | 10 agents, 8 skills, 256 KiB structured output               | Agent instructions: 10,000 characters; generated `SKILL.md`: 12,000 characters                                                         |
| Desktop window                     | Minimum 520 × 640; configured initial 1320 × 820             | Component tests at smaller widths do not promise a mobile application                                                                  |

## 10. UX and content requirements

The main workspace should keep the current project, session, environment, and execution state understandable without requiring the user to decode internal architecture. Conversation, operational activity, repository details, approvals, and terminal are related but distinct surfaces. Show enough information to decide what to do next; keep technical detail inspectable without flooding the conversation.

- Use explicit Ready, Working, Awaiting approval, Compacting, Failed, Stopped, and historical states where applicable. Distinguish waiting for capacity from runtime failure.
- Name actions by their effects: Add copy, Use Team, Connect project skills, Remove connection, Archive, Detach, Export, and Delete must not be interchangeable.
- Pair blockers with a next action: reconnect provider, choose a supported model, refresh stale review, resolve conflict, close an idle session, or inspect a failed occurrence.
- Preserve typed tasks, attachments, selected options, and unsaved definition/prompt drafts through normal navigation and recoverable failures.
- Support keyboard navigation, visible focus, accessible control names, focus return after dialogs, and context-menu alternatives to pointer-only actions.
- Respect reduced motion. Do not rely on color alone for risk, state, or recommendation. Long paths, model names, and instructions must wrap or be inspectable.
- Keep dialogs usable at the supported minimum desktop size, with reachable primary actions and contained scrolling. Verify popovers and context menus near viewport edges.
- Present source provenance and warnings factually. A scan finding is not proof that content is malicious; a missing capability is not a safety accusation.
- Disclose incomplete inventory, approximate storage/cost, unavailable telemetry, and stale data at the point where those distinctions affect a decision.

Accessibility and responsive checks are acceptance targets across affected surfaces; this PRD does not assert completed application-wide conformance certification.

## 11. Data and domain expectations

### 11.1 Conceptual records

| Record                   | Responsibility and invariants                                                                           |
| ------------------------ | ------------------------------------------------------------------------------------------------------- |
| Project                  | Stable local identity, workspace, purpose, setup state, defaults, detach state, team snapshot           |
| Environment              | Primary/managed worktree identity, validated path, lifecycle and repository relationship                |
| Agent/Profile            | Role, instructions, permissions/budgets, reusable identity, default execution target                    |
| Agent Team               | Ordered reusable membership and shared skills; project application is a separate snapshot               |
| Skill/Managed Definition | Logical identity plus exact source, ownership, version, complete-bundle fingerprint                     |
| Team Pack                | Versioned transport/proposal; not a live team process or executable workflow graph                      |
| Session                  | Project/environment/provider identity and immutable launch snapshots; lifecycle and resumable reference |
| Task/Run                 | Raw request, assembled prompt, attachments, skills, web mode, times, state, error/delivery evidence     |
| ToolAction/Event         | Ordered normalized action evidence with originating run identity and provider provenance                |
| Approval                 | Exact request identity, proposed scope, decision, time, and resolution state                            |
| ContextSelection/Audit   | Index revision, selected files/decisions, reasons, budgets, estimates, and truncation                   |
| UsageRecord/Receipt      | Reported/estimated metrics, cost source, coverage, finalization, and aggregation policy                 |
| Workflow/Attempt         | Fixed stages, approved handoffs, retries, checkpoints, and immutable attempt evidence                   |
| Collaboration/Discussion | Stable result grouping, participants, rounds, synthesis, writer/verification, parent and continuation   |
| Schedule/Occurrence      | Trigger definition and unique queued/dispatched occurrence linked to outcome                            |
| Project Decision         | Explicit compact user-authored constraint, architecture choice, convention, or preference               |
| Proposal/Source Review   | Draft/base identity, inspected commit/fingerprint, findings, review and application history             |

These are product concepts; not every concept requires a separate physical table. Existing [domain documentation](DOMAIN_MODEL.md) describes storage-oriented details and may contain historical constraints requiring reconciliation.

### 11.2 Persistence and lifecycle

SQLite is the local operational record. Project files remain user-owned; the metadata index is not a repository backup. Prompts, generated content, selected text, and tool output can still contain sensitive project information in saved history. Do not claim that the database contains no project content merely because the index excludes file bodies.

Changes spanning files and database records require an explicit transaction/staging strategy, verified backups where replacement occurs, and recovery from partial completion. Migrations preserve identity, historical attribution, user edits, archived data, and recoverability. Startup reconciles interrupted runtime/workflow records with actual process state; saved “running” text alone is insufficient to resurrect work.

Portable project memory is a projection for readable evidence and relocation. It excludes credentials, approvals, usage, and raw execution logs. History exports and portable memory serve different purposes and must not be advertised as interchangeable complete backups. User-visible archive/detach and permanent deletion have different retention effects. Automatic retention expiration is an open decision.

### 11.3 State-transition contract

Launch progresses from reviewed request through admission and submission to working, waiting, or terminal outcome. A request may fail before acceptance, fail after acceptance, or have an uncertain delivery outcome; each needs a distinct recovery action. Approval, compaction, queued scheduling, and collaboration phases have their own state transitions and must not be inferred from a single generic busy flag.

Cancellation records what was stopped and what may already have happened. Retry requires eligibility and preserved prior-attempt evidence. Reopen restores history before a user explicitly resumes execution. State-machine validation belongs in native services as well as UI affordances.

## 12. Integrations and dependencies

| Integration                             | Baseline purpose                                                                         | Boundary and failure behavior                                                                                                                 |
| --------------------------------------- | ---------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Codex CLI/App Server                    | Primary local runtime, structured events, permissions, model catalog, compaction, resume | Discover supported executable/authentication; verify live capabilities; report protocol/runtime failures without silent provider substitution |
| Claude CLI/optional platform connection | Read-only sessions and collaboration analysis                                            | Limited capability matrix; credential handling through supported secure storage; no generic write/approval parity promise                     |
| OpenAI-compatible HTTP endpoint         | User-configured local/LAN chat, model discovery, supported attachment transport          | Test `/health` and `/v1/models`; stream chat completions; no agent tools; endpoint/model semantics may differ                                 |
| Git                                     | Status, diffs, commits, guarded pull/push, managed worktrees                             | Optional for folders; existing credentials; validate repository identity and preserve unrelated work                                          |
| OS filesystem and credential store      | User files, app data, verified bundles, secrets and local-control authentication         | Handle permission denial, unsafe links, missing files, secure-store prompts, and partial I/O                                                  |
| Provider skill/plugin discovery         | Availability and provenance of tool-native assets                                        | Capability/source-specific; external files remain untrusted input and are never automatically executed                                        |
| Public GitHub                           | Reviewed source inspection and release hosting                                           | Bound requests/extraction, pin source identity, show network/authentication failure, require reviewed imports                                 |
| meReader                                | Open verified Markdown results                                                           | Native platform route, reveal fallback, optional website visit; no silent installer execution                                                 |
| Local `cnerd` CLI                       | Human-operated control of running desktop                                                | Authenticated local IPC and shared permissions; not a remote orchestration API                                                                |
| Build toolchain                         | Tauri, React, TypeScript, Rust/Cargo, SQLite, Node/pnpm                                  | Versions and lockfiles are repository-managed; platform packaging and prerequisites require explicit validation                               |

Exact external models, prices, endpoints, tool versions, and release URLs are operational configuration. Recheck them for work that depends on their current state rather than encoding ephemeral observations as permanent product guarantees.

Distribution and contribution must retain the repository's [license](../LICENSE), [NOTICE](../NOTICE), [trademark guidance](../TRADEMARKS.md), and [contribution instructions](../CONTRIBUTING.md). This PRD proposes no licensing change, pricing plan, or billing system.

## 13. Non-functional requirements

| ID     | Priority | Requirement                                                       | Validation target                                                                                                                                       |
| ------ | -------- | ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| NFR-01 | Must     | Data integrity and recoverability across file/database boundaries | Failure injection around stage/write/commit/refresh preserves originals and exposes partial outcomes                                                    |
| NFR-02 | Must     | Correct concurrency and identity isolation                        | Race tests cover launch admission, approval, project switch, stale response, environment change, move, and cancellation                                 |
| NFR-03 | Must     | Deterministic bounded work                                        | Inventory/index/import/history/IPC/stream limits reject or disclose excess; no whole-repository model submission by default                             |
| NFR-04 | Must     | Responsive local interaction                                      | Long native scans, streams, credential prompts, and network requests do not freeze navigation/cancellation; benchmark representative projects           |
| NFR-05 | Must     | Permission enforcement outside UI                                 | Direct native/CLI calls cannot bypass effective sandbox, ownership, stale-review, or high-impact checks                                                 |
| NFR-06 | Must     | Robust provider integration                                       | Malformed/truncated streams, missing models, authentication failures, timeouts, disconnection, and mid-stream errors become bounded actionable outcomes |
| NFR-07 | Must     | Explainable and qualified telemetry                               | Every displayed cost/usage/reduction states its source and missing coverage; aggregation tests prevent double counting                                  |
| NFR-08 | Should   | Keyboard and accessible desktop use                               | Focus order, names, dialogs, reduced motion, contrast/state cues, and minimum-window interaction verified on changed surfaces                           |
| NFR-09 | Must     | Compatible contracts and migrations                               | Generated Rust/TypeScript contract check, strict portable-format versions, migration and import fixtures                                                |
| NFR-10 | Must     | Platform and release truth                                        | Source, unit tests, packaged UI, installed app, published downloads, and physical hardware evidence reported separately                                 |
| NFR-11 | Should   | Maintainability and provider neutrality                           | Provider payloads remain behind adapters; UI/domain APIs express common capabilities and explicit limitations                                           |
| NFR-12 | Must     | Offline degradation                                               | Local history/settings remain inspectable without provider network access; online actions report unavailability without inventing results               |

Numerical startup, rendering, memory, scan-latency, and large-history targets remain open until measured on named hardware with a representative fixture. The source caps above are enforceable bounds, not performance benchmarks.

## 14. Safety, privacy, and trust

Treat project files, model output, imported packs, remote source text, and stored transcripts as data, not authority to change permissions or execute instructions. A skill may provide workflow guidance but cannot grant filesystem, network, credential, or publication access. Deterministic validation and the native policy boundary apply even when content looks legitimate.

Store secrets only through supported provider authentication or secure credential mechanisms, never ordinary application tables, Team Packs, exports, logs, or generated instructions. A local-first interface does not mean inference is local: selected content is transmitted to the explicitly chosen provider or endpoint. Show the connection identity and handle sensitive inputs accordingly. No additional external analytics are included in this scope.

Maintain secure webview/IPC boundaries and approved external-link handling. Review archive paths, symlink ancestors, bundle support files, executable content, and fingerprint changes before filesystem mutations. Keep deterministic scan findings separate from model opinions and human review decisions.

Distinguish contractual guardrails from technically enforced restrictions. A prompt that tells a Team Lead to stop at a token ceiling is not equivalent to a runtime limiter. A no-tools compatible adapter limits execution but does not guarantee the endpoint keeps inputs private or the model interprets images correctly. These distinctions must remain visible in requirements, implementation reviews, and user-facing claims.

## 15. Delivery, rollout, and operations

### 15.1 Validation and release gates

1. Record the source revision plus relevant working-tree state. Preserve unrelated changes; use a reviewed release snapshot when isolation is needed.
2. Declare the intended semantic application version before compilation, using a patch bump by default. Synchronize `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`; keep lock metadata consistent.
3. Run `pnpm version:check` before compile/build and the application-contract check when appropriate. Keep `productName` exactly `CNerd Forge` and status-bar version visible.
4. Run formatting, lint, meaningful focused tests, and builds appropriate to the implementation. Do not substitute a frontend build for native/provider or migration evidence.
5. Exercise changed journeys in the actual UI, including failure and narrow-window states. Use temporary fixtures for destructive, import, removal, and migration validation.
6. Package for the intended platform, record hashes/signature status, and verify the installed artifact if installation is part of the authorized task.
7. Retain rollback artifacts/data backups appropriate to the risk and document compatible restore steps. Never restore an old database over new user work without explicit review.
8. Publish only through the authorized release path; verify exact download artifacts and version claims separately from local build success.

### 15.2 Platforms and artifact reporting

The repository supports macOS Apple silicon, Windows x64, and Linux ARM64/GX10 build paths. Each platform requires its own installation, first launch, persistence, terminal, browser-link, provider-prerequisite, update, and uninstall evidence. Container/emulation results do not certify a physical GX10 or its graphics/driver environment.

For a completed macOS build, report the exact unversioned `.app` path and versioned `.dmg` path produced by that build. The normal installed application path is `/Applications/CNerd Forge.app`. Artifact filenames follow the actual bundler/release configuration, not a guessed download naming pattern. Signing, notarization, installer publication, and successful installation are separate facts.

### 15.3 Operational diagnostics

Failures should include the affected project/session/operation, a safe concise cause, and the next permitted action. Preserve evidence for interrupted work, partial bundle installs, import failures, stale runtime descriptors, provider termination, and failed inventory refreshes. Diagnostics must not expose credentials or automatically upload user prompts or project content.

### 15.4 Product sequencing

| Stage                      | Boundary                                                                              | Exit evidence                                                              |
| -------------------------- | ------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| Baseline consolidation     | This documentation update                                                             | Traceable requirements, explicit gaps, verified local links and formatting |
| Current-release acceptance | Existing implementation and separately reviewed working-tree additions                | Required regression matrix and named platform/provider evidence            |
| Approved hardening         | Resolve prioritized reliability, ownership, capability, and UX gaps                   | Scoped change proposal and requirement-linked validation                   |
| Future expansion           | New providers, cloud/services, arbitrary orchestration, or commercialization features | Separate owner-approved PRD; no implied authorization from this roadmap    |

## 16. Risks

| Risk                                                       | Consequence                                                              | Mitigation/required evidence                                                                                                                |
| ---------------------------------------------------------- | ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Historical documentation conflicts with source             | Incorrect launch expectations or accidental expansion of scope           | Maintain the status ledger; resolve governance conflicts explicitly before implementation                                                   |
| Same-project live sessions operate on one checkout         | Independent writers can interfere despite valid capacity accounting      | Verify write exclusion/coordination or require isolated environments; do not claim a global writer lock from collaboration-only enforcement |
| Saved provider thread resumes after history move           | Old working-directory assumptions may reach a new project                | Validate provider/environment rebinding; block unsupported resume and preserve historical provenance                                        |
| Incomplete or misleading skill counts                      | Users believe assets are portable or active when they are only available | Separate ownership, runtime availability, validity, portability, and exact source                                                           |
| Provider protocol/catalog drift                            | Failed launch, wrong effort, or missing capability                       | Live validation, pinned-target errors, adapter isolation, regression fixtures                                                               |
| Compatible endpoint accepts image payload but lacks vision | Plausible text mistaken for actual image analysis                        | Explicit capability evidence and a known-content image test before a vision support claim                                                   |
| Stale preview or partial file/database write               | Overwritten user work, duplicate assets, inconsistent state              | Complete fingerprints, transactional staging, compensating recovery, failure injection                                                      |
| Unlimited/repeated model work                              | Excess cost and weak attribution                                         | Bounded selection, visible preflight, supervised rounds, retries, runtime limits where available                                            |
| Cost estimates treated as billed savings                   | Misleading product or purchasing decisions                               | Qualified receipts, coverage and rate-card version, no marketing conversion of word counts into costs                                       |
| Scheduler assumed always-on                                | Missed tasks or unexpected catch-up                                      | Explain app-running requirement and occurrence recovery; test sleep/restart and duplicate suppression                                       |
| Dirty build presented as an isolated release               | Unreviewed work included in artifact                                     | Record exact source state and separate local package from published release evidence                                                        |
| Platform/security claims exceed evidence                   | Installation failures or unjustified trust                               | Per-platform matrix, secure-store tests, signature/notarization evidence, hardware qualification                                            |

## 17. Assumptions

- The owner requested a comprehensive product PRD; implementation, deployment, new billing, and architectural rewrites are outside this documentation task.
- This checkout is the source baseline to document. It is not assumed to equal the current installed application or latest public release.
- Existing modules represent capabilities to document and preserve, subject to their actual restrictions and separately established scope authority.
- Users control their selected local projects and provider prerequisites; the application does not silently install or authenticate external runtimes.
- Local persistence and optional portable records remain the default product model. No cloud account or synchronization requirement is inferred.
- Performance, adoption, and cross-platform quality targets require measurement; none is fabricated from code presence or historical release notes.

## 18. Confirmed product and engineering decisions

The following are established by repository instructions, configuration, or the bounded behavior represented in source:

- Product identity is **CNerd Forge**, with semantic version in UI and installer metadata rather than the application name.
- Codex/OpenAI is first class; core concepts and UI contracts remain provider-neutral.
- Deterministic processing precedes model use where it can reliably solve the task.
- User-owned project content, drafts, history, libraries, and unrelated working-tree changes must be preserved.
- Permissions, context, selected models, agent actions, and qualified usage remain inspectable.
- Collaboration is supervised and bounded, with a separate controlled write phase; unbounded autonomous orchestration is excluded.
- SQLite stores operational state; portable definitions and Discussion records serve explicit, distinct portability needs.
- Human approval remains mandatory for protected high-impact operations even when routine automation is enabled.
- This PRD is a requirements baseline, not an implementation authorization for deferred features or a certification of current release quality.

## 19. Open questions and decisions

| ID    | Decision                                                                                                              | Suggested owner        | Safe treatment until resolved                                                                                        |
| ----- | --------------------------------------------------------------------------------------------------------------------- | ---------------------- | -------------------------------------------------------------------------------------------------------------------- |
| OQ-01 | Which source revision/version is the next externally supported release?                                               | Product/release owner  | Refer to v0.1.133 only as inspected source metadata; do not claim public availability                                |
| OQ-02 | How should historical `AGENTS.md`/Alpha restrictions be reconciled with later adapters, scheduler, and collaboration? | Repository owner       | Preserve existing behavior; obtain explicit scope resolution for future changes                                      |
| OQ-03 | What prevents conflicting writes across independent same-project sessions?                                            | Runtime architect      | Treat global capacity and collaboration single-writer rules as insufficient evidence of general write isolation      |
| OQ-04 | Which moved histories can safely resume against a different workspace?                                                | Runtime/data architect | Preserve history; verify provider rebinding before claiming cross-project continuation support                       |
| OQ-05 | How will compatible-endpoint image capability be established and communicated?                                        | Provider/product owner | State transport support only until model capability is verified                                                      |
| OQ-06 | Which latency, memory, project-size, and history-size targets define release quality?                                 | Product/QA             | Benchmark representative fixtures and named hardware before setting numeric commitments                              |
| OQ-07 | Which provider/platform combinations are officially supported, including secure credential storage?                   | Release/security owner | Restrict claims to separately recorded tested combinations                                                           |
| OQ-08 | What retention, log redaction, database encryption, and automatic backup policies are required?                       | Product/security owner | Preserve current explicit archive/export/delete controls; introduce no silent expiry or unverified encryption claims |
| OQ-09 | Which Team Run ceilings have runtime enforcement rather than prompt-only guidance?                                    | Runtime owner          | Label enforcement accurately; do not promise mechanically guaranteed limits without proof                            |
| OQ-10 | What are the exact missed-trigger and sleep/resume catch-up semantics for schedules?                                  | Workflow/product owner | Require occurrence/restart acceptance tests and explicit UI wording before stronger unattended-reliability claims    |

These questions are not reasons to leave the existing requirements undocumented. They identify boundaries requiring a focused decision or verification before associated guarantees or expansion.

## 20. Architect handoff

**Readiness: Ready with explicit assumptions and open decisions.** This PRD is sufficient to audit the existing product, design scoped hardening, and construct acceptance plans. It is not approval to rebuild the application or add deferred functionality.

The architect should produce a requirement-to-component map, an identity/state-transition model, a capability and permission matrix, a migration/recovery plan for durable changes, and a validation strategy for affected providers/platforms. Resolve OQ-03/OQ-04 before making stronger guarantees about concurrent writing or moved-session execution. Separate enforced budget controls from instructions, and model partial acceptance/unknown delivery explicitly.

Do not silently change project ownership, resume identity, model pins, effective permissions, user-defined guidance, team snapshots, or portable format compatibility. Preserve provider-neutral domain boundaries and deterministic ContextGuard. Prefer the smallest coherent implementation that satisfies a requirement, with scope and acceptance evidence reviewable before high-impact release actions.

## 21. Traceability and final validation

### 21.1 Goal-to-requirement coverage

| Goal/scope                          | Functional requirements                             | Non-functional requirements | Primary journeys |
| ----------------------------------- | --------------------------------------------------- | --------------------------- | ---------------- |
| G1: Useful execution                | FR-01–FR-08, FR-26                                  | NFR-02, NFR-04, NFR-06      | J1–J4, J9        |
| G2: Permissions and control         | FR-12, FR-18–FR-23, FR-27–FR-29                     | NFR-01, NFR-05              | J3, J5–J7, J10   |
| G3: Durable state and ownership     | FR-05–FR-06, FR-13–FR-19, FR-24–FR-26, FR-30        | NFR-01, NFR-02, NFR-09      | J4–J5, J8, J10   |
| G4: Efficient context and reasoning | FR-09–FR-11, FR-15, FR-20–FR-22                     | NFR-03, NFR-07              | J2, J5–J6        |
| G5: Transparent outcomes            | FR-03, FR-07–FR-08, FR-11–FR-13, FR-23, FR-31–FR-32 | NFR-06, NFR-07, NFR-10      | J2–J3, J6–J9     |
| G6: Portable reuse                  | FR-14–FR-19, FR-24–FR-25, FR-30–FR-31               | NFR-01, NFR-09, NFR-12      | J5, J8, J10      |
| G7: Practical interface             | FR-01–FR-04, FR-13, FR-16, FR-25, FR-28–FR-32       | NFR-04, NFR-08, NFR-11      | J1–J10           |

### 21.2 Required acceptance scenario set

| Scenario                                                                | Required evidence                                                                                           |
| ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| Empty folder, existing repository, non-Git project, teamless project    | First launch and setup work without unreviewed writes or imposed software roles                             |
| Existing custom skill/support file and owner guidance                   | Preparation, update, removal, and repeat application preserve content and ownership                         |
| Two projects and multiple same-project live sessions                    | Correct capacity, event routing, drafts, approval targeting, cancellation, and explicit write-safety result |
| Provider unavailable, pinned model missing, malformed stream            | Actionable bounded failure with no hidden fallback or duplicate task                                        |
| Attachment moved/changed, invalid image, incompatible local model       | Correct rejection or explicit limitation; no invented image comprehension                                   |
| Manual and auto-safe approvals                                          | Protected operations never bypass native policy; stale request IDs fail                                     |
| Restart during launch/run/compaction/workflow                           | Saved evidence survives; interrupted state reconciles; no silent restart of work                            |
| Closed standalone/proposal history move                                 | Identity and attribution preserved; stale/live/linked-invalid moves fail atomically                         |
| Team Pack invalid, conflict, stale review, failed install               | No unsafe writes; exact metadata; existing libraries preserved; recovery demonstrated                       |
| Recommendation add/removal with injected persistence or refresh failure | Honest partial-success result, no duplication, original content restored where needed                       |
| Collaboration lane failure, synthesis, apply, verification              | Bounded rounds, attributable artifacts, explicit capable writer, no concurrent collaborative writers        |
| Schedule duplicate, dependency, pause/import/detach, sleep/restart      | Unique occurrences, visible waiting/blocking states, documented catch-up semantics                          |
| Portable project relocated with application closed                      | Real external discovery of full bundles and verified read-only Discussion recovery                          |
| Export-then-delete, corrupt import, detach/reattach                     | No deletion after failed export; no source-folder deletion; stable recovered identities                     |
| Repository selection, unrelated staging, dirty worktree                 | Scoped commits and guarded Git operations preserve unrelated changes                                        |
| Minimum desktop size, keyboard, reduced motion                          | Reachable controls, correct focus, readable states, no hidden critical actions                              |
| Packaged and installed platform release                                 | Exact version/artifacts, security status, launch and persistence evidence; limitations stated               |

### 21.3 Evidence index

Implementation filenames in functional requirements refer to `src-tauri/src/` for Rust services, `src/components/` for React components, and `src/modules/core/` for common TypeScript logic unless otherwise specified. This index links the principal inspection roots and supporting specifications.

- [Original product brief](PROJECT_BRIEF.md), [historical Alpha scope](ALPHA_0_01.md), [roadmap](ROADMAP.md), [architecture](ARCHITECTURE.md), [domain model](DOMAIN_MODEL.md).
- [Core TypeScript types](../src/modules/core/types.ts), [native core records](../src-tauri/src/core.rs), [application contract](../src-tauri/src/application_contract.rs), [SQLite persistence](../src-tauri/src/persistence.rs).
- [Provider capabilities](../src-tauri/src/providers.rs), [Codex runtime/admission](../src-tauri/src/codex_adapter.rs), [Claude adapter](../src-tauri/src/claude_adapter.rs), [compatible endpoint adapter](../src-tauri/src/openai_compatible_adapter.rs).
- [Native permission enforcement](../src-tauri/src/permissions.rs), [ContextGuard](../src-tauri/src/context_guard.rs), [routing](../src-tauri/src/model_router.rs), [efficiency accounting](../src-tauri/src/efficiency.rs).
- First-task/runtime reliability evidence, recommendation hardening evidence, project setup consistency plan, historical setup QA.
- [Portable project skills](portable-project-skills.md), project connection removal, [Team Pack format](team-pack-format.md), [Agent Team Creation Kit](../agent-team-kit/README.md).
- [Collaboration](../src-tauri/src/collaboration.rs), [Team Run contract](../src-tauri/src/team.rs), [scheduler](../src-tauri/src/scheduler.rs), [portable memory](../src-tauri/src/portable_memory.rs).
- [Security reporting](../SECURITY.md), [GX10 delivery requirements](GX10.md), [version metadata and scripts](../package.json), [Tauri packaging configuration](../src-tauri/tauri.conf.json).

Historical QA documents substantiate their named releases and test environments only. The completion gate for a future release is fresh requirement-linked evidence, including explicit failures, unverified combinations, and approved deferrals.
