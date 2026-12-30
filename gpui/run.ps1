$ErrorActionPreference = 'Stop'
if (-not $env:ANDROID_HOME) { throw 'Set ANDROID_HOME to the Android SDK directory.' }
if (-not $env:JAVA_HOME) { throw 'Set JAVA_HOME to the JDK directory.' }
if (-not $env:ANDROID_NDK_HOME) {
    $env:ANDROID_NDK_HOME = Join-Path $env:ANDROID_HOME 'ndk\28.2.13676358'
}
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target' }
$env:CARGO_TARGET_DIR = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($env:CARGO_TARGET_DIR)
$toolchain = Join-Path $env:ANDROID_NDK_HOME 'toolchains\llvm\prebuilt\windows-x86_64\bin'
$env:CC_x86_64_linux_android = Join-Path $toolchain 'clang.exe'
$env:CXX_x86_64_linux_android = Join-Path $toolchain 'clang++.exe'
$env:AR_x86_64_linux_android = Join-Path $toolchain 'llvm-ar.exe'
$env:CFLAGS_x86_64_linux_android = '--target=x86_64-linux-android26'
$env:CXXFLAGS_x86_64_linux_android = $env:CFLAGS_x86_64_linux_android
$env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER = $env:CC_x86_64_linux_android
$env:CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS = '-C link-arg=--target=x86_64-linux-android26 -C link-arg=-Wl,-z,max-page-size=16384'
$env:RUST_FONTCONFIG_DLOPEN = 'on'
$adb = Join-Path $env:ANDROID_HOME 'platform-tools\adb.exe'
$avd = 'DDMonitor_Tablet_API36'
$package = 'io.github.lanpropro.ddmonitor.gpui'

function Find-TabletEmulator {
    $devices = & $adb devices
    if ($LASTEXITCODE) { throw 'adb devices failed.' }
    foreach ($line in $devices) {
        if ($line -notmatch '^(emulator-\d+)\s+device\s*$') { continue }
        $serial = $Matches[1]
        $names = & $adb -s $serial emu avd name
        if ($LASTEXITCODE -or $names -notcontains $avd) { continue }
        $abi = & $adb -s $serial shell getprop ro.product.cpu.abi
        if ($LASTEXITCODE -or $abi -ne 'x86_64') { throw "$avd must run x86_64." }
        return $serial
    }
    throw "Start the $avd emulator before running this prototype."
}

$device = Find-TabletEmulator
Push-Location -LiteralPath $PSScriptRoot
try {
    & cargo build --locked --target x86_64-linux-android --lib
    if ($LASTEXITCODE) { throw "cargo build failed ($LASTEXITCODE)" }
    $library = Join-Path $env:CARGO_TARGET_DIR 'x86_64-linux-android\debug\libddmonitor_gpui.so'
    $output = Join-Path $env:CARGO_TARGET_DIR 'apk'
    Add-Type -AssemblyName System.IO.Compression
    & "$PSScriptRoot\package.ps1" -Library $library -OutputDir $output
    if ((Find-TabletEmulator) -ne $device) { throw "The $avd emulator changed during the build." }
    & $adb -s $device install -r (Join-Path $output 'ddmonitor-gpui.apk')
    if ($LASTEXITCODE) { throw "APK installation failed ($LASTEXITCODE)" }
    $result = & $adb -s $device shell am start -S -W -n "$package/android.app.NativeActivity"
    $result
    if ($LASTEXITCODE -or $result -notcontains 'Status: ok') { throw 'Failed to launch DD Monitor GPUI.' }
} finally {
    Pop-Location
}
