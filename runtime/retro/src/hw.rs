// SPDX-License-Identifier: MPL-2.0
//! Hardware rendering on Android: EGL + GLES 3 (here) or Vulkan
//! (`hwvk.rs`), depending on the type the core asks for in SET_HW_RENDER.
//!
//! The core asks for GLES (2, 3 or 3.x) with SET_HW_RENDER in retro_load_game;
//! the emulation thread creates the EGL context before the first frame and keeps
//! it current until the end (retro_run only runs on it). Without a Surface, the
//! context sits on a 1x1 pbuffer; with a Surface, on an EGL window surface. Such
//! a session never uses the software ANativeWindow_lock (`video.rs`): the same
//! window doesn't accept both producers.
//!
//! The core draws into an FBO of its maximum size. After retro_run, the FBO
//! texture goes to the screen through a shader, keeping the aspect ratio (black
//! bars, as in software), and eglSwapBuffers. In capture (the harness's
//! ImageReader) the window buffer has the frame's size and there are no bars.
//!
//! save state and load state come from binder threads, without the context:
//! cores that touch GL in retro_serialize won't like it (the common ones don't).

use core::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};

use crate::android::*;
use crate::env::{HwHook, VulkanHook};
use crate::gl::{self, Fbo, Gl, GlDraw};
use crate::hwvk::{self, VkHw};
use crate::retro::*;
use crate::video::Window;

