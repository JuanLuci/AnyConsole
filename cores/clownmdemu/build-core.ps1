# SPDX-License-Identifier: MIT
# Builds the ClownMDEmu libretro core for arm64-v8a from source
# (https://github.com/Clownacy/clownmdemu-libretro, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (CMake). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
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
