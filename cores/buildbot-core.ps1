# SPDX-License-Identifier: MIT
# Baixa um core libretro já compilado pra arm64-v8a do buildbot do libretro e
# copia pro jniLibs de um plugin. Pros cores que não cabem na máquina de
# desenvolvimento pra compilar (PPSSPP, Dolphin, Flycast...).
#
# O buildbot só guarda o build mais recente ("latest"), então o .zip fica em
# AnyConsole-deps\downloads\buildbot-android\<core> e o SHA-256 é conferido:
# o mesmo arquivo de sempre corresponde ao commit anotado no README do plugin
# (a oferta de código-fonte da GPL). Se o buildbot já publicou outro build e
# não há cópia guardada, o script para e mostra o commit do build novo; aí é
# conferir, atualizar -Sha256 e o commit no build-core.ps1 e no README.
#
# Chamado pelo build-core.ps1 de cada plugin:
#   & (Join-Path $here "..\buildbot-core.ps1") -Core ppsspp -Sha256 ... -Module $here
param(
    [Parameter(Mandatory)][string]$Core,
    [Parameter(Mandatory)][string]$Sha256,
    [Parameter(Mandatory)][string]$Module,
    # Nome no APK (o Android só empacota libs com prefixo "lib").
    [string]$Library = "",
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
if (-not $Deps) { $Deps = Join-Path $root "..\AnyConsole-deps" }
if (-not $Library) { $Library = "lib${Core}_libretro.so" }

$name = "${Core}_libretro_android.so"
$cache = Join-Path $Deps "downloads\buildbot-android\$Core"
$zip = Join-Path $cache "$name.zip"
New-Item -ItemType Directory -Force $cache | Out-Null
if (-not (Test-Path $zip)) {
    $url = "https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/$name.zip"
    Write-Host "Baixando $url"
    Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
}
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()

$unzipped = Join-Path $cache "unzipped"
if (Test-Path $unzipped) { Remove-Item -Recurse -Force $unzipped }
Expand-Archive -Path $zip -DestinationPath $unzipped
$so = Get-ChildItem $unzipped -Recurse -Filter $name | Select-Object -First 1
if (-not $so) { throw "o zip não tem $name" }

if ($hash -ne $Sha256.ToLowerInvariant()) {
    # Mostra as strings que parecem versão/commit pra ajudar a anotar o novo.
    $sdk = (Get-Content (Join-Path $root "local.properties") | Where-Object { $_ -match "^sdk.dir=" }) -replace "^sdk.dir=", "" -replace "\\:", ":" -replace "\\\\", "\"
    $strings = Join-Path $sdk "ndk\28.2.13676358\toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strings.exe"
    if (Test-Path $strings) {
        & $strings -n 7 $so.FullName | Select-String -Pattern '([0-9]\.[0-9.]+[ -]g?[0-9a-f]{7,40}$)|(^[0-9a-f]{40}$)' | Select-Object -First 5 | ForEach-Object { Write-Host "  versão no .so: $_" }
    }
    throw "SHA-256 de $zip é $hash, não $Sha256. É outro build: confira o commit, atualize o build-core.ps1 e o README do plugin (ou apague o zip pra baixar de novo)."
}

$out = Join-Path $Module "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item $so.FullName (Join-Path $out $Library) -Force
Remove-Item -Recurse -Force $unzipped
Get-Item (Join-Path $out $Library) | Select-Object Name, Length
