---
name: understand-first
description: >
  Align intent before planning or acting when the user requests thoughts,
  understanding, confirmation, or a goal checkpoint. Give a compact evidence
  brief, surface material assumptions and tradeoffs, and wait for confirmation.
  Do not reopen alignment after approval to proceed unless material ambiguity
  or goal drift appears. Not for simple factual answers.
metadata:
  version: "1.0.1"
  updated_at: "2026-09-13T19:22:34-04:00"
---

# Understand First

Version: 1.0.1 · Updated: 2026-09-13 19:22:34 EDT (UTC-0400)

## Outcome

Create a compact alignment gate before planning or action so the user and agent agree on the destination, boundaries, and important decisions.

This is a reasoning and confirmation turn, not Plan Mode and not an implementation turn.

## Alignment gate

When this skill applies:

1. Stop before producing an implementation plan or taking action.
2. Use the user's supplied context. Perform read-only inspection only when it is necessary to make the assessment accurate and is already within the request's scope.
3. Do not modify files, write code, run state-changing tools, delegate work, or initiate external actions.
4. Explain, in your own words:
   - the outcome the user appears to want;
   - the problem or opportunity shaping the request;
   - the important constraints, assumptions, ambiguities, and tradeoffs;
   - the direction you currently recommend and why.
5. Ask only questions whose answers could materially change the direction. Prefer a few high-value questions over a questionnaire.
6. State that planning and implementation have not begun, then wait for explicit confirmation or correction.

Adapt the response to the request rather than forcing fixed headings. Be thoughtful but compact; the purpose is to save downstream context and rework.

If the user corrects the interpretation, incorporate the correction and reconfirm the changed understanding before moving forward.

## Boundaries

- Recommendations and tradeoffs are allowed; a step-by-step implementation plan is not.
- Do not turn "give me your thoughts" into permission to implement.
- Do not invent requirements merely to make the brief look complete.
- Separate known facts from inferences and unresolved choices.
- If the user has already given explicit approval to proceed, do not re-open the gate unless new ambiguity or material goal drift appears.

## Goal checkpoint

Use the same discipline when an agent is asked to verify a goal during longer work:

- compare the current work with the last confirmed outcome and boundaries;
- identify evidence of progress, drift, or a changed assumption;
- state the next decision that actually needs confirmation;
- do not broaden scope or continue past a requested approval boundary.

## Model and handoff guidance

Scale investigation and reasoning to ambiguity, impact, and available evidence. A clear local request needs a brief alignment; unfamiliar or consequential flows warrant deeper tracing. Search relevant symbols and callers before expanding the file scope. Stop investigating when further reads would not change the recommendation; disclose unresolved gaps rather than implying complete coverage.

Use one compact, reusable brief rather than repeating an assessment and a separate handoff. Include only what matters:

- desired outcome and observable acceptance criteria;
- affected code paths and reusable capabilities, with evidence locations;
- constraints, authorization boundaries, assumptions, and unresolved choices;
- recommended direction and material tradeoffs.

This brief describes the destination, not implementation steps. After confirmation, carry it forward with the confirmed decisions; refresh evidence when the relevant state changes. Do not create a memory file unless requested or required by an established, authorized project convention.

When routing is available and authorized, use the least expensive adequate reasoning tier, reserving stronger reasoning for material uncertainty or risk. Respect the user's model choice. Do not trigger a separate agent or routing pass just to produce this brief.

Do not claim that a model was switched unless the runtime confirms it. The skill defines the handoff; the surrounding application controls model selection.
