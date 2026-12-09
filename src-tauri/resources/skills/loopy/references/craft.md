# Craft and Validate a Loop

## Craft a loop through an interview

Assume the user is new to loops. Make this a conversation, not a form: ask one
short question at a time in everyday language, incorporate each answer, and do
not repeat questions the user already answered. Do not use terms such as
trigger, success gate, terminal state, guardrail, or persistent state unless
the user asks what they mean.

Start with:

1. "What are you trying to accomplish?"

Then ask only what is still needed:

2. "What would a successful result look like?"
3. "When should it run: when you ask, on a schedule, or after something
   happens?"
4. "What can it look at or change? Is anything off-limits?"
5. "How could the agent check that it worked?"
6. "When should it stop or ask you for help?"

Infer the smallest repeatable action, what to remember, and the final handoff
from the user's answers instead of asking them to design those parts. Keep
unknown details generic rather than filling them in. Stop asking questions once
the remaining details would not change the design materially. As soon as the
outcome and success definition are clear, check whether fresh feedback could
change a later action. If not, offer a one-shot workflow instead of continuing
the loop interview. Follow [find.md](find.md) to search the live catalog early enough to use a strong match
as the scaffold for remaining questions; otherwise craft a new loop.

## Design the feedback cycle

Build every loop around this sequence:

1. **Observe:** Read fresh state and collect the agreed evidence.
2. **Choose:** Select the highest-value in-scope action from explicit criteria.
3. **Act:** Make one bounded, reversible change or produce one candidate.
4. **Verify:** Run the same acceptance check under recorded conditions.
5. **Record:** Save the action, evidence, outcome, and remaining work.
6. **Repeat or stop:** Continue only while progress is measurable and any
   user-set limit remains; otherwise enter a named terminal state.

Apply these rules:

- Make the success gate observable and reproducible. Replace "until happy"
  with a rubric, threshold, benchmark, reviewer decision, or finite scenario
  set whenever possible.
- Define success, clean no-op, blocked, approval-required, exhausted, and
  stagnated outcomes where relevant. Never report an error or exhausted budget
  as success.
- Use a user-supplied limit when one exists. Otherwise use a no-progress stop
  instead of inventing a time, iteration, cost, retry, or scope limit. Name an
  escalation owner only when the user supplied one or it is known from scoped
  context.
- Re-read current state before consequential actions. Do not ship stale code,
  partial artifacts, or assumptions carried from an earlier cycle.
- Preserve unrelated user work. Require explicit approval for destructive,
  irreversible, production, financial, privacy-sensitive, or external-message
  actions.
- Separate the working signal from a fresh acceptance gate when optimizing a
  prompt, model, ranking, or other artifact that could overfit its own metric.
- Use independent verification when the same actor should not both create and
  approve high-impact output.
- Recommend a one-shot workflow instead of manufacturing a loop when no new
  feedback can change the next action.

Crafting or selecting a loop does not run it. Running a loop does not authorize
enabling a schedule, changing production, or sending external messages unless
the user separately grants that authority. Treat publication as a separate
external action with its own preview and approval.

## Validate every crafted loop

Before delivering any discovered, adapted, repaired, or newly crafted loop,
silently trace one complete cycle and repair material weaknesses. Confirm that:

- fresh observations can change the next action; otherwise return a one-shot
  workflow instead of a loop;
- each pass chooses one bounded action, verifies it with observable evidence,
  and records enough state for the next pass or handoff;
- verification is reproducible and, when overfitting or self-approval is a
  risk, separate from the signal used to choose or optimize the action;
- success, clean no-op, blocked, approval-required, and no-progress stops are
  explicit when relevant, with errors never presented as success;
- destructive or consequential actions require the appropriate approval, and
  unrelated work and fresh state are preserved; and
- the design remains grounded in scoped evidence without invented tools,
  schedules, limits, metrics, owners, or permissions.

Do not expose this internal preflight unless the user asks for an audit. If a
material gap cannot be repaired from scoped evidence, ask one short question or
report why the candidate is not ready instead of weakening the standard.

## Deliver the loop

For a Find-only request, return the concise recommendations required by
[find.md](find.md) and stop. For a Discover request, name the compact source evidence
before the loop; cite at least two occurrences whenever claiming repeated work,
and do not quote sensitive thread content. Add that evidence as one short
`Evidence:` line before the format below. Use the format for an adapted or newly
crafted loop.

Keep its internal design private unless the user asks for the detailed
breakdown. Do not print the six-step cycle, field-by-field schema, assumptions
list, or related loops by default. Do not repeat the same information in both
the explanation and prompt.

Return:

```markdown
## [Loop name]

[One sentence explaining what the loop does and when it stops.]

Prompt:

> [One short, self-contained paragraph.]
```

Keep the explanation to one sentence. Make the prompt as short as possible;
prefer fewer than 80 words and exceed that only when safety or correctness
requires it. Include only the needed trigger, action, feedback check, stop rule,
and approval boundary. Omit any part the user does not need.

Use this as a compression guide, not a required script:

> [Do the bounded task.] After each change, [run the available check] and keep
> only improvements. Stop when [goal, limit, or no progress]. Ask before
> [approval-gated action].

Use the user's own terms. Apply the grounding rules above to both the
explanation and prompt. If an unknown detail is essential, ask before
delivering instead of adding an assumptions section.
