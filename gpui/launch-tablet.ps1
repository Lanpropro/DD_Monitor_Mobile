param(
    [Parameter(Mandatory)][string]$Apk,
    [string]$AvdName = 'DDMonitor_Tablet_API36',
    [switch]$Headless,
    [switch]$WebTrial
)

$ErrorActionPreference = 'Stop'
$adb = Join-Path $env:ANDROID_HOME 'platform-tools\adb.exe'
$emulator = Join-Path $env:ANDROID_HOME 'emulator\emulator.exe'
$namespace = 'io.github.lanpropro.ddmonitor.gpui'
$package = if ($WebTrial) { "$namespace.webtrial" } else { $namespace }
$component = if ($WebTrial) { "$package/$namespace.TabletActivity" } else { "$package/.TabletActivity" }
if ($WebTrial) {
    $aapt = Join-Path $env:ANDROID_HOME 'build-tools\36.0.0\aapt.exe'
    $info = & $aapt dump badging $Apk
    if ($LASTEXITCODE -or -not $info[0].StartsWith("package: name='$package' ") -or
        $info -contains 'application-debuggable' -or $info -notcontains "native-code: 'x86_64'" -or
        -not ($info -match ("^launchable-activity: name='" + [regex]::Escape("$namespace.TabletActivity") + "'"))) {
        throw 'Expected the isolated non-debug Web trial APK.'
    }
}
$timer = [Diagnostics.Stopwatch]::StartNew()
if ($AvdName -notmatch '^DDMonitor_[A-Za-z0-9_]+$') { throw 'Expected a DDMonitor AVD.' }
if (-not (Test-Path -LiteralPath $Apk -PathType Leaf)) { throw "APK not found: $Apk" }

function Find-Tablet {
    $devices = & $adb devices
    if ($LASTEXITCODE) { throw 'adb devices failed.' }
    foreach ($line in $devices) {
        if ($line -notmatch '^(emulator-\d+)\s+device\s*$') { continue }
        $id = $Matches[1]
        $names = & $adb -s $id emu avd name
        if (!$LASTEXITCODE -and $names -contains $AvdName) { return $id }
    }
}

$device = Find-Tablet
if (!$device) {
    $argsList = @('-avd', $AvdName, '-gpu', 'lavapipe', '-no-snapshot-load', '-no-snapshot-save', '-no-boot-anim')
    $style = 'Normal'
    if ($Headless) {
        $argsList += '-no-window'
        $style = 'Hidden'
    }
    Write-Output "Starting $AvdName"
    Start-Process -FilePath $emulator -ArgumentList $argsList -WindowStyle $style
}

Write-Output "Waiting for Android on $AvdName"
while ($true) {
    if ($device -and (& $adb -s $device shell getprop sys.boot_completed) -eq '1') { break }
    if ($timer.Elapsed.TotalSeconds -ge 180) { throw "Android not ready on $AvdName after 180 seconds." }
    Start-Sleep -Seconds 2
    $device = Find-Tablet
}
Write-Output "Ready: $device after $($timer.ElapsedMilliseconds) ms"
if ((& $adb -s $device shell getprop ro.product.cpu.abi) -ne 'x86_64') { throw 'Expected x86_64.' }

# Rebuilds can share the same versionCode. Only skip installation for identical APKs.
$installed = & $adb -s $device shell pm path $package
$hash = $null
if ($installed -is [string] -and $installed -match '^package:(/data/app/[\w.~/=+-]+/base\.apk)$') {
    $hash = (& $adb -s $device shell sha256sum $Matches[1]) -split '\s+' | Select-Object -First 1
}
if ($hash) {
    $stream = [IO.File]::OpenRead((Resolve-Path -LiteralPath $Apk).Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $expected = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '') }
    finally { $stream.Dispose(); $sha.Dispose() }
}
if (!$hash -or $hash -ne $expected) {
    Write-Output "Installing $Apk"
    & $adb -s $device install -r $Apk
    if ($LASTEXITCODE) { throw 'APK installation failed.' }
}
if ((Find-Tablet) -ne $device) { throw 'Tablet changed before launch.' }
$result = & $adb -s $device shell am start -W -n $component
$result
if ($LASTEXITCODE -or $result -notcontains 'Status: ok') { throw 'Failed to start DD Monitor GPUI.' }

$focusPattern = 'mCurrentFocus=.*\s' + [regex]::Escape($package) + '/.*TabletActivity'
for ($i = 0; $i -lt 12; $i++) {
    Start-Sleep -Seconds 1
    if ((& $adb -s $device shell dumpsys window displays) -match $focusPattern) {
        Write-Output "Foreground: $component on $device after $($timer.ElapsedMilliseconds) ms"
        exit 0
    }
}
throw 'DD Monitor GPUI did not reach the foreground.'
