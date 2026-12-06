# SPDX-License-Identifier: MIT
# Pega o core libretro do Beetle Saturn pra arm64-v8a (build do buildbot do
# libretro, conferido pelo SHA-256) e copia pro jniLibs do plugin.
# O build corresponde ao commit 7126d65b83b65b4316736434ecca2f5ff4f1a3dd
# de https://github.com/libretro/beetle-saturn-libretro (ver README).
#
#   powershell -ExecutionPolicy Bypass -File cores\saturn\build-core.ps1
param([string]$Deps = "")
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "..\buildbot-core.ps1") -Core mednafen_saturn -Library libmednafen_saturn_libretro.so -Module $here -Deps $Deps `
    -Sha256 14fb98746d5a3795b0a4ec26410f80d3c21e90680d09b090a00e9b73f9350bb3
