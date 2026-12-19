// SPDX-License-Identifier: MPL-2.0
//! Hardware rendering (OpenGL and Vulkan) in the corehost.
//!
//! When the core asks for SET_HW_RENDER with OpenGL (compatibility or core
//! profile), the corehost creates, after retro_load_game:
//! - a hidden window, which never shows up, on its own thread that only
//!   pumps messages (a window with nobody pumping messages hangs whoever
//!   broadcasts to the system);
//! - a WGL context with the requested version and profile (wglCreateContextAttribsARB,
//!   with the legacy context as a fallback when the core accepts compatibility);
//! - an FBO of the core's maximum size, with depth/stencil if requested.
//!
//! The core draws into the FBO. On video_refresh with RETRO_HW_FRAME_BUFFER_VALID
//! the pixels are read (glReadPixels in BGRA, rows flipped when
//! bottom_left_origin) straight into the frame region, just like a software
//! frame: the shell can't tell the difference.
//!
//! The context is current only while a core function runs ([`bind`]): emulation
//! runs on the `retro-emu` thread (resume) or on the command thread (step, save
//! state), and a WGL context can only be current on one thread at a time. Switching
//! every frame costs little next to glReadPixels, which already waits for the GPU.
//!
//! Vulkan (Vita3K, Xenia...) needs no window at all: the device comes from the
//! core's negotiation and each frame's image is copied into memory
//! (`anyconsole_retro::vkread`), then into the frame region the same way.

use core::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, mpsc};

use anyconsole_retro::env::{HwHook, VulkanHook};
use anyconsole_retro::gl::{self, Fbo, Gl};
use anyconsole_retro::retro::*;
use anyconsole_retro::vkread::{self, VkRead};

use crate::win::*;

/// Request accepted in SET_HW_RENDER, waiting for retro_load_game to finish.
static PENDING: Mutex<Option<HwRenderCallback>> = Mutex::new(None);
static HW: Mutex<Option<Hw>> = Mutex::new(None);
/// The Vulkan session, when the core asked for Vulkan instead.
static VK: Mutex<Option<VkRead>> = Mutex::new(None);
/// The core's FBO, read without a lock: the core calls get_current_framebuffer
/// from inside context_reset and retro_run.
static FBO: AtomicU32 = AtomicU32::new(0);
static WARNED_SIZE: AtomicBool = AtomicBool::new(false);
static WARNED_BIND: AtomicBool = AtomicBool::new(false);