/// Request accepted in SET_HW_RENDER, waiting for retro_load_game to finish.
static PENDING: Mutex<Option<HwRenderCallback>> = Mutex::new(None);
/// The core's FBO, read without a lock by get_current_framebuffer.
static FBO: AtomicU32 = AtomicU32::new(0);
/// Size of the last frame delivered with RETRO_HW_FRAME_BUFFER_VALID
/// (width << 32 | height), not yet presented; 0 = none.
static FRAME: AtomicU64 = AtomicU64::new(0);
static WARNED_SURFACE: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the host registers in `env`: GLES 3 as preferred (accepts 2 and 3.x
/// too) and Vulkan for whoever asks (see `hwvk.rs`).
pub fn hook() -> HwHook {
    HwHook {
        preferred: HW_CONTEXT_OPENGLES3,
        request,
        vulkan: Some(VulkanHook {
            interface: hwvk::interface,
            negotiation: hwvk::set_negotiation,
            negotiation_support: hwvk::negotiation_support,
        }),
    }
}

/// Start of a load: forgets the request and negotiation of a previous load.
pub fn reset() {
    lock(&PENDING).take();
    hwvk::reset_negotiation();
}

fn request(cb: &mut HwRenderCallback) -> bool {
    if cb.context_type == HW_CONTEXT_VULKAN {
        log(LOG_INFO, "SET_HW_RENDER: Vulkan");
        *lock(&PENDING) = Some(*cb);
        return true;
    }
    let ok = match cb.context_type {
        HW_CONTEXT_OPENGLES2 | HW_CONTEXT_OPENGLES3 => true,
        HW_CONTEXT_OPENGLES_VERSION => cb.version_major <= 3,
        _ => false,
    };
    if !ok {
        log(
            LOG_WARN,
            &format!("SET_HW_RENDER: contexto tipo {} {}.{} não suportado (só GLES e Vulkan)", cb.context_type, cb.version_major, cb.version_minor),
        );
        return false;
    }
    log(LOG_INFO, &format!("SET_HW_RENDER: GLES tipo {} {}.{}", cb.context_type, cb.version_major, cb.version_minor));
    cb.get_current_framebuffer = Some(current_framebuffer);
    cb.get_proc_address = Some(proc_address);
    *lock(&PENDING) = Some(*cb);
    true
}

/// The SET_HW_RENDER request, if there was one (and forgets it).
pub fn take_pending() -> Option<HwRenderCallback> {
    lock(&PENDING).take()
}

/// video_refresh with RETRO_HW_FRAME_BUFFER_VALID: the frame is in the FBO.
pub fn frame_ready(width: u32, height: u32) {
    FRAME.store((width as u64) << 32 | height as u64, Release);
}

fn take_frame() -> Option<(u32, u32)> {
    let v = FRAME.swap(0, AcqRel);
    (v != 0).then_some(((v >> 32) as u32, v as u32))
}

unsafe extern "C" fn current_framebuffer() -> usize {
    FBO.load(Relaxed) as usize
}

unsafe extern "C" fn proc_address(sym: *const c_char) -> ProcAddressFn {
    if sym.is_null() {
        return None;
    }
    // SAFETY: zero-terminated name from the core; function pointer or NULL.
    unsafe { core::mem::transmute::<*const c_void, ProcAddressFn>(gl_proc(CStr::from_ptr(sym))) }
}

/// eglGetProcAddress and, if it doesn't find it (a GLES core function on old
/// EGL), libGLESv3.so.
fn gl_proc(name: &CStr) -> *const c_void {
    static GLES: OnceLock<usize> = OnceLock::new();
    // SAFETY: zero-terminated names.
    unsafe {
        let p = eglGetProcAddress(name.as_ptr());
        if !p.is_null() {
            return p;
        }
        let lib = *GLES.get_or_init(|| dlopen(c"libGLESv3.so".as_ptr(), RTLD_NOW) as usize);
        if lib == 0 { core::ptr::null() } else { dlsym(lib as *mut c_void, name.as_ptr()) as *const c_void }
    }
}

const VERTEX: &CStr = c"#version 300 es
uniform vec4 u_uv;
out vec2 v_uv;
void main() {
    vec2 a = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    v_uv = u_uv.xy + a * u_uv.zw;
    gl_Position = vec4(a * 2.0 - 1.0, 0.0, 1.0);
}
";

// u_fx: (effect, texture width and height in texels). Effect 1: scanline
// (darkens the top and bottom edges of each game line); 2: LCD (the side
// edges too). highp: the position in texels goes past a thousand.
const FRAGMENT: &CStr = c"#version 300 es
precision highp float;
uniform sampler2D u_tex;
uniform vec4 u_fx;
in vec2 v_uv;
out vec4 o_color;
void main() {
    vec3 c = texture(u_tex, v_uv).rgb;
    if (u_fx.x > 0.5) {
        vec2 p = fract(v_uv * u_fx.yz) - 0.5;
        float k = 1.0 - 0.45 * 4.0 * p.y * p.y;
        if (u_fx.x > 1.5) k *= 1.0 - 0.45 * 4.0 * p.x * p.x;
        c *= k;
    }
    o_color = vec4(c, 1.0);
}
";

/// EGL surface of the current window.
struct WindowSurface {
    native: *mut ANativeWindow,
    surface: EGLSurface,
    /// Size requested for the window buffer (capture only; 0x0 = the Surface's).
    geometry: (u32, u32),
}

/// The session's hardware rendering: GLES (here) or Vulkan (`hwvk.rs`),
/// as the core asked. Lives on the emulation thread.
pub enum Hw {
    Gles(Box<Gles>),
    Vulkan(Box<VkHw>),
}

impl Hw {
    /// Creates a context of the type requested in SET_HW_RENDER and calls the
    /// core's context_reset. On the emulation thread, with the session lock.
    pub fn new(cb: HwRenderCallback, max_w: u32, max_h: u32) -> Result<Hw, String> {
        if cb.context_type == HW_CONTEXT_VULKAN {
            VkHw::new(cb).map(|v| Hw::Vulkan(Box::new(v)))
        } else {
            Gles::new(cb, max_w, max_h).map(|g| Hw::Gles(Box::new(g)))
        }
    }

    /// "Vulkan" or "GLES", for the log.
    pub fn api(cb: &HwRenderCallback) -> &'static str {
        if cb.context_type == HW_CONTEXT_VULKAN { "Vulkan" } else { "GLES" }
    }

    /// Lets go of the window surface (the Surface went away or changed).
    pub fn drop_window(&mut self) {
        match self {
            Hw::Gles(g) => g.drop_window(),
            Hw::Vulkan(v) => v.drop_window(),
        }
    }

    /// After retro_run: if a new frame came out, draws it on the window.
    /// `window` is the session's, with its lock held by the caller.
    pub fn present(&mut self, window: Option<&Window>, view: crate::options::View) {
        let Some(frame) = take_frame() else { return };
        match self {
            Hw::Gles(g) => g.present(frame, window, view),
            Hw::Vulkan(v) => v.present(frame, window, view),
        }
    }

    /// The core's context_destroy. Comes before retro_unload_game.
    pub fn context_destroy(&self) {
        match self {
            Hw::Gles(g) => g.context_destroy(),
            Hw::Vulkan(v) => v.context_destroy(),
        }
    }

    /// End of the session.
    pub fn destroy(self) {
        match self {
            Hw::Gles(g) => g.destroy(),
            Hw::Vulkan(v) => v.destroy(),
        }
    }
}

