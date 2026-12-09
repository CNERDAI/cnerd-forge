function Assert-ForgeSigningInput {
  param([Parameter(Mandatory)][string]$Path)
  # Tauri signs NSIS plugin DLLs and temporary uninstaller PE files too.
  if ([IO.Path]::GetExtension($Path).ToLowerInvariant() -notin @('.exe', '.dll', '.tmp')) { throw 'Only PE executable and library signing is supported.' }
  $stream = [IO.File]::OpenRead($Path)
  $reader = [IO.BinaryReader]::new($stream)
  try {
    if ($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5A4D) { throw 'Missing DOS header.' }
    $stream.Position = 0x3c
    $offset = $reader.ReadUInt32()
    if ($offset -lt 64 -or $offset + 24 -gt $stream.Length) { throw 'Invalid PE header offset.' }
    $stream.Position = $offset
    if ($reader.ReadUInt32() -ne 0x4550) { throw 'Missing PE signature.' }
  } finally { $reader.Dispose() }
}

function Assert-ForgeSignature {
  param(
    [Parameter(Mandatory)]$Signature,
    [Parameter(Mandatory)][ValidateSet('azure', 'pfx')][string]$Provider,
    [Parameter(Mandatory)][string]$ExpectedPublisher,
    [string]$Label = 'Windows executable'
  )
  if ([string]::IsNullOrWhiteSpace($ExpectedPublisher)) { throw 'Expected publisher identity is required.' }
  if ($Signature.Status -ne 'Valid' -or -not $Signature.SignerCertificate -or -not $Signature.TimeStamperCertificate) {
    throw "Invalid Authenticode signature or missing timestamp: $Label"
  }
  if ($Provider -eq 'azure') {
    # Artifact Signing rotates short-lived certificates. Bind the exact verified
    # certificate subject instead of assuming every signing uses one thumbprint.
    if ($Signature.SignerCertificate.Subject -cne $ExpectedPublisher) { throw "Unexpected Azure publisher: $Label" }
  } elseif ($Signature.SignerCertificate.Thumbprint -ine $ExpectedPublisher) {
    throw "Unexpected certificate thumbprint: $Label"
  }
}
