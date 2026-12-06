# SPDX-License-Identifier: MIT
# Bateria de regressão no celular, sem tela e sem som. Usa as ROMs de teste
# livres baixadas em AnyConsole-deps\roms (não versionadas: ver README) e a
# ROM de teste nossa. Sai com código 1 se algum caso falhar.
#
#   powershell -ExecutionPolicy Bypass -File tools\headless\suite-android.ps1
param([string]$Roms = "C:\workspace\AnyConsole-deps\roms")
$ErrorActionPreference = "Continue"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = Split-Path -Parent (Split-Path -Parent $here)
$run = Join-Path $here "run-android.ps1"

# Core fixo ("pacote/serviço") pros consoles com mais de um core instalado;
# sem Core, vale o primeiro que abre a extensão, como na biblioteca.
$mgba = "com.anyconsole.core.mgba/com.anyconsole.core.mgba.MgbaCoreService"
$sameboy = "com.anyconsole.core.sameboy/com.anyconsole.core.sameboy.SameBoyCoreService"
$nestopia = "com.anyconsole.core.nestopia/com.anyconsole.core.nestopia.NestopiaCoreService"
# .exe e .cue também abrem no DOSBox, no Saturn e no PC Engine (o shell
# separa pelo conteúdo; o runner só olha a extensão).
$pcsx = "com.anyconsole.core.pcsx/com.anyconsole.core.pcsx.PcsxCoreService"

