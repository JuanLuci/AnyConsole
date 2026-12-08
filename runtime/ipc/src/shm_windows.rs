// SPDX-License-Identifier: MIT
//! Shared memory region on Windows: an anonymous file mapping
//! (`CreateFileMappingW` backed by the pagefile), with no name.
//!
//! How the core receives the region: the shell duplicates the mapping's HANDLE
//! with [`SharedMemory::share`] (access reduced to what the core needs, and
//! inheritable), passes the handle number on the core process's command line
//! and closes its copy after `CreateProcess`. The core opens it with
//! [`SharedMemory::open`], which duplicates the handle again (the caller can
//! close its own, like Android's `fcntl(F_DUPFD)`).
//!
//! Why inheritance and not a name: a named mapping (`Local\...`) can be
//! opened by any process in the session that guesses the name; the inherited
//! handle only exists in the child process. For a core that is already running,
//! the shell can use `DuplicateHandle` straight into its process; the value
//! that reaches `open` is the same kind of thing.
//!
//! Access is locked by the handle itself: the input channel goes to the core
//! with `FILE_MAP_READ` (the core can't map it for writing), the equivalent of
//! Android's `ASharedMemory_setProt(PROT_READ)`.

use core::ffi::c_void;
use core::ptr;

use crate::sys::windows::*;

pub use crate::sys::windows::{FILE_MAP_READ, FILE_MAP_WRITE, HANDLE};

pub struct SharedMemory {
    handle: HANDLE,
    ptr: *mut u8,
    len: usize,
    writable: bool,
}

// SAFETY: SharedMemory owns the handle and the view; synchronizing the
// contents is the user's responsibility (all atomics or seqlock).
unsafe impl Send for SharedMemory {}
unsafe impl Sync for SharedMemory {}

impl SharedMemory {
    /// Creates a zeroed region of `len` bytes, mapped read-write.
    pub fn create(len: usize) -> Option<SharedMemory> {
        if len == 0 {
            return None;
        }
        // SAFETY: valid arguments; failures checked and handles closed.
        unsafe {
            let size = len as u64;
            let handle = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                ptr::null(),
                PAGE_READWRITE,
                (size >> 32) as u32,
                size as u32,
                ptr::null(),
            );
            if handle == 0 {
                return None;
            }
            let view = MapViewOfFile(handle, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, len);
            if view.is_null() {
                CloseHandle(handle);
                return None;
            }
            Some(SharedMemory { handle, ptr: view.cast(), len, writable: true })
        }
    }

    /// Opens a region received from another process. Duplicates the handle, so
    /// the caller can close its own. `min_len` is the minimum expected size;
    /// the view maps the whole region. With `writable` false, it maps read-only
    /// (and works with a handle that only has `FILE_MAP_READ`).
    pub fn open(handle: HANDLE, min_len: usize, writable: bool) -> Option<SharedMemory> {
        if handle == 0 || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: same as above; the region is only returned after checking the size.
        unsafe {
            let me = GetCurrentProcess();
            let mut own: HANDLE = 0;
            if DuplicateHandle(me, handle, me, &mut own, 0, 0, DUPLICATE_SAME_ACCESS) == 0 {
                return None;
            }
            let access = if writable { FILE_MAP_READ | FILE_MAP_WRITE } else { FILE_MAP_READ };
            let view = MapViewOfFile(own, access, 0, 0, 0);
            if view.is_null() {
                CloseHandle(own);
                return None;
            }
            let mut info: MEMORY_BASIC_INFORMATION = core::mem::zeroed();
            let got = VirtualQuery(view, &mut info, size_of::<MEMORY_BASIC_INFORMATION>());
            // RegionSize comes rounded up to a page: it is >= the size requested in create.
            let len = if got == 0 { 0 } else { info.RegionSize };
            let shm = SharedMemory { handle: own, ptr: view.cast(), len, writable };
            if len < min_len {
                return None; // Drop undoes the mapping
            }
            Some(shm)
        }
    }

    /// Duplicates the handle with access `access` (e.g. [`FILE_MAP_READ`]) to
    /// hand to another process. With `inheritable`, the handle goes to the child
    /// created next (std's `Command` creates processes with inheritance
    /// turned on). The caller closes the copy with [`close_handle`] after
    /// creating the process.
    pub fn share(&self, access: u32, inheritable: bool) -> Option<HANDLE> {
        // SAFETY: our own, valid handle.
        unsafe {
            let me = GetCurrentProcess();
            let mut dup: HANDLE = 0;
            if DuplicateHandle(me, self.handle, me, &mut dup, access, inheritable as BOOL, 0) == 0 {
                return None;
            }
            Some(dup)
        }
    }

    pub fn handle(&self) -> HANDLE {
        self.handle
    }

    pub fn as_ptr(&self) -> *mut u8 {
        self.ptr
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn writable(&self) -> bool {
        self.writable
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        // SAFETY: view and handle obtained in create/open and not released yet.
        unsafe {
            UnmapViewOfFile(self.ptr as *const c_void);
            CloseHandle(self.handle);
        }
    }
}

