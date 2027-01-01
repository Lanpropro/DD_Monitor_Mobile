# Native offline viewer. No Android tools, emulator or network session required.
$ErrorActionPreference = 'Stop'
if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target' }
$exe = [IO.Path]::GetFullPath((Join-Path $env:CARGO_TARGET_DIR 'debug\dd-preview.exe'))
if (Get-Process -Name dd-preview -ErrorAction SilentlyContinue | Where-Object Path -eq $exe) {
    Write-Output 'DD preview is already running. Close its window before rebuilding.'
    return
}
& cargo build --locked --manifest-path "$PSScriptRoot\Cargo.toml" --bin dd-preview --features windows-preview
if ($LASTEXITCODE) { throw 'Failed to build DD preview.' }
$preview = Start-Process -FilePath $exe -PassThru -WindowStyle Normal
if (!$preview.WaitForInputIdle(10000) -or $preview.HasExited) {
    throw 'DD preview did not open a window.'
}
Write-Output "DD preview started (PID $($preview.Id))."
