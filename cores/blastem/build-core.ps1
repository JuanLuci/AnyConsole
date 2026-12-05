# SPDX-License-Identifier: MIT
# Compila o core libretro do BlastEm pra arm64-v8a e copia pro jniLibs do plugin.
#
# O BlastEm não tem jni/Android.mk do libretro (o da raiz é o app SDL): o
# build é o Makefile.libretro com platform=android-arm64, o mesmo das
# máquinas do libretro, com o make do NDK. Em ARM ele usa os cores de 68000
# e Z80 gerados em C pelo cpu_dsl.py (o JIT é só x86), então precisa de
# Python.
#
# Requisitos: git, Python 3, o Android NDK (lido de local.properties ou de
# -Ndk) e um sh no PATH (o do Git: C:\Program Files\Git\usr\bin).
#
#   powershell -ExecutionPolicy Bypass -File cores\blastem\build-core.ps1
param(
    [string]$Commit = "1935a96634f89ff43ee43bcdbeb1d7257c70afdb",
    [string]$Deps = "",
    [string]$Ndk = "",
    [string]$Python = "python",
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
$src = Join-Path $Deps "blastem"

if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone -c core.autocrlf=false https://github.com/libretro/blastem.git $src
}
git -C $src fetch origin $Commit
git -C $src checkout --detach $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }
# O Makefile transforma o rom.db (e as descrições de máquina) em string C com
# sed; com o autocrlf do Git no Windows o \r vai junto e o C não compila.
# Refaz a árvore com LF se o clone veio com CRLF.
if ((git -C $src config core.autocrlf) -ne "false") {
    git -C $src config core.autocrlf false
    git -C $src rm -q --cached -r .
    git -C $src reset -q --hard
    if ($LASTEXITCODE) { throw "reset pra LF falhou" }
}

# O rom.db e o systems.cfg viram string C por uma regra do Makefile com sed,
# cujas aspas o make do NDK quebra no Windows. Gera os .c aqui, com a mesma
# transformação (escapa ", cada linha vira "linha\n", declaração na primeira,
# ; na última); com o .c já mais novo que a fonte o make não roda a regra.
foreach ($f in "rom.db", "systems.cfg") {
    $lines = [IO.File]::ReadAllLines((Join-Path $src $f))
    $out = for ($i = 0; $i -lt $lines.Count; $i++) {
        $l = '"' + $lines[$i].Replace('"', '\"') + '\n"'
        if ($i -eq 0) { $l = "const char $($f.Replace('.', '_'))_data[] = $l" }
        if ($i -eq $lines.Count - 1) { $l += ";" }
        $l
    }
    [IO.File]::WriteAllLines((Join-Path $src "$f.c"), [string[]]$out)
}

$llvm = (Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64") -replace "\\", "/"
$make = Join-Path $Ndk "prebuilt\windows-x86_64\bin\make.exe"
# O Makefile chama "aarch64-linux-android21-clang", que no Windows é um .cmd;
# passa o clang direto com o alvo (API 29, a mínima do AnyConsole).
$cc = "$llvm/bin/clang.exe --target=aarch64-linux-android29"
Push-Location $src
try {
    & $make -f Makefile.libretro platform=android-arm64 "ANDROID_NDK_LLVM=$llvm" "CC=$cc" "AR=$llvm/bin/llvm-ar.exe" "PYTHON=$Python" "-j$Jobs"
    if ($LASTEXITCODE) { throw "make falhou" }
} finally {
    Pop-Location
}

$out = Join-Path $here "src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $out | Out-Null
$strip = Join-Path $Ndk "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-unneeded -o (Join-Path $out "libblastem_libretro.so") (Join-Path $src "blastem_libretro_android.so")
if ($LASTEXITCODE) { throw "strip falhou" }
Get-Item (Join-Path $out "libblastem_libretro.so") | Select-Object Name, Length
