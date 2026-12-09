# Initial Domain Model

These are conceptual types. Adjust during implementation only when concrete runtime requirements justify it.

## Project

- id
- name
- workspace_path
- created_at
- updated_at
- default_provider_id
- setup_state: setup-needed or ready
- primary_agent_group_id_optional
- applied_agent_group_revision_optional
- applied_agent_group_snapshot_optional
- skill_scope_mode: legacy or group
- detached_at_optional

A detached project is hidden from the active project list but remains a first-class, inspectable local record. Its sessions, runs, decisions, workflows, and usage stay attached to the same project ID. Detaching pauses active schedules. Reattachment updates the canonical workspace path and clears `detached_at`; it never imports or duplicates history.

Project removal has three explicit outcomes: retain as detached, export a versioned portable history archive and delete, or permanently delete without export. Permanent deletion removes project-scoped SQLite records only after a typed confirmation and never deletes the workspace folder. Shared CNERD Library masters remain global; only project links are removed.

Portable history archives contain durable project/session/run/audit/decision/workflow records and project-specific creator prompts. Derived context indexes, quarantined remote-source files, and shared global library masters are intentionally excluded. Imports require an unregistered workspace, preserve the archived project ID, and pause imported schedules before the project becomes active.

New projects persist before setup is complete. A setup-needed project receives a bounded deterministic team recommendation but does not apply it automatically. The user may apply an active Agent Team with an available default agent or continue in persistent teamless mode, which enables a regular Standard chat session without storing a synthetic agent. Existing projects migrate to the protected Software Development team in legacy skill mode.

## AgentGroup

- global stable id and unique slug
- name and purpose
- kind: builtin or custom
- state: draft, active, or archived
- monotonically increasing revision
- ordered AgentGroupAgent membership
- exactly one default active agent when active
- ordered AgentGroupSkill membership by stable catalog id
- software_delivery capability
- category, portable pack id, and semantic pack version metadata
- created_at and updated_at

An applied team is a reusable project starting point, not an autonomous orchestration graph. The project stores the applied revision and a compact snapshot. Custom teams may be archived while projects continue from their snapshots; only unused teams may be permanently deleted. The built-in Software Development team is protected but duplicable.

Portable Team Packs (`cnerd-agent-team-pack`, version 1) are transport/proposal documents. Installation turns embedded agents and shared skills into independent editable library masters, then creates normalized AgentGroup memberships; it never applies the team automatically. Packs are distinct from the future Team Engine workflow graph and do not add autonomous routing, artifacts, findings, gates, or Patent workflow execution.

## SkillCatalogEntry

- stable catalog id
- logical and display names
- description, version, and deterministic fingerprint
- source kind and verified source path
- Core flag
- state

CNERD Core contains Understand First and Operation Integrity and is registered separately from project toolkits. Common Sense UI and Loopy are assignable bundled entries. Managed custom skills use a stable `managed:<logical-name>` identity. Team skills are still materialized as verified project-local copies or links so provider adapters discover the same toolkit.

## Discussion and portable project memory

A Discussion is the durable user-facing identity of one collaborative run. It has a stable ID, editable 1–80 character title, objective, optional same-project parent Discussion, state, dates, participant summaries, optional final result, and an independently stored continuation brief of at most 2,000 characters. Renaming changes display metadata and Markdown headings but never its storage directory.

`project-memory.v1.json` is a strict portable projection, not an execution database. It contains stable project identity, active and archived explicit Project Decisions, Discussion relationships, relative artifact paths and hashes, participant provider/model attribution, and analyzed-input provenance. It excludes credentials, approvals, usage, raw tool events, and executable instructions. Restored participants and results are historical read-only records; only SQLite-backed live sessions are resumable.

## AgentSession

- id
- project_id
- provider_id
- provider_session_ref
- execution_target_snapshot: provider, connection, model policy/model, and effort
- workflow_run_id_optional
- workflow_participant_id_optional
- agent_profile_id_optional
- agent_profile_name_snapshot
- agent_profile_role_snapshot
- agent_profile_description_snapshot
- effective_agent_profile_instructions_snapshot
- available_skills_snapshot: exact name, version, fingerprint, and provenance
- sandbox_mode_snapshot
- context_file_limit_snapshot
- context_token_budget_snapshot
- run_seconds_snapshot
- tool_call_limit_snapshot
- state
- started_at
- ended_at

Profile fields are copied when a session starts. Historical session behavior does not change when a protected project profile or central library agent is edited later.

## AgentProfile

