# SPDX-License-Identifier: MIT
# Builds the Nestopia libretro core for arm64-v8a and copies it into the plugin's jniLibs.
#
# Requirements: git and the Android NDK (read from local.properties or -Ndk).
#
#   powershell -ExecutionPolicy Bypass -File cores\nestopia\build-core.ps1
param(
    [string]$Commit = "d613c2c38f6d30aea69394f62d26a45a8a0932dc",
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
$src = Join-Path $Deps "nestopia"
$build = Join-Path $Deps "nestopia-build-arm64"

if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none https://github.com/libretro/nestopia.git $src
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }

# APP_SHORT_COMMANDS: the linker command line exceeds the cmd.exe limit.
& (Join-Path $Ndk "ndk-build.cmd") -C (Join-Path $src "libretro\jni") `
    "NDK_PROJECT_PATH=$src\libretro" "APP_BUILD_SCRIPT=$src\libretro\jni\Android.mk" "NDK_APPLICATION_MK=$src\libretro\jni\Application.mk" `
    APP_ABI=arm64-v8a APP_PLATFORM=android-29 APP_SHORT_COMMANDS=true `
    "NDK_OUT=$build\obj" "NDK_LIBS_OUT=$build\libs" "-j$Jobs"
if ($LASTEXITCODE) { throw "ndk-build falhou" }

$out = Join-Path $here "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
# Android only packages libs with the "lib" prefix.
$strip = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-unneeded -o (Join-Path $out "libnestopia_libretro.so") (Join-Path $build "libs\arm64-v8a\libretro.so")
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libnestopia_libretro.so") | Select-Object Name, Length
