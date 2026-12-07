// SPDX-License-Identifier: MIT
package com.anyconsole.core;

import android.os.ParcelFileDescriptor;
import android.view.Surface;

// Contrato entre o shell e cada core (plugin APK).
//
// O core expõe um Service exportado com <action android:name="com.anyconsole.CORE"/>
// e devolve uma implementação desta interface em onBind(). O shell encontra os
// cores com PackageManager.queryIntentServices(ACTION) e se conecta via bindService().
//
// Compatibilidade binária: métodos novos só entram NO FIM da interface, e
// API_VERSION sobe junto. Nunca reordenar nem remover métodos.
interface ICore {
    // ---- Constantes compartilhadas (geradas pra Java, Kotlin e C++/NDK) ----

    const int API_VERSION = 7;

    const String ACTION = "com.anyconsole.CORE";

    // Chaves de <meta-data> dentro do <service> do core.
    const String META_CONSOLE = "com.anyconsole.core.CONSOLE";       // ex.: "ps2", "gba"
    const String META_EXTENSIONS = "com.anyconsole.core.EXTENSIONS"; // ex.: "iso,chd,bin" ou "*"
    // Opcionais, lidas pelo próprio core (LibretroCoreService) e pelo pacote
    // de core baixado (tools/package-cores.ps1).
    // Opções libretro com valor nosso, "chave=valor;chave=valor".
    const String META_OPTIONS = "com.anyconsole.core.OPTIONS";
    // Variáveis de ambiente antes do load, "NOME=valor;...". $saves e $system
    // viram as pastas do core.
    const String META_ENV = "com.anyconsole.core.ENV";

    // Chaves de setOption (API_VERSION 2) definidas pelo contrato.
    const String OPTION_AUDIO = "anyconsole.audio";
    const String OPTION_THROTTLE = "anyconsole.throttle";
    const String OPTION_CAPTURE = "anyconsole.capture";
    const String OPTION_ROM_NAME = "anyconsole.rom_name";
    const String OPTION_SCALE = "anyconsole.scale";
    const String OPTION_FILTER = "anyconsole.filter";
    // API_VERSION 7: proporção, zoom e posição da imagem.
    const String OPTION_ASPECT = "anyconsole.aspect";
    const String OPTION_ZOOM = "anyconsole.zoom";
    const String OPTION_ALIGN = "anyconsole.align";
    // API_VERSION 7: efeito de tela, "none", "scanlines" (TV de tubo) ou
    // "lcd" (grade do portátil). Sem efeito com Vulkan.
    const String OPTION_EFFECT = "anyconsole.effect";
    // API_VERSION 7: velocidade do jogo, "1" normal, "2" acelerado, "0.5"
    // câmera lenta (0.1 a 16). Fora de 1 o som fica mudo.
    const String OPTION_SPEED = "anyconsole.speed";
    // API_VERSION 7: voltar no tempo. REWIND "on" liga a fita (guarda os
    // estados recentes); REWINDING "on" enquanto o botão de voltar está
    // apertado. Estado maior que 16 MB não entra na fita.
    const String OPTION_REWIND = "anyconsole.rewind";
    const String OPTION_REWINDING = "anyconsole.rewinding";
    // API_VERSION 7: run-ahead, "0" a "4" frames. Tira atraso de controle
    // rodando frames à frente; custa (n + 1) vezes o processamento.
    const String OPTION_RUNAHEAD = "anyconsole.runahead";
    // Só o serviço de core do próprio shell (versão GitHub) entende: qual core
    // baixado carregar. Vem antes de tudo.
    const String OPTION_RUNTIME_CORE = "anyconsole.runtime_core";

    // Bitmask de botões do canal de input (InputChannel / anyconsole_ipc.h).
    const int BUTTON_UP     = 1;
    const int BUTTON_DOWN   = 2;
    const int BUTTON_LEFT   = 4;
    const int BUTTON_RIGHT  = 8;
    const int BUTTON_A      = 16;
    const int BUTTON_B      = 32;
    const int BUTTON_X      = 64;
    const int BUTTON_Y      = 128;
    const int BUTTON_L1     = 256;
    const int BUTTON_R1     = 512;
    const int BUTTON_L2     = 1024;
    const int BUTTON_R2     = 2048;
    const int BUTTON_L3     = 4096;
    const int BUTTON_R3     = 8192;
    const int BUTTON_START  = 16384;
    const int BUTTON_SELECT = 32768;

