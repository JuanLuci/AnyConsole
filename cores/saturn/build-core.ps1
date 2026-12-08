# SPDX-License-Identifier: MIT
# Builds the Beetle Saturn libretro core for arm64-v8a from source
# (https://github.com/libretro/beetle-saturn-libretro, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot. It is a big build: it
# runs on GitHub CI (.github/workflows/android.yml), not on the PC.
#
#   pwsh -File cores/saturn/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "7126d65b83b65b4316736434ecca2f5ff4f1a3dd",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name beetle-saturn -Repo https://github.com/libretro/beetle-saturn-libretro.git -Commit $Commit `
    -Module $here -Library libmednafen_saturn_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
