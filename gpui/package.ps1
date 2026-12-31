[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Library,
    [Parameter(Mandatory)][string]$OutputDir,
    [Parameter(Mandatory)][ValidateSet('x86_64','arm64-v8a')][string]$Abi,
    [string]$Keystore,
    [switch]$Pilot,
    [switch]$WebTrial
)

$ErrorActionPreference = 'Stop'
if ($WebTrial -and (-not $Pilot -or $Abi -ne 'x86_64')) { throw 'Web trial is an x86_64 pilot build only.' }
$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = $env:ANDROID_SDK_ROOT }
if (-not $sdk) { throw 'Set ANDROID_HOME to the Android SDK directory.' }
$tools = Join-Path $sdk 'build-tools\36.0.0'

$Library = (Resolve-Path -LiteralPath $Library).Path
$OutputDir = [IO.Directory]::CreateDirectory($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDir)).FullName


$apk = Join-Path $OutputDir 'ddmonitor-gpui.apk'

# The APK contains exactly one ABI. Reject incompatible ELF headers before packaging.
$inputFile = [IO.File]::OpenRead($Library)
try {
    $header = New-Object byte[] 20
    if ($inputFile.Read($header, 0, 20) -ne 20 -or
        [BitConverter]::ToString($header, 0, 6) -ne '7F-45-4C-46-02-01' -or
        [BitConverter]::ToUInt16($header, 16) -ne 3 -or
        [BitConverter]::ToUInt16($header, 18) -ne $(if ($Abi -eq 'arm64-v8a') { 183 } else { 62 })) {
        throw 'ELF architecture does not match the requested ABI.'
    }
} finally {
    $inputFile.Dispose()
}

if (-not $Keystore) {
    $androidUser = $env:ANDROID_USER_HOME
    if (-not $androidUser) { $androidUser = Join-Path $env:USERPROFILE '.android' }
    $Keystore = Join-Path $androidUser 'debug.keystore'
    if (-not (Test-Path -LiteralPath $Keystore -PathType Leaf)) {
        if ($Pilot) { throw 'Pilot builds require the existing internal signing key.' }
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

$native = [IO.Directory]::CreateDirectory((Join-Path $OutputDir "jniLibs\$Abi")).FullName
Copy-Item -LiteralPath $Library -Destination (Join-Path $native 'libddmonitor_gpui.so') -Force
$gradle = if (Test-Path -LiteralPath "$PSScriptRoot\..\android\gradlew.bat") {
    "$PSScriptRoot\..\android\gradlew.bat"
} else { 'gradle.bat' }
$variant = if ($Pilot) { 'pilot' } else { 'debug' }
$buildArgs = @('-p', $PSScriptRoot, '--console=plain', "-PoutputDir=$OutputDir", "-PdebugKey=$Keystore")
if ($WebTrial) { $buildArgs += '-PwebTrial=true' }
if ($env:CARGO_NET_OFFLINE -eq 'true') { $buildArgs += '--offline' }
if ($env:CARGO_BUILD_JOBS -eq '1') { $buildArgs += '--max-workers=1' } else { $buildArgs += '--max-workers=3' }
$task = if ($Pilot) { 'assemblePilot' } else { 'assembleDebug' }
& $gradle @buildArgs $task
if ($LASTEXITCODE) { throw "Android build failed ($LASTEXITCODE)" }
$built = Get-ChildItem -LiteralPath "$OutputDir\build\outputs\apk\$variant" -Filter '*.apk'
if (@($built).Count -ne 1) { throw 'Expected a single APK.' }
Copy-Item -LiteralPath $built.FullName -Destination $apk -Force
& "$tools\apksigner.bat" verify $apk
if ($LASTEXITCODE) { throw 'APK signing verification failed.' }
& "$tools\zipalign.exe" -c -P 16 4 $apk
if ($LASTEXITCODE) { throw 'APK alignment check failed.' }
Write-Output $apk
