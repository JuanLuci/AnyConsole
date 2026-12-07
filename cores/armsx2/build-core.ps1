# SPDX-License-Identifier: MIT
# Compila o core libretro do ARMSX2 (armsx2_libretro, fork do PCSX2 pra ARM)
# pra arm64-v8a a partir do código-fonte (https://github.com/ARMSX2/ARMSX2,
# commit fixo abaixo) e copia pro jniLibs do plugin, junto com a pasta
# resources do emulador (vai em assets/system/pcsx2/resources). Segue a
# receita Android do .gitlab-ci.yml do próprio ARMSX2 (a do buildbot do
# libretro): primeiro as dependências (shaderc, SDL, zstd...) estáticas, pelo
# script deles, depois o CMake com -DENABLE_LIBRETRO=ON. Só no Linux (CI).
#
#   pwsh -File cores/armsx2/build-core.ps1 -Jobs 4 -NdkVersion "29.0.14206865"
param(
    [string]$Commit = "7bca8f4e6487115fb4305c0cb93794537a909382",
    [int]$Jobs = 1,
    [string]$Deps = "",
    # O NDK do app do ARMSX2 (o CI instala o que aparece como -NdkVersion "x" aqui).
    [string]$NdkVersion = "29.0.14206865",
    [string]$Ndk = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Resolve-Path (Join-Path $here "../..")
if ($env:OS -eq "Windows_NT") { throw "o build do ARMSX2 pra Android é só no Linux (CI)" }
if (-not $Deps) { $Deps = Join-Path $root "../AnyConsole-deps" }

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

$src = Join-Path $Deps "armsx2"
$prefix = Join-Path $Deps "armsx2-prefix-arm64"
$work = Join-Path $Deps "armsx2-deps-work"
$build = Join-Path $Deps "armsx2-build-arm64"
if (-not (Test-Path (Join-Path $src ".git"))) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none --no-checkout https://github.com/ARMSX2/ARMSX2.git $src
    if ($LASTEXITCODE) { throw "clone do ARMSX2 falhou" }
}
git -C $src fetch origin $Commit
git -C $src checkout --detach --force $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }
git -C $src submodule update --init --recursive --depth 1
if ($LASTEXITCODE) {
    git -C $src submodule update --init --recursive
    if ($LASTEXITCODE) { throw "submódulos falharam" }
}

# Dependências estáticas pro Android, pelo script do próprio ARMSX2 (API 28:
# ASharedMemory e posix_spawn). O script trabalha em ./deps-build.
if (-not (Test-Path (Join-Path $prefix "lib/libshaderc_combined.a"))) {
    New-Item -ItemType Directory -Force $work | Out-Null
    $env:ANDROID_NDK = $Ndk
    $env:ANDROID_ABI = "arm64-v8a"
    $env:ANDROID_API = "28"
    Push-Location $work
    try {
        & bash (Join-Path $src ".github/workflows/scripts/android/build-dependencies.sh") $prefix
        if ($LASTEXITCODE) { throw "dependências do ARMSX2 falharam" }
    } finally { Pop-Location }
}

$coreArgs = @(
    "-DCMAKE_PREFIX_PATH=$prefix", "-DCMAKE_FIND_ROOT_PATH=$prefix",
    "-DENABLE_LIBRETRO=ON", "-DENABLE_QT_UI=OFF", "-DENABLE_SDL_FRONTEND=OFF", "-DENABLE_GSRUNNER=OFF",
    "-DENABLE_TESTS=OFF", "-DENABLE_RECOMPILER_TEST_HOOKS=OFF", "-DENABLE_SETCAP=OFF", "-DUSE_BACKTRACE=OFF",
    "-DX11_API=OFF", "-DWAYLAND_API=OFF", "-DDISABLE_ADVANCE_SIMD=TRUE", "-DCMAKE_DISABLE_PRECOMPILE_HEADERS=ON"
)
& cmake -S $src -B $build -G Ninja `
    "-DCMAKE_TOOLCHAIN_FILE=$Ndk/build/cmake/android.toolchain.cmake" `
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-28 -DANDROID_STL=c++_static `
    -DCMAKE_BUILD_TYPE=Release @coreArgs
if ($LASTEXITCODE) { throw "cmake configure falhou" }
& cmake --build $build --target armsx2_libretro -j $Jobs
if ($LASTEXITCODE) { throw "cmake build falhou" }

$lib = Get-ChildItem $build -Recurse -Filter "armsx2_libretro.so" | Select-Object -First 1
if (-not $lib) { throw "o build não gerou armsx2_libretro.so" }
Write-Host "saiu: $($lib.FullName)"

$out = Join-Path $here "src/main/jniLibs/arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
& (Join-Path $Ndk "toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip") --strip-unneeded -o (Join-Path $out "libarmsx2_libretro.so") $lib.FullName
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libarmsx2_libretro.so") | Select-Object Name, Length

# O core não sobe sem a pasta resources do mesmo commit (shaders, GameIndex.yaml, fontes).
$res = Join-Path $here "src/main/assets/system/pcsx2/resources"
if (Test-Path $res) { Remove-Item -Recurse -Force $res }
New-Item -ItemType Directory -Force (Split-Path $res) | Out-Null
Copy-Item -Recurse (Join-Path $src "bin/resources") $res
