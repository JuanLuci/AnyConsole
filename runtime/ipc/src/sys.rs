// SPDX-License-Identifier: MIT
//! Minimal libc / libandroid / kernel32 declarations, without the `libc` or
//! `windows-sys` crates.

/// CLOCK_MONOTONIC in nanoseconds: the same clock in every process.
#[cfg(target_os = "android")]
pub fn now_ns() -> u64 {
    let mut ts = android::Timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: valid pointer to a struct of the right size.
    unsafe { android::clock_gettime(android::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// Windows: QueryPerformanceCounter in nanoseconds. The counter is system-wide
/// (not per process), so the shell and the core compare `time_ns` directly.
#[cfg(windows)]
pub fn now_ns() -> u64 {
    let (mut count, mut freq) = (0i64, 0i64);
    // SAFETY: valid pointers to i64; both calls can't fail from XP onwards.
    unsafe {
        windows::QueryPerformanceCounter(&mut count);
        windows::QueryPerformanceFrequency(&mut freq);
    }
    let (count, freq) = (count as u128, freq.max(1) as u128);
    (count * 1_000_000_000 / freq) as u64
}

/// Outside Android and Windows (tests on the PC): the process's monotonic clock.
#[cfg(not(any(target_os = "android", windows)))]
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

    // arm64-v8a and x86_64: time_t and long are 64 bits.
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

#[cfg(windows)]
#[allow(non_snake_case, clippy::upper_case_acronyms)]
pub mod windows {
    use core::ffi::c_void;

    pub type HANDLE = isize;
    pub type BOOL = i32;

    pub const INVALID_HANDLE_VALUE: HANDLE = -1;
    pub const PAGE_READWRITE: u32 = 0x04;
    pub const FILE_MAP_WRITE: u32 = 0x0002;
    pub const FILE_MAP_READ: u32 = 0x0004;
    pub const DUPLICATE_SAME_ACCESS: u32 = 0x0002;
    pub const EVENT_MODIFY_STATE: u32 = 0x0002;
    pub const WAIT_OBJECT_0: u32 = 0;

    #[repr(C)]
    pub struct MEMORY_BASIC_INFORMATION {
        pub BaseAddress: *mut c_void,
        pub AllocationBase: *mut c_void,
        pub AllocationProtect: u32,
        pub PartitionId: u16,
        pub RegionSize: usize,
        pub State: u32,
        pub Protect: u32,
        pub Type: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn CreateFileMappingW(
            file: HANDLE,
            attributes: *const c_void,
            protect: u32,
            size_high: u32,
            size_low: u32,
            name: *const u16,
        ) -> HANDLE;
        pub fn MapViewOfFile(mapping: HANDLE, access: u32, offset_high: u32, offset_low: u32, size: usize) -> *mut c_void;
        pub fn UnmapViewOfFile(base: *const c_void) -> BOOL;
        pub fn VirtualQuery(address: *const c_void, info: *mut MEMORY_BASIC_INFORMATION, length: usize) -> usize;
        pub fn CloseHandle(handle: HANDLE) -> BOOL;
        pub fn GetCurrentProcess() -> HANDLE;
        pub fn DuplicateHandle(
            source_process: HANDLE,
            source: HANDLE,
            target_process: HANDLE,
            target: *mut HANDLE,
            access: u32,
            inherit: BOOL,
            options: u32,
        ) -> BOOL;
        pub fn CreateEventW(attributes: *const c_void, manual_reset: BOOL, initial: BOOL, name: *const u16) -> HANDLE;
        pub fn SetEvent(event: HANDLE) -> BOOL;
        pub fn WaitForSingleObject(handle: HANDLE, ms: u32) -> u32;
        pub fn QueryPerformanceCounter(count: *mut i64) -> BOOL;
        pub fn QueryPerformanceFrequency(freq: *mut i64) -> BOOL;
    }
}
