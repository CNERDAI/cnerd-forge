# Portable project skills — v0.1.125

CNerd Forge prepares project-owned skills for use outside the application. First attachment reviews the existing project before applying selected skills. Existing projects use **Project Definitions → Connect project skills** for the same reviewed upgrade.

## Behavior

- Resolve the project directory using the same repository-root rules as attachment.
- Inspect root skill locations and bounded project instruction discovery before writing. Distinguish a new folder from an existing codebase.
- Show existing skill copies first. Recommend the five core working practices and relevant local-library skills through the existing deterministic recommendation engine. No new agent/team is installed or applied.
- Apply the selected full bundles under `.agents/skills/<name>` and `.claude/skills/<name>`. These are real project files, including supporting references and scripts. Skills are not symbolic links into CNerd Forge's library.
- Existing custom project copies are authoritative. Different same-name variants, invalid definitions, external links, and missing recorded support files require review; this workflow does not overwrite them.
- Maintain a compact, marked section in `AGENTS.md`. `CLAUDE.md` points to project guidance and project-local skills. Preserve owner text outside the marked sections and retain verified backups before changing files.
- Keep installation provenance and required-file lists in `.cnerd/portable-skills.json`. Core skill versions and bundle fingerprints are recorded. This source record is not needed by Codex or Claude Code to use the skills.
- Reject stale reviews before writes. Stage copies outside provider discovery roots, hash them before installing, and write guidance after the bundles. If interrupted, completed project copies remain; refreshing inventories those files before retry. No success is claimed for a failed apply.
- Count **Connected skills** only from valid project-owned bundles; links, application defaults, and conflicting project variants are shown separately. A source available at runtime is not claimed as a portable connection.

## Guidance policy

Context Efficiency, Minimal Change, and Operation Integrity apply to relevant implementation work. Understand First aligns substantial uncertain work and asks only direction-changing questions, without reopening settled approval. Common Sense UI applies to user-visible interfaces. Skill availability grants no extra action permissions. Supporting material is loaded only when needed; the full five skill bodies are not pasted into project instructions.

## Compatibility evidence

The layout follows the installed Codex CLI's verified project discovery and [Claude Code's documented project skill location](https://code.claude.com/docs/en/skills). Exact behavior was verified on this Mac with Codex CLI 0.154.0 and Claude Code 2.1.207. This is not a claim of tests on Windows, Linux, or all future tool versions.

The retained fixture was created through the actual Rust installer, copied to a different directory, and its original directory removed. CNerd Forge was verified idle, quit normally, and its process absence checked before the CLI tests.

- Codex `skills/list` discovered all five core skills plus the fixture-only `project-proof` skill from the relocated project.
- Claude's session initialization listed all six. It invoked `project-proof` through the Skill tool and read the relocated `.claude/skills/project-proof/references/detail.md`.
- Both CLIs returned the fixture's unique supporting-file phrase and summarized the project-local Minimal Change skill. Codex command events show reads from `.agents/skills`; Claude tool events show reads from `.claude/skills`.
- The fixture-only proof skill did not exist in a global skill library. These checks required no running CNerd Forge process.

## Validation and artifacts

Focused backend coverage includes complete bundle copies, custom versions, unchanged owner instructions and agents, idempotence, selection, stale review rejection, partial installation recovery, missing support files, conflicting variants, linked ancestors/support files, and relocation. Frontend coverage exercises read-only inspection, selection review, failed-discovery retry, stale-apply handling, attachment, and verified connection counts.

The actual React attachment and upgrade components were visually inspected using backend fixture data at desktop and minimum supported window sizes. The review exposed a cramped footer and overly long skill rows; both were corrected.

The packaged v0.1.125 native app was then tested through its real folder picker and Tauri commands against an empty temporary folder. The review left the folder empty. Confirming installed five matching full bundles in each provider location, plus guidance and provenance (43 files total). Project Definitions showed five connected skills, two guidance files, zero connected agents, and no applied team. Reopening **Connect project skills** reported all five as verified. Applying again preserved the hashes of every file. The temporary project was detached through the normal recoverable flow and the prior AIAskMap selection restored.

Validation passed: 77 focused frontend tests, 22 focused backend tests, the separate installer fixture export, TypeScript, focused ESLint/Prettier, Rust formatting, version consistency, frontend build, and native app/DMG packaging. The final attachment test explicitly waits for asynchronous review completion before clicking Attach.

## Changed implementation files

- `src-tauri/src/portable_skills.rs`: preview, safe complete installation, verification, provenance, and focused tests.
- `src-tauri/src/lib.rs`, `project_setup.rs`, and `skill_library.rs`: command wiring, recommendations, inventory verification, and reusable bundle operations.
- `src/components/PortableSkillSetupReview.tsx`, `ProjectAttachmentDialog.tsx`, and `ProjectSetupDialog.tsx`: first attachment and existing-project review, verified connection presentation, and associated tests.
- `src/App.tsx`, `src/App.test.tsx`, and `src/App.css`: attachment integration and review layout.
- `src/modules/core/portable-skills.ts`, `project-assets.ts`, `project-assets.test.ts`, and `src/modules/persistence/backend.ts`: portable contracts and logical connection counts.
- `package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `src-tauri/tauri.conf.json`: synchronized v0.1.125 release metadata.

This checkout also contains preexisting changes outside this feature; they were preserved. The local application build includes the current checkout, not an isolated release commit.

Build outputs are local macOS ARM64 artifacts. Signing is ad hoc; no public publication or notarization is included.
