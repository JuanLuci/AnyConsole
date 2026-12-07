# SPDX-License-Identifier: MIT
# Compila o core libretro do Handy pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/libretro-handy, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro (ndk-build). Roda no CI do
# GitHub (.github/workflows/android.yml) ou no PC.
#
#   pwsh -File cores/handy/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "bc55d462f0b2d6b073ea93dc552ebd73cec60fd1",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name handy -Repo https://github.com/libretro/libretro-handy.git -Commit $Commit `
    -Module $here -Library libhandy_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