struct Hw {
    cb: HwRenderCallback,
    _window: HiddenWindow,
    dc: HDC,
    ctx: HGLRC,
    gl: Gl,
    fbo: Fbo,
    /// glReadPixels goes here before being flipped (and given alpha) into the frame region.
    scratch: Vec<u8>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn log(msg: &str) {
    eprintln!("[corehost] {msg}");
}

/// What the corehost registers in `env`: prefers the OpenGL core profile (what
/// modern cores ask for when they hear that), accepts compatibility OpenGL and
/// Vulkan.
pub fn hook() -> HwHook {
    HwHook {
        preferred: HW_CONTEXT_OPENGL_CORE,
        request,
        vulkan: Some(VulkanHook {
            interface: vkread::interface,
            negotiation: vkread::set_negotiation,
            negotiation_support: vkread::negotiation_support,
        }),
    }
}

fn request(cb: &mut HwRenderCallback) -> bool {
    if cb.context_type == HW_CONTEXT_VULKAN {
        log("SET_HW_RENDER: Vulkan");
        *lock(&PENDING) = Some(*cb);
        return true;
    }
    let name = match cb.context_type {
        HW_CONTEXT_OPENGL => "OpenGL",
        HW_CONTEXT_OPENGL_CORE => "OpenGL core",
        other => {
            log(&format!("SET_HW_RENDER: context type {other} not supported on Windows (OpenGL and Vulkan only)"));
            return false;
        }
    };
    log(&format!(
        "SET_HW_RENDER: {name} {}.{} (depth={} stencil={} bottom_left_origin={})",
        cb.version_major, cb.version_minor, cb.depth, cb.stencil, cb.bottom_left_origin
    ));
    cb.get_current_framebuffer = Some(current_framebuffer);
    cb.get_proc_address = Some(proc_address);
    *lock(&PENDING) = Some(*cb);
    true
}

/// The SET_HW_RENDER request, if there was one (and forgets it).
pub fn take_pending() -> Option<HwRenderCallback> {
    lock(&PENDING).take()
}

unsafe extern "C" fn current_framebuffer() -> usize {
    FBO.load(Relaxed) as usize
}

unsafe extern "C" fn proc_address(sym: *const c_char) -> ProcAddressFn {
    if sym.is_null() {
        return None;
    }
    // SAFETY: null-terminated name coming from the core; function pointer or NULL.
    unsafe { core::mem::transmute::<*const c_void, ProcAddressFn>(gl_proc(CStr::from_ptr(sym))) }
}

/// Address of a GL function: wglGetProcAddress finds the extensions and what
/// came after GL 1.1; the rest (glClear, glReadPixels...) only
/// opengl32.dll exports.
fn gl_proc(name: &CStr) -> *const c_void {
    // SAFETY: null-terminated name; opengl32 is linked, so it's loaded.
    unsafe {
        let p = wglGetProcAddress(name.as_ptr());
        // Some drivers return 1, 2, 3 or -1 instead of NULL.
        if !matches!(p as isize, -1..=3) {
            return p;
        }
        let module = GetModuleHandleW(wide("opengl32.dll").as_ptr());
        if module == 0 { core::ptr::null() } else { GetProcAddress(module as *mut c_void, name.as_ptr()) }
    }
}

/// Creates the window, the context and the FBO (`max_w`x`max_h`) and calls the
/// core's context_reset. Returns the context description for the log.
pub fn start(cb: HwRenderCallback, max_w: u32, max_h: u32) -> Result<String, String> {
    if cb.context_type == HW_CONTEXT_VULKAN {
        // VkRead::new calls the core's context_reset: VK isn't locked meanwhile.
        let vk = VkRead::new(cb)?;
        let desc = vk.description();
        *lock(&VK) = Some(vk);
        return Ok(desc);
    }
    let window = HiddenWindow::create()?;
    // SAFETY: live window (CS_OWNDC: the DC belongs to it until it's destroyed).
    let dc = unsafe { GetDC(window.hwnd) };
    if dc == 0 {
        return Err("GetDC of the hidden window failed".into());
    }
    // SAFETY: valid DC; the created context stays current on this thread until the end.
    unsafe {
        let ctx = create_context(dc, &cb)?;
        if wglMakeCurrent(dc, ctx) == 0 {
            wglDeleteContext(ctx);
            return Err("wglMakeCurrent failed".into());
        }
        let setup = (|| {
            let gl = Gl::load(gl_proc)?;
            let desc = format!("{} | {} | {}", gl.string(gl::VERSION), gl.string(gl::RENDERER), gl.string(gl::VENDOR));
            let fbo = Fbo::new(&gl, max_w, max_h, cb.depth, cb.stencil)?;
            Ok::<_, String>((gl, fbo, desc))
        })();
        let (gl, fbo, desc) = match setup {
            Ok(v) => v,
            Err(e) => {
                wglMakeCurrent(0, 0);
                wglDeleteContext(ctx);
                return Err(e);
            }
        };
        FBO.store(fbo.fbo, Relaxed);
        let desc = format!("OpenGL {desc}; FBO {}x{}", fbo.width, fbo.height);
        *lock(&HW) = Some(Hw { cb, _window: window, dc, ctx, gl, fbo, scratch: Vec::new() });
        // With the context current and without holding HW: the core may call
        // get_proc_address and get_current_framebuffer from here.
        if let Some(reset) = cb.context_reset {
            reset();
        }
        wglMakeCurrent(0, 0);
        Ok(desc)
    }
}

/// Window pixel format and context with the requested version/profile.
///
/// # Safety
/// `dc` is the hidden window's DC.
unsafe fn create_context(dc: HDC, cb: &HwRenderCallback) -> Result<HGLRC, String> {
    let core_profile = cb.context_type == HW_CONTEXT_OPENGL_CORE;
    // SAFETY: structures filled in as Win32 requires; errors checked.
    unsafe {
        let pfd = PIXELFORMATDESCRIPTOR {
            nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16,
            nVersion: 1,
            dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            iPixelType: PFD_TYPE_RGBA,
            cColorBits: 32,
            cAlphaBits: 8,
            cDepthBits: 24,
            cStencilBits: 8,
            ..Default::default()
        };
        let format = ChoosePixelFormat(dc, &pfd);
        if format == 0 || SetPixelFormat(dc, format, &pfd) == 0 {
            return Err("no pixel format with OpenGL in the hidden window".into());
        }
        // The legacy context comes first: without a current context there's no
        // way to get wglCreateContextAttribsARB.
        let legacy = wglCreateContext(dc);
        if legacy == 0 {
            return Err("wglCreateContext failed (driver without OpenGL?)".into());
        }
        let wants_attribs = core_profile || cb.version_major >= 3 || cb.debug_context;
        if !wants_attribs {
            return Ok(legacy);
        }
        wglMakeCurrent(dc, legacy);
        let create = gl_proc(c"wglCreateContextAttribsARB");
        let ctx = if create.is_null() {
            0
        } else {
            let create = core::mem::transmute::<*const c_void, WglCreateContextAttribsArb>(create);
            // Core profile without a version: 3.2 is the first one with a core profile.
            let (major, minor) =
                if cb.version_major == 0 { (3, 2) } else { (cb.version_major as i32, cb.version_minor as i32) };
            let profile =
                if core_profile { WGL_CONTEXT_CORE_PROFILE_BIT_ARB } else { WGL_CONTEXT_COMPATIBILITY_PROFILE_BIT_ARB };
            let flags = if cb.debug_context { WGL_CONTEXT_DEBUG_BIT_ARB } else { 0 };
            let attribs = [
                WGL_CONTEXT_MAJOR_VERSION_ARB,
                major,
                WGL_CONTEXT_MINOR_VERSION_ARB,
                minor,
                WGL_CONTEXT_PROFILE_MASK_ARB,
                profile,
                WGL_CONTEXT_FLAGS_ARB,
                flags,
                0,
            ];
            create(dc, 0, attribs.as_ptr())
        };
        wglMakeCurrent(0, 0);
        if ctx != 0 {
            wglDeleteContext(legacy);
            return Ok(ctx);
        }
        if core_profile {
            wglDeleteContext(legacy);
            return Err(format!(
                "the driver did not create an OpenGL {}.{} core profile context",
                cb.version_major.max(3),
                cb.version_minor
            ));
        }
        // Compatibility: the legacy one is usually the highest version the driver has.
        log("wglCreateContextAttribsARB failed; using the legacy context");
        Ok(legacy)
    }
}

/// After retro_run: with Vulkan, submits what the core left if no frame was
/// read this time (its sync index moves on every frame).
pub fn end_frame() {
    if let Some(vk) = lock(&VK).as_mut() {
        vk.end_frame();
    }
}

/// Context current on this thread while the guard exists (nothing, without
/// hardware rendering). Don't nest: Drop releases the context.
pub struct Bound(bool);

pub fn bind() -> Bound {
    let hw = lock(&HW);
    let Some(h) = hw.as_ref() else { return Bound(false) };
    // SAFETY: DC and context alive as long as HW is Some.
    let ok = unsafe { wglMakeCurrent(h.dc, h.ctx) } != 0;
    if !ok && !WARNED_BIND.swap(true, Relaxed) {
        log("wglMakeCurrent failed; the frame may come out wrong");
    }
    Bound(ok)
}

impl Drop for Bound {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: releases the context current on this thread.
            unsafe { wglMakeCurrent(0, 0) };
        }
    }
}

