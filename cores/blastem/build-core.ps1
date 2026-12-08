# SPDX-License-Identifier: MIT
# Builds the BlastEm libretro core for arm64-v8a and copies it into the plugin's jniLibs.
#
# BlastEm has no libretro jni/Android.mk (the one at the root is the SDL app):
# the build is Makefile.libretro with platform=android-arm64, the same one the
# libretro machines use, with the NDK's make. On ARM it uses the 68000 and Z80
# cores generated in C by cpu_dsl.py (the JIT is x86 only), so it needs
# Python.
#
# Requirements: git, Python 3, the Android NDK (read from local.properties or
# -Ndk) and an sh on the PATH (Git's: C:\Program Files\Git\usr\bin).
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
# The Makefile turns rom.db (and the machine descriptions) into a C string with
# sed; with Git's autocrlf on Windows the \r comes along and the C doesn't compile.
# Redo the tree with LF if the clone came with CRLF.
if ((git -C $src config core.autocrlf) -ne "false") {
    git -C $src config core.autocrlf false
    git -C $src rm -q --cached -r .
    git -C $src reset -q --hard
    if ($LASTEXITCODE) { throw "reset pra LF falhou" }
}

# rom.db and systems.cfg become C strings through a Makefile rule with sed,
# whose quotes the NDK's make breaks on Windows. Generate the .c files here, with
# the same transformation (escape ", each line becomes "line\n", declaration on
# the first, ; on the last); with the .c newer than the source, make skips the rule.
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
# The Makefile calls "aarch64-linux-android21-clang", which on Windows is a .cmd;
# pass clang directly with the target (API 29, AnyConsole's minimum).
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
