# SPDX-License-Identifier: MIT
# Builds the PokeMini libretro core for arm64-v8a from source
# (https://github.com/libretro/PokeMini, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (ndk-build). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
#
#   pwsh -File cores/pokemini/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "132111b76343559860532a1ccc094f93f1ed5650",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name pokemini -Repo https://github.com/libretro/PokeMini.git -Commit $Commit `
    -Module $here -Library libpokemini_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
