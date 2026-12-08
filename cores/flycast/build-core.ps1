# SPDX-License-Identifier: MIT
# Builds the Flycast libretro core for arm64-v8a from source
# (https://github.com/flyinghead/flycast, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot. It is a big build: it
# runs on GitHub CI (.github/workflows/android.yml), not on the PC.
#
#   pwsh -File cores/flycast/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "9f4baa92a4fb9c9390e0e04f786a4a46284847aa",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name flycast -Repo https://github.com/flyinghead/flycast.git -Commit $Commit `
    -Module $here -Library libflycast_libretro.so -Jobs $Jobs -Deps $Deps `
    -Submodules -CMakeArgs "-DLIBRETRO=ON", "-DUSE_OPENMP=OFF", "-DANDROID_WEAK_API_DEFS=ON" -Target flycast_libretro -Output flycast_libretro.so
