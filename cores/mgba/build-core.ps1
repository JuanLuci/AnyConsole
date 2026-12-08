# SPDX-License-Identifier: MIT
# Builds the mGBA libretro core for arm64-v8a and copies it into the plugin's jniLibs.
#
# Requirements: git, CMake 3.20+ and Ninja on the PATH (or pass -CMake/-Ninja),
# Android NDK (read from local.properties or -Ndk).
#
#   pwsh cores/mgba/build-core.ps1
param(
    [string]$Commit = "1cf9aba08f86ce07e855cb255bfc254c56e24cd8",
    [string]$Deps = (Join-Path $PSScriptRoot "..\..\..\AnyConsole-deps"),
    [string]$Ndk,
    [string]$CMake = "cmake",
    [string]$Ninja = "ninja"
)
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")

if (-not $Ndk) {
    $sdk = (Get-Content (Join-Path $root "local.properties") | Where-Object { $_ -match "^sdk.dir=" }) -replace "^sdk.dir=", "" -replace "\\:", ":" -replace "\\\\", "\"
    $Ndk = Join-Path $sdk "ndk\28.2.13676358"
}
$src = Join-Path $Deps "mgba"
$build = Join-Path $Deps "mgba-build-arm64"

if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone https://github.com/libretro/mgba.git $src
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit

& $CMake -S $src -B $build -G Ninja `
    "-DCMAKE_MAKE_PROGRAM=$((Get-Command $Ninja).Source)" `
    "-DCMAKE_TOOLCHAIN_FILE=$Ndk/build/cmake/android.toolchain.cmake" `
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-29 `
    -DCMAKE_BUILD_TYPE=Release -DBUILD_LTO=ON `
    -DBUILD_LIBRETRO=ON -DSKIP_LIBRARY=ON -DBUILD_SHARED=ON -DBUILD_STATIC=OFF `
    -DBUILD_QT=OFF -DBUILD_SDL=OFF -DBUILD_GL=OFF -DBUILD_GLES2=OFF -DBUILD_GLES3=OFF `
    -DBUILD_HEADLESS=OFF -DBUILD_TEST=OFF -DBUILD_SUITE=OFF -DBUILD_CINEMA=OFF -DBUILD_EXAMPLE=OFF `
    -DBUILD_PERF=OFF -DBUILD_PYTHON=OFF -DBUILD_DOCGEN=OFF -DBUILD_MAINTAINER_TOOLS=OFF `
    -DENABLE_DEBUGGERS=OFF -DENABLE_GDB_STUB=OFF -DENABLE_SCRIPTING=OFF `
    -DUSE_FFMPEG=OFF -DUSE_ZLIB=OFF -DUSE_PNG=OFF -DUSE_LIBZIP=OFF -DUSE_MINIZIP=OFF `
    -DUSE_SQLITE3=OFF -DUSE_ELF=OFF -DUSE_LZMA=OFF -DUSE_EDITLINE=OFF -DUSE_EPOXY=OFF `
    -DUSE_LUA=OFF -DUSE_JSON_C=OFF -DUSE_DISCORD_RPC=OFF -DUSE_FREETYPE=OFF
if ($LASTEXITCODE) { throw "cmake configure falhou" }
& $CMake --build $build --target mgba_libretro
if ($LASTEXITCODE) { throw "cmake build falhou" }

$out = Join-Path $PSScriptRoot "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
# Android only packages libs with the "lib" prefix.
$strip = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-unneeded -o (Join-Path $out "libmgba_libretro.so") (Join-Path $build "mgba_libretro.so")
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libmgba_libretro.so") | Select-Object Name, Length
