# SPDX-License-Identifier: MIT
# Compila o core libretro do Mupen64Plus-Next pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/mupen64plus-libretro-nx, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro. É um build grande: roda no CI
# do GitHub (.github/workflows/android.yml), não no PC.
#
#   pwsh -File cores/mupen64plus/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "8623e490a8773fcb6c10f424cebbdb0ac44e88ea",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name mupen64plus-libretro-nx -Repo https://github.com/libretro/mupen64plus-libretro-nx.git -Commit $Commit `
    -Module $here -Library libmupen64plus_next_gles3_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir libretro/jni -BuildEnv @{ GLES3 = "1" } -Output libretro/libs/arm64-v8a/libretro.so
