# SPDX-License-Identifier: MIT
# Builds the NeoCD libretro core for arm64-v8a from source
# (https://github.com/libretro/neocd_libretro, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (ndk-build). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
#
#   pwsh -File cores/neocd/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "b1e04c738cb48a1dae0574b8877f6a116d270ca1",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name neocd -Repo https://github.com/libretro/neocd_libretro.git -Commit $Commit `
    -Module $here -Library libneocd_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
