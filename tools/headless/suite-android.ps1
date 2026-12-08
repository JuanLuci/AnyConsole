# SPDX-License-Identifier: MIT
# Regression batch on the phone, with no screen and no sound. Uses the free
# test ROMs downloaded into AnyConsole-deps\roms (not versioned: see README) and
# our own test ROM. Exits with code 1 if any case fails.
#
#   powershell -ExecutionPolicy Bypass -File tools\headless\suite-android.ps1
param([string]$Roms = "C:\workspace\AnyConsole-deps\roms")
$ErrorActionPreference = "Continue"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = Split-Path -Parent (Split-Path -Parent $here)
$run = Join-Path $here "run-android.ps1"

# Fixed core ("package/service") for consoles with more than one core installed;
# without Core, the first one that opens the extension wins, as in the library.
$mgba = "com.anyconsole.core.mgba/com.anyconsole.core.mgba.MgbaCoreService"
$sameboy = "com.anyconsole.core.sameboy/com.anyconsole.core.sameboy.SameBoyCoreService"
$nestopia = "com.anyconsole.core.nestopia/com.anyconsole.core.nestopia.NestopiaCoreService"
# .exe and .cue also open in DOSBox, Saturn and PC Engine (the shell tells
# them apart by content; the runner only looks at the extension).
$pcsx = "com.anyconsole.core.pcsx/com.anyconsole.core.pcsx.PcsxCoreService"

