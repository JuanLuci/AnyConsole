# SPDX-License-Identifier: MIT
# Builds the Beetle VB libretro core for arm64-v8a from source
# (https://github.com/libretro/beetle-vb-libretro, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (ndk-build). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
#
#   pwsh -File cores/vb/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "3d8052cfee21bf3987545edc684c37f150155d4f",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name vb -Repo https://github.com/libretro/beetle-vb-libretro.git -Commit $Commit `
    -Module $here -Library libmednafen_vb_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
