# SPDX-License-Identifier: MIT
# Monta a ROM de teste (anyconsole-test.gba) com o clang do NDK.
param([string]$Ndk)
$ErrorActionPreference = "Stop"
if (-not $Ndk) {
    $root = Resolve-Path (Join-Path $PSScriptRoot "..\..\..")
    $sdk = (Get-Content (Join-Path $root "local.properties") | Where-Object { $_ -match "^sdk.dir=" }) -replace "^sdk.dir=", "" -replace "\\:", ":" -replace "\\\\", "\"
    $Ndk = Join-Path $sdk "ndk\28.2.13676358"
}
$bin = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin"
$out = Join-Path $PSScriptRoot "build"
New-Item -ItemType Directory -Force $out | Out-Null
$elf = Join-Path $out "anyconsole-test.elf"
$rom = Join-Path $out "anyconsole-test.gba"

& "$bin\clang.exe" --target=armv4t-none-eabi -marm -mcpu=arm7tdmi -O2 -ffreestanding -nostdlib `
    -fno-builtin -fuse-ld=lld "-Wl,-T,$PSScriptRoot\gba.ld" `
    -o $elf "$PSScriptRoot\crt0.s" "$PSScriptRoot\main.c"
if ($LASTEXITCODE) { throw "clang falhou" }
& "$bin\llvm-objcopy.exe" -O binary $elf $rom
if ($LASTEXITCODE) { throw "objcopy falhou" }

# Checksum do cabeçalho (0xBD): complemento da soma de 0xA0..0xBC, menos 0x19.
$bytes = [IO.File]::ReadAllBytes($rom)
$sum = 0
for ($i = 0xA0; $i -le 0xBC; $i++) { $sum += $bytes[$i] }
$bytes[0xBD] = [byte]((-($sum + 0x19)) -band 0xFF)
[IO.File]::WriteAllBytes($rom, $bytes)
Get-Item $rom | Select-Object FullName, Length
