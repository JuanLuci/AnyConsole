# SPDX-License-Identifier: MIT
# Checks the color of the center pixel of frames saved by the headless runner.
# Meant for our input ROMs (Master System, Atari 2600), which paint the screen
# with a color that depends on the buttons.
#
#   powershell -ExecutionPolicy Bypass -File tools\headless\pixel-check.ps1 -Dir out\suite-sms-input -Expect "100=00AA55,180=5500AA"
#
# Frame N = the file fNNNNN.png (Android) or frame-NNNNNN.png (Windows).
param(
    [Parameter(Mandatory)] [string]$Dir,
    [Parameter(Mandatory)] [string]$Expect,
    [int]$Tolerance = 12
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$failed = 0
foreach ($pair in ($Expect -split ",")) {
    $frame, $hex = $pair.Trim() -split "="
    $n = [int]$frame
    $file = @(Get-ChildItem $Dir -Filter "*.png" | Where-Object { $_.BaseName -match "^(f|frame-)0*$n$" })[0]
    if (-not $file) { "FALTA   frame $n em $Dir"; $failed++; continue }
    $img = [System.Drawing.Bitmap]::FromFile($file.FullName)
    try { $c = $img.GetPixel([int]($img.Width / 2), [int]($img.Height / 2)) } finally { $img.Dispose() }
    $want = [Convert]::ToInt32($hex, 16)
    $wr = ($want -shr 16) -band 0xFF; $wg = ($want -shr 8) -band 0xFF; $wb = $want -band 0xFF
    $got = "{0:X2}{1:X2}{2:X2}" -f $c.R, $c.G, $c.B
    $ok = [math]::Abs($c.R - $wr) -le $Tolerance -and [math]::Abs($c.G - $wg) -le $Tolerance -and [math]::Abs($c.B - $wb) -le $Tolerance
    if ($ok) { "ok      frame $n = $got" } else { "FALHOU  frame $n = $got, esperado $($hex.ToUpper())"; $failed++ }
}
exit [int]($failed -gt 0)