/// The session's EGL context. Lives on the emulation thread.
pub struct Gles {
    cb: HwRenderCallback,
    display: EGLDisplay,
    config: EGLConfig,
    visual: EGLint,
    context: EGLContext,
    pbuffer: EGLSurface,
    window: Option<WindowSurface>,
    gl: Gl,
    draw: GlDraw,
    fbo: Fbo,
    program: u32,
    vao: u32,
    u_uv: i32,
    u_fx: i32,
}

impl Gles {
    /// Creates the context (on a 1x1 pbuffer), the FBO and the screen shader,
    /// and calls the core's context_reset. On the emulation thread, with the
    /// session lock.
    pub fn new(cb: HwRenderCallback, max_w: u32, max_h: u32) -> Result<Gles, String> {
        // SAFETY: EGL/GL in specification order; errors checked.
        unsafe {
            let display = eglGetDisplay(core::ptr::null_mut());
            if display.is_null() || eglInitialize(display, core::ptr::null_mut(), core::ptr::null_mut()) == 0 {
                return Err(format!("eglInitialize falhou (0x{:x})", eglGetError()));
            }
            eglBindAPI(EGL_OPENGL_ES_API);
            let (config, visual) = choose_config(display)?;
            let attribs = [EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE];
            let context = eglCreateContext(display, config, core::ptr::null_mut(), attribs.as_ptr());
            if context.is_null() {
                return Err(format!("eglCreateContext (GLES 3) falhou (0x{:x})", eglGetError()));
            }
            let size = [EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE];
            let pbuffer = eglCreatePbufferSurface(display, config, size.as_ptr());
            if pbuffer.is_null() || eglMakeCurrent(display, pbuffer, pbuffer, context) == 0 {
                let err = eglGetError();
                if !pbuffer.is_null() {
                    eglDestroySurface(display, pbuffer);
                }
                eglDestroyContext(display, context);
                return Err(format!("pbuffer do EGL falhou (0x{err:x})"));
            }
            let fail = |e: String| {
                eglMakeCurrent(display, core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut());
                eglDestroySurface(display, pbuffer);
                eglDestroyContext(display, context);
                e
            };
            let gl = Gl::load(gl_proc).map_err(fail)?;
            let draw = GlDraw::load(gl_proc).map_err(fail)?;
            let fbo = Fbo::new(&gl, max_w, max_h, cb.depth, cb.stencil).map_err(fail)?;
            let program = match link_program(&draw) {
                Ok(p) => p,
                Err(e) => {
                    fbo.delete(&gl);
                    return Err(fail(e));
                }
            };
            let u_uv = (draw.get_uniform_location)(program, c"u_uv".as_ptr());
            let u_fx = (draw.get_uniform_location)(program, c"u_fx".as_ptr());
            (draw.use_program)(program);
            (draw.uniform1i)((draw.get_uniform_location)(program, c"u_tex".as_ptr()), 0);
            (draw.use_program)(0);
            let mut vao = 0;
            (draw.gen_vertex_arrays)(1, &mut vao);
            log(
                LOG_INFO,
                &format!(
                    "GLES: {} | {}; FBO {}x{}",
                    gl.string(gl::VERSION),
                    gl.string(gl::RENDERER),
                    fbo.width,
                    fbo.height
                ),
            );
            FBO.store(fbo.fbo, Relaxed);
            FRAME.store(0, Relaxed);
            let hw =
                Gles { cb, display, config, visual, context, pbuffer, window: None, gl, draw, fbo, program, vao, u_uv, u_fx };
            if let Some(reset) = cb.context_reset {
                reset();
            }
            Ok(hw)
        }
    }

