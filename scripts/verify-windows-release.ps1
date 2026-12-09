param([string]$App, [string]$Cli, [string]$Installer, [string]$Version)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Windows release verification requires PowerShell 7 on Windows.' }
. (Join-Path $PSScriptRoot 'windows-signature-policy.ps1')
$provider = if ($env:WINDOWS_SIGNING_PROVIDER) { $env:WINDOWS_SIGNING_PROVIDER } else { 'pfx' }
$expectedPublisher = if ($provider -eq 'azure') { $env:WINDOWS_CERTIFICATE_SUBJECT } else { $env:WINDOWS_CERTIFICATE_THUMBPRINT }
if ([string]::IsNullOrWhiteSpace($expectedPublisher)) { throw 'Expected publisher identity is required.' }
foreach ($file in @($App, $Cli, $Installer)) {
  $signature = Get-AuthenticodeSignature -LiteralPath $file
  Assert-ForgeSignature -Signature $signature -Provider $provider -ExpectedPublisher $expectedPublisher -Label $file
}
$info = (Get-Item -LiteralPath $App).VersionInfo
if ($info.ProductName -ne 'CNerd Forge' -or $info.ProductVersion -ne $Version) { throw 'Windows application identity/version mismatch.' }
