// SPDX-License-Identifier: MIT
//! Test libretro core with hardware rendering, written by us.
//!
//! It's for testing the adapter's SET_HW_RENDER without third-party code.
//! Asks for OpenGL 3.3 core (Windows) or GLES 3.0 (Android): first what the
//! frontend says it prefers (GET_PREFERRED_HW_RENDER), then GL core, then
//! GLES 3. Doesn't read the game's contents: any file will do.
//!
//! 320x240 frame (the declared maximum is 640x480, to test a frame smaller
//! than the FBO), always the same for the same sequence of frames and buttons:
//! - dark blue background (0, 51, 102);
//! - on the left (x 0..64), 16 stripes of 15 lines, one per RetroPad button
//!   in id order (B, Y, SELECT, START, UP, DOWN, LEFT, RIGHT, A, X, L, R, L2,
//!   R2, L3, R3), top to bottom: white if pressed, gray (alternating 64 and
//!   96) if not;
//! - a 16x16 red square in the top right corner (orientation);
//! - a yellow triangle pointing down, which moves 1 pixel right per frame
//!   and goes back every 100 frames.
//!
//! The vertices sit on whole pixels and no edge crosses a pixel center, so
//! the triangle's coverage doesn't depend on the GPU.
//!
//! Save state: the frame counter (8 bytes).

#![allow(clippy::missing_safety_doc)]

use core::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::sync::Mutex;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const MAX_WIDTH: u32 = 640;
const MAX_HEIGHT: u32 = 480;
const FPS: f64 = 60.0;
const RATE: f64 = 48000.0;
const BAND: i32 = 15;
const BAND_WIDTH: i32 = 64;

// ---- libretro.h (only what's needed) ----

const ENV_GET_LOG_INTERFACE: c_uint = 27;
const ENV_SET_HW_RENDER: c_uint = 14;
const ENV_GET_PREFERRED_HW_RENDER: c_uint = 56;
const ENV_SET_PIXEL_FORMAT: c_uint = 10;
const PIXEL_FORMAT_XRGB8888: c_uint = 1;
const DEVICE_JOYPAD: c_uint = 1;
const HW_CONTEXT_OPENGL: u32 = 1;
const HW_CONTEXT_OPENGL_CORE: u32 = 3;
const HW_CONTEXT_OPENGLES3: u32 = 4;
const HW_FRAME_BUFFER_VALID: *const c_void = usize::MAX as *const c_void;

type EnvironmentFn = unsafe extern "C" fn(c_uint, *mut c_void) -> bool;
type VideoRefreshFn = unsafe extern "C" fn(*const c_void, c_uint, c_uint, usize);
type AudioSampleFn = unsafe extern "C" fn(i16, i16);
type AudioSampleBatchFn = unsafe extern "C" fn(*const i16, usize) -> usize;
type InputPollFn = unsafe extern "C" fn();
type InputStateFn = unsafe extern "C" fn(c_uint, c_uint, c_uint, c_uint) -> i16;
type LogFn = unsafe extern "C" fn(c_int, *const c_char, ...);
type ProcAddressFn = Option<unsafe extern "C" fn()>;

#[repr(C)]
pub struct SystemInfo {
    library_name: *const c_char,
    library_version: *const c_char,
    valid_extensions: *const c_char,
    need_fullpath: bool,
    block_extract: bool,
}

#[repr(C)]
pub struct SystemAvInfo {
    base_width: c_uint,
    base_height: c_uint,
    max_width: c_uint,
    max_height: c_uint,
    aspect_ratio: f32,
    fps: f64,
    sample_rate: f64,
}