/// Frame size that fits in the FBO (the core shouldn't go past the maximum
/// it declared; if it does, crop and warn once).
pub fn clamp(width: u32, height: u32) -> (u32, u32) {
    // Vulkan: the core's own image, whatever size it says.
    if lock(&VK).is_some() {
        return (width, height);
    }
    let hw = lock(&HW);
    let Some(h) = hw.as_ref() else { return (0, 0) };
    let size = (width.min(h.fbo.width), height.min(h.fbo.height));
    if size != (width, height) && !WARNED_SIZE.swap(true, Relaxed) {
        log(&format!("frame {width}x{height} larger than the FBO ({}x{}); cropping", h.fbo.width, h.fbo.height));
    }
    size
}

/// Reads the frame from the FBO into `dst` as XRGB8888. Called from inside
/// video_refresh, with the context current (retro_run runs inside a [`bind`]).
pub fn read_frame(width: u32, height: u32, dst: &mut [u8], dst_pitch: usize) {
    if let Some(vk) = lock(&VK).as_mut() {
        // Vulkan images have their first row on top.
        if let Some(px) = vk.read(width, height) {
            crate::pixels::copy_bgra(px, width as usize, height as usize, false, dst, dst_pitch);
        }
        return;
    }
    let mut hw = lock(&HW);
    let Some(h) = hw.as_mut() else { return };
    let (w, ht) = (width as usize, height as usize);
    h.scratch.resize(w * ht * 4, 0);
    let gl = &h.gl;
    // SAFETY: context current; scratch has w*h*4 bytes and the rows come with no
    // padding (PACK_ALIGNMENT 4, PACK_ROW_LENGTH 0). The core state that the
    // read changes is restored.
    unsafe {
        let (mut read_fb, mut pack_buf, mut align, mut row_len) = (0, 0, 0, 0);
        (gl.get_integerv)(gl::READ_FRAMEBUFFER_BINDING, &mut read_fb);
        (gl.get_integerv)(gl::PIXEL_PACK_BUFFER_BINDING, &mut pack_buf);
        (gl.get_integerv)(gl::PACK_ALIGNMENT, &mut align);
        (gl.get_integerv)(gl::PACK_ROW_LENGTH, &mut row_len);
        (gl.bind_framebuffer)(gl::READ_FRAMEBUFFER, h.fbo.fbo);
        (gl.bind_buffer)(gl::PIXEL_PACK_BUFFER, 0);
        (gl.pixel_storei)(gl::PACK_ALIGNMENT, 4);
        (gl.pixel_storei)(gl::PACK_ROW_LENGTH, 0);
        (gl.read_pixels)(0, 0, w as i32, ht as i32, gl::BGRA, gl::UNSIGNED_BYTE, h.scratch.as_mut_ptr().cast());
        (gl.bind_framebuffer)(gl::READ_FRAMEBUFFER, read_fb as u32);
        (gl.bind_buffer)(gl::PIXEL_PACK_BUFFER, pack_buf as u32);
        (gl.pixel_storei)(gl::PACK_ALIGNMENT, align);
        (gl.pixel_storei)(gl::PACK_ROW_LENGTH, row_len);
    }
    crate::pixels::copy_bgra(&h.scratch, w, ht, h.cb.bottom_left_origin, dst, dst_pitch);
}

