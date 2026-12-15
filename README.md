# CNerd Forge

![CNerd Forge. Manage AI agents and skills. Keep them current as new AI models are released.](docs/images/forge-agents-and-skills.png)

**CNerd Forge is an open-source desktop app for managing AI agents and skills across projects.**

When a new large language model (LLM) comes out, use your Forge library to review and update agent instructions and skill bundles. The Agent Updater and Skills Updater compare project copies with your library so you can review differences and publish approved updates to selected projects.

<p>
  <a href="https://forge.cnerd.ai/downloads/"><img src="docs/images/downloads/download-mac.svg" alt="Download for Mac — opens the Forge downloads page" width="248" height="72"></a>
  &nbsp;
  <a href="https://forge.cnerd.ai/downloads/"><img src="docs/images/downloads/download-windows.svg" alt="Download for Windows — opens the Forge downloads page" width="248" height="72"></a>
</p>

[Download for Mac](https://forge.cnerd.ai/downloads/) · [Download for Windows](https://forge.cnerd.ai/downloads/) · [Forge website](https://forge.cnerd.ai/) · [Create agents and skills](#create-agents-and-skills-with-chatgpt) · [Developer guide](DEVELOPMENT.md)

**Download the public preview from the [Forge downloads page](https://forge.cnerd.ai/downloads/).** Choose Mac or Windows on the website and follow the email-verification steps to access your installer. Both buttons open that page so you can check current versions, platform availability, and setup instructions.

Current release: **v0.1.170** for Mac with Apple silicon. Windows x64 stays on v0.1.165 for now. Check the downloads page for the installer version offered for each platform.

## Why Forge

- **Keep projects organized.** Work with local folders or Git repositories, project decisions, and saved session history.
- **Reuse agents and skills.** Create role definitions and portable Team Packs, review their contents, and apply them to projects.
- **Understand the starting context.** Preview a bounded, deterministic file selection and the reasons behind it.
- **Supervise the work.** Inspect streamed activity, proposed changes, permissions, and actions requiring approval.
- **Review the outcome.** Keep execution, verification, human acceptance, and release qualification distinct.
- **See usage in context.** Inspect provider-reported usage where available; Forge does not claim a measured end-to-end cost saving.

[View the feature overview](docs/marketing/exports/cnerd-agent-center-features.png).

Codex is the primary execution path. Additional provider paths have different capabilities: Claude supports the implemented analysis/review flows, and configured OpenAI-compatible endpoints provide read-only sessions. Provider availability does not imply feature parity. Native Team Run launch remains gated; installing a Team Pack does not start agents.

## What's in the current release

The current published release is **v0.1.170** for Mac with Apple silicon. The Windows x64 download is still v0.1.165, which does not include the v0.1.166–v0.1.170 changes listed below. See the [development history](CHANGELOG.md) for details.

**New in v0.1.170 (Mac)**

- **Simple workspace** for agents, skills and teams. It opens by default. **Advanced** keeps the full workspace; schedules and automatic workflows wait until Advanced is selected.
- **Agent Updater and Skills Updater** on the Projects screen.
- **Database schema 3.** Forge backs up the database before the upgrade. Older versions cannot open it afterwards.
- **Startup failures** now show a message and exit instead of closing with no message.
- Simple publishing, skill imports and updater writes are qualified on macOS only.

**Added in v0.1.166–v0.1.167**

- **Automatic client onboarding.** A Client Quality Lead drafts a bounded onboarding plan from your client brief, then a review pass checks it. Plans and reviews are saved in the client folder. Requires Codex CLI 0.155.1 or newer.
- **GitHub menu.** A GitHub menu beside Help opens the Forge source repository.
- **Fixes.** Projects with onboarding history can now be deleted. Deletion is refused while that project's onboarding is running.

The **gold mark icon** on the app, the Mac installer and the Windows setup and uninstall programs arrived in v0.1.165.

**Built-in agents** (available in every project)

| Agent     | What it does                                                               | Access                 |
| --------- | -------------------------------------------------------------------------- | ---------------------- |
| Architect | Sets technical direction, interfaces and risks, and hands off a ready plan | Read-only              |
| Builder   | Makes focused changes and checks the behavior it owns                      | Can edit the workspace |
| Reviewer  | Checks correctness, security, regressions and missing evidence             | Read-only              |
| Tester    | Runs repeatable checks and reports release confidence                      | Can edit the workspace |

You can also use teamless **Standard** chat.

**Bundled skills**

| Skill                          | Version | Type                                                |
| ------------------------------ | ------- | --------------------------------------------------- |
| Understand First               | 1.0.1   | Core                                                |
| Minimal Change                 | 1.0.0   | Core                                                |
| Context Efficiency             | 1.0.0   | Core                                                |
| Common Sense UI                | 1.0.2   | Core                                                |
| Operational Integrity          | 1.1.0   | Core                                                |
| Build, Deploy, and Install     | 1.0.1   | Core                                                |
| Loopy                          | 1.0.2   | Optional (MIT)                                      |
| Taste Skill                    | 2.1.4   | Opt-in (MIT)                                        |
| REA: Reverse Engineer Anything | 48      | Opt-in (MIT); needs separately configured REA tools |

**Bundled Team Packs** (install and apply them from **Agent Teams**; installing a pack does not start agents)

| Team Pack              | Agents | Shared skills |
| ---------------------- | -----: | ------------: |
| Patent Creation        |      8 |             8 |
| Web Design & Marketing |      7 |             4 |
| Executive Strategy     |      5 |             4 |
| Business Operations    |      5 |             4 |
| Sales & Marketing      |      5 |             4 |
| Customer Success       |      5 |             4 |
| Finance                |      5 |             4 |
| People & HR            |      5 |             4 |

## App screenshots

![CNerd Forge project workspace with task composer and session inspector](docs/images/2026-10-15-forge-workspace.jpg)

_Captured from the installed macOS v0.1.152 app on October 15, 2026, with the private project/session list hidden. This illustrates the interface at that version; it does not certify the launch candidate._

[View the captioned gallery](docs/images/README.md) for permissions, scheduled workflows, and Help & About.

## Download and install

The public-preview platform targets are **Mac with Apple silicon** and **Windows x64**. Confirm operating-system requirements, installer versions, and availability on the [Forge downloads page](https://forge.cnerd.ai/downloads/) before downloading. Intel Mac and Linux are not part of this launch's qualification scope; the separate Linux ARM64/GX10 development path is documented in [the GX10 guide](docs/GX10.md).

To download and install:

1. Open the Forge downloads page using the Mac or Windows button above. Choose your platform, complete the website's email-verification steps, and download the installer. Keep its published SHA-256 checksum for verification.
2. Verify the installer before opening it. Use the exact filename and checksum supplied for your download.
3. On Mac, open the DMG and drag **CNerd Forge** to Applications. On Windows, run the setup executable and follow its instructions.
4. Confirm the installed version in **Settings → Help & About** matches your download, then begin with a disposable project.

On Mac, compare the following output with the published SHA-256 value:

```sh
shasum -a 256 "$HOME/Downloads/<exact-installer-filename>.dmg"
```

On Windows, compare the following output with the published SHA-256 value:

```powershell
Get-FileHash -Algorithm SHA256 "$HOME\Downloads\<exact-installer-filename>.exe"
```

Replace the angle-bracket placeholder with the actual filename. If the checksum differs or the operating system reports an unexpected publisher or trust failure, stop and report it through the [Forge contact page](https://cnerd.ai/contact/).

## Your first task

1. Install and sign in to the Codex CLI separately. Forge does not silently install provider runtimes or create credentials. Provider access and usage charges are separate from Forge.
2. Open a local folder or Git repository in Forge. For your first run, use a disposable project without sensitive content.
3. Choose the available Codex provider/model and an agent, or use the teamless chat path. Check the initial context, workspace access, and task limits before starting.
4. Give it one specific task and define how you will check the result. Inspect activity and review any approval request before accepting it.
5. Review the result and run the relevant checks. A provider finishing a turn does not establish that its result is correct.

If the provider is unavailable, check **Settings → Runtime Providers**, the selected runtime's installation, and its sign-in state. Pinned provider/model choices do not silently fall back to another provider.

## Permissions and your data

Forge stores project records and history locally in SQLite. Its deterministic index stores paths, sizes, and lightweight symbols rather than complete file bodies. Saved prompts, messages, tool output, and exports can still contain sensitive project content.

Selected input is sent to your chosen AI provider or configured endpoint. **Local storage does not mean offline AI processing.** Inspect the starting context and provider settings before working with confidential material. The suggested file focus is advisory; an agent may read additional files when its permissions allow it.

Workspace access and native approval boundaries govern supported execution. Destructive actions, credential-sensitive actions, writes outside the selected workspace, and Git push require the applicable approval. Scheduled workflows and saved teams are not a grant of unrestricted autonomy.

Normal and Test profiles separate Forge's saved databases and libraries. Project files and provider sign-ins remain shared; Test is not an execution sandbox. See profile behavior.

## Updates, backup, and recovery

Updates use manual installer replacement; automatic updates are not included. Quit Forge and its CLI sessions, retain a verified backup of the application data, and keep the previous installer before replacing the app. A history export is not a complete database or project backup.

If a database upgrade fails, preserve the database, its WAL/SHM files, and the named pre-upgrade backup. Do not open it with an older application version. Follow the [database recovery guide](docs/pre-release/database-recovery.md).

To uninstall on Mac, move **CNerd Forge.app** from Applications to Trash. On Windows, use **Settings → Apps → Installed apps**. Treat saved application data separately; do not delete it until you have verified the backups you want to retain.

## Create agents and skills with ChatGPT

The **[Agent Team Creation Kit](https://github.com/CNERDAI/cnerd-forge/tree/main/agent-team-kit)** lets you describe a job to ChatGPT, Codex, Claude, or another assistant and receive a reusable team for CNerd Forge. Agents define the team's roles and responsibilities; shared skills provide repeatable instructions the team can use. The result is one portable `.cnerd-team.json` file containing the team, its agents, and its skills.

Use it to turn your requirements into a consistent, importable template without manually creating every agent and skill in the app. The kit includes authoring instructions, a JSON Schema, a complete example, and packaging tools that check the file's structure, references, byte counts, and hashes before import. You can review and edit the installed definitions and reuse the team across projects.

### Copy this prompt into your chat

Replace the bracketed description with your goal, desired roles, skills, and constraints. Use the copy button on this block to grab the complete prompt:

```text
Create a CNerd Forge agent team with reusable skills for:
[Describe what you want the team to do, its desired roles and skills, and any constraints.]

Use the Agent Team Creation Kit:
https://github.com/CNERDAI/cnerd-forge/tree/main/agent-team-kit

Follow AI-INSTRUCTIONS.md and team-pack.schema.json, and use
examples/proposal-team.cnerd-team.json as the format reference.
Include one team lead, appropriate specialist agents, and substantive shared skills.
Use embedded definitions so the pack is portable.
Run the kit's packaging and validation tools, then return a downloadable
.cnerd-team.json file with a brief summary of the team and assumptions.
If you cannot execute code, provide the draft and exact packaging command,
and clearly state that the draft is not yet ready to import.
```

If your assistant cannot access GitHub, attach [AI-INSTRUCTIONS.md](agent-team-kit/AI-INSTRUCTIONS.md), [team-pack.schema.json](agent-team-kit/team-pack.schema.json), and the [complete example](agent-team-kit/examples/proposal-team.cnerd-team.json). The [kit README](agent-team-kit/README.md) includes the packaging commands, and [REQUEST-TEMPLATE.md](agent-team-kit/REQUEST-TEMPLATE.md) provides a standalone request template.

### Import and use your team

1. In CNerd Forge, open **Agent Teams → Create Agent Team → Create with any AI → Choose Team Pack JSON**.
2. Select the generated `.cnerd-team.json` file and review the members, skills, warnings, and conflicts.
3. Choose **Install Team Pack** to save the reusable definitions to your libraries.
4. Choose **Use Team** when you are ready to apply it to a project.

Installing a pack does not start agents or execute tasks. Applying the team to a project is a separate review step.

## Efficiency, with evidence

![CNerd Forge Efficiency: before and after word counts for four bundled skill entrypoints](docs/marketing/cnerd-forge-efficiency.svg)

**CNerd Forge Efficiency.** Smaller task-specific instruction entrypoints, with detailed guidance available when needed. This comparison measures skill-file word counts, not runtime token usage or cost savings. [View the measurement data and scope](docs/marketing/cnerd-forge-efficiency.json) and [read the methodology](docs/marketing/efficiency-methodology.md).

<details>
<summary>Skill instruction sizes: before and after</summary>

| Skill               | v1.0.0 words | v1.0.1 words | Change |
| ------------------- | -----------: | -----------: | -----: |
| Common Sense UI     |        2,247 |          444 | −80.2% |
| Loopy v2            |        2,274 |          529 | −76.7% |
| Operation Integrity |          558 |          685 | +22.8% |
| Understand First    |          507 |          629 | +24.1% |

UI and loop detail moved to on-demand references; alignment and integrity guidance expanded. The two expanded core skills are intentionally larger because they add safety and integrity checks. Counts include each complete `SKILL.md`, including metadata, and exclude supporting references and the two new skills. The 100% reference is the original file size for each skill, not a target.

</details>

## Documentation and support

- [Product requirements](docs/PRD.md)
- [Developer setup and validation](DEVELOPMENT.md)
- [Historical development notes](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Contact CNERD](https://cnerd.ai/contact/)
- [Security policy and private vulnerability reporting](SECURITY.md) — never include secrets or customer data in a public report.

For ordinary bug reports, include the Forge version, operating system/architecture, reproduction steps, and expected versus actual behavior. Remove private paths, account details, credentials, and project content from screenshots and logs.

## License

CNerd Forge is **open source under the [Apache License 2.0](LICENSE)**. See the [NOTICE](NOTICE) file and [trademark policy](TRADEMARKS.md): the license covers the code, not the CNerd Forge name or logo. Bundled third-party materials retain their own licenses and provenance; see the [third-party notices](THIRD_PARTY_NOTICES.md).

Forge is an independent CNERD product. It is not an official OpenAI product.
