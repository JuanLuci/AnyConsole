# Plano dos cores que faltam

Estado em 07/12/2026. Temos 23 plugins de core (fora o `testpattern`): NES (FCEUmm, Nestopia), SNES (bsnes),
Game Boy (SameBoy), GBA (mGBA), DS (melonDS), N64 (Mupen64Plus-Next),
GameCube/Wii (Dolphin), Master System/Game Gear (Gearsystem), Mega Drive
(BlastEm), Saturn (Beetle Saturn, Yaba Sanshiro), Dreamcast (Flycast), PS1
(PCSX-ReARMed, SwanStation), PS2 (LRPS2, Play!, ARMSX2), PSP (PPSSPP), arcade
(MAME), Atari 2600 (Stella), PC Engine (Beetle PCE Fast) e DOS (DOSBox Pure).

Como um core entra no app está em [`cores.md`](cores.md). Regra de licença:
nada não comercial (Snes9x, Genesis Plus GX, PicoDrive, FinalBurn Neo,
DuckStation), porque o AnyConsole é comercial.

## 1. Retrô com core libretro livre (fácil: horas)

Feito em 07/12/2026 (falta rodar no aparelho): Mega CD, Neo Geo CD, PC-FX,
Neo Geo Pocket, WonderSwan, Virtual Boy, Lynx, 7800, Jaguar, ColecoVision e
Pokémon mini. O `.cue` agora é reconhecido pelo conteúdo da trilha de dados
(`CoreMatch.sniffCueData`), o que separa Mega CD, Saturn, PC-FX, PC Engine CD,
Neo Geo CD e PlayStation. Ficaram o Intellivision (precisa do teclado
numérico do controle na tela) e os computadores.

Cada um é um plugin de 9 linhas de Kotlin, um manifesto e um
`build-core.ps1` que chama o `source-core.ps1`. Dá pra fazer todos num dia,
num CI só. Licenças a conferir no repositório antes de fixar o commit.

| Console | Core | Licença (conferir) | Observação |
|---|---|---|---|
| Mega CD | clownmdemu | AGPL-3.0 | Única opção livre que roda Mega CD; também faz Mega Drive |
| Neo Geo Pocket / Color | Beetle NGP | GPL-2.0 | |
| WonderSwan / Color | Beetle Cygne | GPL-2.0 | |
| Virtual Boy | Beetle VB | GPL-2.0 | Precisa de modo de exibição lado a lado ou anáglifo |
| Atari Lynx | Handy | zlib | Precisa da BIOS `lynxboot.img` |
| Atari 7800 | ProSystem | GPL-2.0 | |
| Atari Jaguar | Virtual Jaguar | GPL-3.0 | Compatibilidade média |
| PC-FX | Beetle PC-FX | GPL-2.0 | BIOS |
| Neo Geo CD | NeoCD | LGPL-3.0 | BIOS |
| ColecoVision | Gearcoleco | GPL-3.0 | BIOS |
| Intellivision | FreeIntv | GPL-3.0 | BIOS |
| Pokémon mini | PokeMini | GPL-3.0 | |
| Commodore 64 | VICE (x64) | GPL-2.0 | Precisa de teclado virtual |
| Amiga | PUAE | GPL-2.0 | Kickstart do usuário; teclado e mouse |
| MSX | blueMSX | Licença própria | Conferir: a do blueMSX pode proibir uso comercial |

Sem alternativa livre hoje: **32X** (só o PicoDrive, não comercial).

Antes de começar: os computadores (C64, Amiga, MSX, DOS) pedem teclado na
tela e mouse, que o shell ainda não tem. Os consoles da tabela entram antes.

## 2. Standalone que já tem core libretro (médio: um ou dois dias)



O ARMSX2 entrou por esse caminho (07/12/2026, `cores/armsx2`).

## 3. Standalone só com app Android (difícil: dias cada)

Sem core libretro: precisa de um adaptador que implemente o `ICore`. Dois
caminhos:

- **Adaptador pela camada JNI do app** (mais rápido): o plugin leva o `.so`
  do emulador e a classe Java/Kotlin com os métodos `native` (mesmo pacote e
  nome do app original, porque o símbolo JNI depende disso). O serviço
  repassa `loadGame`, `setSurface` e o controle pra essa camada. Cada
  atualização do emulador pode quebrar o adaptador.
- **Escrever um core libretro pro emulador** (mais trabalho, mais
  reaproveitamento): o mesmo core serve no Android e no Windows (o
  `corehost` carrega DLL libretro) e pode ir pro projeto original, como o
  ARMSX2 fez. Precisa do Vulkan pela negociação de contexto, que o adaptador
  já tem (`runtime/retro/src/hwvk.rs`).

| Console | Emulador | Licença | Situação no Android | Caminho sugerido |
|---|---|---|---|---|
| PS Vita | Vita3K | GPL-2.0 | Oficial, maduro | Libretro: o app Android é SDL (`Emulator extends SDLActivity`), e o SDL no Android depende da Activity dele, então repassar pela JNI não serve |
| PS3 | RPCS3 pelo ARMSX3 | GPL-2.0 | Fork Android da equipe do ARMSX2, ativo | JNI primeiro; propor um core libretro a eles depois, como fizeram no ARMSX2 |
| Wii U | Cemu (fork Android SSimco/Cemu) | MPL-2.0 | Experimental | JNI |

A ordem sugerida é Vita3K, ARMSX3 e Cemu: do mais maduro ao menos maduro, e
nenhum é Nintendo moderno, exceto o Wii U, que o `contexto.md` não proíbe.

## 4. Sem port Android (fora por enquanto)

- **PS4, shadPS4** (GPL-2.0): nada de Android no repositório oficial.
- **Xbox, xemu**: nada de Android no repositório oficial.
- **Xbox 360, Xenia**: só forks Android experimentais (aX360e, XenDroid, X360
  Mobile), alguns fechados. Reavaliar quando algum tiver código aberto e
  estável.
- **PC Windows, Winlator / Box64 + Wine**: é um sistema inteiro, não um core.
  Fica pra depois de todo o resto.

## Do lado do app

- **Importar pacote de core na versão do GitHub**: hoje ela só instala do
  catálogo oficial. Falta aceitar um `.zip` de terceiro (do seletor de
  arquivos ou de outro catálogo), com aviso de que o código não é nosso.
- **Versão da Play**: plugins de terceiros já funcionam (o shell acha
  qualquer APK com a action `com.anyconsole.CORE`). Falta mostrar no app de
  onde veio cada core e a licença dele.
