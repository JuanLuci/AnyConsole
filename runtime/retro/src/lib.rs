// SPDX-License-Identifier: MIT
//! Adaptador libretro -> AnyConsole.
//!
//! Roda qualquer core libretro (mGBA, Nestopia, PCSX-ReARMed...) dentro de um
//! plugin APK do AnyConsole: o Kotlin (`LibretroCoreService`, módulo
//! libretro-host) recebe as chamadas do `ICore` e repassa pra cá por JNI.
//!
//! - vídeo: direto na Surface do shell (ANativeWindow), com tarjas na proporção;
//!   cores com GLES desenham por EGL na mesma Surface (`hw.rs`), e os com
//!   Vulkan por uma swapchain nela (`hwvk.rs`);
//! - áudio: AAudio (callback) no processo do core, ditando o ritmo da emulação;
//! - input: canal de shared memory do `anyconsole-ipc`, lido em retro_input_poll;
//! - saves: save state pelo ICore e SRAM em arquivo na pasta de saves.
//!
//! O `environment` (opções do core, log, pastas) fica em [`env`], e a
//! interface de arquivos do libretro em [`vfs`], compilados em todos os
//! alvos: o corehost do Windows (`anyconsole-winhost`) usa os mesmos.

#![allow(clippy::missing_safety_doc)]

pub mod env;
pub mod gl;
pub mod options;
pub mod resample;
pub mod rewind;
pub mod retro;
pub mod ring;
pub mod vfs;
pub mod video;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
mod audio;
#[cfg(target_os = "android")]
mod cheevos;
#[cfg(target_os = "android")]
mod host;
#[cfg(target_os = "android")]
mod hw;
#[cfg(target_os = "android")]
mod hwvk;
#[cfg(target_os = "android")]
mod jni;
#[cfg(target_os = "android")]
mod vk;
