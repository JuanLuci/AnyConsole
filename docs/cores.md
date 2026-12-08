# Cores: como funcionam, como instalar e como fazer o seu

Um **core** é o emulador de um console. No AnyConsole o core nunca roda
dentro do app: no Android ele roda em outro processo e conversa com o app
(o *shell*) só por um contrato pequeno, o [`ICore`](../core-api/src/main/aidl/com/anyconsole/core/ICore.aidl).
Por isso dá pra trocar, acrescentar e escrever cores sem mexer no app.

## Os dois jeitos de um core chegar no aparelho

| | Plugin APK | Pacote de core (`.zip`) |
|---|---|---|
| O que é | Um app Android só com o core (sem ícone na gaveta) | Um `.zip` com o `.so` do core, `core.json` e arquivos de sistema |
| Onde roda | No processo do próprio plugin | No processo `:core` do shell (`RuntimeCoreService`) |
| Versão da Play Store | **Sim** | Não |
| Versão do GitHub | Sim | Sim (baixa do catálogo) |
| Quem pode fazer | Qualquer pessoa, com qualquer assinatura | Por enquanto só o catálogo oficial |

### E um terceiro: app externo (lançador)

Alguns consoles a gente não roda, mas outro app roda e aceita receber o jogo
de um frontend. Para esses, o AnyConsole só lança o app de fora, como o
ES-DE e o Daijisho fazem
([`ExternalApps`](../shell/src/main/java/com/anyconsole/shell/ExternalApps.kt)).
O app aparece em Cores como "Abre no app dele", e os jogos dele entram na
biblioteca normalmente. Ao jogar, o jogo roda na tela do outro app: sem o
menu do jogo, sem save states e sem o controle na tela do AnyConsole. Os
saves também ficam com ele e não entram no backup.







### Por que a versão da Play Store só aceita plugin APK

A política da Play proíbe um app da loja de baixar ou carregar código
executável (`.so`, `.dex`) que não veio da própria loja. O pacote `.zip` é
exatamente isso: o shell carregaria um `.so` de fora. O plugin APK não é: ele
é **outro app**, instalado pelo instalador do Android, e o shell só conversa
com ele por binder, como um app conversa com um teclado ou um serviço de
acessibilidade instalados à parte.

Então, na versão da Play:

- O shell acha sozinho todo plugin instalado no aparelho, venha de onde vier
  (Play, GitHub, F-Droid, `adb install`), pela action `com.anyconsole.CORE`.
  Não precisa ser assinado por nós: a checagem é do lado do core, que só
  atende os pacotes do shell ([`CallerCheck`](../core-api/src/main/java/com/anyconsole/core/CallerCheck.kt)).
- O shell não baixa nem instala APK nenhum (isso também pede a permissão
  `REQUEST_INSTALL_PACKAGES`, que a Play só libera pra loja de apps). Quem
  instala é o usuário, pelo navegador ou gerenciador de arquivos.
- O shell não pode mandar o usuário "baixar a versão completa fora da loja".
  Linkar o código-fonte de um core GPL pode e é obrigatório.

No Brasil, desde 30/09/2026, o Android exige que APK instalado fora da loja
venha de um desenvolvedor verificado (Android Developer Verification). Quem distribuir um
plugin precisa registrar o pacote na conta verificada dele. `adb install`
continua liberado pra testes.

### Licenças

- O contrato (`core-api`) e o adaptador libretro (`libretro-host`,
  `runtime/retro`, `runtime/ipc`) são **MIT**: dá pra usar num plugin de
  qualquer licença. O adaptador inclui o rcheevos (RetroAchievements, MIT,
  em `runtime/retro/rcheevos`, versão 12.5.0).
- O plugin herda a licença do emulador que ele empacota (GPL, por exemplo).
  Como o core roda em outro processo e só fala pelo contrato, o shell não vira
  obra derivada dele.
- Isso **não** contorna licença não comercial (Snes9x, Genesis Plus GX,
  PicoDrive, FinalBurn Neo) nem CC BY-NC-ND (DuckStation). Essas valem pra
  quem distribui o core, e o AnyConsole é um produto comercial. Por isso não
  publicamos esses cores. Um terceiro que publique um plugin desses responde
  pela licença dele.

## Fazer um core libretro (o caminho fácil)

Todo core libretro já funciona pelo adaptador comum. Um plugin novo é um
módulo com quatro arquivos. O jeito mais fácil é copiar um plugin pequeno,
como o [`cores/mgba`](../cores/mgba).

### 1. O serviço

