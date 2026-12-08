# SPDX-License-Identifier: MIT
# Builds a libretro core for arm64-v8a from source, at a pinned commit, the
# way the libretro buildbot does it (CMake or ndk-build), and copies the
# .so into the plugin's jniLibs. Runs on Windows and Linux (PowerShell 7); the
# big cores (PPSSPP, Dolphin...) build on GitHub CI
# (.github/workflows/android.yml), not on the PC.
#
# Called by each plugin's build-core.ps1, e.g.:
#   & (Join-Path $here "..\source-core.ps1") -Name ppsspp -Repo https://github.com/hrydgard/ppsspp.git `
#       -Commit ... -Module $here -Library libppsspp_libretro.so -Submodules `
#       -CMakeArgs "-DLIBRETRO=ON" -Target ppsspp_libretro -Output ppsspp_libretro_android.so
param(
    # Checkout folder in AnyConsole-deps.
    [Parameter(Mandatory)][string]$Name,
    [Parameter(Mandatory)][string]$Repo,
    [Parameter(Mandatory)][string]$Commit,
    [Parameter(Mandatory)][string]$Module,
    # Name in the APK (Android only packages libs with the "lib" prefix).
    [Parameter(Mandatory)][string]$Library,
    # The .so the build produces: relative to the build folder (CMake) or the checkout (ndk-build).
    [Parameter(Mandatory)][string]$Output,
    # CMake: extra arguments and the target.
    [string[]]$CMakeArgs = @(),
    [string]$Target = "",
    # ndk-build: the jni folder (relative to the checkout), arguments and environment variables.
    [string]$JniDir = "",
    [string[]]$NdkBuildArgs = @(),
    [hashtable]$BuildEnv = @{},
    [switch]$Submodules,
    # Submodules Android doesn't need (e.g. Dolphin's Qt).
    [string[]]$SkipSubmodules = @(),
    [string]$Platform = "android-21",
    # NDK version (the project's, unless the core only builds with another one).
    [string]$NdkVersion = "28.2.13676358",
    [int]$Jobs = 1,
    [string]$Deps = "",
    [string]$Ndk = ""
)
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
if (-not $Deps) { $Deps = Join-Path $root "..\AnyConsole-deps" }
$onWindows = $env:OS -eq "Windows_NT"
$hostTag = if ($onWindows) { "windows-x86_64" } else { "linux-x86_64" }
$exe = if ($onWindows) { ".exe" } else { "" }

if (-not $Ndk) {
    $sdk = $null
    $props = Join-Path $root "local.properties"
    if (Test-Path $props) {
        $sdk = (Get-Content $props | Where-Object { $_ -match "^sdk.dir=" }) -replace "^sdk.dir=", "" -replace "\\:", ":" -replace "\\\\", "\"
    }
    if (-not $sdk) { $sdk = $env:ANDROID_HOME }
    $Ndk = Join-Path $sdk "ndk/$NdkVersion"
}
if (-not (Test-Path $Ndk)) { throw "NDK não encontrado em $Ndk" }

$src = Join-Path $Deps $Name
$build = Join-Path $Deps "$Name-build-arm64"
if (-not (Test-Path (Join-Path $src ".git"))) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none $Repo $src
    if ($LASTEXITCODE) { throw "clone de $Repo falhou" }
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }
if ($Submodules) {
    $skip = @($SkipSubmodules | ForEach-Object { "-c"; "submodule.$_.update=none" })
    git -C $src @skip submodule update --init --recursive --depth 1
    if ($LASTEXITCODE) {
        # Not every server serves a commit that isn't at the tip with --depth.
        git -C $src @skip submodule update --init --recursive
        if ($LASTEXITCODE) { throw "submódulos falharam" }
    }
}

if ($JniDir) {
    $env:NDK_ROOT = $Ndk
    foreach ($k in $BuildEnv.Keys) { Set-Item "env:$k" $BuildEnv[$k] }
    $ndkBuild = Join-Path $Ndk $(if ($onWindows) { "ndk-build.cmd" } else { "ndk-build" })
    & $ndkBuild --no-print-directory "-j$Jobs" -C (Join-Path $src $JniDir) APP_ABI=arm64-v8a "APP_PLATFORM=$Platform" @NdkBuildArgs
    if ($LASTEXITCODE) { throw "ndk-build falhou" }
    $lib = Join-Path $src $Output
} else {
    $cmake = (Get-Command cmake -ErrorAction SilentlyContinue).Source
    if (-not $cmake) { $cmake = Join-Path $Deps "downloads/cmake/cmake-3.31.10-windows-x86_64/bin/cmake.exe" }
    $ninja = (Get-Command ninja -ErrorAction SilentlyContinue).Source
    if (-not $ninja -and $onWindows) {
        $ninja = Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft Visual Studio", "$env:ProgramFiles\Microsoft Visual Studio" -Recurse -Filter ninja.exe -ErrorAction SilentlyContinue |
            Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $ninja) { throw "Ninja não encontrado" }
    & $cmake -S $src -B $build -G Ninja "-DCMAKE_MAKE_PROGRAM=$ninja" `
        "-DCMAKE_TOOLCHAIN_FILE=$Ndk/build/cmake/android.toolchain.cmake" `
        -DANDROID_ABI=arm64-v8a "-DANDROID_PLATFORM=$Platform" -DANDROID_STL=c++_static `
        -DCMAKE_BUILD_TYPE=Release @CMakeArgs
    if ($LASTEXITCODE) { throw "cmake configure falhou" }
    & $cmake --build $build --target $Target -j $Jobs
    if ($LASTEXITCODE) { throw "cmake build falhou" }
    $lib = Join-Path $build $Output
}
if (-not (Test-Path $lib)) { throw "o build não gerou $lib" }

$out = Join-Path $Module "src/main/jniLibs/arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
$strip = Join-Path $Ndk "toolchains/llvm/prebuilt/$hostTag/bin/llvm-strip$exe"
& $strip --strip-unneeded -o (Join-Path $out $Library) $lib
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out $Library) | Select-Object Name, Length
