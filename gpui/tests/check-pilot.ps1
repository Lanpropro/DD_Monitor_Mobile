[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Apk,
    [Parameter(Mandatory)][ValidateSet('x86_64','arm64-v8a')][string]$Abi,
    [switch]$WebTrial,
    [string]$Previous
)

# Read-only package inspection. Never connect to a device or open the signing key.
$ErrorActionPreference = 'Stop'
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { $env:ANDROID_SDK_ROOT }
$tools = Join-Path $sdk 'build-tools\36.0.0'
$Apk = (Resolve-Path -LiteralPath $Apk).Path
$project = Split-Path $PSScriptRoot -Parent
[xml]$manifest = Get-Content -LiteralPath "$project\AndroidManifest.xml" -Raw
$code = $manifest.manifest.versionCode
$version = $manifest.manifest.versionName
$namespace = 'io.github.lanpropro.ddmonitor.gpui'
$id = if ($WebTrial) { "$namespace.webtrial" } else { $namespace }
if (-not (Select-String -LiteralPath "$project\Cargo.toml" -SimpleMatch ('version = "' + $version + '"') -Quiet)) {
    throw 'Rust and Android versions differ.'
}

$label = if ($WebTrial) { 'DD ' + [char]0x7f51 + [char]0x9875 + [char]0x5b9e + [char]0x9a8c } else { 'DD Monitor' }
if ($WebTrial) { $version += '-web' }

function Get-PilotSigner([string]$File) {
    $line = @(& "$tools\apksigner.bat" verify --print-certs $File | Select-String '^Signer #\d+ certificate SHA-256 digest: ')
    if ($LASTEXITCODE -or $line.Count -ne 1) { throw 'Expected a single verified signer.' }
    ($line[0].Line -split ': ')[1]
}

$info = & "$tools\aapt.exe" dump badging $Apk
if ($LASTEXITCODE) { throw 'Unable to read APK metadata.' }
$header = $info[0]
if (-not $header.StartsWith("package: name='$id' versionCode='$code' versionName='$version' ") -or
    $info -notcontains "application-label:'$label'" -or
    $info -notcontains "sdkVersion:'26'" -or $info -notcontains "targetSdkVersion:'36'" -or
    $info -notcontains "native-code: '$Abi'" -or $info -contains 'application-debuggable' -or
    -not ($info -like "launchable-activity: name='$namespace.TabletActivity'*")) {
    throw 'Unexpected pilot identity, SDK, ABI, entry point or debugging flag.'
}
# The merged Media3 manifest also requests WAKE_LOCK.
$permissions = @($info -like 'uses-permission*')
$expected = 'INTERNET','ACCESS_NETWORK_STATE','WAKE_LOCK' | ForEach-Object { "uses-permission: name='android.permission.$_'" }
if (Compare-Object $expected $permissions) {
    throw "Review merged permissions: $permissions"
}
$xml = & "$tools\aapt.exe" dump xmltree $Apk AndroidManifest.xml
if ($LASTEXITCODE -or -not ($xml -match 'android:allowBackup\(.*\)=\(type 0x12\)0x0$') -or
    -not ($xml -match 'android:usesCleartextTraffic\(.*\)=\(type 0x12\)0x0$') -or
    -not ($xml -match 'android:icon\(.*\)=@0x') -or
    -not ($xml -match '"tv\.danmaku\.bili"') -or -not ($xml -match '"tv\.danmaku\.bilibilihd"')) {
    throw 'Check privacy, icon and client visibility in the merged manifest.'
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($Apk)
try {
    $names = $zip.Entries.FullName
    if ($names -notcontains 'classes.dex') { throw 'Missing Android application code.' }
    $libs = @($names -like 'lib/*')
    if ($libs.Count -ne 1 -or $libs[0] -ne "lib/$Abi/libddmonitor_gpui.so") { throw 'Wrong native libraries.' }
    if ($names -match '(?i)(^assets/|^.*\.(keystore|jks|key|log|pem|p12|bak|sqlite|db|apk|tsv)$)') {
        throw 'Unexpected data in pilot APK.'
    }
    foreach ($entry in $zip.Entries | Where-Object { $_.FullName -match '^(classes\d*\.dex|lib/.+\.so)$' }) {
        $stream = [IO.StreamReader]::new($entry.Open(), [Text.Encoding]::ASCII)
        try { $contents = $stream.ReadToEnd() } finally { $stream.Dispose() }
        foreach ($marker in 'passport-login/web/qrcode/', 'qrcode_key', 'Lcom/google/zxing/',
                  'width="960" height="540" viewBox="0 0 960 540"', ':\Users\') {
            if ($contents.Contains($marker)) { throw "Unexpected pilot payload in $($entry.FullName): $marker" }
        }
        if ($entry.FullName -like '*.so') {
            foreach ($entryPoint in 'ANativeActivity_onCreate','Java_io_github_lanpropro_ddmonitor_gpui_TabletActivity_signal') {
                if (-not $contents.Contains($entryPoint)) { throw "Missing native entry point $entryPoint" }
            }
        }
    }
} finally { $zip.Dispose() }
& "$tools\zipalign.exe" -c -P 16 4 $Apk
if ($LASTEXITCODE) { throw 'APK alignment check failed.' }
$signer = Get-PilotSigner $Apk
if ($Previous) {
    $oldInfo = & "$tools\aapt.exe" dump badging $Previous
    if ($LASTEXITCODE -or -not $oldInfo[0].StartsWith("package: name='$id' ") -or
        $oldInfo[0] -notmatch "versionCode='(\d+)'" -or [int]$Matches[1] -ge [int]$code -or
        $oldInfo -notcontains "native-code: '$Abi'" -or (Get-PilotSigner $Previous) -ne $signer) {
        throw 'Check the previous application, version, ABI and signer.'
    }
}
[pscustomobject]@{
    version = $version
    versionCode = [int]$code
    abi = $Abi
    bytes = (Get-Item -LiteralPath $Apk).Length
    sha256 = (Get-FileHash -LiteralPath $Apk -Algorithm SHA256).Hash
    signer = $signer
    previousChecked = [bool]$Previous
}
