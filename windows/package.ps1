# Monta a pasta do AnyConsole pra Windows, pronta pra rodar ou zipar:
#
#   windows/shell/target/dist/AnyConsole/
#     anyconsole.exe             o shell (iced)
#     anyconsole-corehost.exe    o processo de core (um por jogo aberto)
#     cores/*_libretro.dll       os cores achados nesta máquina
#     LEIAME.txt
#
# e, se não passar -NoZip, windows/shell/target/dist/AnyConsole-windows-x64.zip.
#
# Os cores vêm de windows/cores/mgba/bin (mGBA compilado aqui) e de
# ../AnyConsole-deps/downloads/buildbot-win64 (buildbot do libretro). Nenhum
# BIOS, chave ou ROM entra no pacote. Cores com licença não comercial
# (snes9x, Genesis Plus GX, PicoDrive, FBNeo) ficam de fora mesmo se
# estiverem nessas pastas.
#
# Uso:
#   powershell -ExecutionPolicy Bypass -File windows\package.ps1
#   ... -Jobs 2        mais threads no cargo (padrão 1: a máquina tem pouca RAM)
#   ... -NoBuild       só monta a pasta com o que já está compilado
#   ... -NoCores       pacote sem DLLs de core
#   ... -NoZip         não gera o .zip

param(
    [int]$Jobs = 1,
    [switch]$NoBuild,
    [switch]$NoCores,
    [switch]$NoZip
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$shell = Join-Path $repo 'windows\shell'
$runtime = Join-Path $repo 'runtime'

function Invoke-Cargo([string]$dir, [string[]]$cargoArgs) {
    Push-Location $dir
    try {
        & cargo @cargoArgs
        if ($LASTEXITCODE -ne 0) { throw "cargo $($cargoArgs -join ' ') falhou em $dir" }
    } finally {
        Pop-Location
    }
}

if (-not $NoBuild) {
    Write-Host '== corehost (release)'
    Invoke-Cargo $runtime @('build', '--release', '-j', "$Jobs", '-p', 'anyconsole-winhost', '--bin', 'anyconsole-corehost')
    Write-Host '== shell (release)'
    Invoke-Cargo $shell @('build', '--release', '-j', "$Jobs")
}

$exe = Join-Path $shell 'target\release\anyconsole.exe'
$corehost = Join-Path $runtime 'target\release\anyconsole-corehost.exe'
foreach ($f in @($exe, $corehost)) {
    if (-not (Test-Path $f)) { throw "Falta $f (rode sem -NoBuild)" }
}

$distRoot = Join-Path $shell 'target\dist'
$dist = Join-Path $distRoot 'AnyConsole'
if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory -Force (Join-Path $dist 'cores') | Out-Null
New-Item -ItemType Directory -Force (Join-Path $dist 'emulators') | Out-Null

Copy-Item $exe $dist
Copy-Item $corehost $dist

$cores = @()
if (-not $NoCores) {
    $blocked = @('snes9x', 'genesis_plus_gx', 'picodrive', 'fbneo', 'fbalpha')
    $sources = @(
        (Join-Path $repo 'windows\cores\mgba\bin'),
        (Join-Path (Split-Path -Parent $repo) 'AnyConsole-deps\downloads\buildbot-win64')
    )
    $seen = @{}
    foreach ($src in $sources) {
        if (-not (Test-Path $src)) { continue }
        foreach ($dll in Get-ChildItem -Path $src -Filter '*_libretro.dll' -File) {
            $name = $dll.BaseName -replace '_libretro$', ''
            if ($blocked -contains $name) { Write-Host "   pulando $($dll.Name) (licença não comercial)"; continue }
            if ($seen.ContainsKey($dll.Name)) { continue }
            $seen[$dll.Name] = $true
            Copy-Item $dll.FullName (Join-Path $dist 'cores')
            $cores += $dll.Name
        }
    }
}

$coreList = if ($cores.Count -gt 0) { ($cores | Sort-Object | ForEach-Object { "  - $_" }) -join "`r`n" } else { '  (nenhum)' }
$readme = @"
AnyConsole para Windows
=======================

Abra o anyconsole.exe. Ele acha o anyconsole-corehost.exe e a pasta "cores"
ao lado dele. Cores também podem ficar em %APPDATA%\AnyConsole\cores.

Teclado
  Setas            navegar            Enter / Z   confirmar
  Esc / X          voltar             S           detalhes / editar
  Q / W            trocar de tela     F11         tela cheia
  No jogo, Esc (ou Select + Start no controle) abre o menu: salvar e
  carregar estado em 4 slots, trocar de core, reiniciar e sair.

Os jogos, os saves e as paletas ficam em %APPDATA%\AnyConsole.
O AnyConsole não vem com jogos, BIOS nem chaves: use os seus.

Cores incluídos
$coreList

Emuladores externos
  Wii U, PS3, PS4, PS Vita, Xbox e Xbox 360 rodam no emulador do próprio
  projeto, que não vem no pacote. Baixe do site oficial e ponha a pasta
  dele dentro de "emulators" (ou em %APPDATA%\AnyConsole\emulators):
    Cemu (Wii U)          Cemu.exe           .wua .wud .wux .rpx
    RPCS3 (PS3)           rpcs3.exe          EBOOT.BIN .self .iso
    shadPS4 (PS4)         shadPS4.exe        eboot.bin
    Vita3K (PS Vita)      Vita3K.exe         .vpk
    xemu (Xbox)           xemu.exe           .iso .xiso
    Xenia Canary (360)    xenia_canary.exe   .iso .xex .zar
  Firmware, BIOS e configuração ficam no próprio emulador. O AnyConsole
  abre o jogo nele em tela cheia e volta quando ele fecha.

Cada core é um programa à parte, com a licença do próprio projeto (a
maioria GPL). O código-fonte está no repositório de cada um, em
https://github.com/libretro e no site do emulador.
"@
Set-Content -Path (Join-Path $dist 'LEIAME.txt') -Value $readme -Encoding utf8
# Sem um arquivo, a pasta vazia não entra no zip.
Set-Content -Path (Join-Path $dist 'emulators\LEIAME.txt') -Encoding utf8 -Value 'Ponha aqui a pasta de cada emulador externo (Cemu, RPCS3, shadPS4, Vita3K, xemu, Xenia Canary). Veja o LEIAME.txt do AnyConsole.'

Write-Host "== pasta: $dist"
Write-Host "   cores: $($cores.Count)"

if (-not $NoZip) {
    $zip = Join-Path $distRoot 'AnyConsole-windows-x64.zip'
    if (Test-Path $zip) { Remove-Item -Force $zip }
    Compress-Archive -Path $dist -DestinationPath $zip
    $mb = [math]::Round((Get-Item $zip).Length / 1MB, 1)
    Write-Host "== zip: $zip ($mb MB)"
}
