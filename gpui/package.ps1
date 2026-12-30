[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Library,
    [Parameter(Mandatory)][string]$OutputDir,
    [string]$Keystore
)

$ErrorActionPreference = 'Stop'
$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = $env:ANDROID_SDK_ROOT }
if (-not $sdk) { throw 'Set ANDROID_HOME to the Android SDK directory.' }
$tools = Join-Path $sdk 'build-tools\36.0.0'
$androidJar = Join-Path $sdk 'platforms\android-36\android.jar'
$Library = (Resolve-Path -LiteralPath $Library).Path
$OutputDir = [IO.Directory]::CreateDirectory($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDir)).FullName
$unsigned = Join-Path $OutputDir 'ddmonitor-gpui-unsigned.apk'
$aligned = Join-Path $OutputDir 'ddmonitor-gpui-aligned.apk'
$apk = Join-Path $OutputDir 'ddmonitor-gpui.apk'

# The APK contains exactly one ABI. Reject incompatible ELF headers before packaging.
$inputFile = [IO.File]::OpenRead($Library)
try {
    $header = New-Object byte[] 20
    if ($inputFile.Read($header, 0, 20) -ne 20 -or
        [BitConverter]::ToString($header, 0, 6) -ne '7F-45-4C-46-02-01' -or
        [BitConverter]::ToUInt16($header, 16) -ne 3 -or
        [BitConverter]::ToUInt16($header, 18) -ne 62) {
        throw 'Expected an x86_64 ELF shared library.'
    }
} finally {
    $inputFile.Dispose()
}

if (-not $Keystore) {
    $androidUser = $env:ANDROID_USER_HOME
    if (-not $androidUser) { $androidUser = Join-Path $env:USERPROFILE '.android' }
    $Keystore = Join-Path $androidUser 'debug.keystore'
    if (-not (Test-Path -LiteralPath $Keystore -PathType Leaf)) {
        $Keystore = Join-Path $OutputDir 'debug.keystore'
        if (-not (Test-Path -LiteralPath $Keystore -PathType Leaf)) {
            $keytool = if ($env:JAVA_HOME) { Join-Path $env:JAVA_HOME 'bin\keytool.exe' } else { 'keytool.exe' }
            & $keytool -genkeypair -keystore $Keystore -storepass android -keypass android -alias androiddebugkey `
                -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Android Debug,O=Android,C=US'
            if ($LASTEXITCODE) { throw "keytool failed ($LASTEXITCODE)" }
        }
    }
}
$Keystore = (Resolve-Path -LiteralPath $Keystore).Path

Add-Type -AssemblyName System.IO.Compression.FileSystem
try {
    & "$tools\aapt2.exe" link -o $unsigned -I $androidJar --manifest "$PSScriptRoot\AndroidManifest.xml"
    if ($LASTEXITCODE) { throw "aapt2 link failed ($LASTEXITCODE)" }
    $zip = [IO.Compression.ZipFile]::Open($unsigned, [IO.Compression.ZipArchiveMode]::Update)
    try {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $zip, $Library, 'lib/x86_64/libddmonitor_gpui.so', [IO.Compression.CompressionLevel]::NoCompression
        )
    } finally {
        $zip.Dispose()
    }

    & "$tools\zipalign.exe" -P 16 -f 4 $unsigned $aligned
    if ($LASTEXITCODE) { throw "zipalign failed ($LASTEXITCODE)" }
    & "$tools\apksigner.bat" sign --ks $Keystore --ks-key-alias androiddebugkey `
        --ks-pass pass:android --key-pass pass:android --v4-signing-enabled false --out $apk $aligned
    if ($LASTEXITCODE) { throw "apksigner sign failed ($LASTEXITCODE)" }
    & "$tools\apksigner.bat" verify $apk
    if ($LASTEXITCODE) { throw "apksigner verify failed ($LASTEXITCODE)" }
    & "$tools\zipalign.exe" -c -P 16 4 $apk
    if ($LASTEXITCODE) { throw "APK alignment check failed ($LASTEXITCODE)" }
    Write-Output $apk
} finally {
    Remove-Item -LiteralPath $unsigned, $aligned -Force -ErrorAction SilentlyContinue
}