/// Calls the core's context_destroy. Needs an active [`bind`]; comes
/// after retro_unload_game and before retro_deinit, as in RetroArch.
pub fn context_destroy() {
    if let Some(vk) = lock(&VK).as_ref() {
        vk.context_destroy();
        return;
    }
    let destroy = lock(&HW).as_ref().and_then(|h| h.cb.context_destroy);
    if let Some(destroy) = destroy {
        // SAFETY: core callback, with the context current (see above).
        unsafe { destroy() };
    }
}

/// Deletes the context and closes the window. After retro_deinit, with no active [`bind`].
pub fn teardown() {
    if let Some(vk) = lock(&VK).take() {
        vk.destroy();
    }
    let Some(h) = lock(&HW).take() else { return };
    FBO.store(0, Relaxed);
    // SAFETY: context created in start, not current on any thread now;
    // deleting the context deletes the FBO along with it.
    unsafe { wglDeleteContext(h.ctx) };
    // The window closes on `h`'s Drop.
}

/// Hidden window (never gets ShowWindow) with a thread pumping its
/// messages. It only exists so WGL has a DC.
struct HiddenWindow {
    hwnd: HWND,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl HiddenWindow {
    fn create() -> Result<HiddenWindow, String> {
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("gl-window".into())
            .spawn(move || {
                // SAFETY: the window belongs to this thread; the loop pumps its
                // messages until WM_DESTROY.
                unsafe {
                    let hwnd = create_hidden_window();
                    let _ = tx.send(hwnd);
                    if hwnd == 0 {
                        return;
                    }
                    let mut msg: MSG = core::mem::zeroed();
                    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                        DispatchMessageW(&msg);
                    }
                }
            })
            .map_err(|e| format!("GL window thread: {e}"))?;
        let hwnd = rx.recv().unwrap_or(0);
        if hwnd == 0 {
            let _ = thread.join();
            return Err("could not create the hidden OpenGL window".into());
        }
        Ok(HiddenWindow { hwnd, thread: Some(thread) })
    }
}

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // SAFETY: live window; WM_CLOSE becomes DestroyWindow on its thread.
        unsafe { PostMessageW(self.hwnd, WM_CLOSE, 0, 0) };
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == WM_DESTROY {
        // SAFETY: ends this thread's message loop.
        unsafe { PostQuitMessage(0) };
        return 0;
    }
    // SAFETY: default forwarding.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// # Safety
/// Call on the thread that will pump the window's messages.
unsafe fn create_hidden_window() -> HWND {
    let class = wide("AnyConsoleGL");
    // SAFETY: structures valid during the calls.
    unsafe {
        let instance = GetModuleHandleW(core::ptr::null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            // CS_OWNDC: the DC (and the pixel format) belongs to the window, not borrowed.
            style: CS_OWNDC,
            lpfnWndProc: wndproc,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: 0,
            hCursor: 0,
            hbrBackground: 0,
            lpszMenuName: core::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: 0,
        };
        // Fails if the class already exists (second session in the process): that's fine.
        RegisterClassExW(&wc);
        // No WS_VISIBLE and no ShowWindow: it never shows up. Toolwindow and
        // noactivate so it doesn't go to the taskbar or steal focus if someone
        // shows it by mistake.
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("AnyConsole GL").as_ptr(),
            WS_POPUP,
            0,
            0,
            16,
            16,
            0,
            0,
            instance,
            core::ptr::null_mut(),
        )
    }
}
