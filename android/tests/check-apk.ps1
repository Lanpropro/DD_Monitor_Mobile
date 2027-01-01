[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Apk,
    [ValidateSet('arm64-v8a', 'x86_64')][string[]]$Abi = @('arm64-v8a')
)

# Inspect the actual package without installing it or opening the signing key.
$ErrorActionPreference = 'Stop'
$Apk = (Resolve-Path -LiteralPath $Apk).Path
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { $env:ANDROID_SDK_ROOT }
$tools = Join-Path $sdk 'build-tools\36.0.0'
$ndk = if ($env:ANDROID_NDK_HOME) { $env:ANDROID_NDK_HOME } else { Join-Path $sdk 'ndk\28.2.13676358' }
$bin = Join-Path $ndk 'toolchains\llvm\prebuilt\windows-x86_64\bin'
$info = & "$tools\aapt.exe" dump badging $Apk
if ($LASTEXITCODE -or $info[0] -notlike "package: name='io.github.lanpropro.ddmonitor.flutter' *" -or
    $info -notcontains "sdkVersion:'26'" -or
    -not ($info -like "launchable-activity: name='io.github.lanpropro.ddmonitor.gpui.TabletActivity'*")) {
    throw 'Unexpected application ID, SDK or activity.'
}
& "$tools\zipalign.exe" -c -P 16 4 $Apk
if ($LASTEXITCODE) { throw 'APK alignment check failed.' }

Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($Apk)
try {
    $names = $zip.Entries.FullName
    $abis = @($names -like 'lib/*/*.so' | ForEach-Object { ($_ -split '/')[1] } | Sort-Object -Unique)
    if ((Compare-Object $Abi $abis) -or ($names -like 'lib/*/libddmonitor_gpui.so')) {
        throw "Unexpected libraries or ABI set: $abis"
    }
    foreach ($arch in $Abi) {
        $entry = $zip.GetEntry("lib/$arch/libddmonitor_core.so")
        if (!$entry -or $names -notcontains "lib/$arch/libflutter.so") {
            throw "Missing Rust or Flutter library for $arch"
        }
        $tmp = [IO.Path]::GetTempFileName()
        try {
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $tmp, $true)
            $headers = & "$bin\llvm-readelf.exe" -h -l $tmp
            $machine = if ($arch -eq 'arm64-v8a') { 'AArch64' } else { 'X86-64' }
            $loads = @($headers -match '^\s+LOAD\s')
            if ($LASTEXITCODE -or !($headers -match "Machine:.*$machine") -or !$loads.Count -or
                ($loads -notmatch '\s0x4000$')) { throw "Wrong architecture or alignment for $arch" }
            $symbols = & "$bin\llvm-nm.exe" -D --defined-only $tmp
            if ($LASTEXITCODE) { throw "Cannot inspect Rust symbols for $arch" }
            foreach ($name in 'frb_get_rust_content_hash','frb_init_frb_dart_api_dl',
                'frb_pde_ffi_dispatcher_primary','frb_pde_ffi_dispatcher_sync','store_dart_post_cobject') {
                if (!($symbols -match "\s$name$")) { throw "Missing $name for $arch" }
            }
        } finally {
            Remove-Item -LiteralPath $tmp
        }
    }
} finally {
    $zip.Dispose()
}
Write-Output "$($info[0]) ABIs: $abis. Rust entry points and 16 KiB alignment verified."
