# SPDX-License-Identifier: MIT
# Copia arquivos de dados de um repositório (num commit fixo) pra dentro de
# assets/system/ de um plugin: o que o emulador espera achar na pasta de
# sistema e não é BIOS (a pasta Sys do Dolphin, as fontes do PPSSPP...).
# Clona só o necessário (sparse, sem blobs fora dos caminhos pedidos) em
# AnyConsole-deps\<Name>-files.
#
#   & (Join-Path $here "..\source-files.ps1") -Name dolphin -Repo https://github.com/libretro/dolphin.git `
#       -Commit ... -Paths "Data/Sys" -Dest (Join-Path $here "src\main\assets\system\dolphin-emu\Sys")
param(
    [Parameter(Mandatory)][string]$Name,
    [Parameter(Mandatory)][string]$Repo,
    [Parameter(Mandatory)][string]$Commit,
    # Caminhos no repositório. Uma pasta vai inteira; o conteúdo cai em -Dest
    # mantendo o que vem depois de -Strip.
    [Parameter(Mandatory)][string[]]$Paths,
    [Parameter(Mandatory)][string]$Dest,
    [string]$Strip = "",
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
if (-not $Deps) { $Deps = Join-Path $root "..\AnyConsole-deps" }
$src = Join-Path $Deps "$Name-files"

if (-not (Test-Path (Join-Path $src ".git"))) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none --no-checkout --sparse $Repo $src
    if ($LASTEXITCODE) { throw "clone de $Repo falhou" }
}
git -C $src sparse-checkout set --no-cone @($Paths | ForEach-Object { "/$_" })
if ($LASTEXITCODE) { throw "sparse-checkout falhou" }
git -C $src fetch --filter=blob:none origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }

if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
New-Item -ItemType Directory -Force $Dest | Out-Null
foreach ($p in $Paths) {
    $from = Join-Path $src $p
    if (-not (Test-Path $from)) { throw "$p não existe em $Commit" }
    $rel = $p
    if ($Strip -and $rel.StartsWith($Strip)) { $rel = $rel.Substring($Strip.Length).TrimStart("/") }
    $to = if ($rel) { Join-Path $Dest $rel } else { $Dest }
    if ((Get-Item $from).PSIsContainer) {
        New-Item -ItemType Directory -Force $to | Out-Null
        Copy-Item -Recurse -Force (Join-Path $from "*") $to
    } else {
        New-Item -ItemType Directory -Force (Split-Path -Parent $to) | Out-Null
        Copy-Item -Force $from $to
    }
}
$n = (Get-ChildItem $Dest -Recurse -File | Measure-Object).Count
Write-Host "$n arquivos em $Dest"