    /// Lets go of the window surface (the Surface went away or changed) and goes
    /// back to the pbuffer.
    pub fn drop_window(&mut self) {
        if let Some(ws) = self.window.take() {
            // SAFETY: surface created in `ensure_surface`; the pbuffer belongs to this context.
            unsafe {
                eglMakeCurrent(self.display, self.pbuffer, self.pbuffer, self.context);
                eglDestroySurface(self.display, ws.surface);
            }
        }
    }

    /// Makes an EGL surface of window `win` current, with the buffer at the
    /// frame's size in capture. Recreates it if the window or the size changed.
    fn ensure_surface(&mut self, win: &Window, w: u32, h: u32) -> bool {
        let native = win.native();
        let geometry = if win.capture() { (w, h) } else { (0, 0) };
        if self.window.as_ref().is_some_and(|ws| ws.native == native && ws.geometry == geometry) {
            return true;
        }
        self.drop_window();
        // SAFETY: window alive (the caller holds its lock); no EGL surface on it
        // right now, so the geometry can be changed.
        unsafe {
            // 0x0 goes back to the Surface's size; the format is the EGL config's.
            ANativeWindow_setBuffersGeometry(native, geometry.0 as i32, geometry.1 as i32, self.visual);
            let attribs = [EGL_NONE];
            let surface = eglCreateWindowSurface(self.display, self.config, native, attribs.as_ptr());
            if surface.is_null() || eglMakeCurrent(self.display, surface, surface, self.context) == 0 {
                let err = eglGetError();
                if !surface.is_null() {
                    eglMakeCurrent(self.display, self.pbuffer, self.pbuffer, self.context);
                    eglDestroySurface(self.display, surface);
                }
                if !WARNED_SURFACE.swap(true, Relaxed) {
                    log(LOG_ERROR, &format!("superfície EGL da janela falhou (0x{err:x})"));
                }
                return false;
            }
            // On screen, interval 0: eglSwapBuffers doesn't wait for the screen to
            // take the previous frame (with 1, on LRPS2, that wait took ~1/4 of the
            // time of the thread that draws and emulates). A frame not yet shown is
            // replaced by the new one; the audio sets the pace.
            // In capture the default (1) stays: the ImageReader counts one frame
            // per image and must not lose any.
            if !win.capture() {
                eglSwapInterval(self.display, 0);
            }
            self.window = Some(WindowSurface { native, surface, geometry });
        }
        true
    }

