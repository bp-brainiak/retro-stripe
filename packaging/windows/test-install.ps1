<#
.SYNOPSIS
  Installs and uninstalls the MSI in dist/ for real, checking what it leaves. Meant for CI.
.PARAMETER Force
  Run outside CI. It removes an installed Toobar and its "start with Windows" entry.
#>
param([switch] $Force)
$ErrorActionPreference = 'Stop'
if (-not $env:CI -and -not $Force) { throw 'This installs and removes Toobar on this machine; pass -Force to do it.' }

$Msi = @(Get-ChildItem (Join-Path $PSScriptRoot '..\..\dist') -Filter 'toobar-*.msi')
if ($Msi.Count -ne 1) { throw "expected one MSI in dist/, found $($Msi.Count)" }
$Exe = Join-Path $env:LOCALAPPDATA 'Programs\Toobar\toobar.exe'
$Link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Toobar.lnk'
$Log = Join-Path ([IO.Path]::GetTempPath()) 'toobar-msi.log'

function Invoke-Msi([string] $Mode, [string] $Extra = '') {
  $p = Start-Process msiexec.exe -Wait -PassThru -ArgumentList "$Mode `"$($Msi[0].FullName)`" /qn /norestart /l*v `"$Log`" $Extra"
  if ($p.ExitCode -ne 0) {
    Get-Content $Log -Tail 60
    throw "msiexec $Mode failed with exit code $($p.ExitCode)"
  }
}
function Get-Startup {
  (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).Toobar
}
function Assert([string] $What, [bool] $Ok) {
  if (-not $Ok) { throw "FAILED: $What" }
  Write-Output "ok: $What"
}
function Assert-Removed {
  Assert 'program removed' (-not (Test-Path $Exe))
  Assert 'shortcut removed' (-not (Test-Path $Link))
  Assert 'startup entry removed' (-not (Get-Startup))
}

Write-Output '== Plain install; startup turned on from the program'
Invoke-Msi '/i'
Assert 'program installed' (Test-Path $Exe)
Assert 'shortcut created' (Test-Path $Link)
Assert 'no startup entry by default' (-not (Get-Startup))
$p = Start-Process $Exe '--register-startup' -Wait -PassThru
Assert 'program registers itself' ($p.ExitCode -eq 0 -and (Get-Startup) -eq "`"$Exe`"")
Invoke-Msi '/x'
Assert-Removed

Write-Output '== Install with AUTOSTART=1'
Invoke-Msi '/i' 'AUTOSTART=1'
Assert 'startup entry created' ((Get-Startup) -eq "`"$Exe`"")
Invoke-Msi '/x'
Assert-Removed
