// SPDX-License-Identifier: MPL-2.0
//! Minimal declarations of Win32, the WASAPI COM interfaces and WGL, without
//! the `windows` crate: only what the corehost uses. The vtables follow the
//! method order in mmdeviceapi.h and audioclient.h; methods we don't use become `usize`.

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, clippy::upper_case_acronyms, dead_code)]

use core::ffi::c_void;

pub type HRESULT = i32;
pub type HANDLE = isize;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GUID(pub u32, pub u16, pub u16, pub [u8; 8]);

pub const CLSID_MMDeviceEnumerator: GUID =
    GUID(0xBCDE0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
pub const IID_IMMDeviceEnumerator: GUID =
    GUID(0xA95664D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
pub const IID_IAudioClient: GUID = GUID(0x1CB9AD4C, 0xDBFA, 0x4C32, [0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2]);
pub const IID_IAudioRenderClient: GUID =
    GUID(0xF294ACFC, 0x3146, 0x4483, [0xA7, 0xBF, 0xAD, 0xDC, 0xA7, 0xC2, 0x60, 0xE2]);

pub const COINIT_MULTITHREADED: u32 = 0;
pub const CLSCTX_ALL: u32 = 0x17;
pub const RPC_E_CHANGED_MODE: HRESULT = 0x8001_0106_u32 as i32;

pub const E_RENDER: i32 = 0; // EDataFlow::eRender
pub const E_CONSOLE: i32 = 0; // ERole::eConsole

pub const AUDCLNT_SHAREMODE_SHARED: i32 = 0;
pub const AUDCLNT_STREAMFLAGS_EVENTCALLBACK: u32 = 0x0004_0000;
pub const AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x0800_0000;
pub const AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x8000_0000;
pub const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x2;
pub const AUDCLNT_E_DEVICE_INVALIDATED: HRESULT = 0x8889_0004_u32 as i32;

pub const WAVE_FORMAT_PCM: u16 = 1;
pub const WAIT_OBJECT_0: u32 = 0;
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// WAVEFORMATEX is packed to 1 byte (pshpack1.h): 18 bytes.
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct WAVEFORMATEX {
    pub wFormatTag: u16,
    pub nChannels: u16,
    pub nSamplesPerSec: u32,
    pub nAvgBytesPerSec: u32,
    pub nBlockAlign: u16,
    pub wBitsPerSample: u16,
    pub cbSize: u16,
}

#[repr(C)]
pub struct IUnknownVtbl {
    pub QueryInterface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
    pub Release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
pub struct IMMDeviceEnumeratorVtbl {
    pub base: IUnknownVtbl,
    pub EnumAudioEndpoints: usize,
    pub GetDefaultAudioEndpoint: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> HRESULT,
    pub GetDevice: usize,
    pub RegisterEndpointNotificationCallback: usize,
    pub UnregisterEndpointNotificationCallback: usize,
}

#[repr(C)]
pub struct IMMDeviceVtbl {
    pub base: IUnknownVtbl,
    pub Activate: unsafe extern "system" fn(*mut c_void, *const GUID, u32, *mut c_void, *mut *mut c_void) -> HRESULT,
    pub OpenPropertyStore: usize,
    pub GetId: usize,
    pub GetState: usize,
}

#[repr(C)]
pub struct IAudioClientVtbl {
    pub base: IUnknownVtbl,
    pub Initialize:
        unsafe extern "system" fn(*mut c_void, i32, u32, i64, i64, *const WAVEFORMATEX, *const GUID) -> HRESULT,
    pub GetBufferSize: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    pub GetStreamLatency: usize,
    pub GetCurrentPadding: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    pub IsFormatSupported: usize,
    pub GetMixFormat: unsafe extern "system" fn(*mut c_void, *mut *mut WAVEFORMATEX) -> HRESULT,
    pub GetDevicePeriod: unsafe extern "system" fn(*mut c_void, *mut i64, *mut i64) -> HRESULT,
    pub Start: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    pub Stop: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    pub Reset: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    pub SetEventHandle: unsafe extern "system" fn(*mut c_void, HANDLE) -> HRESULT,
    pub GetService: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct IAudioRenderClientVtbl {
    pub base: IUnknownVtbl,
    pub GetBuffer: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u8) -> HRESULT,
    pub ReleaseBuffer: unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT,
}

/// COM interface pointer with vtable `V`. Releases the reference on Drop.
pub struct Com<V> {
    ptr: *mut c_void,
    _v: core::marker::PhantomData<V>,
}

impl<V> Com<V> {
    /// # Safety
    /// `ptr` is a live COM interface whose vtable starts with `V`, and the
    /// reference now belongs to this object.
    pub unsafe fn from_raw(ptr: *mut c_void) -> Option<Com<V>> {
        (!ptr.is_null()).then_some(Com { ptr, _v: core::marker::PhantomData })
    }

    pub fn raw(&self) -> *mut c_void {
        self.ptr
    }

    pub fn vtbl(&self) -> &V {
        // SAFETY: the first field of every COM object is the vtable pointer.
        unsafe { &**(self.ptr as *const *const V) }
    }
}

impl<V> Drop for Com<V> {
    fn drop(&mut self) {
        // SAFETY: every COM vtable starts with IUnknown.
        unsafe { ((**(self.ptr as *const *const IUnknownVtbl)).Release)(self.ptr) };
    }
}

#[link(name = "ole32")]
unsafe extern "system" {
    pub fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> HRESULT;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        clsid: *const GUID,
        outer: *mut c_void,
        context: u32,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT;
    pub fn CoTaskMemFree(ptr: *mut c_void);
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn CreateEventW(attributes: *mut c_void, manual_reset: i32, initial: i32, name: *const u16) -> HANDLE;
    pub fn WaitForSingleObject(handle: HANDLE, ms: u32) -> u32;
    pub fn CloseHandle(handle: HANDLE) -> i32;
    pub fn GetProcAddress(module: *mut c_void, name: *const core::ffi::c_char) -> *mut c_void;
}

#[link(name = "avrt")]
unsafe extern "system" {
    pub fn AvSetMmThreadCharacteristicsW(task: *const u16, index: *mut u32) -> HANDLE;
    pub fn AvRevertMmThreadCharacteristics(handle: HANDLE) -> i32;
}

#[link(name = "winmm")]
unsafe extern "system" {
    pub fn timeBeginPeriod(ms: u32) -> u32;
    pub fn timeEndPeriod(ms: u32) -> u32;
}

// ---- Hidden window and WGL (hardware rendering, see hw.rs) ----

pub type HWND = isize;
pub type HDC = isize;
pub type HGLRC = isize;
pub type WNDPROC = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

pub const CS_OWNDC: u32 = 0x0020;
pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_CLOSE: u32 = 0x0010;

pub const PFD_DRAW_TO_WINDOW: u32 = 0x4;
pub const PFD_SUPPORT_OPENGL: u32 = 0x20;
pub const PFD_DOUBLEBUFFER: u32 = 0x1;
pub const PFD_TYPE_RGBA: u8 = 0;

pub const WGL_CONTEXT_MAJOR_VERSION_ARB: i32 = 0x2091;
pub const WGL_CONTEXT_MINOR_VERSION_ARB: i32 = 0x2092;
pub const WGL_CONTEXT_FLAGS_ARB: i32 = 0x2094;
pub const WGL_CONTEXT_PROFILE_MASK_ARB: i32 = 0x9126;
pub const WGL_CONTEXT_DEBUG_BIT_ARB: i32 = 0x1;
pub const WGL_CONTEXT_CORE_PROFILE_BIT_ARB: i32 = 0x1;
pub const WGL_CONTEXT_COMPATIBILITY_PROFILE_BIT_ARB: i32 = 0x2;

pub type WglCreateContextAttribsArb = unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC;

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: isize,
    pub hIcon: isize,
    pub hCursor: isize,
    pub hbrBackground: isize,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: isize,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: usize,
    pub lParam: isize,
    pub time: u32,
    pub pt: [i32; 2],
    pub lPrivate: u32,
}

#[repr(C)]
#[derive(Default)]
pub struct PIXELFORMATDESCRIPTOR {
    pub nSize: u16,
    pub nVersion: u16,
    pub dwFlags: u32,
    pub iPixelType: u8,
    pub cColorBits: u8,
    pub cRedBits: u8,
    pub cRedShift: u8,
    pub cGreenBits: u8,
    pub cGreenShift: u8,
    pub cBlueBits: u8,
    pub cBlueShift: u8,
    pub cAlphaBits: u8,
    pub cAlphaShift: u8,
    pub cAccumBits: u8,
    pub cAccumRedBits: u8,
    pub cAccumGreenBits: u8,
    pub cAccumBlueBits: u8,
    pub cAccumAlphaBits: u8,
    pub cDepthBits: u8,
    pub cStencilBits: u8,
    pub cAuxBuffers: u8,
    pub iLayerType: u8,
    pub bReserved: u8,
    pub dwLayerMask: u32,
    pub dwVisibleMask: u32,
    pub dwDamageMask: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterClassExW(class: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HWND,
        menu: isize,
        instance: isize,
        param: *mut c_void,
    ) -> HWND;
    pub fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
    pub fn DestroyWindow(hwnd: HWND) -> i32;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    pub fn DispatchMessageW(msg: *const MSG) -> isize;
    pub fn PostMessageW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> i32;
    pub fn PostQuitMessage(code: i32);
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> isize;
    pub fn GetShortPathNameW(long: *const u16, short: *mut u16, len: u32) -> u32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn ChoosePixelFormat(dc: HDC, pfd: *const PIXELFORMATDESCRIPTOR) -> i32;
    pub fn SetPixelFormat(dc: HDC, format: i32, pfd: *const PIXELFORMATDESCRIPTOR) -> i32;
}

#[link(name = "opengl32")]
unsafe extern "system" {
    pub fn wglCreateContext(dc: HDC) -> HGLRC;
    pub fn wglDeleteContext(ctx: HGLRC) -> i32;
    pub fn wglMakeCurrent(dc: HDC, ctx: HGLRC) -> i32;
    pub fn wglGetProcAddress(name: *const core::ffi::c_char) -> *const c_void;
}

pub fn failed(hr: HRESULT) -> bool {
    hr < 0
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// A path that works both for a core that opens the file with the CRT's `fopen`
/// (ANSI code page) and for one that uses our VFS (UTF-8): ASCII only.
/// With accents (or anything else non-ASCII), it swaps in the Windows 8.3 short
/// name, which is stored in the file system and doesn't change over time. A volume
/// without short names (or a file that doesn't exist yet) returns the path as it
/// came, and then only cores with VFS find it.
pub fn ascii_path(path: &std::path::Path) -> std::path::PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    if path.as_os_str().to_str().is_some_and(|s| s.is_ascii()) {
        return path.to_path_buf();
    }
    let long: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut buf = vec![0u16; 512];
    loop {
        // SAFETY: `long` ends in 0 and `buf` has the size passed.
        let n = unsafe { GetShortPathNameW(long.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 {
            return path.to_path_buf();
        }
        if n > buf.len() {
            buf.resize(n, 0);
            continue;
        }
        let short = std::path::PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
        return if short.as_os_str().to_str().is_some_and(|s| s.is_ascii()) { short } else { path.to_path_buf() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_path_keeps_ascii_and_shortens_accents() {
        let plain = std::path::Path::new(r"C:\jogos\mario.gba");
        assert_eq!(ascii_path(plain), plain, "ASCII goes through as is, whether it exists or not");

        let dir = std::env::temp_dir().join(format!("anyconsole-ação-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rom = dir.join("coração.gba");
        std::fs::write(&rom, b"rom").unwrap();
        let got = ascii_path(&rom);
        // Without short names on the volume, the original comes back; with them, ASCII only and the same file.
        if got != rom {
            assert!(got.to_str().unwrap().is_ascii(), "{}", got.display());
            assert_eq!(std::fs::read(&got).unwrap(), b"rom");
        }
        assert_eq!(ascii_path(&dir.join("não-existe.gba")), dir.join("não-existe.gba"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
