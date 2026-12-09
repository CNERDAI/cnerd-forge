param(
  [Parameter(Mandatory)][ValidateSet('clean', 'upgrade')][string]$Scenario,
  [Parameter(Mandatory)][string]$CandidateDirectory,
  [string]$BaselineDirectory
)
$ErrorActionPreference = 'Stop'
# Never run against a developer's installed app or credentials. Each CI matrix
# case gets its own disposable hosted Windows machine and normal user profile.
if (-not $IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
  throw 'Installer qualification is restricted to disposable GitHub-hosted Windows runners.'
}
. (Join-Path $PSScriptRoot 'windows-signature-policy.ps1')
$subject = 'CN=CNERD, O=CNERD, L=Olean, S=New York, C=US'
$evidence = Join-Path (Get-Location) 'artifacts/installation/evidence'
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
$install = Join-Path $env:RUNNER_TEMP 'CNerd Forge qualification'
$data = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'com.cnerd.agentcenter'
$registry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CNerd Forge'
$shortcuts = @(
  (Join-Path ([Environment]::GetFolderPath('Programs')) 'CNerd Forge.lnk'),
  (Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'CNerd Forge.lnk')
)
$report = [ordered]@{
  scenario = $Scenario
  sourceSha = $env:CNERD_CANDIDATE_SHA
  version = $env:CNERD_CANDIDATE_VERSION
  platform = [Environment]::OSVersion.VersionString
  isolation = 'Disposable GitHub-hosted Windows runner; no signing environment or OIDC token'
  passed = $false
  checks = @()
  limitations = @('Windows Server 2022 automation; Windows 11 interactive installation and SmartScreen acceptance are unverified.', 'Upgrade baseline is a private unsigned diagnostic, never a distributed release.', 'Fixture project is inserted into the disposable database, not created through the UI.', 'Provider authentication and live agent execution are not tested.')
}
$appProcess = $null
function Check([string]$name) { $report.checks += $name; Write-Host "PASS: $name" }
function Hash([string]$file) { (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() }
function Run-Installer([string]$file, [string[]]$arguments) {
  $process = Start-Process -FilePath $file -ArgumentList $arguments -PassThru
  if (-not $process.WaitForExit(180000)) { $process.Kill($true); throw 'Installer exceeded three minutes.' }
  if ($process.ExitCode -ne 0) { throw "Installer returned $($process.ExitCode)." }
}
function Invoke-InstalledForgeCli([string[]]$arguments) {
  $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $install 'cnerd.exe'))
  $start.UseShellExecute = $false
  $start.RedirectStandardOutput = $true
  $start.RedirectStandardError = $true
  foreach ($argument in $arguments) { $start.ArgumentList.Add($argument) }
  $process = [Diagnostics.Process]::Start($start)
  $stdout = $process.StandardOutput.ReadToEndAsync()
  $stderr = $process.StandardError.ReadToEndAsync()
  if (-not $process.WaitForExit(10000)) { $process.Kill($true); throw 'Installed CLI timed out.' }
  if ($process.ExitCode -ne 0) { throw "Installed CLI failed: $($stderr.GetAwaiter().GetResult())" }
  return $stdout.GetAwaiter().GetResult()
}
function Launch([string]$expectedVersion, [string]$phase) {
  $script:appProcess = Start-Process -FilePath (Join-Path $install 'cnerd-agent-center.exe') -PassThru
  $deadline = [DateTime]::UtcNow.AddSeconds(90)
  $lastError = ''
  do {
    if ($script:appProcess.HasExited) { throw "Installed app exited during $phase with $($script:appProcess.ExitCode)." }
    try {
      $status = (Invoke-InstalledForgeCli -Arguments @('status', '--json')) | ConvertFrom-Json
      if ($status.appVersion -ne $expectedVersion) { throw "Unexpected running version $($status.appVersion)." }
      $status | ConvertTo-Json -Depth 12 | Set-Content (Join-Path $evidence "$phase-status.json")
      Check "$phase installed app/CLI ready at $expectedVersion"
      return
    } catch { $lastError = $_.Exception.Message }
    Start-Sleep -Seconds 1
  } while ([DateTime]::UtcNow -lt $deadline)
  throw "Installed app not ready: $lastError"
}
function Close-App {
  if ($script:appProcess -and -not $script:appProcess.HasExited) {
    if (-not $script:appProcess.CloseMainWindow()) { throw 'Installed app has no closable main window.' }
    if (-not $script:appProcess.WaitForExit(30000)) { throw 'Installed app did not shut down gracefully.' }
  }
  $script:appProcess = $null
}
try {
  if ((Test-Path $install) -or (Test-Path $data) -or (Test-Path $registry) -or (Get-Process -Name cnerd-agent-center -ErrorAction SilentlyContinue)) {
    throw 'Fresh runner precondition failed: existing Forge install, data, registration or process.'
  }
  if ($shortcuts | Where-Object { Test-Path -LiteralPath $_ }) { throw 'Fresh runner precondition failed: existing Forge shortcuts.' }
  if (Get-ChildItem Env: | Where-Object Name -Like 'CNERD_QA_*') { throw 'Production qualification cannot use QA overrides.' }
  $manifest = Get-Content (Join-Path $CandidateDirectory 'manifest.json') -Raw | ConvertFrom-Json
  if ($manifest.sourceSha -cne $env:CNERD_CANDIDATE_SHA -or $manifest.version -cne $env:CNERD_CANDIDATE_VERSION -or $manifest.target -cne 'x86_64-pc-windows-msvc' -or $manifest.qualification -cne 'signed-platform-package' -or $manifest.artifacts.Count -ne 1) {
    throw 'Candidate manifest is not bound to the dispatched Windows release.'
  }
  $artifact = $manifest.artifacts[0]
  if ([IO.Path]::GetFileName($artifact.name) -cne $artifact.name) { throw 'Unsafe installer name.' }
  $installer = (Resolve-Path (Join-Path $CandidateDirectory $artifact.name)).Path
  if ((Hash $installer) -cne $artifact.sha256 -or (Get-Item $installer).Length -ne $artifact.bytes) { throw 'Candidate installer hash/size mismatch.' }
  Assert-ForgeSignature -Signature (Get-AuthenticodeSignature $installer) -Provider azure -ExpectedPublisher $subject -Label 'Candidate installer'
  Check 'candidate installer exact publisher, valid signature, timestamp and SHA256'
  if ($Scenario -eq 'upgrade') {
    $baseline = (Resolve-Path (Join-Path $BaselineDirectory 'CNerd-Forge_0.1.158_c562532216db_windows_x64-unsigned-setup.exe')).Path
    if ((Hash $baseline) -cne '98485a8d46811d3b17c2fdd972f03bb8d8782fb4b09bcdbced628aa43e3d2b25') { throw 'Pinned v0.1.158 baseline hash mismatch.' }
    Run-Installer $baseline @('/S', "/D=$install")
    if ((Hash (Join-Path $install 'cnerd-agent-center.exe')) -cne 'a5c132d54a43ed9ff5b1f9610d2f86096a0e63de6eaa4d42fd4f9ecd9f50e330' -or (Hash (Join-Path $install 'cnerd.exe')) -cne '342d130e17cef537680817c147975770446d5102abbf7194c2ea8d8708fa9b18') { throw 'Installed baseline payload mismatch.' }
    Launch '0.1.158' 'baseline'
    Close-App
    $fixture = Join-Path $env:RUNNER_TEMP 'forge-preserved-project'
    New-Item -ItemType Directory $fixture | Out-Null
    git -C $fixture init --initial-branch=main
    if ($LASTEXITCODE -ne 0) { throw 'Fixture Git initialization failed.' }
    $database = Join-Path $data 'agent-center.sqlite3'
    @'
import sqlite3,sys
c=sqlite3.connect(sys.argv[1])
c.execute("INSERT INTO projects(id,name,workspace_path,branch,created_at,updated_at,default_provider_id) VALUES(?,?,?,?,?,?,?)", ('release-upgrade-fixture','Preserved upgrade project',sys.argv[2],'main','2026-11-03','2026-11-03','codex'))
c.execute("INSERT INTO settings(key,value) VALUES(?,?)", ('release-qualification-sentinel','preserve-through-upgrade'))
c.commit()
c.close()
'@ | python - $database $fixture
    if ($LASTEXITCODE -ne 0) { throw 'Fixture database preparation failed.' }
    Set-Content (Join-Path $data 'installer-preservation.txt') 'preserve-through-upgrade'
    Check 'pinned v0.1.158 installed and launched; disposable persisted fixture prepared'
  }
  Run-Installer $installer @('/S', "/D=$install")
  $app = Join-Path $install 'cnerd-agent-center.exe'
  $cli = Join-Path $install 'cnerd.exe'
  if ((Hash $app) -cne $manifest.executableSha256.app -or (Hash $cli) -cne $manifest.executableSha256.cli) { throw 'Installed payload differs from signed build.' }
  $uninstallers = @(Get-ChildItem $install -Filter '*uninstall*.exe')
  if ($uninstallers.Count -ne 1) { throw 'Expected exactly one installed uninstaller.' }
  foreach ($file in @($app, $cli, $uninstallers[0].FullName)) {
    $signature = Get-AuthenticodeSignature -LiteralPath $file
    Assert-ForgeSignature -Signature $signature -Provider azure -ExpectedPublisher $subject -Label $file
    $report.checks += "timestamped CNERD signature: $([IO.Path]::GetFileName($file))"
  }
  $registration = Get-ItemProperty -LiteralPath $registry
  if ($registration.DisplayName -cne 'CNerd Forge' -or $registration.DisplayVersion -cne $manifest.version -or $registration.InstallLocation.Trim('"') -ine $install -or $registration.UninstallString.Trim('"') -ine $uninstallers[0].FullName) { throw 'Installed Add/Remove Programs registration differs.' }
  $shell = New-Object -ComObject WScript.Shell
  foreach ($shortcut in $shortcuts) {
    if (-not (Test-Path -LiteralPath $shortcut) -or $shell.CreateShortcut($shortcut).TargetPath -ine $app) { throw "Missing or incorrect installed shortcut: $shortcut" }
  }
  Check 'Add/Remove Programs identity and Start Menu/Desktop shortcut targets'
  $info = (Get-Item $app).VersionInfo
  if ($info.ProductVersion -cne $manifest.version -or $info.ProductName -cne 'CNerd Forge') { throw 'Installed version/product identity differs.' }
  if ((Invoke-InstalledForgeCli -Arguments @('--version')).Trim() -cne "cnerd $($manifest.version) (local contract v1)") { throw 'Installed CLI version differs.' }
  Check 'installed app and CLI match manifest hashes and version'
  Launch $manifest.version 'candidate'
  $projects = (Invoke-InstalledForgeCli -Arguments @('project', 'list', '--json')) | ConvertFrom-Json
  $projects | ConvertTo-Json -Depth 12 | Set-Content (Join-Path $evidence 'projects.json')
  if ($Scenario -eq 'upgrade' -and -not ($projects | Where-Object { $_.id -eq 'release-upgrade-fixture' -and $_.name -eq 'Preserved upgrade project' })) { throw 'Upgrade fixture project was lost.' }
  Close-App
  Launch $manifest.version 'restart'
  Close-App
  if ($Scenario -eq 'upgrade') {
    @'
import sqlite3,sys
c=sqlite3.connect(sys.argv[1])
assert c.execute("PRAGMA integrity_check").fetchone()[0] == 'ok'
assert c.execute("SELECT value FROM settings WHERE key='release-qualification-sentinel'").fetchone()[0] == 'preserve-through-upgrade'
assert c.execute("SELECT name FROM projects WHERE id='release-upgrade-fixture'").fetchone()[0] == 'Preserved upgrade project'
c.close()
'@ | python - (Join-Path $data 'agent-center.sqlite3')
    if ($LASTEXITCODE -ne 0 -or (Get-Content (Join-Path $data 'installer-preservation.txt')).Trim() -cne 'preserve-through-upgrade') { throw 'Upgrade data integrity failed.' }
    Check 'upgrade preserved project, setting, sentinel and database integrity'
  }
  $beforeUninstall = Hash (Join-Path $data 'agent-center.sqlite3')
  # NSIS _?= runs in-place, making this process wait cover the real uninstaller.
  Run-Installer $uninstallers[0].FullName @('/S', "_?=$install")
  if ((Test-Path $app) -or (Test-Path $cli) -or (Test-Path $registry)) { throw 'Uninstall left application payload or registration.' }
  if ($shortcuts | Where-Object { Test-Path -LiteralPath $_ }) { throw 'Uninstall left Forge shortcuts.' }
  if ((Hash (Join-Path $data 'agent-center.sqlite3')) -cne $beforeUninstall) { throw 'Uninstall changed retained user database.' }
  Check 'uninstall removed application payload and registration while retaining user database'
  $report.passed = $true
} catch {
  $report.error = $_.Exception.Message
  throw
} finally {
  if ($appProcess -and -not $appProcess.HasExited) { $appProcess.Kill($true) }
  $report | ConvertTo-Json -Depth 20 | Set-Content (Join-Path $evidence 'qualification.json')
}
