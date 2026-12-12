// SPDX-License-Identifier: MPL-2.0
//! The part of the libretro API (libretro.h, API_VERSION 1) the adapter uses, and
//! loading a core through dlopen (Android) or LoadLibraryExW (Windows).

#[cfg(target_os = "android")]
use core::ffi::CStr;
use core::ffi::{c_char, c_int, c_uint, c_void};

pub const API_VERSION: c_uint = 1;

pub const DEVICE_JOYPAD: c_uint = 1;
pub const DEVICE_LIGHTGUN: c_uint = 4;
pub const DEVICE_ANALOG: c_uint = 5;
pub const DEVICE_POINTER: c_uint = 6;
pub const DEVICE_ID_POINTER_X: c_uint = 0;
pub const DEVICE_ID_POINTER_Y: c_uint = 1;
pub const DEVICE_ID_POINTER_PRESSED: c_uint = 2;
pub const DEVICE_ID_POINTER_COUNT: c_uint = 3;
pub const DEVICE_ID_POINTER_IS_OFFSCREEN: c_uint = 15;
pub const DEVICE_ID_LIGHTGUN_TRIGGER: c_uint = 2;
pub const DEVICE_ID_LIGHTGUN_AUX_A: c_uint = 3;
pub const DEVICE_ID_LIGHTGUN_AUX_B: c_uint = 4;
pub const DEVICE_ID_LIGHTGUN_START: c_uint = 6;
pub const DEVICE_ID_LIGHTGUN_SELECT: c_uint = 7;
pub const DEVICE_ID_LIGHTGUN_AUX_C: c_uint = 8;
pub const DEVICE_ID_LIGHTGUN_DPAD_UP: c_uint = 9;
pub const DEVICE_ID_LIGHTGUN_DPAD_DOWN: c_uint = 10;
pub const DEVICE_ID_LIGHTGUN_DPAD_LEFT: c_uint = 11;
pub const DEVICE_ID_LIGHTGUN_DPAD_RIGHT: c_uint = 12;
pub const DEVICE_ID_LIGHTGUN_SCREEN_X: c_uint = 13;
pub const DEVICE_ID_LIGHTGUN_SCREEN_Y: c_uint = 14;
pub const DEVICE_ID_LIGHTGUN_IS_OFFSCREEN: c_uint = 15;
pub const DEVICE_ID_LIGHTGUN_RELOAD: c_uint = 16;
pub const DEVICE_INDEX_ANALOG_LEFT: c_uint = 0;
pub const DEVICE_INDEX_ANALOG_RIGHT: c_uint = 1;
pub const DEVICE_ID_ANALOG_X: c_uint = 0;
pub const DEVICE_ID_ANALOG_Y: c_uint = 1;
pub const DEVICE_ID_JOYPAD_MASK: c_uint = 256;

pub const MEMORY_SAVE_RAM: c_uint = 0;

