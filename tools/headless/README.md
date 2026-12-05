# Testes sem tela

Rodam jogos de verdade nos cores, sem abrir nada na tela e sem som, e salvam
frames em PNG. Servem pra testar automaticamente (e pra testar sem pegar o
celular de ninguém).

## Android

O build **debug** do shell traz uma instrumentação, `HeadlessRunner`
(`shell/src/debug/.../HeadlessRunner.kt`). Ela faz o papel do shell:
- acha o core pela extensão, como a biblioteca faz;
- conecta no core, liga `anyconsole.audio=off` e `anyconsole.capture=on`;
- põe um `ImageReader` no lugar da tela;
- aplica um roteiro de botões e salva os frames pedidos.

Funciona com o celular bloqueado, e por padrão roda o mais rápido possível
(de 500 a 2000 fps no mGBA num Snapdragon 8 Gen 2).

Pelo PC:

```powershell
powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 -Rom C:\roms\jogo.gba -Frames 600 -Buttons "60:+A,120:-A" -Dump "59,119" -Out jogo
```

Os PNGs vão pra `tools/headless/out/<Out>/`.

- `-Buttons`: roteiro de botões com os nomes do `ICore` (A, B, X, Y, UP, DOWN,
  LEFT, RIGHT, L1, R1, L2, R2, L3, R3, START, SELECT; layout Android, A
  embaixo). Num core libretro, o A do ICore vira o B do RetroPad.
- `-Ref`: compara o último frame com um PNG (tolerância de 8 por canal).
- `-Options "chave=valor|..."`: opções do core.
- `-Throttle`: roda em velocidade real.
- `-Files "a.bin,b.bin"`: outros arquivos do jogo (trilhas de um `.cue`, discos
  de um `.m3u`), da pasta da ROM, entregues por `ICore.addFile` (API 3).

Bateria de regressão:

```powershell
powershell -ExecutionPolicy Bypass -File tools\headless\suite-android.ps1
```

Casos de cores que não estão instalados no aparelho são pulados.

`contact-sheet.ps1` junta o último frame de várias saídas numa imagem só.

ROMs de input nossas (`cores/*/testrom/build.ps1`, escritas à mão sem
assembler) pintam a tela conforme os botões, pra conferir o mapeamento de
cada core sem olhar: `snes-input.ps1` lê as faixas da ROM de SNES e
`pixel-check.ps1 -Dir <saída> -Expect "100=00AA55,..."` confere a cor do
pixel central dos frames das outras (PC Engine, Master System, Atari 2600,
Mega Drive).
Os dois aceitam tanto a saída do Android (`f00100.png`) quanto a do Windows
(`frame-000100.png`).

### Testar um core sem instalar o plugin

Instalar um pacote novo pede confirmação na tela do aparelho. Pra testar um
core novo antes disso, dá pra carregá-lo dentro de um plugin libretro já
instalado em build debug (o do mGBA, por exemplo):

```powershell
adb push libretro.so /data/local/tmp/libnovo.so
adb shell "run-as com.anyconsole.core.mgba mkdir -p files/cores && run-as com.anyconsole.core.mgba cp /data/local/tmp/libnovo.so files/cores/"
powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 -Rom jogo.nes -Core com.anyconsole.core.mgba -Options "anyconsole.debug.core=/data/user/0/com.anyconsole.core.mgba/files/cores/libnovo.so"
```

O plugin só aceita `anyconsole.debug.core` se for debuggable e o arquivo
estiver dentro dos arquivos dele.

### Core de teste com GLES (ainda não rodado num aparelho)

O `runtime/testgl` (core nosso, pede GLES 3 no Android) entra do mesmo jeito.
O frame 100 (o 101º) mostra o triângulo de volta à posição inicial e nenhum
botão apertado, igual a `runtime/testgl/teste/ref-001.png`:

```powershell
cargo ndk --target arm64-v8a --platform 29 build --release -p anyconsole-testgl --manifest-path runtime\Cargo.toml
adb push runtime\target\aarch64-linux-android\release\libanyconsole_testgl.so /data/local/tmp/libtestgl.so
adb shell "run-as com.anyconsole.core.mgba mkdir -p files/cores && run-as com.anyconsole.core.mgba cp /data/local/tmp/libtestgl.so files/cores/"
powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 -Rom runtime\testgl\teste\jogo.testgl -Core com.anyconsole.core.mgba -Frames 101 -Ref runtime\testgl\teste\ref-001.png -Options "anyconsole.debug.core=/data/user/0/com.anyconsole.core.mgba/files/cores/libtestgl.so" -Out testgl
```

## Windows

`anyconsole-headless.exe` (em `runtime/winhost`) faz o mesmo no PC, sem
janela e sem som. Ver a seção Windows do README da raiz, que também tem o
roteiro do core de teste com OpenGL (`runtime/testgl/teste`).

## ROMs de teste

Nenhuma ROM de terceiros vai pro repositório. A suíte procura em
`..\AnyConsole-deps\roms`:

| Pasta | Origem | Licença |
|---|---|---|
| `gba-tests` | <https://github.com/jsmolka/gba-tests> (os `.gba` da raiz de cada pasta) | MIT |
| `acid2` | `dmg-acid2.gb` e `cgb-acid2.gbc` das releases de <https://github.com/mattcurrie/dmg-acid2> e <https://github.com/mattcurrie/cgb-acid2>, mais `img/reference-dmg.png` / `img/reference.png` (renomeado `reference-cgb.png`) | MIT |
| `ucity` | `ucity.gbc` da release v1.3 de <https://github.com/AntonioND/ucity> | GPL-3.0 |
| `nes` | `AccuracyCoin.nes` de <https://github.com/100thCoin/AccuracyCoin>; `nova.nes` (Nova the Squirrel) de <https://github.com/NovaSquirrel/NovaTheSquirrel>; `240pee.nes` da release de <https://github.com/pinobatch/240p-test-mini> | MIT / GPL-3.0 / GPL-2.0 |
| `psx` | exemplos do [PSn00bSDK](https://github.com/Lameguy64/PSn00bSDK) v0.24 compilados por nós (`balls`, `billboard`, `gte`, `n00bdemo`, `pads`, `hello`): baixe a release win32, rode o CMake (3.21+) em `share/psn00bsdk/examples` com o toolchain `lib/libpsn00b/cmake/sdk.cmake` | MPL-2.0 |
| `snes` | release 20210217 de <https://github.com/undisbeliever/snes-test-roms> | MIT |
| `nds` | `hbmenu/nds/argvTest.nds` do zip da release v0.11.0 de <https://github.com/devkitPro/nds-hb-menu> (escreve "No arguments!" na tela de baixo) | GPL-2.0 |
| `dos` | `fill.com`, nosso: 21 bytes que põem o VGA no modo 13h, enchem a tela com a cor 0x28 (vermelho na paleta padrão) e ficam em loop. Hex: `b8 13 00 cd 10 b8 00 a0 8e c0 31 ff b0 28 b9 00 fa f3 aa eb fe` | MIT |

`refs/gba-tests-passed.png` é a tela "All tests passed" capturada por nós.

Resultados conhecidos com o mGBA (commit `1cf9aba`):
- `arm.gba` e `thumb.gba` falham nos testes 522 e 230 (STM com o registrador base na lista);
- `flash64.gba` falha no teste 001;
- `unsafe.gba` testa comportamento indefinido e falha no 002.

São do core, não do adaptador.
