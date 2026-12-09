<!-- Initial module descriptions below are retained as architectural context. Current release behavior is summarized here. -->

# Architecture — Current implementation and retained initial direction

Current provider adapters are Codex App Server, Claude CLI and configured OpenAI-compatible HTTP. The generated contract preserves provider-neutral domain enums. Native Team Run launch is gated until enforceable aggregate restrictions exist; supervised Discussions and staged workflows remain separate. Runtime success requires durable history acknowledgement. Project archive validation precedes writes; export-and-delete is one native operation. SQLite schema version 1 wraps legacy upgrades in a transaction with verified online backups. Native QA is an explicit isolated compile feature that production identity/activation guards reject. See `docs/pre-release/` for actual validation and unverified delivery gates.

## App profiles (v0.1.152 source)

`app_profiles` freezes the selected native persistence root at process startup. Normal uses the legacy app-data directory; Test uses its `profiles/test` child. Profile selection is a versioned, atomic file in the legacy root. Native confirmation and restart preserve existing shutdown handling; provider launch reservations and terminal starts are excluded during switching. CLI and GUI resolve the same selected root, and Unix control endpoints shorten their filename when needed to fit macOS limits. Compiled native QA remains a distinct, non-switchable disposable boundary.

Frontend storage is resolved before mounting the app. Normal retains existing browser keys while Test and QA use distinct prefixes. The header and native window title expose active identity. Profiles own saved Forge data, not workspace filesystem or provider account isolation. No profile migration or private-data copying is implicit. See the scoped profile plan.

## High-level shape

```text
┌─────────────────────────────────────────────┐
│ Desktop UI — React / TypeScript             │
├─────────────────────────────────────────────┤
│ Application/Core Domain                     │
│ Projects • Tasks • Runs • Approvals         │
├─────────────────────────────────────────────┤
│ Runtime / Orchestrator boundary             │
├───────────────────┬─────────────────────────┤
│ ContextGuard      │ Tool / Permission layer │
├───────────────────┴─────────────────────────┤
│ Provider adapters                            │
│ Codex/OpenAI • Claude • compatible HTTP     │
├─────────────────────────────────────────────┤
│ Native services — Tauri / Rust / SQLite     │
└─────────────────────────────────────────────┘
```

## Alpha 0.01 modules

### desktop

Owns screens and user interaction.

### core

Provider-neutral domain types and state transitions.

### codex-adapter

Owns communication with supported Codex runtime/interface. Keep protocol translation isolated here.

### workspace

Selected project-folder path, workspace validation, optional Git metadata, file boundaries, and bounded project customization discovery.

### approvals

Tracks proposed actions and user decisions.

### persistence

SQLite repositories for projects, sessions/runs, messages, approvals, and lightweight telemetry.

### telemetry

Local-only structured metrics initially:

- task start/end;
- context size when available;
- model/runtime identifier when available;
- tool/action counts;
- retries;
- approval counts;
- elapsed time.

Do not build external analytics into Alpha 0.01.

## Smart model routing and efficiency accounting

`model_router` provides the deterministic safety policy and catalog resolution for provider-neutral Fast, Balanced, and Deep tiers. On the first Auto task, the Codex adapter uses a separate read-only routing thread and Luna/low structured output for one bounded high-level prompt review, then applies the deterministic Deep safety floor and persists the selection as the session routing lock. Manual selection bypasses automatic tier analysis. Every task still sends an explicit model and effort, and provider reroutes update the persisted decision through `routing.updated`.

`skill_router` builds a deterministic shortlist from enabled skills discovered by `skills/list`. The shortlist is visible and removable in the composer. The routing preflight may only remove weak candidates, never add an invisible skill. Manual `@skill-name` mentions remain authoritative. Persistence retains the raw prompt separately from the skill-augmented provider prompt and records the applied skill names on each run.

`efficiency` owns the release-versioned rate card and integer-micros calculations. Per-run accounting uses `thread/tokenUsage/updated.tokenUsage.last`; historical metadata with a recoverable `last` payload is backfilled, while unrecoverable cumulative-only records remain legacy and are excluded from totals. The local estimate separates provider-default routing effect from selected-model cache effect and applies cache-write and long-context pricing without floating-point currency.

