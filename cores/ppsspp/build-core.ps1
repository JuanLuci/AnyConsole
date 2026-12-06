# SPDX-License-Identifier: MIT
# Pega o core libretro do PPSSPP pra arm64-v8a (build do buildbot do
# libretro, conferido pelo SHA-256) e copia pro jniLibs do plugin.
# O build corresponde ao commit ad7d2994573f1778f20d14fb0f503e4a87c9015d
# de https://github.com/hrydgard/ppsspp (ver README).
#
#   powershell -ExecutionPolicy Bypass -File cores\ppsspp\build-core.ps1
param([string]$Deps = "")
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "..\buildbot-core.ps1") -Core ppsspp -Library libppsspp_libretro.so -Module $here -Deps $Deps `
    -Sha256 87cbc551e516c3dae6aca4fc158fe76760f19bc1a3ca03dec1e667bfdf732f7e

# Arquivos de dados do emulador (não são BIOS), do mesmo projeto, pra pasta
# de sistema: vão em assets/system e o adaptador copia no primeiro jogo.
& (Join-Path $here "..\source-files.ps1") -Name ppsspp -Repo https://github.com/hrydgard/ppsspp.git `
    -Commit ad7d2994573f1778f20d14fb0f503e4a87c9015d -Strip "assets" `
    -Paths @("assets/flash0", "assets/shaders", "assets/ppge_atlas.zim", "assets/ppge_atlas.meta", "assets/compat.ini", "assets/knownfuncs.ini", "assets/langregion.ini") `
    -Dest (Join-Path $here "src\main\assets\system\PPSSPP")
