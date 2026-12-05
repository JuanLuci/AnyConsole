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
- **Windows**: cada core é um executável separado, com IPC por named pipes e shared memory pro frame. No Windows usamos o emulador upstream (PCSX2, RPCS3, Xenia Canary) em vez dos forks de Android. Emulação de PC Windows sai do escopo, porque o jogo já roda nativo.

Contrato AIDL atual (fonte: [`core-api/.../ICore.aidl`](../core-api/src/main/aidl/com/anyconsole/core/ICore.aidl)):

```
interface ICore {
    int getApiVersion();
    void loadGame(in ParcelFileDescriptor rom);
    void setSurface(in Surface surface);
    byte[] saveState();
    void loadState(in byte[] state);
    void setInputChannel(in ParcelFileDescriptor channel);
}
```

- **Input por shared memory** ([`runtime/ipc`](../runtime/ipc), Rust, MIT): o shell cria uma região ashmem, escreve o estado do controle a cada evento (seqlock, sem syscall) e entrega o fd ao core em `setInputChannel`, travado em somente leitura. O core lê uma vez por frame com `InputChannel` (Kotlin) ou `anyconsole_ipc.h` (C/C++). Nenhuma chamada binder por evento.
- **Cores libretro** ([`runtime/retro`](../runtime/retro) + [`libretro-host`](../libretro-host), MIT): um adaptador em Rust roda qualquer core libretro como plugin. O plugin é só o `.so` do core, uma subclasse de `LibretroCoreService` e o manifesto. O adaptador desenha na Surface do shell (buffer do tamanho do frame com tarjas na proporção da tela; o compositor escala), toca o áudio por AAudio no próprio processo (a escrita bloqueante dita o ritmo da emulação), lê o input da shared memory e grava o save de bateria em `files/saves`. O processo do core é encerrado no fim da sessão, porque core libretro não é confiável pra reiniciar no mesmo processo. Primeiro core: [mGBA](../cores/mgba) (MPL 2.0).
- **Por que Kotlin na interface e Rust embaixo**: a interface Android precisa das APIs Java do sistema (PackageManager, bindService, seletor de arquivo, Play Billing), e o shell não está no caminho do frame. Rust fica com o que roda a cada frame ou evento e com o que vai ser compartilhado com o Windows (IPC, perfis por aparelho).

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
| NES | Nestopia UE | GPLv2+ | Entra | Maduro | Maduro |
| SNES | bsnes | GPLv3 | Entra | Maduro | Maduro |
| SNES | Snes9x | Não comercial | Fora | Maduro | Maduro |
| GB/GBC | SameBoy | MIT | Entra | Maduro | Maduro |
| GBA | mGBA | MPL 2.0 | Entra | Maduro | Maduro |
| NDS | melonDS | GPLv3 | Entra | Maduro | Maduro |
| N64 | Mupen64Plus + ParaLLEl | GPLv2 (conferir "or later") | Entra | Maduro | Maduro |
| GameCube/Wii | Dolphin | GPLv2+ | Entra | Maduro | Maduro |
| Wii U | Cemu | MPL 2.0 | Entra | Experimental | Maduro |
| Mega Drive | BlastEm | GPLv3 | Entra | Bom | Maduro |
| MD/SMS/Mega CD | Genesis Plus GX | Não comercial | Fora | Maduro | Maduro |
| Saturn | Yaba Sanshiro / Beetle Saturn | GPLv2 | Entra | Experimental | Bom |
| Dreamcast | Flycast | GPLv2 | Entra | Maduro | Maduro |
| PS1 | SwanStation | GPLv3 | Entra | Maduro | Maduro |
| PS1 | DuckStation | CC BY-NC-ND | Fora | Maduro | Maduro |
| PS1 | PCSX-ReARMed | GPLv2 | Entra | Maduro | Bom |
| PS2 | ARMSX2 (Android) / PCSX2 (Windows) | GPLv3+ | Entra | Bom | Maduro |
| PSP | PPSSPP | GPLv2+ | Entra | Maduro | Maduro |
| PS Vita | Vita3K | GPLv2 | Entra | Bom | Bom |
| PS3 | RPCS3 (forks ARMSX3/aPS3e no Android) | GPLv2 | Entra | Experimental | Maduro |
| PS4 | shadPS4 | GPLv2 (conferir) | Entra | Experimental | Bom |
| Xbox | xemu | GPLv2 (conferir) | Entra | Experimental | Maduro |
| Xbox 360 | Xenia (aX360e/XenDroid no Android, Canary no Windows) | BSD-3 | Entra | Experimental | Bom |
| Arcade | MAME | GPLv2+ | Entra | Maduro | Maduro |
| Arcade | FinalBurn Neo | Não comercial | Fora | Maduro | Maduro |
| Atari 2600 | Stella | GPLv2+ | Entra | Maduro | Maduro |
| PC Engine | Beetle PCE | GPLv2 | Entra | Maduro | Maduro |
| DOS | DOSBox Pure | GPLv2 | Entra | Maduro | Maduro |
| PC Windows | Box64/FEX + Wine + DXVK | MIT / LGPL / zlib | Entra | Bom | Não se aplica |

Licenças marcadas "conferir": abrir o arquivo LICENSE do repositório antes de decidir.

## Pendências
- Conferir as licenças de Mupen64Plus, shadPS4 e xemu.
- Registrar a marca "AnyConsole" no INPI quando o projeto crescer (nome definido em 04/12/2026; registro adiado de propósito). Checar antes do primeiro upload na Play, porque o package ID não muda depois.
- Proteger o bind dos cores: hoje o `Service` do core é exportado sem permissão, então qualquer app pode se conectar. Avaliar permissão `signature` (complica cores de terceiros) ou checagem do chamador com `Binder.getCallingUid()`.
- Áudio: hoje cada core toca o próprio áudio (AAudio). Se o shell precisar mixar ou aplicar efeitos, mover pra um ring buffer em shared memory no `runtime/ipc`.
- Adaptador libretro: opções de core (`GET_VARIABLE`), renderização por hardware (OpenGL/Vulkan), escala inteira opcional e log do core (a interface de log é variádica, precisa de um shim em C).
- `libanyconsole_ipc.so` tem ~300 KB por causa da std do Rust; dá pra cair pra dezenas de KB com `no_std` se pesar.
- Build Rust só pra `arm64-v8a`. Adicionar `x86_64` (ChromeOS e emulador do Android Studio) quando precisar: `rustup target add x86_64-linux-android`.
- Desenhar o formato dos perfis por aparelho e o backend de sync.
- Passar a combinação Shield + agregação de GPL por alguém de propriedade intelectual antes de lançar.
