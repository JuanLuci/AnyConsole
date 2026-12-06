# SPDX-License-Identifier: MIT
# Compila o core libretro do Dolphin pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/dolphin, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro. É um build grande: roda no CI
# do GitHub (.github/workflows/android.yml), não no PC.
#
#   pwsh -File cores/dolphin/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "ef51acdf9160f57da0222c2f9a705b685b5690a5",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
# NDK r29, como o buildbot: a libc++ do r28 recusa um unique_ptr de tipo
# incompleto em Source/Core/DiscIO/VolumeWad.cpp.

& (Join-Path $here "../source-core.ps1") -Name dolphin -Repo https://github.com/libretro/dolphin.git -Commit $Commit `
    -Module $here -Library libdolphin_libretro.so -Jobs $Jobs -Deps $Deps `
    -NdkVersion "29.0.14206865" `
    -Submodules -SkipSubmodules "Externals/Qt", "Externals/FFmpeg-bin" -CMakeArgs "-DLIBRETRO=ON", "-DENABLE_LTO=ON" -Target dolphin_libretro -Output dolphin_libretro_android.so

# Arquivos de dados do emulador (não são BIOS), do mesmo projeto, pra pasta
# de sistema: vão em assets/system e o adaptador copia no primeiro jogo.
& (Join-Path $here "../source-files.ps1") -Name dolphin -Repo https://github.com/libretro/dolphin.git `
    -Commit ef51acdf9160f57da0222c2f9a705b685b5690a5 -Strip "Data" `
    -Paths @("Data/Sys") `
    -Dest (Join-Path $here "src/main/assets/system/dolphin-emu")