    // ---- Métodos (API_VERSION 1) ----

    // Versão do contrato que o core implementa. O shell recusa cores com
    // versão maior que a sua.
    int getApiVersion();

    // O shell abre o arquivo e passa o descritor; o core não precisa de
    // permissão de armazenamento. O core é dono do descritor e deve fechá-lo.
    void loadGame(in ParcelFileDescriptor rom);

    // Surface onde o core renderiza direto. Recebe null quando a view do
    // shell é destruída: o core deve parar de desenhar e soltar a anterior.
    void setSurface(in Surface surface);

    byte[] saveState();
    void loadState(in byte[] state);

    // Região de shared memory com o estado dos controles, escrita pelo shell
    // a cada evento e somente leitura pro core. O core abre com
    // InputChannel.open() (Kotlin) ou aci_input_open() (C), lê uma vez por
    // frame, e fecha este descritor. Nenhuma chamada binder por evento.
    void setInputChannel(in ParcelFileDescriptor channel);

    // ---- API_VERSION 2 ----

    // Opção chave/valor, chamada antes de loadGame. Chaves "anyconsole.*" são
    // do contrato (abaixo); as outras vão pro core (ex.: opções de core
    // libretro, "mgba_skip_bios" = "ON"). Chave desconhecida é ignorada.
    //   anyconsole.audio    "on" (padrão) | "off": sem saída de som
    //   anyconsole.throttle "on" (padrão) | "off": roda o mais rápido possível
    //   anyconsole.capture  "off" (padrão) | "on": a Surface é de captura
    //                       (ImageReader RGBX_8888): frame sem tarjas, sempre RGBX
    //   anyconsole.rom_name nome do arquivo do jogo (ex.: "Jogo.nes"). O fd
    //                       não diz a extensão, e alguns cores precisam dela.
    //   anyconsole.scale    "fit" (padrão) | "integer" | "stretch": a imagem
    //                       cabe na tela com tarjas, em múltiplo inteiro, ou
    //                       esticada. Vale também com o jogo rodando.
    //   anyconsole.filter   "smooth" (padrão) | "sharp": pixels suaves ou
    //                       nítidos ao ampliar. Vale também com o jogo rodando.
    //   anyconsole.aspect   "core" (padrão: a do core) | "square" (pixels
    //                       quadrados) | "L:A" (ex.: "4:3", "16:9"). Vale na hora.
    //   anyconsole.zoom     "100" (padrão) a "300": % de zoom, cortando as
    //                       bordas do frame. Vale na hora.
    //   anyconsole.align    "center" (padrão) | "top" | "bottom": onde a imagem
    //                       fica quando sobra tela na vertical. Vale na hora.
    void setOption(String key, String value);

    // ---- API_VERSION 3 ----

    // Outro arquivo do mesmo jogo, chamado antes de loadGame, um por arquivo:
    // as trilhas de um .cue, os .cue de um .m3u, a .sub de um .img. O jogo
    // principal continua indo por loadGame (com o nome em anyconsole.rom_name).
    // `name` é só o nome do arquivo, como o .cue/.m3u se refere a ele (ex.:
    // "Jogo (Track 2).bin"); o core enxerga todos os arquivos na mesma pasta.
    // O core é dono do descritor e deve fechá-lo. Valem até o próximo loadGame.
    void addFile(String name, in ParcelFileDescriptor file);

    // ---- API_VERSION 4 ----

    // Reinicia o jogo, como o botão de reset do console. False se o core não
    // tem como (sem jogo, ou sem retro_reset).
    boolean reset();

    // ---- API_VERSION 5 ----

    // Opções que o próprio core oferece, pro menu do shell, depois de
    // loadGame. JSON: [{"key","desc","value","values":["a","b"]}], na ordem
    // do core; "value" é o atual. Mudar uma é setOption(key, valor) — vale na
    // hora ou só no próximo jogo, conforme o core. "[]" se não tem nenhuma.
    String getOptions();

