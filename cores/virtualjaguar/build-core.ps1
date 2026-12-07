# SPDX-License-Identifier: MIT
# Compila o core libretro do Virtual Jaguar pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/virtualjaguar-libretro, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro (ndk-build). Roda no CI do
# GitHub (.github/workflows/android.yml) ou no PC.
#
#   pwsh -File cores/virtualjaguar/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "941e0e3f3247544f1b769847f26e87fd86755d5b",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name virtualjaguar -Repo https://github.com/libretro/virtualjaguar-libretro.git -Commit $Commit `
    -Module $here -Library libvirtualjaguar_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
