<#
.SYNOPSIS
  Runs target\cs-app-il\CsAppIl.exe (a2ui compiled to IL) in its test modes and prints the result lines.

.DESCRIPTION
  Runs --gc and the default run (an example file), collects the [app] lines each writes to its
  trace file, and writes them to -Out. A mode with no result line, or with a "failed:" line, fails
  the script. The same IL assembly runs on x64 and ARM64; the lines of two machines can be diffed.
#>
param([string]$Out = '', [int]$Timeout = 180)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$exe = Join-Path $root 'target\cs-app-il\CsAppIl.exe'
$login = Join-Path $root 'spec\a2ui-1.0\examples\login-form.json'
$modes = @(
    @{ Name = 'gc'; Arguments = @('--gc'); Done = 'after 10 more collections' },
    @{ Name = 'default'; Arguments = @($login); Done = 'default:' }
)
function Get-Machine([string]$path) {
    $stream = [IO.File]::OpenRead($path)
    try { (New-Object System.Reflection.PortableExecutable.PEReader($stream)).PEHeaders.CoffHeader.Machine } finally { $stream.Dispose() }
}
# The app's own architecture (its host executable), and the renderer's (IL: I386 means any CPU).
$all = @("== machines: CsAppIl.exe $(Get-Machine $exe); a2ui_winui_il.dll $(Get-Machine (Join-Path (Split-Path $exe) 'a2ui_winui_il.dll'))")
$failed = 0
foreach ($mode in $modes) {
    $trace = Join-Path ([IO.Path]::GetTempPath()) ("a2ui-il-" + [guid]::NewGuid().ToString('N') + '.txt')
    $env:A2UI_WINUI_TRACE = $trace
    $p = Start-Process -FilePath $exe -ArgumentList $mode.Arguments -PassThru
    $deadline = (Get-Date).AddSeconds($Timeout)
    $done = $false
    while ((Get-Date) -lt $deadline -and -not $p.HasExited) {
        Start-Sleep -Milliseconds 500
        if ((Test-Path $trace) -and (Select-String -Path $trace -SimpleMatch -Pattern $mode.Done, 'failed:' -Quiet)) { $done = $true; break }
    }
    $exited = $p.HasExited
    if (-not $exited) { $p.Kill() }
    $lines = if (Test-Path $trace) { @(Get-Content $trace | Where-Object { $_.StartsWith('[app]') }) } else { @() }
    Remove-Item $trace -ErrorAction SilentlyContinue
    $bad = -not $done -or @($lines | Where-Object { $_ -match 'failed:' }).Count -gt 0
    if ($bad) { $failed++ }
    $state = if ($bad) { if ($exited) { "FAILED (exit code $($p.ExitCode))" } else { 'FAILED (no result line)' } } else { 'ok' }
    $all += "== $($mode.Name): $state"
    $all += $lines
}
$all | ForEach-Object { Write-Output $_ }
if ($Out) { $all | Set-Content -Path $Out -Encoding utf8 }
if ($failed) { exit 1 }
