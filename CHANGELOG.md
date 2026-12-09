# CNerd Forge development history

Historical source milestones retained from the README. These entries describe development work at the time; they do not establish current installer availability, platform qualification, or public release approval.

See the [README](README.md) for current download routes and the [public-preview release draft](docs/releases/PUBLIC-PREVIEW-DRAFT.md) for launch preparation.

## v0.1.173 (source only, not yet published)

- Fix for a timing failure in the native self-test, seen on Windows CI. A finished run is recorded a moment before Forge is ready for the next message, and the test sometimes sent its next message, or closed the session, in that gap and was refused as busy. The test now retries only that refusal, for up to five seconds. The app itself is unchanged.

## v0.1.172 (Mac build notarized locally; Windows installer not built)

Simple workspace redesign on branch `feat/v0.1.172-simple-mode`. The AI drafting commands were checked against Codex CLI 0.174.0 with canned and one live reply; they have not been exercised end to end in a packaged app.

- Agents, Skills and Teams open as a full-width searchable card grid. Opening one shows the list and the editor as two panes that scroll separately, with the action buttons pinned at the bottom of the editor.
- Text boxes grow with their content and have an Expand button. Details and Model review sit above Instructions on an agent, and Model review sits above SKILL.md on a skill.
- Team members are picked from filterable tiles with a selected count and a "Show selected only" toggle. The default agent picker comes first.
- New agents, skills and teams start with a "Describe it" panel: write what you want, choose a model, and Forge fills in the form for you to check. A team draft only picks agents and skills already in your library and lists any role it could not cover. Nothing is saved until you press Create.
- "Help me write" on Description and Instructions proposes a rewrite from a short request and shows it as a before/after comparison to apply or discard.
- A new skill gets live name checking and an "Insert starter" button that writes a valid SKILL.md header.
- The Projects screen explains each action, shows results as cards with a status for each file location, and names buttons after what they do, such as "Copy into my library…". The operations and their confirmation steps are unchanged.
- "Save master" is now "Create agent", "Create skill", "Create team" or "Save changes".
- The Simple header shows the version (for example `0.1.172`) in small type beside the CNerd Forge name.
- CNerd Forge is now licensed under the Apache License 2.0, replacing the PolyForm Perimeter License. A NOTICE file was added, the bundled Loopy skill now carries its upstream MIT license text, and the CNerd Forge name stays covered by the trademark policy.

## v0.1.171 (source only, not yet built or published)

Pre-release hardening on branch `fix/v0.1.171-release-blockers`. No installer has been built, and nothing here has been exercised in a packaged app or on Windows.