pub const ENV_SHUTDOWN: c_uint = 7;
pub const ENV_GET_CAN_DUPE: c_uint = 3;
pub const ENV_GET_SYSTEM_DIRECTORY: c_uint = 9;
pub const ENV_SET_PIXEL_FORMAT: c_uint = 10;
pub const ENV_GET_VARIABLE_UPDATE: c_uint = 17;
pub const ENV_GET_SAVE_DIRECTORY: c_uint = 31;
pub const ENV_SET_SYSTEM_AV_INFO: c_uint = 32;
pub const ENV_SET_GEOMETRY: c_uint = 37;
pub const ENV_SET_PERFORMANCE_LEVEL: c_uint = 8;
pub const ENV_SET_INPUT_DESCRIPTORS: c_uint = 11;
pub const ENV_GET_VARIABLE: c_uint = 15;
pub const ENV_SET_VARIABLES: c_uint = 16;
pub const ENV_SET_SUPPORT_NO_GAME: c_uint = 18;
pub const ENV_GET_LOG_INTERFACE: c_uint = 27;
pub const ENV_GET_CORE_ASSETS_DIRECTORY: c_uint = 30;
pub const ENV_SET_CONTROLLER_INFO: c_uint = 35;
pub const ENV_SET_MEMORY_MAPS: c_uint = 36 | 0x10000; // EXPERIMENTAL
pub const ENV_GET_LANGUAGE: c_uint = 39;
pub const ENV_GET_RUMBLE_INTERFACE: c_uint = 23;
pub const ENV_GET_SENSOR_INTERFACE: c_uint = 25 | 0x10000; // EXPERIMENTAL
pub const ENV_SET_DISK_CONTROL_INTERFACE: c_uint = 13;
pub const ENV_GET_DISK_CONTROL_INTERFACE_VERSION: c_uint = 57;
pub const ENV_SET_DISK_CONTROL_EXT_INTERFACE: c_uint = 58;
pub const ENV_GET_VFS_INTERFACE: c_uint = 45 | 0x10000; // EXPERIMENTAL
pub const ENV_GET_AUDIO_VIDEO_ENABLE: c_uint = 47 | 0x10000; // EXPERIMENTAL
pub const ENV_GET_INPUT_BITMASKS: c_uint = 51 | 0x10000; // EXPERIMENTAL
pub const ENV_GET_CORE_OPTIONS_VERSION: c_uint = 52;
pub const ENV_SET_HW_RENDER: c_uint = 14;
pub const ENV_GET_PREFERRED_HW_RENDER: c_uint = 56;
pub const ENV_GET_HW_RENDER_INTERFACE: c_uint = 41 | 0x10000; // EXPERIMENTAL
pub const ENV_SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE: c_uint = 43 | 0x10000; // EXPERIMENTAL
pub const ENV_GET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE_SUPPORT: c_uint = 73 | 0x10000; // EXPERIMENTAL

/// video_refresh `data` when the frame is in the core's framebuffer
/// (hardware rendering): `RETRO_HW_FRAME_BUFFER_VALID`, `(void*)-1`.
pub const HW_FRAME_BUFFER_VALID: *const c_void = usize::MAX as *const c_void;

// enum retro_hw_context_type
pub const HW_CONTEXT_NONE: u32 = 0;
pub const HW_CONTEXT_OPENGL: u32 = 1;
pub const HW_CONTEXT_OPENGLES2: u32 = 2;
pub const HW_CONTEXT_OPENGL_CORE: u32 = 3;
pub const HW_CONTEXT_OPENGLES3: u32 = 4;
/// GLES at the version given by version_major/version_minor.
pub const HW_CONTEXT_OPENGLES_VERSION: u32 = 5;
pub const HW_CONTEXT_VULKAN: u32 = 6;

pub const PIXEL_FORMAT_0RGB1555: u32 = 0;
pub const PIXEL_FORMAT_XRGB8888: u32 = 1;
pub const PIXEL_FORMAT_RGB565: u32 = 2;

pub type EnvironmentFn = unsafe extern "C" fn(cmd: c_uint, data: *mut c_void) -> bool;
pub type VideoRefreshFn = unsafe extern "C" fn(data: *const c_void, width: c_uint, height: c_uint, pitch: usize);
pub type AudioSampleFn = unsafe extern "C" fn(left: i16, right: i16);
pub type AudioSampleBatchFn = unsafe extern "C" fn(data: *const i16, frames: usize) -> usize;
pub type InputPollFn = unsafe extern "C" fn();
pub type InputStateFn = unsafe extern "C" fn(port: c_uint, device: c_uint, index: c_uint, id: c_uint) -> i16;