The Codex adapter captures a bounded provider usage baseline before preflight/submission and refreshes after completion. Session snapshots combine the task and isolated routing thread estimates, so prompt analysis is not hidden from cost accounting. Aggregation uses one source per session: the provider total when present, otherwise finalized catalog run estimates. This includes provider-side compaction without adding it again from local runs. The UI receives provider-neutral `efficiency.updated` receipts and never parses Codex billing payloads.

## Alpha 0.02 ContextGuard foundation

ContextGuard is a deterministic Rust service behind the core domain boundary. It:

- lists tracked and unignored files through Git, or a bounded local tree when Git is unavailable;
- extracts bounded symbol names from supported text files;
- stores relative paths and metadata, never file contents;
- ranks paths and symbols from normalized task terms without a model call;
- persists the exact index revision and selection used by each run;
- selects at most six active, user-authored project decisions using category priority and task-term matches;
- provides Codex an advisory path manifest that does not change sandbox permissions.

The React UI receives provider-neutral context selections through Tauri commands. It does not read repository files or construct provider-native turn payloads.

Project decisions use a recoverable active/archive lifecycle in SQLite. The application does not infer decisions from conversations, source files, or provider output.

Project registration uses a recoverable attached/detached lifecycle in the same SQLite boundary. `projects.detached_at` removes a project from normal bootstrap results without deleting the parent row, so foreign-key-linked history remains intact and visible through a dedicated storage summary. Detachment atomically repairs the selected-project setting and pauses active schedules. Reattachment validates and canonicalizes the selected folder, rejects path ownership conflicts, updates the existing row, and preserves its ID.

Portable project-history export is an explicit, versioned JSON archive rather than an automatic file inside the repository. Import validates the format and destination, restores records under deferred foreign-key enforcement, preserves the archived project ID, and pauses schedules. Permanent deletion explicitly removes non-foreign-key Ask Codex history and project-keyed settings before cascading the project row, then compacts SQLite. Workspace files and global library masters remain outside that destructive boundary.

Conversation compression is a manual session operation behind the provider adapter. For Codex, the adapter sends the supported `thread/compact/start` request and translates `contextCompaction` item notifications into provider-neutral lifecycle events. Requested, running, completed, and failed records are stored separately from task runs so a checkpoint cannot mutate the audit history of the previous task. Task submission and session switching are blocked while compression is active.

## Alpha 0.03 project setup foundation

The workspace service accepts both Git repositories and ordinary readable folders. Git projects keep their branch and dirty/clean metadata; ordinary folders use the same provider runtime with a deterministic ContextGuard fallback that skips symbolic links and common generated directories.

Project customization discovery is a separate native service. It inventories nested `AGENTS.md`, supported Codex/Claude project agents, and shared/provider skill bundles with bounded previews and lightweight validation. Missing `SKILL.md` definitions remain visible for repair. Top-level skill links are identified as read-only global references and require a verified materialization step before project editing. Explicit create/edit actions validate provider formats, reject nested symbolic-link traversal, and create recoverable backups; discovery never executes scripts or stores preview contents in SQLite.

## Alpha 0.03 bounded agent profiles

Architect, Builder, Reviewer, and Tester are project-aware CNERD configuration for one ordinary Codex session. Custom agents live once as local CNERD Library masters, but project assignment creates a verified regular provider file by default. The project file is authoritative after creation: direct Codex or Claude use and CNERD both read it, outside edits are reflected at the next launch, and a changed library master only produces an update notice. Replacement is explicit and preserves a verified backup. Existing symbolic links remain supported and reconcile when Project Definitions is inspected; **Make portable** is the only automatic conversion path. Each agent carries bounded configuration: native sandbox mode, initial ContextGuard file/token caps, run duration, and tool-call limit. Ordinary profiles do not create subagents; an explicit Team Run may launch selected read-only specialists through Codex-native child threads with a bounded Team Lead contract.

