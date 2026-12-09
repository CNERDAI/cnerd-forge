$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'windows-signature-policy.ps1')
$passed = 0
function Check-SignatureCase {
  param([string]$Name, [scriptblock]$Action, [bool]$ShouldPass)
  $succeeded = $false
  try { & $Action; $succeeded = $true } catch { if ($ShouldPass) { throw } }
  if ($succeeded -ne $ShouldPass) { throw "Incorrect signing-policy outcome: $Name" }
  $script:passed++
  Write-Output "PASS: $Name"
}
function New-SignatureFixture {
  param([string]$Status = 'Valid', [string]$Subject = 'CN=CNERD INC, C=US', [string]$Thumbprint = 'AAA', [bool]$Timestamp = $true)
  return [pscustomobject]@{Status=$Status;SignerCertificate=[pscustomobject]@{Subject=$Subject;Thumbprint=$Thumbprint};TimeStamperCertificate=$(if ($Timestamp) { [pscustomobject]@{Subject='Timestamp authority'} } else { $null })}
}
Check-SignatureCase 'Verified Azure subject accepts certificate rotation' { Assert-ForgeSignature (New-SignatureFixture -Thumbprint 'BBB') azure 'CN=CNERD INC, C=US' } $true
Check-SignatureCase 'Different Azure publisher rejected' { Assert-ForgeSignature (New-SignatureFixture -Subject 'CN=OTHER INC, C=US') azure 'CN=CNERD INC, C=US' } $false
Check-SignatureCase 'Unsigned executable rejected' { Assert-ForgeSignature (New-SignatureFixture -Status 'NotSigned') azure 'CN=CNERD INC, C=US' } $false
Check-SignatureCase 'Untrusted certificate rejected' { Assert-ForgeSignature (New-SignatureFixture -Status 'NotTrusted') azure 'CN=CNERD INC, C=US' } $false
Check-SignatureCase 'Tampered executable rejected' { Assert-ForgeSignature (New-SignatureFixture -Status 'HashMismatch') azure 'CN=CNERD INC, C=US' } $false
Check-SignatureCase 'Missing timestamp rejected' { Assert-ForgeSignature (New-SignatureFixture -Timestamp $false) azure 'CN=CNERD INC, C=US' } $false
Check-SignatureCase 'PFX expected thumbprint accepted' { Assert-ForgeSignature (New-SignatureFixture) pfx 'AAA' } $true
Check-SignatureCase 'PFX unexpected thumbprint rejected' { Assert-ForgeSignature (New-SignatureFixture) pfx 'BBB' } $false
Check-SignatureCase 'Empty publisher rejected' { Assert-ForgeSignature (New-SignatureFixture) azure ' ' } $false
Check-SignatureCase 'Unknown provider rejected' { Assert-ForgeSignature (New-SignatureFixture) unknown 'AAA' } $false
$fixtureRoot = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
New-Item -ItemType Directory $fixtureRoot | Out-Null
try {
  $bytes = [byte[]]::new(128)
  $bytes[0] = 0x4d; $bytes[1] = 0x5a; $bytes[0x3c] = 64
  $bytes[64] = 0x50; $bytes[65] = 0x45
  foreach ($extension in @('exe', 'dll', 'tmp', 'ps1')) { [IO.File]::WriteAllBytes((Join-Path $fixtureRoot "fixture.$extension"), $bytes) }
  Check-SignatureCase 'PE executable accepted for signing' { Assert-ForgeSigningInput (Join-Path $fixtureRoot 'fixture.exe') } $true
  Check-SignatureCase 'PE NSIS plugin DLL accepted for signing' { Assert-ForgeSigningInput (Join-Path $fixtureRoot 'fixture.dll') } $true
  Check-SignatureCase 'PE temporary NSIS uninstaller accepted' { Assert-ForgeSigningInput (Join-Path $fixtureRoot 'fixture.tmp') } $true
  Check-SignatureCase 'Script extension rejected despite PE bytes' { Assert-ForgeSigningInput (Join-Path $fixtureRoot 'fixture.ps1') } $false
  [IO.File]::WriteAllText((Join-Path $fixtureRoot 'not-pe.dll'), 'not a portable executable')
  Check-SignatureCase 'Non-PE DLL rejected' { Assert-ForgeSigningInput (Join-Path $fixtureRoot 'not-pe.dll') } $false
  $bytes[0x3c] = 127
  [IO.File]::WriteAllBytes((Join-Path $fixtureRoot 'bad-offset.exe'), $bytes)
  Check-SignatureCase 'Truncated PE header rejected' { Assert-ForgeSigningInput (Join-Path $fixtureRoot 'bad-offset.exe') } $false
} finally { Remove-Item -LiteralPath $fixtureRoot -Recurse -Force }
Write-Output "$passed signature-policy cases passed. Real Authenticode signing still requires Windows and the approved Azure profile."
