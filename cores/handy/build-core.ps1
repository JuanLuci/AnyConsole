# SPDX-License-Identifier: MIT
# Builds the Handy libretro core for arm64-v8a from source
# (https://github.com/libretro/libretro-handy, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (ndk-build). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
#
#   pwsh -File cores/handy/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "bc55d462f0b2d6b073ea93dc552ebd73cec60fd1",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name handy -Repo https://github.com/libretro/libretro-handy.git -Commit $Commit `
    -Module $here -Library libhandy_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
