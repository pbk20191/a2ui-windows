@echo off
rem Builds the C# spike into target\cs-app (self-contained: the Windows App SDK build deploys the
rem runtime). It packs the library first (tools\pack.ps1 into target\nuget) and uses it through its
rem NuGet package. Packages come from local folders only: target\nuget, .deps\nupkg and
rem %%NUGET_PACKAGES%%.
rem Run: target\cs-app\CsApp.exe <messages.json> [...]
setlocal
set ROOT=%~dp0..\..
pwsh -NoProfile -File "%ROOT%\tools\pack.ps1" || exit /b 1
rem The package keeps its version while it changes: drop the extracted copy so restore takes the new one.
if defined NUGET_PACKAGES if exist "%NUGET_PACKAGES%\a2ui.winui" rmdir /s /q "%NUGET_PACKAGES%\a2ui.winui"
dotnet build "%~dp0CsApp.csproj" -nologo -v:minimal -c Debug -p:Platform=x64 --force || exit /b 1
echo built %ROOT%\target\cs-app\CsApp.exe
exit /b 0
