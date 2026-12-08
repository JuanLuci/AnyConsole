# SPDX-License-Identifier: MIT
# Builds the SwanStation libretro core for arm64-v8a and copies it into the plugin's jniLibs.
#
# Requirements: git, Android NDK (read from local.properties or -Ndk), CMake and
# Ninja. Without -CMake/-Ninja, uses the CMake from AnyConsole-deps\downloads\cmake
# and the Ninja from Visual Studio Build Tools, if they're not on the PATH.
#
#   powershell -ExecutionPolicy Bypass -File cores\swanstation\build-core.ps1
param(
    [string]$Commit = "631f0fb31b809e0f889d7c551fe695788e39c1d3",
    [string]$Deps = "",
    [string]$Ndk = "",
    [string]$CMake = "",
    [string]$Ninja = "",
    [int]$Jobs = 1
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Resolve-Path (Join-Path $here "..\..")
if (-not $Deps) { $Deps = Join-Path $root "..\AnyConsole-deps" }

if (-not $Ndk) {
    $sdk = (Get-Content (Join-Path $root "local.properties") | Where-Object { $_ -match "^sdk.dir=" }) -replace "^sdk.dir=", "" -replace "\\:", ":" -replace "\\\\", "\"
    $Ndk = Join-Path $sdk "ndk\28.2.13676358"
}
if (-not $CMake) {
    $CMake = (Get-Command cmake -ErrorAction SilentlyContinue).Source
    if (-not $CMake) { $CMake = Join-Path $Deps "downloads\cmake\cmake-3.31.10-windows-x86_64\bin\cmake.exe" }
}
if (-not $Ninja) {
    $Ninja = (Get-Command ninja -ErrorAction SilentlyContinue).Source
    if (-not $Ninja) {
        $Ninja = Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft Visual Studio", "$env:ProgramFiles\Microsoft Visual Studio" -Recurse -Filter ninja.exe -ErrorAction SilentlyContinue |
            Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $Ninja) { throw "Ninja não encontrado: passe -Ninja" }
}
$src = Join-Path $Deps "swanstation"
$build = Join-Path $Deps "swanstation-build-arm64"

if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none https://github.com/libretro/swanstation.git $src
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }

# RelWithDebInfo without -g: the CMakeLists turns on LTO in "Release", and the
# LTO link doesn't fit in this machine's memory.
& $CMake -S $src -B $build -G Ninja `
    "-DCMAKE_MAKE_PROGRAM=$Ninja" `
    "-DCMAKE_TOOLCHAIN_FILE=$Ndk/build/cmake/android.toolchain.cmake" `
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-29 `
    -DCMAKE_BUILD_TYPE=RelWithDebInfo `
    "-DCMAKE_C_FLAGS_RELWITHDEBINFO=-O2 -DNDEBUG" "-DCMAKE_CXX_FLAGS_RELWITHDEBINFO=-O2 -DNDEBUG"
if ($LASTEXITCODE) { throw "cmake configure falhou" }
& $CMake --build $build --target swanstation_libretro -j $Jobs
if ($LASTEXITCODE) { throw "cmake build falhou" }

$lib = Get-ChildItem $build -Recurse -Filter "swanstation_libretro*.so" | Select-Object -First 1
if (-not $lib) { throw "não achei o swanstation_libretro.so em $build" }
$out = Join-Path $here "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
# Android only packages libs with the "lib" prefix.
$strip = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-unneeded -o (Join-Path $out "libswanstation_libretro.so") $lib.FullName
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libswanstation_libretro.so") | Select-Object Name, Length
