$ErrorActionPreference = 'Stop'
# Regression: PowerShell resolves the built-in `cli` alias before a same-named function.
$tokens=$null; $errors=$null
$ast=[System.Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'qualify-windows-installer.ps1'),[ref]$tokens,[ref]$errors)
if ($errors) { throw ($errors | Out-String) }
$function=$ast.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Invoke-InstalledForgeCli'},$true)
if (-not $function) { throw 'Missing installed CLI helper.' }
Invoke-Expression $function.Extent.Text
if ((Get-Command Invoke-InstalledForgeCli).CommandType -ne 'Function') { throw 'Installed CLI helper is shadowed.' }
foreach ($definition in $ast.FindAll({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst]},$true)) {
 if (Get-Alias -Name $definition.Name -ErrorAction SilentlyContinue) { throw "Qualification helper shadows an alias: $($definition.Name)" }
}
$install=Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
New-Item -ItemType Directory $install | Out-Null
try {
 if (-not $IsWindows) {
  New-Item -ItemType SymbolicLink -Path (Join-Path $install 'cnerd.exe') -Target '/usr/bin/printf' | Out-Null
  $result=Invoke-InstalledForgeCli -Arguments @('%s|%s', 'status', '--json')
  if ($result -cne 'status|--json') { throw "CLI argument boundary mismatch: $result" }
  Write-Output 'PASS: real subprocess preserves status and --json as separate arguments.'
 }
 Write-Output 'PASS: installed CLI helper and all qualification helper names resolve without alias collisions.'
} finally { Remove-Item -LiteralPath $install -Recurse -Force }
