# Contributing to CNerd Forge

Contributions that improve CNerd Forge are welcome. Open an issue or pull request with a focused change, explain the intended behavior, and include relevant tests or validation.

Use the bug report and feature request forms when you open an issue. Report vulnerabilities privately as described in the [security policy](SECURITY.md), never in a public issue. Everyone taking part is expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Contributor terms

CNerd Forge is licensed under the [Apache License 2.0](LICENSE). Unless you state otherwise, any contribution you intentionally submit for inclusion is licensed under the same terms, as described in Section 5 of the license, with no additional terms or conditions.

By submitting a contribution you confirm that you have the right to submit it under that license. Do not submit third-party code, generated material, or other content unless you have verified that its license and provenance allow it.

## Development expectations

- Keep changes focused and preserve the provider-neutral architecture.
- Use deterministic code for repository state, persistence, scheduling, permissions, retries, and other reliably computable behavior.
- Preserve the application's approval boundaries for destructive, external, credential-sensitive, and Git push actions.
- Run the formatter, linter, tests, and build checks relevant to the files you change.
- Do not commit secrets, local databases, generated credentials, or private customer data.
- In the pull request, summarize the change and list the checks you ran, as the pull request template asks.
