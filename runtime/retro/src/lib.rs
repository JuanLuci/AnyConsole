// SPDX-License-Identifier: MPL-2.0
//! libretro -> AnyConsole adapter.
//!
//! Runs any libretro core (mGBA, Nestopia, PCSX-ReARMed...) inside an
//! AnyConsole plugin APK: the Kotlin side (`LibretroCoreService`, module
//! libretro-host) receives the `ICore` calls and forwards them here over JNI.
//!
//! - video: straight onto the shell's Surface (ANativeWindow), letterboxed to the
//!   aspect ratio; GLES cores draw through EGL on the same Surface (`hw.rs`), and
//!   Vulkan ones through a swapchain on it (`hwvk.rs`; the desktop reads
//!   the image back instead, `vkread.rs`);
//! - audio: AAudio (callback) in the core process, setting the emulation pace;
//! - input: `anyconsole-ipc` shared memory channel, read in retro_input_poll;
//! - saves: save states through ICore and SRAM in a file in the saves folder.
//!
//! The `environment` (core options, log, folders) lives in [`env`], and the
//! libretro file interface in [`vfs`], both built for every target: the
//! Windows corehost (`anyconsole-winhost`) uses the same ones.

#![allow(clippy::missing_safety_doc)]

pub mod env;
pub mod gl;
pub mod netplay;
pub mod netsession;
pub mod options;
pub mod resample;
pub mod rewind;
pub mod retro;
pub mod ring;
pub mod vfs;
pub mod video;
/// Vulkan's core half (negotiation, device, sync), for every platform.
pub mod vkctx;
mod vk;
/// Vulkan on the desktop: the frame read back into memory.
#[cfg(not(target_os = "android"))]
pub mod vkread;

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
