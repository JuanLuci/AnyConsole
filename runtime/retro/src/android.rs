// SPDX-License-Identifier: MIT
//! Declarações mínimas do bionic e do NDK (libdl, libandroid, libaaudio, liblog, libEGL).

#![allow(non_camel_case_types, dead_code)]

use core::ffi::{c_char, c_int, c_void};

// ---- libdl / libc ----

pub const RTLD_NOW: c_int = 2;
pub const F_DUPFD_CLOEXEC: c_int = 1030;
pub const SEEK_END: c_int = 2;

unsafe extern "C" {
    pub fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    pub fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    pub fn dlerror() -> *const c_char;
    pub fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    pub fn close(fd: c_int) -> c_int;
    pub fn pread(fd: c_int, buf: *mut c_void, count: usize, offset: i64) -> isize;
    pub fn lseek(fd: c_int, offset: i64, whence: c_int) -> i64;
    pub fn statvfs(path: *const c_char, buf: *mut c_void) -> c_int;
}

// ---- liblog ----

pub const LOG_INFO: c_int = 4;
pub const LOG_WARN: c_int = 5;
pub const LOG_ERROR: c_int = 6;

#[link(name = "log")]
unsafe extern "C" {
    pub fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

// ---- ANativeWindow (libandroid) ----

pub enum ANativeWindow {}

pub const WINDOW_FORMAT_RGBX_8888: i32 = 2;
pub const WINDOW_FORMAT_RGB_565: i32 = 4;

#[repr(C)]
pub struct ANativeWindow_Buffer {
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    pub format: i32,
    pub bits: *mut c_void,
    pub reserved: [u32; 6],
}

#[link(name = "android")]
unsafe extern "C" {
    pub fn ANativeWindow_fromSurface(env: *mut jni_sys::JNIEnv, surface: jni_sys::jobject) -> *mut ANativeWindow;
    pub fn ANativeWindow_release(window: *mut ANativeWindow);
    pub fn ANativeWindow_getWidth(window: *mut ANativeWindow) -> i32;
    pub fn ANativeWindow_getHeight(window: *mut ANativeWindow) -> i32;
    pub fn ANativeWindow_setBuffersGeometry(window: *mut ANativeWindow, width: i32, height: i32, format: i32) -> i32;
    pub fn ANativeWindow_lock(window: *mut ANativeWindow, buffer: *mut ANativeWindow_Buffer, dirty: *mut c_void) -> i32;
    pub fn ANativeWindow_unlockAndPost(window: *mut ANativeWindow) -> i32;
}

// ---- AAudio ----

pub enum AAudioStreamBuilder {}
pub enum AAudioStream {}

pub const AAUDIO_OK: i32 = 0;
pub const AAUDIO_FORMAT_PCM_I16: i32 = 1;
pub const AAUDIO_PERFORMANCE_MODE_LOW_LATENCY: i32 = 12;
pub const AAUDIO_USAGE_GAME: i32 = 14;
pub const AAUDIO_CALLBACK_RESULT_CONTINUE: i32 = 0;

pub type AAudioDataCallback =
    unsafe extern "C" fn(stream: *mut AAudioStream, user: *mut c_void, data: *mut c_void, frames: i32) -> i32;
pub type AAudioErrorCallback = unsafe extern "C" fn(stream: *mut AAudioStream, user: *mut c_void, error: i32);

#[link(name = "aaudio")]
unsafe extern "C" {
    pub fn AAudio_createStreamBuilder(builder: *mut *mut AAudioStreamBuilder) -> i32;
    pub fn AAudioStreamBuilder_setDataCallback(builder: *mut AAudioStreamBuilder, cb: AAudioDataCallback, user: *mut c_void);
    pub fn AAudioStreamBuilder_setErrorCallback(builder: *mut AAudioStreamBuilder, cb: AAudioErrorCallback, user: *mut c_void);
    pub fn AAudioStreamBuilder_setChannelCount(builder: *mut AAudioStreamBuilder, count: i32);
    pub fn AAudioStreamBuilder_setFormat(builder: *mut AAudioStreamBuilder, format: i32);
    pub fn AAudioStreamBuilder_setPerformanceMode(builder: *mut AAudioStreamBuilder, mode: i32);
    pub fn AAudioStreamBuilder_setUsage(builder: *mut AAudioStreamBuilder, usage: i32);
    pub fn AAudioStreamBuilder_openStream(builder: *mut AAudioStreamBuilder, stream: *mut *mut AAudioStream) -> i32;
    pub fn AAudioStreamBuilder_delete(builder: *mut AAudioStreamBuilder) -> i32;
    pub fn AAudioStream_requestStart(stream: *mut AAudioStream) -> i32;
    pub fn AAudioStream_requestPause(stream: *mut AAudioStream) -> i32;
    pub fn AAudioStream_close(stream: *mut AAudioStream) -> i32;
    pub fn AAudioStream_getFramesPerBurst(stream: *mut AAudioStream) -> i32;
    pub fn AAudioStream_setBufferSizeInFrames(stream: *mut AAudioStream, frames: i32) -> i32;
    pub fn AAudioStream_getSampleRate(stream: *mut AAudioStream) -> i32;
}

// ---- EGL (renderização por hardware, ver hw.rs) ----

pub type EGLDisplay = *mut c_void;
pub type EGLConfig = *mut c_void;
pub type EGLContext = *mut c_void;
pub type EGLSurface = *mut c_void;
pub type EGLint = i32;
pub type EGLBoolean = u32;

pub const EGL_NONE: EGLint = 0x3038;
pub const EGL_ALPHA_SIZE: EGLint = 0x3021;
pub const EGL_BLUE_SIZE: EGLint = 0x3022;
pub const EGL_GREEN_SIZE: EGLint = 0x3023;
pub const EGL_RED_SIZE: EGLint = 0x3024;
pub const EGL_NATIVE_VISUAL_ID: EGLint = 0x302E;
pub const EGL_SURFACE_TYPE: EGLint = 0x3033;
pub const EGL_RENDERABLE_TYPE: EGLint = 0x3040;
pub const EGL_HEIGHT: EGLint = 0x3056;
pub const EGL_WIDTH: EGLint = 0x3057;
pub const EGL_CONTEXT_CLIENT_VERSION: EGLint = 0x3098;
pub const EGL_PBUFFER_BIT: EGLint = 0x0001;
pub const EGL_WINDOW_BIT: EGLint = 0x0004;
pub const EGL_OPENGL_ES3_BIT: EGLint = 0x0040;
pub const EGL_OPENGL_ES_API: u32 = 0x30A0;

#[link(name = "EGL")]
unsafe extern "C" {
    pub fn eglGetDisplay(display_id: *mut c_void) -> EGLDisplay;
    pub fn eglInitialize(dpy: EGLDisplay, major: *mut EGLint, minor: *mut EGLint) -> EGLBoolean;
    pub fn eglBindAPI(api: u32) -> EGLBoolean;
    pub fn eglChooseConfig(
        dpy: EGLDisplay,
        attribs: *const EGLint,
        configs: *mut EGLConfig,
        size: EGLint,
        count: *mut EGLint,
    ) -> EGLBoolean;
    pub fn eglGetConfigAttrib(dpy: EGLDisplay, config: EGLConfig, attrib: EGLint, value: *mut EGLint) -> EGLBoolean;
    pub fn eglCreateContext(dpy: EGLDisplay, config: EGLConfig, share: EGLContext, attribs: *const EGLint) -> EGLContext;
    pub fn eglDestroyContext(dpy: EGLDisplay, ctx: EGLContext) -> EGLBoolean;
    pub fn eglCreatePbufferSurface(dpy: EGLDisplay, config: EGLConfig, attribs: *const EGLint) -> EGLSurface;
    pub fn eglCreateWindowSurface(
        dpy: EGLDisplay,
        config: EGLConfig,
        window: *mut ANativeWindow,
        attribs: *const EGLint,
    ) -> EGLSurface;
    pub fn eglDestroySurface(dpy: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
    pub fn eglQuerySurface(dpy: EGLDisplay, surface: EGLSurface, attrib: EGLint, value: *mut EGLint) -> EGLBoolean;
    pub fn eglMakeCurrent(dpy: EGLDisplay, draw: EGLSurface, read: EGLSurface, ctx: EGLContext) -> EGLBoolean;
    pub fn eglSwapBuffers(dpy: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
    pub fn eglSwapInterval(dpy: EGLDisplay, interval: EGLint) -> EGLBoolean;
    pub fn eglGetError() -> EGLint;
    pub fn eglGetProcAddress(name: *const c_char) -> *const c_void;
    pub fn eglReleaseThread() -> EGLBoolean;
}

/// Log no logcat com a tag "AnyConsoleRetro".
pub fn log(prio: c_int, msg: &str) {
    let text = std::ffi::CString::new(msg.replace('\0', " ")).unwrap_or_default();
    // SAFETY: strings válidas terminadas em zero.
    unsafe { __android_log_write(prio, c"AnyConsoleRetro".as_ptr(), text.as_ptr()) };
}