    /// Draws the new frame (`w` x `h` in the FBO) on the window and swaps the buffer.
    fn present(&mut self, (w, h): (u32, u32), window: Option<&Window>, view: crate::options::View) {
        let Some(win) = window else { return };
        let (w, h) = (w.min(self.fbo.width), h.min(self.fbo.height));
        if w == 0 || h == 0 || !self.ensure_surface(win, w, h) {
            return;
        }
        let Some(ws) = self.window.as_ref() else { return };
        let (gl, draw) = (&self.gl, &self.draw);
        // SAFETY: context current with the window surface (ensure_surface).
        unsafe {
            let (mut sw, mut sh) = (0, 0);
            eglQuerySurface(self.display, ws.surface, EGL_WIDTH, &mut sw);
            eglQuerySurface(self.display, ws.surface, EGL_HEIGHT, &mut sh);
            let (sw, sh) = (sw.max(1) as u32, sh.max(1) as u32);
            let (cx, cy, cw, ch) = if win.capture() { (0, 0, w, h) } else { crate::video::crop(w, h, view.zoom) };
            let (x, y, vw, vh) =
                if win.capture() { (0, 0, sw as i32, sh as i32) } else { crate::video::place(cw, ch, sw, sh, view) };
            if !win.capture() {
                crate::video::note_viewport((x, y, vw, vh), (sw, sh), (w, h), (cx, cy, cw, ch));
            }
            // The GL viewport counts from the bottom.
            let y = sh as i32 - y - vh;

            // The state belongs to the core, and it remembers what it left on
            // (LRPS2 doesn't rebind its VAO if it thinks it's still there): save
            // everything the drawing changes and give it back afterwards.
            let saved = CoreState::save(gl, draw);
            (gl.bind_framebuffer)(gl::FRAMEBUFFER, 0);
            for cap in CoreState::CAPS {
                (gl.disable)(cap);
            }
            (draw.color_mask)(1, 1, 1, 1);
            (gl.viewport)(0, 0, sw as i32, sh as i32);
            (gl.clear_color)(0.0, 0.0, 0.0, 1.0);
            (gl.clear)(gl::COLOR_BUFFER_BIT);
            (gl.viewport)(x, y, vw, vh);

            // The frame takes the (0,0)-(w,h) corner of the texture. bottom_left_origin:
            // row 0 is the bottom one, as on screen; otherwise, flip.
            // With zoom, only the crop (cx, cy, cw, ch), counted from the top of the frame.
            let (fw, fh) = (self.fbo.width as f32, self.fbo.height as f32);
            let (u0, du) = (cx as f32 / fw, cw as f32 / fw);
            let (v0, dv) = if self.cb.bottom_left_origin {
                ((h - cy - ch) as f32 / fh, ch as f32 / fh)
            } else {
                ((cy + ch) as f32 / fh, -(ch as f32) / fh)
            };
            (draw.use_program)(self.program);
            (draw.uniform4f)(self.u_uv, u0, v0, du, dv);
            let effect = match view.effect {
                _ if win.capture() => 0.0,
                crate::options::Effect::None => 0.0,
                crate::options::Effect::Scanlines => 1.0,
                crate::options::Effect::Lcd => 2.0,
            };
            (draw.uniform4f)(self.u_fx, effect, fw, fh, 0.0);
            (draw.bind_vertex_array)(self.vao);
            (draw.active_texture)(gl::TEXTURE0);
            (gl.bind_texture)(gl::TEXTURE_2D, self.fbo.texture);
            let filter = if view.sharp { gl::NEAREST } else { gl::LINEAR };
            (gl.tex_parameteri)(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, filter);
            (gl.tex_parameteri)(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, filter);
            (draw.bind_sampler)(0, 0);
            (draw.draw_arrays)(gl::TRIANGLE_STRIP, 0, 4);
            eglSwapBuffers(self.display, ws.surface);
            saved.restore(gl, draw);
        }
    }

    /// Calls the core's context_destroy (context current). Comes before
    /// retro_unload_game, as in RetroArch: SwanStation, for example, falls back
    /// to its software renderer here and counts on the game still being loaded.
    pub fn context_destroy(&self) {
        if let Some(destroy) = self.cb.context_destroy {
            // SAFETY: core callback, with the context current on this thread.
            unsafe { destroy() };
        }
    }

