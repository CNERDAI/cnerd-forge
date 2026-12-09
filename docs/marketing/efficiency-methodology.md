# CNerd Forge efficiency chart

## What the chart measures

The chart compares the whitespace-delimited word count of each complete bundled
`SKILL.md` before and after the 2026-09-13 instruction refactor. Supporting
references are excluded so the comparison stays focused on the entrypoint that
is discovered first.

For each skill:

```text
percent of original = updated entrypoint words / original entrypoint words × 100
```

The original entrypoint is shown as **100%** for that skill. This is a historical
size reference, not an efficiency target, quality score, token budget, or claim
about runtime cost.

## Why two skills exceed 100%

Operation Integrity grew from 558 to 685 words (+127 words, or 122.8% of its
original entrypoint). Understand First grew from 507 to 629 words (+122 words,
or 124.1%). The additional text makes the safety contract explicit: scope and
permission boundaries, recovery and data-loss protection, evidence and
postcondition checks, uncertainty handling, and least-expensive-adequate
reasoning guidance.

Those are deliberate safety expansions. A larger entrypoint can still reduce
total work if it prevents retries, unsafe mutations, or ambiguous handoffs, but
this file-size chart does not measure that effect. Loopy v2 is a display label
for the refactored Loopy entrypoint; its bundled metadata remains version 1.0.1.

## How to read the visual

- Blue bars show entrypoints that became smaller after details moved to
  on-demand references.
- Amber bars show core safety entrypoints that became larger to preserve
  integrity and hardened-response behavior.
- The dashed 100% line marks the original per-skill reference.
- Absolute word counts remain visible because percentages across skills are not
  directly comparable when their original sizes differ.

## What a runtime benchmark should measure next

To make a cost or token-efficiency claim, run the same representative prompts
against the old and updated skill sets with the same provider, model, project
fixtures, and permission policy. Record input tokens, output tokens, tool calls,
latency, retries, approval events, task completion, and a small outcome-quality
rubric. Publish the harness version, prompt set, model settings, and raw
receipts alongside the aggregate results. Until then, describe this chart as an
entrypoint-size comparison only.
