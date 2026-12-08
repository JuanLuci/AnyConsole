// SPDX-License-Identifier: MIT
//! Input channel on Windows: same layout as Android ([`InputBlock`]) in an
//! anonymous file mapping. The shell creates it; the core opens it from an
//! inherited or duplicated HANDLE (see [`crate::shm`]).

use crate::shm::{FILE_MAP_READ, HANDLE, SharedMemory};
use crate::{InputBlock, MotionState, PORTS, PadState, REGION_SIZE};

pub struct Channel {
    shm: SharedMemory,
    /// Last state read with `poll`, per channel (each channel has a single reader).
    last: PadState,
}

impl Channel {
    /// Shell side: creates the region and fills in the header.
    pub fn create() -> Option<Box<Channel>> {
        let shm = SharedMemory::create(REGION_SIZE)?;
        let channel = Box::new(Channel { shm, last: PadState::default() });
        channel.block().init();
        Some(channel)
    }

    /// Core side: opens the region received from the shell, read-only.
    /// Duplicates the handle, so the caller can close its own.
    pub fn open(handle: HANDLE) -> Option<Box<Channel>> {
        let shm = SharedMemory::open(handle, REGION_SIZE, false)?;
        let channel = Box::new(Channel { shm, last: PadState::default() });
        channel.block().is_valid().then_some(channel)
    }

    /// Handle to hand to the core: read-only and, with `inheritable`,
    /// inheritable by the next process created. The caller closes it with
    /// [`crate::shm::close_handle`] after `CreateProcess`.
    pub fn share_read_only(&self, inheritable: bool) -> Option<HANDLE> {
        self.shm.share(FILE_MAP_READ, inheritable)
    }

    fn block(&self) -> &InputBlock {
        // SAFETY: the view has at least REGION_SIZE bytes, is page-aligned,
        // and lives as long as `self` exists. All fields are atomic.
        unsafe { &*(self.shm.as_ptr() as *const InputBlock) }
    }

    pub fn handle(&self) -> HANDLE {
        self.shm.handle()
    }

    pub fn write(&self, port: usize, state: &PadState) -> bool {
        if !self.shm.writable() || port >= PORTS {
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
        if !self.shm.writable() || port >= PORTS {
            return false;
        }
        self.block().motion[port].write(state);
        true
    }

    pub fn read_motion(&self, port: usize) -> Option<MotionState> {
        self.block().motion.get(port)?.read()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shm::close_handle;

    #[test]
    fn shell_writes_core_reads() {
        let shell = Channel::create().unwrap();
        let handle = shell.share_read_only(false).unwrap();
        let mut core = Channel::open(handle).unwrap();
        close_handle(handle);

        let state = PadState { time_ns: 7, buttons: 0b11, axes: [0.5, 0.0, 0.0, 0.0, 0.0, 1.0], ..Default::default() };
        assert!(shell.write(1, &state));
        assert!(core.poll(1));
        assert_eq!(*core.last(), state);
        // The core doesn't write, and a nonexistent port is refused.
        assert!(!core.write(1, &state));
        assert!(!core.poll(PORTS));
    }

    #[test]
    fn open_rejects_region_without_header() {
        let shm = SharedMemory::create(REGION_SIZE).unwrap();
        assert!(Channel::open(shm.handle()).is_none());
    }
}
