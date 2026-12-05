// SPDX-License-Identifier: MIT
//! Runtime do AnyConsole no Windows.
//!
//! - `anyconsole-corehost.exe`: processo do core. Carrega uma DLL libretro,
//!   roda a sessão, escreve os frames na shared memory de frames, toca o
//!   áudio por WASAPI (ou só marca o ritmo com `--no-audio`), lê o input do
//!   canal de shared memory e obedece a um protocolo de linhas no stdin
//!   (ver [`protocol`]). Cores com OpenGL desenham num contexto WGL
//!   escondido e o frame é lido de volta pra mesma região ([`hw`]).
//! - `anyconsole-headless.exe`: faz o papel do shell sem tela nem som, pra
//!   testes: sobe o corehost, aplica um roteiro de input, salva frames em PNG
//!   e compara com referências.

#![allow(clippy::missing_safety_doc)]

pub mod buttons;
pub mod pixels;
pub mod png;
pub mod protocol;
pub mod resample;
pub mod ring;

#[cfg(windows)]
pub mod audio;
#[cfg(windows)]
pub mod hw;
#[cfg(windows)]
pub mod session;
#[cfg(windows)]
pub mod spawn;
#[cfg(windows)]
pub mod win;
