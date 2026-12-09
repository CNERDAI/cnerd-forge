# Tutorial study and CNERD implementation decisions

Reviewed 2026-11-01. Inputs: the user's description and complete pasted transcript (approximately 21 minutes), the public EGM repository README, review skill, review-loop skill and harness documentation, egm.dev, and the public course sales page. No original video URL or rendered example assets were supplied. Visual comparisons, timing, model settings and conversion outcomes were therefore not independently observed. The private course's prompts, build systems and automation were not retrieved.

## What is supported, and what remains a claim

EGM is a collection of agent skills/personas implementing planning and fresh review, not a newly trained foundation model. The public repository is under Google's organization, carries Apache-2.0 licensing and says it is not an officially supported Google product. Its documented workflow keeps planning context with the primary agent while reviewers receive the draft and selected sources without the earlier conversation. Fresh review requires host support; lacking that capability must not become a simulated review inside the same thread. [Repository README](https://github.com/google/elephant-goldfish-model/blob/main/README.md).

The claim that thousands of Google engineers use EGM appears on its own site; we did not independently audit adoption. Open-source availability does not make model usage, image/video production, stock assets or hosting free. The source does not justify a universal forty-second review duration or a guaranteed professional first result. [EGM site](https://egm.dev/).

The course's public page advertises a paid private membership. It does not expose the exact five tutorial systems for independent inspection. CNERD can implement the public method and the described requirements without buying a membership, but cannot claim to have obtained or reproduced those private prompts. [Public course page](https://www.skool.com/ai-profit-lab-7462/about).

The upstream review system has more structure than the video's four-reviewer shorthand: it includes multiple review stages, resolution and context-specific standards. The configurable review-loop currently permits up to five rounds and defines convergence rules. CNERD deliberately uses a smaller supervised initial/correction cycle and does not claim exact EGM conformance. [Review skill](https://github.com/google/elephant-goldfish-model/blob/main/skills/egm-review/SKILL.md), [review-loop source](https://github.com/google/elephant-goldfish-model/blob/main/skills/egm-review-loop/SKILL.md).

## Chapter-by-chapter assessment

| Chapter                       | Useful idea in the supplied transcript                       | CNERD interpretation and control                                                                                                         |
| ----------------------------- | ------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------- |
| 0:00 Five side-by-side builds | Compare direct execution with reviewed planning              | Examples are demonstrations. Preserve baseline, brief, settings and effort before drawing causal conclusions.                            |
| 1:10 Release explanation      | Open-source review tooling can be reused                     | Treat plugin availability, host compatibility and model cost separately.                                                                 |
| 1:48 Elephant and goldfish    | Separate context-rich planning from fresh critique           | Pass minimum standalone evidence and explicitly exclude parent conversation.                                                             |
| 2:59 Audience analogy         | Customers do not know internal planning context              | Review exact visible material; do not explain away missing information in the review prompt.                                             |
| 3:31 Clinic plan              | Reviews can catch emergencies, booking races and abuse       | Require a responsible escalation owner, atomic booking, injection boundaries, pilot rollout and off switch; verify implementation later. |
| 5:01 Skills and systems       | Reusable task-specific playbooks reduce repeated prompting   | Create original modular skills and prompts; private course contents remain unavailable.                                                  |
| 7:14 3D website               | Function and fallback matter as much as visual effect        | Working action, truthful offer, mobile/reduced-motion/static fallback and observed form tests.                                           |
| 8:39 Carousel                 | Slides need isolated meaning and readable type               | Inspect each rendered slide at intended display size and qualify estimated benefits.                                                     |
| 10:06 Ads                     | A clear offer and distinct concepts improve critique quality | Use a concept matrix and visible evidence; AI preference scores are not market results.                                                  |
| 11:40 Video                   | Review the storyboard before expensive generation            | Timecode the story, prove status meaning and cause/effect, approve rights/spend, then inspect the real export.                           |
| 13:17 Lead agent              | Source claims, meaningful scores and opt-out state matter    | Synthetic-first implementation, durable suppression, deduplication and draft-only outreach.                                              |
| 15:02 Old/new process         | Front-load decisions when rework is costly                   | Measure total effort including planning, review and corrections, not just generation time.                                               |
| 15:54 Setup                   | Host-specific installation and fresh-agent capability matter | Forge pack import is separate from upstream plugin installation and reviewer execution.                                                  |
| 17:51 Other skills            | Resolution and drift detection close the loop                | Keep finding dispositions and compare actual output with the approved plan.                                                              |
| 18:32 Doubts                  | Tiny tasks do not need a panel                               | Narrow triggers; use ordinary editing for clear small changes.                                                                           |
| 19:38 First week              | Begin with one upcoming deliverable                          | Choose one client pilot with evidence and a measurable acceptance criterion.                                                             |
| 21:25 Recap                   | Planner, reviewer and human have different roles             | Preserve all three responsibilities and record what was actually verified.                                                               |

## Critical reasoning gaps in the demonstration

**The comparison changes more than reviewers.** The reviewed version gets a larger plan, extra explicit requirements, revised copy and more total computation. Those changes can improve results even without a panel. A fair evaluation compares at least direct execution, structured planning alone and structured planning plus fresh review under recorded effort/cost. Blind and randomize output order for evaluation. Avoid attributing every aesthetic difference to EGM.

**AI reviewers are not representative customers.** They can identify contradictions and unclear text, but simulated attention and buyer preferences do not establish demand. The reported ad score movement from 2 to 5.7 is a subjective score ratio, not a conversion increase or revenue multiple. Use the rubric to prioritize fixes; validate business effects with actual audience data.

**Agreement can be correlated.** Several instances of the same model can repeat the same blind spot. Four agreeing reviews do not provide four independent human samples. Different roles help coverage; evidence and deterministic tests matter more than vote counts.

**Planning review does not verify implementation.** A promised fallback can still fail. A storyboard can be clear while the video has corrupted text. A form can look functional without a working backend. The acceptance verifier therefore checks actual output, not just the plan or the provider's success message.

**Questions can still mislead.** Rewriting an unsupported claim as a rhetorical question is not automatically truthful. The video playbook checks implied promises as well as literal assertions.

**A beautiful lead dashboard is not a reliable acquisition system.** Sample pins and generated messages prove neither data rights nor source freshness, suppression durability, send idempotency or CRM correctness. The supplied transcript explicitly identifies sample data, so the kit treats the demonstration as a prototype pattern.

**The human boundary needs an exact object.** “Approved” must identify the plan revision and permitted scope. It cannot silently expand into purchases, publishing, scraping, CRM writes or messaging. Client acceptance and operational delivery authority are separate records.

## What each production system must add

| System        | Minimum specification                                                                   | Evidence before calling it ready                                                                                     |
| ------------- | --------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| Website       | Offer facts, CTA destination, actual integration, device/fallback behavior              | Rendered narrow/desktop views, keyboard path, real test submission, error/reduced-motion/WebGL fallback observations |
| Carousel      | Isolated slide copy, proof IDs, format, caption/alt text                                | Every export inspected at target display size; ordering, overflow, estimates and isolated meaning checked            |
| Ads           | Audience, supported benefit, offer terms, CTA, distinct hypotheses                      | All variants inspected; destination/offer match; no invented testimonials; paid test remains separately authorized   |
| Video         | Timecoded storyboard, claims, rights, shot/voice prompts and CTA                        | Real export playback with sound and muted; timing, caption sync, text, transitions and audio inspected               |
| Lead research | Approved sources, schema, score thresholds, dedupe/suppression states, message evidence | Synthetic tests for duplicates, stale facts, opt-out persistence, injection, retries and unauthorized sending        |

## Fit with Forge

The existing version-1 team pack format already carries bounded agent instructions, shared embedded skill resources, exact file hashes and import conflict review. The kit uses that existing format; it adds no provider-specific domain types or autonomous workflow graph. Source: `docs/team-pack-format.md`, `agent-team-kit/AI-INSTRUCTIONS.md`, `src-tauri/src/team.rs` in the inspected repository.

Native Team Runs are explicitly unavailable in the inspected code pending enforcement of aggregate limits. The pack therefore does not promise a one-click autonomous end-to-end run. It packages reusable definitions, local evidence preparation/checking and a supervised execution protocol. A capable host performs fresh reviews; Forge retains the reusable team and selected project context. Import does not prove runtime isolation or confer trust.

The eight skills use progressive disclosure: discovery descriptions, concise instructions and production references read only when selected. The lead uses compact client memory and source IDs. Audience packets omit private rationale; technical packets carry only relevant excerpts. Deterministic tools handle hashes, package validation and report completeness. No repository-wide context upload is required.

## Recommended acceptance for CNERD

Trial the kit on one synthetic or authorized client landing page. Require an understandable offer, a working test action, one verified failure path, a fresh-review dispatch trace and a human-approved output. Then trial a carousel, followed by ads/video only when assets and budget exist. Lead research comes after suppression and data ownership are established. Record total effort, model usage where available, rework and human findings; unknown usage remains unknown.

The current deliverable is the reusable kit, not five finished client campaigns or a live lead automation. Structural tests and independent simulated behavioral review support a supervised pilot. Actual Forge import, native UI behavior, client production use, human acceptance and release qualification remain separate evidence steps.

## Source record and provenance

- User-provided description and transcript: `Pasted text.txt`, attachment `1d392f0b-dd47-4f13-bc6d-28455887dbb5`. Transcript content was reviewed in full; spoken names/commands may contain transcription errors.
- [EGM README](https://github.com/google/elephant-goldfish-model/blob/main/README.md): model/workflow distinction, human role and review limitations.
- [EGM review](https://github.com/google/elephant-goldfish-model/blob/main/skills/egm-review/SKILL.md) and [review loop](https://github.com/google/elephant-goldfish-model/blob/main/skills/egm-review-loop/SKILL.md): stages, configurable reviewers and bounded resolution semantics.
- [EGM harness documentation](https://github.com/google/elephant-goldfish-model/blob/main/docs/harnesses.md): complete-plugin dependencies and host isolation requirements. Product compatibility changes; verify before installing.
- [egm.dev](https://egm.dev/): public project overview and its adoption claim.
- [Course sales page](https://www.skool.com/ai-profit-lab-7462/about): public membership offering only; private templates unavailable.

Public sources were read through tools on the review date; no upstream code or private course prompt was copied into the kit. These links may change after this review. No Google endorsement or production-effectiveness guarantee is implied.