    /// End of the session: deletes everything and releases this thread's context.
    pub fn destroy(mut self) {
        self.drop_window();
        FBO.store(0, Relaxed);
        // SAFETY: objects created in `new`, with the context current.
        unsafe {
            (self.draw.delete_vertex_arrays)(1, &self.vao);
            (self.draw.delete_program)(self.program);
            self.fbo.delete(&self.gl);
            eglMakeCurrent(self.display, core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut());
            eglDestroySurface(self.display, self.pbuffer);
            eglDestroyContext(self.display, self.context);
            eglReleaseThread();
        }
    }
}

/// The core's GL state that [Gles::present] changes: restored as it was after
/// drawing, so the next retro_run finds everything as it left it.
struct CoreState {
    draw_fbo: u32,
    read_fbo: u32,
    vao: u32,
    program: u32,
    active_texture: u32,
    /// 2D texture and sampler of unit 0, the one the drawing uses.
    texture0: u32,
    sampler0: u32,
    viewport: [i32; 4],
    color_mask: [u8; 4],
    clear_color: [f32; 4],
    /// Which of [CoreState::CAPS] were enabled (the drawing disables them all).
    enabled: [bool; 5],
}

impl CoreState {
    const CAPS: [u32; 5] = [gl::SCISSOR_TEST, gl::BLEND, gl::DEPTH_TEST, gl::STENCIL_TEST, gl::CULL_FACE];

    /// # Safety
    /// The core's context current on this thread.
    unsafe fn save(gl: &Gl, draw: &GlDraw) -> CoreState {
        // SAFETY: queries only, on the current context (guaranteed by the caller).
        unsafe {
            let int = |name| {
                let mut v = 0;
                (gl.get_integerv)(name, &mut v);
                v as u32
            };
            let active_texture = int(gl::ACTIVE_TEXTURE);
            (draw.active_texture)(gl::TEXTURE0);
            let (texture0, sampler0) = (int(gl::TEXTURE_BINDING_2D), int(gl::SAMPLER_BINDING));
            let mut state = CoreState {
                draw_fbo: int(gl::DRAW_FRAMEBUFFER_BINDING),
                read_fbo: int(gl::READ_FRAMEBUFFER_BINDING),
                vao: int(gl::VERTEX_ARRAY_BINDING),
                program: int(gl::CURRENT_PROGRAM),
                active_texture,
                texture0,
                sampler0,
                viewport: [0; 4],
                color_mask: [1; 4],
                clear_color: [0.0; 4],
                enabled: [false; 5],
            };
            (gl.get_integerv)(gl::VIEWPORT, state.viewport.as_mut_ptr());
            (draw.get_booleanv)(gl::COLOR_WRITEMASK, state.color_mask.as_mut_ptr());
            (draw.get_floatv)(gl::COLOR_CLEAR_VALUE, state.clear_color.as_mut_ptr());
            for (on, cap) in state.enabled.iter_mut().zip(Self::CAPS) {
                *on = (draw.is_enabled)(cap) != 0;
            }
            state
        }
    }

    /// # Safety
    /// The same context as [CoreState::save].
    unsafe fn restore(&self, gl: &Gl, draw: &GlDraw) {
        // SAFETY: the core's objects, still alive (guaranteed by the caller).
        unsafe {
            (gl.bind_framebuffer)(gl::DRAW_FRAMEBUFFER, self.draw_fbo);
            (gl.bind_framebuffer)(gl::READ_FRAMEBUFFER, self.read_fbo);
            (draw.bind_vertex_array)(self.vao);
            (draw.use_program)(self.program);
            (draw.active_texture)(gl::TEXTURE0);
            (gl.bind_texture)(gl::TEXTURE_2D, self.texture0);
            (draw.bind_sampler)(0, self.sampler0);
            (draw.active_texture)(self.active_texture);
            let [x, y, w, h] = self.viewport;
            (gl.viewport)(x, y, w, h);
            let [r, g, b, a] = self.color_mask;
            (draw.color_mask)(r, g, b, a);
            let [r, g, b, a] = self.clear_color;
            (gl.clear_color)(r, g, b, a);
            for (&on, cap) in self.enabled.iter().zip(Self::CAPS) {
                if on {
                    (gl.enable)(cap);
                }
            }
        }
    }
}

