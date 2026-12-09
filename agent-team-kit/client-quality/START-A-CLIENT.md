# Start a client in Forge

## Automatic route — Forge v0.1.156

1. **Open the client's folder in Forge.** Use a separate folder per client, outside another project's Git repository. For a new project, finish setup with the installed CNERD Client Quality team.
2. **Click Client onboarding** in the top toolbar (clipboard icon). Forge loads `START-HERE.md` if present, or you can paste a short brief: business, customers, goal, offer, available materials and limits. Unknown is fine.
3. **Click Start onboarding.** Forge prepares the plan, runs two fresh independent reviews, makes at most one correction, and returns a single decision page. No manual report transfer is needed.

The window shows progress and offers Cancel. You can close and reopen it without losing the run. The result and evidence are saved in `onboarding/runs/<run-id>/`; previous runs remain intact. **READY-FOR-REVIEW.md** is the decision page.

A ready result asks you to review the proposed scope. If reviewers still disagree after the one correction round, the result explains what needs your judgment. Neither outcome records client approval or starts a website build, publication, purchase or outreach.

Automatic mode uses Forge's fixed onboarding template and restricted fresh Codex sessions. It allows at most six provider calls and 15 minutes, and requires Codex CLI 0.155.1 or newer. It stops with a visible error if the provider, input, limits or persistence cannot be verified. Provider token observations are recorded; they are not a guaranteed dollar-cost ceiling.

## Existing team chats

The eight-agent/eight-skill team remains installed and reusable. “Onboard this client.” in an ordinary team chat still invokes the flexible skill-based workflow; use the **Client onboarding** toolbar control for the native automatic handoff. Existing sessions retain their original snapshots. Start a new team session to pick up the execution-limit fix.

## Older Forge versions

In v0.1.153, use the installed team and short kickoff, then complete fresh review through a supervised Codex handoff. Save returned reports under the client's onboarding folder and ask the lead to reconcile them. Older portable project copies use Builder execution limits; do not assume the master pack limits are enforced there.

The previous rehearsal preserves those limitations. The v0.1.156 test results records the automatic workflow's scope and validation boundary.
