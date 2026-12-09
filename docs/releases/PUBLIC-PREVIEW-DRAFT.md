# CNerd Forge v0.1.167: release notes

**Status: Mac release ready; Windows build pending.** Prepared November 25, 2026, from tag `v0.1.167` (`129f63e07c87e3cd03cd31c09fd93fcb28f7c60b`). This file is no longer a draft for the Mac release. The Windows row stays pending until its signed installer is built and qualified.

## Announcement

CNerd Forge brings Codex projects, reusable agents, skills, and review into one desktop workspace. Organize work around a project, inspect its starting context, follow agent activity, and review permissions and proposed changes before moving forward.

### New in v0.1.167

- **Automatic client onboarding.** A Client Quality Lead drafts a bounded onboarding plan from your client brief, then a review pass checks it. Plans and reviews are saved in the client folder. Requires Codex CLI 0.155.1 or newer.
- **GitHub menu** beside Help.
- **Gold mark icon** on the app and installers.
- **Fix:** projects with onboarding history can be deleted.

### What you can do

- Open local folders and Git projects with saved project decisions and session history.
- Use the built-in Architect, Builder, Reviewer and Tester agents, or teamless Standard chat.
- Install any of the 8 bundled Team Packs (45 agents) and use 9 bundled skills.
- Preview a deterministic starting file selection with selection reasons.
- Review activity, diffs, approval requests, and provider-reported usage where available.

Codex is the primary execution path. Additional provider paths have narrower capabilities, and availability does not imply feature parity. Installing a Team Pack does not start agents.

### Downloads and setup

Download from the [Forge downloads page](https://forge.cnerd.ai/downloads/) after verifying your email. Provider installation, authentication, and usage charges are separate from Forge. Verify the SHA-256 checksum before installing ([instructions](../../README.md#download-and-install)), and keep an application-data backup before upgrading.

### Limitations and data handling

- Project records are stored locally. Selected input is sent to the chosen AI provider or configured endpoint.
- A finished agent turn is not proof of a correct result. Review changes and run the relevant checks.
- Automatic updates, cloud sync and hosted collaboration are not included.
- Configured OpenAI-compatible HTTP endpoints support read-only sessions.
- The GitHub menu and Help & About source link open the Forge repository, which is currently private.

### Feedback and license

[Contact CNERD](https://cnerd.ai/contact/) with the app version, OS and architecture, and steps to reproduce. Remove secrets and private project information. Report vulnerabilities privately according to the [security policy](../../SECURITY.md).

CNerd Forge is open source under the [Apache License 2.0](../../LICENSE). See the [trademark terms](../../TRADEMARKS.md). Forge is an independent CNERD product, not an official OpenAI product.

## Publication fields

| Field            | Evidence                                                                                                                                                                                                                                 | Status                                     |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------ |
| Version          | 0.1.167 in `package.json`, `Cargo.toml` and `tauri.conf.json` (`pnpm version:check`)                                                                                                                                                     | Done                                       |
| Source           | Tag `v0.1.167`, commit `129f63e`; secrets scan of all 69 commits clean                                                                                                                                                                   | Done                                       |
| Mac              | `CNerd-Forge_0.1.167_darwin_aarch64.dmg`, SHA-256 `209c739890a38d667ab0b875544a7c1d375363036f6a93f977685a50af9cefb3`, 13,674,800 bytes. Developer ID (LandWorks Services LLC); app and DMG notarized, stapled and accepted by Gatekeeper | Done                                       |
| Windows          | `CNerd-Forge_0.1.167_windows_x64-setup.exe` built and signed by the release workflow, with clean install and upgrade tests                                                                                                               | Pending: GitHub Actions blocked by billing |
| Compatibility    | Mac with Apple silicon, tested on macOS 27.2.1. Windows x64 with the WebView2 runtime                                                                                                                                                    | Mac done; Windows pending                  |
| Checks           | Ten required checks passed on Node 22.22.3 (evidence)                                                                                                                                                                                    | Done                                       |
| Review           | Independent review passed with no blocking findings (review)                                                                                                                                                                             | Done                                       |
| Website          | Gated download catalog on forge.cnerd.ai: Mac v0.1.167 published November 25, 2026; Windows stays on v0.1.165 until its v0.1.167 installer is signed                                                                                     | Mac done; Windows pending                  |
| Human acceptance | Owner installs the Mac build and runs one real task                                                                                                                                                                                      | Pending                                    |
