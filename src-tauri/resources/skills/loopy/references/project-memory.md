# Loop Project Memory

When running, adapting, discovering, or debriefing a loop inside a software
repository, prefer durable project memory over chat memory.

If the repository contains an `.ai/` directory, inspect the relevant entries
in these files before meaningful repository work when present. Search for the
current scope first; load fuller context when a dependency or unresolved decision
requires it. Do not reload unchanged entries on every pass:

- `.ai/PROJECT_MEMORY.md`
- `.ai/CURRENT_STATE.md`
- `.ai/NEXT_TASK.md`
- `.ai/DECISIONS.md`
- `.ai/KNOWN_ISSUES.md`

After a completed loop run, create or update:

- `.ai/CURRENT_STATE.md` with the latest accurate project status.
- `.ai/NEXT_TASK.md` with the next recommended task.
- `.ai/DECISIONS.md` with material architecture, product, workflow, or
  deployment decisions.
- `.ai/KNOWN_ISSUES.md` with blockers, risks, failing checks, or unresolved
  problems.
- `.ai/RUN_RECEIPTS/YYYY-MM-DD-loop-name.md` with the loop name, scope,
  actions, checks, result, evidence, and stopping reason.

Rules:

- Do not store secrets, credentials, private customer data, access tokens, or
  production data in project memory files.
- If `.ai/` does not exist, ask before creating it unless the user explicitly
  requested persistent project memory.
- Project memory does not authorize deployment, destructive actions, sending
  messages, publishing, or production changes.
- Keep Loopy bounded and evidence-based.
