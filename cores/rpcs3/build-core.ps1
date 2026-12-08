# SPDX-License-Identifier: MIT
# Builds the RPCS3 libretro core (PS3) for arm64-v8a from source
# (https://github.com/WizzardSK/rpcs3-libretro, branch libretro, commit pinned
# below) and copies it into the plugin's jniLibs. Follows the fork's Android
# job (.github/workflows/libretro.yml, marked experimental there): a static
# FFmpeg 7.1 cross-built with the NDK, then the core alone
# (-DBUILD_LIBRETRO_CORE_ONLY=ON) with LLVM built from its submodule for
# AArch64, the long part. NDK 30 on Ubuntu 24.04, as the fork's job: with NDK 29 the C++17
# checks of the Abseil that protobuf fetches fail and the configure stops.
# Linux only (CI).
#
#   pwsh -File cores/rpcs3/build-core.ps1 -Jobs 4 -NdkVersion "30.0.16248370"
param(
    [string]$Commit = "83d21847c63a14edabae0258ae0549b53be694a0",
    [int]$Jobs = 1,
    [string]$Deps = "",
    [string]$NdkVersion = "30.0.16248370",
    [string]$Ndk = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
. (Join-Path $here "../core-common.ps1")
if ($env:OS -eq "Windows_NT") { throw "the RPCS3 Android build is Linux only (CI)" }
$Deps = Get-DepsDir $Deps
$Ndk = Find-Ndk -Version $NdkVersion -Ndk $Ndk
Install-Apt @("ninja-build", "pkg-config", "nasm")

# The top-level submodules, without their own (as the fork's job does).
$src = Get-Source -Name rpcs3 -Repo https://github.com/WizzardSK/rpcs3-libretro.git -Commit $Commit -Deps $Deps -NoSubmodules
$paths = git -C $src config -f .gitmodules --get-regexp '\.path$' | ForEach-Object { ($_ -split ' ', 2)[1] }
git -C $src submodule update --init --depth 1 --jobs 8 -- @paths
if ($LASTEXITCODE) { git -C $src submodule update --init --jobs 8 -- @paths }
if ($LASTEXITCODE) { throw "submodules failed" }

# RPCS3 needs FFmpeg, and its prebuilt ones are desktop only.
$tc = Join-Path $Ndk "toolchains/llvm/prebuilt/linux-x86_64/bin"
$ffmpeg = Join-Path $Deps "rpcs3-ffmpeg-arm64"
if (-not (Test-Path (Join-Path $ffmpeg "lib/pkgconfig/libavcodec.pc"))) {
    $ffsrc = Join-Path $Deps "ffmpeg-7.1"
    if (-not (Test-Path (Join-Path $ffsrc "configure"))) {
        git clone --quiet --depth 1 -b release/7.1 https://github.com/FFmpeg/FFmpeg.git $ffsrc
        if ($LASTEXITCODE) { throw "clone of FFmpeg failed" }
    }
    Push-Location $ffsrc
    try {
        & ./configure "--prefix=$ffmpeg" --target-os=android --arch=aarch64 --enable-cross-compile `
            "--cc=$tc/aarch64-linux-android30-clang" "--cxx=$tc/aarch64-linux-android30-clang++" `
            "--ar=$tc/llvm-ar" "--ranlib=$tc/llvm-ranlib" "--nm=$tc/llvm-nm" "--strip=$tc/llvm-strip" `
            --enable-static --disable-shared --enable-pic `
            --disable-programs --disable-doc --disable-avdevice --disable-network
        if ($LASTEXITCODE) { throw "FFmpeg configure failed" }
        & make "-j$Jobs"
        if ($LASTEXITCODE) { throw "FFmpeg build failed" }
        & make install
        if ($LASTEXITCODE) { throw "FFmpeg install failed" }
    } finally { Pop-Location }
}

$env:PKG_CONFIG_LIBDIR = Join-Path $ffmpeg "lib/pkgconfig"
$build = Join-Path $Deps "rpcs3-build-arm64"
& cmake -S $src -B $build -G Ninja `
    "-DCMAKE_TOOLCHAIN_FILE=$Ndk/build/cmake/android.toolchain.cmake" `
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-30 -DANDROID_STL=c++_static -DCMAKE_BUILD_TYPE=Release `
    -DBUILD_LIBRETRO_CORE_ONLY=ON -DWITH_LLVM=ON -DBUILD_LLVM=ON -DUSE_NATIVE_INSTRUCTIONS=OFF `
    -DUSE_PRECOMPILED_HEADERS=OFF -DUSE_SDL=OFF -DUSE_DISCORD_RPC=OFF -DUSE_LTO=OFF `
    -DUSE_SYSTEM_CURL=OFF -DUSE_SYSTEM_OPENCV=OFF -DUSE_SYSTEM_SDL=OFF -DUSE_SYSTEM_ZLIB=OFF -DUSE_SYSTEM_OPENAL=OFF `
    -DUSE_SYSTEM_FFMPEG=ON "-DCMAKE_PREFIX_PATH=$ffmpeg" `
    -DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=BOTH -DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=BOTH
if ($LASTEXITCODE) {
    # The checks' own errors are only in the configure log: show the first ones.
    $cfg = Join-Path $build "CMakeFiles/CMakeConfigureLog.yaml"
    if (Test-Path $cfg) { Select-String -Path $cfg -Pattern 'error' -Context 3, 3 | Select-Object -First 6 | Out-Host }
    throw "cmake configure failed"
}
& cmake --build $build --target rpcs3_libretro -j $Jobs
if ($LASTEXITCODE) { throw "cmake build failed" }

$lib = Get-ChildItem -Recurse -File $build -Filter "rpcs3_libretro.so" | Select-Object -First 1 -ExpandProperty FullName
Install-Core -Ndk $Ndk -Lib $lib -Module $here -Library librpcs3_libretro.so
