// SPDX-License-Identifier: MIT
//! Canal de input por shared memory entre o shell e os cores do AnyConsole.
//!
//! O shell cria uma região de [`REGION_SIZE`] bytes, escreve o estado de cada
//! controle com [`Slot::write`] e passa a região ao core, que mapeia só pra
//! leitura e consulta com [`Slot::read`] uma vez por frame.
//!
//! - Android: região ashmem; o fd vai pelo AIDL (`ICore.setInputChannel`).
//! - Windows: mapeamento de arquivo anônimo; o HANDLE vai herdado na linha de
//!   comando do processo do core (ver [`shm`]).
//!
//! O módulo [`frame`] tem o transporte de frames de vídeo no sentido
//! contrário (core -> shell), também por shared memory.
//!
//! Cada porta é protegida por um seqlock: o escritor nunca espera, e o leitor
//! nunca vê um estado escrito pela metade. Há um escritor por porta (o shell).
//!
//! O layout é ABI estável: está espelhado em `core-api/include/anyconsole_ipc.h`.
//! Mudou o layout, sobe [`VERSION`].

#![allow(clippy::missing_safety_doc)]

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::*, fence};

#[cfg(target_os = "android")]
mod channel;
#[cfg(windows)]
#[path = "channel_windows.rs"]
mod channel;
#[cfg(all(any(target_os = "android", windows), feature = "exports"))]
mod ffi;
pub mod frame;
#[cfg(all(target_os = "android", feature = "exports"))]
mod jni;
#[cfg(windows)]
#[path = "shm_windows.rs"]
pub mod shm;
mod sys;

#[cfg(any(target_os = "android", windows))]
pub use channel::Channel;
pub use sys::now_ns;

/// "ACI1" em little-endian.
pub const MAGIC: u32 = u32::from_le_bytes(*b"ACI1");
pub const VERSION: u32 = 1;
pub const PORTS: usize = 4;
/// lx, ly, rx, ry, l2, r2.
pub const AXES: usize = 6;
pub const REGION_SIZE: usize = 4096;

/// Quantas vezes o leitor tenta antes de desistir de um frame. Só esgota se o
/// escritor morrer no meio de uma escrita (seq preso em ímpar).
const MAX_READ_RETRIES: u32 = 64;

#[repr(C, align(64))]
#[derive(Default)]
pub struct Header {
    pub magic: AtomicU32,
    pub version: AtomicU32,
    pub ports: AtomicU32,
    pub slot_size: AtomicU32,
}

/// Estado de uma porta. 64 bytes alinhados: cada porta na própria linha de
/// cache, pra escrita numa não invalidar a leitura de outra.
#[repr(C, align(64))]
#[derive(Default)]
pub struct Slot {
    seq: AtomicU32,
    buttons: AtomicU32,
    time_ns: AtomicU64,
    axes: [AtomicU32; AXES],
    /// Dedo apontando na tela: x, y (bits de f32) e [`PadState::pointer_flags`].
    /// Cabe na sobra dos 64 bytes: core antigo ignora, shell antigo deixa zero.
    pointer: [AtomicU32; 3],
}

#[repr(C)]
#[derive(Default)]
pub struct InputBlock {
    pub header: Header,
    pub slots: [Slot; PORTS],
}

const _: () = assert!(size_of::<Header>() == 64);
const _: () = assert!(size_of::<Slot>() == 64);
const _: () = assert!(size_of::<InputBlock>() <= REGION_SIZE);

/// Estado de um controle. `time_ns` é [`now_ns`] do momento da escrita
/// (CLOCK_MONOTONIC no Android, QueryPerformanceCounter no Windows), o mesmo
/// relógio nos dois processos: o core calcula a latência com ele.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadState {
    pub time_ns: u64,
    pub buttons: u32,
    pub axes: [f32; AXES],
    /// Onde o dedo aponta, de 0 a 1 na tela inteira (a Surface do core), x
    /// pra direita e y pra baixo. Vale com [`POINTER_DOWN`] em `pointer_flags`.
    pub pointer: [f32; 2],
    pub pointer_flags: u32,
}

/// `pointer_flags`: um dedo apontando (Wii, pistola, tela de toque do DS).
pub const POINTER_DOWN: u32 = 1;

impl InputBlock {
    /// Preenche o cabeçalho. A região (ashmem ou mapeamento) já nasce zerada.
    pub fn init(&self) {
        self.header.magic.store(MAGIC, Relaxed);
        self.header.version.store(VERSION, Relaxed);
        self.header.ports.store(PORTS as u32, Relaxed);
        self.header.slot_size.store(size_of::<Slot>() as u32, Relaxed);
        fence(Release);
    }

