# SPDX-License-Identifier: MIT
# Pega o core libretro do Play! pra arm64-v8a (build do buildbot do
# libretro, conferido pelo SHA-256) e copia pro jniLibs do plugin.
# O build corresponde ao commit 1f27232772e484bfb79364b751b84f41f4c87481
# de https://github.com/jpd002/Play- (ver README).
#
#   powershell -ExecutionPolicy Bypass -File cores\play\build-core.ps1
param([string]$Deps = "")
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "..\buildbot-core.ps1") -Core play -Library libplay_libretro.so -Module $here -Deps $Deps `
    -Sha256 821b76232a7773adf6cefad6844a02d1750da485ed7d35f0d367ec933563b714