# Cada caso: ROM, frames, referência (ou vazio) e roteiro de botões.
$cases = @(
    @{ Name = "acid2-dmg"; Core = $mgba; Rom = "$Roms\acid2\dmg-acid2.gb"; Frames = 300; Ref = "$Roms\acid2\reference-dmg.png" },
    @{ Name = "acid2-cgb"; Core = $mgba; Rom = "$Roms\acid2\cgb-acid2.gbc"; Frames = 300; Ref = "$Roms\acid2\reference-cgb.png" },
    # SameBoy: a animação da boot ROM dele vai até perto do frame 300.
    @{ Name = "sameboy-acid2-dmg"; Needs = "com.anyconsole.core.sameboy"; Core = $sameboy; Rom = "$Roms\acid2\dmg-acid2.gb"; Frames = 500; Ref = "$Roms\acid2\reference-dmg.png" },
    # A referência do acid2 é sem a correção de cor do GBC, que o SameBoy liga por padrão.
    @{ Name = "sameboy-acid2-cgb"; Needs = "com.anyconsole.core.sameboy"; Core = $sameboy; Rom = "$Roms\acid2\cgb-acid2.gbc"; Frames = 500; Ref = "$Roms\acid2\reference-cgb.png"; Options = "sameboy_color_correction_mode=off" },
    @{ Name = "nestopia-240p"; Needs = "com.anyconsole.core.nestopia"; Core = $nestopia; Rom = "$Roms\nes\240pee.nes"; Frames = 400; Buttons = "200:+A,206:-A"; Dump = "150" },
    # jsmolka/gba-tests: a tela "All tests passed" é igual em todos. arm e thumb
    # falham no caso de STM com a base na lista (testes 522 e 230), que é do
    # próprio mGBA nesse commit; ficam de fora até o core corrigir.
    @{ Name = "gba-bios"; Rom = "$Roms\gba-tests\bios.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "gba-memory"; Rom = "$Roms\gba-tests\memory.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "gba-nes"; Rom = "$Roms\gba-tests\nes.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "gba-sram"; Rom = "$Roms\gba-tests\sram.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "gba-none"; Rom = "$Roms\gba-tests\none.gba"; Frames = 180; Ref = "$here\refs\gba-tests-passed.png" },
    @{ Name = "testrom-input"; Rom = "$repo\cores\mgba\testrom\build\anyconsole-test.gba"; Frames = 200; Buttons = "60:+A,120:-A,130:+RIGHT,170:-RIGHT"; Dump = "100,180" },
    # NES (FCEUmm). AccuracyCoin: Start roda todas as páginas; o FCEUmm passa
    # em 84 de 147, então o caso só confere que roda até a tela de resultado.
    @{ Name = "nes-accuracycoin"; Needs = "com.anyconsole.core.fceumm"; Rom = "$Roms\nes\AccuracyCoin.nes"; Frames = 4000; Buttons = "120:+START,126:-START"; Dump = "100" },
    @{ Name = "nes-nova"; Needs = "com.anyconsole.core.fceumm"; Rom = "$Roms\nes\nova.nes"; Frames = 900; Buttons = "300:+START,306:-START,500:+START,506:-START"; Dump = "250" },
    @{ Name = "nes-240p"; Needs = "com.anyconsole.core.fceumm"; Rom = "$Roms\nes\240pee.nes"; Frames = 400; Buttons = "200:+A,206:-A"; Dump = "150" },
    # PS1 (PCSX ReARMed): exemplos do PSn00bSDK compilados por nós (ver README).
    @{ Name = "psx-gte"; Needs = "com.anyconsole.core.pcsx"; Core = $pcsx; Rom = "$Roms\psx\gte.exe"; Frames = 600; Dump = "300" },
    # Jogo de dois arquivos: o .cue vai pelo loadGame e a trilha por addFile (API 3).
    @{ Name = "psx-cue"; Needs = "com.anyconsole.core.pcsx"; Core = $pcsx; Rom = "$Roms\psx\cdbrowse.cue"; Files = "cdbrowse.bin"; Frames = 400; Dump = "300" },
    @{ Name = "psx-pads"; Needs = "com.anyconsole.core.pcsx"; Core = $pcsx; Rom = "$Roms\psx\pads.exe"; Frames = 300; Buttons = "100:+A,100:+RIGHT,100:+START,200:-A,200:-RIGHT,200:-START"; Dump = "150" },
    # SNES (bsnes): undisbeliever/snes-test-roms.
    @{ Name = "snes-hdma"; Needs = "com.anyconsole.core.bsnes"; Rom = "$Roms\snes\hdma-2100-glitch.sfc"; Frames = 300; Dump = "150" },
    # ROM nossa (cores/bsnes/testrom): uma faixa por botão. Posicional: A do
    # ICore vira B do SNES, B vira A, X vira Y, Y vira X.
    @{ Name = "snes-input"; Needs = "com.anyconsole.core.bsnes"; Rom = "$repo\cores\bsnes\testrom\build\anyconsole-input.sfc"; Frames = 200; Buttons = "60:+A,60:+RIGHT,60:+START,120:-A,120:-RIGHT,120:-START,140:+B,140:+X,140:+Y,140:+L1,140:+R1,140:+SELECT,140:+UP,140:+LEFT"; Dump = "100,180"; SnesExpect = "A,X,Y,L,R,SELECT,UP,LEFT" },
    # ROMs nossas que pintam a tela com uma cor que depende dos botões (ver o
    # build.ps1 de cada testrom). Conferidas no Windows com os cores do
    # buildbot do libretro; Pixels = frame=RRGGBB do pixel central.
    # PC Engine: A do ICore vira II, B vira I; START = Run.
    @{ Name = "pce-input"; Needs = "com.anyconsole.core.pcefast"; Rom = "$repo\cores\pcefast\testrom\build\anyconsole-input.pce"; Frames = 260; Buttons = "60:+A,60:+RIGHT,120:-A,120:-RIGHT,150:+B,150:+UP,150:+START,200:-B,200:-UP,200:-START,230:+LEFT,230:+DOWN,230:+SELECT"; Dump = "50,100,180"; Pixels = "50=000000,100=920049,180=6D0024,259=006D92" },
    # Master System: A do ICore vira o botão 1, B o botão 2.
    @{ Name = "sms-input"; Needs = "com.anyconsole.core.gearsystem"; Rom = "$repo\cores\gearsystem\testrom\build\anyconsole-input.sms"; Frames = 260; Buttons = "60:+A,60:+RIGHT,120:-A,120:-RIGHT,150:+B,150:+UP,200:-B,200:-UP,230:+LEFT,230:+DOWN"; Dump = "50,100,180"; Pixels = "50=000000,100=00AA55,180=5500AA,259=AA5500" },
    # Atari 2600: A do ICore vira o botão. Paleta NTSC do Stella (cinza, azul
    # claro, amarelo, roxo); a tolerância cobre diferenças de versão.
    @{ Name = "a26-input"; Needs = "com.anyconsole.core.stella"; Rom = "$repo\cores\stella\testrom\build\anyconsole-input.a26"; Frames = 260; Buttons = "60:+A,60:+RIGHT,120:-A,120:-RIGHT,150:+UP,200:-UP,230:+LEFT,230:+DOWN"; Dump = "50,100,180"; Pixels = "50=646463,100=7986FB,180=7B7B15,259=7227A4" },
    # Mega Drive: A, B e C do console ficam no A, B e R1 do ICore (o BlastEm
    # põe o C no R do RetroPad). Níveis do DAC do BlastEm.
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