#[repr(C)]
pub struct SystemInfo {
    pub library_name: *const c_char,
    pub library_version: *const c_char,
    pub valid_extensions: *const c_char,
    pub need_fullpath: bool,
    pub block_extract: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GameGeometry {
    pub base_width: c_uint,
    pub base_height: c_uint,
    pub max_width: c_uint,
    pub max_height: c_uint,
    pub aspect_ratio: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemTiming {
    pub fps: f64,
    pub sample_rate: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemAvInfo {
    pub geometry: GameGeometry,
    pub timing: SystemTiming,
}

#[repr(C)]
pub struct GameInfo {
    pub path: *const c_char,
    pub data: *const c_void,
    pub size: usize,
    pub meta: *const c_char,
}

/// retro_variable: SET_VARIABLES (list terminated by a NULL key) and GET_VARIABLE.
#[repr(C)]
pub struct RetroVariable {
    pub key: *const c_char,
    pub value: *const c_char,
}

/// retro_log_callback: the frontend fills it in with the log function (variadic).
#[repr(C)]
pub struct RetroLogCallback {
    pub log: unsafe extern "C" fn(level: c_int, fmt: *const c_char, ...),
}

pub type HwContextResetFn = unsafe extern "C" fn();
/// Returns the FBO where the core draws the frame (uintptr_t).
pub type HwGetCurrentFramebufferFn = unsafe extern "C" fn() -> usize;
/// retro_proc_address_t: generic function pointer (NULL = doesn't exist).
pub type ProcAddressFn = Option<unsafe extern "C" fn()>;
pub type HwGetProcAddressFn = unsafe extern "C" fn(sym: *const c_char) -> ProcAddressFn;

/// retro_hw_render_callback (SET_HW_RENDER). The core fills in the context
/// type, the version and its callbacks; the frontend fills in
/// `get_current_framebuffer` and `get_proc_address`.
/// `retro_disk_control_ext_callback`: disk swapping. The old interface
/// (`retro_disk_control_callback`) is just the first 7 fields.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DiskControl {
    pub set_eject_state: Option<unsafe extern "C" fn(bool) -> bool>,
    pub get_eject_state: Option<unsafe extern "C" fn() -> bool>,
    pub get_image_index: Option<unsafe extern "C" fn() -> c_uint>,
    pub set_image_index: Option<unsafe extern "C" fn(c_uint) -> bool>,
    pub get_num_images: Option<unsafe extern "C" fn() -> c_uint>,
    pub replace_image_index: Option<unsafe extern "C" fn(c_uint, *const GameInfo) -> bool>,
    pub add_image_index: Option<unsafe extern "C" fn() -> bool>,
    pub set_initial_image: Option<unsafe extern "C" fn(c_uint, *const c_char) -> bool>,
    pub get_image_path: Option<unsafe extern "C" fn(c_uint, *mut c_char, usize) -> bool>,
    pub get_image_label: Option<unsafe extern "C" fn(c_uint, *mut c_char, usize) -> bool>,
}

/// Fields of the old disk swapping interface.
pub const DISK_CONTROL_BASIC_FIELDS: usize = 7;

/// `retro_cheat_reset` and `retro_cheat_set(index, enabled, code)`.
pub type CheatResetFn = unsafe extern "C" fn();
pub type CheatSetFn = unsafe extern "C" fn(c_uint, bool, *const c_char);

/// `retro_rumble_interface`: the core calls it to turn rumble on and off.
/// `effect` 0 is the strong motor, 1 the weak one; strength from 0 to 65535.
#[repr(C)]
pub struct RumbleInterface {
    pub set_rumble_state: Option<unsafe extern "C" fn(port: c_uint, effect: c_uint, strength: u16) -> bool>,
}

/// `retro_sensor_interface`: the core turns the accelerometer and gyroscope
/// of a port on (`set_sensor_state`, a `SENSOR_*` action) and reads them
/// (`get_sensor_input`, a `SENSOR_ID_*`): g and rad/s.
#[repr(C)]
pub struct SensorInterface {
    pub set_sensor_state: Option<unsafe extern "C" fn(port: c_uint, action: c_uint, rate: c_uint) -> bool>,
    pub get_sensor_input: Option<unsafe extern "C" fn(port: c_uint, id: c_uint) -> f32>,
}

pub const SENSOR_ACCELEROMETER_ENABLE: c_uint = 0;
pub const SENSOR_GYROSCOPE_ENABLE: c_uint = 2;
/// Ids for `get_sensor_input`: accelerometer x, y, z, then gyroscope x, y, z.
pub const SENSOR_ID_GYROSCOPE_X: c_uint = 3;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HwRenderCallback {
    pub context_type: u32,
    /// Called with the context current right after it is created (or recreated).
    pub context_reset: Option<HwContextResetFn>,
    pub get_current_framebuffer: Option<HwGetCurrentFramebufferFn>,
    pub get_proc_address: Option<HwGetProcAddressFn>,
    pub depth: bool,
    pub stencil: bool,
    /// true (the GL default): row 0 of the FBO is the bottom of the image.
    pub bottom_left_origin: bool,
    pub version_major: c_uint,
    pub version_minor: c_uint,
    pub cache_context: bool,
    /// Called with the context current before destroying it.
    pub context_destroy: Option<HwContextResetFn>,
    pub debug_context: bool,
}

/// Functions exported by a libretro core.
pub struct CoreLib {
    #[cfg_attr(not(any(target_os = "android", windows)), allow(dead_code))]
    handle: *mut c_void,
    pub init: unsafe extern "C" fn(),
    pub deinit: unsafe extern "C" fn(),
    pub api_version: unsafe extern "C" fn() -> c_uint,
    pub get_system_info: unsafe extern "C" fn(*mut SystemInfo),
    pub get_system_av_info: unsafe extern "C" fn(*mut SystemAvInfo),
    pub set_environment: unsafe extern "C" fn(EnvironmentFn),
    pub set_video_refresh: unsafe extern "C" fn(VideoRefreshFn),
    pub set_audio_sample: unsafe extern "C" fn(AudioSampleFn),
    pub set_audio_sample_batch: unsafe extern "C" fn(AudioSampleBatchFn),
    pub set_input_poll: unsafe extern "C" fn(InputPollFn),
    pub set_input_state: unsafe extern "C" fn(InputStateFn),
    pub set_controller_port_device: unsafe extern "C" fn(c_uint, c_uint),
    pub run: unsafe extern "C" fn(),
    pub serialize_size: unsafe extern "C" fn() -> usize,
    pub serialize: unsafe extern "C" fn(*mut c_void, usize) -> bool,
    pub unserialize: unsafe extern "C" fn(*const c_void, usize) -> bool,
    pub load_game: unsafe extern "C" fn(*const GameInfo) -> bool,
    pub unload_game: unsafe extern "C" fn(),
    pub get_memory_data: unsafe extern "C" fn(c_uint) -> *mut c_void,
    pub get_memory_size: unsafe extern "C" fn(c_uint) -> usize,
}

// SAFETY: the core's functions are only called with the session lock held.
unsafe impl Send for CoreLib {}

#[cfg(target_os = "android")]
impl CoreLib {
    /// dlopen by name (e.g. "libmgba_libretro.so"). The linker searches the
    /// app's namespace, which includes the APK's own libs.
    pub fn open(name: &CStr) -> Result<CoreLib, String> {
        use crate::android::{RTLD_NOW, dlerror, dlopen, dlsym};

        // SAFETY: valid zero-terminated name.
        let handle = unsafe { dlopen(name.as_ptr(), RTLD_NOW) };
        if handle.is_null() {
            return Err(format!("dlopen({name:?}): {}", last_dl_error(unsafe { dlerror() })));
        }

        macro_rules! sym {
            ($name:literal) => {{
                // SAFETY: valid handle; the symbol has the libretro.h signature.
                let p = unsafe { dlsym(handle, concat!($name, "\0").as_ptr().cast()) };
                if p.is_null() {
                    return Err(format!("símbolo ausente: {}", $name));
                }
                unsafe { core::mem::transmute::<*mut c_void, _>(p) }
            }};
        }

        Ok(CoreLib {
            handle,
            init: sym!("retro_init"),
            deinit: sym!("retro_deinit"),
            api_version: sym!("retro_api_version"),
            get_system_info: sym!("retro_get_system_info"),
            get_system_av_info: sym!("retro_get_system_av_info"),
            set_environment: sym!("retro_set_environment"),
            set_video_refresh: sym!("retro_set_video_refresh"),
            set_audio_sample: sym!("retro_set_audio_sample"),
            set_audio_sample_batch: sym!("retro_set_audio_sample_batch"),
            set_input_poll: sym!("retro_set_input_poll"),
            set_input_state: sym!("retro_set_input_state"),
            set_controller_port_device: sym!("retro_set_controller_port_device"),
            run: sym!("retro_run"),
            serialize_size: sym!("retro_serialize_size"),
            serialize: sym!("retro_serialize"),
            unserialize: sym!("retro_unserialize"),
            load_game: sym!("retro_load_game"),
            unload_game: sym!("retro_unload_game"),
            get_memory_data: sym!("retro_get_memory_data"),
            get_memory_size: sym!("retro_get_memory_size"),
        })
    }

    pub fn handle(&self) -> *mut c_void {
        self.handle
    }

    /// Hands the process's JavaVM to a core that uses JNI on its own.
    /// Play! creates the emulation thread in `retro_init` and attaches it to the
    /// VM (`Framework::CJavaVM::AttachCurrentThread`); without the VM, the thread
    /// reads a null pointer. In the Play! app the VM arrives through its own
    /// JNI_OnLoad, which the libretro build lacks. A core without the symbol is
    /// left alone.
    pub fn give_java_vm(&self, vm: *mut c_void) {
        use crate::android::dlsym;
        if vm.is_null() {
            return;
        }
        // SAFETY: valid handle; the symbol is `void SetJavaVM(JavaVM*)` from
        // the Play! framework (Framework/Android/JavaVM.h).
        unsafe {
            let p = dlsym(self.handle, c"_ZN9Framework7CJavaVM9SetJavaVMEP7_JavaVM".as_ptr());
            if !p.is_null() {
                let set = core::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void)>(p);
                set(vm);
            }
        }
    }

    /// `retro_reset`, if the core exports it (it's mandatory in the API, but not
    /// every core really implements it).
    pub fn cheat_fns(&self) -> Option<(CheatResetFn, CheatSetFn)> {
        use crate::android::dlsym;
        // SAFETY: valid handle; the signatures are the libretro API's.
        unsafe {
            let reset = dlsym(self.handle, c"retro_cheat_reset".as_ptr());
            let set = dlsym(self.handle, c"retro_cheat_set".as_ptr());
            if reset.is_null() || set.is_null() {
                return None;
            }
            Some((
                core::mem::transmute::<*mut c_void, CheatResetFn>(reset),
                core::mem::transmute::<*mut c_void, CheatSetFn>(set),
            ))
        }
    }

    pub fn reset_fn(&self) -> Option<unsafe extern "C" fn()> {
        use crate::android::dlsym;
        // SAFETY: valid handle; the signature is the libretro API's.
        unsafe {
            let p = dlsym(self.handle, c"retro_reset".as_ptr());
            (!p.is_null()).then(|| core::mem::transmute::<*mut c_void, unsafe extern "C" fn()>(p))
        }
    }
}

/// Windows: the core is a DLL (e.g. `mgba_libretro.dll`), loaded by path
/// with LoadLibraryExW. The DLL is never unloaded: the core process
/// (`anyconsole-corehost.exe`) runs one session and exits, as on Android.
#[cfg(windows)]
#[allow(clippy::missing_transmute_annotations)]
impl CoreLib {
    pub fn open(path: &std::path::Path) -> Result<CoreLib, String> {
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
            fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
            fn GetLastError() -> u32;
        }
        // Looks for the DLL's dependencies in its own folder, not the executable's.
        const LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR: u32 = 0x100;
        const LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: u32 = 0x1000;

