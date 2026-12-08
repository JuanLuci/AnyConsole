# SPDX-License-Identifier: MIT
# Helpers for the build-core.ps1 scripts that cannot use source-core.ps1
# (cores with their own Android recipe: vcpkg, a host tool built first, QEMU's
# configure...). Dot-source it:
#
#   . (Join-Path $PSScriptRoot "../core-common.ps1")
#   $ndk = Find-Ndk -Version "29.0.14206865"
#   $src = Get-Source -Name xenia -Repo https://... -Commit ... -Deps $Deps
#   ...build...
#   Install-Core -Ndk $ndk -Lib $built -Module $here -Library libxenia_edge_libretro.so
#
# CI caches the vcpkg binary cache (ANYCONSOLE_VCPKG_CACHE) between runs
# (.github/workflows/android.yml), so a failed build does not build every
# vcpkg port again.

$ErrorActionPreference = "Stop"
$script:root = Resolve-Path (Join-Path $PSScriptRoot "..")

function Get-DepsDir([string]$Deps) {
    if ($Deps) { return $Deps }
    return [IO.Path]::GetFullPath((Join-Path $script:root "../AnyConsole-deps"))
}

function Find-Ndk([string]$Version, [string]$Ndk = "") {
    if (-not $Ndk) {
        $sdk = $null
        $props = Join-Path $script:root "local.properties"
        if (Test-Path $props) {
            $sdk = (Get-Content $props | Where-Object { $_ -match "^sdk.dir=" }) -replace "^sdk.dir=", "" -replace "\\:", ":" -replace "\\\\", "\"
        }
        if (-not $sdk) { $sdk = $env:ANDROID_HOME }
        $Ndk = Join-Path $sdk "ndk/$Version"
    }
    if (-not (Test-Path $Ndk)) { throw "NDK not found at $Ndk" }
    return $Ndk
}

# Clones (once) and checks out $Commit, with submodules unless -NoSubmodules.
# -Exclude skips submodules by path regex (e.g. 'third_party/(mesa|MoltenVK)').
function Get-Source([string]$Name, [string]$Repo, [string]$Commit, [string]$Deps,
                    [switch]$NoSubmodules, [string]$Exclude = "", [switch]$Shallow) {
    $src = Join-Path $Deps $Name
    if (-not (Test-Path (Join-Path $src ".git"))) {
        New-Item -ItemType Directory -Force $Deps | Out-Null
        git clone --filter=blob:none --no-checkout $Repo $src | Out-Host
        if ($LASTEXITCODE) { throw "clone of $Repo failed" }
    }
    git -C $src fetch origin $Commit | Out-Host
    git -C $src checkout --detach --force $Commit | Out-Host
    if ($LASTEXITCODE) { throw "checkout of $Commit failed" }
    if ($NoSubmodules) { return $src }
    if ($Exclude) {
        $paths = git -C $src config -f .gitmodules --get-regexp '\.path$' | ForEach-Object { ($_ -split ' ', 2)[1] } |
            Where-Object { $_ -notmatch "^($Exclude)" }
        git -C $src submodule update --init --depth 1 --jobs 8 -- @paths | Out-Host
        if ($LASTEXITCODE) { git -C $src submodule update --init --jobs 8 -- @paths | Out-Host }
        if ($LASTEXITCODE) { throw "submodules failed" }
    } else {
        $depth = if ($Shallow) { @("--depth", "1") } else { @() }
        git -C $src submodule update --init --recursive --jobs 8 @depth | Out-Host
        if ($LASTEXITCODE -and $Shallow) { git -C $src submodule update --init --recursive --jobs 8 | Out-Host }
        if ($LASTEXITCODE) { throw "submodules failed" }
    }
    return $src
}

# Strips the built .so into the plugin's jniLibs as $Library.
function Install-Core([string]$Ndk, [string]$Lib, [string]$Module, [string]$Library) {
    if (-not (Test-Path $Lib)) { throw "the build did not produce $Lib" }
    $hostTag = if ($env:OS -eq "Windows_NT") { "windows-x86_64" } else { "linux-x86_64" }
    $exe = if ($env:OS -eq "Windows_NT") { ".exe" } else { "" }
    $out = Join-Path $Module "src/main/jniLibs/arm64-v8a"
    New-Item -ItemType Directory -Force $out | Out-Null
    & (Join-Path $Ndk "toolchains/llvm/prebuilt/$hostTag/bin/llvm-strip$exe") --strip-unneeded -o (Join-Path $out $Library) $Lib
    if ($LASTEXITCODE) { throw "strip failed" }
    & (Join-Path $Ndk "toolchains/llvm/prebuilt/$hostTag/bin/llvm-readelf$exe") -d (Join-Path $out $Library) | Select-String NEEDED
    Get-Item (Join-Path $out $Library) | Select-Object Name, Length
}

# Build tools from apt (CI runners have sudo; elsewhere they must be installed already).
function Install-Apt([string[]]$Packages) {
    if ($env:OS -eq "Windows_NT" -or -not (Get-Command sudo -ErrorAction SilentlyContinue)) { return }
    & sudo apt-get -qy update | Out-Host
    & sudo apt-get -qy install --no-install-recommends @Packages | Out-Host
    if ($LASTEXITCODE) { throw "apt-get install failed" }
}

# vcpkg: the runner's (VCPKG_INSTALLATION_ROOT) or a clone in $Deps, with the
# binary cache in $Deps/vcpkg-cache/<name>.
function Use-Vcpkg([string]$Deps, [string]$Name, [int]$Jobs = 2) {
    $root = $env:VCPKG_INSTALLATION_ROOT
    if (-not $root -or -not (Test-Path $root)) {
        $root = Join-Path $Deps "vcpkg"
        if (-not (Test-Path (Join-Path $root ".git"))) {
            git clone https://github.com/microsoft/vcpkg.git $root | Out-Host
            if ($LASTEXITCODE) { throw "clone of vcpkg failed" }
        }
        & bash (Join-Path $root "bootstrap-vcpkg.sh") -disableMetrics | Out-Host
        if ($LASTEXITCODE) { throw "vcpkg bootstrap failed" }
    }
    $base = if ($env:ANYCONSOLE_VCPKG_CACHE) { $env:ANYCONSOLE_VCPKG_CACHE } else { Join-Path $Deps "vcpkg-cache" }
    $cache = Join-Path $base $Name
    New-Item -ItemType Directory -Force $cache | Out-Null
    $env:VCPKG_ROOT = $root
    $env:VCPKG_DEFAULT_BINARY_CACHE = $cache
    $env:VCPKG_MAX_CONCURRENCY = "$Jobs"
    return $root
}
