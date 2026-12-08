# SPDX-License-Identifier: MIT
# Builds the Vita3K libretro core (PS Vita) for arm64-v8a from source
# (https://github.com/WizzardSK/vita3k-libretro, branch libretro, commit pinned
# below) and copies it into the plugin's jniLibs. Follows the fork's own
# Android job (.github/workflows/libretro.yml): CMake's Android support with
# the NDK in ANDROID_NDK_HOME, the libraries from vcpkg.json (manifest mode,
# installed while CMake configures), -DBUILD_LIBRETRO=ON. The emulator's data
# files are built into the core, which unpacks them into system/vita3k.
# Linux only (CI).
#
#   pwsh -File cores/vita3k/build-core.ps1 -Jobs 4 -NdkVersion "29.0.14206865"
param(
    [string]$Commit = "4ff952424e3c905dcf8c161f211434d23cf61688",
    [int]$Jobs = 1,
    [string]$Deps = "",
    [string]$NdkVersion = "29.0.14206865",
    [string]$Ndk = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
. (Join-Path $here "../core-common.ps1")
if ($env:OS -eq "Windows_NT") { throw "the Vita3K Android build is Linux only (CI)" }
$Deps = Get-DepsDir $Deps
$Ndk = Find-Ndk -Version $NdkVersion -Ndk $Ndk
Install-Apt @("ninja-build")

$src = Get-Source -Name vita3k -Repo https://github.com/WizzardSK/vita3k-libretro.git -Commit $Commit -Deps $Deps
Use-Vcpkg -Deps $Deps -Name vita3k-arm64-android -Jobs ([Math]::Max(2, $Jobs)) | Out-Null
$env:ANDROID_NDK_HOME = $Ndk
$env:ANDROID_NDK_ROOT = $Ndk

$build = Join-Path $Deps "vita3k-build-arm64"
& cmake -S $src -B $build -G Ninja -DCMAKE_SYSTEM_NAME=Android -DANDROID_ABI=arm64-v8a `
    -DANDROID_PLATFORM=android-28 -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON `
    -DCMAKE_BUILD_TYPE=Release -DBUILD_LIBRETRO=ON
if ($LASTEXITCODE) { throw "cmake configure failed" }
& cmake --build $build --config Release --target vita3k_libretro -j $Jobs
if ($LASTEXITCODE) { throw "cmake build failed" }

$lib = Get-ChildItem -Recurse -File $build -Filter "vita3k_libretro.so" | Select-Object -First 1 -ExpandProperty FullName
Install-Core -Ndk $Ndk -Lib $lib -Module $here -Library libvita3k_libretro.so
