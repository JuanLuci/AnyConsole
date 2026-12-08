# SPDX-License-Identifier: MIT
# Builds the Yaba Sanshiro 2 libretro core for arm64-v8a from source
# (https://github.com/libretro/yabause, branch yabasanshiro, commit pinned
# below) and copies it into the plugin's jniLibs. Same recipe as the libretro
# buildbot (ndk-build, ARM64 dynarec and GLES3). Runs on GitHub CI
# (.github/workflows/android.yml), not on the PC.
#
#   pwsh -File cores/yabasanshiro/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "10f50efbbfed745757ce20d34ced7c80f06c68dd",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name yabasanshiro -Repo https://github.com/libretro/yabause.git -Commit $Commit `
    -Module $here -Library libyabasanshiro_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir yabause/src/libretro/jni -Output yabause/src/libretro/libs/arm64-v8a/libretro.so
