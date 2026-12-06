# SPDX-License-Identifier: MIT
# Compila um core libretro pra arm64-v8a a partir do código-fonte, num commit
# fixo, do jeito que o buildbot do libretro faz (CMake ou ndk-build), e copia o
# .so pro jniLibs do plugin. Roda no Windows e no Linux (PowerShell 7); os
# cores grandes (PPSSPP, Dolphin...) compilam no CI do GitHub
# (.github/workflows/android.yml), não no PC.
#
# Chamado pelo build-core.ps1 de cada plugin, ex.:
#   & (Join-Path $here "..\source-core.ps1") -Name ppsspp -Repo https://github.com/hrydgard/ppsspp.git `
#       -Commit ... -Module $here -Library libppsspp_libretro.so -Submodules `
#       -CMakeArgs "-DLIBRETRO=ON" -Target ppsspp_libretro -Output ppsspp_libretro_android.so
param(
    # Pasta do checkout em AnyConsole-deps.
    [Parameter(Mandatory)][string]$Name,
    [Parameter(Mandatory)][string]$Repo,
    [Parameter(Mandatory)][string]$Commit,
    [Parameter(Mandatory)][string]$Module,
    # Nome no APK (o Android só empacota libs com prefixo "lib").
    [Parameter(Mandatory)][string]$Library,
    # O .so que sai do build: relativo à pasta de build (CMake) ou ao checkout (ndk-build).
    [Parameter(Mandatory)][string]$Output,
    # CMake: argumentos extras e o alvo.
    [string[]]$CMakeArgs = @(),
    [string]$Target = "",
    # ndk-build: a pasta jni (relativa ao checkout), argumentos e variáveis de ambiente.
    [string]$JniDir = "",
    [string[]]$NdkBuildArgs = @(),
    [hashtable]$BuildEnv = @{},
    [switch]$Submodules,
    # Submódulos que não interessam ao Android (ex.: o Qt do Dolphin).
    [string[]]$SkipSubmodules = @(),
    [string]$Platform = "android-21",
    # Versão do NDK (a do projeto, salvo core que só compila com outra).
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
        # Nem todo servidor entrega um commit fora da ponta com --depth.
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
