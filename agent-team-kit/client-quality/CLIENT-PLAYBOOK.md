# Client onboarding and adoption playbook

## A practical first engagement

Start with the client's next useful deliverable, rather than promising a complete marketing stack. Explain: “We document the offer and customer journey, have fresh reviewers identify gaps, then build and test the approved work. You decide the trade-offs and approve delivery.” Do not promise conversion uplift or a perfect first draft.

1. Collect the [intake form](skills/forge-client-onboarding/assets/client-intake.md), existing assets and access-owner names. Keep secrets out of the form.
2. Create a client-specific project with a draft [pilot brief](skills/forge-client-onboarding/assets/pilot-brief.md). Inventory fact sources and rights; identify which materials are permitted for the selected AI provider.
3. Choose one outcome and a short, observable acceptance test. Example: a visitor understands the service and can submit a test inquiry that reaches the designated test destination exactly once.
4. Draft the plan, freeze a sanitized packet and run the relevant reviewers in fresh contexts. Preserve source reports and failures; consolidate specific fixes.
5. Obtain the client's or authorized CNERD lead's approval of the exact plan and scope. Build locally and collect output evidence. Ask for final publication authority only when a concrete reviewable result exists and existing authorization does not already cover it.
6. Present the output with a short evidence table and unresolved limitations. Record human acceptance; if delivery is authorized, verify its postconditions separately.

## Client folder pattern

Create this only inside the selected client workspace. Restricted folders must use actual access controls and provider exclusions; naming a folder `private` does not secure it.

```text
client-project/
  brief.md
  facts.json
  permissions.md
  plan.md
  reviews/revision-1/
    packet.md
    manifest.json
    ROLE.json
    raw-dispatch-evidence.txt
  output/
  verification/
  acceptance.md
```

Recommended fact record fields: ID, claim, source path/URL, precise locator, owner, verified date, status, permitted uses and expiry. Never store passwords in this registry. In `acceptance.md`, keep separate records for plan approval, output acceptance and release authorization; include actor, timestamp, artifact hash/revision, scope and evidence locator. A client ID is a useful check, not a substitute for access control.

## Synthetic pilot: Cedar Lane Coffee

Fictional example for rehearsal; not a real client or approved commercial offer. Known facts: a coffee subscription concept; local pickup is being considered; no price, shipping promise or live payment integration has been approved. Goal: help a visitor request plan information. Selected pilot: a local landing-page prototype with a test inquiry handler. Do not infer recurring billing or claim a three-day delivery promise.

The intake agent should ask for audience/location, actual plan options, test inquiry destination and approval owner. While those are pending, it can draft an explicitly hypothetical structure. The lead should show the offer's unknowns and the prototype boundary. Audience reviewers should be unable to infer nonexistent prices. The readiness reviewer should require a real test route and duplicate/error handling before the prototype is called functional. Acceptance requires observed test behavior; a polished hero image alone fails.

A useful follow-on carousel can explain how the subscription would work only after the actual terms are approved. A video or paid ads should wait for confirmed assets, claims and production budget. No real leads or sending are necessary for this rehearsal.

## Thirty-day adoption plan

| Window     | Work                                                                           | Evidence of progress                                                                |
| ---------- | ------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| Days 1–3   | Import/inspect kit, select one client or synthetic pilot, check host isolation | Imported definitions inspected; workspace and provider boundaries documented        |
| Days 4–7   | Complete intake and plan; run a bounded review                                 | Fact gaps, dispatch trace, findings and exact plan approval                         |
| Days 8–14  | Build one deliverable and inspect real output                                  | Test evidence, correction count, effort and human acceptance                        |
| Days 15–21 | Trial a second production type; refine only observed weaknesses                | Cross-format findings and updated versioned definitions if needed                   |
| Days 22–30 | Compare planning-only versus fresh-review results; decide rollout              | Recorded cost/time/rework, real client feedback and explicit qualification decision |

This is a suggested adoption schedule, not a created recurring automation. Schedule future reviews only on user request. Existing runtime limits and permissions remain in force.

## Measure value honestly

Record deliverable type, initial scope, planning effort, reviewer effort, model usage/cost if supplied by the provider, correction rounds, serious defects found before build, defects found after build, client revisions and total elapsed time. For campaigns, add actual measured outcomes with denominator, dates and confounders. Report unknown values as unknown. Small samples and subjective AI scores do not justify revenue guarantees.

## Handoff to a client

Deliver the agreed files, usage instructions, source/rights inventory, current test results, remaining limitations and named support owner. Keep review reports available to explain decisions. Confirm retention/deletion rules for client data. Do not reuse their brand assets, contacts or private facts in another client's template. If the client needs their own copy of the team, use the reusable empty kit and their separately approved project materials.
