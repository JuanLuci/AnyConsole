// SPDX-License-Identifier: MIT
//! Declarações mínimas de libc / libandroid, sem crate `libc`.

/// CLOCK_MONOTONIC em nanossegundos: o mesmo relógio em todos os processos.
#[cfg(target_os = "android")]
pub fn now_ns() -> u64 {
    let mut ts = android::Timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: ponteiro válido pra uma struct do tamanho certo.
    unsafe { android::clock_gettime(android::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// Fora do Android (testes no PC): relógio monotônico do processo.
#[cfg(not(target_os = "android"))]
pub fn now_ns() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

#[cfg(target_os = "android")]
pub mod android {
    use core::ffi::{c_char, c_int, c_void};

    pub const PROT_READ: c_int = 0x1;
    pub const PROT_WRITE: c_int = 0x2;
    pub const MAP_SHARED: c_int = 0x01;
    pub const MAP_FAILED: *mut c_void = !0usize as *mut c_void;
    pub const F_DUPFD_CLOEXEC: c_int = 1030;
    pub const CLOCK_MONOTONIC: c_int = 1;

    // arm64-v8a e x86_64: time_t e long são 64 bits.
    #[repr(C)]
    pub struct Timespec {
        pub tv_sec: i64,
        pub tv_nsec: i64,
    }

    unsafe extern "C" {
        pub fn mmap(addr: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, offset: i64) -> *mut c_void;
        pub fn munmap(addr: *mut c_void, len: usize) -> c_int;
        pub fn close(fd: c_int) -> c_int;
        pub fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
        pub fn clock_gettime(clock: c_int, ts: *mut Timespec) -> c_int;
    }

    #[link(name = "android")]
    unsafe extern "C" {
        pub fn ASharedMemory_create(name: *const c_char, size: usize) -> c_int;
        pub fn ASharedMemory_getSize(fd: c_int) -> usize;
        pub fn ASharedMemory_setProt(fd: c_int, prot: c_int) -> c_int;
    }
}
