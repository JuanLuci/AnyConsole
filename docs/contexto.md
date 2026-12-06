# AnyConsole — contexto do projeto

App que junta vários emuladores open source num só, com versões pra Android e Windows, curadoria por licença e monetização.
O diferencial não está em juntar os cores (isso qualquer um faz). Está na **configuração automática por aparelho**: driver Turnip certo por Adreno, perfis por jogo e por chip, e uma base de compatibilidade alimentada pelos próprios usuários.

## Decisões tomadas

### Arquitetura
- **Shell** (código nosso): licença PolyForm Shield, sem nenhum código GPL dentro.
- **Cores**: cada emulador mantém a própria licença e roda em **processo separado**, comunicando com o shell por IPC. É isso que conta como "mera agregação" e impede que o shell vire obra derivada da GPL.
  - `dlopen` de core GPL dentro do processo do shell **não pode**: o shell viraria derivado, independente de o `.so` ter vindo no APK ou baixado depois.
- **Contrato de IPC** (`ICore.aidl`, stubs, constantes e, no Windows, o protocolo de pipes): módulo separado [`core-api`](../core-api), sob **MIT**. Ele é compilado dentro dos cores GPL, e a Shield não é compatível com a GPL. O contrato é só uma lista de funções; o que tem valor (shell, configuração automática, perfis, sync) continua sob Shield.

| Pedaço | Licença | Onde vai |
|---|---|---|
| Shell (UI, configuração automática, perfis, sync) | PolyForm Shield | só no shell |
| Contrato (`core-api`) | MIT | no shell e nos cores |
| Cores (os emuladores) | a de cada um | só no core |
- **Android**: cada core é um **plugin APK** separado (ex.: `com.anyconsole.core.pcsx2`).
  - O core expõe um `Service` exportado com a action `com.anyconsole.CORE` e metadados no manifest (console, versão, extensões).
  - O shell descobre os cores com `PackageManager.queryIntentServices()` (exige `<queries>` no manifest, Android 11+) e se conecta via AIDL.
  - O frame vai por `Surface` compartilhada (o core renderiza direto na view do shell) ou por `AHardwareBuffer`. O áudio sai direto do processo do core (AAudio), sem passar pelo shell.
  - Os cores não têm activity `LAUNCHER`, então ficam invisíveis na gaveta. O shell gerencia instalação, atualização e remoção.
  - Só `arm64-v8a` (e `x86_64` opcional, pra ChromeOS). A Play entrega a ABI certa via App Bundle.
- **Windows**: cada core é um executável separado, com shared memory pro input e pro frame e um protocolo de linhas no stdin/stdout pro controle (detalhes em "Windows, como está" abaixo). No Windows usamos o emulador upstream (PCSX2, RPCS3, Xenia Canary) em vez dos forks de Android. Emulação de PC Windows sai do escopo, porque o jogo já roda nativo.

Contrato AIDL atual (fonte: [`core-api/.../ICore.aidl`](../core-api/src/main/aidl/com/anyconsole/core/ICore.aidl)):

```
interface ICore {
    int getApiVersion();
    void loadGame(in ParcelFileDescriptor rom);
    void setSurface(in Surface surface);
    byte[] saveState();
    void loadState(in byte[] state);
    void setInputChannel(in ParcelFileDescriptor channel);
    // API_VERSION 2
    void setOption(String key, String value);
    // API_VERSION 3
    void addFile(String name, in ParcelFileDescriptor file);
}
```

`setOption` vem antes do `loadGame`. Chaves `anyconsole.*` são do contrato (`audio`, `throttle`, `capture`, `rom_name`); as outras vão pro core (opções de core libretro, ex.: `mgba_skip_bios`). O shell recusa só core com versão **maior** que a dele, então core da API 1 continua funcionando.

Jogo de vários arquivos (API 3): o arquivo principal (`.m3u`, `.cue`, `.gdi`, `.ccd`) vai pelo `loadGame`, e cada arquivo que ele cita vai antes por `addFile`, com o nome como a folha escreve. O seletor da biblioteca aceita vários arquivos de uma vez; [`GameFiles`](../shell/src/main/java/com/anyconsole/shell/library/GameFiles.kt) lê as folhas escolhidas e junta cada uma com o que ela cita (um `.m3u` leva os `.cue` e as trilhas deles); arquivo que nenhuma folha cita vira um jogo sozinho. Se faltar arquivo, a biblioteca avisa quais. Os extras vão pra `GameActivity` no `ClipData` do intent, junto com a permissão de leitura. Jogo com extras em core da API 2 ou menor dá erro claro em vez de abrir pela metade.

