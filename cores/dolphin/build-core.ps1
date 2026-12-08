# SPDX-License-Identifier: MIT
# Builds the Dolphin libretro core for arm64-v8a from source
# (https://github.com/libretro/dolphin, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot. It is a big build: it
# runs on GitHub CI (.github/workflows/android.yml), not on the PC.
#
#   pwsh -File cores/dolphin/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "ef51acdf9160f57da0222c2f9a705b685b5690a5",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
# NDK r29, like the buildbot: r28's libc++ rejects a unique_ptr to an
# incomplete type in Source/Core/DiscIO/VolumeWad.cpp.

& (Join-Path $here "../source-core.ps1") -Name dolphin -Repo https://github.com/libretro/dolphin.git -Commit $Commit `
    -Module $here -Library libdolphin_libretro.so -Jobs $Jobs -Deps $Deps `
    -NdkVersion "29.0.14206865" `
    -Submodules -SkipSubmodules "Externals/Qt", "Externals/FFmpeg-bin" -CMakeArgs "-DLIBRETRO=ON", "-DENABLE_LTO=ON" -Target dolphin_libretro -Output dolphin_libretro_android.so

# The emulator's data files (not BIOS), from the same project, for the system
# folder: they go into assets/system and the adapter copies them on the first game.
& (Join-Path $here "../source-files.ps1") -Name dolphin -Repo https://github.com/libretro/dolphin.git `
    -Commit ef51acdf9160f57da0222c2f9a705b685b5690a5 -Strip "Data" `
    -Paths @("Data/Sys") `
    -Dest (Join-Path $here "src/main/assets/system/dolphin-emu")
