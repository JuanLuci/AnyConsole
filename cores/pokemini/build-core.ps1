# SPDX-License-Identifier: MIT
# Compila o core libretro do PokeMini pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/PokeMini, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro (ndk-build). Roda no CI do
# GitHub (.github/workflows/android.yml) ou no PC.
#
#   pwsh -File cores/pokemini/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "132111b76343559860532a1ccc094f93f1ed5650",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name pokemini -Repo https://github.com/libretro/PokeMini.git -Commit $Commit `
    -Module $here -Library libpokemini_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
