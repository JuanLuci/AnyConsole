# SPDX-License-Identifier: MIT
# Compila o core libretro do Gearcoleco pra arm64-v8a a partir do código-fonte
# (https://github.com/drhelius/Gearcoleco, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro (ndk-build). Roda no CI do
# GitHub (.github/workflows/android.yml) ou no PC.
#
#   pwsh -File cores/gearcoleco/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "bfe7d3109ca23b0f677362d45331985a67f5cad5",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name gearcoleco -Repo https://github.com/drhelius/Gearcoleco.git -Commit $Commit `
    -Module $here -Library libgearcoleco_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir platforms/libretro/jni -Output platforms/libretro/libs/arm64-v8a/libretro.so
