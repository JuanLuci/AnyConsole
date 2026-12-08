# SPDX-License-Identifier: MIT
# Builds the MAME libretro core for arm64-v8a from source
# (https://github.com/libretro/mame, commit pinned below) and copies it into the
# plugin's jniLibs. MAME has its own build (GENie + make, Makefile.libretro with
# platform=android-arm64, the libretro buildbot's recipe), so it doesn't go
# through source-core.ps1. Huge build (hours): runs on GitHub CI, on Linux.
#
#   pwsh -File cores/mame/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "cbcc82810e126c0fdb6fbae4ecef66bf71ff3dde",
    [int]$Jobs = 1,
    [string]$Deps = "",
    [string]$NdkVersion = "28.2.13676358",
    [string]$Ndk = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Resolve-Path (Join-Path $here "../..")
if ($env:OS -eq "Windows_NT") { throw "o build do MAME pra Android é só no Linux (CI)" }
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

$src = Join-Path $Deps "mame"
if (-not (Test-Path (Join-Path $src ".git"))) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none --no-checkout https://github.com/libretro/mame.git $src
    if ($LASTEXITCODE) { throw "clone do MAME falhou" }
}
git -C $src fetch origin $Commit
git -C $src checkout --detach --force $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }

# The makefile's android-arm64 rule passes --NOASM=1, which in GENie forces the
# C DRC backend; without it MAME uses its own ARM64 recompiler
# (drcbearm64, with asmjit) on the CPUs with DRC (SH-2, MIPS3, PowerPC...).
$makefile = Join-Path $src "makefile"
$text = [IO.File]::ReadAllText($makefile)
$rule = "--osd=retro --targetos=android --PLATFORM=arm64 --NO_USE_MIDI=1 --NO_OPENGL=1 --USE_QTDEBUG=0 --DONT_USE_NETWORK=1 --NOASM=1"
if (-not $text.Contains($rule)) { throw "a regra android-arm64 do makefile do MAME mudou" }
[IO.File]::WriteAllText($makefile, $text.Replace($rule, $rule.Replace(" --NOASM=1", "")))

# The makefile finds the NDK's clang through ANDROID_NDK_HOME, but Makefile.libretro
# swaps it for ANDROID_NDK_ROOT when that exists (the GitHub runner points it at
# another NDK). Its toolchain defaults to API 24 (minSdk 29 covers it).
# __BIONIC_NO_PAGE_SIZE_MACRO: the NDK's <sys/user.h> defines PAGE_MASK, which
# clobbers the constant of the same name in eeprom28.h; glibc doesn't have it.
$env:ANDROID_NDK_HOME = $Ndk
$env:ANDROID_NDK_ROOT = $Ndk
& make -C $src -f Makefile.libretro platform=android-arm64 "-j$Jobs" NOWERROR=1 PYTHON_EXECUTABLE=python3 `
    "ARCHOPTS=-D__BIONIC_NO_PAGE_SIZE_MACRO"
if ($LASTEXITCODE) { throw "build do MAME falhou" }

$lib = Get-ChildItem $src -Filter "*libretro*.so" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $lib) { throw "o build do MAME não gerou o .so" }
Write-Host "saiu: $($lib.FullName)"

$out = Join-Path $here "src/main/jniLibs/arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
& (Join-Path $Ndk "toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip") --strip-unneeded -o (Join-Path $out "libmame_libretro.so") $lib.FullName
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libmame_libretro.so") | Select-Object Name, Length
