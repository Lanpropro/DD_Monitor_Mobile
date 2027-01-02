# Windows PowerShell 5.1. Test routing without opening a GUI or accessing live rooms.
$ErrorActionPreference = 'Stop'
$base = [IO.Path]::GetTempPath()
$root = Join-Path $base ("DD Monitor entry " + [guid]::NewGuid().ToString('N'))
$bundle = Join-Path $root 'build\windows\x64\runner\Debug'
$entry = Join-Path $root 'run.cmd'
$result = Join-Path $bundle 'mode.txt'
New-Item -ItemType Directory -Path "$bundle\data\flutter_assets" -Force | Out-Null
try {
    Copy-Item -LiteralPath "$PSScriptRoot\..\run.cmd" -Destination $entry
    Add-Type -OutputType WindowsApplication -OutputAssembly "$bundle\ddmonitor.exe" -TypeDefinition @"
using System.IO;
public class Preview {
    public static void Main(string[] args) {
        File.WriteAllText("mode.txt", args.Length == 0 ? "offline" : string.Join(" ", args));
    }
}
"@
    New-Item -ItemType File -Path "$bundle\flutter_windows.dll", "$bundle\ddmonitor_core.dll" | Out-Null
    New-Item -ItemType Directory -Path "$root\tools" | Out-Null
    Set-Content -LiteralPath "$root\tools\build-mobile.ps1" -Value 'exit 1' -Encoding Ascii
    Set-Content -LiteralPath "$root\flutter.bat" -Value '@exit /b 2' -Encoding Ascii

    # A missing Flutter bundle must propagate the failed build, never start the EXE.
    & $entry
    if ($LASTEXITCODE -ne 1 -or (Test-Path -LiteralPath $result)) { throw 'Incomplete build launched' }
    New-Item -ItemType File -Path "$bundle\data\flutter_assets\kernel_blob.bin" | Out-Null
    foreach ($option in @('', '--flutter-preview', '--flutter-live')) {
        if ($option) { & $entry $option } else { & $entry }
        if ($LASTEXITCODE) { throw "Launcher failed for '$option'" }
        $expected = if ($option -eq '--flutter-live') { '--live' } else { 'offline' }
        for ($i = 0; $i -lt 100 -and !(Test-Path -LiteralPath $result); $i++) {
            Start-Sleep -Milliseconds 50
        }
        if ((Get-Content -LiteralPath $result -Raw) -ne $expected) { throw "Wrong mode for '$option'" }
        Remove-Item -LiteralPath $result
    }
    & $entry -d test-device
    if ($LASTEXITCODE -ne 2) { throw 'Flutter device arguments lost' }
    Write-Output 'PASS: default, offline, live, device and incomplete bundle.'
} finally {
    $target = (Resolve-Path -LiteralPath $root).Path
    if ($target -eq [IO.Path]::GetFullPath($root) -and
        (Split-Path $target -Parent) -eq $base.TrimEnd('\') -and
        (Split-Path $target -Leaf) -match '^DD Monitor entry [a-f0-9]{32}$') {
        Remove-Item -LiteralPath $target -Recurse -Force
    }
}
