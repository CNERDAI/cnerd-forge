# Windows signing with Azure

The release workflow uses Microsoft Artifact Signing through GitHub OIDC. It
requires an approved Public Trust certificate profile for **CNERD**, the user-confirmed registered publisher name.
Creating the Azure account or redeeming credits does not complete publisher
verification, issue a certificate, or qualify an installer.

## Deployment boundary

- Azure tenant: `83d12300-201a-4397-8dcf-b668150409d8` (CNERD INC).
- Subscription: `d039e37c-5ee7-4bd2-9583-f9fb4ae179bb`.
- Account: `cnerd-forge-signing`, resource group `rg-cnerd-forge-signing`.
- Endpoint: `https://eus.codesigning.azure.net/`.
- GitHub repository: `CNERDAI/CNerdForge` (the private development repository; the public source lives at `CNERDAI/cnerd-forge`).
- GitHub environment: `desktop-release`, restricted to `v*` tags.
- Federated issuer: `https://token.actions.githubusercontent.com`.
- Federated subject: `repo:CNERDAI@338876272/CNerdForge@1348368088:environment:desktop-release`.
- Federated audience: `api://AzureADTokenExchange`.

The repository API reports `use_immutable_subject: true`; keep both permanent IDs
in the subject. A name-only subject would fail authentication.

The dedicated Entra application needs Artifact Signing Certificate Profile
Signer access on the dedicated signing account, or the individual profile when
available. It does not need Contributor, Owner, a client secret, or permissions
to email or other Microsoft Graph data. Registration, federation and the role
grant require the user's specific authorization.

After Microsoft approves the identity and the Public Trust profile exists, set
these variables on the protected GitHub environment:

| Variable                      | Value                                                                    |
| ----------------------------- | ------------------------------------------------------------------------ |
| `AZURE_CLIENT_ID`             | Dedicated application's client ID                                        |
| `AZURE_SIGNING_PROFILE`       | Approved Public Trust profile name                                       |
| `WINDOWS_CERTIFICATE_SUBJECT` | Exact certificate Subject string from the approved profile's certificate |

Do not guess the subject from the company display name. Artifact Signing uses
short-lived certificates; the verifier accepts a valid timestamped certificate
with the exact approved subject even when its thumbprint rotates. PFX-based
verification remains supported for existing callers through its explicit
thumbprint policy, but this release workflow uses Azure.

## Packaging and evidence

Dispatch from an immutable version tag matching the full candidate SHA and
synchronized version. The existing security, native QA and validation gates
run before packaging. The Windows job builds the application and staged CLI,
authenticates with OIDC, signs both payload executables, and configures Tauri's
custom signing command for NSIS installer/uninstaller generation. SHA-256 and
Microsoft's RFC3161 timestamp service are required. Signing failures and
unexpected publishers stop packaging.

The manifest verifier independently checks the application, CLI and final
installer signatures and version. The draft release remains a separate step;
an actual disposable Windows installation, embedded uninstaller signature
check, upgrade, launch and uninstall test are still required for installer
qualification. Signature-policy fixtures validate rejection behavior but do
not establish successful Azure authentication, certificate issuance, or a real
Windows signature.

## Current preparation status

Microsoft completed CNERD publisher verification on November 3, 2026. The
Public Trust profile `cnerd-forge-public` has an active certificate with subject
`CN=CNERD, O=CNERD, L=Olean, S=New York, C=US`. The protected environment is
configured with that exact subject and profile. Restricted OIDC authentication
passed in run `41345109828`; real signing and installer qualification remain
pending for v0.1.163.

The `windows_only` dispatch input preserves the default two-platform route,
but builds only Windows and skips the combined draft when selected. Independent
clean-install and upgrade jobs use disposable hosted Windows machines with no
signing credentials. The upgrade baseline is the pinned, unsigned v0.1.158 CI
diagnostic, not a released Windows installer. They verify installed payload
hashes, exact publisher/timestamps, application/CLI startup and restart, fixture
data preservation, and uninstall. Hosted Windows Server checks do not establish
Windows 11 interactive or SmartScreen acceptance. Private publication requires
review of these reports. The published Mac v0.1.158 and its tag are preserved.

References: [Microsoft OIDC setup](https://github.com/Azure/artifact-signing-action/blob/main/docs/OIDC.md),
[Tauri custom signing](https://v2.tauri.app/distribute/sign/windows/#custom-sign-command).
