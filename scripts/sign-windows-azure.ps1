param([Parameter(Mandatory)][string]$Path)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Azure Windows signing requires PowerShell 7 on Windows.' }
. (Join-Path $PSScriptRoot 'windows-signature-policy.ps1')
foreach ($name in @('AZURE_SIGNING_ENDPOINT', 'AZURE_SIGNING_ACCOUNT', 'AZURE_SIGNING_PROFILE', 'WINDOWS_CERTIFICATE_SUBJECT')) {
  if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($name))) { throw "Missing signing configuration: $name" }
}
if ($env:AZURE_SIGNING_ENDPOINT -cne 'https://eus.codesigning.azure.net/' -or $env:AZURE_SIGNING_ACCOUNT -cne 'cnerd-forge-signing') {
  throw 'The signing account or endpoint differs from the approved Forge account.'
}
if ($env:AZURE_SIGNING_PROFILE -notmatch '^[a-zA-Z0-9-]+$') { throw 'Invalid certificate profile name.' }
$file = (Get-Item -LiteralPath $Path -ErrorAction Stop).FullName
Assert-ForgeSigningInput -Path $file
Import-Module ArtifactSigning -RequiredVersion 0.1.20 -ErrorAction Stop
$parameters = @{
  Endpoint = $env:AZURE_SIGNING_ENDPOINT
  CodeSigningAccountName = $env:AZURE_SIGNING_ACCOUNT
  CertificateProfileName = $env:AZURE_SIGNING_PROFILE
  Files = $file
  FileDigest = 'SHA256'
  TimestampRfc3161 = 'http://timestamp.acs.microsoft.com'
  TimestampDigest = 'SHA256'
  Description = 'CNerd Forge'
  Timeout = 300
  ExcludeEnvironmentCredential = $true
  ExcludeWorkloadIdentityCredential = $true
  ExcludeManagedIdentityCredential = $true
  ExcludeSharedTokenCacheCredential = $true
  ExcludeVisualStudioCredential = $true
  ExcludeVisualStudioCodeCredential = $true
  ExcludeAzureCliCredential = $false
  ExcludeAzurePowerShellCredential = $true
  ExcludeAzureDeveloperCliCredential = $true
  ExcludeInteractiveBrowserCredential = $true
}
$global:LASTEXITCODE = 0
Invoke-ArtifactSigning @parameters
if ($LASTEXITCODE -ne 0) { throw "Artifact Signing failed: $file" }
Assert-ForgeSignature -Signature (Get-AuthenticodeSignature -LiteralPath $file) -Provider azure -ExpectedPublisher $env:WINDOWS_CERTIFICATE_SUBJECT -Label $file
