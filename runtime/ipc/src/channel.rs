// SPDX-License-Identifier: MIT
//! Mapped ashmem region: the shell side creates it, the core side opens it.

use core::ffi::{c_int, c_void};
use core::ptr;

use crate::sys::android::*;
use crate::{InputBlock, MotionState, PORTS, PadState, REGION_SIZE};

pub struct Channel {
    fd: c_int,
    ptr: *mut c_void,
    writable: bool,
    /// Last state read with `poll`, per channel (each channel has a single reader).
    last: PadState,
}

// SAFETY: the Channel owns the mapping and the fd; it can move between threads,
// as long as one thread at a time uses it (which &mut / Mutex already ensure).
unsafe impl Send for Channel {}

impl Channel {
    /// Shell side: creates the region, fills in the header and locks the fd to
    /// read-only. The shell's mapping stays writable, but any new mapping
    /// (the core's) can only read.
    pub fn create() -> Option<Box<Channel>> {
        // SAFETY: system calls with valid arguments; every failure is
        // handled and whatever was opened is closed.
        unsafe {
            let fd = ASharedMemory_create(c"anyconsole-input".as_ptr(), REGION_SIZE);
            if fd < 0 {
                return None;
            }
            let ptr = mmap(ptr::null_mut(), REGION_SIZE, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
            if ptr == MAP_FAILED {
                close(fd);
                return None;
            }
            let channel = Box::new(Channel { fd, ptr, writable: true, last: PadState::default() });
            channel.block().init();
            if ASharedMemory_setProt(fd, PROT_READ) != 0 {
                return None; // Drop closes everything
            }
            Some(channel)
        }
    }

    /// Core side: opens the region received over AIDL. Duplicates the fd, so
    /// the caller can close its own.
    pub fn open(fd: c_int) -> Option<Box<Channel>> {
        // SAFETY: same as above; the region is only used after validating size and header.
        unsafe {
            let own = fcntl(fd, F_DUPFD_CLOEXEC, 0);
            if own < 0 {
                return None;
            }
            if ASharedMemory_getSize(own) < REGION_SIZE {
                close(own);
                return None;
            }
            let ptr = mmap(ptr::null_mut(), REGION_SIZE, PROT_READ, MAP_SHARED, own, 0);
            if ptr == MAP_FAILED {
                close(own);
                return None;
            }
            let channel = Box::new(Channel { fd: own, ptr, writable: false, last: PadState::default() });
            if !channel.block().is_valid() {
                return None;
            }
            Some(channel)
        }
    }

    fn block(&self) -> &InputBlock {
        // SAFETY: `ptr` is a page-aligned mapping of REGION_SIZE bytes, alive
        // as long as `self` exists. All fields are atomic, so concurrent
        // access from the other process is well defined.
        unsafe { &*(self.ptr as *const InputBlock) }
    }

    pub fn fd(&self) -> c_int {
        self.fd
    }

    pub fn write(&self, port: usize, state: &PadState) -> bool {
        if !self.writable || port >= PORTS {
            return false;
        }
        self.block().slots[port].write(state);
        true
    }

    /// Reads the port and stores the result in [`Channel::last`].
    pub fn poll(&mut self, port: usize) -> bool {
        if port >= PORTS {
            return false;
        }
        match self.block().slots[port].read() {
            Some(state) => {
                self.last = state;
                true
            }
            None => false,
        }
    }

    pub fn last(&self) -> &PadState {
        &self.last
    }

    pub fn write_motion(&self, port: usize, state: &MotionState) -> bool {
        if !self.writable || port >= PORTS {
            return false;
        }
        self.block().motion[port].write(state);
        true
    }

    pub fn read_motion(&self, port: usize) -> Option<MotionState> {
        self.block().motion.get(port)?.read()
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        // SAFETY: ptr and fd were obtained in create/open and not released yet.
        unsafe {
            munmap(self.ptr, REGION_SIZE);
            close(self.fd);
        }
    }
}
