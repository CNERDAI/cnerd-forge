# Developing CNerd Forge

[Back to the README](README.md). The source version is defined by the synchronized package, Cargo and Tauri metadata. Historical qualification statements below are conservative gates, not a current release certificate.

## Run locally

Build prerequisites: Node.js 22.22.3, pnpm 11.11.0, Rust 1.96.1 (pinned in `rust-toolchain.toml`), and the Tauri platform prerequisites. Provider sessions additionally need the selected provider runtime/authentication; Codex requires a signed-in Codex CLI, while Claude requires a signed-in Claude CLI or an Anthropic Platform key stored through the app. Git is optional for ordinary local-folder projects and required for repository metadata.

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

CNerd Forge discovers Codex from `PATH` and standard npm, Homebrew, local-bin, Volta, Bun, and package-manager locations, including Finder launches with a minimal process path. Set `CNERD_CODEX_BIN` only for a custom installation. The application uses the CLI's supported authentication state and never stores credentials in its SQLite tables.

Validation commands:

```bash
pnpm version:check
pnpm contract:check
pnpm security:release
pnpm security:dependencies
pnpm format
pnpm lint
pnpm test
pnpm build
pnpm test:native
pnpm tauri build
```

`pnpm test` runs the frontend/domain Vitest suites and the separate Node Team Pack/build-security suites. Historical `artifacts/` previews are retained evidence and excluded from source lint/format checks. Native formatting is checked with `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`.

`pnpm security:dependencies` audits the full locked JavaScript dependency graph, including build and test tools, and fails on moderate, high, or critical advisories. CI and draft-release security gates run this check and RustSec's Rust dependency audit without advisory ignore lists. Informational Rust maintenance/platform warnings remain visible; see [M1 dependency evidence](docs/pre-release/M1-dependency-security.md) for their disposition. Passing these checks does not qualify an installer or authorize publication.

`pnpm test:native` checks the synchronized version, compiles a locked target-specific CLI with external-binary copying disabled only for that bootstrap child, verifies its native format/version/hash, stages it atomically, and runs locked Rust tests with the normal Tauri configuration. No placeholder sidecar is created. Use `node scripts/stage-cli.mjs --test --offline` when all locked Rust dependencies are already cached. `CARGO_TARGET_DIR` is resolved through Cargo metadata; `CNERD_BUILD_TARGET` selects a cross-build target, while native tests require the host target. Test suite success is distinct from installer/signing/native UI qualification.

Local application data, including `agent-center.sqlite3`, is stored in the operating system's application-data directory. The deterministic index stores paths, sizes and symbols rather than complete file bodies. Saved prompts, assembled context, provider messages, generated content and tool output can contain project content or sensitive information. Project history exports contain this saved history; they are not complete repository backups. Provider credentials are handled by supported CLI authentication or the OS credential store, not ordinary application tables or archives. Selected input is sent to the chosen provider/endpoint; local-first storage does not imply local inference.

## Product thesis

CNerd Forge should accomplish useful work with the least necessary AI computation.

Core rules:

1. Do not send context that is not required.
2. Do not call an AI model when deterministic software can do the job.
3. Do not use the largest model for trivial work.
4. Do not resend unchanged project context unnecessarily.
5. Do not allow uncontrolled agent-to-agent loops.
6. Put budgets, approvals, and observability around agent execution.
7. Make OpenAI/Codex the first-class experience while keeping provider boundaries clean.

## Alpha 0.01

The first release proves the execution loop, not the full vision.

A user can:

- launch the desktop app;
- create/open a project;
- select any readable local folder, including a Git repository;
- start a Codex-backed session;
- send a task;
- see streamed agent activity;
- see proposed shell commands;
- see proposed file changes/diffs;
- approve or reject gated actions;
- persist minimal session/task metadata locally;
- inspect basic usage/context telemetry.

See `docs/ALPHA_0_01.md`.

## Intended stack

- Desktop: Tauri
- UI: React + TypeScript
- Desktop/native services: Rust
- Local state: SQLite
- Initial runtime: Codex integration through supported OpenAI/Codex interfaces
- Future providers: adapter-based, disabled by default

Do not add cloud infrastructure for Alpha 0.01.

## Current constraints

The application supports Codex App Server, Claude CLI/Anthropic Platform authentication, and explicitly configured OpenAI-compatible HTTP endpoints. Missing pinned providers/models do not silently fall back. Gemini, xAI and OpenRouter are placeholders. Session routing and configuration are snapshotted; the global live-session limit is 1–5 (default 2), with project admission controlled by native state. Native Team Run launch is gated; existing history and supervised Discussions remain available. Delivery workflows support explicit checkpoint approval and optional user-configured auto-continuation. Local schedules persist requests and recovery state; they are not unrestricted autonomous agents. High-impact approvals and Git push remain explicit native boundaries. Cloud sync, hosted collaboration, automatic updates, unbounded orchestration and autonomous Git push/merge remain excluded.

Current qualification targets are Apple Silicon macOS and Windows x64. Source implementation and unit tests do not establish signed installer, native accessibility, live provider or data-preserving upgrade qualification. Both platforms remain NO-GO pending the release gate dossier. Linux ARM64/GX10 assets are a separate existing build path and are not qualified by this Mac/Windows roadmap.

Upgrades use manual installer replacement. Close the app and retain a verified database backup before replacing it. Database schema upgrades are transactional, preserve uniquely named WAL-aware backups and refuse newer unsupported schemas. See [database recovery](docs/pre-release/database-recovery.md). Installer upgrade, credential preservation, uninstall and reinstall must be verified in disposable environments before a production GO. No installer has been installed over the user's live app during this remediation.
