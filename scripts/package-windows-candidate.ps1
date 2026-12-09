$ErrorActionPreference = 'Stop'
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$config = Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json
if ($config.version -ne $version -or $config.productName -ne 'CNerd Forge' -or $config.identifier -ne 'com.cnerd.agentcenter') { throw 'Production identity mismatch.' }
$sourceSha = (git rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $sourceSha -notmatch '^[a-f0-9]{40}$' -or $sourceSha -ne $env:GITHUB_SHA) { throw 'Candidate commit mismatch.' }
function Assert-CleanCandidate {
  $status = git status --porcelain --untracked-files=normal
  if ($LASTEXITCODE -ne 0 -or $status) { throw 'Candidate checkout changed.' }
}
Assert-CleanCandidate
if ($env:TAURI_CONFIG -or $env:CNERD_QA_ROOT) { throw 'Unexpected build configuration override.' }
$env:CNERD_BUILD_TARGET = 'x86_64-pc-windows-msvc'
pnpm version:check
if ($LASTEXITCODE -ne 0) { throw 'Version check failed.' }
node node_modules/@tauri-apps/cli/tauri.js build --ci --target $env:CNERD_BUILD_TARGET --bundles nsis -- --locked
if ($LASTEXITCODE -ne 0) { throw 'Unsigned candidate build failed.' }
Assert-CleanCandidate
$base = "src-tauri/target/$env:CNERD_BUILD_TARGET/release"
$app = Join-Path $base 'cnerd-agent-center.exe'
$cli = "src-tauri/binaries/cnerd-$env:CNERD_BUILD_TARGET.exe"
foreach ($file in @($app, $cli)) {
  $bytes = [IO.File]::ReadAllBytes((Resolve-Path $file))
  if ($bytes.Length -lt 64 -or $bytes[0] -ne 0x4d -or $bytes[1] -ne 0x5a) { throw "Missing PE header: $file" }
  $offset = [BitConverter]::ToInt32($bytes, 0x3c)
  if ($offset -lt 0 -or $offset + 6 -gt $bytes.Length -or [BitConverter]::ToUInt32($bytes, $offset) -ne 0x4550 -or [BitConverter]::ToUInt16($bytes, $offset + 4) -ne 0x8664) { throw "Expected native x64 executable: $file" }
}
$info = (Get-Item $app).VersionInfo
if ($info.ProductName -ne 'CNerd Forge' -or $info.ProductVersion -ne $version) { throw 'Application identity/version mismatch.' }
$cliVersion = (& $cli --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $cliVersion -ne "cnerd $version (local contract v1)") { throw 'CLI identity/version mismatch.' }
$installers = @(Get-ChildItem (Join-Path $base 'bundle/nsis') -Filter '*-setup.exe' | Where-Object Name -Match ([regex]::Escape($version)))
if ($installers.Count -ne 1) { throw 'Expected exactly one current installer.' }
$installer = $installers[0]
foreach ($file in @($app, $cli, $installer.FullName)) {
  if ((Get-AuthenticodeSignature -LiteralPath $file).Status -ne 'NotSigned') { throw "Unexpected signature state for unsigned candidate: $file" }
}
$stage = 'artifacts/unsigned-candidate'
if (Test-Path $stage) { throw 'Candidate output already exists.' }
New-Item -ItemType Directory -Path $stage -Force | Out-Null
$name = "CNerd-Forge_$($version)_$($sourceSha.Substring(0,12))_windows_x64-unsigned-setup.exe"
$destination = Join-Path $stage $name
Copy-Item -LiteralPath $installer.FullName -Destination $destination
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $destination).Hash.ToLowerInvariant()
[IO.File]::WriteAllText((Join-Path $stage "$name.sha256"), "$hash  $name`n", [Text.UTF8Encoding]::new($false))
$manifest = [ordered]@{
  schemaVersion = 1
  version = $version
  sourceSha = $sourceSha
  productName = 'CNerd Forge'
  architecture = 'x86_64'
  signing = 'unsigned'
  installerQualification = 'not verified'
  distribution = 'private CI diagnostic artifact; not a qualified release'
  workflowRun = "$env:GITHUB_SERVER_URL/$env:GITHUB_REPOSITORY/actions/runs/$env:GITHUB_RUN_ID"
  installer = @{ name = $name; sha256 = $hash; bytes = (Get-Item $destination).Length }
  appSha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $app).Hash.ToLowerInvariant()
  cliSha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $cli).Hash.ToLowerInvariant()
}
$manifest | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $stage 'manifest.json')
Write-Host 'Unsigned candidate retained for verification. Trusted signing and installer qualification remain required.'