```kotlin
// cores/meucore/src/main/java/com/anyconsole/core/meucore/MeuCoreService.kt
package com.anyconsole.core.meucore

import com.anyconsole.retro.LibretroCoreService

class MeuCoreService : LibretroCoreService() {
    override val coreLibrary = "libmeucore_libretro.so"
}
```

O `LibretroCoreService` faz o resto: carrega o `.so`, cria o Vulkan ou o
GLES que o core pedir, desenha na tela, toca o áudio, lê o controle, salva
estado e SRAM, e passa as opções do core pro menu do app. Pontos que dá pra
sobrescrever:

- `hasSystemAssets = true`: copia `src/main/assets/system/` pra pasta de
  sistema do core antes do primeiro jogo (shaders, tabelas, fontes do
  emulador; **nunca BIOS**).
- `prepareSystem()`: checar algo antes do jogo, como uma BIOS obrigatória,
  e falhar com uma mensagem que o usuário entenda (veja o
  [`Lrps2CoreService`](../cores/lrps2/src/main/java/com/anyconsole/core/lrps2/Lrps2CoreService.kt)).
- `defaultOptions` e `environment`: opções do core e variáveis de ambiente
  com valor nosso (ou pelo manifesto, abaixo).

### 2. O manifesto

```xml
<application android:label="AnyConsole Meu Core">
    <service
        android:name=".MeuCoreService"
        android:exported="true"
        tools:ignore="ExportedService">
        <intent-filter>
            <action android:name="com.anyconsole.CORE" />
        </intent-filter>
        <!-- Console, com o mesmo id dos outros cores (gba, snes, ps2, arcade...). -->
        <meta-data android:name="com.anyconsole.core.CONSOLE" android:value="gba" />
        <!-- Extensões que o core abre, sem ponto. -->
        <meta-data android:name="com.anyconsole.core.EXTENSIONS" android:value="gba,agb" />
        <!-- Opcional: opções libretro com valor nosso, "chave=valor;chave=valor". -->
        <meta-data android:name="com.anyconsole.core.OPTIONS" android:value="meucore_turbo=enabled" />
        <!-- Opcional: variáveis de ambiente; $saves e $system viram as pastas do core. -->
        <meta-data android:name="com.anyconsole.core.ENV" android:value="MEUCORE_HOME=$system" />
    </service>
</application>
```

Sem `<activity>` LAUNCHER: o plugin não aparece na gaveta, só dentro do
AnyConsole.

### 3. O Gradle

O `build.gradle.kts` é o de qualquer plugin (copie o do `cores/mgba`):
`applicationId` próprio, `abiFilters += "arm64-v8a"` e
`implementation(project(":libretro-host"))`. Inclua o módulo no
`settings.gradle.kts`.

O `libretro-host` compila o adaptador em Rust (`runtime/retro`) com o
`cargo-ndk`. Pra compilar fora do nosso CI: Rust estável com o alvo
`aarch64-linux-android`, `cargo install cargo-ndk` e o NDK 28.2.

### 4. O `.so` do core

Fica em `src/main/jniLibs/arm64-v8a/` e não vai pro git: sai de um
`build-core.ps1` do plugin, que compila o core do código-fonte num commit
fixo e copia o resultado. Os nossos seguem dois modelos:

- Core com CMake ou ndk-build simples: chama o
  [`cores/source-core.ps1`](../cores/source-core.ps1) (veja o
  [`cores/ppsspp/build-core.ps1`](../cores/ppsspp/build-core.ps1)).
- Core com build próprio: script inteiro, como o
  [`cores/mame/build-core.ps1`](../cores/mame/build-core.ps1) e o
  [`cores/armsx2/build-core.ps1`](../cores/armsx2/build-core.ps1).

Core grande compila no CI do GitHub (`.github/workflows/android.yml`, uma
linha na matriz `core`), não no PC.

Pra testar um `.so` novo sem instalar outro APK, um plugin debuggable aceita
a opção `anyconsole.debug.core` com o caminho de outro `.so` nos arquivos
dele (ver [`tools/headless/README.md`](../tools/headless/README.md)). O
`tools/headless` roda o core sem tela e salva frames em PNG.

### O que o core libretro precisa suportar

- `arm64-v8a`, Android 10 (API 29) ou mais novo.
- Vídeo por software (qualquer formato de pixel), GLES 2/3 ou Vulkan pela
  interface de negociação de contexto (`SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE`).
  OpenGL de desktop não existe no Android.
