# Host-only checks. No invocation of real ADB, scrcpy or a connected device.
param([string]$Apk)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\..\mirror.ps1"
function Assert-Rejected([scriptblock]$Operation, [string]$Reason) {
    try { & $Operation } catch {
        if ($_.Exception.Message -like "*$Reason*") { return }
        throw
    }
    throw "Expected failure: $Reason"
}

$virtual = 'List of devices attached', 'emulator-5554 device', '192.0.2.1:5555 device', 'adb-example._adb-tls-connect._tcp device'
Assert-Rejected { Select-MirrorDevice $virtual } '没有找到'
Assert-Rejected { Select-MirrorDevice @('ABC unauthorized') } '未授权'
Assert-Rejected { Select-MirrorDevice @('ABC offline') } '离线'
$two = $virtual + @('A_1 device','B-2 device')
Assert-Rejected { Select-MirrorDevice $two } '多台'
Assert-Rejected { Select-MirrorDevice $two 'emulator-5554' } '没有找到'
if ((Select-MirrorDevice $two 'B-2') -cne 'B-2') { throw 'Serial selection' }

$ns = 'io.github.lanpropro.ddmonitor.gpui'
$arm = "native-code: 'arm64-v8a'"
$meta = "package: name='$ns' versionCode='14'", "launchable-activity: name='$ns.TabletActivity' label=''"
$web = $meta -replace "name='$ns' ", "name='$ns.webtrial' "
if ((Get-MirrorPackage ($web + $arm)) -ne "$ns.webtrial") { throw 'Web pilot' }
if ((Get-MirrorPackage ($meta + $arm)) -ne $ns) { throw 'Regular pilot' }
Assert-Rejected { Get-MirrorPackage ($meta + $arm + 'application-debuggable') } '非调试'
Assert-Rejected { Get-MirrorPackage ($web + "native-code: 'x86_64'") } '非调试'
Assert-Rejected { Get-MirrorPackage (@("package: name='not.dd' versionCode='14'", $meta[1], $arm)) } '非调试'
Assert-Rejected { Get-MirrorPackage @($meta[0], $arm) } '非调试'

if ($Apk) {
    $sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { $env:ANDROID_SDK_ROOT }
    $expected = Test-MirrorApk $sdk (Resolve-Path -LiteralPath $Apk).Path
    "Verified signed pilot: $expected"
}

# Exercise the actual command order with two PowerShell stubs. Refuse side effects on failure.
function Invoke-FakeAdb {
    $script:trace += "adb $args"
    if ($args[0] -eq 'devices') { return $script:rows }
    if ($args[3] -eq 'getprop') { return $script:abi }
    if ($args[2] -eq 'install' -and $script:failInstall) { $script:LASTEXITCODE = 1 }
    if ($args[3] -eq 'am') { return 'Status: ok' }
}
function Invoke-FakeMirror { $script:trace += "mirror $args" }
function Test-MirrorApk { return "$ns.webtrial" }

$script:LASTEXITCODE = 0
$script:trace = @()
$script:abi = 'arm64-v8a'
$prior = $env:ADB
try {
    $script:rows = $virtual
    Assert-Rejected { Start-UsbMirror sdk Invoke-FakeAdb Invoke-FakeMirror } '没有找到'
    if ($trace.Count -ne 1) { throw 'Virtual-only host must not run scrcpy or touch a device' }
    $script:rows = $virtual + 'B-2 device'
    $trace = @()
    Start-UsbMirror sdk Invoke-FakeAdb Invoke-FakeMirror
    if ($trace.Count -ne 2 -or $trace[1] -notlike 'mirror --serial=B-2 *--no-audio*--no-clipboard-autosync*') {
        throw 'Mirroring must not install or launch an app'
    }
    $trace = @()
    Start-UsbMirror sdk Invoke-FakeAdb Invoke-FakeMirror B-2 $PSCommandPath
    if ($trace.Count -ne 5 -or $trace[2] -notlike 'adb -s B-2 install -r *' -or
        $trace[3] -ne "adb -s B-2 shell am start -W -n $ns.webtrial/$ns.TabletActivity" -or
        $trace[4] -notlike 'mirror --serial=B-2 *') { throw 'USB install and launch order' }
    $script:abi = 'x86_64'
    $trace = @()
    Assert-Rejected { Start-UsbMirror sdk Invoke-FakeAdb Invoke-FakeMirror B-2 $PSCommandPath } 'ARM64'
    if ($trace.Count -ne 2) { throw 'Wrong ABI must prevent install' }
    $script:abi = 'arm64-v8a'
    $script:failInstall = $true
    $trace = @()
    Assert-Rejected { Start-UsbMirror sdk Invoke-FakeAdb Invoke-FakeMirror B-2 $PSCommandPath } '安装失败'
    if ($trace.Count -ne 3) { throw 'Failed install must not start app or mirror' }
} finally { $env:ADB = $prior }
'USB selection, APK policy, command order and fail-closed checks passed.'
