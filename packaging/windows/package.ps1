<#
.SYNOPSIS
  Builds and packages Retro-Stripe for 64-bit Windows.

.DESCRIPTION
  Produces, in dist/:
    retro-stripe-<version>-windows-x64.msi            per-user installer
    retro-stripe-<version>-windows-x64-portable.zip   retro-stripe.exe and its license

  The C runtime is linked statically, so no Visual C++ redistributable is needed. The files are
  not signed. Needs Rust (MSVC), the Windows SDK (rc.exe) and WiX v5 or later (`wix`).
#>
param([switch] $SkipBuild)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Target = 'x86_64-pc-windows-msvc'

function Invoke-Native([string] $What, [scriptblock] $Block) {
  Write-Output "==> $What"
  & $Block
  if ($LASTEXITCODE -ne 0) { throw "$What failed with exit code $LASTEXITCODE" }
}

if (-not (Get-Command wix -ErrorAction SilentlyContinue)) {
  throw 'WiX not found. Install it with: dotnet tool install --global wix'
}
# The version lives in one place: Cargo.toml.
$Manifest = Get-Content (Join-Path $Root 'Cargo.toml') -Raw
if ($Manifest -notmatch '(?ms)^\[package\][^\[]*?^version\s*=\s*"([^"]+)"') {
  throw 'could not read the version from Cargo.toml'
}
$Version = $Matches[1]
$MsiVersion = ($Version -split '[-+]')[0] # MSI versions are numeric.

$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'target' }
$Bin = Join-Path $TargetDir "$Target\release"
$Dist = Join-Path $Root 'dist'
New-Item -ItemType Directory -Force -Path $Dist | Out-Null

if (-not $SkipBuild) {
  # Scoped to the target, so build scripts and proc-macros are unaffected.
  $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
  Invoke-Native 'cargo build' {
    cargo build --release --locked --target $Target --target-dir $TargetDir --manifest-path (Join-Path $Root 'Cargo.toml')
  }
}

$Name = "retro-stripe-$Version-windows-x64"
$Msi = Join-Path $Dist "$Name.msi"
Invoke-Native 'wix build' {
  wix build (Join-Path $PSScriptRoot 'retro-stripe.wxs') -arch x64 -pdbtype none `
    -d "Version=$MsiVersion" -d "BinDir=$Bin" -d "IconPath=$(Join-Path $Root 'assets\retro-stripe.ico')" `
    -d "LicensePath=$(Join-Path $Root 'LICENSE')" -o $Msi
}
# ICE61: same-version upgrades are wanted. ICE91: so is a per-user-only install.
Invoke-Native 'wix msi validate' { wix msi validate -sice ICE61 -sice ICE91 $Msi }

$Zip = Join-Path $Dist "$Name-portable.zip"
Compress-Archive -Path (Join-Path $Bin 'retro-stripe.exe'), (Join-Path $Root 'LICENSE') -DestinationPath $Zip -Force

Get-Item $Msi, $Zip | Format-Table Name, Length
