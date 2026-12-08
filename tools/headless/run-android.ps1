# SPDX-License-Identifier: MIT
# Runs a game on the phone with no screen and no sound (HeadlessRunner, debug
# build of the shell) and pulls the saved frames. Nothing shows on the device's
# screen: it works with the phone locked.
#
#   powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 `
#       -Rom C:\roms\game.gba -Frames 600 -Buttons "60:+B,120:-B" -Dump "59,119" -Out game
#
# Script buttons use the ICore names (Android/Xbox layout: A at the bottom).
# On a libretro core, ICore's A becomes RetroPad's B (positional).
param(
    [Parameter(Mandatory)] [string]$Rom,
    [int]$Frames = 300,
    [string]$Buttons = "",
    [string]$Dump = "",
    [string]$Out = "run",
    [string]$Core = "",
    [string]$Ref = "",
    [string]$Options = "",
    # Other game files, comma-separated, relative to the ROM's folder
    # (e.g. -Files "game.bin"). Names with spaces don't get through adb shell yet.
    [string]$Files = "",
    [switch]$Throttle,
    [string]$Dest = "",
    [string]$Device = "",
    # App to use: com.anyconsole (Play) or com.anyconsole.github.
    [string]$Package = "com.anyconsole",
    # Core package (.zip, GitHub build) to install before running; with
    # -Core "runtime/<id>/<console>" it runs that downloaded core.
    [string]$Install = "",
    # Save state mid-run, the way the game menu does it (removes the Surface,
    # calls the core, gives it back): "120:save,300:load".
    [string]$State = ""
)
$ErrorActionPreference = "Stop"
if (-not $Dest) { $Dest = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "out" }
$adb = Join-Path $env:LOCALAPPDATA "Android\Sdk\platform-tools\adb.exe"
$pkg = $Package
$devArgs = if ($Device) { @("-s", $Device) } else { @() }

function Invoke-Adb { & $adb @devArgs @args; if ($LASTEXITCODE) { throw "adb $args falhou" } }

# Copies a file from the PC to the app's files/ (going through /data/local/tmp).
function Send-ToApp([string]$local, [string]$remote) {
    $name = Split-Path $local -Leaf
    Invoke-Adb push $local "/data/local/tmp/$name" | Out-Null
    $dir = Split-Path $remote -Parent
    $target = "files/$($remote -replace '\\','/')"
    # rm before cp: a read-only file on the PC arrives read-only and a cp over it is denied.
    Invoke-Adb shell "run-as $pkg mkdir -p files/$($dir -replace '\\','/') && run-as $pkg rm -f $target && run-as $pkg cp /data/local/tmp/$name $target && rm /data/local/tmp/$name"
}

$romName = Split-Path $Rom -Leaf
Send-ToApp $Rom "headless/roms/$romName"
$extra = @("-e", "rom", "headless/roms/$romName", "-e", "frames", "$Frames", "-e", "out", $Out)
if ($Files) {
    # Other game files (.cue tracks, .m3u discs), from the same folder as the ROM.
    $names = @(foreach ($f in ($Files -split ",")) {
        $p = if (Split-Path $f -IsAbsolute) { $f } else { Join-Path (Split-Path $Rom -Parent) $f }
        $n = Split-Path $p -Leaf
        Send-ToApp $p "headless/roms/$n"
        $n
    })
    $extra += @("-e", "extra", "'$($names -join ',')'")
}
if ($Buttons) { $extra += @("-e", "input", $Buttons) }
if ($Dump) { $extra += @("-e", "dump", $Dump) }
if ($Core) { $extra += @("-e", "core", $Core) }
if ($Options) { $extra += @("-e", "options", "'$Options'") }
if ($Throttle) { $extra += @("-e", "throttle", "on") }
if ($State) { $extra += @("-e", "state", $State) }
if ($Install) {
    $zipName = Split-Path $Install -Leaf
    Send-ToApp $Install "headless/cores/$zipName"
    $extra += @("-e", "install", "headless/cores/$zipName")
}
if ($Ref) {
    $refName = Split-Path $Ref -Leaf
    Send-ToApp $Ref "headless/refs/$refName"
    $extra += @("-e", "ref", "headless/refs/$refName")
}

$result = & $adb @devArgs shell am instrument -w -r @extra "$pkg/com.anyconsole.shell.debug.HeadlessRunner" 2>&1
$result | Where-Object { $_ -match "INSTRUMENTATION_STATUS: stream=|^[a-z_]+=|INSTRUMENTATION_CODE|ERRO|TIMEOUT|core |tempo=|frames=|diferencas" } |
    ForEach-Object { $_ -replace "^INSTRUMENTATION_(STATUS|RESULT): stream=", "" }

# Pulls the PNGs and the summary (cmd /c: PowerShell's redirection corrupts binary data).
$localDir = Join-Path $Dest $Out
New-Item -ItemType Directory -Force $localDir | Out-Null
# `$outFiles`, not `$files`: PowerShell is case-insensitive and `$Files`
# (a [string] parameter) would join the list into a single line.
$outFiles = (& $adb @devArgs shell "run-as $pkg ls -1 files/headless/$Out" 2>$null) -join "`n" -split "\s+"
foreach ($f in $outFiles) {
    $f = $f.Trim()
    if (-not $f) { continue }
    $target = Join-Path $localDir $f
    $serial = if ($Device) { "-s $Device " } else { "" }
    cmd /c "`"$adb`" $serial exec-out run-as $pkg cat files/headless/$Out/$f > `"$target`""
}
"saída: $localDir"
if (($result -join "`n") -match "INSTRUMENTATION_CODE: -1") { exit 0 } else { exit 1 }
