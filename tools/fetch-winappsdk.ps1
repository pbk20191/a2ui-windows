# Downloads the Windows App Runtime 2.7.0 payload used for self-contained builds into .deps\.
# Source: nuget.org, package Microsoft.WindowsAppSDK.Runtime 2.7.0 (~165 MB).
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$deps = Join-Path $root '.deps'
$nupkg = Join-Path $deps 'nupkg\microsoft.windowsappsdk.runtime.2.7.0.nupkg'
$pkg = Join-Path $deps 'microsoft.windowsappsdk.runtime'
$payload = Join-Path $deps 'runtime-x64'
New-Item -ItemType Directory -Force (Split-Path $nupkg) | Out-Null
if (-not (Test-Path $nupkg)) {
    Invoke-WebRequest 'https://api.nuget.org/v3-flatcontainer/microsoft.windowsappsdk.runtime/2.7.0/microsoft.windowsappsdk.runtime.2.7.0.nupkg' -OutFile $nupkg
}
if (-not (Test-Path $pkg)) { New-Item -ItemType Directory $pkg | Out-Null; tar -xf $nupkg -C $pkg }
if (-not (Test-Path $payload)) {
    New-Item -ItemType Directory $payload | Out-Null
    tar -xf (Join-Path $pkg 'tools\MSIX\win10-x64\Microsoft.WindowsAppRuntime.2.msix') -C $payload
}
Write-Host "payload ready: $payload"