The local CNERD Library is the only future synchronization boundary. A later GitHub-backed workflow may explicitly download or publish master-library changes, but project assignments must never push remote changes or overwrite either the project copy or library master implicitly.

SQLite stores protected project profiles, the central custom-agent catalog, and project-agent links. It snapshots every selected configuration into `agent_sessions`, so a master-agent edit changes only future sessions. The Codex adapter owns the provider-specific translation: it starts the thread with the snapshotted sandbox, adds the role contract to the task prompt, and interrupts the active turn when a run reaches its configured time or tool budget. Budget warnings pass through the same persisted, provider-neutral event history as other runtime warnings.

ContextGuard accepts the session's initial file and token caps, ranks locally as before, and persists the applied limits and whether they bounded the selection in the run audit. Valid project-owned Codex and Claude agent definitions are deterministically adapted into provider-bound runtime profiles. They are selectable for ordinary sessions and as read-only Team Run specialists, but are never started automatically.

## Alpha 0.07 editable Agents & Skills center

The React Agents & Skills center composes three existing boundaries rather than introducing an orchestration layer: the SQLite-backed central CNERD agent catalog with per-project attachment metadata, workspace-backed provider definitions, and deterministic skill-library inventory. The four delivery roles retain protected base contracts. Custom library agents are revisioned once in the catalog, while project copies are re-read and snapshotted into each new session.

## v0.1.57 Agent Teams and scoped skill catalogs

Agent Teams add a provider-neutral template layer above the global agent library and project-local definitions. SQLite owns the internal `AgentGroup` identity, ordered membership, default selection, revisioning, lifecycle, applied project snapshots, and provenance. The filesystem remains authoritative for copied agent and skill content. Application previews bind the current team revision, source revisions, and destination fingerprints; the apply command revalidates that fingerprint, stages verified regular copies by default, preserves existing user files and links, commits project state in one database transaction, and removes newly staged paths if persistence fails.

The built-in Software Development team is seeded deterministically and is immutable, duplicable, and capability-marked for the bounded delivery workflow and scheduler. Existing project rows are associated with this team in legacy skill mode during migration. New project inserts explicitly use setup-needed/group mode and do not call protected-profile seeding. Protected software profiles are created only by legacy migration, Software Development application/synchronization, or fixed delivery workflow preparation.

Skill discovery has two scopes. The app-owned Core root exposes the always-on CNERD skill set. Applied team skills use verified regular copies under the existing `.agents/skills` project paths. Legacy live links remain unchanged until the user explicitly chooses **Make portable**. Provider session snapshots merge Core and discovered project skills without registering unrelated profession-specific bundled skills.

Internal definition proposals and untrusted-source review use hidden, read-only system-helper profile snapshots rather than depending on a selectable project Builder or Reviewer. These sessions remain attributable in activity and history but cannot appear in the project agent picker.

## v0.1.80 portable collaborative Discussions

SQLite owns active collaboration execution, detailed events, approvals, usage, and resumable provider-session references. The portable-memory service is a separate projection boundary: it serializes only approved Project Decisions, lightweight Discussion metadata, analyzed-input provenance, participant analysis, final synthesis, and continuation briefs into workspace-relative, versioned records. It stages each generated file beside its destination, verifies SHA-256 content, renames atomically, and updates the indexes and manifest only after a Discussion bundle is durable.

The visible root is fixed at `CNERD Analysis/`; the hidden manifest is fixed at `.cnerd/project-memory.v1.json`. Inspection rejects traversal, absolute paths, symlinks, unsupported schemas, identity collisions, hashes that no longer match, and artifact paths outside their stable Discussion directory. External modifications become explicit conflicts. Repair first preserves the external bytes under a timestamped sibling name and never invokes a model.

Project selection loads only `DiscussionSummary` records. Full artifacts and timelines load when Review, Details, or an operational workflow view opens. Reattachment validates every referenced artifact before any project-folder mutation, then restores the record as historical read-only state with no resumable-session claim. ContextGuard excludes both generated roots; an earlier result can enter a new run only through a validated same-project parent Discussion and a user-confirmed launch.

