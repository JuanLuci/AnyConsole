# SPDX-License-Identifier: MIT
# Builds the Beetle Cygne libretro core for arm64-v8a from source
# (https://github.com/libretro/beetle-wswan-libretro, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot (ndk-build). Runs on
# GitHub CI (.github/workflows/android.yml) or on the PC.
#
#   pwsh -File cores/wswan/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "4b01295838ea89e3f1355bbe4cb5cf98aa6108cd",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name wswan -Repo https://github.com/libretro/beetle-wswan-libretro.git -Commit $Commit `
    -Module $here -Library libmednafen_wswan_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
