# SPDX-License-Identifier: MIT
# Builds the Gearcoleco libretro core for arm64-v8a from source
# (https://github.com/drhelius/Gearcoleco, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (ndk-build). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
#
#   pwsh -File cores/gearcoleco/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "bfe7d3109ca23b0f677362d45331985a67f5cad5",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name gearcoleco -Repo https://github.com/drhelius/Gearcoleco.git -Commit $Commit `
    -Module $here -Library libgearcoleco_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir platforms/libretro/jni -Output platforms/libretro/libs/arm64-v8a/libretro.so
