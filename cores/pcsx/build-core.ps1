# SPDX-License-Identifier: MIT
# Compila o core libretro do PCSX ReARMed pra arm64-v8a e copia pro jniLibs do plugin.
#
# Requisitos: git e o Android NDK (lido de local.properties ou de -Ndk).
#
#   powershell -ExecutionPolicy Bypass -File cores\pcsx\build-core.ps1
param(
    [string]$Commit = "921faa093e588c892d702b96419af2196f3d08dc",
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
$src = Join-Path $Deps "pcsx_rearmed"
$build = Join-Path $Deps "pcsx_rearmed-build-arm64"

if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone https://github.com/libretro/pcsx_rearmed.git $src
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }

# O Android.mk do PCSX chama sed/diff/cp: usa os do Git for Windows.
$gitUsr = Join-Path (Split-Path -Parent (Split-Path -Parent (Get-Command git).Source)) "usr\bin"
if (Test-Path $gitUsr) { $env:PATH = "$gitUsr;$env:PATH" }
# APP_SHORT_COMMANDS: a linha do linker passa do limite do cmd.exe.
& (Join-Path $Ndk "ndk-build.cmd") -C (Join-Path $src "jni") `
    "NDK_PROJECT_PATH=$src" "APP_BUILD_SCRIPT=$src\jni\Android.mk" "NDK_APPLICATION_MK=$src\jni\Application.mk" `
    APP_ABI=arm64-v8a APP_PLATFORM=android-29 APP_SHORT_COMMANDS=true `
    "NDK_OUT=$build\obj" "NDK_LIBS_OUT=$build\libs" "-j$Jobs"
if ($LASTEXITCODE) { throw "ndk-build falhou" }

$out = Join-Path $here "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
# O Android só empacota libs com prefixo "lib".
$strip = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-unneeded -o (Join-Path $out "libpcsx_rearmed_libretro.so") (Join-Path $build "libs\arm64-v8a\libretro.so")
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libpcsx_rearmed_libretro.so") | Select-Object Name, Length
