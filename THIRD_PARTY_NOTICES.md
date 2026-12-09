# Third-Party Notices

CNerd Forge is licensed under the [Apache License 2.0](LICENSE). The third-party skills below are bundled with the application from `src-tauri/resources/skills/` and keep their own licenses. Every fact here comes from the files named in the table: each skill's `CNERD-PROVENANCE.json`, its `LICENSE` file, and `src-tauri/resources/skills/catalog.json`.

## Bundled third-party skills

| Skill                          | Bundled version | Upstream source                                                                                | Upstream commit                            | License | License text                                                                                                                   |
| ------------------------------ | --------------- | ---------------------------------------------------------------------------------------------- | ------------------------------------------ | ------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Taste Skill                    | 2.1.4           | [Leonxlnx/taste-skill](https://github.com/Leonxlnx/taste-skill), path `skills/taste-skill`     | `6010f91a9935f1c167dfc500fb1a475681892e6b` | MIT     | [`src-tauri/resources/skills/design-taste-frontend/LICENSE`](src-tauri/resources/skills/design-taste-frontend/LICENSE)         |
| REA: Reverse Engineer Anything | 48              | [morluto/rea](https://github.com/morluto/rea), path `.agents/skills/reverse-engineer-anything` | `3d84215bb2dde12b17ca311a6f369301d6a76a78` | MIT     | [`src-tauri/resources/skills/reverse-engineer-anything/LICENSE`](src-tauri/resources/skills/reverse-engineer-anything/LICENSE) |
| Loopy                          | 1.0.2           | [Forward-Future/loopy](https://github.com/Forward-Future/loopy)                                | Not recorded                               | MIT     | [`src-tauri/resources/skills/loopy/LICENSE`](src-tauri/resources/skills/loopy/LICENSE)                                         |

### Taste Skill

Copyright (c) 2026 Leonxlnx. Licensed under the MIT License; the full text is in the license file listed above. The provenance record states that the upstream files are unmodified and that CNERD added only `LICENSE` and `CNERD-PROVENANCE.json`.

### REA: Reverse Engineer Anything

Copyright (c) 2026 morluto. Licensed under the MIT License; the full text is in the license file listed above. The provenance record states that the upstream files are unmodified and that CNERD added only `LICENSE` and `CNERD-PROVENANCE.json`. The skill contains instructions only and needs separately configured REA tools.

### Loopy

Copyright (c) 2026 Forward Future. Licensed under the MIT License; the full upstream license text is in the license file listed above. The provenance record does not name an upstream commit.

## CNERD skills and Team Packs

The other bundled skills (Understand First, Minimal Change, Context Efficiency, Common Sense UI, Operational Integrity, and Build, Deploy, and Install) are recorded in the catalog as CNERD bundled content, not third-party material. No third-party license or provenance record was found in the bundled Team Packs under `src-tauri/resources/team-packs/`.

## Software dependencies

This file does not list the npm and Rust (Cargo) packages that the application is built from. Their licenses are declared in `package.json`, `pnpm-lock.yaml`, `src-tauri/Cargo.toml`, and `src-tauri/Cargo.lock`, and in each package's own distribution.
