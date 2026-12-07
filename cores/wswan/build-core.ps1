# SPDX-License-Identifier: MIT
# Compila o core libretro do Beetle Cygne pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/beetle-wswan-libretro, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro (ndk-build). Roda no CI do
# GitHub (.github/workflows/android.yml) ou no PC.
#
#   pwsh -File cores/wswan/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "4b01295838ea89e3f1355bbe4cb5cf98aa6108cd",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name wswan -Repo https://github.com/libretro/beetle-wswan-libretro.git -Commit $Commit `
    -Module $here -Library libmednafen_wswan_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
