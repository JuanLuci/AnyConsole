# SPDX-License-Identifier: MIT
# Builds the PPSSPP libretro core for arm64-v8a from source
# (https://github.com/hrydgard/ppsspp, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot. It is a big build: it
# runs on GitHub CI (.github/workflows/android.yml), not on the PC.
#
#   pwsh -File cores/ppsspp/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "ad7d2994573f1778f20d14fb0f503e4a87c9015d",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name ppsspp -Repo https://github.com/hrydgard/ppsspp.git -Commit $Commit `
    -Module $here -Library libppsspp_libretro.so -Jobs $Jobs -Deps $Deps `
    -Submodules -CMakeArgs "-DLIBRETRO=ON" -Target ppsspp_libretro -Output ppsspp_libretro_android.so

# The emulator's data files (not BIOS), from the same project, for the system
# folder: they go into assets/system and the adapter copies them on the first game.
& (Join-Path $here "../source-files.ps1") -Name ppsspp -Repo https://github.com/hrydgard/ppsspp.git `
    -Commit ad7d2994573f1778f20d14fb0f503e4a87c9015d -Strip "assets" `
    -Paths @("assets/flash0", "assets/shaders", "assets/ppge_atlas.zim", "assets/ppge_atlas.meta", "assets/compat.ini", "assets/knownfuncs.ini", "assets/langregion.ini") `
    -Dest (Join-Path $here "src/main/assets/system/PPSSPP")
