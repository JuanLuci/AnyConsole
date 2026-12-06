# SPDX-License-Identifier: MIT
# Pega o core libretro do Flycast pra arm64-v8a (build do buildbot do
# libretro, conferido pelo SHA-256) e copia pro jniLibs do plugin.
# O build corresponde ao commit 9f4baa92a4fb9c9390e0e04f786a4a46284847aa
# de https://github.com/flyinghead/flycast (ver README).
#
#   powershell -ExecutionPolicy Bypass -File cores\flycast\build-core.ps1
param([string]$Deps = "")
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "..\buildbot-core.ps1") -Core flycast -Library libflycast_libretro.so -Module $here -Deps $Deps `
    -Sha256 84cd78a52213a5ed66df513687c44cdda7809b02e0f50e5cd466e9fbbedb8fdc
