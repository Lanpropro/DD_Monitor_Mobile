param([switch]$Arm64, [string]$Serial, [switch]$Pilot, [switch]$WebTrial)
$ErrorActionPreference = 'Stop'
if ($WebTrial -and (-not $Pilot -or $Arm64)) { throw 'Web trial requires -Pilot and the x86_64 emulator target.' }
if (-not $env:ANDROID_HOME) { throw 'Set ANDROID_HOME to the Android SDK directory.' }
if (-not $env:JAVA_HOME) { throw 'Set JAVA_HOME to the JDK directory.' }
if (-not $env:ANDROID_NDK_HOME) {
    $env:ANDROID_NDK_HOME = Join-Path $env:ANDROID_HOME 'ndk\28.2.13676358'
}
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target' }
$env:CARGO_TARGET_DIR = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($env:CARGO_TARGET_DIR)
$toolchain = Join-Path $env:ANDROID_NDK_HOME 'toolchains\llvm\prebuilt\windows-x86_64\bin'
$target = if ($Arm64) { 'aarch64-linux-android' } else { 'x86_64-linux-android' }
$abi = if ($Arm64) { 'arm64-v8a' } else { 'x86_64' }
$suffix = $target.Replace('-', '_')
$prefix = 'CARGO_TARGET_' + $suffix.ToUpperInvariant()
Set-Item "env:CC_$suffix" (Join-Path $toolchain 'clang.exe')
Set-Item "env:CXX_$suffix" (Join-Path $toolchain 'clang++.exe')
Set-Item "env:AR_$suffix" (Join-Path $toolchain 'llvm-ar.exe')
Set-Item "env:CFLAGS_$suffix" "--target=${target}26"
Set-Item "env:CXXFLAGS_$suffix" "--target=${target}26"
Set-Item "env:${prefix}_LINKER" (Join-Path $toolchain 'clang.exe')
Set-Item "env:${prefix}_RUSTFLAGS" "-C link-arg=--target=${target}26 -C link-arg=-Wl,-z,max-page-size=16384"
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

function Get-TargetDevice {
    if (-not $Arm64) { return Find-TabletEmulator }
    if (-not $Serial) { return }
    $actual = & $adb -s $Serial shell getprop ro.product.cpu.abi
    if ($LASTEXITCODE -or $actual -ne 'arm64-v8a') { throw 'Specify a connected ARM64 tablet.' }
    return $Serial
}
if ($Pilot -and $Serial) { throw 'Pilot builds do not access devices.' }
$device = if (-not $Pilot) { Get-TargetDevice }
$originalFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $PSScriptRoot
try {
    if ($Pilot) {
        # Keep local source and build paths out of panic messages in tester builds.
        $flags = @('-C', "link-arg=--target=${target}26", '-C', 'link-arg=-Wl,-z,max-page-size=16384')
        $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
        $flags += "--remap-path-prefix=$cargoHome=/cargo"
        $flags += "--remap-path-prefix=$env:CARGO_TARGET_DIR=/target"
        $flags += "--remap-path-prefix=$PSScriptRoot=/gpui"
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    }
    $configuration = if ($Pilot) { 'pilot' } else { 'dev' }
    & cargo build --locked --target $target --lib --profile $configuration
    if ($LASTEXITCODE) { throw "cargo build failed ($LASTEXITCODE)" }
    $folder = if ($Pilot) { 'pilot' } else { 'debug' }
    $library = Join-Path $env:CARGO_TARGET_DIR "$target\$folder\libddmonitor_gpui.so"
    $apkDir = if ($WebTrial) { 'apk\web-trial' } elseif ($Pilot) { 'apk\pilot' } else { 'apk' }
    $output = Join-Path $env:CARGO_TARGET_DIR "$apkDir\$abi"
    & "$PSScriptRoot\package.ps1" -Library $library -OutputDir $output -Abi $abi -Pilot:$Pilot -WebTrial:$WebTrial
    if (-not $device) { return }
    if ((Get-TargetDevice) -ne $device) { throw "The $avd emulator changed during the build." }
    & $adb -s $device install -r (Join-Path $output 'ddmonitor-gpui.apk')
    if ($LASTEXITCODE) { throw "APK installation failed ($LASTEXITCODE)" }
    $result = & $adb -s $device shell am start -S -W -n "$package/.TabletActivity"
    $result
    if ($LASTEXITCODE -or $result -notcontains 'Status: ok') { throw 'Failed to launch DD Monitor GPUI.' }
} finally {
    if ($Pilot) { $env:CARGO_ENCODED_RUSTFLAGS = $originalFlags }
    Pop-Location
}
