# SPDX-License-Identifier: MIT
# Compila o core libretro do ProSystem pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/prosystem-libretro, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro (ndk-build). Roda no CI do
# GitHub (.github/workflows/android.yml) ou no PC.
#
#   pwsh -File cores/prosystem/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "8a88014287c7a01cd568067e5a557d0a2b2a051f",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name prosystem -Repo https://github.com/libretro/prosystem-libretro.git -Commit $Commit `
    -Module $here -Library libprosystem_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
