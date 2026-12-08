# SPDX-License-Identifier: MIT
# Builds the Xenia Edge libretro core (Xbox 360) for arm64-v8a from source
# (https://github.com/WizzardSK/xenia-libretro, branch libretro, commit pinned
# below; upstream is has207/xenia-edge) and copies it into the plugin's
# jniLibs. Follows the fork's own Android job (.github/workflows/libretro.yml):
# the submodules without the desktop-only ones, xenia-build.py's shader and
# data steps, a host build of xenia-shader-cc, then the core with the NDK.
# Linux only (CI).
#
#   pwsh -File cores/xenia/build-core.ps1 -Jobs 4 -NdkVersion "29.0.14206865"
param(
    [string]$Commit = "49a4d6bc31df7952ff6c0a149b32bc465679c005",
    [int]$Jobs = 1,
    [string]$Deps = "",
    [string]$NdkVersion = "29.0.14206865",
    [string]$Ndk = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
. (Join-Path $here "../core-common.ps1")
if ($env:OS -eq "Windows_NT") { throw "the Xenia Android build is Linux only (CI)" }
$Deps = Get-DepsDir $Deps
$Ndk = Find-Ndk -Version $NdkVersion -Ndk $Ndk

$src = Get-Source -Name xenia -Repo https://github.com/WizzardSK/xenia-libretro.git -Commit $Commit -Deps $Deps `
    -Exclude 'third_party/(mesa|MoltenVK|SPIRV-Cross|DirectX-Headers|DirectXShaderCompiler|libusb)'

Push-Location $src
try {
    & python3 xenia-build.py slang
    if ($LASTEXITCODE) { throw "xenia-build.py slang failed" }
    & python3 xenia-build.py fetchdata
    if ($LASTEXITCODE) { throw "xenia-build.py fetchdata failed" }

    # The shader compiler runs on the build machine.
    $hostBuild = Join-Path $Deps "xenia-build-host"
    & cmake -S . -B $hostBuild -G Ninja -DCMAKE_BUILD_TYPE=Release -DXENIA_ENABLE_LTO=OFF
    if ($LASTEXITCODE) { throw "host cmake configure failed" }
    & ninja -C $hostBuild "-j$Jobs" xenia-shader-cc
    if ($LASTEXITCODE) { throw "xenia-shader-cc failed" }
    $shaderCc = Get-ChildItem -Recurse -File $hostBuild -Filter xenia-shader-cc | Select-Object -First 1 -ExpandProperty FullName
    if (-not $shaderCc) { throw "xenia-shader-cc not found" }

    # version.h, which xenia-build.py writes into the build folder.
    $build = Join-Path $Deps "xenia-build-arm64"
    & python3 -c "import importlib.util as u; s=u.spec_from_file_location('xb','xenia-build.py'); m=u.module_from_spec(s); s.loader.exec_module(m); m.generate_version_h(r'$build')"
    if ($LASTEXITCODE) { throw "version.h failed" }
    & cmake -S . -B $build -G Ninja -DCMAKE_BUILD_TYPE=Release `
        "-DCMAKE_TOOLCHAIN_FILE=$Ndk/build/cmake/android.toolchain.cmake" `
        -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-28 -DANDROID_STL=c++_static `
        -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON "-DXENIA_HOST_SHADER_CC=$shaderCc" -DXENIA_ENABLE_LTO=OFF
    if ($LASTEXITCODE) { throw "cmake configure failed" }
    & ninja -C $build "-j$Jobs" xenia-libretro
    if ($LASTEXITCODE) { throw "xenia-libretro failed" }
} finally { Pop-Location }

$lib = Get-ChildItem -Recurse -File $build -Filter "xenia_edge_libretro_android.so" | Select-Object -First 1 -ExpandProperty FullName
Install-Core -Ndk $Ndk -Lib $lib -Module $here -Library libxenia_edge_libretro.so