        let abs = std::path::absolute(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let wide: Vec<u16> = abs.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: zero-terminated absolute path.
        let handle = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                core::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        };
        if handle.is_null() {
            // SAFETY: no arguments.
            return Err(format!("LoadLibraryExW({}): erro {}", abs.display(), unsafe { GetLastError() }));
        }

        macro_rules! sym {
            ($name:literal) => {{
                // SAFETY: valid handle; the symbol has the libretro.h signature.
                let p = unsafe { GetProcAddress(handle, concat!($name, "\0").as_ptr().cast()) };
                if p.is_null() {
                    return Err(format!("símbolo ausente: {}", $name));
                }
                unsafe { core::mem::transmute::<*mut c_void, _>(p) }
            }};
        }

        Ok(CoreLib {
            handle,
            init: sym!("retro_init"),
            deinit: sym!("retro_deinit"),
            api_version: sym!("retro_api_version"),
            get_system_info: sym!("retro_get_system_info"),
            get_system_av_info: sym!("retro_get_system_av_info"),
            set_environment: sym!("retro_set_environment"),
            set_video_refresh: sym!("retro_set_video_refresh"),
            set_audio_sample: sym!("retro_set_audio_sample"),
            set_audio_sample_batch: sym!("retro_set_audio_sample_batch"),
            set_input_poll: sym!("retro_set_input_poll"),
            set_input_state: sym!("retro_set_input_state"),
            set_controller_port_device: sym!("retro_set_controller_port_device"),
            run: sym!("retro_run"),
            serialize_size: sym!("retro_serialize_size"),
            serialize: sym!("retro_serialize"),
            unserialize: sym!("retro_unserialize"),
            load_game: sym!("retro_load_game"),
            unload_game: sym!("retro_unload_game"),
            get_memory_data: sym!("retro_get_memory_data"),
            get_memory_size: sym!("retro_get_memory_size"),
        })
    }

