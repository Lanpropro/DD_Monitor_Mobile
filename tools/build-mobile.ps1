param([switch]$AndroidArm64)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
function Invoke-MobileBuild {
    param([string]$Tool, [string[]]$ToolArguments)
    & $Tool @ToolArguments
    if ($LASTEXITCODE) { throw "$Tool failed (exit $LASTEXITCODE)" }
}

Invoke-MobileBuild flutter.bat @('pub', 'get', '--enforce-lockfile')
if ($AndroidArm64) {
    Invoke-MobileBuild flutter.bat @('build', 'apk', '--debug', '--target-platform=android-arm64', '--no-pub')
    & "$PSScriptRoot/../android/tests/check-apk.ps1" -Apk 'build/app/outputs/flutter-apk/app-debug.apk'
    return
}

# Flutter may reject a Build Tools installation without the full desktop
# workload even though MSBuild, MSVC and the Windows SDK are usable.
try {
    $ErrorActionPreference = 'Continue'
    $output = & flutter.bat build windows --debug --no-pub 2>&1
} finally { $ErrorActionPreference = 'Stop' }
if ($LASTEXITCODE) {
    $config = 'windows/flutter/ephemeral/generated_config.cmake'
    $sdkCmake = "$env:ANDROID_HOME/cmake/3.22.1/bin/cmake.exe"
    if (($output -join ' ') -notmatch 'Unable to find suitable Visual Studio toolchain' -or
        !(Test-Path -LiteralPath $config) -or !(Test-Path -LiteralPath $sdkCmake)) {
        throw ($output -join [Environment]::NewLine)
    }
    Write-Host 'Using the Flutter-generated configuration with CMake and Visual Studio 2022.'
    Invoke-MobileBuild $sdkCmake @('-S','windows','-B','build/windows/x64','-G','Visual Studio 17 2022','-A','x64','-DFLUTTER_TARGET_PLATFORM=windows-x64')
    Invoke-MobileBuild $sdkCmake @('--build','build/windows/x64','--config','Debug','--target','INSTALL','--parallel','3')
} else {
    $output
}
if (!(Test-Path -LiteralPath 'build/windows/x64/runner/Debug/ddmonitor_core.dll')) {
    throw 'Rust core missing from the Windows bundle.'
}
