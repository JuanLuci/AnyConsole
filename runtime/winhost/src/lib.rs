// SPDX-License-Identifier: MPL-2.0
//! AnyConsole runtime on Windows.
//!
//! - `anyconsole-corehost.exe`: the core process. Loads a libretro DLL,
//!   runs the session, writes frames to the frame shared memory, plays
//!   audio through WASAPI (or just keeps the pace with `--no-audio`), reads
//!   input from the shared memory channel and obeys a line protocol on stdin
//!   (see [`protocol`]). OpenGL cores draw into a hidden WGL context and
//!   the frame is read back into the same region ([`hw`]).
//! - `anyconsole-headless.exe`: plays the shell's role with no screen or sound,
//!   for tests: starts the corehost, applies an input script, saves frames as
//!   PNG and compares them with references.

#![allow(clippy::missing_safety_doc)]

pub mod buttons;
pub mod netlink;
pub mod online;
pub mod padlink;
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