#[repr(C)]
pub struct GameInfo {
    path: *const c_char,
    data: *const c_void,
    size: usize,
    meta: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HwRenderCallback {
    context_type: u32,
    context_reset: Option<unsafe extern "C" fn()>,
    get_current_framebuffer: Option<unsafe extern "C" fn() -> usize>,
    get_proc_address: Option<unsafe extern "C" fn(*const c_char) -> ProcAddressFn>,
    depth: bool,
    stencil: bool,
    bottom_left_origin: bool,
    version_major: c_uint,
    version_minor: c_uint,
    cache_context: bool,
    context_destroy: Option<unsafe extern "C" fn()>,
    debug_context: bool,
}

// ---- GL ----

const FRAMEBUFFER: u32 = 0x8D40;
const COLOR_BUFFER_BIT: u32 = 0x4000;
const DEPTH_BUFFER_BIT: u32 = 0x0100;
const SCISSOR_TEST: u32 = 0x0C11;
const DEPTH_TEST: u32 = 0x0B71;
const BLEND: u32 = 0x0BE2;
const CULL_FACE: u32 = 0x0B44;
const VERTEX_SHADER: u32 = 0x8B31;
const FRAGMENT_SHADER: u32 = 0x8B30;
const COMPILE_STATUS: u32 = 0x8B81;
const LINK_STATUS: u32 = 0x8B82;
const ARRAY_BUFFER: u32 = 0x8892;
const STATIC_DRAW: u32 = 0x88E4;
const FLOAT: u32 = 0x1406;
const TRIANGLES: u32 = 0x0004;
const VERSION: u32 = 0x1F02;
const RENDERER: u32 = 0x1F01;

macro_rules! gl_table {
    ($($field:ident = $name:literal: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        struct Gl {
            $($field: unsafe extern "system" fn($($arg),*) $(-> $ret)?,)*
        }

        impl Gl {
            unsafe fn load(get: unsafe extern "C" fn(*const c_char) -> ProcAddressFn) -> Result<Gl, &'static CStr> {
                Ok(Gl {
                    $($field: {
                        // SAFETY: zero-terminated name; the signature is the specification's.
                        match unsafe { get($name.as_ptr()) } {
                            Some(f) => unsafe { core::mem::transmute::<unsafe extern "C" fn(), unsafe extern "system" fn($($arg),*) $(-> $ret)?>(f) },
                            None => return Err($name),
                        }
                    },)*
                })
            }
        }
    };
}

gl_table! {
    get_string = c"glGetString": fn(u32) -> *const c_char;
    bind_framebuffer = c"glBindFramebuffer": fn(u32, u32);
    viewport = c"glViewport": fn(i32, i32, i32, i32);
    scissor = c"glScissor": fn(i32, i32, i32, i32);
    enable = c"glEnable": fn(u32);
    disable = c"glDisable": fn(u32);
    clear_color = c"glClearColor": fn(f32, f32, f32, f32);
    clear = c"glClear": fn(u32);
    create_shader = c"glCreateShader": fn(u32) -> u32;
    shader_source = c"glShaderSource": fn(u32, i32, *const *const c_char, *const i32);
    compile_shader = c"glCompileShader": fn(u32);
    get_shaderiv = c"glGetShaderiv": fn(u32, u32, *mut i32);
    delete_shader = c"glDeleteShader": fn(u32);
    create_program = c"glCreateProgram": fn() -> u32;
    attach_shader = c"glAttachShader": fn(u32, u32);
    link_program = c"glLinkProgram": fn(u32);
    get_programiv = c"glGetProgramiv": fn(u32, u32, *mut i32);
    delete_program = c"glDeleteProgram": fn(u32);
    use_program = c"glUseProgram": fn(u32);
    get_uniform_location = c"glGetUniformLocation": fn(u32, *const c_char) -> i32;
    uniform1f = c"glUniform1f": fn(i32, f32);
    uniform4f = c"glUniform4f": fn(i32, f32, f32, f32, f32);
    gen_vertex_arrays = c"glGenVertexArrays": fn(i32, *mut u32);
    bind_vertex_array = c"glBindVertexArray": fn(u32);
    delete_vertex_arrays = c"glDeleteVertexArrays": fn(i32, *const u32);
    gen_buffers = c"glGenBuffers": fn(i32, *mut u32);
    bind_buffer = c"glBindBuffer": fn(u32, u32);
    buffer_data = c"glBufferData": fn(u32, isize, *const c_void, u32);
    delete_buffers = c"glDeleteBuffers": fn(i32, *const u32);
    vertex_attrib_pointer = c"glVertexAttribPointer": fn(u32, i32, u32, u8, i32, *const c_void);
    enable_vertex_attrib_array = c"glEnableVertexAttribArray": fn(u32);
    draw_arrays = c"glDrawArrays": fn(u32, i32, i32);
}

/// GL objects created in context_reset.
struct Scene {
    gl: Gl,
    program: u32,
    vao: u32,
    vbo: u32,
    offset: i32,
    color: i32,
}

struct State {
    environment: Option<EnvironmentFn>,
    video: Option<VideoRefreshFn>,
    audio_batch: Option<AudioSampleBatchFn>,
    input_poll: Option<InputPollFn>,
    input_state: Option<InputStateFn>,
    log: Option<LogFn>,
    hw: Option<HwRenderCallback>,
    scene: Option<Scene>,
    frame: u64,
}

// SAFETY: only function pointers and GL names; the frontend calls the core from one thread at a time.
unsafe impl Send for State {}

static STATE: Mutex<State> = Mutex::new(State {
    environment: None,
    video: None,
    audio_batch: None,
    input_poll: None,
    input_state: None,
    log: None,
    hw: None,
    scene: None,
    frame: 0,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Logs through the frontend (level 1 = info, 3 = error).
fn log(level: c_int, msg: &str) {
    let log = state().log;
    let text = std::ffi::CString::new(msg.replace('\0', " ")).unwrap_or_default();
    match log {
        // SAFETY: printf with "%s" and a C string.
        Some(f) => unsafe { f(level, c"[testgl] %s\n".as_ptr(), text.as_ptr()) },
        None => eprintln!("[testgl] {msg}"),
    }
}

// ---- libretro API ----

#[unsafe(no_mangle)]
pub extern "C" fn retro_api_version() -> c_uint {
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_set_environment(cb: EnvironmentFn) {
    state().environment = Some(cb);
    let mut log: Option<LogFn> = None;
    // SAFETY: GET_LOG_INTERFACE fills in a retro_log_callback (a function pointer).
    if unsafe { cb(ENV_GET_LOG_INTERFACE, (&raw mut log).cast()) } {
        state().log = log;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_video_refresh(cb: VideoRefreshFn) {
    state().video = Some(cb);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_audio_sample(_cb: AudioSampleFn) {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_audio_sample_batch(cb: AudioSampleBatchFn) {
    state().audio_batch = Some(cb);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_input_poll(cb: InputPollFn) {
    state().input_poll = Some(cb);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_input_state(cb: InputStateFn) {
    state().input_state = Some(cb);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_init() {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_deinit() {
    let mut s = state();
    s.hw = None;
    s.scene = None;
    s.frame = 0;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_get_system_info(info: *mut SystemInfo) {
    // SAFETY: the frontend passes a valid struct.
    unsafe {
        *info = SystemInfo {
            library_name: c"AnyConsole GL test".as_ptr(),
            library_version: c"1".as_ptr(),
            valid_extensions: c"testgl|txt".as_ptr(),
            need_fullpath: false,
            block_extract: false,
        };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_get_system_av_info(info: *mut SystemAvInfo) {
    // SAFETY: same as above.
    unsafe {
        *info = SystemAvInfo {
            base_width: WIDTH,
            base_height: HEIGHT,
            max_width: MAX_WIDTH,
            max_height: MAX_HEIGHT,
            aspect_ratio: 4.0 / 3.0,
            fps: FPS,
            sample_rate: RATE,
        };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_controller_port_device(_port: c_uint, _device: c_uint) {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_reset() {
    state().frame = 0;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_load_game(_game: *const GameInfo) -> bool {
    let Some(env) = state().environment else { return false };
    // SAFETY: commands with the types from libretro.h.
    unsafe {
        let mut format = PIXEL_FORMAT_XRGB8888;
        env(ENV_SET_PIXEL_FORMAT, (&raw mut format).cast());

        let mut preferred: c_uint = 0;
        let mut candidates = Vec::new();
        if env(ENV_GET_PREFERRED_HW_RENDER, (&raw mut preferred).cast())
            && matches!(preferred, HW_CONTEXT_OPENGL | HW_CONTEXT_OPENGL_CORE | HW_CONTEXT_OPENGLES3)
        {
            candidates.push(preferred);
        }
        for t in [HW_CONTEXT_OPENGL_CORE, HW_CONTEXT_OPENGLES3] {
            if !candidates.contains(&t) {
                candidates.push(t);
            }
        }
        for context_type in candidates {
            let (major, minor) = if context_type == HW_CONTEXT_OPENGLES3 { (3, 0) } else { (3, 3) };
            let mut cb = HwRenderCallback {
                context_type,
                context_reset: Some(context_reset),
                get_current_framebuffer: None,
                get_proc_address: None,
                // Depth unused in the drawing: just to exercise the FBO attachment.
                depth: true,
                stencil: false,
                bottom_left_origin: true,
                version_major: major,
                version_minor: minor,
                cache_context: false,
                context_destroy: Some(context_destroy),
                debug_context: false,
            };
            if env(ENV_SET_HW_RENDER, (&raw mut cb).cast()) {
                state().hw = Some(cb);
                log(1, &format!("context requested: type {context_type} {major}.{minor}"));
                return true;
            }
        }
    }
    log(3, "the frontend refused OpenGL core and GLES 3");
    false
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_load_game_special(_type: c_uint, _info: *const GameInfo, _num: usize) -> bool {
    false
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_unload_game() {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_get_region() -> c_uint {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_get_memory_data(_id: c_uint) -> *mut c_void {
    core::ptr::null_mut()
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_get_memory_size(_id: c_uint) -> usize {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_serialize_size() -> usize {
    8
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_serialize(data: *mut c_void, size: usize) -> bool {
    if data.is_null() || size < 8 {
        return false;
    }
    let frame = state().frame;
    // SAFETY: the frontend provides `size` bytes.
    unsafe { (data as *mut [u8; 8]).write_unaligned(frame.to_le_bytes()) };
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_unserialize(data: *const c_void, size: usize) -> bool {
    if data.is_null() || size < 8 {
        return false;
    }
    // SAFETY: same as above.
    state().frame = u64::from_le_bytes(unsafe { (data as *const [u8; 8]).read_unaligned() });
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_cheat_reset() {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_cheat_set(_index: c_uint, _enabled: bool, _code: *const c_char) {}

// ---- Context ----

unsafe extern "C" fn context_reset() {
    let Some(hw) = state().hw else { return };
    let Some(get) = hw.get_proc_address else { return };
    // SAFETY: called by the frontend with the context current.
    match unsafe { build_scene(get, hw.context_type == HW_CONTEXT_OPENGLES3) } {
        Ok(scene) => {
            // SAFETY: context current; static strings from the driver.
            let (version, renderer) = unsafe {
                let s = |name| {
                    let p = (scene.gl.get_string)(name);
                    if p.is_null() { "?".into() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
                };
                (s(VERSION), s(RENDERER))
            };
            log(1, &format!("context_reset: {version} | {renderer}"));
            state().scene = Some(scene);
        }
        Err(e) => log(3, &format!("context_reset: {e}")),
    }
}

unsafe extern "C" fn context_destroy() {
    let Some(scene) = state().scene.take() else { return };
    let gl = &scene.gl;
    // SAFETY: context current; objects created in context_reset.
    unsafe {
        (gl.delete_program)(scene.program);
        (gl.delete_vertex_arrays)(1, &scene.vao);
        (gl.delete_buffers)(1, &scene.vbo);
    }
    log(1, "context_destroy");
}

unsafe fn build_scene(get: unsafe extern "C" fn(*const c_char) -> ProcAddressFn, gles: bool) -> Result<Scene, String> {
    // SAFETY: context current (the caller guarantees it).
    unsafe {
        let gl = Gl::load(get).map_err(|name| format!("missing function: {}", name.to_string_lossy()))?;
        let header = if gles { "#version 300 es\nprecision highp float;\n" } else { "#version 330 core\n" };
        // Image pixels (origin at the top left) to NDC.
        let vertex = format!(
            "{header}layout(location = 0) in vec2 a_pos;\nuniform float u_offset;\n\
             void main() {{ gl_Position = vec4((a_pos.x + u_offset) / 160.0 - 1.0, 1.0 - a_pos.y / 120.0, 0.0, 1.0); }}\n"
        );
        let fragment = format!("{header}uniform vec4 u_color;\nout vec4 o_color;\nvoid main() {{ o_color = u_color; }}\n");
        let vs = compile(&gl, VERTEX_SHADER, &vertex)?;
        let fs = compile(&gl, FRAGMENT_SHADER, &fragment)?;
        let program = (gl.create_program)();
        (gl.attach_shader)(program, vs);
        (gl.attach_shader)(program, fs);
        (gl.link_program)(program);
        (gl.delete_shader)(vs);
        (gl.delete_shader)(fs);
        let mut ok = 0;
        (gl.get_programiv)(program, LINK_STATUS, &mut ok);
        if ok == 0 {
            (gl.delete_program)(program);
            return Err("linking the program failed".into());
        }
        let offset = (gl.get_uniform_location)(program, c"u_offset".as_ptr());
        let color = (gl.get_uniform_location)(program, c"u_color".as_ptr());

        // Pointing down. Edges with even dx and odd dy (or horizontal):
        // none crosses a pixel center.
        let vertices: [f32; 6] = [100.0, 60.0, 220.0, 60.0, 160.0, 181.0];
        let (mut vao, mut vbo) = (0, 0);
        (gl.gen_vertex_arrays)(1, &mut vao);
        (gl.bind_vertex_array)(vao);
        (gl.gen_buffers)(1, &mut vbo);
        (gl.bind_buffer)(ARRAY_BUFFER, vbo);
        (gl.buffer_data)(ARRAY_BUFFER, size_of_val(&vertices) as isize, vertices.as_ptr().cast(), STATIC_DRAW);
        (gl.vertex_attrib_pointer)(0, 2, FLOAT, 0, 8, core::ptr::null());
        (gl.enable_vertex_attrib_array)(0);
        (gl.bind_vertex_array)(0);
        (gl.bind_buffer)(ARRAY_BUFFER, 0);
        Ok(Scene { gl, program, vao, vbo, offset, color })
    }
}

unsafe fn compile(gl: &Gl, kind: u32, source: &str) -> Result<u32, String> {
    let src = std::ffi::CString::new(source).map_err(|_| "shader with a NUL")?;
    // SAFETY: context current; zero-terminated source.
    unsafe {
        let shader = (gl.create_shader)(kind);
        (gl.shader_source)(shader, 1, &src.as_ptr(), core::ptr::null());
        (gl.compile_shader)(shader);
        let mut ok = 0;
        (gl.get_shaderiv)(shader, COMPILE_STATUS, &mut ok);
        if ok == 0 {
            (gl.delete_shader)(shader);
            return Err(format!("shader {kind:#x} did not compile"));
        }
        Ok(shader)
    }
}

/// 8-bit-per-channel color for glClearColor/uniform (k/255 maps back exactly to k).
fn rgb(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_run() {
    let (poll, input, video, batch, hw) = {
        let s = state();
        (s.input_poll, s.input_state, s.video, s.audio_batch, s.hw)
    };
    // SAFETY: frontend callbacks, registered before the load.
    let buttons: u16 = unsafe {
        if let Some(poll) = poll {
            poll();
        }
        (0..16).filter(|&id| input.is_some_and(|f| f(0, DEVICE_JOYPAD, 0, id) != 0)).fold(0, |m, id| m | 1 << id)
    };

    let mut s = state();
    let frame = s.frame;
    s.frame += 1;
    if let (Some(scene), Some(fb)) = (s.scene.as_ref(), hw.and_then(|h| h.get_current_framebuffer)) {
        let gl = &scene.gl;
        // SAFETY: the frontend keeps the context current during retro_run.
        unsafe {
            (gl.bind_framebuffer)(FRAMEBUFFER, fb() as u32);
            (gl.viewport)(0, 0, WIDTH as i32, HEIGHT as i32);
            (gl.disable)(DEPTH_TEST);
            (gl.disable)(BLEND);
            (gl.disable)(CULL_FACE);
            (gl.enable)(SCISSOR_TEST);
            // `rect` in image pixels (origin at the top); GL counts from the bottom.
            let fill = |x: i32, y: i32, w: i32, h: i32, (r, g, b): (f32, f32, f32)| {
                (gl.scissor)(x, HEIGHT as i32 - y - h, w, h);
                (gl.clear_color)(r, g, b, 1.0);
                (gl.clear)(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);
            };
            fill(0, 0, WIDTH as i32, HEIGHT as i32, rgb(0, 51, 102));
            for id in 0..16 {
                let color = if buttons & (1 << id) != 0 {
                    rgb(255, 255, 255)
                } else if id % 2 == 0 {
                    rgb(64, 64, 64)
                } else {
                    rgb(96, 96, 96)
                };
                fill(0, id * BAND, BAND_WIDTH, BAND, color);
            }
            fill(WIDTH as i32 - 16, 0, 16, 16, rgb(255, 0, 0));
            (gl.disable)(SCISSOR_TEST);

            (gl.use_program)(scene.program);
            (gl.uniform1f)(scene.offset, (frame % 100) as f32);
            let (r, g, b) = rgb(255, 255, 0);
            (gl.uniform4f)(scene.color, r, g, b, 1.0);
            (gl.bind_vertex_array)(scene.vao);
            (gl.draw_arrays)(TRIANGLES, 0, 3);
            (gl.bind_vertex_array)(0);
            (gl.use_program)(0);
        }
    }
    drop(s);

    // SAFETY: frontend callbacks.
    unsafe {
        if let Some(video) = video {
            video(HW_FRAME_BUFFER_VALID, WIDTH, HEIGHT, 0);
        }
        // Silence: with audio on, the frontend sets the pace through the queue.
        if let Some(batch) = batch {
            static SILENCE: [i16; 1600] = [0; 1600];
            batch(SILENCE.as_ptr(), (RATE / FPS) as usize);
        }
    }
}