- **Input por shared memory** ([`runtime/ipc`](../runtime/ipc), Rust, MIT): o shell cria uma região ashmem, escreve o estado do controle a cada evento (seqlock, sem syscall) e entrega o fd ao core em `setInputChannel`, travado em somente leitura. O core lê uma vez por frame com `InputChannel` (Kotlin) ou `anyconsole_ipc.h` (C/C++). Nenhuma chamada binder por evento.
- **Cores libretro** ([`runtime/retro`](../runtime/retro) + [`libretro-host`](../libretro-host), MIT): um adaptador em Rust roda qualquer core libretro como plugin. O plugin é só o `.so` do core, uma subclasse de `LibretroCoreService` e o manifesto. O adaptador desenha na Surface do shell (buffer do tamanho do frame com tarjas na proporção da tela; o compositor escala), toca o áudio por AAudio no próprio processo (modo callback, caminho FAST, com uma fila sem lock; a emulação espera a fila baixar e isso dita o ritmo), lê o input da shared memory e grava o save de bateria em `files/saves`. Atende opções de core (`SET_VARIABLES`/`GET_VARIABLE`, valores vindos do `setOption`) e o log do core (shim variádico em C, `runtime/retro/csrc/log.c`). Cores com `need_fullpath` abrem o jogo sozinhos, e o caminho `/proc/self/fd/N` não abre, porque o arquivo é de outro app. Se o core pede a interface de arquivos do libretro (`GET_VFS_INTERFACE`, `runtime/retro/src/vfs.rs`; PCSX ReARMed e FCEUmm pedem), ele recebe um caminho virtual no cache do plugin (`cache/rom/<nome>`, com a extensão do `rom_name`) que não existe no disco: a VFS reconhece o caminho e lê direto do fd da ROM (`pread`), sem cópia; o resto (BIOS, memory cards) vai pro disco normal. Core sem VFS (o bsnes) recebe uma cópia da ROM nesse mesmo caminho. Os arquivos extras (`addFile`) entram na mesma pasta, virtual ou copiados, então o `.cue` acha as trilhas pelo nome (sem diferenciar maiúsculas, como os `.cue` feitos no Windows esperam). O processo do core é encerrado no fim da sessão, porque core libretro não é confiável pra reiniciar no mesmo processo. Cores prontos: [mGBA](../cores/mgba) (GBA/GB/GBC, MPL 2.0), [FCEUmm](../cores/fceumm) (NES, GPLv2), [PCSX ReARMed](../cores/pcsx) (PS1, GPLv2), [bsnes](../cores/bsnes) (SNES, GPLv3), [Beetle PCE Fast](../cores/pcefast) (PC Engine, GPLv2), [Gearsystem](../cores/gearsystem) (Master System/Game Gear, GPLv3), [Stella](../cores/stella) (Atari 2600, GPLv2), [BlastEm](../cores/blastem) (Mega Drive, GPLv3). Cada console sem ROM de teste livre tem uma ROM nossa de input (`cores/<core>/testrom`), escrita à mão sem assembler, que pinta a tela conforme os botões. Renderização por hardware: o `environment` comum atende `SET_HW_RENDER` e `GET_PREFERRED_HW_RENDER` chamando um hook que cada plataforma registra (`env::set_hw_hook`); o core desenha num FBO do tamanho máximo dele (`runtime/retro/src/gl.rs`, tabela de funções GL carregada por ponteiro, a mesma pro WGL e pro EGL). No Android (`runtime/retro/src/hw.rs`) o core recebe GLES 3 (aceita pedidos de GLES 2 e 3.x): a thread de emulação cria o contexto EGL (pbuffer 1x1 sem Surface, superfície EGL da janela com Surface) e, depois de cada `retro_run`, desenha a textura do FBO na tela com tarjas na proporção (na captura, no tamanho do frame e sem tarjas) e troca o buffer. Uma sessão é ou software (`ANativeWindow_lock`) ou GLES, nunca os dois na mesma janela. No Android rodou num aparelho em 06/12/2026 (POCO F6 Pro): o `runtime/testgl` bateu com a referência e o PPSSPP rodou homebrew de PSP. Cores prontos: [mGBA](../cores/mgba) (GBA/GB/GBC, MPL 2.0), [FCEUmm](../cores/fceumm) (NES, GPLv2), [PCSX ReARMed](../cores/pcsx) (PS1, GPLv2), [bsnes](../cores/bsnes) (SNES, GPLv3).
- **Testes sem tela** ([`tools/headless`](../tools/headless)): no Android, a instrumentação `HeadlessRunner` (só no build debug do shell) faz o papel do shell com um `ImageReader` no lugar da tela e áudio desligado, roda um roteiro de botões e salva frames em PNG. Funciona com o celular bloqueado e não abre nada na tela. No Windows, `anyconsole-headless.exe` faz o mesmo. `suite-android.ps1` roda uma bateria com ROMs de teste livres (acid2, jsmolka/gba-tests, AccuracyCoin, exemplos do PSn00bSDK...). Plugin debuggable aceita `anyconsole.debug.core`: carrega outro `.so` dos próprios arquivos, pra testar um core novo sem instalar outro APK (instalar pacote novo pede confirmação na tela do aparelho).
- **Windows, como está** ([`runtime/winhost`](../runtime/winhost), MIT): o shell ainda não existe; o lado do core está pronto e testado sem tela.
  - `anyconsole-corehost.exe` é o processo do core: carrega a DLL libretro com `LoadLibraryExW` (o `CoreLib::open` do Windows fica em `runtime/retro/src/retro.rs`) e roda uma sessão por processo, como no Android.
  - Input: o mesmo `InputBlock` do Android (`runtime/ipc`), num mapeamento de arquivo anônimo (`CreateFileMappingW`). O shell cria a região e passa ao core um handle **herdado**, duplicado só com `FILE_MAP_READ` (o equivalente do `ASharedMemory_setProt`), com o número na linha de comando (`--input-handle`). Escolhemos herança em vez de mapeamento com nome porque o handle herdado só existe no processo filho, e um nome em `Local\` qualquer processo da sessão consegue abrir. O shell fecha a cópia dele logo depois do `CreateProcess`. Pra um core que já está rodando, dá pra usar `DuplicateHandle` no processo dele; o core abre do mesmo jeito. `aci_input_open` (C) também funciona no Windows, com o valor do HANDLE no lugar do fd.
  - Frames: região própria (`runtime/ipc/src/frame.rs`, independente de plataforma, dá pra usar no Android depois): cabeçalho com magic `ACF1`, versão, tamanho máximo e três buffers em **triple buffer** (o core escreve no de trás e troca com o do meio numa operação atômica; o shell troca o da frente com o do meio quando tem frame novo). Ninguém espera ninguém e o shell nunca vê frame pela metade. Cada buffer leva largura, altura, pitch, formato e o número do frame. O corehost converte tudo pra **XRGB8888** (bytes B, G, R, 0xFF, o `B8G8R8X8`/`B8G8R8A8` do Direct3D), que sobe pra GPU sem conversão. O shell escolhe o tamanho máximo ao criar (o harness usa 1024x1024).
  - Áudio: WASAPI em modo compartilhado, 16 bits estéreo na taxa do dispositivo com `AUTOCONVERTPCM`, numa thread acordada pelo evento do WASAPI que lê de uma fila sem lock. Como no Android, a emulação espera a fila baixar e isso dá o ritmo. Com `--no-audio` o ritmo vem de um timer no fps do core.
  - Controle: uma linha por comando no stdin, uma resposta `ok ...`/`err ...` no stdout (`option <chave> <valor>`, `load`, `resume`, `pause`, `step <n>`, `save-state`, `load-state`, `save-sram`, `reset`, `status`, `quit`; ver `runtime/winhost/src/protocol.rs`). Fechar o stdin encerra o core (grava o SRAM antes). Saves de bateria e save states são gravados de forma atômica (temporário + rename), com o mesmo nome de arquivo do Android.
  - `anyconsole-headless.exe` faz o papel do shell pra testes: sobe o corehost com `--no-audio` e sem janela, roda frame a frame (`step`), aplica um roteiro de input, salva frames em PNG (encoder e decoder próprios, sem dependências) e compara pixel a pixel com referências. Testado com o mGBA compilado com MSVC: ROM de teste, save state, SRAM e os testes `memory`/`sram` do jsmolka/gba-tests passam.
  - OpenGL (`runtime/winhost/src/hw.rs`): core que pede OpenGL (compatibilidade ou core profile; o corehost diz preferir core profile) ganha uma janela escondida que nunca aparece (com uma thread só pras mensagens dela), um contexto WGL na versão pedida (`wglCreateContextAttribsARB`, com o legado de reserva quando o core aceita compatibilidade) e o FBO. O frame é lido de volta com `glReadPixels` (BGRA, linhas invertidas quando `bottom_left_origin`) pra mesma região de frames: o shell não vê diferença, e o `load` responde `render=opengl`. Um contexto WGL só fica ativo numa thread por vez, e a emulação passa pela thread `retro-emu` (`resume`) e pela dos comandos (`step`, save state), então toda chamada ao core roda dentro de `hw::bind()`, que ativa e solta o contexto. Testado com o nosso core de teste (`runtime/testgl`, MIT, sem código de terceiros: GL 3.3 core ou GLES 3, faixas por botão, quadrado de orientação e um triângulo que anda), com referências em `runtime/testgl/teste`: ~1200 frames/s com a leitura de volta numa Radeon integrada.
  - O callback `environment` do libretro é o mesmo nas duas plataformas (`runtime/retro/src/env.rs`): opções do core por SET_VARIABLES/GET_VARIABLE, log do core (shim variádico em C, `csrc/log.c`, compilado pelo `cc` no NDK e no MSVC), pastas, a VFS (`vfs.rs`; no Windows é só a `std::fs`, sem ROM virtual) e comandos informativos; o nome do arquivo de SRAM também. O resto da sessão do Windows (`runtime/winhost/src/session.rs`) ainda é uma cópia adaptada da do Android (`runtime/retro/src/host.rs`), assim como a fila e o resampler de áudio. Com o `build.rs` compilando C, o check do Android é `cargo ndk --target arm64-v8a --platform 29 check` (o `cargo check --target aarch64-linux-android` puro não acha o compilador C).
- **Por que Kotlin na interface e Rust embaixo**: a interface Android precisa das APIs Java do sistema (PackageManager, bindService, seletor de arquivo, Play Billing), e o shell não está no caminho do frame. Rust fica com o que roda a cada frame ou evento e com o que vai ser compartilhado com o Windows (IPC, perfis por aparelho).
- **Shell do Windows em Rust** (decidido com o Juan, que quer o launcher em Rust nativo; no Windows não existe o motivo que prende o Android à JVM). Interface com o [iced](https://github.com/iced-rs/iced) (MIT, renderiza por wgpu, que no Windows usa Direct3D 12 ou Vulkan): retained mode no estilo Elm, temas próprios, dá pra seguir a identidade visual do Android. O jogo aparece na mesma janela: o shell lê a região de frames do corehost quando o evento de frame novo chega e sobe o frame como textura. Fica em `windows/shell`, sob a PolyForm Shield como o shell do Android; usa os crates MIT de `runtime` (`ipc`, e o protocolo do `winhost`). Descartados: Compose Multiplatform Desktop (reaproveitaria as telas do Android, mas é JVM, contra o que o Juan pediu), WinUI 3 (C#), Tauri (web), Slint (licença royalty-free com atribuição obrigatória, não OSI) e egui (modo imediato, visual de ferramenta).

### Distribuição
- **Play Store**: o shell e cada core são apps da loja. Driver Turnip é **importado pelo usuário** pelo seletor de arquivos. O app recomenda qual driver usar e linka a release, mas não baixa sozinho (política da Play contra baixar código executável de fora da loja).
- **GitHub**: o mesmo app com package ID diferente (`com.anyconsole.github`). Baixa cores e drivers automaticamente das releases.
- Na versão da Play, linkar o código-fonte dos cores é permitido e até obrigatório pela GPL. O que não pode é chamar o usuário pra "baixar a versão completa fora da loja" ou pra pagar por fora.
- Registrar todos os pacotes na mesma conta verificada do Android Developer Verification (já em vigor no Brasil desde 30/09/2026; hoje o download direto do GitHub ainda passa sem aviso).

### Monetização
- App pago ou freemium, igual nas duas versões, com recursos atrelados à conta.
- Partes **server-side fechadas**: sync de saves na nuvem e base de perfis por aparelho. É o que um fork não consegue copiar.
- Assinatura só pros serviços na nuvem (nesse nicho, assinatura gera reclamação).
- Sem anúncio dentro do jogo.
- Opcional: repasse de uma % pros projetos upstream, pra manter boa relação com os devs.

### Proteção
- Marca registrada (nome e logo) no INPI, pra derrubar repack na Play via DMCA.
- CLA, se aceitar PRs no shell (sem isso, perde-se o direito de relicenciar o código contribuído).
- Nunca embutir BIOS, chaves ou ROMs.
- Evitar Nintendo moderno (Switch, 3DS) no app comercial.

### Play Console
- Taxa única de US$ 25.
- Conta pessoal nova exige teste fechado com 12 testadores por 14 dias seguidos antes de ir pra produção (conta de organização não exige).
- A conta e o perfil de pagamentos exigem titular maior de 18 anos.

## Censo de emuladores

| Console | Emulador | Licença | Status | Android | Windows |
|---|---|---|---|---|---|
| NES | Nestopia UE | GPLv2+ | Entra (em uso) | Maduro | Maduro |
| NES | FCEUmm | GPLv2+ | Entra (em uso) | Maduro | Maduro |
| SNES | bsnes | GPLv3 | Entra (em uso) | Maduro | Maduro |
| SNES | Snes9x | Não comercial | Fora | Maduro | Maduro |
| GB/GBC | SameBoy | MIT | Entra (em uso) | Maduro | Maduro |
| GBA | mGBA | MPL 2.0 | Entra (em uso) | Maduro | Maduro |
| NDS | melonDS | GPLv3 | Entra (em uso) | Maduro | Maduro |
| N64 | Mupen64Plus-Next (GLideN64 GPLv2, parallel-rdp MIT) | GPLv2 | Entra (Windows; Android: plugin com o `.so` do buildbot do libretro (ver "Cores do buildbot" nas pendências), ainda sem rodar num aparelho. Build GLES 3) | Maduro | Maduro |
| GameCube/Wii | Dolphin | GPLv2+ (o conjunto, GPLv3) | Entra (core libretro; precisa da pasta Sys do Dolphin, que no Android vai no APK. Android: plugin com o `.so` do buildbot do libretro (ver "Cores do buildbot" nas pendências), ainda sem rodar num aparelho.) | Maduro | Maduro |
| Wii U | Cemu | MPL 2.0 | Entra (só Windows por enquanto, emulador externo: o usuário põe o Cemu.exe em `emulators`) | Experimental | Maduro |
| Mega Drive | BlastEm | GPLv3 | Entra (em uso) | Bom | Maduro |
| MD/SMS/Mega CD | Genesis Plus GX | Não comercial | Fora | Maduro | Maduro |
| SMS/Game Gear/SG-1000 | Gearsystem | GPLv3 | Entra (em uso) | Maduro | Maduro |
| Saturn | Yaba Sanshiro / Beetle Saturn | GPLv2+ | Entra (Beetle Saturn libretro; precisa da BIOS. Android: plugin com o `.so` do buildbot do libretro (ver "Cores do buildbot" nas pendências), ainda sem rodar num aparelho. Software, pesado) | Experimental | Bom |
| Dreamcast | Flycast | GPLv2 | Entra (Windows; Android: plugin com o `.so` do buildbot do libretro (ver "Cores do buildbot" nas pendências), ainda sem rodar num aparelho.) | Maduro | Maduro |
| PS1 | SwanStation | GPLv3 | Entra (em uso) | Maduro | Maduro |
| PS1 | DuckStation | CC BY-NC-ND | Fora | Maduro | Maduro |
| PS1 | PCSX-ReARMed | GPLv2 | Entra (em uso) | Maduro | Bom |
| PS2 | ARMSX2 (Android) / PCSX2 (Windows); hoje roda o LRPS2 (core libretro derivado do PCSX2, `libretro/ps2`, GPLv3) e, no Android, também o Play! (BSD-2) | GPLv3 / BSD-2 | Entra (LRPS2 precisa da BIOS; o Play! roda parte dos jogos sem. Android: plugin com o `.so` do buildbot do libretro (ver "Cores do buildbot" nas pendências), ainda sem rodar num aparelho.) | Bom | Maduro |
| PSP | PPSSPP | GPLv2+ | Entra (Windows; Android: plugin com o `.so` do buildbot do libretro (ver "Cores do buildbot" nas pendências), ainda sem rodar num aparelho. As fontes e tabelas do PPSSPP vão no APK) | Maduro | Maduro |
| PS Vita | Vita3K | GPLv2 | Entra (só Windows por enquanto, emulador externo: o usuário põe o Vita3K.exe em `emulators`) | Bom | Bom |
| PS3 | RPCS3 (forks ARMSX3/aPS3e no Android) | GPLv2 | Entra (só Windows por enquanto, emulador externo: o usuário põe o rpcs3.exe em `emulators`) | Experimental | Maduro |
| PS4 | shadPS4 | GPLv2+ | Entra (só Windows por enquanto, emulador externo: o usuário põe o shadPS4.exe em `emulators`) | Experimental | Bom |
| Xbox | xemu | GPLv2 (estilo QEMU: o conjunto GPLv2, arquivos sem cabeçalho GPLv2+) | Entra (só Windows por enquanto, emulador externo: o usuário põe o xemu.exe em `emulators`); flags `-dvd_path`/`-full-screen` a confirmar | Experimental | Maduro |
| Xbox 360 | Xenia (aX360e/XenDroid no Android, Canary no Windows) | BSD-3 | Entra (só Windows por enquanto, emulador externo: o usuário põe o xenia_canary.exe em `emulators`) | Experimental | Bom |
| Arcade | MAME | GPLv2+ | Entra (só Windows por enquanto, core libretro) | Maduro | Maduro |
| Arcade | FinalBurn Neo | Não comercial | Fora | Maduro | Maduro |
| Atari 2600 | Stella | GPLv2+ | Entra (em uso) | Maduro | Maduro |
| PC Engine | Beetle PCE Fast | GPLv2 | Entra (em uso) | Maduro | Maduro |
| DOS | DOSBox Pure | GPLv2+ | Entra (em uso) | Maduro | Maduro |
| PC Windows | Box64/FEX + Wine + DXVK | MIT / LGPL / zlib | Entra | Bom | Não se aplica |

Licenças marcadas "conferir": abrir o arquivo LICENSE do repositório antes de decidir.

## Pendências
- Licenças conferidas (06/12/2026, no repositório de cada um): Mupen64Plus-Next GPLv2 (GLideN64 GPLv2, parallel-rdp MIT), shadPS4 GPLv2+, xemu GPLv2 no estilo QEMU, Beetle Saturn GPLv2+, LRPS2 GPLv3, Play! BSD-2, Dolphin GPLv2+ com o conjunto GPLv3, PPSSPP GPLv2+, Flycast GPLv2. Nenhum tem cláusula não comercial; os GPL pedem oferta de código-fonte (commit anotado no README de cada plugin).
- Cores grandes no Android (PPSSPP, Flycast, Mupen64Plus-Next, Dolphin, Beetle Saturn, LRPS2, Play!): compilam do código-fonte no CI do GitHub (`.github/workflows/android.yml`, um job Linux por core, `cores/source-core.ps1` com a receita do buildbot do libretro e o commit fixado no `build-core.ps1` de cada plugin). Os outros cores compilam no mesmo workflow em Windows, pelos scripts de sempre; cada core fica em cache pelo hash do script, e o job `apks` monta o shell e todos os plugins (artefato "apks"). Build pesado não roda no PC. Dolphin e PPSSPP precisam de arquivos de dados na pasta de sistema: `cores/source-files.ps1` tira do repositório no mesmo commit pra `assets/system`, e o `LibretroCoreService` copia pro `systemDir` quando o APK muda (`hasSystemAssets`). No celular (06/12/2026, com os `.so` do buildbot, mesmos commits): PPSSPP roda homebrew de PSP com GLES; os outros ainda não rodaram.
- Registrar a marca "AnyConsole" no INPI quando o projeto crescer (nome definido em 04/12/2026; registro adiado de propósito). Checar antes do primeiro upload na Play, porque o package ID não muda depois.
- Bind dos cores: cada método do binder chama `CallerCheck` (`core-api`), que aceita só os pacotes do shell (`com.anyconsole`, `com.anyconsole.github`) pelo uid de quem chama. Com o shell instalado ninguém mais tem esse nome; sem ele, o core não tem nada a proteger. Uma permissão `signature` seria mais forte, mas barraria cores assinados por terceiros. Se um dia houver shells de terceiros, trocar a lista por assinatura conhecida.
- Áudio: hoje cada core toca o próprio áudio (AAudio). Se o shell precisar mixar ou aplicar efeitos, mover pra um ring buffer em shared memory no `runtime/ipc`.
- Adaptador libretro, renderização por hardware: OpenGL funciona no Windows (testado só com o `runtime/testgl`, falta um core GL de verdade); GLES no Android já rodou num aparelho (testgl igual à referência, PPSSPP). Pra repetir o teste: build release do `anyconsole-testgl`, carregar o `.so` no plugin do mGBA em build debug com `anyconsole.debug.core` (ver `tools/headless/README.md`) e conferir o frame 100 contra `runtime/testgl/teste/ref-001.png`. Falta também: Vulkan (e D3D no Windows); GLES no Windows (o WGL não cria; dá com `WGL_EXT_create_context_es2_profile` em alguns drivers); FBO que cresce quando o core muda a geometria máxima (`SET_SYSTEM_AV_INFO`; hoje o frame é cortado); `SET_HW_SHARED_CONTEXT`; no Android, save state chamado do binder roda sem o contexto ativo (cores que mexem em GL no `retro_serialize` não vão funcionar); leitura de volta assíncrona com PBO no Windows se o `glReadPixels` pesar com cores pesados.
- Adaptador libretro: escala inteira opcional.
- Jogos de vários arquivos: o usuário escolhe todos no seletor, ou adiciona a pasta inteira ("Pasta" no trilho, no Android e no Windows; no Windows também arrastando a pasta). A varredura (`FolderScan` no Android, `library::games_in` no Windows) desce até 8 níveis, junta trilhas e discos à folha que cita (`.cue`, `.gdi`, `.m3u`, `.ccd`) e deixa de fora executáveis de DOS/PSP/PS3 e `.bin` sem console no conteúdo; cada jogo entra com o primeiro core que abre. Falta: escolher só o `.cue` e achar o resto pela pasta, e revarrer a pasta sozinho quando entrar jogo novo. Nome de arquivo com espaço ainda não passa pelo `run-android.ps1` (o `adb shell` quebra no espaço).
- `libanyconsole_ipc.so` tem ~300 KB por causa da std do Rust; dá pra cair pra dezenas de KB com `no_std` se pesar.
- Build Rust só pra `arm64-v8a`. Adicionar `x86_64` (ChromeOS e emulador do Android Studio) quando precisar: `rustup target add x86_64-linux-android`.
- Desenhar o formato dos perfis por aparelho e o backend de sync.
- Passar a combinação Shield + agregação de GPL por alguém de propriedade intelectual antes de lançar.
- Windows, emuladores externos (`catalog::LAUNCH`): os argumentos de Cemu, RPCS3, shadPS4, Vita3K e Xenia Canary foram conferidos no parser de cada um; os do xemu (`-full-screen -dvd_path`) não, porque o código lido só trata `-config_path`. Nenhum foi aberto de verdade com um jogo (falta conteúdo próprio e firmware). Falta também: deixar o usuário apontar um `.exe` fora da pasta `emulators`, e PCSX2/Dolphin standalone como alternativa aos cores libretro.
- Windows: unificar o resto da sessão libretro (callbacks de vídeo/áudio/input, SRAM, save state, ritmo: `runtime/winhost/src/session.rs` e `runtime/retro/src/host.rs`), a fila e o resampler num crate comum. O `environment` já é comum (`runtime/retro/src/env.rs`).
- Windows: o shell (`windows/shell`) já tem biblioteca, cores, tema (paletas prontas e do usuário, com editor), jogo na janela, teclado, XInput, menu do jogo com 4 slots de save state com miniatura e troca de core, diálogo de detalhes, foco que começa no botão principal, cross-fade do destaque e da troca de tela, tela cheia (F11) e o script de pacote (`windows/package.ps1`). Testado sem janela (snapshots, testes de foco e `real_core`); falta abrir como janela de verdade, com som e controle na mão. Ícone provisório no exe e na janela (`windows/shell/assets/make-icon.py`, cores da paleta Grafite; trocar quando a cor de destaque do produto for escolhida).
- Windows: a saída de áudio por WASAPI foi testada só até a inicialização (`--audio-probe`: Initialize, GetBuffer/ReleaseBuffer com silêncio, sem `Start`); o caminho tocando de verdade, com o ritmo pelo áudio e a reabertura quando o dispositivo muda, falta testar com alguém ouvindo.
- Windows: deixar o shell recriar a região de frames se o core pedir um tamanho maior que o máximo (hoje o corehost só avisa e descarta). O aviso de frame novo já existe: evento herdado de reset automático (`--frame-event`, `anyconsole_ipc::shm::Event`), conferido pelo harness a cada `step`.
- Windows: caminho com acento (ROM, pasta de saves e de sistema) vai pro core pelo nome curto 8.3 (`win::ascii_path`), que é só ASCII e serve tanto pro `fopen` do CRT (página ANSI) quanto pra nossa VFS (UTF-8). Num volume sem nomes curtos (`fsutil 8dot3name`; o C: costuma ter) vai o UTF-8 com um aviso no log, e só cores com VFS abrem. Se isso aparecer, a saída é copiar ou fazer hardlink da ROM pra um caminho ASCII. Falta testar com um core `need_fullpath` sem VFS de verdade.
- mGBA: o build do Windows usa uma cópia do código com um trecho de `src/gba/dma.c` reescrito (o MSVC não aceita `#ifdef` dentro de argumento de macro). Mandar o ajuste pro upstream e tirar o remendo. Os testes `arm` (522) e `thumb` (230) do jsmolka/gba-tests falham por comportamento do próprio mGBA (STM com o registrador base na lista grava o valor antigo), não pelo build.
- Android, controle na tela (`shell/.../touch`): aparece ao tocar na tela e some ao usar um controle físico. Layout por console (botões com o nome do console, L/R onde existe, sem Select onde não existe), direcional de 8 direções com zona morta, vibração curta ao apertar. Testado só nos testes de layout (cabe na tela, nada se sobrepõe); falta jogar com ele num aparelho, e ainda não dá pra mover nem redimensionar os botões. Saturn (6 botões) e N64 (botões C) usam o losango padrão por enquanto.
- DOSBox Pure no Android: o plugin pede a ROM copiada (`anyconsole.copy_rom`, chave do contrato), porque o core monta a pasta do jogo como drive C: pelo sistema de arquivos normal, por fora da VFS. Corrigido sem testar num aparelho ("Illegal command" antes).
- Android, armazenamento no app Arquivos (`AppFilesProvider` no `core-api`, como o Termux): o AnyConsole mostra a pasta `games`, cada plugin libretro mostra `system` (BIOS) e `saves`. Registrado no celular; falta abrir no app Arquivos e copiar uma BIOS por ele.
- CI: os APKs do workflow Android assinam com a chave de debug do PC quando o secret `DEBUG_KEYSTORE` existe (o `~/.android/debug.keystore` em base64; o job grava no mesmo lugar no runner). Sem o secret, saem com uma chave nova e só instalam desinstalando antes (o que apaga os saves do plugin e, no shell, a biblioteca). Pra lançar de verdade (Play Store) ainda falta uma chave de release própria. Os 20 cores compilam do código-fonte no CI desde 06/12/2026; os 7 grandes desse build ainda não rodaram no celular (os que estão lá vieram do buildbot, mesmos commits).
