<#
.SYNOPSIS
  Builds the A2ui.WinUI NuGet package into target\nuget.

.DESCRIPTION
  Builds the library (release) for x64 and ARM64, as a DLL and as a static library, stages the
  package from packaging\nuget (nuspec, MSBuild files, header, readme) with the metadata, the
  DLLs (renamed A2ui.WinUI.dll, the name C++/WinRT and CsWinRT activate unregistered
  A2ui.WinUI classes from) and the static libraries, and zips it as a .nupkg. No NuGet or .NET tooling is needed; the package parts a NuGet client expects
  ([Content_Types].xml, the relationships and core properties) are written here.

.EXAMPLE
  pwsh tools\pack.ps1 -Version 0.1.0-preview.1
#>
param(
    [string]$Version = '0.1.0-preview.1',
    # Package what target\<triple>\release already holds.
    [switch]$NoBuild
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$source = Join-Path $root 'packaging\nuget'
$out = Join-Path $root 'target\nuget'
$stage = Join-Path $out 'stage'
$id = 'A2ui.WinUI'

$archs = [ordered]@{ 'x64' = 'x86_64-pc-windows-msvc'; 'arm64' = 'aarch64-pc-windows-msvc' }
if (-not $NoBuild) {
    foreach ($triple in $archs.Values) {
        # a2ui-winui-dll: the DLL; a2ui-winui: the static library.
        cargo build --release -p a2ui-winui-dll -p a2ui-winui --target $triple
        if ($LASTEXITCODE) { throw "cargo build for $triple failed" }
    }
}

# Stage the package's files.
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
function Add-StagedFile([string]$from, [string]$to) {
    $path = Join-Path $stage $to
    New-Item -ItemType Directory -Force (Split-Path $path -Parent) | Out-Null
    Copy-Item $from $path
}
(Get-Content (Join-Path $source "$id.nuspec") -Raw).Replace('$version$', $Version) |
    Set-Content (Join-Path $stage "$id.nuspec") -NoNewline -Encoding utf8
Add-StagedFile (Join-Path $source 'README.md') 'README.md'
Add-StagedFile (Join-Path $source "build\native\$id.targets") "build\native\$id.targets"
Add-StagedFile (Join-Path $source 'build\native\include\a2ui_winui.h') 'build\native\include\a2ui_winui.h'
$net = 'net6.0-windows10.0.17763.0'
Add-StagedFile (Join-Path $source "buildTransitive\$net\$id.targets") "buildTransitive\$net\$id.targets"
# .NET projects use no assembly from the package (CsWinRT generates the projection); the empty
# folder marks the package as compatible with them.
New-Item -ItemType Directory -Force (Join-Path $stage "lib\$net") | Out-Null
Set-Content (Join-Path $stage "lib\$net\_._") '' -NoNewline
Add-StagedFile (Join-Path $root "crates\a2ui-winui\winmd\$id.winmd") "metadata\$id.winmd"
foreach ($arch in $archs.Keys) {
    $release = Join-Path $root "target\$($archs[$arch])\release"
    foreach ($file in 'a2ui_winui.dll', 'a2ui_winui.lib') {
        if (-not (Test-Path (Join-Path $release $file))) { throw "missing $release\$file (build it, or drop -NoBuild)" }
    }
    Add-StagedFile (Join-Path $release 'a2ui_winui.dll') "runtimes\win-$arch\native\$id.dll"
    Add-StagedFile (Join-Path $release 'a2ui_winui.lib') "lib\native\$arch\a2ui_winui.lib"
}

# Zip it with the package parts.
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$package = Join-Path $out "$id.$Version.nupkg"
if (Test-Path $package) { Remove-Item $package -Force }
$zip = [System.IO.Compression.ZipFile]::Open($package, 'Create')
try {
    function Add-Entry([string]$name, [string]$text) {
        $writer = New-Object System.IO.StreamWriter(($zip.CreateEntry($name)).Open(), (New-Object System.Text.UTF8Encoding($false)))
        try { $writer.Write($text) } finally { $writer.Dispose() }
    }
    $files = Get-ChildItem $stage -Recurse -File
    $extensions = @{}
    foreach ($file in $files) {
        $name = $file.FullName.Substring($stage.Length + 1).Replace('\', '/')
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file.FullName, $name) | Out-Null
        $extensions[$file.Extension.TrimStart('.').ToLowerInvariant()] = $true
    }
    $properties = "package/services/metadata/core-properties/$([guid]::NewGuid().ToString('N')).psmdcp"
    $types = foreach ($ext in @($extensions.Keys) + @('rels', 'psmdcp') | Sort-Object -Unique) {
        $type = switch ($ext) {
            'rels' { 'application/vnd.openxmlformats-package.relationships+xml' }
            'psmdcp' { 'application/vnd.openxmlformats-package.core-properties+xml' }
            default { 'application/octet' }
        }
        "<Default Extension=`"$ext`" ContentType=`"$type`" />"
    }
    Add-Entry '[Content_Types].xml' ("<?xml version=`"1.0`" encoding=`"utf-8`"?><Types xmlns=`"http://schemas.openxmlformats.org/package/2006/content-types`">" + ($types -join '') + '</Types>')
    Add-Entry '_rels/.rels' ("<?xml version=`"1.0`" encoding=`"utf-8`"?><Relationships xmlns=`"http://schemas.openxmlformats.org/package/2006/relationships`">" +
        "<Relationship Type=`"http://schemas.microsoft.com/packaging/2010/07/manifest`" Target=`"/$id.nuspec`" Id=`"R0`" />" +
        "<Relationship Type=`"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties`" Target=`"/$properties`" Id=`"R1`" /></Relationships>")
    Add-Entry $properties ("<?xml version=`"1.0`" encoding=`"utf-8`"?><coreProperties xmlns:dc=`"http://purl.org/dc/elements/1.1/`" xmlns:dcterms=`"http://purl.org/dc/terms/`" xmlns:xsi=`"http://www.w3.org/2001/XMLSchema-instance`" xmlns=`"http://schemas.openxmlformats.org/package/2006/metadata/core-properties`">" +
        "<dc:creator>a2ui-windows</dc:creator><dc:identifier>$id</dc:identifier><version>$Version</version><keywords>a2ui winui</keywords><lastModifiedBy>tools/pack.ps1</lastModifiedBy></coreProperties>")
} finally {
    $zip.Dispose()
}
Write-Output "packed $package"

# The C# implementation (same API, no native code), as its own package.
dotnet pack (Join-Path $root 'dotnet\A2ui.WinUI.Managed\A2ui.WinUI.Managed.csproj') -nologo -v:minimal -c Release -o $out -p:Version=$Version
if ($LASTEXITCODE) { throw 'dotnet pack A2ui.WinUI.Managed failed' }
Write-Output "packed $(Join-Path $out "A2ui.WinUI.Managed.$Version.nupkg")"