    /// The DLL's HMODULE, for looking up optional symbols (e.g. `retro_reset`).
    pub fn handle(&self) -> *mut c_void {
        self.handle
    }
}

#[cfg(target_os = "android")]
fn last_dl_error(msg: *const c_char) -> String {
    if msg.is_null() {
        "erro desconhecido".into()
    } else {
        // SAFETY: dlerror returns a valid C string.
        unsafe { CStr::from_ptr(msg) }.to_string_lossy().into_owned()
    }
}

/// Converts a RetroPad button (RETRO_DEVICE_ID_JOYPAD_*) to the AnyConsole
/// bit (ICore.BUTTON_*).
///
/// The RetroPad follows the SNES layout (B at the bottom, A on the right, Y on
/// the left, X on top). AnyConsole follows Android (A at the bottom, B on the
/// right, X on the left, Y on top). The mapping is by physical position, not by letter.
pub fn joypad_bit(id: c_uint) -> u32 {
    match id {
        0 => 16,     // B (bottom)    -> BUTTON_A
        1 => 64,     // Y (left)      -> BUTTON_X
        2 => 32768,  // SELECT
        3 => 16384,  // START
        4 => 1,      // UP
        5 => 2,      // DOWN
        6 => 4,      // LEFT
        7 => 8,      // RIGHT
        8 => 32,     // A (right)     -> BUTTON_B
        9 => 128,    // X (top)       -> BUTTON_Y
        10 => 256,   // L
        11 => 512,   // R
        12 => 1024,  // L2
        13 => 2048,  // R2
        14 => 4096,  // L3
        15 => 8192,  // R3
        _ => 0,
    }
}