    // ---- API_VERSION 6 ----

    // Save state por arquivo. O de saveState()/loadState() vai inteiro numa
    // chamada binder, que não passa de ~1 MB: o estado de PS2, PSP, N64 ou
    // Dreamcast tem dezenas de MB. O shell abre o arquivo e passa o
    // descritor; o core é dono dele e deve fechá-lo.
    // Grava o estado em `file` (aberto pra escrita, vazio). False se o core
    // não salva estado.
    boolean saveStateTo(in ParcelFileDescriptor file);
    // Lê o estado de `file` (aberto pra leitura). False se o core recusou.
    boolean loadStateFrom(in ParcelFileDescriptor file);

    // ---- API_VERSION 7 ----

    // Contadores desde o loadGame, pro contador de FPS do shell, que lê de
    // tempos em tempos e divide a diferença pelo tempo. JSON:
    //   {"runs": N, "frames": N, "fps": 59.94}
    //   runs   frames emulados (retro_run)
    //   frames frames novos entregues à tela (sem os repetidos)
    //   fps    taxa nativa do console; runs/s dividido por ela é a velocidade
    // Campo que o core não conhece fica de fora; "{}" sem jogo.
    String getStats();

    // Vibração que o jogo pede agora na porta (0 a 3): (forte << 8) | fraca,
    // cada motor de 0 a 255. -1 se o core não vibra (não pediu a interface
    // de vibração do libretro): o shell para de perguntar até o próximo jogo.
    int getRumble(int port);

    // Discos do jogo, pra trocar de disco. JSON:
    //   {"index": 0, "count": 2, "labels": ["Disco 1", null]}
    // Rótulo null: o shell mostra "Disco N". "{}" se o core não troca disco.
    String getDiscs();

    // Troca pro disco `index` (abre a bandeja, troca e fecha). False se recusou.
    boolean setDisc(int index);

    // Trapaças ligadas, no formato do core (Game Genie, Action Replay,
    // GameShark...). Substitui as anteriores; vazio desliga todas. False se o
    // core não tem trapaças.
    boolean setCheats(in String[] codes);

    // RetroAchievements. O shell passa a conta por setOption antes do
    // loadGame (CHEEVOS_*); o core identifica o jogo e acompanha a memória.
    // O core não tem rede: os pedidos HTTP saem em pollCheevos, o shell faz
    // e devolve a resposta com answerCheevos. Em hardcore o core recusa
    // carregar estado, trapaça, voltar no tempo e câmera lenta.
    const String OPTION_CHEEVOS_USER = "anyconsole.cheevos_user";
    const String OPTION_CHEEVOS_TOKEN = "anyconsole.cheevos_token";
    const String OPTION_CHEEVOS_HARDCORE = "anyconsole.cheevos_hardcore"; // "on" | "off"
    // Id do console no RetroAchievements (rc_consoles.h); "0": pela extensão.
    const String OPTION_CHEEVOS_CONSOLE = "anyconsole.cheevos_console";

    // Pedidos e eventos desde a última chamada. JSON:
    //   {"active": true,
    //    "requests": [{"id": 1, "url": "...", "post": "...", "type": "..."}],
    //    "events": [{"kind": 1, "id", "title", "description", "points", "badge", "extra"}]}
    // kind: 1 conquista, 2/3/4 placar começou/falhou/enviado, 5 jogo
    // completo, 6 jogo identificado (extra "feitas/total pontos/total"),
    // 7 falhou (login ou jogo), 8 erro do servidor, 9 sem conexão,
    // 10 reconectou, 11 progresso (extra "3/10"), 12/13 desafio aparece/some.
    // "{}" se o core não tem conquistas.
    String pollCheevos();

    // Resposta HTTP do pedido `id`: status (0 se não houve resposta) e corpo (UTF-8).
    void answerCheevos(int id, int status, in byte[] body);

    // Conquistas do jogo, pro menu. JSON:
    //   {"hardcore": false, "items": [{"id", "title", "description", "points",
    //    "unlocked", "badge", "progress", "bucket"}]}
    // "{}" sem jogo identificado.
    String getCheevos();
}