- Confirmation prompts now block. The native dialog plugin had replaced the browser prompt with one that returned immediately, so delete, discard and overwrite guards did not wait for an answer.
- Automatic approval (auto-safe) is narrower and decided from the files being changed. Every command an agent requests needs approval. A Codex file change is approved automatically only when every file it names is inside the selected environment, is an ordinary file, and is not Git metadata, a link, a credential or key file, anything in a dot-folder (which covers `.github/`, `.codex/`, `.claude/` and similar), a dot-file other than a few inert ones such as `.gitignore`, or an agent instruction file such as `AGENTS.md`, `AGENTS.override.md` or `CLAUDE.md`. Build and CI files outside dot-folders, such as `package.json`, `Makefile` or `Jenkinsfile`, are eligible; they only run through a command, and commands stay manual. Deletes, standing folder grants, unknown file lists and ambiguous file names stay manual. The timeline says when an approval was automatic and why, and a pending request says why it was not approved automatically.
- Git commands Forge runs itself go through one launcher that disables the file-system monitor. Inspection, managed worktree creation and removal, and Forge's own branch and ref bookkeeping also run with hooks off, lazy fetches and transports blocked, and repository-defined filters neutralised. Managed worktrees are refused when the repository defines its own filter drivers. Your own commit, push and pull still run your hooks. Git 2.26 or newer is required.
- A folder whose Git settings point at a different or wider directory, or whose Git directory belongs to another repository, is refused as a project. Refused layouts include: a symlinked `.git`; a Git directory that contains symlinks or cannot be fully read (the project's own `hooks`, `lfs` and loose object folders are not inspected; a submodule with linked hooks is refused); ref storage that names another location (`extensions.refStorage` with a URL); a submodule Git directory placed by config (`submodule.<name>.gitdir` or `extensions.submodulePathConfig`) or borrowing another repository; a symbolic ref that does not point under `refs/`; a reftable table list or index entry that names a path outside the project; a worktree record that claims another checkout; and a repository created with `--separate-git-dir` unless its Git directory names the folder as its work tree (`core.worktree`). A linked worktree moved by hand is refused until `git worktree repair` is run, and a worktree record whose folder was deleted and then re-created is refused until `git worktree prune` is run.
- Git commands Forge runs no longer start Git's background maintenance, which can delete files named inside the Git directory. A repository used only through Forge is therefore not repacked automatically; run `git maintenance run` or `git gc` yourself when you want that.
- Known limitation: these checks cover the layouts listed above, not every way a Git directory can refer to files elsewhere. Opening a project folder prepared by someone else still means trusting its `.git` directory. Your own commit, push and pull run that project's hooks, and Git commands run by an agent or in a terminal are not contained by this check.
- Stopping a run ends the whole provider process tree. A failed interrupt forces a stop.
- OpenAI-compatible endpoints accept plain `http` only for local and private-network hosts. They now record the complete reply at the end of a stream, as Codex and Claude do.
- The app window cannot navigate away from the app, and web links open in the system browser after a scheme and host check.
- Live events carry the sequence number they were saved with, and session history is merged by that number. This fixes text lost or repeated when a session is opened mid-run, events from one run appearing in another, a finished run shown as running, an approval card arming for the wrong request, Back and Forward skipping the unsaved-changes guard, and the startup failure screen.
- Markdown export asks before replacing an existing file.
- Dependency updates for published advisories: `rusqlite` 0.43 (bundled SQLite), `serde_json` 1.0.157, `url` 2.5.9, `zip` 9.0.5, `cookie` 0.18.3, `quinn-proto` 0.11.19 and `quinn-udp` 0.5.16. No database schema change.
- Adds a code of conduct, third-party notices and issue templates.

## Release v0.1.170

Mac release for Apple silicon, built from tag `v0.1.170` (`523c728`).

- Adds the Simple workspace for agents, skills and teams. It opens by default. Advanced keeps the full workspace, and schedules and automatic workflows wait until Advanced is selected.
- Adds the Agent Updater and Skills Updater on the Projects screen.
- Moves the local database to schema 3. Forge backs up the database before the upgrade. Older versions cannot open it afterwards.
- A startup failure now shows a message and exits. v0.1.167 aborted with no message when the database was newer than it supported.
- Simple publishing and updater writes are qualified on macOS only. Windows downloads stay on v0.1.165.

Details: release-v0.1.170.md.

## Release v0.1.167

Public release for Mac with Apple silicon and Windows x64, built from tag `v0.1.167` (`129f63e`).

- Automatic client onboarding: a Client Quality Lead plan stage and a review stage run through the installed Codex CLI with no tool access, and results are saved in the client folder.
- The onboarding version check accepts Codex CLI 0.155.1 or newer and still refuses older, pre-release and unreadable versions.
- Projects with onboarding history can be deleted or exported and then deleted. Both delete paths refuse while that project's onboarding is running.
- Reconciles the local onboarding work with the v0.1.165 release line, which carries the Windows signing, packaging and path fixes from v0.1.156 to v0.1.165.
- Development dependencies updated (vite 7.3.8, vitest 4.1.12, minimatch override).

Details: release-fixes-v0.1.167.md.

## v0.1.166

Adds a GitHub menu beside Help with a View Source item. Built and notarized for Mac only; it was not published as a download.

## Release v0.1.165

Gold mark application icon on the Mac app and DMG and on the Windows setup and uninstall programs. Mac notarized by Apple; Windows signed with Microsoft Artifact Signing.

## Historical source baseline: v0.1.155

The October 15 private GitHub delivery record tracks historical checks and the remaining public-source privacy hold. v0.1.155 includes the project-setup missing-folder recovery fix; its private Mac packaging evidence is recorded separately. The installed app and installer qualification have separate evidence.

M0 of the pre-release roadmap repairs validation ownership and clean native CLI bootstrap. It does not certify public macOS or Windows release readiness. Historical release notes follow.

## Release v0.1.117 LAN OpenAI-compatible runtimes

Runtime Providers can now save and verify one credential-free OpenAI-compatible HTTP endpoint. The connection test requires both `/health` and `/v1/models`, preserves the exact model identifiers reported by the server, and never guesses a model name. New sessions stream `/v1/chat/completions` responses and record bounded transcript history and reported token usage.

These configurable-endpoint sessions are intentionally read-only: CNerd Forge sends a deterministic, bounded selection of project context but exposes no shell, file-write, approval, web-research, collaboration, or handoff tools. Configure your tested OpenAI-compatible server with a base URL such as `http://MODEL_SERVER:8000/v1`, then select an exact model ID returned by that server.

The v0.1.117 source combined a transparent desktop agent runtime with safer first-task delivery and evidence-based project recommendations. Published installer availability is listed on GitHub Releases. Earlier highlights include:

### v0.1.115 release note

- Project Definitions now presents the applied Agent Team and the agents and skills actually connected to the project, while portable file counts remain clearly identified as a separate storage detail;
- Agents and Skills use consistent Project / CNERD Library scopes, stable connected counts, truthful availability labels, and exact source selection for conflicting skill variants;
- workspace-scoped Core, provider, plugin, team, legacy, and portable skill associations feed one deterministic project selector instead of treating every scanned library hit as active;
- recommendations omit assets the project already has, ignore incidental examples when inferring capabilities, skip generated package stores, group noisy exclusion diagnostics, and describe missing capability evidence without mislabeling it as a safety incompatibility;
- skill discovery preserves provider and source-location provenance, reports partial scans, honors forced reloads, and Project Definitions refresh is read-only.

### v0.1.114 release note

- polished settings and workflow spacing with contained cards, readable disabled/non-Git states, and responsive long-text handling;
- expanded Machine Permissions, Command Line, Environments, Project Memory, and Scheduler explanations without changing safety semantics;
- native, allowlisted browser launching for all Help & About destinations, including the CNERDForge GitHub project;
- reorganized scheduler creation into What and Where, When, and Automation and Safeguards with local-time preview and inline future-time validation;
- synchronized macOS, Windows, and Linux ARM64 release metadata and installer documentation.

- review-first task launch with explicit provider, model, effort, workspace access, environment, attachments, web research, and budget confirmation;
- correlated runtime operations, typed approvals, restart reconciliation, stale-response guards, and project/environment isolation designed to prevent duplicate or misrouted work;
- bounded deterministic project scanning that recommends agents and skills only when saved purpose, the applied team, or recognized workspace structure provides positive capability evidence;
- reviewed batch additions with current-input revalidation, no-replace writes, compensating cleanup, and clear partial-success recovery;
- profession-neutral onboarding with teamless Standard chat, portable Agent Team Packs, provider-neutral collaboration, portable Discussion records, and verified meReader handoff;
- synchronized React/TypeScript and Rust tests plus macOS packaging checks, with Windows integration validation included in CI.

The recommendation acceptance record is in docs/recommendation-hardening/PROGRESS.md, and the first-task/runtime reliability record is in docs/first-release/PROGRESS.md.

## Task 001 foundation

The repository now contains a runnable Tauri v2 desktop alpha with a React/TypeScript UI and Rust native services. It supports:

- persisted local-folder and Git projects with selected-project restoration;
- deterministic branch and dirty/clean inspection when a project uses Git;
- Codex App Server sessions over the stable stdio JSONL transport;
- normalized streamed messages, command activity, unified diffs, token usage, and failures;
- approve-once and reject flows for command and file-change requests;
- SQLite-backed sessions, task runs, raw provider events, approval decisions, and usage metadata;
- cancellation with `turn/interrupt` and runtime-termination detection;
- bounded UI activity history to prevent unbounded in-memory context growth.

The adapter follows the current [official OpenAI Codex App Server documentation](https://learn.chatgpt.com/docs/app-server). Provider-native payloads are confined to `src/modules/codex-adapter` and the Rust process bridge; the UI consumes provider-neutral domain events.

## Task 002 ContextGuard foundation

ContextGuard builds a deterministic local index from Git-visible tracked and unignored files or, for an ordinary folder, a bounded tree that excludes common dependency, cache, and build directories. It stores relative paths, sizes, language hints, and lightweight symbol names—never file contents. As a task is written, the inspector previews a ranked initial file focus with match reasons and candidate-versus-selected footprint metrics.

Each submitted run persists the exact index revision and selection audit in SQLite. Codex receives a compact path manifest as advisory starting context; it may inspect other repository files when the task requires them, and the manifest does not expand sandbox permissions.

## Task 003 compact project decisions

Projects can store explicit, user-authored decisions in four categories: constraints, architecture, conventions, and preferences. Decisions are normalized to a compact 320-character maximum, can be edited, archived, and restored, and are never inferred by a model.

ContextGuard ranks active decisions deterministically from category priority and task-term matches, includes at most six in a run, and records the exact decision text and selection reasons in the run audit. Archived decisions remain recoverable but are excluded from new manifests.

## Task 004 conversation compression

A completed live session can request manual context compaction through the supported Codex App Server `thread/compact/start` method. The status bar exposes progress, the latest success, and retryable failure state; task submission remains disabled for that session until the provider reports completion or failure, while other projects remain available.

Every request is persisted as session history with requested, running, completed, or failed state. Compression lifecycle records stay separate from task runs, and the application does not make a second model call or generate a hidden local summary.

## Task 005 local project setup

Any readable, writable local folder can be opened as a project; Git is optional and enriches the project with repository status when detected. CNERD creates a concise root `AGENTS.md` only when one is missing and never overwrites existing project guidance. ContextGuard uses a deterministic bounded folder scan when Git metadata is unavailable.

The Project setup dialog inventories and safely edits nested `AGENTS.md` files, project-scoped custom agents in `.codex/agents` and `.claude/agents`, and project-scoped skills in `.agents/skills`, `.codex/skills`, and `.claude/skills`. Incomplete skill folders remain visible for repair. Linked global skills are visible and read-only until an explicit verified project copy is created, preventing an accidental global edit. New agents and skills start from provider-compatible templates; Codex assistance uses visible read-only Builder runs and never writes generated content automatically. Previews are bounded, edits receive recoverable backups, unsafe nested symbolic links are rejected, and skill scripts are counted but never executed.

Session rows and the title bar distinguish a working live task from a ready live session and stopped history. Working indicators animate subtly and respect the operating system's reduced-motion preference.

Live task composers accept up to eight local files through native drag and drop or the attachment button. Supported PNG, JPEG, WebP, and GIF images are passed to Codex as native local-image inputs; other files are explicit path mentions that Codex can inspect with the session's normal permissions. Attachments are validated locally, capped at 25 MB each, removable before sending, and retained with task history.

Images generated by Codex are rendered inline in the assistant response and restored from saved session history. The generated-file name is shown beneath the preview when Codex supplies a saved path.

Session history has a recoverable archive/restore lifecycle plus guarded permanent deletion. Right-clicking a stopped session can resume its exact stored provider thread, including archived sessions, without creating a duplicate local session. The same context menu exposes archive/restore and deletion without adding a permanent overflow control to every row. Permanent deletion is unavailable for the live session and removes its locally stored runs, events, approvals, generated-image history, and usage records only after explicit confirmation. Projects and their latest-activity-sorted sessions now share one expandable navigation tree. A compact heading control sorts projects by recent activity or name without changing session order.

Projects have an equally explicit storage lifecycle. Removing a project offers detach-and-retain, export-then-delete, or confirmed permanent deletion without touching the source folder. Detached projects leave the ordinary sidebar but remain visible with session/run counts and estimated storage under Settings → Detached Projects. Reattachment preserves the original project identity and history even when the folder moved; active schedules are paused during detachment. Versioned JSON history archives support explicit migration to another installation, while permanent deletion cascades project-scoped SQLite records. Export-and-delete uses one native snapshot/verified-export/delete operation; archives over 256 MiB are rejected before complete allocation and imported execution records remain inactive.

Activity is a collapsible structured audit log, expanded by default. It is intentionally separate from the interactive project terminal: the Terminal control opens a local PTY-backed shell rooted in the selected project directory, with ANSI rendering, keyboard input, resizing, restart, clear, and close controls. Terminal input and output remain local and are not added to agent context automatically.

Web research is disabled by default and can be enabled explicitly for one composer run. OpenAI sessions apply Codex's supported live web-search override immediately before that turn; Claude sessions add only the native `WebSearch` and `WebFetch` tools for that process. The option resets after a successful submission, never enables Bash networking, and is persisted with the run. Search queries, opened pages, and safe HTTP(S) source links appear as provider-neutral activity entries when the provider reports them.

Right-clicking a project in the sidebar opens contextual actions to reveal its folder in the platform file manager or start the interactive terminal in that project directory. Starting a terminal for another project selects it without interrupting live work elsewhere.

## Task 006 bounded agent profiles

The protected Software Development team provides four focused profiles: Architect, Builder, Reviewer, and Tester. Their narrow role contracts are fixed, while workspace access, initial ContextGuard file/token caps, run duration, tool-call limits, and the project default are locally configurable. Applying a team copies its managed agents and skills into provider-compatible project paths by default. Custom agents remain reusable CNERD Library masters, while each project owns the portable copy it runs; legacy live links remain supported as an explicit advanced choice.

The chosen profile starts one normal Codex session with its configured native sandbox. Its full configuration is snapshotted into session history, and CNERD records a visible warning before interrupting a run that reaches its time or tool budget. Native Team Run launch is disabled until aggregate agent, token, duration and read-only limits can be enforced. Existing Team Run history remains inspectable. Use the separately implemented supervised Discussion workflow for bounded collaboration.

## Task 007 bounded delivery workflows

A project can run one transparent delivery workflow through Architect, Builder, Reviewer, and Tester. Each stage uses its matching project profile in a normal Codex session, and later stages stay blocked until the current run finishes and the user approves a compact checkpoint note.

Workflow objectives, ordered state, linked runs, bounded retries, and handoff history persist locally. No agent starts another agent, no full response is copied into a later stage, and native command/file-change approvals remain active for every run. Completed and manually ended workflows remain visible in workflow history.

## Task 008 local scheduler queue

Projects can define bounded local schedules for one future time, a 15-minute-to-seven-day recurring interval, a completed delivery workflow, or a Git clean-to-dirty edge. Due occurrences create visible pending queue items and stop; they never contact Codex or create a workflow until the user chooses Create workflow.

Schedules support pause/resume, manual Queue now, skip, optional same-project prerequisites, one-occurrence launch catch-up, and linked workflow history. Dispatch preserves the fixed Architect → Builder → Reviewer → Tester stages, human checkpoints, native action approvals, and the one-active-workflow limit. Scheduling runs only while the desktop app is open and provides no arbitrary cron, webhooks, or unattended execution.

## Release v0.1.10 provider runtime registry

Projects can inspect a deterministic provider-runtime catalog, the capabilities implemented by each adapter, and the provider used by new sessions. Codex remains the only enabled and recommended runtime; planned providers stay visible but unavailable, and this foundation does not collect credentials or contact provider networks. The installed application is `CNerd Forge.app`; only installer artifacts such as the macOS DMG include the release version in their filenames.

## Release v0.1.18 smart routing and efficiency receipts

Every ordinary task is routed to Fast, Balanced, or Deep from task risk, complexity, and ContextGuard scope. Starting with v0.1.21, Auto performs one isolated Fast-model preflight for the first task, applies a deterministic safety floor, and locks the chosen model for the session. A manual tier selection skips automatic model analysis and remains active for the session. Later high-risk prompts recommend Deep without silently changing the locked model.

The right inspector presents one compact Efficiency receipt at Run, Session, and recorded-lifetime Project scopes. Run tokens come from Codex's per-turn `last` usage rather than cumulative thread totals. Provider thread estimates are preferred for Session and Project cost because they include compaction and other provider work; a versioned local catalog supplies live and fallback estimates. Historical records without recoverable per-turn usage are excluded and disclosed as partial coverage.

Savings are conservative and auditable: routing compares the observed workload with the provider-default model, cache savings compare uncached and actual selected-model input, and the headline is only those two effects. ContextGuard reports potential tokens avoided separately and never converts that reduction into dollar savings. All persisted currency uses integer USD micros; displayed provider cost remains an estimate, not an amount charged.

The composer can also check the session's discovered skills on every prompt. A local shortlist shows at most two strong, removable `@skill` hints before send; the isolated preflight may confirm but never silently expand that shortlist. Manual `@skill-name` mentions always work. The raw prompt, assembled provider prompt, check state, and applied skills are stored separately so history remains readable and auditable.

## Release v0.1.19 agent and skill creator prompts

New custom session agents can now be drafted from one plain-language question: “What do you want the agent to do?” A visible read-only Codex proposal run uses the detailed Agent Architect prompt, then fills the unsaved agent name, identity, and production-ready instructions for review. Nothing is saved until the user creates the profile.

Agents & Skills includes one project-scoped CNERd Master Prompts tab for the Agent Creator, Skills Creator, and Product Review Document Creator master prompts. A scrollable left navigator and right editor keep the master prompts together without crowding the primary setup navigation and preserve unsaved edits when moving between editors. The Agent Creator is the backend Agent Architect reference used to design future agents; it is not an agent and does not modify existing agents. The Product Review Document Creator turns a product request into a bounded, testable PRD for Architect handoff without prematurely prescribing the architecture. All three defaults are fully visible and editable, overrides persist in the local SQLite settings store, and restoring a built-in default requires confirmation. Agent creation and project agent/skill definition proposals consume their configured prompts.

## Release v0.1.21 agent organization

Agents & Skills opens on Project Definitions and presents its tabs in workflow order: Project Definitions, Agent Teams, Agents, Skills, CNERd Master Prompts, and History. Project Definitions is the project overview: it shows the applied team and connected runtime agents and skills, while portable workspace files are labeled separately. The Agents and Skills managers use matching Project / CNERD Library scopes; their Project totals use the same connected-asset selector as the overview and top-level badges. The Agents view separates project-owned profiles from the local CNERD Library. A library agent's primary action is **Add copy**; an existing live link offers **Make portable**, and creating a new live link remains an advanced context-menu action. Project-owned Codex and Claude definitions are discovered as provider-bound, read-only-in-CNERD profiles and can start ordinary bounded sessions or participate in supervised Discussions. Native Team Run execution remains gated. External file edits are authoritative. Library updates are reported, never installed automatically, and replacement requires confirmation plus a verified backup.

Always-on CNERD Core skills continue to be supplied at run time, while **Add copy** places the same complete skill bundle under `.agents/skills` for direct use when the project is opened in another compatible model or tool. New skills and Agent Team applications use portable copies by default. Every managed copy records deterministic provenance in `.cnerd/sources.lock.json`; local project edits remain untouched unless the user explicitly reviews and replaces them.

## Release v0.1.31 approval and runtime settings

Pending native approvals now surface as a counted flag beside the title-bar activity indicator. Opening the flag restores the workspace, opens the right inspector, expands Approval, and focuses the action Codex is waiting on.

Runtime management now lives in the full-screen Settings workspace. Global Settings lists Codex and the read-only planned provider roadmap; Project Settings identifies the selected project and controls the default provider for new sessions. Settings remains inspectable during a run, while project runtime changes stay locked until the active task or context compaction finishes. Existing sessions and history retain their original provider.

## Release v0.1.32 session resume

Stopped session rows now expose Resume session from their right-click or keyboard context menu. Resume reconnects the original Codex App Server thread through `thread/resume`, preserves the session's local identity and snapshotted profile, permissions, skills, and model lock, and makes that session live again. Resuming an archived session restores it to the active list automatically; the already-live session does not offer the action.

## Release v0.1.34 title-bar navigation

The title bar now uses borderless utility controls and adds Back and Forward history across workspace screens, projects, and sessions. Project setup, agent management, and skill management share one clearly named destination, while the duplicate Agent Profiles shortcut is removed. The active-agent control exposes a direct New agent session menu and keeps the replaced session available in history.

Git projects now show explicit repository state in the title bar instead of an unexplained icon: branch, changed-file count, optional added/deleted line totals, and commits ahead of or behind the configured upstream. The clickable status opens a dedicated Repository view in the right inspector, shared across every session in the project. That view lists staged, unstaged, untracked, and conflicted files, previews bounded diffs, and supports selected-file commits, fast-forward-only pulls, and guarded pushes. Pull and push require an explicit confirmation, reuse the user's existing Git credentials, and never force-push, auto-merge, reset, discard work, or synchronize silently.

Project context menus link directly to repository review, commit, pull, and push. Global Appearance settings can show Detailed, Compact, or Hidden title-bar status and independently control line totals and sidebar repository state; Detailed is the default.

## Release v0.1.35 multi-project sessions

CNERD can keep one live Codex session in each of several projects. The global Live Projects setting accepts 1–5 simultaneous projects, defaults to 2, and is enforced atomically by the native runtime registry. Project switching, Back/Forward navigation, saved history, and per-project composer drafts remain available while background runs continue.

Every runtime event carries its CNERD project and session identity, so background output, approvals, compaction, cancellation, and usage stay attached to the correct workspace. The sidebar shows explicit Ready, Working, Awaiting approval, Compacting, and Failed states plus live capacity. When a slot is needed, CNERD asks which idle session to close and never evicts a process silently. Busy sessions must be viewed and finished, cancelled, or resolved first. Quitting the app closes all live runtimes; saved sessions remain manually resumable.

## Release v0.1.45 centralized master prompts

Project Setup grouped Agent Creator and Skills Creator under one CNERd Master Prompts tab. A scrollable left navigator preserved each unsaved editor draft while moving between the two master prompts and provided a single extensible location for future prompt types.

## Release v0.1.46 skill creation

The Skills tab now has a dedicated New skill workflow. A short objective is expanded through the configured Skills Creator Master Prompt in a read-only Builder proposal, then the complete SKILL.md remains editable until the user explicitly saves it to the CNERD Global Library. The user can also create a portable copy in the current project during the same approved save.

The Skills list and its tab count now include skills only. Agent definitions remain managed from Agents and Project Definitions instead of appearing in the skill library.

## Release v0.1.50 provider-neutral collaboration

Agents now describe a role and instruction contract independently from their saved execution target. Every newly opened launch sheet defaults to Single and permits a one-run provider, connection, model, and effort override without changing the profile default. Collaborate accepts two to four independent participant rows, including the same agent on different models or different agents on different providers, and blocks only an exact agent/connection/model duplicate.

Model Collaboration runs independent read-only responses, exchanges persisted peer artifacts for one to three bounded revision rounds, and waits for the user to choose the final synthesizer. Collaborative Implementation adds a separate manual single-writer phase and read-only verification; concurrent workspace writers are prohibited even under YOLO. The existing bounded Codex Team Lead and specialists strategy remains available as a secondary Collaborate option.

Claude participants default to the installed Claude CLI and its local authentication. Anthropic Platform keys are optional and live only in the macOS credential store. Claude runs use stream-JSON, pinned-target preflight, resumable provider sessions, plan permission mode, and read-only tools; no permission-bypass flags or silent model fallback are used.

Workflow and Scheduler screens show active participant lanes while execution continues in the native runtime. Sessions are grouped beneath their parent collaboration and replay through their recorded provider. Manual schedules wait for approval; YOLO schedules dispatch automatically while the app is running when workflow gates permit. YOLO covers routine low-risk approvals only—destructive actions, external writes, Git pushes, credential actions, unknown high-risk requests, and writer selection remain manual.

## Release v0.1.52 Product Review Document Creator

CNERd Master Prompts now includes a project-scoped Product Review Document Creator. Its built-in framework converts short product requests into Architect-ready PRDs with explicit goals, release scope, user journeys, testable requirements, acceptance criteria, business rules, UX and data expectations, integrations, non-functional constraints, risks, assumptions, open decisions, traceability, and a focused architecture handoff. Like the other master prompts, it is fully editable, supports read-only Codex improvement proposals, persists project overrides, and can be restored to the built-in default.

## Release v0.1.57 Agent Teams and profession-neutral onboarding

New folders now open in a persistent Setup needed state and ask what kind of project is being run. Nothing is preselected and no software agent is silently created. A bounded deterministic scan highlights the best matching available team in green while leaving the choice to the user. The built-in, protected Software Development team remains the quickest path to Architect, Builder, Reviewer, Tester, and Common Sense UI; saved custom teams can instead combine any reusable library agents with only the shared skills appropriate to that profession or goal. Continue with no agents completes setup in a persistent teamless mode backed by a regular Standard chat session.

Project Setup includes an Agent Teams manager for draft teams, purpose, ordered membership, one default agent, stable catalog skills, agent and skill creation, duplication, guarded archive/delete, revision status, and an explicit application preview. Applying or updating a team preserves manual project additions and same-name modified skills, rejects stale filesystem or revision previews, and stores a project snapshot for continuity.

## Release v0.1.70 local control foundation

CNERD now enforces a native machine-wide sandbox ceiling. Every session records its requested, machine, and effective sandbox policy; provider capability support is typed and checked before launch; and auto-safe approvals are recomputed in Rust immediately before delivery. Auto-safe remains deliberately narrow: bounded Git inspection and structured in-workspace changes may qualify, while network or filesystem expansion, shell control, credentials, destructive operations, and remote or history-rewriting Git commands remain manual or denied.

Git projects can opt into CNERD-managed worktrees stored in application data. The primary checkout remains the default, managed creation requires a completely clean primary repository, and archive, reconciliation, and non-force removal preserve workspace history and reject dirty or ambiguous targets.

The bundled human-oriented `cnerd` CLI controls the running desktop app through authenticated current-user local IPC. It exposes bounded project, provider, permission, environment, session, run, approval, and app-focus commands. Mutations require a controlling terminal and high-impact operations require interactive confirmation; there is no unattended confirmation bypass, exported credential, TCP listener, plugin execution surface, or autonomous manager mode. Settings can install or update the CLI only into a directory the user chooses and never edits shell profiles or `PATH`.

`Cmd/Ctrl+K` opens the accessible command palette outside the terminal, and `Cmd/Ctrl+Shift+P` opens it throughout CNERD. It searches navigation, projects, sessions, environments, settings, and safe application actions while keeping unavailable commands visible with their reason and routing high-impact actions through their normal confirmation UI.

Understand First and Operation Integrity are read-only CNERD Core skills registered for every scoped project. Common Sense UI and Loopy are assignable catalog skills; Loopy begins unassigned. Managed custom skills keep stable `managed:<name>` catalog identities and remain reusable. Existing projects migrate to the Software Development team in legacy skill mode without moving folders or discarding customized profiles, skills, sessions, or history. Software Workflow and Scheduler creation is available only while the Software Development team is active; old workflow history remains viewable after switching teams.

## Release v0.1.75 Agent Teams manager

Project Setup now leads with Project Definitions and uses Agent Teams consistently across the interface, onboarding, validation, and native status messages. Existing internal `AgentGroup` storage and API identifiers remain compatible.

An Agent Team now presents only its assigned agents and shared skills. Editing exposes focused Add Agent and Add Skill selectors with names and descriptions, while ordering, default-agent selection, removal, creation, duplication, application, and archive behavior remain explicit.

## Release v0.1.80 portable collaborative Discussions

Collaborative runs now appear as compact, collapsible Discussions. Each Discussion keeps its participant sessions available for operational inspection and adds a distinct Collaborative result row that opens a quiet Markdown Analysis view; the existing phase rail, retries, provider details, timeline, and exports remain under Details. Completed Discussions collapse by default, active or attention-required work stays open, and standalone sessions remain available under Other sessions.

Projects can explicitly opt into a portable record stored in `CNERD Analysis/` with a strict `.cnerd/project-memory.v1.json` manifest. SQLite remains authoritative for live execution, while approved Project Decisions, analyzed-input provenance, participant analyses, final results, and bounded continuation briefs are written atomically with hashes and workspace-relative paths. Verified records can restore read-only Discussion history into a fresh local database without claiming that old provider sessions can resume.

Portable writes never rerun models. Conflicts and partial write failures leave the SQLite result reviewable and expose explicit retry or preserve-and-repair actions. Generated memory paths are excluded from automatic context selection, and follow-up Discussions require the user to review the prior continuation brief, participants, permissions, models, and no more than eight new or changed files before launch.

## Release v0.1.91 portable Agent Team Packs

Project Setup → Agent Teams → New Team offers Ask Codex, eight offline Starter Packs, Import Team Pack, and Build Manually. Packs use the versioned `.cnerd-team.json` contract described in [docs/team-pack-format.md](docs/team-pack-format.md). The user reviews edits, warnings, conflicts, and the Team Lead before one **Install Team Pack** action. Installation creates reusable, editable Agent Library and Skill Library masters plus a normalized Agent Team; it does not apply that team to the current project. The existing **Use Team** preview remains the explicit application boundary.

## Release v0.1.95 meReader handoff

Final team answers offer **Open in meReader** in both Analysis and Details. CNERD resolves the Discussion ID to the existing `collaborative-result.md`, verifies the manifest checksum, and opens it through meReader's private local-file handoff on macOS and Windows. If portable Project Memory is disabled, CNERD explains the workspace files and waits for explicit confirmation before creating them. If meReader is unavailable, the result remains accessible through Reveal Markdown and the user can visit `mereader.us` for the desktop installer.

## Release v0.1.96 reliable meReader handoff

On macOS, **Open in meReader** targets the installed `/Applications/meReader.app` directly and passes the verified Markdown file through the native document-open route. This avoids ambiguous Launch Services selection when development builds or mounted installers share meReader's bundle identifier. If the normal installed path is unavailable, CNERD retains a bundle-ID fallback. Windows continues to use meReader's registered private handoff protocol.

## Release v0.1.99 guided meReader installation

If **Open in meReader** confirms that meReader is unavailable, CNERD opens `https://mereader.us` automatically and keeps an installation dialog visible in the workflow. The dialog confirms that the website opened and provides **Open website again**, **Reveal Markdown**, and **Cancel** recovery actions. A browser-launch failure stays visible with a retry action. CNERD does not download or run an installer and does not change file associations.

On macOS, replacing an installed CNERD build refreshes the existing local-control Keychain item's trusted application list before retrying access. Only a true missing-item result creates a new token, preventing upgrade launches from failing on a duplicate Keychain item while preserving the existing credential. Local-control initialization runs outside the UI thread so macOS credential authorization cannot prevent the application window and meReader workflow from opening.

## Release v0.1.103 first-task and runtime reliability

Projects without a live session now start from a review-first Task composer instead of an empty provider session. The launch review captures an immutable task snapshot and makes provider, connection, model, effort, workspace access, worktree target, attachments, suggested context, web research, and budgets inspectable before one explicit **Start task** action. Teamless projects use the same reliable path through a Standard chat session.

The runtime enforces a single correlated foreground operation, keeps numeric and text approval identities distinct, reconciles interrupted runs and workflows on restart, and rejects stale repository, project, attachment, and session results. Accepted work is not reported as failed because a secondary refresh failed, and uncertain delivery or capacity changes return to an explicit recovery boundary instead of silently retrying or duplicating work.

## Release v0.1.104 evidence-based project recommendations

Project Setup can save a concise project purpose and run a bounded deterministic scan for relevant agents and skills. Eligibility requires positive capability evidence from the saved purpose, applied Agent Team, or recognized project files; Git metadata, generic wording, and documentation alone do not manufacture a recommendation. Conflicts, already-installed items, locally modified copies, update candidates, and general practices are presented separately.

Recommendation reports carry bounded-scan diagnostics and content-sensitive identities. Project or inventory changes make old results stale, and every selected addition is revalidated against current inputs immediately before a serialized no-replace write. Partial batches retain only failed rows for retry, while verified newly created files are compensated after downstream persistence failures without overwriting user changes.

## Release v0.1.105 distribution readiness

The README now leads with versioned macOS and Windows installer links. A manually triggered release workflow performs full-history secret detection and JavaScript/Rust dependency advisory checks before packaging an Apple-silicon DMG and a 64-bit Windows setup executable into a draft GitHub Release. Installer checksums are attached beside both files, and every third-party GitHub Action is pinned to an immutable commit.

## Release v0.1.106 Help and About

The macOS native About panel now links to CNERDForge Open Source. A cross-platform **Help & About** Settings section presents the installed version, developer credit, official websites, social profiles, and the CNERDForge repository. The desktop **Help → About** menu opens that Settings section directly, while macOS retains its conventional application-menu About panel.

## Release v0.1.107 unified project navigation

The left sidebar now presents one expandable project tree instead of separate Projects and Discussions/Sessions panels. Each selected project owns its nested discussions, active sessions, and archived history; sessions remain ordered by persisted latest activity. The compact Projects heading can sort projects by recent activity or name, and project, discussion, participant-session, and standalone-session rows retain keyboard-accessible context actions.

## Release v0.1.108 expanded session navigation

Expanded discussion contents now use the full available sidebar width while retaining the left hierarchy inset, with activity indicators aligned to the far-right edge. Truncated discussion, agent, provider, and model labels expose their complete text on hover. Discussion names enter inline editing on double-click instead of reserving space for a persistent edit control, and the left pane can be widened further when longer labels need more room.
