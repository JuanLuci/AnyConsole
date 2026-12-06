# SPDX-License-Identifier: MIT
# Compila o core libretro do Beetle Saturn pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/beetle-saturn-libretro, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro. É um build grande: roda no CI
# do GitHub (.github/workflows/android.yml), não no PC.
#
#   pwsh -File cores/saturn/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "7126d65b83b65b4316736434ecca2f5ff4f1a3dd",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name beetle-saturn -Repo https://github.com/libretro/beetle-saturn-libretro.git -Commit $Commit `
    -Module $here -Library libmednafen_saturn_libretro.so -Jobs $Jobs -Deps $Deps `
    -JniDir jni -Output libs/arm64-v8a/libretro.so