/// RGB8 config that serves the window and the pbuffer with GLES 3. Prefers no
/// alpha and the RGBX_8888 format: the capture's ImageReader is RGBX and refuses
/// buffers in any other format.
///
/// # Safety
/// `display` initialized.
unsafe fn choose_config(display: EGLDisplay) -> Result<(EGLConfig, EGLint), String> {
    let attribs = [
        EGL_RENDERABLE_TYPE,
        EGL_OPENGL_ES3_BIT,
        EGL_SURFACE_TYPE,
        EGL_WINDOW_BIT | EGL_PBUFFER_BIT,
        EGL_RED_SIZE,
        8,
        EGL_GREEN_SIZE,
        8,
        EGL_BLUE_SIZE,
        8,
        EGL_NONE,
    ];
    let mut configs = [core::ptr::null_mut(); 64];
    let mut count = 0;
    // SAFETY: arrays of the given size.
    unsafe {
        if eglChooseConfig(display, attribs.as_ptr(), configs.as_mut_ptr(), configs.len() as EGLint, &mut count) == 0
            || count <= 0
        {
            return Err(format!("nenhuma config EGL com GLES 3 (0x{:x})", eglGetError()));
        }
        let attr = |c: EGLConfig, a: EGLint| {
            let mut v = 0;
            eglGetConfigAttrib(display, c, a, &mut v);
            v
        };
        let found = &configs[..count as usize];
        let pick = found
            .iter()
            .find(|&&c| attr(c, EGL_ALPHA_SIZE) == 0 && attr(c, EGL_NATIVE_VISUAL_ID) == WINDOW_FORMAT_RGBX_8888)
            .or_else(|| found.iter().find(|&&c| attr(c, EGL_ALPHA_SIZE) == 0))
            .unwrap_or(&found[0]);
        let visual = match attr(*pick, EGL_NATIVE_VISUAL_ID) {
            0 => WINDOW_FORMAT_RGBX_8888,
            v => v,
        };
        Ok((*pick, visual))
    }
}

/// # Safety
/// Context current.
unsafe fn link_program(draw: &GlDraw) -> Result<u32, String> {
    // SAFETY: context current; zero-terminated sources.
    unsafe {
        let compile = |kind, src: &CStr| {
            let shader = (draw.create_shader)(kind);
            (draw.shader_source)(shader, 1, &src.as_ptr(), core::ptr::null());
            (draw.compile_shader)(shader);
            let mut ok = 0;
            (draw.get_shaderiv)(shader, gl::COMPILE_STATUS, &mut ok);
            if ok == 0 {
                let mut buf = [0 as c_char; 512];
                (draw.get_shader_info_log)(shader, buf.len() as i32, core::ptr::null_mut(), buf.as_mut_ptr());
                (draw.delete_shader)(shader);
                return Err(format!("shader da tela: {}", CStr::from_ptr(buf.as_ptr()).to_string_lossy()));
            }
            Ok(shader)
        };
        let vs = compile(gl::VERTEX_SHADER, VERTEX)?;
        let fs = match compile(gl::FRAGMENT_SHADER, FRAGMENT) {
            Ok(fs) => fs,
            Err(e) => {
                (draw.delete_shader)(vs);
                return Err(e);
            }
        };
        let program = (draw.create_program)();
        (draw.attach_shader)(program, vs);
        (draw.attach_shader)(program, fs);
        (draw.link_program)(program);
        (draw.delete_shader)(vs);
        (draw.delete_shader)(fs);
        let mut ok = 0;
        (draw.get_programiv)(program, gl::LINK_STATUS, &mut ok);
        if ok == 0 {
            (draw.delete_program)(program);
            return Err("link do shader da tela falhou".into());
        }
        Ok(program)
    }
}
