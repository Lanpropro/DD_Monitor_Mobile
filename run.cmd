@echo off
setlocal
chcp 65001 >nul
pushd "%~dp0"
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
