# SPDX-License-Identifier: MIT
# Compila o core libretro do LRPS2 pra arm64-v8a a partir do código-fonte
# (https://github.com/libretro/ps2, commit fixo abaixo) e copia pro jniLibs do
# plugin. Mesma receita do buildbot do libretro. É um build grande: roda no CI
# do GitHub (.github/workflows/android.yml), não no PC.
#
#   pwsh -File cores/lrps2/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "528014fc3fc4e462856777ba9ea2aa033cf82abc",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

& (Join-Path $here "../source-core.ps1") -Name lrps2 -Repo https://github.com/libretro/ps2.git -Commit $Commit `
    -Module $here -Library libpcsx2_libretro.so -Jobs $Jobs -Deps $Deps `
    -CMakeArgs "-DCMAKE_POLICY_VERSION_MINIMUM=3.18" -Target pcsx2_libretro -Output bin/pcsx2_libretro.so
