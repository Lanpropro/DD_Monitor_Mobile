[CmdletBinding()]
param([string]$Serial, [string]$InstallApk)
$ErrorActionPreference = 'Stop'

# Windows ADB does not always print a usb: field. Exclude emulator, TCP and mDNS IDs.
function Select-MirrorDevice([string[]]$Rows, [string]$Requested) {
    $phones = @(foreach ($row in $Rows) {
        if ($row -notmatch '^([A-Za-z0-9][A-Za-z0-9._-]*)\s+(\S+)') { continue }
        $id = $Matches[1]
        $state = $Matches[2]
        if ($id -match '^(emulator-|List$)|\._adb-') { continue }
        if (!$Requested -or $id -ceq $Requested) {
            [pscustomobject]@{ Id = $id; State = $state }
        }
    })
    if (!$phones.Count) { throw '没有找到 USB 真机。请用数据线连接，打开开发者选项中的 USB 调试并在设备上授权。' }
    if ($phones.Count -gt 1) { throw '检测到多台 USB 设备。请仅保留目标设备，或用 adb devices 核对后传入 -Serial 序列号。' }
    if ($phones[0].State -eq 'unauthorized') { throw 'USB 调试未授权。请解锁设备，核对并允许这台电脑后重试。' }
    if ($phones[0].State -ne 'device') { throw 'USB 设备离线或尚未就绪。请解锁设备或重新连接数据线。' }
    $phones[0].Id
}

function Get-MirrorPackage([string[]]$Info) {
    $namespace = 'io.github.lanpropro.ddmonitor.gpui'
    if (!$Info -or $Info[0] -cnotmatch "^package: name='(io\.github\.lanpropro\.ddmonitor\.gpui(?:\.webtrial)?)' " -or
        $Info -notcontains "native-code: 'arm64-v8a'" -or $Info -contains 'application-debuggable' -or
        !($Info -like "launchable-activity: name='$namespace.TabletActivity'*")) {
        throw '仅接受 DD Monitor 的 ARM64 非调试试用包或网页登录实验包。'
    }
    $Matches[1]
}

function Test-MirrorApk([string]$Sdk, [string]$File) {
    $pin = $env:DDMONITOR_PILOT_CERT_SHA256
    if ($pin -notmatch '^[0-9a-f]{64}$') { throw '请先设置可信签名证书摘要 DDMONITOR_PILOT_CERT_SHA256。' }
    $tools = Join-Path $Sdk 'build-tools\36.0.0'
    $info = & "$tools\aapt.exe" dump badging $File
    if ($LASTEXITCODE) { throw '无法读取 APK。' }
    $id = Get-MirrorPackage $info
    $lines = & "$env:JAVA_HOME\bin\java.exe" -jar "$tools\lib\apksigner.jar" verify --print-certs $File
    $signers = @($lines -match '^Signer #\d+ certificate SHA-256 digest: ')
    if ($LASTEXITCODE -or $signers.Count -ne 1 -or $signers[0] -ne "Signer #1 certificate SHA-256 digest: $pin") {
        throw 'APK 验签失败或签名证书不匹配，已取消安装。'
    }
    $id
}

function Start-UsbMirror([string]$Sdk, [string]$Adb, [string]$Scrcpy, [string]$Requested, [string]$Apk) {
    if ($env:ADB_SERVER_SOCKET -or $env:ANDROID_ADB_SERVER_ADDRESS) {
        throw '只支持默认的本机 ADB，请先检查 ADB_SERVER_SOCKET 和 ANDROID_ADB_SERVER_ADDRESS。'
    }
    $rows = @(& $Adb devices)
    if ($LASTEXITCODE) { throw '无法列出 ADB 设备。' }
    $id = Select-MirrorDevice $rows $Requested
    if ($Apk) {
        $file = (Resolve-Path -LiteralPath $Apk).Path
        $package = Test-MirrorApk $Sdk $file
        $abi = & $Adb -s $id shell getprop ro.product.cpu.abi
        if ($LASTEXITCODE -or $abi -ne 'arm64-v8a') { throw '请选择已授权的 ARM64 安卓真机。' }
        & $Adb -s $id install -r $file
        if ($LASTEXITCODE) { throw '安装失败。未尝试卸载旧版或清除数据。' }
        $start = & $Adb -s $id shell am start -W -n "$package/io.github.lanpropro.ddmonitor.gpui.TabletActivity"
        if ($LASTEXITCODE -or $start -notcontains 'Status: ok') { throw 'DD Monitor 未能启动。' }
    }
    # Keep audio on the phone. Do not wake it or synchronize the shared clipboard.
    $env:ADB = $Adb
    & $Scrcpy "--serial=$id" --max-size=1280 --max-fps=30 --video-bit-rate=4M --no-audio --no-clipboard-autosync --no-power-on
    if ($LASTEXITCODE) { throw '投屏已中断，请检查 USB 连接和 scrcpy 版本。' }
}

if ($MyInvocation.InvocationName -eq '.') { return }
try {
    $sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { $env:ANDROID_SDK_ROOT }
    if (!$sdk) { throw '请设置 ANDROID_HOME 指向 Android SDK。' }
    $mirror = if ($env:SCRCPY_EXE) { $env:SCRCPY_EXE } else { (Get-Command scrcpy.exe -ErrorAction SilentlyContinue).Source }
    if (!$mirror -or !(Test-Path -LiteralPath $mirror -PathType Leaf)) { throw '请将 SCRCPY_EXE 指向 scrcpy.exe。' }
    Start-UsbMirror $sdk "$sdk\platform-tools\adb.exe" $mirror $Serial $InstallApk
} catch {
    Write-Host "[DD] $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
