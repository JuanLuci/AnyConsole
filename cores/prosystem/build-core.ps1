# SPDX-License-Identifier: MIT
# Builds the ProSystem libretro core for arm64-v8a from source
# (https://github.com/libretro/prosystem-libretro, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (ndk-build). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
#
#   pwsh -File cores/prosystem/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "8a88014287c7a01cd568067e5a557d0a2b2a051f",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name prosystem -Repo https://github.com/libretro/prosystem-libretro.git -Commit $Commit `
    -Module $here -Library libprosystem_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
