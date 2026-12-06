# SPDX-License-Identifier: MIT
# Compila o core libretro do PPSSPP pra arm64-v8a a partir do código-fonte
# (https://github.com/hrydgard/ppsspp, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro. É um build grande: roda no CI
# do GitHub (.github/workflows/android.yml), não no PC.
#
#   pwsh -File cores/ppsspp/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "ad7d2994573f1778f20d14fb0f503e4a87c9015d",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name ppsspp -Repo https://github.com/hrydgard/ppsspp.git -Commit $Commit `
    -Module $here -Library libppsspp_libretro.so -Jobs $Jobs -Deps $Deps `
    -Submodules -CMakeArgs "-DLIBRETRO=ON" -Target ppsspp_libretro -Output ppsspp_libretro_android.so

# Arquivos de dados do emulador (não são BIOS), do mesmo projeto, pra pasta
# de sistema: vão em assets/system e o adaptador copia no primeiro jogo.
& (Join-Path $here "../source-files.ps1") -Name ppsspp -Repo https://github.com/hrydgard/ppsspp.git `
    -Commit ad7d2994573f1778f20d14fb0f503e4a87c9015d -Strip "assets" `
    -Paths @("assets/flash0", "assets/shaders", "assets/ppge_atlas.zim", "assets/ppge_atlas.meta", "assets/compat.ini", "assets/knownfuncs.ini", "assets/langregion.ini") `
    -Dest (Join-Path $here "src/main/assets/system/PPSSPP")
