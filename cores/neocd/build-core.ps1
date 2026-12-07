# SPDX-License-Identifier: MIT
# Compila o core libretro do NeoCD pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/neocd_libretro, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro (ndk-build). Roda no CI do
# GitHub (.github/workflows/android.yml) ou no PC.
#
#   pwsh -File cores/neocd/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "b1e04c738cb48a1dae0574b8877f6a116d270ca1",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name neocd -Repo https://github.com/libretro/neocd_libretro.git -Commit $Commit `
    -Module $here -Library libneocd_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
