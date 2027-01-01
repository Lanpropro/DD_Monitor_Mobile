# Offline by default. Real network playback is explicitly requested.
param([switch]$Live)
$ErrorActionPreference = 'Stop'
if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target' }
$exe = [IO.Path]::GetFullPath((Join-Path $env:CARGO_TARGET_DIR 'debug\dd-preview.exe'))
$app = $exe
$launch = @{}
if ($Live) {
    if (!$env:DDMONITOR_MPV_DLL -or ![IO.Path]::IsPathRooted($env:DDMONITOR_MPV_DLL) -or
        !(Test-Path -LiteralPath $env:DDMONITOR_MPV_DLL -PathType Leaf)) {
        throw 'Set DDMONITOR_MPV_DLL to the full path of a trusted 64-bit libmpv-2.dll.'
    }
    $app = Join-Path (Split-Path $exe) 'dd-live-preview.exe'
    $launch.ArgumentList = '--live'
}
if (Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($app)) -ErrorAction SilentlyContinue | Where-Object Path -eq $app) {
    Write-Output 'DD preview is already running. Close its window before rebuilding.'
    return
}
& cargo build --locked --manifest-path "$PSScriptRoot\Cargo.toml" --bin dd-preview --features windows-preview
if ($LASTEXITCODE) { throw 'Failed to build DD preview.' }
if ($Live) { Copy-Item -LiteralPath $exe -Destination $app -Force }
$preview = Start-Process -FilePath $app @launch -PassThru -WindowStyle Normal
if (!$preview.WaitForInputIdle(10000) -or $preview.HasExited) {
    throw 'DD preview did not open a window.'
}
Write-Output "DD preview started (PID $($preview.Id))."
