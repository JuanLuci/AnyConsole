# SPDX-License-Identifier: MIT
# Builds the Cemu libretro core (Wii U) for arm64-v8a from source
# (https://github.com/WizzardSK/cemu-libretro, branch libretro, commit pinned
# below) and copies it into the plugin's jniLibs. Follows the fork's Android
# jobs (.github/workflows/libretro.yml and .gitlab-ci.yml, the libretro
# buildbot's): its own vcpkg (dependencies/vcpkg), chainloaded onto the NDK
# toolchain by the top-level CMakeLists, triplet arm64-android, API 28.
# Linux only (CI).
#
#   pwsh -File cores/cemu/build-core.ps1 -Jobs 4 -NdkVersion "29.0.14206865"
param(
    [string]$Commit = "290dd22993e5c0fac82346c05b8a8392aacac960",
    [int]$Jobs = 1,
    [string]$Deps = "",
    [string]$NdkVersion = "29.0.14206865",
    [string]$Ndk = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
. (Join-Path $here "../core-common.ps1")
if ($env:OS -eq "Windows_NT") { throw "the Cemu Android build is Linux only (CI)" }
$Deps = Get-DepsDir $Deps
$Ndk = Find-Ndk -Version $NdkVersion -Ndk $Ndk
Install-Apt @("nasm", "autoconf", "automake", "libtool", "pkg-config", "python3", "ninja-build")

$src = Get-Source -Name cemu -Repo https://github.com/WizzardSK/cemu-libretro.git -Commit $Commit -Deps $Deps
& bash (Join-Path $src "dependencies/vcpkg/bootstrap-vcpkg.sh") -disableMetrics
if ($LASTEXITCODE) { throw "vcpkg bootstrap failed" }
# The binary cache only; vcpkg itself is the submodule.
Use-Vcpkg -Deps $Deps -Name cemu-arm64-android -Jobs ([Math]::Max(2, $Jobs)) | Out-Null
Remove-Item env:VCPKG_ROOT -ErrorAction SilentlyContinue
# vcpkg's own android.cmake looks the NDK up here; openssl's makefile would
# take a host CC for the NDK's clang flags.
$env:ANDROID_NDK_HOME = $Ndk
$env:ANDROID_NDK_ROOT = $Ndk
Remove-Item env:CC, env:CXX -ErrorAction SilentlyContinue

$build = Join-Path $src "build/android-arm64-v8a"
& cmake -S $src -B $build -G Ninja -DCMAKE_BUILD_TYPE=Release `
    -DENABLE_LIBRETRO=ON -DENABLE_BLUEZ=OFF -DENABLE_FERAL_GAMEMODE=OFF -DENABLE_WAYLAND=OFF -DENABLE_DISCORD_RPC=OFF `
    -DVCPKG_TARGET_TRIPLET=arm64-android -DVCPKG_HOST_TRIPLET=x64-linux `
    -DANDROID_PLATFORM=android-28 "-DCMAKE_TOOLCHAIN_FILE=$Ndk/build/cmake/android.toolchain.cmake" `
    -DANDROID_STL=c++_static -DANDROID_ABI=arm64-v8a
if ($LASTEXITCODE) { throw "cmake configure failed" }
& cmake --build $build --target cemu_libretro --config Release -j $Jobs
if ($LASTEXITCODE) { throw "cmake build failed" }

# CMake writes it to <source>/bin (src/CMakeLists.txt).
Install-Core -Ndk $Ndk -Lib (Join-Path $src "bin/cemu_libretro.so") -Module $here -Library libcemu_libretro.so