# Each case: ROM, frames, reference (or empty) and button script.
$cases = @(
    @{ Name = "acid2-dmg"; Core = $mgba; Rom = "$Roms\acid2\dmg-acid2.gb"; Frames = 300; Ref = "$Roms\acid2\reference-dmg.png" },
    @{ Name = "acid2-cgb"; Core = $mgba; Rom = "$Roms\acid2\cgb-acid2.gbc"; Frames = 300; Ref = "$Roms\acid2\reference-cgb.png" },
    # SameBoy: its boot ROM animation runs until around frame 300.
    @{ Name = "sameboy-acid2-dmg"; Needs = "com.anyconsole.core.sameboy"; Core = $sameboy; Rom = "$Roms\acid2\dmg-acid2.gb"; Frames = 500; Ref = "$Roms\acid2\reference-dmg.png" },
    # The acid2 reference has no GBC color correction, which SameBoy turns on by default.
    @{ Name = "sameboy-acid2-cgb"; Needs = "com.anyconsole.core.sameboy"; Core = $sameboy; Rom = "$Roms\acid2\cgb-acid2.gbc"; Frames = 500; Ref = "$Roms\acid2\reference-cgb.png"; Options = "sameboy_color_correction_mode=off" },
    @{ Name = "nestopia-240p"; Needs = "com.anyconsole.core.nestopia"; Core = $nestopia; Rom = "$Roms\nes\240pee.nes"; Frames = 400; Buttons = "200:+A,206:-A"; Dump = "150" },
    # jsmolka/gba-tests: the "All tests passed" screen is the same in all of them. arm
    # and thumb fail the STM-with-base-in-the-list case (tests 522 and 230), which is
    # mGBA's own bug at this commit; they stay out until the core fixes it.
    @{ Name = "gba-bios"; Rom = "$Roms\gba-tests\bios.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "gba-memory"; Rom = "$Roms\gba-tests\memory.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "gba-nes"; Rom = "$Roms\gba-tests\nes.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "gba-sram"; Rom = "$Roms\gba-tests\sram.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "gba-none"; Rom = "$Roms\gba-tests\none.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "testrom-input"; Rom = "$repo\cores\mgba\testrom\build\anyconsole-test.gba"; Frames = 200; Buttons = "60:+A,120:-A,130:+RIGHT,170:-RIGHT"; Dump = "100,180" },
    # NES (FCEUmm). AccuracyCoin: Start runs all pages; FCEUmm passes
    # 84 of 147, so the case only checks that it runs to the results screen.
    @{ Name = "nes-accuracycoin"; Needs = "com.anyconsole.core.fceumm"; Rom = "$Roms\nes\AccuracyCoin.nes"; Frames = 4000; Buttons = "120:+START,126:-START"; Dump = "100" },
    @{ Name = "nes-nova"; Needs = "com.anyconsole.core.fceumm"; Rom = "$Roms\nes\nova.nes"; Frames = 900; Buttons = "300:+START,306:-START,500:+START,506:-START"; Dump = "250" },
    @{ Name = "nes-240p"; Needs = "com.anyconsole.core.fceumm"; Rom = "$Roms\nes\240pee.nes"; Frames = 400; Buttons = "200:+A,206:-A"; Dump = "150" },
    # PS1 (PCSX ReARMed): PSn00bSDK examples built by us (see README).
    @{ Name = "psx-gte"; Needs = "com.anyconsole.core.pcsx"; Core = $pcsx; Rom = "$Roms\psx\gte.exe"; Frames = 600; Dump = "300" },
    # Two-file game: the .cue goes through loadGame and the track through addFile (API 3).
    @{ Name = "psx-cue"; Needs = "com.anyconsole.core.pcsx"; Core = $pcsx; Rom = "$Roms\psx\cdbrowse.cue"; Files = "cdbrowse.bin"; Frames = 400; Dump = "300" },
    @{ Name = "psx-pads"; Needs = "com.anyconsole.core.pcsx"; Core = $pcsx; Rom = "$Roms\psx\pads.exe"; Frames = 300; Buttons = "100:+A,100:+RIGHT,100:+START,200:-A,200:-RIGHT,200:-START"; Dump = "150" },
    # SNES (bsnes): undisbeliever/snes-test-roms.
    @{ Name = "snes-hdma"; Needs = "com.anyconsole.core.bsnes"; Rom = "$Roms\snes\hdma-2100-glitch.sfc"; Frames = 300; Dump = "150" },
    # Our ROM (cores/bsnes/testrom): one band per button. Positional: ICore's A
    # becomes SNES B, B becomes A, X becomes Y, Y becomes X.
    @{ Name = "snes-input"; Needs = "com.anyconsole.core.bsnes"; Rom = "$repo\cores\bsnes\testrom\build\anyconsole-input.sfc"; Frames = 200; Buttons = "60:+A,60:+RIGHT,60:+START,120:-A,120:-RIGHT,120:-START,140:+B,140:+X,140:+Y,140:+L1,140:+R1,140:+SELECT,140:+UP,140:+LEFT"; Dump = "100,180"; SnesExpect = "A,X,Y,L,R,SELECT,UP,LEFT" },
    # Our ROMs that paint the screen with a color that depends on the buttons (see
    # each testrom's build.ps1). Checked on Windows with the cores from the
    # libretro buildbot; Pixels = frame=RRGGBB of the center pixel.
    # PC Engine: ICore's A becomes II, B becomes I; START = Run.
    @{ Name = "pce-input"; Needs = "com.anyconsole.core.pcefast"; Rom = "$repo\cores\pcefast\testrom\build\anyconsole-input.pce"; Frames = 260; Buttons = "60:+A,60:+RIGHT,120:-A,120:-RIGHT,150:+B,150:+UP,150:+START,200:-B,200:-UP,200:-START,230:+LEFT,230:+DOWN,230:+SELECT"; Dump = "50,100,180"; Pixels = "50=000000,100=920049,180=6D0024,259=006D92" },
    # Master System: ICore's A becomes button 1, B becomes button 2.
    @{ Name = "sms-input"; Needs = "com.anyconsole.core.gearsystem"; Rom = "$repo\cores\gearsystem\testrom\build\anyconsole-input.sms"; Frames = 260; Buttons = "60:+A,60:+RIGHT,120:-A,120:-RIGHT,150:+B,150:+UP,200:-B,200:-UP,230:+LEFT,230:+DOWN"; Dump = "50,100,180"; Pixels = "50=000000,100=00AA55,180=5500AA,259=AA5500" },
    # Atari 2600: ICore's A becomes the button. Stella's NTSC palette (gray, light
    # blue, yellow, purple); the tolerance covers version differences.
    @{ Name = "a26-input"; Needs = "com.anyconsole.core.stella"; Rom = "$repo\cores\stella\testrom\build\anyconsole-input.a26"; Frames = 260; Buttons = "60:+A,60:+RIGHT,120:-A,120:-RIGHT,150:+UP,200:-UP,230:+LEFT,230:+DOWN"; Dump = "50,100,180"; Pixels = "50=646463,100=7986FB,180=7B7B15,259=7227A4" },
    # Mega Drive: the console's A, B and C map to ICore's A, B and R1 (BlastEm
    # puts C on RetroPad's R). BlastEm's DAC levels.
    @{ Name = "md-input"; Needs = "com.anyconsole.core.blastem"; Rom = "$repo\cores\blastem\testrom\build\anyconsole-input.md"; Frames = 260; Buttons = "60:+A,60:+RIGHT,120:-A,120:-RIGHT,150:+B,150:+UP,150:+START,200:-B,200:-UP,200:-START,230:+R1,230:+LEFT,230:+DOWN"; Dump = "50,100,180"; Pixels = "50=000000,100=003131,180=315757,259=CE9200" }
)
$adb = Join-Path $env:LOCALAPPDATA "Android\Sdk\platform-tools\adb.exe"
$installed = @(& $adb shell pm list packages com.anyconsole) -replace "^package:", ""

$failed = 0
foreach ($c in $cases) {
    if (-not (Test-Path $c.Rom)) { "PULADO  $($c.Name): falta $($c.Rom)"; continue }
    if ($c.Needs -and $installed -notcontains $c.Needs) { "PULADO  $($c.Name): falta instalar $($c.Needs)"; continue }
    $a = @("-Rom", $c.Rom, "-Frames", "$($c.Frames)", "-Out", "suite-$($c.Name)")
    if ($c.Ref) { $a += @("-Ref", $c.Ref) }
    if ($c.Core) { $a += @("-Core", $c.Core) }
    if ($c.Buttons) { $a += @("-Buttons", $c.Buttons) }
    if ($c.Dump) { $a += @("-Dump", $c.Dump) }
    if ($c.Files) { $a += @("-Files", $c.Files) }
    if ($c.Options) { $a += @("-Options", $c.Options) }
    $out = powershell -ExecutionPolicy Bypass -File $run @a 2>&1
    $text = $out -join "`n"
    $ok = $text -match "INSTRUMENTATION_CODE: -1"
    if ($c.Ref -and $text -notmatch "diferencas_ref=0\b") { $ok = $false }
    if ($ok -and $c.SnesExpect) {
        $png = Join-Path $here "out\suite-$($c.Name)\f*.png"
        $check = powershell -ExecutionPolicy Bypass -File (Join-Path $here "snes-input.ps1") -Png $png -Expect $c.SnesExpect
        if ($LASTEXITCODE) { $ok = $false; $check | Select-Object -Last 1 }
    }
    if ($ok -and $c.Pixels) {
        $check = powershell -ExecutionPolicy Bypass -File (Join-Path $here "pixel-check.ps1") -Dir (Join-Path $here "out\suite-$($c.Name)") -Expect $c.Pixels -Tolerance 24
        if ($LASTEXITCODE) { $ok = $false; $check | Where-Object { $_ -match "FALHOU|FALTA" } }
    }
    $info = (($out | Select-String "^tempo=|diferencas" | Select-Object -First 2 | ForEach-Object { $_.Line }) -join "  ")
    if ($ok) { "ok      $($c.Name)  $info" } else { "FALHOU  $($c.Name)  $info"; $failed++ }
}
"$failed falha(s). Frames em $here\out\suite-*"
exit [int]($failed -gt 0)
