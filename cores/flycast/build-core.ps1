# SPDX-License-Identifier: MIT
# Compila o core libretro do Flycast pra arm64-v8a a partir do código-fonte
# (https://github.com/flyinghead/flycast, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro. É um build grande: roda no CI
# do GitHub (.github/workflows/android.yml), não no PC.
#
#   pwsh -File cores/flycast/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "9f4baa92a4fb9c9390e0e04f786a4a46284847aa",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name flycast -Repo https://github.com/flyinghead/flycast.git -Commit $Commit `
    -Module $here -Library libflycast_libretro.so -Jobs $Jobs -Deps $Deps `
    -Submodules -CMakeArgs "-DLIBRETRO=ON", "-DUSE_OPENMP=OFF", "-DANDROID_WEAK_API_DEFS=ON" -Target flycast_libretro -Output flycast_libretro.so
