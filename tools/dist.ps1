<#
.SYNOPSIS
  Zips the release artifacts into target\dist.

.DESCRIPTION
  a2ui-winui-<version>.zip: the library for x64 and ARM64 (DLL, import library, static library,
  PDB), A2ui.WinUI.winmd, the C header and the licenses, from what tools\pack.ps1 (or
  cargo build --release -p a2ui-winui-dll -p a2ui-winui --target <triple>) built.

  With -Player, also a2ui-player-<version>-x64.zip: tools\a2ui-player built into target\player
  with the Windows App Runtime files beside it (needs tools\fetch-winappsdk.ps1 first). Unzipped,
  it runs without anything installed.

.EXAMPLE
  pwsh tools\pack.ps1 -Version 0.1.0; pwsh tools\dist.ps1 -Version 0.1.0 -Player
#>
param(
    [string]$Version = '0.1.0-preview.1',
    [switch]$Player
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$dist = Join-Path $root 'target\dist'
New-Item -ItemType Directory -Force $dist | Out-Null
$licenses = 'LICENSE-MIT', 'LICENSE-APACHE' | ForEach-Object { Join-Path $root $_ }

function New-Zip([string]$stage, [string]$zip) {
    if (Test-Path $zip) { Remove-Item $zip -Force }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
    Remove-Item $stage -Recurse -Force
    Write-Output "zipped $zip"
}

# The library.
$name = "a2ui-winui-$Version"
$stage = Join-Path $dist $name
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'include') | Out-Null
Copy-Item (Join-Path $root 'crates\a2ui-winui\winmd\A2ui.WinUI.winmd') $stage
Copy-Item (Join-Path $root 'packaging\nuget\build\native\include\a2ui_winui.h') (Join-Path $stage 'include')
Copy-Item $licenses $stage
$archs = [ordered]@{ 'x64' = 'x86_64-pc-windows-msvc'; 'arm64' = 'aarch64-pc-windows-msvc' }
foreach ($arch in $archs.GetEnumerator()) {
    $release = Join-Path $root "target\$($arch.Value)\release"
    $out = Join-Path $stage $arch.Key
    New-Item -ItemType Directory -Force $out | Out-Null
    foreach ($file in 'a2ui_winui.dll', 'a2ui_winui.dll.lib', 'a2ui_winui.pdb', 'a2ui_winui.lib') {
        $path = Join-Path $release $file
        if (-not (Test-Path $path)) { throw "missing $path (run tools\pack.ps1 first)" }
        Copy-Item $path $out
    }
}
New-Zip $stage (Join-Path $dist "$name.zip")

# The player, self-contained.
if ($Player) {
    $env:CARGO_TARGET_DIR = Join-Path $root 'target\player'
    try {
        cargo build --release -p a2ui-player
        if ($LASTEXITCODE) { throw 'cargo build -p a2ui-player failed' }
    } finally {
        Remove-Item Env:CARGO_TARGET_DIR
    }
    $release = Join-Path $root 'target\player\release'
    $name = "a2ui-player-$Version-x64"
    $stage = Join-Path $dist $name
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    New-Item -ItemType Directory -Force $stage | Out-Null
    # The executable and the runtime payload build.rs copied beside it; not Cargo's own files.
    $cargoDirs = 'build', 'deps', 'examples', 'incremental', '.fingerprint'
    $cargoFiles = '*.d', '*.pdb', '*.rlib', '*.lib', '*.exp', '.cargo-*','a2ui-host*.manifest'
    foreach ($entry in Get-ChildItem $release -Force) {
        if ($entry.PSIsContainer -and $cargoDirs -contains $entry.Name) { continue }
        if (-not $entry.PSIsContainer -and ($cargoFiles | Where-Object { $entry.Name -like $_ })) { continue }
        Copy-Item $entry.FullName $stage -Recurse
    }
    Copy-Item $licenses $stage
    Copy-Item (Join-Path $root 'tools\a2ui-player\samples') $stage -Recurse
    New-Zip $stage (Join-Path $dist "$name.zip")
}
