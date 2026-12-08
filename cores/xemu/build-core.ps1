# SPDX-License-Identifier: MIT
# Builds the xemu libretro core (original Xbox) for arm64-v8a from source
# (https://github.com/WizzardSK/xemu-libretro, branch libretro, commit pinned
# below) and copies it into the plugin's jniLibs. Follows the fork's Android
# job (.github/workflows/libretro.yml): glib, pixman, libsamplerate and
# libepoxy from vcpkg (triplet arm64-android), then QEMU's configure with the
# NDK's clang, i386-softmmu only and -Dlibretro=true. Linux only (CI).
#
#   pwsh -File cores/xemu/build-core.ps1 -Jobs 4 -NdkVersion "29.0.14206865"
param(
    [string]$Commit = "755f4165ec6ac214301d7470438771be6b7dd5b3",
    [int]$Jobs = 1,
    [string]$Deps = "",
    [string]$NdkVersion = "29.0.14206865",
    [string]$Ndk = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
. (Join-Path $here "../core-common.ps1")
if ($env:OS -eq "Windows_NT") { throw "the xemu Android build is Linux only (CI)" }
$Deps = Get-DepsDir $Deps
$Ndk = Find-Ndk -Version $NdkVersion -Ndk $Ndk
Install-Apt @("ninja-build", "python3-pip", "python3-tomli", "python3-yaml", "python3-venv",
    "glslang-dev", "glslang-tools", "spirv-tools", "pkg-config", "jq")

$src = Get-Source -Name xemu -Repo https://github.com/WizzardSK/xemu-libretro.git -Commit $Commit -Deps $Deps -NoSubmodules
$vcpkg = Use-Vcpkg -Deps $Deps -Name xemu-arm64-android -Jobs ([Math]::Max(2, $Jobs))
$env:ANDROID_NDK_HOME = $Ndk

# vcpkg's pcre2 port (for glib) asks the GitHub API for a gitlink without a
# token and the runners run into the anonymous rate limit: fetched here with
# the workflow's token when there is one.
if ($env:GH_TOKEN) {
    $v = (Get-Content (Join-Path $vcpkg "ports/pcre2/vcpkg.json") -Raw | ConvertFrom-Json)
    $ver = if ($v.version) { $v.version } else { $v.'version-string' }
    $dl = if ($env:VCPKG_DOWNLOADS) { $env:VCPKG_DOWNLOADS } else { Join-Path $vcpkg "downloads" }
    New-Item -ItemType Directory -Force $dl | Out-Null
    try {
        Invoke-WebRequest -Headers @{ Authorization = "Bearer $env:GH_TOKEN" } -OutFile (Join-Path $dl "pcre2-pcre2-$ver-sljit-gitlink.json") `
            "https://api.github.com/repos/PCRE2Project/pcre2/contents/deps/sljit?ref=pcre2-$ver"
    } catch { Write-Host "sljit gitlink: $_" }
}
& (Join-Path $vcpkg "vcpkg") install --triplet=arm64-android glib pixman libsamplerate libepoxy
if ($LASTEXITCODE) { throw "vcpkg install failed" }
$prefix = Join-Path $vcpkg "installed/arm64-android"

$t = Join-Path $Ndk "toolchains/llvm/prebuilt/linux-x86_64/bin"
$env:PKG_CONFIG_LIBDIR = Join-Path $prefix "lib/pkgconfig"
$env:PKG_CONFIG_PATH = Join-Path $prefix "lib/pkgconfig"
$env:AR = "$t/llvm-ar"; $env:RANLIB = "$t/llvm-ranlib"; $env:NM = "$t/llvm-nm"; $env:STRIP = "$t/llvm-strip"
Push-Location $src
try {
    & ./configure --cross-prefix= `
        "--cc=$t/aarch64-linux-android29-clang" "--cxx=$t/aarch64-linux-android29-clang++" `
        --host-cc=cc --cpu=aarch64 --target-list=i386-softmmu `
        --disable-werror --disable-rust --disable-docs --disable-tools --disable-guest-agent `
        --disable-gtk --disable-sdl --disable-sdl-image --disable-vnc --disable-spice --disable-curses `
        --disable-virglrenderer --disable-libusb --disable-usb-redir --disable-curl `
        --disable-gnutls --disable-nettle --disable-gcrypt --disable-bzip2 --disable-zstd --disable-lzo `
        --disable-libnfs --disable-libiscsi --disable-linux-aio --disable-linux-io-uring `
        --disable-slirp --disable-pa --disable-pipewire --disable-alsa --disable-jack --disable-oss `
        --disable-sndio --audio-drv-list= `
        "--extra-cflags=-DXBOX=1 -Wno-error" "--extra-ldflags=-L$prefix/lib" `
        -Dlibretro=true -Db_staticpic=true
    if ($LASTEXITCODE) { throw "configure failed" }
    & ninja -C build "-j$Jobs" xemu_libretro.so
    if ($LASTEXITCODE) { throw "ninja failed" }
} finally { Pop-Location }

Install-Core -Ndk $Ndk -Lib (Join-Path $src "build/xemu_libretro.so") -Module $here -Library libxemu_libretro.so