Managed skills live once in the app-data global library. A project assignment creates a verified regular copy in the provider-compatible project path by default, which compatible models discover directly without CNERD. Existing symbolic links remain valid and can be explicitly materialized with **Make portable**. External scan folders remain reviewed import sources and are never silently linked.

AI editing is a proposal protocol, not a write-capable agent. The adapter starts one visible read-only Builder run, sends only the current draft and requested change, requires `turn/start.outputSchema`, and records `run_purpose = definition-proposal`. The proposal stores its base revision and draft fingerprint. Use mutates only React draft state; Save uses the ordinary validated persistence command.

Common Sense UI and Loopy are versioned application resources. At App Server startup, the Codex adapter registers their parent through `skills/extraRoots/set`, forces `skills/list`, and refuses startup if either bundle is missing. Sessions snapshot compact availability metadata; full instructions remain task-triggered through skill discovery instead of being injected into every prompt.

Portable copies use exact bytes, deterministic fingerprints, verified app-data backups, and atomic replacement. `.cnerd/sources.lock.json` is sorted, deterministic, and limited to portable provenance. Personal review decisions remain local.

## Alpha 0.08 reviewed public sources

The GitHub source adapter accepts only public HTTPS GitHub URLs and uses unauthenticated APIs. It resolves a user-editable ref to a commit SHA before downloading. Redirect policy allows only GitHub API, web, and codeload hosts. Response, timeout, redirect, archive-file, depth, and extracted-byte limits are enforced before definitions enter app-data quarantine.

ZIP extraction rejects path traversal, absolute paths, symlinks, devices, and unexpected roots. Discovery reuses the deterministic local-library parser, so generic nested `SKILL.md` bundles and supported provider agent files retain the same validation, fingerprint, namespace, and destination rules. Inspection never invokes downloaded content.

Deterministic findings cover structure, executable content, binaries, package/install hooks, destructive commands, network and environment access, and license ambiguity. Structural findings block. Other definitions require acknowledgement bound to the exact commit and fingerprint. Optional AI analysis starts one visible read-only Reviewer run with `run_purpose = source-review`, stores its findings in SQLite, and cannot change review state.

Import revalidates the quarantined fingerprint, copies source bytes to a backend-derived destination, backs up modified destinations, and records portable provenance. A provenance failure triggers rollback. Updates are user-requested inspections only; any new commit or fingerprint returns to Changed since review.

## Alpha 0.04 bounded delivery workflows

A delivery workflow is a provider-neutral, persisted state machine with one fixed graph: Architect → Builder → Reviewer → Tester. Each stage starts a new ordinary session with the matching project profile. Only one Codex App Server process remains live, and replacing an idle session closes it intentionally without marking its successful history as failed.

The workflow runtime never launches a stage automatically. A completed task becomes `awaiting_checkpoint`; the next stage remains blocked until the user approves a compact handoff of at most 2,000 characters. The next prompt is assembled deterministically from the workflow objective, the fixed role contract, and only that immediately preceding approved handoff. Provider output and full conversation history are not copied between stages.

SQLite stores workflows, ordered steps, every step attempt, linked session/run identifiers, retry counts, and checkpoint notes. Failed and cancelled runs consume an explicit retry only when the user prepares one, with a configured limit of zero to three retries per stage. Native Codex command and file-change approvals remain part of each linked task run; workflow checkpoints do not replace them.

## Alpha 0.05 local scheduler queue

The scheduler is a deterministic native service over SQLite, local time, persisted workflow state, and fresh Git status. It supports one future time, bounded recurring intervals, delivery-workflow completion, and Git clean-to-dirty edges. Evaluation runs while the desktop app is open, performs one catch-up occurrence instead of replaying every missed interval, and records each trigger reference uniquely.

A due Manual trigger creates a provider-neutral pending queue record and waits for a person to dispatch it. A due YOLO trigger may transactionally create the fixed Architect → Builder → Reviewer → Tester workflow while the app is running, but it cannot bypass workflow gates or protected native action approvals. The scheduler observes the linked workflow to record completed or ended history.

