@echo off
setlocal
chcp 65001 >nul
pushd "%~dp0"
if "%~1"=="" goto flutterpreview
if /i "%~1"=="--flutter-build" goto flutterbuild
if /i "%~1"=="--flutter-arm64" goto flutterarm
if /i "%~1"=="--flutter-preview" goto flutterpreview
if /i "%~1"=="--flutter-live" goto flutterpreview
if /i "%~1"=="--gpui-live" goto live
if /i "%~1"=="--gpui-preview" goto preview
if /i "%~1"=="--gpui-mirror" goto mirror
if /i "%~1"=="--gpui-web-arm64" goto webarm
if /i "%~1"=="--gpui-pilot" goto pilot
if /i "%~1"=="--gpui-arm64" goto arm
if /i "%~1"=="--gpui-tablet" goto tablet
if /i "%~1"=="--gpui" goto gpui
where flutter.bat >nul 2>nul
if errorlevel 1 (
    echo 请先将 Flutter SDK 的 bin 目录加入 PATH。
    popd
    exit /b 1
)
call flutter.bat run %*
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:flutterpreview
set "FLUTTER_DIR=%~dp0build\windows\x64\runner\Debug"
for %%F in (ddmonitor.exe ddmonitor_core.dll flutter_windows.dll data\flutter_assets\kernel_blob.bin) do (
    if not exist "%FLUTTER_DIR%\%%F" goto preparepreview
)
goto launchpreview

:preparepreview
call "%~f0" --flutter-build
if errorlevel 1 (
    popd
    exit /b 1
)

:launchpreview
if /i "%~1"=="--flutter-live" (
    start "" /d "%FLUTTER_DIR%" "%FLUTTER_DIR%\ddmonitor.exe" --live
) else (
    start "" /d "%FLUTTER_DIR%" "%FLUTTER_DIR%\ddmonitor.exe"
)
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:flutterarm
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\build-mobile.ps1" -AndroidArm64
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:flutterbuild
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\build-mobile.ps1"
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:tablet
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0gpui\launch-tablet.ps1" -Apk "%~2" %3 %4
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:live
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0gpui\preview.ps1" -Live
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:preview
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0gpui\preview.ps1"
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:mirror
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0gpui\mirror.ps1" %2 %3 %4 %5
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:webarm
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0gpui\run.ps1" -Arm64 -Pilot -WebTrial
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:pilot
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0gpui\run.ps1" -Arm64 -Pilot
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:arm
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0gpui\run.ps1" -Arm64
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%

:gpui
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0gpui\run.ps1"
set "MOBILE_EXIT=%ERRORLEVEL%"
popd
exit /b %MOBILE_EXIT%
