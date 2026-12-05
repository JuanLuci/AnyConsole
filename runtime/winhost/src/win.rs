// SPDX-License-Identifier: MIT
//! Declarações mínimas do Win32 e das interfaces COM do WASAPI, sem crate
//! `windows`: só o que o corehost usa. As vtables seguem a ordem dos métodos
//! em mmdeviceapi.h e audioclient.h; métodos que não usamos viram `usize`.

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

/// WAVEFORMATEX é empacotado em 1 byte (pshpack1.h): 18 bytes.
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

/// Ponteiro de interface COM com a vtable `V`. Solta a referência no Drop.
pub struct Com<V> {
    ptr: *mut c_void,
    _v: core::marker::PhantomData<V>,
}

impl<V> Com<V> {
    /// # Safety
    /// `ptr` é uma interface COM viva cuja vtable começa com `V`, e a
    /// referência passa a ser deste objeto.
    pub unsafe fn from_raw(ptr: *mut c_void) -> Option<Com<V>> {
        (!ptr.is_null()).then_some(Com { ptr, _v: core::marker::PhantomData })
    }

    pub fn raw(&self) -> *mut c_void {
        self.ptr
    }

    pub fn vtbl(&self) -> &V {
        // SAFETY: o primeiro campo de todo objeto COM é o ponteiro da vtable.
        unsafe { &**(self.ptr as *const *const V) }
    }
}

impl<V> Drop for Com<V> {
    fn drop(&mut self) {
        // SAFETY: toda vtable COM começa com IUnknown.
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

pub fn failed(hr: HRESULT) -> bool {
    hr < 0
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
