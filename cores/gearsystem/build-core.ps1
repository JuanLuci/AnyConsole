# SPDX-License-Identifier: MIT
# Builds the Gearsystem libretro core for arm64-v8a and copies it into the plugin's jniLibs.
#
# Requirements: git and the Android NDK (read from local.properties or -Ndk).
#
#   powershell -ExecutionPolicy Bypass -File cores\gearsystem\build-core.ps1
param(
    [string]$Commit = "7babc530c30b5bfd06f300a899e44074f8cadcbc",
    [string]$Deps = "",
    [string]$Ndk = "",
    [int]$Jobs = 2
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Resolve-Path (Join-Path $here "..\..")
if (-not $Deps) { $Deps = Join-Path $root "..\AnyConsole-deps" }

if (-not $Ndk) {
    $sdk = (Get-Content (Join-Path $root "local.properties") | Where-Object { $_ -match "^sdk.dir=" }) -replace "^sdk.dir=", "" -replace "\\:", ":" -replace "\\\\", "\"
    $Ndk = Join-Path $sdk "ndk\28.2.13676358"
}
$src = Join-Path $Deps "gearsystem"
$build = Join-Path $Deps "gearsystem-build-arm64"

if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone https://github.com/drhelius/Gearsystem.git $src
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }

# APP_SHORT_COMMANDS: the linker command line exceeds the cmd.exe limit.
& (Join-Path $Ndk "ndk-build.cmd") -C (Join-Path $src "platforms\libretro\jni") `
    "NDK_PROJECT_PATH=$src" "APP_BUILD_SCRIPT=$src\platforms\libretro\jni\Android.mk" "NDK_APPLICATION_MK=$src\platforms\libretro\jni\Application.mk" `
    APP_ABI=arm64-v8a APP_PLATFORM=android-29 APP_SHORT_COMMANDS=true `
    "NDK_OUT=$build\obj" "NDK_LIBS_OUT=$build\libs" "-j$Jobs"
if ($LASTEXITCODE) { throw "ndk-build falhou" }

$out = Join-Path $here "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
# Android only packages libs with the "lib" prefix.
$strip = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-unneeded -o (Join-Path $out "libgearsystem_libretro.so") (Join-Path $build "libs\arm64-v8a\libretro.so")
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libgearsystem_libretro.so") | Select-Object Name, Length
