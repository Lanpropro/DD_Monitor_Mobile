@echo off
setlocal
chcp 65001 >nul
pushd "%~dp0"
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
