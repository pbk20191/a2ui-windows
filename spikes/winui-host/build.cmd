@echo off
rem Builds the WinUI 3 host spike into target\debug, next to the Windows App Runtime payload and
rem the manifests that `cargo build` writes there. Usage: build.cmd [dynamic|static]
rem   dynamic: winui-host.exe loads a2ui_winui.dll through the reg-free manifest
rem   static:  winui-host-static.exe links a2ui_winui.lib and routes A2ui.* itself
setlocal
set ROOT=%~dp0..\..
set META=%ROOT%\metadata
set BIN=%ROOT%\target\debug
set OUT=%ROOT%\target\winui-host
set MODE=%1
if "%MODE%"=="" set MODE=dynamic
call "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
if not exist "%OUT%\gen" mkdir "%OUT%\gen"
if not exist "%BIN%\a2ui-host.manifest" (echo run cargo build first & exit /b 1)
cppwinrt -in "%ROOT%\crates\a2ui-winui\winmd\A2ui.WinUI.winmd" ^
  -in "%META%\WindowsAppSDK-2.7.0" ^
  -in "%META%\stubs\Microsoft.Web.WebView2.Core.winmd" ^
  -in local -include A2ui -include Microsoft.UI -include Windows -out "%OUT%\gen" || exit /b 1
if "%MODE%"=="static" (
  set DEFS=/DA2UI_STATIC
  set EXE=winui-host-static.exe
  set MANIFEST=a2ui-host-static.manifest
  set LIBS="%BIN%\a2ui_winui.lib" kernel32.lib ntdll.lib userenv.lib ws2_32.lib dbghelp.lib ole32.lib oleaut32.lib synchronization.lib
) else (
  set DEFS=
  set EXE=winui-host.exe
  set MANIFEST=a2ui-host.manifest
  set LIBS=
)
cl /nologo /MT /O1 /std:c++20 /EHsc /permissive- /utf-8 /bigobj %DEFS% /I "%OUT%\gen" "%~dp0main.cpp" /Fo"%OUT%\\" /Fe"%BIN%\%EXE%" ^
  /link %LIBS% windowsapp.lib /MANIFEST:EMBED /MANIFESTINPUT:"%BIN%\%MANIFEST%" || exit /b 1
echo built %BIN%\%EXE%
