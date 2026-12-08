// SPDX-License-Identifier: MIT
//! C ABI for cores in C/C++. Declarations in `core-api/include/anyconsole_ipc.h`.

use core::ffi::c_int;

use crate::Channel;

/// Opens the channel from the fd received in `ICore::setInputChannel`.
/// Returns NULL if the fd is not a valid region.
///
/// On Windows, `fd` is the value of the mapping's HANDLE (received from the shell).
/// Windows handles only use the low 32 bits, even on 64-bit, so they fit in
/// an int (the conversion sign-extends, as the documentation says to).
#[unsafe(no_mangle)]
pub extern "C" fn aci_input_open(fd: c_int) -> *mut Channel {
    #[cfg(windows)]
    let fd = fd as isize;
    Channel::open(fd).map_or(core::ptr::null_mut(), Box::into_raw)
}

/// The `AciPadState` from anyconsole_ipc.h: only the fields before the pointer, so
/// the size an already-compiled C core expects doesn't change.
#[repr(C)]
pub struct AciPadState {
    pub time_ns: u64,
    pub buttons: u32,
    pub axes: [f32; crate::AXES],
}

/// Reads port `port` into `*out`. Returns false if the port doesn't exist or the
/// shell got stuck in the middle of a write; in that case `*out` is left untouched.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aci_input_poll(channel: *mut Channel, port: u32, out: *mut AciPadState) -> bool {
    // SAFETY: the caller guarantees pointers coming from aci_input_open and from
    // a valid PadState, used by one thread at a time.
    let (Some(channel), Some(out)) = (unsafe { channel.as_mut() }, unsafe { out.as_mut() }) else {
        return false;
    };
    if channel.poll(port as usize) {
        let s = channel.last();
        *out = AciPadState { time_ns: s.time_ns, buttons: s.buttons, axes: s.axes };
        true
    } else {
        false
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn aci_input_close(channel: *mut Channel) {
    if !channel.is_null() {
        // SAFETY: came from Box::into_raw in aci_input_open.
        drop(unsafe { Box::from_raw(channel) });
    }
}

/// Channel clock in ns (CLOCK_MONOTONIC on Android, QueryPerformanceCounter
/// on Windows), to compare with `AciPadState::time_ns`.
#[unsafe(no_mangle)]
pub extern "C" fn aci_now_ns() -> u64 {
    crate::now_ns()
}
