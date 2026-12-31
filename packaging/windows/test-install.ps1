<#
.SYNOPSIS
  Installs and uninstalls the MSI in dist/ for real, checking what it leaves. Meant for CI.
.PARAMETER UpgradeFrom
  MSI of Toobar 0.1.0, the old name, to also test replacing it.
.PARAMETER Force
  Run outside CI. It removes an installed Retro-Stripe and its "start with Windows" entry.
#>
param([switch] $Force, [string] $UpgradeFrom = '')
$ErrorActionPreference = 'Stop'
if (-not $env:CI -and -not $Force) { throw 'This installs and removes Retro-Stripe on this machine; pass -Force to do it.' }

$Msi = @(Get-ChildItem (Join-Path $PSScriptRoot '..\..\dist') -Filter 'retro-stripe-*.msi')
if ($Msi.Count -ne 1) { throw "expected one MSI in dist/, found $($Msi.Count)" }
$Exe = Join-Path $env:LOCALAPPDATA 'Programs\Retro-Stripe\retro-stripe.exe'
$Link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Retro-Stripe.lnk'
$Log = Join-Path ([IO.Path]::GetTempPath()) 'retro-stripe-msi.log'

function Invoke-Msi([string] $Mode, [string] $Extra = '', [string] $File = $Msi[0].FullName) {
  $p = Start-Process msiexec.exe -Wait -PassThru -ArgumentList "$Mode `"$File`" /qn /norestart /l*v `"$Log`" $Extra"
  if ($p.ExitCode -ne 0) {
    Get-Content $Log -Tail 60
    throw "msiexec $Mode failed with exit code $($p.ExitCode)"
  }
}
function Get-Startup {
  (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue)."Retro-Stripe"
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

if ($UpgradeFrom) {
  Write-Output '== Upgrade from Toobar 0.1.0, started with Windows by its own option'
  $Old = Join-Path $env:LOCALAPPDATA 'Programs\Toobar\toobar.exe'
  Invoke-Msi '/i' '' (Resolve-Path $UpgradeFrom).Path
  Start-Process $Old '--register-startup' -Wait
  $Run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
  Assert 'old version installed and registered' ((Get-ItemProperty $Run).Toobar -eq "`"$Old`"")
  Invoke-Msi '/i'
  Assert 'new program installed' (Test-Path $Exe)
  Assert 'old program removed' (-not (Test-Path $Old))
  Assert 'old startup entry removed' (-not (Get-ItemProperty $Run).Toobar)
  Assert 'startup carried over' ((Get-Startup) -eq "`"$Exe`"")
  Invoke-Msi '/x'
  Assert-Removed
}
