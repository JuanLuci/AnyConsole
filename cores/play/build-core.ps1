# SPDX-License-Identifier: MIT
# Builds the Play! libretro core for arm64-v8a from source
# (https://github.com/jpd002/Play-, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot. It is a big build: it
# runs on GitHub CI (.github/workflows/android.yml), not on the PC.
#
#   pwsh -File cores/play/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "1f27232772e484bfb79364b751b84f41f4c87481",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name play -Repo https://github.com/jpd002/Play-.git -Commit $Commit `
    -Module $here -Library libplay_libretro.so -Jobs $Jobs -Deps $Deps `
    -Submodules -CMakeArgs "-DBUILD_LIBRETRO_CORE=ON", "-DBUILD_PLAY=OFF", "-DENABLE_AMAZON_S3=off", "-DBUILD_TESTS=OFF" -Target play_libretro -Output Source/ui_libretro/play_libretro_android.so
