# SPDX-License-Identifier: MIT
# Lê frames salvos da ROM de entrada do SNES (cores/bsnes/testrom) e diz
# quais botões do controle 1 o jogo via (faixa branca = apertado).
#
#   powershell -ExecutionPolicy Bypass -File tools\headless\snes-input.ps1 -Png "out\snes-input\*.png"
#   ... -Expect "B,START,RIGHT"   (confere o último frame; sai com 1 se não bater)
#
# Os nomes são os do controle do SNES, não os do ICore.
param(
    [Parameter(Mandatory)] [string]$Png,
    [string]$Expect = ""
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

# Faixas de 18 linhas, de cima pra baixo (ver build.ps1 da ROM).
$bands = "B", "Y", "SELECT", "START", "UP", "DOWN", "LEFT", "RIGHT", "A", "X", "L", "R"

function Read-Buttons([string]$path) {
    $img = [System.Drawing.Bitmap]::FromFile($path)
    try {
        $scale = $img.Height / 224   # 448 linhas no modo entrelaçado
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
