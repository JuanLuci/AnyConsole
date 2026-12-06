# SPDX-License-Identifier: MIT
# Pega o core libretro do Dolphin pra arm64-v8a (build do buildbot do
# libretro, conferido pelo SHA-256) e copia pro jniLibs do plugin.
# O build corresponde ao commit ef51acdf9160f57da0222c2f9a705b685b5690a5
# de https://github.com/libretro/dolphin (ver README).
#
#   powershell -ExecutionPolicy Bypass -File cores\dolphin\build-core.ps1
param([string]$Deps = "")
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "..\buildbot-core.ps1") -Core dolphin -Library libdolphin_libretro.so -Module $here -Deps $Deps `
    -Sha256 5ddca9c99610ac80ab16dca8f2e2276c4ec4d656d37fe90c7f18e0000a7f82cc

# Arquivos de dados do emulador (não são BIOS), do mesmo projeto, pra pasta
# de sistema: vão em assets/system e o adaptador copia no primeiro jogo.
& (Join-Path $here "..\source-files.ps1") -Name dolphin -Repo https://github.com/libretro/dolphin.git `
    -Commit ef51acdf9160f57da0222c2f9a705b685b5690a5 -Strip "Data" `
    -Paths @("Data/Sys") `
    -Dest (Join-Path $here "src\main\assets\system\dolphin-emu")
