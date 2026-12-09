# Alpha 0.01 — Execution Loop

## Goal

Prove that CNERD Agent Center can act as a clean desktop control surface around a Codex development session.

## Required user flow

1. Launch application.
2. Create project.
3. Choose a local Git repository.
4. Project dashboard displays repo path, branch, and dirty/clean status.
5. Start an agent session.
6. Enter a coding/repository task.
7. Stream the runtime response into the UI.
8. Display runtime actions in a structured activity timeline.
9. Show proposed commands and file diffs.
10. Gate actions that require approval.
11. Persist project/session/run history locally.
12. Reopen application and see prior project/session metadata.

## UI minimum

### Sidebar

- Projects
- Current project
- Sessions

### Main workspace

- conversation/task stream
- activity/tool events
- diff/approval panel

### Status area

- current runtime
- repo branch
- run state
- context/usage telemetry when available

Do not spend Alpha 0.01 building a polished marketplace-style UI.

## Acceptance tests

### Project

- can select a valid Git repo;
- invalid/nonexistent path returns a useful error;
- selected project persists across restart.

### Session

- can start a Codex-backed session;
- can submit a text task;
- response/events stream without freezing UI;
- session can be cancelled.

### Actions

- structured command event can render;
- structured diff event can render;
- approval request can render and receive approve/reject;
- rejection is visible in run history.

### Persistence

- project metadata persists;
- session metadata persists;
- event/run metadata persists;
- secrets are not stored in plain application tables.

### Reliability

- runtime process termination is detected;
- malformed provider event does not crash UI;
- failed session reports an actionable error.

## Non-goals

No free-form multi-agent orchestration. Supervised, template-driven Team Runs with bounded read-only handoffs are supported through the Codex App Server integration.
No scheduler.
No semantic memory.
No cloud.
No alternate provider implementation.
No marketplace.
No autonomous merge/push.