Optional dependencies reference another schedule in the same project and are satisfied only by a completed scheduled workflow run. Pausing is recoverable, one-time schedules close after their occurrence is queued, Git conditions rearm after a clean observation, and definitions/history are retained rather than destructively deleted. Arbitrary cron, background daemons, external events, network services, and unattended agent execution remain outside this foundation.

## Provider interface concept

The provider registry is deterministic and provider-neutral. It exposes stable adapter identity, implementation availability, runtime kind, setup boundary, and only the capabilities implemented in the current build. Projects may persist a default only when its adapter is available. Codex and Claude are enabled; other planned providers remain unavailable.

Web research is a provider-neutral, run-scoped policy with `disabled` and `live` modes. New and resumed Codex threads start with `web_search = "disabled"`; an opted-in task applies a supported thread configuration override immediately before `turn/start`, and every internal routing, proposal, and collaboration turn remains disabled. Claude processes receive `WebSearch` and `WebFetch` through their explicit tool allowlist only for opted-in runs. Neither adapter grants Bash or general shell networking. Provider search/open/result items normalize into research activity with bounded, scheme-validated source links.

```ts
interface AgentRuntimeProvider {
  id: string;
  capabilities(): ProviderCapabilities;
  startSession(input: StartSessionInput): Promise<AgentSession>;
  send(sessionId: string, input: AgentInput): AsyncIterable<AgentEvent>;
  cancel(sessionId: string): Promise<void>;
}
```

## Alpha 0.11 provider-neutral collaboration runtime

`AgentProfile` owns role instructions and a saved `AgentExecutionTarget`; a session snapshots both. The target contains provider, connection, Auto-or-pinned model policy, optional model ID, and optional reasoning effort. Launch overrides are written only to the session snapshot. Core UI and persistence do not consume Codex or Claude event shapes directly.

The runtime registry admits live sessions rather than unique projects. Multiple provider sessions may belong to one project; the default global capacity is two and collaboration orchestration queues participant chunks above the current limit. Session replay, resume, send, cancel, close, and connection/model discovery dispatch through the session's recorded provider.

Collaboration is a persisted Rust state machine. Each participant receives the same hashed input manifest and deterministic context snapshot, produces an isolated initial artifact, and receives the other current artifacts for bounded critique/revision rounds. The orchestrator persists normalized state plus raw provider evidence; providers never conduct an uncontrolled direct chat. A failed lane does not erase successful artifacts and can resume only its missing phases.

Analysis, peer review, synthesis, and verification force read-only sandboxes. Collaborative Implementation creates a fresh workspace-write session only after a manual writer selection, and the database accepts exactly one writer. Claude workspace writes remain disabled until a CNERD permission bridge can enforce the same approval contract as Codex.

Claude CLI execution uses `stream-json`, provider session IDs for resume, plan permission mode, and an explicit `Read,Glob,Grep` tool set. An opted-in web-research run temporarily extends that exact set with `WebSearch` and `WebFetch`; disabled runs retain the smaller set. Local Claude authentication stays owned by Claude CLI. Anthropic Platform keys use macOS Keychain and are passed only to the child process environment. Authentication and pinned-model failures stop preflight without target fallback.

Events should normalize to application-domain events such as:

- message.delta
- message.completed
- command.proposed
- command.started
- command.completed
- file.diff
- approval.required
- usage.updated
- routing.updated
- efficiency.updated
- research.started
- research.completed
- compression.started
- compression.completed
- compression.failed
- run.completed
- run.failed

Do not make the UI parse provider-native protocol objects.

## Authentication

Use supported authentication mechanisms only.

Do not scrape ChatGPT cookies, browser sessions, or private endpoints.

The Codex adapter should be designed so ChatGPT/Codex account-backed operation can be used where the supported Codex runtime permits it, while API-key-backed providers remain separate adapters/configurations where needed.

## Local-first

Alpha 0.01 should function without a CNERD cloud account.

Secrets must never be committed to the repository.
