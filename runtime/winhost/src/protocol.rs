// SPDX-License-Identifier: MIT
//! Protocolo de controle entre o shell e o `anyconsole-corehost.exe`.
//!
//! # Processo
//!
//! O shell cria o canal de input ([`anyconsole_ipc::Channel`]) e a região de
//! frames ([`anyconsole_ipc::frame::SharedFrames`]), duplica os handles como
//! herdáveis e sobe o corehost:
//!
//! ```text
//! anyconsole-corehost.exe --core <dll> [--input-handle <n>] [--frame-handle <n>]
//!                         [--frame-event <n>] [--save-dir <pasta>] [--system-dir <pasta>]
//!                         [--no-audio]
//! anyconsole-corehost.exe --audio-probe     (abre o WASAPI sem tocar nada e sai)
//! ```
//!
//! Os handles vão em decimal (ou hex com `0x`). Sem `--input-handle`, o core
//! vê o controle solto; sem `--frame-handle`, os frames são descartados.
//! `--frame-event` é um evento de reset automático
//! ([`anyconsole_ipc::shm::Event`], só com `EVENT_MODIFY_STATE`) que o core
//! sinaliza a cada frame publicado na região: o shell espera nele em vez de
//! consultar a região. Vários frames antes da espera viram um sinal só, então
//! o shell lê sempre o mais recente.
//!
//! # Linhas
//!
//! O shell escreve um comando por linha no stdin do corehost (UTF-8, `\n`); o
//! corehost responde cada comando com exatamente uma linha no stdout, que
//! começa com `ok` ou `err <mensagem>`. Logs vão pro stderr. Fechar o stdin
//! (ou o shell morrer) equivale a `quit`. Argumentos de caminho vão até o fim
//! da linha (podem ter espaço).
//!
//! | Comando | Resposta | O que faz |
//! |---|---|---|
//! | `option <chave> <valor>` | `ok` | Opção da sessão (o `ICore.setOption` do Android): variável do core (ex.: `mgba_skip_bios ON`) ou do contrato (`anyconsole.audio off`). Antes do `load` vale já na carga do jogo; depois, o core vê a mudança no próximo frame (GET_VARIABLE_UPDATE). Valor fora da lista do core: fica o padrão dele. |
//! | `load <rom>` | `ok core=<nome> version=<v> width=<w> height=<h> max_width=<w> max_height=<h> fps=<f> rate=<hz> render=<software/opengl>` | Carrega a ROM. A emulação fica **pausada**. `render=opengl`: o core desenha por OpenGL (`hw.rs`) e o frame chega à região já lido de volta, no mesmo formato. |
//! | `resume` | `ok` | Roda em tempo real (no ritmo do áudio ou, com `--no-audio`, do timer no fps do core). |
//! | `pause` | `ok frame=<n>` | Pausa e grava o SRAM. |
//! | `step <n>` | `ok frame=<n>` | Só pausado: roda `n` frames o mais rápido possível e responde com o total de frames rodados. O frame `n` já está na região de frames quando a resposta chega. |
//! | `save-state <arquivo>` | `ok bytes=<n>` | Grava o save state (gravação atômica). |
//! | `load-state <arquivo>` | `ok` | Carrega um save state. |
//! | `save-sram` | `ok` ou `ok sram=none` | Grava o save de bateria agora. |
//! | `reset` | `ok` | `retro_reset`. |
//! | `status` | `ok frame=<n> running=<0/1> loaded=<0/1>` | |
//! | `quit` | `ok` | Grava o SRAM, descarrega o jogo e sai com código 0. |
//!
//! Valores de `core=` e `version=` trocam espaço por `_`.
//!
//! O número de frame conta os `retro_run` desde o `load`, começando em 1, e
//! vai junto de cada frame na região de frames ([`anyconsole_ipc::frame::FrameMeta`]).
//!
//! Input escrito no canal entre dois `step` vale a partir do próximo frame.

/// Um comando já separado em nome e argumento.
#[derive(Debug, PartialEq)]
pub enum Command<'a> {
    /// Chave e valor (o valor vai até o fim da linha).
    Option(&'a str, &'a str),
    Load(&'a str),
    Resume,
    Pause,
    Step(u64),
    SaveState(&'a str),
    LoadState(&'a str),
    SaveSram,
    Reset,
    Status,
    Quit,
}

pub fn parse(line: &str) -> Result<Command<'_>, String> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (name, arg) = match line.split_once(' ') {
        Some((n, a)) => (n, a.trim()),
        None => (line, ""),
    };
    let need = |what: &str| if arg.is_empty() { Err(format!("{name}: falta {what}")) } else { Ok(arg) };
    Ok(match name {
        "option" => match need("a chave e o valor")?.split_once(' ') {
            Some((key, value)) if !value.trim().is_empty() => Command::Option(key, value.trim()),
            _ => return Err(format!("option: falta o valor de {arg}")),
        },
        "load" => Command::Load(need("o caminho da ROM")?),
        "resume" => Command::Resume,
        "pause" => Command::Pause,
        "step" => Command::Step(match arg {
            "" => 1,
            n => n.parse().map_err(|_| format!("step: número inválido: {n}"))?,
        }),
        "save-state" => Command::SaveState(need("o arquivo")?),
        "load-state" => Command::LoadState(need("o arquivo")?),
        "save-sram" => Command::SaveSram,
        "reset" => Command::Reset,
        "status" => Command::Status,
        "quit" | "exit" => Command::Quit,
        "" => return Err("linha vazia".into()),
        other => return Err(format!("comando desconhecido: {other}")),
    })
}

/// Lê `chave=valor` de uma resposta `ok ...`.
pub fn field<'a>(reply: &'a str, key: &str) -> Option<&'a str> {
    reply.split(' ').skip(1).find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

/// Número de handle da linha de comando: decimal ou hex com `0x`.
pub fn parse_handle(s: &str) -> Result<isize, String> {
    let v = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(hex) => isize::from_str_radix(hex, 16),
        None => s.parse(),
    };
    v.map_err(|_| format!("handle inválido: {s}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands() {
        assert_eq!(parse("load C:\\roms\\meu jogo.gba\r\n"), Ok(Command::Load("C:\\roms\\meu jogo.gba")));
        assert_eq!(parse("step 120"), Ok(Command::Step(120)));
        assert_eq!(parse("step"), Ok(Command::Step(1)));
        assert_eq!(parse("quit"), Ok(Command::Quit));
        assert_eq!(parse("option mgba_skip_bios ON\r\n"), Ok(Command::Option("mgba_skip_bios", "ON")));
        assert_eq!(parse("option fceumm_palette  real time  "), Ok(Command::Option("fceumm_palette", "real time")));
        assert!(parse("option").is_err());
        assert!(parse("option mgba_skip_bios").is_err());
        assert!(parse("load").is_err());
        assert!(parse("step x").is_err());
        assert!(parse("dance").is_err());
    }

    #[test]
    fn reads_fields_and_handles() {
        let reply = "ok core=mGBA width=240 frame=12";
        assert_eq!(field(reply, "width"), Some("240"));
        assert_eq!(field(reply, "frame"), Some("12"));
        assert_eq!(field(reply, "fram"), None);
        assert_eq!(parse_handle("0x1F4"), Ok(500));
        assert_eq!(parse_handle("500"), Ok(500));
        assert!(parse_handle("x").is_err());
    }
}
