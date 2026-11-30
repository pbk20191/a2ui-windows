@echo off
rem Compiles a MIDL 3 file to a .winmd the way Visual Studio's C++/WinRT build does: midl.exe
rem (which needs cl.exe as its preprocessor, hence the Visual Studio environment), then
rem mdmerge.exe, which resolves the type references midl leaves to the assemblies that define
rem them (e.g. Windows.Foundation.TypedEventHandler to Windows.Foundation.FoundationContract);
rem XAML compilers cannot load the type otherwise. Called by `cargo run -p winui-bindgen`.
rem Usage: midl.cmd <file.idl> <out.winmd> [reference.winmd ...]
rem
rem Windows types are referenced through the SDK's API contract files (References\<version>), as
rem Visual Studio projects do. Arguments go in response files; there are too many for a command
rem line.
setlocal enabledelayedexpansion
set IDL=%~f1
set OUT=%~f2
set NAME=%~n2
for /f "usebackq tokens=*" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath`) do set VS=%%i
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set CONTRACTS=%WindowsSdkDir%References\%WindowsSDKVersion:~0,-1%
set TMPDIR=%TEMP%\a2ui-midl-%RANDOM%
mkdir "%TMPDIR%\unmerged" "%TMPDIR%\merged" || exit /b 1
set MIDLRSP=%TMPDIR%\midl.rsp
set MERGERSP=%TMPDIR%\mdmerge.rsp
for /r "%CONTRACTS%" %%f in (*.winmd) do (
  echo /reference "%%f">>"%MIDLRSP%"
  echo -metadata_dir "%%~dpf.">>"%MERGERSP%"
)
shift
shift
:refs
if "%~1"=="" goto run
echo /reference "%~f1">>"%MIDLRSP%"
echo -metadata_dir "%~dp1.">>"%MERGERSP%"
shift
goto refs
:run
set LOG=%TMPDIR%\log.txt
midl /nologo /winrt /W1 /nomidl /h nul /enum_class /ns_prefix /metadata_dir "%CONTRACTS%\Windows.Foundation.FoundationContract\4.0.0.0" @"%MIDLRSP%" /winmd "%TMPDIR%\unmerged\%NAME%.winmd" /out "%TMPDIR%" "%IDL%" >"%LOG%" 2>&1 || goto fail
rem -n: namespace depth of the output file name (A2ui.WinUI.winmd: 2).
set DEPTH=0
for %%p in ("%NAME:.=" "%") do set /a DEPTH+=1
echo -i "%TMPDIR%\unmerged\%NAME%.winmd" -o "%TMPDIR%\merged" -partial -n:%DEPTH%>>"%MERGERSP%"
mdmerge @"%MERGERSP%" >>"%LOG%" 2>&1 || goto fail
copy /y "%TMPDIR%\merged\%NAME%.winmd" "%OUT%" >nul || goto fail
rmdir /s /q "%TMPDIR%"
exit /b 0
:fail
type "%LOG%"
rmdir /s /q "%TMPDIR%"
exit /b 1
