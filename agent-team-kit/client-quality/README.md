# CNERD Client Quality Kit v1.0.2

An original CNERD implementation of plan → fresh review → human decision → build → verify, for Forge client onboarding and production. Contains eight agent definitions, eight skills, five production playbooks, prompts, client forms and deterministic packet helpers. Definition status: **draft for supervised trials**, not client-accepted or release-qualified.

For the shortest operating instructions, use [Start a client](START-A-CLIENT.md).

## Everyday use — three steps

1. Open a separate folder for the client in Forge and choose **Use Team** for **CNERD Client Quality — Plan, Review, Build**.
2. Add existing client notes, or fill the short [START-HERE form](skills/forge-client-onboarding/assets/START-HERE.md).
3. Select **Client Quality Lead** and say **Onboard this client.**

The lead organizes the evidence and returns one `onboarding/READY-FOR-REVIEW.md` decision page. You answer essential questions and approve the proposed scope; the agent handles the supporting worksheets. Fresh review still requires a host that actually supports isolated reviewers.

## Initial installation in Forge

1. Import `CNERD-Client-Quality-1.0.2.cnerd-team.json` through **Agent Teams → Create Agent Team → Create with any AI → Choose Team Pack JSON**.
2. Inspect the eight members, embedded skills, script warnings and any name conflicts. Install the reusable definitions, then choose **Use Team** for the selected client project. Import and project application are separate actions. Do not give the team access to other client projects.
3. Start with the onboarding prompt below. Select only relevant skills for the task; the version-1 pack shares them across the team rather than assigning them per agent.
4. For fresh Goldfish review, use a capable Codex host with no-parent-history subagents. Forge's native Team Runs are disabled in the inspected v0.1.155 source. Shared Discussions are not evidence of fresh reviewer isolation. This kit does not bypass that restriction.
5. Record plan approval, create the local deliverable, verify the actual output, then obtain human acceptance and any missing delivery authority.

The kit version is v1.0.2; v1.0.0 and v1.0.1 are retained as prior packages. Installing the kit does not replace the Forge application binary or globally install Codex skills. See the scoped installation/test receipt for the actual installed app version and verified library state.

## Agents

| Agent                       | Job                                                          | Access          |
| --------------------------- | ------------------------------------------------------------ | --------------- |
| Client Quality Lead         | Plan, reconcile findings, produce authorized local artifacts | Workspace write |
| Client Intake Analyst       | Brief, evidence, permissions and pilot                       | Read only       |
| Cold Scroller Reviewer      | Immediate visible-message comprehension                      | Read only       |
| First-Time Visitor Reviewer | Missing context and clear sequence                           | Read only       |
| Evidence Skeptic Reviewer   | Claims, sources and implied promises                         | Read only       |
| Buyer Journey Reviewer      | Offer, objections and next action                            | Read only       |
| Delivery Readiness Reviewer | Buildability, failure modes and tests                        | Read only       |
| Acceptance Verifier         | Output-to-plan comparison and evidence                       | Read only       |

Do not run the whole roster on every task. Audience profile uses four reviewers; delivery profile uses three. Intake and acceptance are separate supervised stages. Maximum two reviewers concurrently, no nested delegation, initial plus one correction round. Limits in definitions are operating limits; host enforcement must be verified before automation.

## Skills

| Skill                     | Use                                                                |
| ------------------------- | ------------------------------------------------------------------ |
| `forge-plan-review`       | Compact plan, isolated packets, bounded reviews and human decision |
| `forge-audience-check`    | Scroller/newcomer/skeptic/buyer review and honest comparison       |
| `forge-client-onboarding` | Client intake, fact registry, scoped pilot and acceptance          |
| `forge-website-system`    | Landing page/optional 3D, working actions and fallback checks      |
| `forge-carousel-system`   | Independent slide meaning, readable exports and captions           |
| `forge-ad-system`         | Intentional creative variants, supported claims and test plan      |
| `forge-video-storyboard`  | Storyboard gate, production prompts and export verification        |
| `forge-leadgen-system`    | Sourced lead research, deterministic scoring and suppression       |

