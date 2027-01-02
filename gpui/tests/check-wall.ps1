# Inspect post-recovery screenshots without requiring ADB access or touching a user's device.
# For the two-up landscape layout with two bright, moving streams and hidden controls.
param(
    [Parameter(Mandatory)][string]$First,
    [Parameter(Mandatory)][string]$Second
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$a = [Drawing.Image]::FromFile((Resolve-Path -LiteralPath $First).Path)
$b = [Drawing.Image]::FromFile((Resolve-Path -LiteralPath $Second).Path)
try {
    if ($a.Width -le $a.Height -or $a.Size -ne $b.Size) { throw 'Expected matching landscape images' }
    foreach ($slot in 0, 1) {
        $visible = 0
        $changed = 0
        for ($i = 0; $i -lt 50; $i++) {
            for ($j = 0; $j -lt 20; $j++) {
                $x = [int](($slot + 0.1 + $i * 0.016) * $a.Width / 2)
                $y = [int]((0.35 + $j * 0.015) * $a.Height)
                $v = $a.GetPixel($x, $y)
                $u = $b.GetPixel($x, $y)
                if ($v.R + $v.G + $v.B -gt 85 -and $u.R + $u.G + $u.B -gt 85) { $visible++ }
                if ([Math]::Abs($v.R - $u.R) + [Math]::Abs($v.G - $u.G) + [Math]::Abs($v.B - $u.B) -gt 18) { $changed++ }
            }
        }
        Write-Output "slot=$slot visible=$visible/1000 changed=$changed/1000"
        if ($visible -lt 60 -or $changed -lt 10) { throw "Slot $slot may still be covered or static. Inspect both captures." }
    }
} finally {
    $a.Dispose()
    $b.Dispose()
}