- id
- project_id
- role identity
- kind: builtin or custom
- state: active or archived
- protected base role/instructions for built-ins
- editable name, description, additional instructions, and revision
- fully editable instructions for custom profiles
- sandbox_mode: read-only or workspace-write
- context_file_limit
- context_token_budget
- run_seconds
- tool_call_limit
- is_default
- default_execution_target: provider, connection, model policy/model, and effort
- created_at
- updated_at

Project profiles configure bounded single-agent sessions. They are not autonomous workers. Built-in contracts remain protected and app-local. Custom agents live as editable local CNERD Library masters and are assigned as provider-compatible project copies by default. The copied file becomes authoritative and is re-read for future launches; library updates are advisory until explicitly installed. Legacy managed links remain an advanced relationship and can be converted only through **Make portable**. Valid project-owned Codex and Claude definitions are also exposed as provider-bound runtime profiles without being rewritten by CNERD.

## CollaborationRun

- project and workflow-template identity/revision
- objective and immutable context/input snapshots
- one to three peer-review rounds
- approval policy: manual or yolo
- current phase and recoverable state
- finalizer_participant_id_optional
- writer_participant_id_optional
- ordered participants and linked artifacts

## CollaborationParticipant

- participant and parent workflow identity
- snapshotted agent identity, role, revision, and execution target
- effective sandbox mode
- queued, working, ready, failed, or interrupted state
- linked provider session/current task run
- completed round count, timing, and error evidence

Two to four participants are allowed. The same agent may be reused across targets, while an exact agent/connection/model duplicate is rejected. Analysis participants are read-only. At most one manually selected participant may enter a separate workspace-write apply phase.

## WorkflowArtifact

- parent workflow and optional participant identity
- artifact kind and round
- content plus deterministic SHA-256
- source task-run identity and creation time

Initial results, revisions, final synthesis, implementation evidence, and verification evidence are append-only linked artifacts. Every artifact remains attributable to the snapshotted agent/provider/model that produced it.

## TaskRun

- id
- session_id
- prompt
- assembled_prompt_optional
- applied_skills
- skill_check_enabled
- web_research_mode: disabled or live
- attachments
- run_purpose: standard, definition-proposal, or source-review
- state
- started_at
- ended_at
- error_summary

## ManagedDefinition

- id
- kind: session-profile, provider-agent, or skill
- provider namespace
- scope: CNERD, project, local library, bundled, or remote quarantine
- optional file path
- deterministic fingerprint

This provider-neutral identity lets the UI manage definitions without leaking provider-specific structures into the domain layer.

## DefinitionProposal

- id and project_id
- target_kind and optional target_id
- base_revision_optional and draft_fingerprint
- proposed name, description, and instructions/text
- rationale and visible run_id
- state: proposed, used, or rejected

Applying a proposal changes only the unsaved editor draft. A stale draft fingerprint blocks application, and normal Save remains the persistence boundary.

## GitHubSourceInspection

- project_id and local inspection id
- canonical public repository URL
- requested ref and immutable resolved commit
- selected repository path
- repository license and commit-signature context
- quarantined definition inventory
- deterministic findings with severity and affected files
- per-item fingerprint, derived destination, project-copy state, and review state

Review state is local SQLite data and is bound to the resolved commit plus bundle fingerprint. Portable project provenance contains no personal trust decision or AI finding.

## DeliveryWorkflow

- id
- project_id
- name
- objective
- state: active, completed, or ended
- retry_limit: zero to three retries per stage
- created_at
- updated_at
- completed_at_optional
- ordered workflow steps

Only one workflow may be active for a project. Closed workflow records remain recoverable.

## WorkflowStep

- id
- workflow_id
- position
- role: architect, builder, reviewer, or tester
- fixed name and instructions
- state: blocked, ready, running, awaiting_checkpoint, completed, failed, or ended
- current_session_id_optional
- current_run_id_optional
- retry_count
- user_authored_handoff_note_optional
- started_at_optional
- completed_at_optional
- immutable attempt history

A step prompt may use only the workflow objective, its fixed instructions, and the immediately preceding approved handoff. A handoff is capped at 2,000 characters and never contains automatically copied provider output.

## WorkflowStepAttempt

- id
- step_id
- attempt_number
- session_id
- run_id
- state
- started_at
- ended_at_optional

## ScheduledWorkflow

