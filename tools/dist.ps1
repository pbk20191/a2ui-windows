<#
.SYNOPSIS
  Zips the library's release files into target\dist\a2ui-winui-<version>.zip.

.DESCRIPTION
  The library for x64 and ARM64 (DLL, import library, static library, PDB), A2ui.WinUI.winmd,
  the C header and the licenses, from what tools\pack.ps1 (or
  cargo build --release -p a2ui-winui-dll -p a2ui-winui --target <triple>) built.

.EXAMPLE
  pwsh tools\pack.ps1 -Version 0.1.0; pwsh tools\dist.ps1 -Version 0.1.0
#>
param(
    [string]$Version = '0.1.0-preview.1'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$dist = Join-Path $root 'target\dist'
$name = "a2ui-winui-$Version"
$stage = Join-Path $dist $name
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'include') | Out-Null

Copy-Item (Join-Path $root 'crates\a2ui-winui\winmd\A2ui.WinUI.winmd') $stage
Copy-Item (Join-Path $root 'packaging\nuget\build\native\include\a2ui_winui.h') (Join-Path $stage 'include')
Copy-Item ('LICENSE-MIT', 'LICENSE-APACHE' | ForEach-Object { Join-Path $root $_ }) $stage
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

$zip = Join-Path $dist "$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
Remove-Item $stage -Recurse -Force
Write-Output "zipped $zip"
