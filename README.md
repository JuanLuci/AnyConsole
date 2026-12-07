# AnyConsole

Shell que junta emuladores open source (cada um num processo/APK separado) em Android e Windows, com configuração automática por aparelho como diferencial.

- [Contexto e decisões](docs/contexto.md)
- [Cores: como funcionam, como instalar e como fazer o seu](docs/cores.md)
- [Plano dos cores que faltam](docs/cores-plano.md)
- [core-api](core-api): contrato de IPC entre shell e cores (MIT)

## Estrutura

| Módulo | O que é | Licença |
|---|---|---|
| `shell` | App Android (`com.anyconsole`; flavor `github` vira `com.anyconsole.github`) | PolyForm Shield |
| `core-api` | Contrato AIDL, `InputChannel` (Kotlin) e `include/anyconsole_ipc.h` (C) | MIT |
| `runtime/ipc` | Crate Rust do canal de input por shared memory; vira `libanyconsole_ipc.so` dentro do `core-api` | MIT |
| `runtime/retro` | Adaptador libretro em Rust; vira `libanyconsole_retro.so` dentro do `libretro-host` | MIT |
| `runtime/winhost` | Windows: processo de core (`anyconsole-corehost.exe`) e harness sem tela (`anyconsole-headless.exe`) | MIT |
| `runtime/testgl` | Core libretro de teste com OpenGL (GL 3.3 core / GLES 3), escrito por nós, pra testar a renderização por hardware | MIT |
| `libretro-host` | Biblioteca Android que transforma um core libretro em plugin (`LibretroCoreService`) | MIT |
| `cores/testpattern` | Core de referência que não emula nada (`com.anyconsole.core.testpattern`) | MIT |
| `cores/mgba` | Plugin GBA/GB/GBC com o core libretro do mGBA (`com.anyconsole.core.mgba`); o `.so` é compilado por `build-core.ps1` | MIT (o mGBA é MPL 2.0) |
| `cores/<core>` | Os outros plugins, um por core libretro, cada um com `build-core.ps1` e um README com licença e commit: `fceumm`, `nestopia` (NES), `bsnes` (SNES), `sameboy` (GB/GBC), `melonds` (DS), `pcsx`, `swanstation` (PS1), `pcefast` (PC Engine), `gearsystem` (SMS/GG), `stella` (2600), `blastem` (Mega Drive), `dosbox` (DOS), `clownmdemu` (Mega CD), `neocd` (Neo Geo CD), `pcfx` (PC-FX), `ngp` (Neo Geo Pocket), `wswan` (WonderSwan), `vb` (Virtual Boy), `handy` (Lynx), `prosystem` (7800), `virtualjaguar` (Jaguar), `gearcoleco` (ColecoVision), `pokemini` (Pokémon mini) | MIT (cada core com a licença dele) |
| `cores/<core>` (grandes) | Plugins de cores grandes, compilados do código-fonte no CI do GitHub (`cores/source-core.ps1`, `.github/workflows/android.yml`): `ppsspp` (PSP), `flycast` (Dreamcast), `mupen64plus` (N64), `dolphin` (GameCube/Wii), `saturn` e `yabasanshiro` (Saturn), `lrps2`, `armsx2` e `play` (PS2), `mame` (arcade) | MIT (cada core com a licença dele) |
| `windows/shell` | Shell do Windows (`anyconsole.exe`) em Rust + [iced](https://github.com/iced-rs/iced): biblioteca, cores, tema e o jogo na mesma janela | PolyForm Shield |
| `windows/cores/mgba` | Script que compila o `mgba_libretro.dll` (x64, MSVC) pro Windows | MIT (o mGBA é MPL 2.0) |

O código dos emuladores não vai neste repositório: cores GPL ficam no próprio fork, que depende do `core-api`; cores libretro são compilados do repositório deles por um script (ex.: `cores/mgba/build-core.ps1`) (os grandes, no CI do GitHub), e não são versionados.

## Compilar e testar

Requisitos: JDK 17+, Android SDK 36 com NDK 28.2 (o `local.properties` aponta pro SDK), Rust com o target `aarch64-linux-android` e o `cargo-ndk`:

```powershell
rustup target add aarch64-linux-android
```

```powershell
cargo install cargo-ndk
```

O Gradle chama o `cargo ndk` sozinho antes de compilar o `core-api`. Testes da crate no PC:

```powershell
cargo test --manifest-path runtime\Cargo.toml
```

Compilar tudo:

```powershell
.\gradlew.bat assembleDebug
```

Instalar no aparelho (depuração USB ligada):

```powershell
.\gradlew.bat :shell:installPlayDebug :cores:testpattern:installDebug
```

Abra o AnyConsole, toque em "AnyConsole Test Pattern" e escolha qualquer arquivo como ROM.

Plugin mGBA (precisa de CMake e Ninja no PATH pro `build-core.ps1`) e a ROM de teste, um homebrew nosso em `cores/mgba/testrom`:

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\build-core.ps1
```

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\testrom\build.ps1
```

```powershell
.\gradlew.bat :cores:mgba:installDebug
```

Sem o seletor de arquivo (só em debug), com uma ROM no armazenamento interno do app:

```powershell
adb push teste.rom /data/local/tmp/teste.rom; adb shell "run-as com.anyconsole mkdir -p files && run-as com.anyconsole cp /data/local/tmp/teste.rom files/"
```

```powershell
adb shell am start -n com.anyconsole/com.anyconsole.shell.GameActivity -d file:///data/user/0/com.anyconsole/files/teste.rom -e com.anyconsole.extra.CORE_PACKAGE com.anyconsole.core.testpattern -e com.anyconsole.extra.CORE_SERVICE com.anyconsole.core.testpattern.TestPatternService
```

## Windows

O shell (`windows/shell`, `anyconsole.exe`) é Rust + iced e segue o mesmo design do Android: trilho com Jogos, Cores e Tema, o jogo em destaque em cima e as fileiras por console embaixo. Cada jogo roda num `anyconsole-corehost.exe` à parte, dentro de um Job Object (nenhum core sobrevive ao shell); o frame chega por shared memory com um evento de frame novo e é desenhado na própria janela. Teclado e controles XInput: setas navegam (a primeira direção depois do mouse cai no botão principal), Enter/Z confirma, Esc/X/Backspace volta, S abre os detalhes do jogo ou edita a paleta, Q/W trocam de tela e F11 (ou Alt+Enter) põe em tela cheia. No jogo, Esc ou Select + Start abre o menu: salvar e carregar estado em 4 slots com miniatura (`%APPDATA%\AnyConsole\states`), trocar de core (quando mais de um abre o jogo), reiniciar e sair. Os detalhes do jogo mostram arquivo, console, core e quando entrou, e deixam escolher o core e remover da biblioteca. Na tela Tema dá pra montar paletas próprias (fundo, cartões, destaque e texto por matiz, saturação, brilho ou hex), com a mesma checagem de leitura do Android e o mesmo formato de arquivo (`theme.json`). Jogos entram pelo botão Adicionar, pelo botão Pasta (procura em todas as subpastas) ou arrastando um arquivo ou uma pasta pra janela; a biblioteca fica em `%APPDATA%\AnyConsole\library.json`. As DLLs de core vão numa pasta `cores` ao lado do `anyconsole.exe` (ou em `%APPDATA%\AnyConsole\cores`).

Wii U, PS3, PS4, PS Vita, Xbox e Xbox 360 rodam no emulador do próprio projeto (Cemu, RPCS3, shadPS4, Vita3K, xemu, Xenia Canary), que o usuário baixa e põe numa pasta `emulators` ao lado do `anyconsole.exe` (ou em `%APPDATA%\AnyConsole\emulators`), solto ou na própria subpasta. O shell acha o `.exe`, abre o jogo nele em tela cheia com os argumentos de linha de comando de cada um (`LAUNCH` em `windows/shell/src/catalog.rs`) e volta quando ele fecha. Firmware, BIOS e configuração ficam no próprio emulador. Extensões que mais de um console usa (`.iso`, `.bin`, `.cue`, `.exe`, `.zip`...) são separadas pelo conteúdo do arquivo.

Pra montar a pasta pronta pra rodar (`anyconsole.exe`, `anyconsole-corehost.exe`, `cores\` com as DLLs achadas nesta máquina e um `LEIAME.txt`) e o zip em `windows\shell\target\dist`:

```powershell
powershell -ExecutionPolicy Bypass -File windows\package.ps1
```

Só o shell:

```powershell
cargo build --release -j 2 --manifest-path windows\shell\Cargo.toml
```

As telas dá pra conferir sem abrir janela: `cargo test --manifest-path windows\shell\Cargo.toml -- --ignored snapshots` grava os PNGs em `windows\shell\target\snapshots`, e `-- --ignored real_core` roda um jogo de verdade (Stella + ROM de teste) pelo mesmo caminho do shell.

Por baixo, o `anyconsole-corehost.exe` carrega uma DLL libretro num processo próprio, recebe o input pelo mesmo canal de shared memory do Android e devolve os frames por outra região de shared memory (`runtime/ipc/src/frame.rs`). O `anyconsole-headless.exe` faz o papel do shell sem abrir janela nem tocar som, pra testar cores sem mexer na tela de ninguém. Protocolo de controle: `runtime/winhost/src/protocol.rs`.

Requisitos: Rust (target `x86_64-pc-windows-msvc`, o padrão) e, pro mGBA, o Visual Studio 2019+ Build Tools com o workload C++ (o script acha o MSVC, o CMake e o Ninja sozinho).

```powershell
cargo build --release -j 2 --manifest-path runtime\Cargo.toml -p anyconsole-winhost
```

```powershell
powershell -ExecutionPolicy Bypass -File windows\cores\mgba\build-core.ps1
```

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\testrom\build.ps1
```

O script do mGBA compila a partir de uma cópia do código em `AnyConsole-deps\mgba-src-win64` (o MSVC não aceita um `#ifdef` dentro de argumento de macro em `src/gba/dma.c`, e a cópia corrige isso sem mexer no checkout que o build Android usa). A DLL sai em `windows\cores\mgba\bin\mgba_libretro.dll` e não é versionada. Ela depende do runtime do Visual C++ (`vcruntime140.dll`), que já vem na maioria dos Windows.

Rodar a ROM de teste sem tela, com o roteiro de input em `cores/mgba/testrom/roteiro-headless.txt` (anda com o quadrado, troca as cores, faz save state ida e volta e compara os frames):

```powershell
runtime\target\release\anyconsole-headless.exe --core windows\cores\mgba\bin\mgba_libretro.dll --rom cores\mgba\testrom\build\anyconsole-test.gba --script cores\mgba\testrom\roteiro-headless.txt --out headless-out
```

Ou direto na linha de comando: aperta B (o A do GBA) do frame 120 ao 180, salva os frames 1, 60 e 150 em PNG e compara o 150 com uma referência:

```powershell
runtime\target\release\anyconsole-headless.exe --core windows\cores\mgba\bin\mgba_libretro.dll --rom teste.gba --frames 200 --press 120:B,180:-B --dump 1,60,150 --expect 150:referencia.png --out headless-out
```

O harness sai com 0 se tudo bateu, 1 se alguma comparação falhou (e grava o frame diferente como `mismatch-<frame>.png`) e 2 em erro. Os botões usam os nomes do AnyConsole, no layout do Android: num GBA, o A do console é o `B` do roteiro e o B é o `A`. Formato completo do roteiro: cabeçalho de `runtime/winhost/src/bin/headless.rs`.

Opções do core (as variáveis libretro, o `ICore.setOption` do Android) vão com `--option chave=valor` (repetível, antes do load) ou `option chave=valor` no roteiro; ex.: `--option mgba_color_correction=GBA`. O log do core aparece no stderr como `[corehost] [core] ...`.

Outros cores dá pra testar com a DLL do buildbot do libretro (`https://buildbot.libretro.com/nightly/windows/x86_64/latest/<core>_libretro.dll.zip`, fora do repositório), com as ROMs de input nossas; ex.: Atari 2600 com o Stella, conferindo a cor do pixel central:

```powershell
runtime\target\release\anyconsole-headless.exe --core stella_libretro.dll --rom cores\stella\testrom\build\anyconsole-input.a26 --press 60:A+RIGHT,120:-* --dump 100 --frames 130 --out headless-out
```

```powershell
powershell -ExecutionPolicy Bypass -File tools\headless\pixel-check.ps1 -Dir headless-out -Expect 100=7986FB -Tolerance 24
```

Core que escreve no stdout (o Stella faz `printf`) não atrapalha: o corehost guarda o stdout original pro protocolo e manda o resto pro stderr.

### Cores com OpenGL

Core que pede renderização por hardware (`SET_HW_RENDER` com OpenGL ou OpenGL core profile) desenha num contexto WGL de uma janela escondida, que nunca aparece; o corehost lê o frame de volta pra mesma região de frames, então pro shell é igual a um core de software. O `load` responde `render=opengl`. Detalhes em `runtime/winhost/src/hw.rs`.

O teste usa o nosso core de teste (`runtime/testgl`), que desenha faixas por botão, um quadrado de orientação e um triângulo que anda, e compara com as referências em `runtime/testgl/teste` (qualquer arquivo serve de jogo; o core ignora o conteúdo):

```powershell
cargo build --release -j 2 --manifest-path runtime\Cargo.toml -p anyconsole-winhost -p anyconsole-testgl
```

```powershell
runtime\target\release\anyconsole-headless.exe --core runtime\target\release\anyconsole_testgl.dll --rom runtime\testgl\teste\jogo.testgl --script runtime\testgl\teste\roteiro-headless.txt --out headless-out\testgl
```

Os vértices do triângulo ficam em pixels inteiros e nenhuma aresta passa por centro de pixel, então as referências não devem depender da GPU (só foram conferidas numa Radeon integrada da AMD).

O corehost também roda sozinho, falando o protocolo de linhas no stdin/stdout (`option`, `load`, `resume`, `pause`, `step`, `save-state`, `load-state`, `save-sram`, `reset`, `status`, `quit`). Com áudio, ele toca por WASAPI e o áudio dita o ritmo; com `--no-audio`, o ritmo vem de um timer no fps do core. `anyconsole-corehost.exe --audio-probe` testa a inicialização do WASAPI sem tocar nada.

## Licenças

O shell usa a PolyForm Shield (arquivo LICENSE da raiz ainda a adicionar). `core-api`, `runtime/*`, `libretro-host` e os módulos em `cores/` e `windows/` são MIT. Os emuladores mantêm a licença deles (o mGBA é MPL 2.0, ver `cores/mgba/README.md`).
