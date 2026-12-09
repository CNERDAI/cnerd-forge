# CNerd Forge — Repository Instructions

## Mission

Build a practical, efficient agent control center optimized for Codex/OpenAI users. The application must be transparent about context selection, permissions, agent actions, and usage.

## Mandatory engineering principles

### Token and context efficiency

- Treat model context as a scarce resource.
- Prefer symbol/file indexing and deterministic retrieval before model calls.
- Never send an entire repository by default.
- Never resend static instructions or unchanged large content when a smaller reference/summary will work.
- Store durable decisions as compact structured project memory.
- Distinguish hot task context, project memory, indexed knowledge, and archive.
- Instrument enough metadata that later versions can report why context was selected.
- Avoid agent-to-agent discussion unless a workflow explicitly requires a handoff.

### Deterministic first

If code can reliably answer the question, use code rather than AI.

Examples:

- Git status -> Git
- file hashes -> hashing
- imports/symbols -> parser/indexer
- schedules -> scheduler
- persistence -> SQLite
- permissions -> policy engine
- retries/timeouts -> workflow runtime

### Safety and approvals

Never silently perform high-impact actions.

Alpha 0.01 approval gates should include at minimum:

- destructive shell commands;
- writing outside the selected workspace;
- Git push;
- credential-sensitive actions;
- actions the runtime marks as requiring approval.

### Architecture

Keep provider integrations behind interfaces. Do not leak OpenAI-specific data structures throughout UI/domain code.

OpenAI/Codex is first class, but core domain concepts should be provider-neutral:

- Project
- Agent
- Task
- Run
- Message
- ToolAction
- Approval
- ContextSelection
- UsageRecord

### Scope control

Alpha 0.01 does not include free-form autonomous orchestration. It does include supervised, template-driven Team Runs with bounded read-only specialist handoffs and an explicit Team Lead approval boundary.

Alpha 0.01 DOES NOT include:

- unbounded multi-agent autonomous orchestration;
- cloud sync;
- mobile apps;
- marketplace;
- billing;
- cloud team collaboration;
- Anthropic/Gemini/xAI implementations;
- full semantic RAG;
- autonomous Git push/merge.

Do not expand scope without explicit approval.

## Development workflow

For each task:

1. inspect existing code and docs;
2. state the smallest implementation plan;
3. implement;
4. declare and synchronize the release version before compiling or building;
5. run formatter/linter/tests/build relevant to changed code;
6. report the release version, changed files, and validation;
7. leave the tree in a reviewable state.

Prefer small commits and composable modules.

## Mandatory release versioning

- Every completed compile/build cycle must have an explicit semantic version. Use a patch bump by default unless the user specifies another version.
- Declare the intended version before running `pnpm build`, `cargo build`, or `pnpm tauri build`. Build retries for the same release keep the same version.
- Keep the version synchronized in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
- Keep the Tauri `productName` exactly `CNerd Forge`. The installed application and macOS `.app` bundle must never include a version in their names.
- Keep the semantic version in installer artifacts such as the macOS `.dmg` and Windows setup executable filenames. Tauri's installer bundlers should derive this from the synchronized release version.
- Run `pnpm version:check` before compilation. Never continue with mismatched version metadata.
- Show `v<version>` clearly in the lower-right corner of the app status bar.
- When reporting a completed build, name the version and provide the exact unversioned `.app` path and versioned installer/`.dmg` path.

## Shared quality standard

Follow [the Forge quality standard](docs/quality/STANDARD.md) for new work. Record the task brief, evidence, independent review and acceptance in a scoped receipt. Provider completion, verified behavior, human acceptance and release qualification are separate. Preserve failed and unverified results.