pub const DEVICE_INDEX_ANALOG_BUTTON: c_uint = 2;
pub const DEVICE_ID_JOYPAD_L2: c_uint = 12;
pub const DEVICE_ID_JOYPAD_R2: c_uint = 13;

/// `retro_input_state` answer for a controller with the bits [buttons]
/// (ICore.BUTTON_*) and the axes [axes] (left stick X/Y, right stick X/Y,
/// L2/R2 triggers; Y grows downwards, as in libretro).
///
/// Analog button (`RETRO_DEVICE_INDEX_ANALOG_BUTTON`, the GameCube triggers
/// in Dolphin and the Dreamcast ones in Flycast): L2 and R2 from the axis; with
/// no axis, or for the other buttons, full when the bit is pressed, as
/// RetroArch does with a digital controller (and with the on-screen controller).
pub fn input_value(buttons: u32, axes: &[f32; 6], device: c_uint, index: c_uint, id: c_uint) -> i16 {
    let full = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0) as i16;
    // Devices may come with a subclass (RETRO_DEVICE_SUBCLASS): the base is the low byte.
    match device & 0xFF {
        DEVICE_JOYPAD if id == DEVICE_ID_JOYPAD_MASK => {
            (0..16).filter(|&i| buttons & joypad_bit(i) != 0).fold(0i16, |m, i| m | (1 << i))
        }
        DEVICE_JOYPAD => (buttons & joypad_bit(id) != 0) as i16,
        DEVICE_ANALOG
            if index <= DEVICE_INDEX_ANALOG_RIGHT && (id == DEVICE_ID_ANALOG_X || id == DEVICE_ID_ANALOG_Y) =>
        {
            full(axes[(index * 2 + id) as usize])
        }
        DEVICE_ANALOG if index == DEVICE_INDEX_ANALOG_BUTTON => {
            let axis = match id {
                DEVICE_ID_JOYPAD_L2 => axes[4],
                DEVICE_ID_JOYPAD_R2 => axes[5],
                _ => 0.0,
            };
            if axis > 0.0 {
                full(axis)
            } else if buttons & joypad_bit(id) != 0 {
                i16::MAX
            } else {
                0
            }
        }
        _ => 0,
    }
}

/// The finger on the screen, already mapped to the game frame: x and y from 0
/// to 1, whether it landed inside the image and whether it is touching.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub x: f32,
    pub y: f32,
    pub inside: bool,
    pub down: bool,
}