## First client prompt

> Use Forge Client Onboarding and Forge Plan Review for this client project. Read the client-provided materials in the selected workspace. Create the client brief, facts register, permissions matrix and one measurable pilot. Mark missing information and ask only questions that affect scope. Propose the most useful first deliverable; do not assume we need all five. Prepare a sanitized review packet, use fresh read-only reviewers if the host supports isolation, and bring me a concrete plan for approval. Keep client facts out of shared reusable memory. Produce local drafts only within existing authority; do not publish or contact anyone.

For copy/paste production and reviewer prompts see [PROMPTS.md](PROMPTS.md). For the research and tutorial assessment see [STUDY.md](STUDY.md). For a realistic pilot and 30-day adoption plan see [CLIENT-PLAYBOOK.md](CLIENT-PLAYBOOK.md).

## Local packet helper

Requires Node.js 18+. Run from the selected client workspace. Replace the script path with its real installed/extracted location. The helper is embedded in the Plan Review skill.

```sh
node /absolute/path/to/forge-plan-review/scripts/review-packet.mjs prepare approved-visible-packet.md reviews/revision-1 client-slug audience
node /absolute/path/to/forge-plan-review/scripts/review-packet.mjs check reviews/revision-1
```

For technical review use `delivery` instead of `audience`. Choose one helper profile for a review round; do not run both profiles as one round because that exceeds the four-reviewer limit. For a mixed panel (such as newcomer + buyer + readiness), use direct supervised dispatch with a separate visible-content packet for audience roles and a technical packet for readiness, recording each packet hash manually. The helper does not check mixed panels. Do not expose private planning rationale to audience reviewers. `prepare` creates a new directory, packet hash, manifest and incomplete report templates; it refuses to overwrite runs or write outside the working workspace. It performs no redaction, model calls, dispatch, credential access or external actions. Sanitize before invoking it. It automates packaging and mechanical evidence checks, not the complete model workflow.

After actual fresh reviews, the lead saves each returned report as `ROLE.json`, following its `ROLE.template.json` structure. Preserve the raw report and tool dispatch transcript separately. Populate `isolation.evidence` with a truthful dispatch record locator (host/tool, fresh option, session ID, exact inputs and time); do not invent attestations. Include finding ID, severity, location, observation, consequence, correction and evidence. Failed/missing reports remain not-run. Templates cannot pass by themselves.

`check` exits nonzero for stale packets, missing reviewers, shared session identities, malformed results, insufficient evidence or blocker/major findings. A passing result is only **mechanically-complete**. Its inputs are local editable attestations; it is not a security boundary or proof of independent thought. Human approval, real testing and acceptance are separate. A changed packet needs a new revision and fresh reports. If the human accepts a trade-off, preserve that decision separately without editing the finding to manufacture a pass.

## Package maintenance and validation

From the Forge repository root:

```sh
node agent-team-kit/client-quality/package.mjs /tmp/CNERD-Client-Quality-1.0.2.cnerd-team.json
node agent-team-kit/team-pack.mjs validate /tmp/CNERD-Client-Quality-1.0.2.cnerd-team.json
node --test agent-team-kit/client-quality/client-quality.test.mjs agent-team-kit/team-pack.test.mjs
```

The output must not already exist. Packaging includes all skill resources and calculates exact byte counts and SHA-256 values using Forge's existing validator. To revise published definitions, update `packVersion` in `package.mjs`, repackage under a new filename, and rerun review/evidence. Keep prior accepted packs available for rollback. Import will still check destination conflicts and risk warnings.

This is original CNERD content informed by the public EGM approach and the supplied transcript. It is not Google's plugin, an official Google product, or a copy of the creator's private course. Installing upstream EGM is optional and separate; upstream instructions require its whole plugin, not isolated copied skills. See source links and availability limits in the study.
