@echo off
rem Builds the compiled-XAML spike into target\xaml-app (self-contained: the Windows App SDK build
rem deploys the runtime). It packs the library first (tools\pack.ps1 into target\nuget) and uses it
rem through its NuGet package. Packages come from local folders only: target\nuget, .deps\nupkg and
rem %%NUGET_PACKAGES%%.
rem `build.cmd static` links the package's static library instead of its DLL.
rem Run: target\xaml-app\XamlApp.exe <messages.json> [...]
setlocal
set ROOT=%~dp0..\..
set OUT=%ROOT%\target\xaml-app
set LINKAGE=dynamic
if "%1"=="static" set LINKAGE=static
pwsh -NoProfile -File "%ROOT%\tools\pack.ps1" || exit /b 1
rem The package keeps its version while it changes: drop the extracted copy so restore takes the new one.
if defined NUGET_PACKAGES if exist "%NUGET_PACKAGES%\a2ui.winui" rmdir /s /q "%NUGET_PACKAGES%\a2ui.winui"
for /f "usebackq tokens=*" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -find MSBuild\**\Bin\MSBuild.exe`) do set MSBUILD=%%i
"%MSBUILD%" "%~dp0XamlApp.vcxproj" -restore -nologo -v:minimal -p:Configuration=Debug -p:Platform=x64 -p:RestoreForce=true -p:A2uiWinUILinkage=%LINKAGE% || exit /b 1
rem A DLL left from a dynamic build would hide a static one that does not work.
if "%LINKAGE%"=="static" if exist "%OUT%\A2ui.WinUI.dll" del "%OUT%\A2ui.WinUI.dll"
echo built %OUT%\XamlApp.exe
exit /b 0
