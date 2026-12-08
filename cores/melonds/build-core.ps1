# SPDX-License-Identifier: MIT
# Builds the melonDS libretro core for arm64-v8a and copies it into the plugin's jniLibs.
#
# Requirements: git and the Android NDK (read from local.properties or -Ndk).
#
#   powershell -ExecutionPolicy Bypass -File cores\melonds\build-core.ps1
param(
    [string]$Commit = "4081e8358e66f1ea11879560be6b813dfeaab75a",
    [string]$Deps = "",
    [string]$Ndk = "",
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
$src = Join-Path $Deps "melonds"
$build = Join-Path $Deps "melonds-build-arm64"

if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none https://github.com/libretro/melonDS.git $src
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }

# APP_SHORT_COMMANDS: the linker command line exceeds the cmd.exe limit.
# APP_PLATFORM=android-21, like the buildbot: from API 23 on, with
# _GNU_SOURCE, bionic swaps strerror_r for the GNU version (returns char*) and
# src/dolphin/CommonFuncs.cpp, which only recognizes the glibc one, doesn't
# compile. The .so runs just the same on the plugin's minSdk 29.
& (Join-Path $Ndk "ndk-build.cmd") -C (Join-Path $src "jni") `
    "NDK_PROJECT_PATH=$src" "APP_BUILD_SCRIPT=$src\jni\Android.mk" "NDK_APPLICATION_MK=$src\jni\Application.mk" `
    APP_ABI=arm64-v8a APP_PLATFORM=android-21 APP_SHORT_COMMANDS=true `
    "NDK_OUT=$build\obj" "NDK_LIBS_OUT=$build\libs" "-j$Jobs"
if ($LASTEXITCODE) { throw "ndk-build falhou" }

$out = Join-Path $here "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
# Android only packages libs with the "lib" prefix.
$strip = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-unneeded -o (Join-Path $out "libmelonds_libretro.so") (Join-Path $build "libs\arm64-v8a\libretro.so")
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libmelonds_libretro.so") | Select-Object Name, Length