- id
- project_id
- name
- delivery_workflow_objective
- retry_limit
- trigger_kind: once, interval, workflow_completed, or git_dirty
- scheduled_at_optional
- interval_minutes_optional: 15 through 10,080
- depends_on_schedule_id_optional
- state: active, paused, or completed
- next_run_at_optional
- last_evaluated_at_optional
- last_trigger_reference_optional
- last_git_condition
- last_error_optional
- created_at
- updated_at
- immutable scheduled run history

A schedule is a local trigger definition, not an agent. Evaluation may create one pending queue item for a unique occurrence but cannot create a delivery workflow or contact Codex.

## ScheduledWorkflowRun

- id
- schedule_id
- project_id
- state: pending, dispatched, completed, ended, or skipped
- trigger_kind
- unique_trigger_reference
- queued_at
- dispatched_at_optional
- linked_delivery_workflow_id_optional
- completed_at_optional
- status_note_optional

Dispatch is the human approval boundary. A pending run becomes a normal bounded delivery workflow only after explicit dispatch, and its later terminal state mirrors the linked workflow without changing that workflow's checkpoints or permissions.

## ConversationCompression

- id
- session_id
- trigger: manual
- state: requested, running, completed, or failed
- provider_item_ref_optional
- requested_at
- started_at_optional
- completed_at_optional
- error_summary_optional

Compression history belongs to a session and remains separate from task-run events.

## AgentEvent

- id
- run_id
- sequence
- type
- payload
- created_at

## Approval

- id
- run_id
- event_id
- action_type
- summary
- state
- requested_at
- resolved_at

## RoutingDecision

- run_id
- policy_version
- requested_override_optional
- recommended_tier and resolved_tier: economy, balanced, or deep
- resolved model and reasoning effort
- provider-default baseline model
- concise user-facing reasons
- catalog revision and routing-availability state
- provider reroute origin, destination, and reason when supplied
- created_at

The resolved decision is persisted once per run. Auto's first-task preflight is bounded by deterministic safety rules, and the resulting tier/model/effort is also persisted as the session routing lock. Provider-native catalog fields remain behind the runtime adapter.

## Prompt skill application

- raw prompt
- assembled provider prompt
- whether automatic skill checking was enabled
- zero to two applied skill names
- whether each visible suggestion was automatic or manually mentioned

Raw prompt history never depends on reconstructing the assembled provider instruction. Manual `@skill` references work even when automatic checking is disabled.

## EfficiencyReceipt

- scope: run, session, or project recorded lifetime
- input, cached input, cache-write input, output, reasoning output, and total tokens
- provider-estimated and catalog-calculated cost in integer USD micros
- routing savings, cache savings, and their non-overlapping headline total
- provider credit estimate when supplied
- source, rate-card version, finalization state, and update time
- covered and total run counts
- ContextGuard reduction percentage and potential tokens avoided for the run

Run accounting is trustworthy only when per-turn usage is recoverable. Legacy records remain visible but are excluded from sums. Session and Project cost use the latest provider thread total when available; catalog run costs are used only for sessions without a provider USD total. ContextGuard potential reduction is never included in monetary savings.

## UsageRecord

- id
- run_id
- input_tokens_optional
- output_tokens_optional
- cached_tokens_optional
- context_tokens_optional
- tool_calls
- metadata

## ContextIndex

- project_id
- revision
- indexed_at
- total_files
- total_bytes
- truncated
- files: relative path, language hint, size, lightweight symbols

The persisted index contains paths, sizes and lightweight symbols, rather than file bodies. Operational history separately stores prompts, assembled context, provider messages and tool output, which can include project content. Project archives export that scoped operational history; they exclude provider credentials and are not repository backups. Imported execution records are inactive.

## ProjectSetupInventory

- project_id
- scanned_at
- bounded project guidance files
- project-scoped custom agent definitions
- project-scoped skills and support-file counts
- validation warnings
- truncated flag

The inventory is generated on demand and is not persisted. File previews remain local to the desktop UI, are capped at 16 KB, and are never executed or automatically added to a model request.

Project setup inventory, local-library inventory, and remote-source inspection are distinct. A remote archive remains in app-data quarantine and only an explicitly reviewed item may cross into the project through a backend-derived destination.

## ProjectDecision

- id
- project_id
- category: constraint, architecture, convention, or preference
- summary
- state: active or archived
- created_at
- updated_at

Project decisions are explicitly user-authored, compact, local, and recoverable.

## ContextAudit

- id
- run_id
- project_id
- index_revision
- strategy
- selected_files_with_reasons
- selected_decisions_with_reasons
- candidate_and_selected_footprint
- estimated_selected_tokens
- applied_file_limit
- applied_token_budget
- budget_limited
- reduction_percent
- manifest
- created_at
