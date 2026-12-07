# SPDX-License-Identifier: MIT
# Compila o core libretro do Yaba Sanshiro 2 pra arm64-v8a a partir do
# código-fonte (https://github.com/libretro/yabause, branch yabasanshiro, commit
# fixo abaixo) e copia pro jniLibs do plugin. Mesma receita do buildbot do
# libretro (ndk-build, dynarec ARM64 e GLES3). Roda no CI do GitHub
# (.github/workflows/android.yml), não no PC.
#
#   pwsh -File cores/yabasanshiro/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "10f50efbbfed745757ce20d34ced7c80f06c68dd",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name yabasanshiro -Repo https://github.com/libretro/yabause.git -Commit $Commit `
    -Module $here -Library libyabasanshiro_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir yabause/src/libretro/jni -Output yabause/src/libretro/libs/arm64-v8a/libretro.so