/// Pointer (Wii, touch screen) and light gun: the finger aims, touching the
/// image fires and touching outside it reloads (as in RetroArch on the
/// phone). Coordinates from -0x7FFF to 0x7FFF; outside the image, -0x8000. The
/// gun's extra buttons come from the controller (A, B, Y, Start, Select, D-pad).
pub fn pointer_value(buttons: u32, aim: Option<Aim>, device: c_uint, index: c_uint, id: c_uint) -> i16 {
    let coord = |f: f32| ((f * 2.0 - 1.0).clamp(-1.0, 1.0) * 32767.0) as i16;
    let pad = |joypad_id: c_uint| (buttons & joypad_bit(joypad_id) != 0) as i16;
    let a = aim.unwrap_or(Aim { x: 0.0, y: 0.0, inside: false, down: false });
    match device & 0xFF {
        DEVICE_POINTER if index > 0 => 0,
        DEVICE_POINTER => match id {
            DEVICE_ID_POINTER_X if a.inside => coord(a.x),
            DEVICE_ID_POINTER_Y if a.inside => coord(a.y),
            DEVICE_ID_POINTER_X | DEVICE_ID_POINTER_Y => -0x8000,
            DEVICE_ID_POINTER_PRESSED => (a.down && a.inside) as i16,
            DEVICE_ID_POINTER_COUNT => a.down as i16,
            DEVICE_ID_POINTER_IS_OFFSCREEN => !a.inside as i16,
            _ => 0,
        },
        DEVICE_LIGHTGUN => match id {
            DEVICE_ID_LIGHTGUN_SCREEN_X if a.inside => coord(a.x),
            DEVICE_ID_LIGHTGUN_SCREEN_Y if a.inside => coord(a.y),
            DEVICE_ID_LIGHTGUN_SCREEN_X | DEVICE_ID_LIGHTGUN_SCREEN_Y => -0x8000,
            DEVICE_ID_LIGHTGUN_IS_OFFSCREEN => !a.inside as i16,
            DEVICE_ID_LIGHTGUN_TRIGGER => (a.down && a.inside) as i16,
            DEVICE_ID_LIGHTGUN_RELOAD => (a.down && !a.inside) as i16,
            DEVICE_ID_LIGHTGUN_AUX_A => pad(8),
            DEVICE_ID_LIGHTGUN_AUX_B => pad(0),
            DEVICE_ID_LIGHTGUN_AUX_C => pad(1),
            DEVICE_ID_LIGHTGUN_START => pad(3),
            DEVICE_ID_LIGHTGUN_SELECT => pad(2),
            DEVICE_ID_LIGHTGUN_DPAD_UP => pad(4),
            DEVICE_ID_LIGHTGUN_DPAD_DOWN => pad(5),
            DEVICE_ID_LIGHTGUN_DPAD_LEFT => pad(6),
            DEVICE_ID_LIGHTGUN_DPAD_RIGHT => pad(7),
            _ => 0,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedo_vira_ponteiro_e_pistola() {
        let on = Some(Aim { x: 0.5, y: 1.0, inside: true, down: true });
        assert_eq!(pointer_value(0, on, DEVICE_POINTER, 0, DEVICE_ID_POINTER_X), 0);
        assert_eq!(pointer_value(0, on, DEVICE_POINTER, 0, DEVICE_ID_POINTER_Y), 32767);
        assert_eq!(pointer_value(0, on, DEVICE_POINTER, 0, DEVICE_ID_POINTER_PRESSED), 1);
        assert_eq!(pointer_value(0, on, DEVICE_POINTER, 1, DEVICE_ID_POINTER_PRESSED), 0, "só um dedo");
        assert_eq!(pointer_value(0, on, DEVICE_LIGHTGUN, 0, DEVICE_ID_LIGHTGUN_TRIGGER), 1);
        assert_eq!(pointer_value(0, on, DEVICE_LIGHTGUN, 0, DEVICE_ID_LIGHTGUN_RELOAD), 0);
        let out = Some(Aim { x: 1.2, y: 0.5, inside: false, down: true });
        assert_eq!(pointer_value(0, out, DEVICE_LIGHTGUN, 0, DEVICE_ID_LIGHTGUN_IS_OFFSCREEN), 1);
        assert_eq!(pointer_value(0, out, DEVICE_LIGHTGUN, 0, DEVICE_ID_LIGHTGUN_RELOAD), 1);
        assert_eq!(pointer_value(0, out, DEVICE_LIGHTGUN, 0, DEVICE_ID_LIGHTGUN_TRIGGER), 0);
        assert_eq!(pointer_value(0, out, DEVICE_POINTER, 0, DEVICE_ID_POINTER_X), -0x8000);
        // No finger and no image: offscreen, nothing pressed.
        assert_eq!(pointer_value(0, None, DEVICE_LIGHTGUN, 0, DEVICE_ID_LIGHTGUN_IS_OFFSCREEN), 1);
        assert_eq!(pointer_value(0, None, DEVICE_POINTER, 0, DEVICE_ID_POINTER_PRESSED), 0);
        // The gun's Start comes from the controller.
        assert_eq!(pointer_value(joypad_bit(3), None, DEVICE_LIGHTGUN, 0, DEVICE_ID_LIGHTGUN_START), 1);
    }

    #[test]
    fn joypad_mapping_is_a_bijection_over_16_buttons() {
        let mut seen = 0u32;
        for id in 0..16 {
            let bit = joypad_bit(id);
            assert_eq!(bit.count_ones(), 1, "id {id}");
            assert_eq!(seen & bit, 0, "bit repetido no id {id}");
            seen |= bit;
        }
        assert_eq!(seen, 0xFFFF);
        assert_eq!(joypad_bit(99), 0);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn hw_render_callback_matches_libretro_h() {
        use core::mem::{offset_of, size_of};
        assert_eq!(offset_of!(HwRenderCallback, context_reset), 8);
        assert_eq!(offset_of!(HwRenderCallback, get_proc_address), 24);
        assert_eq!(offset_of!(HwRenderCallback, depth), 32);
        assert_eq!(offset_of!(HwRenderCallback, bottom_left_origin), 34);
        assert_eq!(offset_of!(HwRenderCallback, version_major), 36);
        assert_eq!(offset_of!(HwRenderCallback, cache_context), 44);
        assert_eq!(offset_of!(HwRenderCallback, context_destroy), 48);
        assert_eq!(offset_of!(HwRenderCallback, debug_context), 56);
        assert_eq!(size_of::<HwRenderCallback>(), 64);
    }

    #[test]
    fn input_value_reads_sticks_and_analog_triggers() {
        let axes = [0.5, -1.0, 0.0, 0.25, 0.0, 0.75];
        let l2 = 1024; // ICore.BUTTON_L2
        let a = 16; // ICore.BUTTON_A, the RetroPad's B
        assert_eq!(input_value(0, &axes, DEVICE_ANALOG, DEVICE_INDEX_ANALOG_LEFT, DEVICE_ID_ANALOG_X), 16383);
        assert_eq!(input_value(0, &axes, DEVICE_ANALOG, DEVICE_INDEX_ANALOG_LEFT, DEVICE_ID_ANALOG_Y), -32767);
        assert_eq!(input_value(0, &axes, DEVICE_ANALOG, DEVICE_INDEX_ANALOG_RIGHT, DEVICE_ID_ANALOG_Y), 8191);
        // R2 from the axis; L2 with no axis uses the bit (digital controller, touch).
        assert_eq!(input_value(0, &axes, DEVICE_ANALOG, DEVICE_INDEX_ANALOG_BUTTON, DEVICE_ID_JOYPAD_R2), 24575);
        assert_eq!(input_value(0, &axes, DEVICE_ANALOG, DEVICE_INDEX_ANALOG_BUTTON, DEVICE_ID_JOYPAD_L2), 0);
        assert_eq!(input_value(l2, &axes, DEVICE_ANALOG, DEVICE_INDEX_ANALOG_BUTTON, DEVICE_ID_JOYPAD_L2), i16::MAX);
        assert_eq!(input_value(a, &axes, DEVICE_ANALOG, DEVICE_INDEX_ANALOG_BUTTON, 0), i16::MAX);
        assert_eq!(input_value(a | l2, &axes, DEVICE_JOYPAD, 0, DEVICE_ID_JOYPAD_MASK), 1 | (1 << 12));
        // Device subclass: the low byte is what counts.
        assert_eq!(input_value(a, &axes, DEVICE_JOYPAD | 0x100, 0, 0), 1);
    }
}
