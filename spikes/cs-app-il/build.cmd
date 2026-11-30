@echo off
rem Builds the C# spike with a2ui compiled to IL into target\cs-app-il.
rem   1. crates\a2ui-winui-il with cargo dotnet for x86_64-pc-windows-dotnet (CARGO_DOTNET, default:
rem      cargo-dotnet on PATH; the pinned nightly comes from cargo dotnet);
rem   2. the app (packs the library first, for the A2ui.WinUI package's metadata);
rem   3. removes the native A2ui.WinUI.dll from the output, so only the IL renderer can be activated.
rem Run: target\cs-app-il\CsAppIl.exe [--gc | --tracker-experiment | --media | --bench | messages.json]
setlocal
set ROOT=%~dp0..\..
if not defined CARGO_DOTNET set CARGO_DOTNET=cargo-dotnet
if not defined CARGO_DOTNET_BACKEND set CARGO_DOTNET_BACKEND=native
"%CARGO_DOTNET%" build --release --target windows "%ROOT%\crates\a2ui-winui-il" -- --offline || exit /b 1
pwsh -NoProfile -File "%ROOT%\tools\pack.ps1" || exit /b 1
if defined NUGET_PACKAGES if exist "%NUGET_PACKAGES%\a2ui.winui" rmdir /s /q "%NUGET_PACKAGES%\a2ui.winui"
dotnet build "%~dp0CsAppIl.csproj" -nologo -v:minimal -c Debug -p:Platform=x64 --force || exit /b 1
if exist "%ROOT%\target\cs-app-il\A2ui.WinUI.dll" del "%ROOT%\target\cs-app-il\A2ui.WinUI.dll"
echo built %ROOT%\target\cs-app-il\CsAppIl.exe
exit /b 0
