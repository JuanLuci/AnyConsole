# SPDX-License-Identifier: MIT
# Pega o core libretro do Mupen64Plus-Next pra arm64-v8a (build do buildbot do
# libretro, conferido pelo SHA-256) e copia pro jniLibs do plugin.
# O build corresponde ao commit 8623e490a8773fcb6c10f424cebbdb0ac44e88ea
# de https://github.com/libretro/mupen64plus-libretro-nx (ver README).
#
#   powershell -ExecutionPolicy Bypass -File cores\mupen64plus\build-core.ps1
param([string]$Deps = "")
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "..\buildbot-core.ps1") -Core mupen64plus_next_gles3 -Library libmupen64plus_next_gles3_libretro.so -Module $here -Deps $Deps `
    -Sha256 9ea1a1fcb11b18342c150e28a558c4b61d9eeae7b903f2a2cd3ef20c163d0dfe
