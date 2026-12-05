# SPDX-License-Identifier: MIT
# Junta o último frame de várias saídas do headless numa imagem só, com o
# nome de cada uma embaixo. Útil pra conferir uma bateria de testes de olho.
#
#   powershell -ExecutionPolicy Bypass -File tools\headless\contact-sheet.ps1 -Pattern "gba-*" -Output folha.png
param(
    [string]$Pattern = "*",
    [string]$Output = "",
    [int]$Columns = 4,
    [int]$Scale = 1,
    # Largura fixa de cada célula (frames de tamanhos diferentes escalam pra caber).
    [int]$Fit = 0,
    [string]$Dir = ""
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
if (-not $Dir) { $Dir = Join-Path $here "out" }
if (-not $Output) { $Output = Join-Path $Dir "folha.png" }

$runs = Get-ChildItem $Dir -Directory -Filter $Pattern | Sort-Object Name
$shots = @(foreach ($run in $runs) {
    $last = Get-ChildItem $run.FullName -Filter "f*.png" | Sort-Object Name | Select-Object -Last 1
    if ($last) { [pscustomobject]@{ Name = $run.Name; Image = [System.Drawing.Image]::FromFile($last.FullName) } }
})
if (-not $shots) { throw "nenhuma saída em $Dir com $Pattern" }

if ($Fit -gt 0) {
    # Células iguais de Fit x (Fit * 3/4): cada frame escala pra caber.
    $cellW = $Fit
    $cellH = [int]($Fit * 3 / 4) + 16
} else {
    $cellW = ($shots | ForEach-Object { $_.Image.Width } | Measure-Object -Maximum).Maximum * $Scale
    $cellH = ($shots | ForEach-Object { $_.Image.Height } | Measure-Object -Maximum).Maximum * $Scale + 16
}
$rows = [math]::Ceiling($shots.Count / $Columns)
$sheet = [System.Drawing.Bitmap]::new([int]($cellW * [math]::Min($Columns, $shots.Count)), [int]($cellH * $rows))
$g = [System.Drawing.Graphics]::FromImage($sheet)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$g.Clear([System.Drawing.Color]::FromArgb(40, 40, 40))
$font = [System.Drawing.Font]::new("Consolas", 9)
for ($i = 0; $i -lt $shots.Count; $i++) {
    $x = ($i % $Columns) * $cellW
    $y = [math]::Floor($i / $Columns) * $cellH
    $img = $shots[$i].Image
    if ($Fit -gt 0) {
        $k = [math]::Min($cellW / $img.Width, ($cellH - 16) / $img.Height)
        $w = [int]($img.Width * $k); $h = [int]($img.Height * $k)
        $g.DrawImage($img, [int]($x + ($cellW - $w) / 2), [int]($y + ($cellH - 16 - $h) / 2), $w, $h)
    } else {
        $g.DrawImage($img, $x, $y, $img.Width * $Scale, $img.Height * $Scale)
    }
    $g.DrawString($shots[$i].Name, $font, [System.Drawing.Brushes]::White, $x + 2, $y + $cellH - 15)
}
$sheet.Save($Output, [System.Drawing.Imaging.ImageFormat]::Png)
$shots | ForEach-Object { $_.Image.Dispose() }
$g.Dispose(); $sheet.Dispose()
"folha: $Output"
