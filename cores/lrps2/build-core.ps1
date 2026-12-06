# SPDX-License-Identifier: MIT
# Pega o core libretro do LRPS2 pra arm64-v8a (build do buildbot do
# libretro, conferido pelo SHA-256) e copia pro jniLibs do plugin.
# O build corresponde ao commit 528014fc3fc4e462856777ba9ea2aa033cf82abc
# de https://github.com/libretro/ps2 (ver README).
#
#   powershell -ExecutionPolicy Bypass -File cores\lrps2\build-core.ps1
param([string]$Deps = "")
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "..\buildbot-core.ps1") -Core pcsx2 -Library libpcsx2_libretro.so -Module $here -Deps $Deps `
    -Sha256 fe3e0a19893932b39a3ba9d255acab251e72933700da505645bde2ac8fd5be28