/// Unnamed auto-reset event: the core tells the shell it has published
/// a frame (see `frame`), so the shell doesn't have to keep polling the
/// region. It reaches the core the same way as the region: inheritable
/// [`Event::share`], number on the command line and [`Event::open`] on the other side.
pub struct Event(HANDLE);

// SAFETY: an event handle can be used from any thread.
unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Event {
    pub fn create() -> Option<Event> {
        // SAFETY: no name and no attributes; failure checked.
        let h = unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) };
        (h != 0).then_some(Event(h))
    }

    /// Opens an event received from another process (duplicates the handle).
    pub fn open(handle: HANDLE) -> Option<Event> {
        if handle == 0 || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: duplicating an invalid handle just fails.
        unsafe {
            let me = GetCurrentProcess();
            let mut own: HANDLE = 0;
            (DuplicateHandle(me, handle, me, &mut own, 0, 0, DUPLICATE_SAME_ACCESS) != 0).then_some(Event(own))
        }
    }

    /// Copy for the core: it can only signal (`EVENT_MODIFY_STATE`), not wait.
    /// The caller closes it with [`close_handle`] after creating the process.
    pub fn share(&self, inheritable: bool) -> Option<HANDLE> {
        // SAFETY: our own, valid handle.
        unsafe {
            let me = GetCurrentProcess();
            let mut dup: HANDLE = 0;
            (DuplicateHandle(me, self.0, me, &mut dup, EVENT_MODIFY_STATE, inheritable as BOOL, 0) != 0).then_some(dup)
        }
    }

    pub fn signal(&self) {
        // SAFETY: our own, valid handle.
        unsafe { SetEvent(self.0) };
    }

    /// Waits for the signal for up to `ms` milliseconds (0 just checks). Consumes
    /// the signal: several frames before the wait turn into a single notice.
    pub fn wait(&self, ms: u32) -> bool {
        // SAFETY: our own, valid handle.
        unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
    }

    pub fn handle(&self) -> HANDLE {
        self.0
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: handle obtained in create/open and not closed yet.
        unsafe { CloseHandle(self.0) };
    }
}

/// Closes a handle returned by [`SharedMemory::share`] or [`Event::share`].
pub fn close_handle(handle: HANDLE) {
    if handle != 0 && handle != INVALID_HANDLE_VALUE {
        // SAFETY: the caller guarantees the handle is theirs and wasn't closed.
        unsafe { CloseHandle(handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_share_and_open_read_only() {
        let shm = SharedMemory::create(10_000).unwrap();
        // SAFETY: 10 000-byte region, mapped writable.
        unsafe { shm.as_ptr().add(9_999).write(0xAB) };
        let ro = shm.share(FILE_MAP_READ, false).unwrap();
        let other = SharedMemory::open(ro, 10_000, false).unwrap();
        close_handle(ro); // open duplicated it: the original can go away
        assert!(other.len() >= 10_000);
        // SAFETY: same as above, read-only.
        assert_eq!(unsafe { other.as_ptr().add(9_999).read() }, 0xAB);
        // A read-only handle doesn't map for writing.
        let ro = shm.share(FILE_MAP_READ, false).unwrap();
        assert!(SharedMemory::open(ro, 10_000, true).is_none());
        close_handle(ro);
    }

    #[test]
    fn open_rejects_small_or_bogus_regions() {
        let shm = SharedMemory::create(4096).unwrap();
        assert!(SharedMemory::open(shm.handle(), 1 << 20, false).is_none());
        assert!(SharedMemory::open(0, 1, false).is_none());
        assert!(SharedMemory::open(0x7FFF_FFF0, 1, false).is_none());
    }

    #[test]
    fn event_signals_once_through_a_shared_handle() {
        let shell = Event::create().unwrap();
        let h = shell.share(false).unwrap();
        let core = Event::open(h).unwrap();
        close_handle(h);
        assert!(!shell.wait(0), "começa sem sinal");
        core.signal();
        core.signal();
        assert!(shell.wait(0));
        assert!(!shell.wait(0), "reset automático: dois sinais, um aviso");
        assert!(Event::open(0).is_none());
    }
}
