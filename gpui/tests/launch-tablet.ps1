param(
    [Parameter(Mandatory)][string]$Apk,
    [Parameter(Mandatory)][ValidatePattern('^DDMonitor_LaunchTest_\w+$')][string]$AvdName
)
# Run against a dedicated, powered-off test AVD. Keep the user's tablet untouched.
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot)
$adb = Join-Path $env:ANDROID_HOME 'platform-tools\adb.exe'
$package = 'io.github.lanpropro.ddmonitor.gpui'
if ((& "$env:ANDROID_HOME\emulator\emulator.exe" -list-avds) -notcontains $AvdName) {
    throw 'Create the dedicated test AVD first.'
}
function Invoke-Shortcut {
    # Reproduce startup from a shortcut with no interactive stdin.
    $output = & cmd.exe /d /c "call ""$root\run.cmd"" --gpui-tablet ""$Apk"" $AvdName -Headless <nul"
    $output | Out-Host
    if ($LASTEXITCODE) { throw "Launcher failed with exit $LASTEXITCODE." }
    $focus = $output -match '^Foreground: .* on emulator-\d+ '
    if (!$focus -or $focus[-1] -notmatch ' on (emulator-\d+) ') { throw 'Missing foreground confirmation.' }
    $id = $Matches[1]
    if ((& $adb -s $id emu avd name) -notcontains $AvdName) { throw 'Wrong device.' }
    if (!((& $adb -s $id shell dumpsys activity activities) -match "topResumedActivity=.*$package/.TabletActivity")) {
        throw 'TabletActivity is not resumed.'
    }
    return $id
}
$device = Invoke-Shortcut
& $adb -s $device shell input keyevent KEYCODE_HOME
Start-Sleep -Seconds 1
if ((Invoke-Shortcut) -ne $device) { throw 'Expected to reuse the test tablet.' }
Write-Output 'PASS: app foreground after boot and after Home.'
