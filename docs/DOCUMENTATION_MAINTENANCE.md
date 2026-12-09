# CNerd Forge documentation maintenance

Use this checklist after an authorized change or before preparing documentation for review. Follow the current repository instructions in [AGENTS.md](../AGENTS.md). This guide does not expand permission to build, install, run agents, publish releases, or push changes.

## Reusable checklist

- [ ] Confirm the product is **CNerd Forge** and the checkout is **CNERD Agent Center**. Check the repository identity and the native app's Help & About screen before capturing anything.
- [ ] Inspect Git status and preserve unrelated edits. Review the requested changes against the source and existing evidence.
- [ ] Identify affected documentation: [README](../README.md), [PRD](PRD.md), [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md), feature notes, installation instructions, and relevant validation records. Update only the documents whose claims changed.
- [ ] Distinguish source implementation, locally checked behavior, installed app evidence, published assets, and release qualification. Keep historical baselines dated; do not silently replace them with an unverified current claim.
- [ ] Verify version statements against the relevant source metadata or installed app. Documentation-only edits do not require a build or version bump.
- [ ] Check commands, links, prerequisites, permission boundaries, and platform-specific limitations. Keep credentials and private environment values out of examples.
- [ ] When screenshots are requested, capture the actual Forge app. Start with workspace, scheduler, Machine Permissions, and Help & About; add other views only when relevant and safe.
- [ ] Hide private project/session lists. Avoid private chats, team names, file paths, model-server addresses, account details, and credentials. Omit unsafe views or use an already-authorized disposable fixture; do not alter user data to manufacture a clean scene.
- [ ] Inspect every retained image at readable size. Supplement visual review with local OCR and metadata inspection when available. Do not upload images or raw OCR text for privacy checks.
- [ ] Save dated, product-named images in [docs/images](images/README.md), matching the actual image format. Add descriptive alt text and captions that state what is visible and any material limit.
- [ ] Update the gallery and manifest with capture date, displayed app version, dimensions, byte sizes, and SHA-256 hashes. Keep the README's selected examples and PRD reference consistent.
- [ ] Restore temporary navigation changes without starting tasks, saving schedules, changing permissions, or switching profiles solely for documentation.
- [ ] Verify relative links, image references, formatting, hashes, and whitespace. Review the final diff for private data and unintended edits.
- [ ] Report exactly what changed and what was checked. Leave unrelated work intact; follow existing authorization for commit or external publication.

## Future-agent prompt

```text
Update the CNerd Forge README and affected project documentation for:
[Describe the authorized change or documentation goal.]

First confirm that you are in the CNERD Agent Center repository, read its
current AGENTS.md, and inspect Git status. Preserve all unrelated changes.
Follow docs/DOCUMENTATION_MAINTENANCE.md and identify which documents are
actually affected. Verify claims against source and dated evidence. Keep
source, tests, installed behavior, published installers, and release
qualification distinct. Preserve historical baselines and mark evidence dates.

If this request includes screenshots, verify the installed product and version
in CNerd Forge's Help & About. Capture that verified native app. Start with
the relevant views in docs/images/README.md. Hide
private project/session lists and exclude personal paths, private conversations,
team definitions, account details, keys, and server addresses. Omit unsafe views;
do not fabricate UI or run tasks just to populate screenshots. Review each
image visually, check it locally for private text and metadata where possible,
and save dated product-named files with accurate extensions and captions.
Update the gallery, manifest, README examples, and relevant documentation links.
Restore navigation state when finished.

Do not build, install, change permissions, switch profiles, call providers,
create schedules, commit unrelated work, push, or publish solely to refresh
documentation. Use any separate explicit authorization already present.
Validate links, images, hashes, formatting, and the scoped diff. Report changed
files, evidence, and any remaining limits without claiming unperformed checks.
```
