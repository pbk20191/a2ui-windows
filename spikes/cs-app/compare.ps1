<#
.SYNOPSIS
  Runs spikes\cs-app against both implementations and compares the result lines.

.DESCRIPTION
  Builds the app with the Rust package (build.cmd, target\cs-app) and with the C# implementation
  (A2uiImpl=managed, target\cs-app-managed), runs the default run (an example file), --gc, --media, --threads, --host-api and --examples with each, and
  diffs their [app] result lines. --tracker-experiment probes the Rust renderer's own tracker
  interface and runs for the Rust build only; --bench timings are printed, not compared.
#>
param([switch]$NoBuild, [int]$Timeout = 150, [string[]]$Skip = @())
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
if (-not $NoBuild) {
    & cmd /c (Join-Path $PSScriptRoot 'build.cmd')
    if ($LASTEXITCODE) { throw 'native build failed' }
    dotnet build (Join-Path $PSScriptRoot 'CsApp.csproj') -nologo -v:minimal -c Debug -p:A2uiImpl=managed
    if ($LASTEXITCODE) { throw 'managed build failed' }
}
function Invoke-Mode([string]$exe, [string[]]$arguments) {
    $trace = Join-Path ([IO.Path]::GetTempPath()) ("a2ui-" + [guid]::NewGuid().ToString('N') + '.txt')
    $env:A2UI_WINUI_TRACE = $trace
    $p = Start-Process -FilePath $exe -ArgumentList $arguments -PassThru
    # The modes report once and then wait; stop the app when its result is in.
    $deadline = (Get-Date).AddSeconds($Timeout)
    while ((Get-Date) -lt $deadline -and -not $p.HasExited) {
        Start-Sleep -Milliseconds 500
        if ((Test-Path $trace) -and (Select-String -Path $trace -Pattern '(peak while playing|cycles collected|examples done|threads:|host-api:|default:|failed:)' -Quiet)) { break }
    }
    if (-not $p.HasExited) { $p.Kill() }
    # No result line at all is a failure of that build, never a match between two failed builds.
    $lines = if (Test-Path $trace) { Get-Content $trace | Where-Object { $_ -match '^\[app\] (cycles|peak|threads|host-api|default|.*\.json:|failed)' } } else { @("no output (exit $($p.ExitCode))") }
    Remove-Item $trace -ErrorAction SilentlyContinue
    $lines
}
$native = Join-Path $root 'target\cs-app\CsApp.exe'
$managed = Join-Path $root 'target\cs-app-managed\CsApp.exe'
$examples = Join-Path $root 'spec\a2ui-1.0\examples'
$login = Join-Path $examples 'login-form.json'
$failed = 0
foreach ($mode in @(@('--gc'), @('--media'), @('--threads'), @('--host-api'), @($login), @('--examples', $examples))) {
    if ($Skip -contains $mode[0]) { Write-Output "== $($mode[0]): skipped"; continue }
    $a = Invoke-Mode $native $mode
    $b = Invoke-Mode $managed $mode
    $diff = Compare-Object $a $b
    # A build with no result line, or a mode that failed, is a failure even when both builds agree.
    $bad = '^no output|failed:'
    $good = { param($lines) @($lines | Where-Object { $_ -notmatch $bad }).Count -gt 0 -and @($lines | Where-Object { $_ -match 'failed:' }).Count -eq 0 }
    $empty = -not (& $good $a) -or -not (& $good $b)
    if ($empty) {
        $failed++
        Write-Output "== $($mode[0]): NO RESULT (native: $(@($a) -join ' '); managed: $(@($b) -join ' '))"
    } elseif ($diff) {
        $failed++
        Write-Output "== $($mode[0]): DIFFERENT"
        $diff | ForEach-Object { Write-Output ("{0} {1}" -f $_.SideIndicator, $_.InputObject) }
    } else {
        Write-Output "== $($mode[0]): identical ($(@($a).Count) line(s))"
    }
}
if ($failed) { exit 1 }
Write-Output 'identical'
