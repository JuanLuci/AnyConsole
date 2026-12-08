# SPDX-License-Identifier: MIT
# Reads saved frames from the SNES input ROM (cores/bsnes/testrom) and tells
# which controller 1 buttons the game saw (white band = pressed).
#
#   powershell -ExecutionPolicy Bypass -File tools\headless\snes-input.ps1 -Png "out\snes-input\*.png"
#   ... -Expect "B,START,RIGHT"   (checks the last frame; exits with 1 if it doesn't match)
#
# The names are the SNES controller's, not ICore's.
param(
    [Parameter(Mandatory)] [string]$Png,
    [string]$Expect = ""
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

# 18-line bands, from top to bottom (see the ROM's build.ps1).
$bands = "B", "Y", "SELECT", "START", "UP", "DOWN", "LEFT", "RIGHT", "A", "X", "L", "R"

function Read-Buttons([string]$path) {
    $img = [System.Drawing.Bitmap]::FromFile($path)
    try {
        $scale = $img.Height / 224   # 448 lines in interlaced mode
        $pressed = @(for ($i = 0; $i -lt $bands.Count; $i++) {
            $c = $img.GetPixel([int]($img.Width / 2), [int]((18 * $i + 9) * $scale))
            if ($c.R + $c.G + $c.B -gt 384) { $bands[$i] }
        })
    } finally { $img.Dispose() }
    [pscustomobject]@{ Frame = Split-Path $path -Leaf; Buttons = ($pressed -join ",") }
}

$files = @(Get-ChildItem $Png | Sort-Object Name)
if (-not $files) { throw "nenhum PNG em $Png" }
$rows = @($files | ForEach-Object { Read-Buttons $_.FullName })
$rows | Format-Table -AutoSize | Out-String -Width 200
if ($Expect) {
    $want = @($Expect.ToUpper() -split "," | Where-Object { $_ } | Sort-Object) -join ","
    $got = @($rows[-1].Buttons -split "," | Where-Object { $_ } | Sort-Object) -join ","
    if ($want -ne $got) { "esperado [$want], veio [$got] em $($rows[-1].Frame)"; exit 1 }
    "ok: $($rows[-1].Frame) = [$got]"
}
