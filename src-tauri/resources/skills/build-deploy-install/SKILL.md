---
name: build-deploy-install
description: >
  Complete software delivery with versioned builds, deployment to established
  authorized destinations, and verified install links. Use for build-and-deploy
  requests or the delivery handoff from Common Sense UI, Operational Integrity
  (formerly Operation Integrity), and loopy. Cover Mac, Windows, and
  available iOS/Android targets; report unsupported or blocked targets honestly.
---

# Build, Deploy, and Install

Deliver the requested software and give the user a working link to install or
open it. Michael's default delivery preference is to include every existing
supported Mac, Windows, and mobile target when completing software implementation,
unless the current request narrows the scope. Do not add platform support merely
to satisfy this preference.

## Scope and automatic handoff

Common Sense UI, Operational Integrity, and loopy load this skill automatically.
Apply its delivery workflow after authorized software implementation, or when
explicitly asked to build, deploy, release, or provide installers. For analysis,
planning, documentation, skill editing, or read-only reviews, loading this skill
does not start a build or deployment. Respect instructions to stop before release.
Do not recursively invoke the originating skill or rebuild after every loop pass;
perform delivery once the accepted implementation is ready.

Use the destination and authority established for the current project/session.
Proceed with already-authorized actions without asking again. This preference does
not authorize an arbitrary production host, public release, store submission,
credential access, purchase, or destructive operation. If the destination is
unknown, finish reviewable artifacts and ask only for that missing decision.

## Build and preserve

1. Inspect the project's instructions, current worktree, release scripts, target
   configurations, and available build hosts/CI. Preserve unrelated work and
   establish exactly which changes will ship. Never silently publish a dirty
   checkout containing unrelated changes.
2. Declare and synchronize the release version according to project conventions
   before compilation. Keep retries for the same unreleased artifact on that
   version. Follow existing naming conventions; for CNerd Forge, keep the app
   name unversioned and installer filenames versioned.
3. Run the relevant required checks, then build all supported targets using the
   established toolchain or authorized CI. Verify the actual resulting artifacts
   and their versions; do not count a workflow dispatch as a completed build.
4. Before replacing an installed app or deploying, preserve user data and a
   practical rollback point. Prefer an in-place upgrade. Do not uninstall an app
   to update it when that would remove its data. Stop active work safely first.
5. Deploy to the established authorized target, then verify the installed or live
   version and affected behavior. Distinguish a successful build, a valid package,
   successful installation, and actual device/runtime testing.

## Platform coverage

- **Mac:** Build configured Apple Silicon/Intel/universal variants as supported.
  Provide the actual `.dmg` or supported installer plus the unversioned `.app`
  path. Verify signatures and report notarization status accurately.
- **Windows:** Build existing supported architectures on a compatible host or CI.
  Provide the produced `.exe`/`.msi` installer, not the Mac app or source archive.
  If no suitable host/toolchain is available, mark it blocked with the exact
  prerequisite; do not claim that Mac tests validate Windows.
- **Mobile:** Check iOS and Android independently. Build existing targets only.
  Give an installable Android APK or verified distribution link; distinguish an
  AAB upload artifact from a directly installable APK. For iOS, use the project's
  authorized device install or established TestFlight/distribution route. An
  unsigned IPA, simulator app, or local file URL is not a general iPhone install
  link. Preserve device data; report when physical-device testing is unavailable.
- **Other existing targets:** Include configured web/PWA/Linux delivery when in
  scope. A responsive website does not establish native mobile support.

Unsupported targets are not failures and must not trigger new platform ports.
For supported targets blocked by signing, credentials, build hosts, or devices,
complete the other targets and state the specific gap. Never fabricate links,
reuse stale installers as the new version, or weaken security to force delivery.

## Install links and completion

Lead with the release version and verified delivery result. Include a compact
platform table when multiple targets are involved: platform/architecture,
artifact or install link, and status (built, installed, published, blocked, or
unsupported). Report configured targets and any platform the user explicitly
requested. For a web-only project, report web delivery without unrelated native
platform rows. State when an explicitly requested platform is unsupported.

Link directly to an existing installer with an absolute Markdown file link for
local artifacts, or a verified release/download URL for published artifacts.
Label local links as local to this Mac; they are not shareable download URLs.
Use existing authorized hosting for a requested shareable link, and verify the
uploaded artifact/version rather than inventing a URL. Report signing limitations,
checks performed, and any required installation step briefly. Never describe
local deployment as a public release or a pending CI job as a ready installer.
