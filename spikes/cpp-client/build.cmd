@echo off
rem Builds the C++/WinRT spike client into target\debug, next to the libraries, the Windows App
rem Runtime payload and the manifests that `cargo build` writes there.
rem Usage: build.cmd [dynamic|static]
setlocal
set ROOT=%~dp0..\..
set META=%ROOT%\metadata
set BIN=%ROOT%\target\debug
set MODE=%1
if "%MODE%"=="" set MODE=dynamic
set OUT=%ROOT%\target\cpp-client-winui
call "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
if not exist "%OUT%\gen" mkdir "%OUT%\gen"
cppwinrt -in "%ROOT%\crates\a2ui-winui\winmd\A2ui.WinUI.winmd" -in "%META%\WindowsAppSDK-2.7.0" ^
  -in "%META%\stubs\Microsoft.Web.WebView2.Core.winmd" -in local -include A2ui -include Microsoft.UI -include Windows -exclude Microsoft.UI.Xaml.Controls -out "%OUT%\gen" || exit /b 1
set DEFS=
set MANIFEST=a2ui-host
if "%MODE%"=="static" (
  set DEFS=/DA2UI_STATIC
  set LIBS="%BIN%\a2ui_winui.lib" kernel32.lib ntdll.lib userenv.lib ws2_32.lib dbghelp.lib ole32.lib oleaut32.lib synchronization.lib
  set MANIFEST=a2ui-host-static
) else (
  set LIBS=
)
set EXE=cpp-client-winui-%MODE%.exe
cl /nologo /MT /std:c++20 /EHsc /permissive- /utf-8 %DEFS% /I "%OUT%\gen" "%~dp0main.cpp" /Fo"%OUT%\\" /Fe"%BIN%\%EXE%" ^
  /link %LIBS% windowsapp.lib /MANIFEST:EMBED /MANIFESTINPUT:"%BIN%\%MANIFEST%.manifest" || exit /b 1
echo built %BIN%\%EXE%
