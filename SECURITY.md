# Security Policy

## Supported versions

Security fixes are applied to the current `main` branch and the latest packaged release. Older alpha builds are unsupported; upgrade before reporting a problem that may already be resolved.

## Report a vulnerability privately

Use a [private GitHub security advisory](https://github.com/CNERDAI/cnerd-forge/security/advisories/new). Do not open a public issue for a vulnerability, and do not put vulnerability details, credentials, tokens, private source, or customer data in an issue, pull request, discussion, screenshot, or build log.

Include the affected version, operating system, reproduction steps, impact, and any suggested mitigation. Remove or redact sensitive values before attaching logs.

## Credential handling

- Never commit API keys, access tokens, signing certificates, private keys, `.env` files, package-manager credentials, service-account files, or local application databases.
- Keep Codex/OpenAI authentication in the supported Codex CLI authentication store. CNerd Forge must not copy it into this repository or its SQLite data.
- Store release-signing credentials in the operating system keychain or an approved GitHub Actions secret, and grant the narrowest required access.
- If a credential may have entered Git history or a build log, revoke or rotate it immediately. Removing the visible file is not sufficient.

A clean secret scan does not replace review of generated files, logs, prompts, or future commits.

## Automated release checks

Run `pnpm security:release` before packaging. It rejects common credential and private-key patterns, sensitive tracked file types, unpinned GitHub Actions, unsafe workflow triggers, a weakened script CSP, non-draft release configuration, and download links that no longer match the synchronized release version.

The manually triggered desktop release workflow adds a full-history TruffleHog scan plus npm and RustSec advisory checks before either platform package can run. It produces a draft release with SHA-256 files so signing status, platform smoke tests, and the final asset set can be reviewed before publication. These checks reduce accidental exposure and supply-chain risk; they do not replace code review, signing/notarization, or platform installation testing.
