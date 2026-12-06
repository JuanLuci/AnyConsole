# SPDX-License-Identifier: MIT
# Compila o core libretro do Play! pra arm64-v8a a partir do código-fonte
# (https://github.com/jpd002/Play-, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro. É um build grande: roda no CI
# do GitHub (.github/workflows/android.yml), não no PC.
#
#   pwsh -File cores/play/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "1f27232772e484bfb79364b751b84f41f4c87481",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name play -Repo https://github.com/jpd002/Play-.git -Commit $Commit `
    -Module $here -Library libplay_libretro.so -Jobs $Jobs -Deps $Deps `
    -Submodules -CMakeArgs "-DBUILD_LIBRETRO_CORE=ON", "-DBUILD_PLAY=OFF", "-DENABLE_AMAZON_S3=off", "-DBUILD_TESTS=OFF" -Target play_libretro -Output Source/ui_libretro/play_libretro_android.so
