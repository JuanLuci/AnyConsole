# SPDX-License-Identifier: MIT
# Compila o core libretro do SameBoy pra arm64-v8a e copia pro jniLibs do plugin.
#
# Requisitos: git e o Android NDK (lido de local.properties ou de -Ndk).
#
#   powershell -ExecutionPolicy Bypass -File cores\sameboy\build-core.ps1
param(
    [string]$Commit = "90e2899574b7b63c59dce8a7276783426d52a068",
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
$src = Join-Path $Deps "sameboy"
$build = Join-Path $Deps "sameboy-build-arm64"

if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none https://github.com/LIJI32/SameBoy.git $src
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }

# O Makefile gera libretro/<nome>_boot.c a partir das boot ROMs (as do próprio
# SameBoy, MIT, em BootROMs/prebuilt) com hexdump, que o cmd.exe não tem.
# Geramos aqui o mesmo arquivo; com ele presente, a regra não roda.
foreach ($bin in Get-ChildItem (Join-Path $src "BootROMs\prebuilt") -Filter "*_boot.bin") {
    $name = $bin.BaseName
    $bytes = [System.IO.File]::ReadAllBytes($bin.FullName)
    $hex = ($bytes | ForEach-Object { "0x{0:x2}, " -f $_ }) -join ""
    $c = "/* AUTO-GENERATED */`nconst unsigned char $name[] = {`n$hex`n};`nconst unsigned ${name}_length = sizeof($name);`n"
    [System.IO.File]::WriteAllText((Join-Path $src "libretro\$name.c"), $c)
}

# APP_SHORT_COMMANDS: a linha do linker passa do limite do cmd.exe.
& (Join-Path $Ndk "ndk-build.cmd") -C (Join-Path $src "libretro\jni") `
    "NDK_PROJECT_PATH=$src\libretro" "APP_BUILD_SCRIPT=$src\libretro\jni\Android.mk" "NDK_APPLICATION_MK=$src\libretro\jni\Application.mk" `
    APP_ABI=arm64-v8a APP_PLATFORM=android-29 APP_SHORT_COMMANDS=true `
    "NDK_OUT=$build\obj" "NDK_LIBS_OUT=$build\libs" "-j$Jobs"
if ($LASTEXITCODE) { throw "ndk-build falhou" }

$out = Join-Path $here "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
# O Android só empacota libs com prefixo "lib".
$strip = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-unneeded -o (Join-Path $out "libsameboy_libretro.so") (Join-Path $build "libs\arm64-v8a\libretro.so")
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libsameboy_libretro.so") | Select-Object Name, Length
