# M1 — Dependency security

Source version: **v0.1.138**. Completed local implementation and validation on
2026-10-06, preserving M0's uncommitted changes. Git remains on `main` at
`8f4a4bd72ec9e88f902d89064ab15b59e84933c9`; this is not a frozen release candidate.
No commit, push, installation, credential verification, or publication occurred.

## F03 implementation and disposition

The complete initial JavaScript audit reported 2 critical, 6 high, and 4 moderate
advisory entries. These include multiple affected versions/dependency paths and
must not be described as 12 distinct exploitable application vulnerabilities.

| Dependency                                | Before         | Candidate       | Disposition                                      |
| ----------------------------------------- | -------------- | --------------- | ------------------------------------------------ |
| Vitest and its matching internal packages | 3.2.7          | 4.1.11          | Tested major migration; pinned direct dependency |
| Tinypool                                  | 1.1.1          | Absent          | Removed by Vitest 4's dependency graph           |
| js-yaml                                   | 4.3.1          | 4.3.2           | Compatible security patch                        |
| source-map-js                             | 1.2.1          | 1.2.2           | Compatible security patch                        |
| brace-expansion                           | 1.1.18 / 5.0.9 | 1.1.21 / 5.0.12 | Compatible patches in existing branches          |
| rustls                                    | 0.23.43        | 0.23.45         | Fixes RUSTSEC-2026-0285                          |
| chacha20                                  | 0.10.1, yanked | 0.10.2          | Replaces withdrawn patch with non-yanked patch   |

