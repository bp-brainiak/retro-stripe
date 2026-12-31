<#
.SYNOPSIS
  Installs, or with -Uninstall removes, the newest MSI in dist/.
.PARAMETER Autostart
  1 also starts Retro-Stripe with Windows.
#>
param([switch] $Uninstall, [string] $Autostart = '')
$ErrorActionPreference = 'Stop'
$Dist = Join-Path $PSScriptRoot '..\..\dist'
$Msi = Get-ChildItem $Dist -Filter 'retro-stripe-*.msi' -ErrorAction SilentlyContinue |
  Sort-Object LastWriteTime | Select-Object -Last 1
if (-not $Msi) { throw 'No MSI in dist/. Run: make installer' }

$Arguments = @($(if ($Uninstall) { '/x' } else { '/i' }), "`"$($Msi.FullName)`"", '/passive', '/norestart')
if ($Autostart) { $Arguments += "AUTOSTART=$Autostart" }
$p = Start-Process msiexec.exe -ArgumentList $Arguments -Wait -PassThru
if ($p.ExitCode -notin 0, 3010) { throw "msiexec failed with exit code $($p.ExitCode)" }
Write-Output "$(if ($Uninstall) { 'Uninstalled' } else { 'Installed' }): $($Msi.Name)"
