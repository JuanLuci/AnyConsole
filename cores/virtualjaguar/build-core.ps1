# SPDX-License-Identifier: MIT
# Builds the Virtual Jaguar libretro core for arm64-v8a from source
# (https://github.com/libretro/virtualjaguar-libretro, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (ndk-build). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
#
#   pwsh -File cores/virtualjaguar/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "941e0e3f3247544f1b769847f26e87fd86755d5b",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name virtualjaguar -Repo https://github.com/libretro/virtualjaguar-libretro.git -Commit $Commit `
    -Module $here -Library libvirtualjaguar_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