Vitest 4 supports the existing Node 22 and Vite 7 environment. Its updated worker,
mocking, and assertion dependencies replace the old chain. All 47 existing Vitest
suites and all separate Node suites pass without test exclusions, changed test
expectations, or application runtime changes. No unrelated React, Vite, or
TypeScript versions were upgraded. The existing Vitest include configuration and
generated application contract remain unchanged. Migration reference:
[official Vitest 4 guide](https://v4.vitest.dev/guide/migration.html).

The fresh RustSec scan found a TLS encryption-boundary issue in the reqwest
dependency chain. The compatible patched version is documented in
[RUSTSEC-2026-0285](https://rustsec.org/advisories/RUSTSEC-2026-0285.html).
Cargo's targeted resolution also changed tempfile's existing getrandom dependency
edge from 0.4.3 to the already-locked 0.3.4; neither version was upgraded or removed.
The native tests ran with this exact candidate lockfile.

`pnpm security:dependencies` now audits the **entire** locked JavaScript graph and
fails on moderate, high, or critical advisories. CI runs it before frontend
validation; the draft-release security job runs it before packaging. RustSec's
SHA-pinned audit action now runs in normal CI as well as the draft-release gate.
No advisory ignore list, audit override, or `continue-on-error` was introduced.
The broader packaging/quality/signing changes remain M10 work.

**Candidate result:** complete JavaScript audit: zero advisory entries at every
severity; Rust audit: zero vulnerabilities. F03's dependency fixes and gate changes
are ready for independent review. Informational warnings below remain visible.

## Remaining Rust informational warnings

The advisory database used was commit
`ef6173cbc5c50ec8166f9a5b28f07834144373ee`, last updated 2026-10-03, with 1,290
advisories. Cargo-audit 0.22.2 exited successfully without ignoring advisories.

| Package / advisory                         | Scope and bounded disposition                                                                                                                                                                                    |
| ------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| glib 0.18.5 / RUSTSEC-2024-0429            | Unsound VariantStrIter implementation. The Tauri/GTK dependency is conditional on Linux/BSD, outside this roadmap's Mac/Windows installer targets. It is not fixed here; Linux distribution remains unqualified. |
| proc-macro-error 1.0.4 / RUSTSEC-2024-0370 | Unmaintained build dependency through GTK's gtk3-macros. Same Linux/BSD boundary. Track with the upstream GTK/Tauri dependency path.                                                                             |
| unic-char-property / RUSTSEC-2025-0081     | Unmaintained, through urlpattern/tauri-utils. No patched version is advertised; retain compatibility and track upstream replacement.                                                                             |
| unic-char-range / RUSTSEC-2025-0075        | Same Unicode dependency family and disposition.                                                                                                                                                                  |
| unic-common / RUSTSEC-2025-0080            | Same Unicode dependency family and disposition.                                                                                                                                                                  |
| unic-ucd-ident / RUSTSEC-2025-0100         | Same Unicode dependency family and disposition.                                                                                                                                                                  |
| unic-ucd-version / RUSTSEC-2025-0098       | Same Unicode dependency family and disposition.                                                                                                                                                                  |

These seven warnings are not vulnerability-free platform certification or a hidden
waiver. GTK's target conditions were verified in the resolved Tauri, Wry, and Tao
manifests. Unicode maintenance warnings apply to the retained dependency graph;
changing Tauri's parser family requires a separate compatibility review. RustSec's
audit action reports informational advisories without failing the check, as its
[documented policy](https://github.com/rustsec/audit-check/tree/69366f33c96575abad1ee0dba8212993eecbe998)
states. No global suppression was added; independent Astra review must see them.

## Executed validation

Environment: macOS arm64; Node 22.22.3; pnpm 11.11.0; Rust/Cargo 1.96.1.
Apple-tool commands used the installed Command Line Tools through per-process
`DEVELOPER_DIR`; scanner subprocesses additionally used the actual Command Line
Tools Git executable through `PATH`. No system settings or Xcode license changed.

| Command/check                                                              | Result                                                   |
| -------------------------------------------------------------------------- | -------------------------------------------------------- |
| `pnpm install --frozen-lockfile`                                           | PASS                                                     |
| `pnpm audit --json`                                                        | PASS: zero vulnerabilities across 412 total dependencies |
| `pnpm security:dependencies`                                               | PASS: full graph, no production-only filtering           |
| `cargo-audit audit --file src-tauri/Cargo.lock --db <temporary-db> --json` | PASS: zero vulnerabilities, seven informational warnings |
| `pnpm version:check`                                                       | PASS: v0.1.138                                           |
| `pnpm contract:check`                                                      | PASS: application contract v1                            |
| `pnpm exec tsc --noEmit`                                                   | PASS                                                     |
| `pnpm test`                                                                | PASS: 317 Vitest cases / 47 files; 28 Node cases         |
| `pnpm format`, `pnpm lint`                                                 | PASS                                                     |
| `pnpm security:release`                                                    | PASS: current tracked/non-ignored release tree           |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`          | PASS                                                     |
| `pnpm build --outDir <temporary-output>`                                   | PASS: fresh frontend production build                    |
| Fresh-source locked native bootstrap and tests                             | PASS: 285 library + 9 CLI cases; three ignored           |
| Workflow YAML parsing / full audit scope / Rust gate inspection            | PASS                                                     |
| `git diff --check`                                                         | PASS                                                     |

**639 individual cases passed, zero failed, three intentionally ignored.** The
ignored tests remain two explicit network smoke tests and one retained-fixture
export test. Existing Rust dead-code warnings and Vite's approximately 1 MB main
chunk advisory remain. Frontend output is 1,048.32 KB main JavaScript / 291.66 KB
gzip, with no bundle-splitting change in M1.

## Complete reachable-history secret scan

Official TruffleHog 3.97.4 and cargo-audit 0.22.2 binaries were downloaded only to
temporary storage, with release asset SHA-256 verification before execution.
Their URLs and digests are in the machine-readable evidence. No global tools were
installed. All local detectors, including URI, ran with `--no-verification` and
`--no-update`; no detected credential was contacted or printed.

A disposable full Git mirror retained all **46 reachable commits**. The valid Git
scan processed 42 nonempty commit deltas, 4,212 chunks, and 7,762,063 bytes. The
remaining history consists of three merges and one empty commit. A supplemental
stdin scan streamed `git log --all --format=fuller --patch --diff-merges=separate
--no-ext-diff --no-textconv`, covering all reachable commit metadata and merge
deltas: 1,453 chunks / 19,328,762 bytes. Raw history was not saved to a report.

The raw scanner exits were **183**, requiring review rather than automatic PASS:

- Two URI results are dummy credential-URL rejection assertions in the native
  `normalizes_only_safe_v1_base_urls` and
  `parses_repository_and_tree_urls_without_guessing_slash_refs` unit tests.
  Their historical source, test boundaries, dummy values, and `.is_err()` assertions
  were inspected. No real credential exposure was established.
- The supplemental scan's GitHub result is the public repository commit SHA
  `6f061e8d6cc16c718055abc5d1c2dfdbe82e8f2d`, confirmed against reachable Git objects.
  It is a legacy-token-pattern false positive from streamed patch metadata.

All results and classifications are recorded without secret values. Earlier
zero-byte scans and a bare-repository path failure were rejected as evidence.
The valid scans above replaced them. No new detector exclusion or scanner allowlist
was added; the existing release-workflow scanner configuration was preserved.
Disposition: **no unresolved credential finding**, with the reviewed raw failures
fully disclosed. This remains detection evidence, not proof that secrets never
existed anywhere outside reachable repository history.

## Fresh native build and preserved evidence

The disposable snapshot
`/private/tmp/cnerd-forge-m1-o3ub84hx/native-source` began without target outputs,
sidecars, or node_modules. Registry sources were cached, but no compiled native
output was inherited. After declaring/synchronizing v0.1.138:

```sh
DEVELOPER_DIR=/Library/Developer/CommandLineTools \
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 \
node scripts/stage-cli.mjs --test --offline
```

Initial CLI build: 1m 49s; test compilation: 16.34s. Debug/incremental settings were
limited to this disposable validation to fit available disk space.

- Verified CLI: `/private/tmp/cnerd-forge-m1-o3ub84hx/verified-cli/cnerd`.
- Version: `cnerd 0.1.138 (local contract v1)`; native arm64 Mach-O, 2,551,008 bytes.
- SHA-256: `8d315bc9cbc423d8184b84da246d094715cbc7aecca6af91790834c42c0955e2`.
- Frontend output: `/private/tmp/cnerd-forge-m1-o3ub84hx/frontend-dist`.
- Backup of the M0 starting files, raw advisory JSON, redacted scan results, tool
  provenance, and native/frontend/JavaScript logs:
  `/private/tmp/cnerd-forge-m1-o3ub84hx`.
- Durable review summary: M1-security-evidence.json.

Only the compiler target created by this disposable M1 run was removed after
preserving the verified CLI, hashes, source, and logs. Existing native caches,
M0 evidence, installed applications, production databases, and credentials remain
untouched. Temporary raw logs may be cleared by the operating system; the redacted
machine-readable summary stays in the repository.

## Changed files and rollback boundaries

M1 changes relative to preserved M0:

- `package.json`, `pnpm-lock.yaml`: pinned Vitest migration, narrow transitive
  security patches, full dependency audit command, synchronized patch version.
- `src-tauri/Cargo.lock`: rustls/chacha20 patches, Cargo's resolved tempfile edge,
  root package version; `Cargo.toml` and `tauri.conf.json`: synchronized version.
- `.github/workflows/ci.yml`: full JavaScript audit and RustSec job.
- `.github/workflows/release.yml`: complete JavaScript graph audit.
- `README.md`: validation instructions and expected v0.1.138 asset references.
- This report and `M1-security-evidence.json`.

Review compatible patches separately from the tested Vitest migration and gate
changes. To roll M1 back, restore manifests, lockfiles, workflows, and README
together from the preserved M0 backup; retain M0's unrelated fixes and evidence.
Do not use a wholesale Git reset, delete caches, or discard user data.

## Outstanding delivery gates

Actual updated GitHub CI and Windows execution: **NOT VERIFIED**. No `.app`, DMG,
NSIS installer, signing, or installation was produced or qualified in M1. The
preserved CLI is a validation artifact, not a production desktop release.

macOS: **NO-GO**. Windows: **NO-GO**. The remaining roadmap and independent Astra
review still apply. Stop after M1; the next authorized milestone is M2 only when
the user continues.