- Jogos que o core abre por caminho (`need_fullpath`) funcionam: o adaptador
  entrega um caminho pro arquivo que o shell abriu. Arquivos extras do jogo
  (trilhas de `.cue`, `.m3u`) chegam na mesma pasta.

### Pacote pra versão do GitHub

O mesmo plugin vira pacote `.zip` com
`pwsh tools/package-cores.ps1 -Only meucore`: ele lê console, extensões,
`OPTIONS` e `ENV` do manifesto e junta o `.so`, o `system/` e o README. Hoje
a versão do GitHub só instala pacotes do catálogo oficial; importar um
pacote de terceiro ainda não existe.

## Fazer um core que não é libretro



1. `bindService` no serviço do plugin. Um processo por sessão: quando o
   shell solta o serviço, o core deve encerrar o processo (o
   `LibretroCoreService` chama `Process.killProcess` no `onDestroy`).
2. `getApiVersion()`. O shell recusa versão maior que a dele.
3. `setOption(chave, valor)` várias vezes: `anyconsole.rom_name`, as
   `anyconsole.*` de áudio, escala e filtro, e as opções do core salvas pelo
   usuário. Chave desconhecida é ignorada.
4. `addFile(nome, fd)` pra cada arquivo extra do jogo.
5. `loadGame(fd)`. O descritor é do core, que deve fechá-lo.
6. `setInputChannel(fd)`: memória compartilhada só de leitura com o estado
   dos controles, sem uma chamada binder por evento. Kotlin:
   [`InputChannel.open`](../core-api/src/main/java/com/anyconsole/core/InputChannel.kt),
   `poll(porta)` uma vez por frame, depois `buttons` (máscara
   `ICore.BUTTON_*`) e `axis(i)`. C: [`anyconsole_ipc.h`](../core-api/include/anyconsole_ipc.h).
7. `setSurface(surface)`: o core desenha direto nela (EGL, Vulkan ou
   `ANativeWindow`). Chega `null` quando a tela some (app em segundo plano,
   menu); o core para de desenhar e solta a anterior.
8. Durante o jogo: `saveStateTo`/`loadStateFrom` (por arquivo, sem limite de
   tamanho), `reset()`, `getOptions()` (JSON pro menu do app), mais
   `setOption` e, a cada segundo com o contador de FPS ligado, `getStats()`
   (frames emulados, frames novos na tela, a taxa nativa do console e, se o
   core mede, `work_ns`/`work_max_ns`: o tempo de emular e desenhar, sem a
   espera do ritmo, somado e o pior desde a leitura anterior). Com a
   vibração ligada, o shell pergunta `getRumble(0)` umas 25 vezes por
   segundo; o core que não vibra responde -1 e o shell para de perguntar.
   `setOption(OPTION_SPEED, "2")` acelera, `"0.5"` deixa em câmera lenta.
   Ao abrir o menu o shell lê `getDiscs()` (troca de disco por `setDisc`) e,
   depois do `loadGame`, manda as trapaças ligadas do jogo por `setCheats`.
9. RetroAchievements, com a conta entrada no app: antes do `loadGame` vêm
   `OPTION_CHEEVOS_USER`, `_TOKEN`, `_HARDCORE` e `_CONSOLE` (o id do console
   no RetroAchievements). O core não tem rede: o shell chama
   `pollCheevos()` umas 4 vezes por segundo, faz os pedidos HTTP da fila e
   devolve cada resposta por `answerCheevos(id, status, corpo)`; os avisos
   (conquista desbloqueada, placar, jogo identificado) vêm no mesmo JSON. O
   menu lista as conquistas com `getCheevos()`. Core sem conquistas
   responde `"{}"`. O adaptador libretro já faz tudo isso com o rcheevos
   (hash do jogo, mapa de memória do core e as regras do hardcore).

O áudio é do core (AAudio, Oboe, `AudioTrack`); o shell não mexe.

Comece cada método do binder com `CallerCheck(this).enforce()`: o serviço é
exportado e, sem isso, qualquer app instalado poderia se conectar.

Na prática, a maior parte desses emuladores já tem uma camada JNI pra
própria interface deles (uma classe `NativeLibrary` com "abrir jogo", "a
Surface mudou", "botão apertado"). O adaptador é um serviço que recebe as
chamadas do `ICore` e repassa pra essa camada. Como as funções JNI têm o
nome da classe Java no símbolo, a classe com os métodos `native` precisa
existir no plugin com o mesmo pacote e nome do app original. Os planos de
cada um estão em [`cores-plano.md`](cores-plano.md).
