# SPDX-License-Identifier: MIT
# Compila o core libretro do ClownMDEmu pra arm64-v8a a partir do código-fonte
# (https://github.com/Clownacy/clownmdemu-libretro, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro (CMake). Roda no CI do
# GitHub (.github/workflows/android.yml) ou no PC.
#
#   pwsh -File cores/clownmdemu/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "a4e557c73258e890fd94542d88c6249d8d98ed75",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name clownmdemu -Repo https://github.com/Clownacy/clownmdemu-libretro.git -Commit $Commit `
    -Module $here -Library libclownmdemu_libretro.so -Jobs $Jobs -Deps $Deps `
    -Submodules -Target clownmdemu_libretro -Output clownmdemu_libretro.so
