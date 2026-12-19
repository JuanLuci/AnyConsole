# SPDX-License-Identifier: MIT
# Builds mGBA's libretro core for Windows x64 (mgba_libretro.dll) with
# MSVC. Same options as the Android build (cores/mgba/build-core.ps1 in the cores repository): only the
# libretro core, no Qt/SDL/OpenGL/zlib/png.
#
# Requirements: Visual Studio 2019+ Build Tools with the C++ workload (MSVC x64,
# CMake and Ninja come with it). The script finds everything on its own through
# vswhere; it can be overridden with -VsDevCmd / -CMake / -Ninja.
#
#   powershell -ExecutionPolicy Bypass -File windows\cores\mgba\build-core.ps1
#
# Output: windows\cores\mgba\bin\mgba_libretro.dll (not versioned).
param(
    [string]$Commit = "1cf9aba08f86ce07e855cb255bfc254c56e24cd8",
    [string]$Deps = (Join-Path $PSScriptRoot "..\..\..\..\AnyConsole-deps"),
    [string]$VcVars,
    [string]$CMake,
    [string]$Ninja,
    # Parallel Ninja jobs. Low default: the mGBA build with LTCG eats RAM.
    [int]$Jobs = 2
)
$ErrorActionPreference = "Stop"

# Worktrees live in .claude\worktrees\<name>: the -Deps default still points
# next to the main repository, if the folder exists there.
if (-not (Test-Path $Deps)) {
    $alt = "C:\workspace\AnyConsole-deps"
    if (Test-Path $alt) { $Deps = $alt }
}

if (-not $VcVars -or -not $CMake -or -not $Ninja) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vs = $null
    if (Test-Path $vswhere) {
        $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    }
    if (-not $vs) { $vs = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\2019\BuildTools" }
    if (-not $VcVars) { $VcVars = Join-Path $vs "VC\Auxiliary\Build\vcvars64.bat" }
    $cmakeDir = Join-Path $vs "Common7\IDE\CommonExtensions\Microsoft\CMake"
    if (-not $CMake) { $CMake = Join-Path $cmakeDir "CMake\bin\cmake.exe" }
    if (-not $Ninja) { $Ninja = Join-Path $cmakeDir "Ninja\ninja.exe" }
}
foreach ($tool in @($VcVars, $CMake, $Ninja)) {
    if (-not (Test-Path $tool)) { throw "could not find $tool" }
}

$src = Join-Path $Deps "mgba"
$build = Join-Path $Deps "mgba-build-win64"
if (-not (Test-Path $src)) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone https://github.com/libretro/mgba.git $src
    if ($LASTEXITCODE) { throw "git clone failed" }
}
$head = git -C $src rev-parse HEAD
if ($head -ne $Commit) {
    git -C $src fetch origin $Commit
    git -C $src checkout --detach $Commit
    if ($LASTEXITCODE) { throw "git checkout failed" }
}

# MSVC doesn't accept a preprocessor directive inside a macro argument
# (not even with /Zc:preprocessor), and mGBA does that in src/gba/dma.c. Instead
# of touching the checkout (which the Android build also uses), the build runs
# from a mirrored copy with that snippet rewritten. The result is the same as the
# libretro build: the #else branch (__LIBRETRO__) is kept.
$winSrc = Join-Path $Deps "mgba-src-win64"
robocopy $src $winSrc /MIR /XD .git /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy failed ($LASTEXITCODE)" }
$dma = Join-Path $winSrc "src\gba\dma.c"
$text = [IO.File]::ReadAllText($dma)
$pattern = '#ifndef __LIBRETRO__\r?\n\s*mLOG\(GBA_DMA, INFO, "Starting DMA[^\r\n]*\r?\n#else\r?\n(\s*mLOG\(GBA_DMA, DEBUG, "Starting DMA[^\r\n]*)\r?\n#endif'
$fixed = [regex]::Replace($text, $pattern, '$1')
if ($fixed -eq $text) { throw "could not find the snippet of src/gba/dma.c to fix; did mGBA change?" }
[IO.File]::WriteAllText($dma, $fixed)

$flags = @(
    "-DCMAKE_BUILD_TYPE=Release", "-DBUILD_LTO=OFF",
    "-DBUILD_LIBRETRO=ON", "-DSKIP_LIBRARY=ON", "-DBUILD_SHARED=ON", "-DBUILD_STATIC=OFF",
    "-DBUILD_QT=OFF", "-DBUILD_SDL=OFF", "-DBUILD_GL=OFF", "-DBUILD_GLES2=OFF", "-DBUILD_GLES3=OFF",
    "-DBUILD_HEADLESS=OFF", "-DBUILD_TEST=OFF", "-DBUILD_SUITE=OFF", "-DBUILD_CINEMA=OFF", "-DBUILD_EXAMPLE=OFF",
    "-DBUILD_PERF=OFF", "-DBUILD_PYTHON=OFF", "-DBUILD_DOCGEN=OFF", "-DBUILD_MAINTAINER_TOOLS=OFF",
    "-DENABLE_DEBUGGERS=OFF", "-DENABLE_GDB_STUB=OFF", "-DENABLE_SCRIPTING=OFF",
    "-DUSE_FFMPEG=OFF", "-DUSE_ZLIB=OFF", "-DUSE_PNG=OFF", "-DUSE_LIBZIP=OFF", "-DUSE_MINIZIP=OFF",
    "-DUSE_SQLITE3=OFF", "-DUSE_ELF=OFF", "-DUSE_LZMA=OFF", "-DUSE_EDITLINE=OFF", "-DUSE_EPOXY=OFF",
    "-DUSE_LUA=OFF", "-DUSE_JSON_C=OFF", "-DUSE_DISCORD_RPC=OFF", "-DUSE_FREETYPE=OFF"
)
# MSVC needs the variables from vcvars64.bat (PATH, INCLUDE, LIB...): run the
# .bat in a cmd.exe, read the resulting environment with `set` and copy it into this session.
$envDump = cmd.exe /d /c "`"$VcVars`" >nul 2>&1 && set"
if ($LASTEXITCODE) { throw "vcvars64.bat failed" }
foreach ($line in $envDump) {
    if ($line -match "^([^=]+)=(.*)$") { Set-Item -Path "Env:$($Matches[1])" -Value $Matches[2] }
}

& $CMake -S $winSrc -B $build -G Ninja "-DCMAKE_MAKE_PROGRAM=$Ninja" `
    -DCMAKE_C_COMPILER=cl -DCMAKE_CXX_COMPILER=cl @flags
if ($LASTEXITCODE) { throw "cmake configure failed" }
& $CMake --build $build --target mgba_libretro -j $Jobs
if ($LASTEXITCODE) { throw "mGBA build failed" }

$dll = Get-ChildItem $build -Recurse -Filter "mgba_libretro.dll" | Select-Object -First 1
if (-not $dll) { throw "mgba_libretro.dll did not show up in $build" }
$out = Join-Path $PSScriptRoot "bin"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item $dll.FullName (Join-Path $out "mgba_libretro.dll") -Force
Get-Item (Join-Path $out "mgba_libretro.dll") | Select-Object FullName, Length