    /// Confere se a região foi criada por uma versão compatível do shell.
    pub fn is_valid(&self) -> bool {
        fence(Acquire);
        self.header.magic.load(Relaxed) == MAGIC
            && self.header.version.load(Relaxed) == VERSION
            && self.header.ports.load(Relaxed) as usize == PORTS
            && self.header.slot_size.load(Relaxed) as usize == size_of::<Slot>()
    }
}

impl Slot {
    /// Só um escritor por porta.
    pub fn write(&self, state: &PadState) {
        let seq = self.seq.load(Relaxed);
        self.seq.store(seq.wrapping_add(1), Relaxed);
        fence(Release);
        self.time_ns.store(state.time_ns, Relaxed);
        self.buttons.store(state.buttons, Relaxed);
        for (slot, value) in self.axes.iter().zip(state.axes) {
            slot.store(value.to_bits(), Relaxed);
        }
        self.pointer[0].store(state.pointer[0].to_bits(), Relaxed);
        self.pointer[1].store(state.pointer[1].to_bits(), Relaxed);
        self.pointer[2].store(state.pointer_flags, Relaxed);
        self.seq.store(seq.wrapping_add(2), Release);
    }

    /// Lê um estado consistente, ou `None` se o escritor estiver travado no
    /// meio de uma escrita.
    pub fn read(&self) -> Option<PadState> {
        for _ in 0..MAX_READ_RETRIES {
            let before = self.seq.load(Acquire);
            if before & 1 == 0 {
                let mut state = PadState {
                    time_ns: self.time_ns.load(Relaxed),
                    buttons: self.buttons.load(Relaxed),
                    axes: [0.0; AXES],
                    pointer: [f32::from_bits(self.pointer[0].load(Relaxed)), f32::from_bits(self.pointer[1].load(Relaxed))],
                    pointer_flags: self.pointer[2].load(Relaxed),
                };
                for (out, slot) in state.axes.iter_mut().zip(&self.axes) {
                    *out = f32::from_bits(slot.load(Relaxed));
                }
                fence(Acquire);
                if self.seq.load(Relaxed) == before {
                    return Some(state);
                }
            }
            core::hint::spin_loop();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn header_roundtrip() {
        let block = InputBlock::default();
        assert!(!block.is_valid());
        block.init();
        assert!(block.is_valid());
    }

    #[test]
    fn write_then_read() {
        let block = InputBlock::default();
        let state = PadState {
            time_ns: 42,
            buttons: 0b1010,
            axes: [0.5, -0.25, 1.0, -1.0, 0.0, 0.75],
            pointer: [0.25, 0.75],
            pointer_flags: POINTER_DOWN,
        };
        block.slots[2].write(&state);
        assert_eq!(block.slots[2].read(), Some(state));
        assert_eq!(block.slots[0].read(), Some(PadState::default()));
    }

    #[test]
    fn stuck_writer_gives_none() {
        let block = InputBlock::default();
        block.slots[0].seq.store(1, Relaxed); // escritor "morreu" no meio
        assert_eq!(block.slots[0].read(), None);
    }

    /// O escritor grava estados onde todos os campos derivam do mesmo número.
    /// Se o leitor visse uma escrita pela metade, os campos discordariam.
    #[test]
    fn no_torn_reads_under_contention() {
        let block = Arc::new(InputBlock::default());
        let done = Arc::new(AtomicBool::new(false));

        let writer = {
            let block = Arc::clone(&block);
            let done = Arc::clone(&done);
            std::thread::spawn(move || {
                let mut n: u32 = 0;
                while !done.load(Relaxed) {
                    n = n.wrapping_add(1);
                    let f = n as f32;
                    block.slots[0].write(&PadState { time_ns: n as u64, buttons: n, axes: [f; AXES], ..Default::default() });
                }
            })
        };

        let mut consistent = 0u32;
        for _ in 0..200_000 {
            if let Some(s) = block.slots[0].read() {
                assert_eq!(s.time_ns, s.buttons as u64, "leitura rasgada: {s:?}");
                assert!(s.axes.iter().all(|&a| a == s.buttons as f32), "leitura rasgada: {s:?}");
                consistent += 1;
            }
        }
        done.store(true, Relaxed);
        writer.join().unwrap();
        assert!(consistent > 0);
    }
}
