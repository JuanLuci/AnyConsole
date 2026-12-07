// SPDX-License-Identifier: MIT
//! Renderização por hardware no Android: EGL + GLES 3 (aqui) ou Vulkan
//! (`hwvk.rs`), conforme o tipo que o core pede no SET_HW_RENDER.
//!
//! O core pede GLES (2, 3 ou 3.x) com SET_HW_RENDER no retro_load_game; a
//! thread de emulação cria o contexto EGL antes do primeiro frame e o mantém
//! ativo até o fim (o retro_run só roda nela). Sem Surface, o contexto fica
//! num pbuffer 1x1; com Surface, numa superfície EGL da janela. Uma sessão
//! assim nunca usa o ANativeWindow_lock do software (`video.rs`): a mesma
//! janela não aceita os dois produtores.
//!
//! O core desenha num FBO do tamanho máximo dele. Depois do retro_run, a
//! textura do FBO vai pra tela com um shader, mantendo a proporção (tarjas
//! pretas, como no software), e eglSwapBuffers. Na captura (ImageReader do
//! harness) o buffer da janela tem o tamanho do frame e não há tarjas.
//!
//! save state e load state vêm de threads do binder, sem o contexto: cores
//! que mexem em GL no retro_serialize não vão gostar (os comuns não mexem).

use core::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};

use crate::android::*;
use crate::env::{HwHook, VulkanHook};
use crate::gl::{self, Fbo, Gl, GlDraw};
use crate::hwvk::{self, VkHw};
use crate::retro::*;
use crate::video::Window;

/// Pedido aceito no SET_HW_RENDER, esperando o fim do retro_load_game.
static PENDING: Mutex<Option<HwRenderCallback>> = Mutex::new(None);
/// FBO do core, lido sem lock pelo get_current_framebuffer.
static FBO: AtomicU32 = AtomicU32::new(0);
/// Tamanho do último frame entregue com RETRO_HW_FRAME_BUFFER_VALID
/// (largura << 32 | altura), ainda não apresentado; 0 = nenhum.
static FRAME: AtomicU64 = AtomicU64::new(0);
static WARNED_SURFACE: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// O que o host registra no `env`: GLES 3 como preferido (aceita 2 e 3.x
/// também) e Vulkan pra quem pedir (ver `hwvk.rs`).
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

/// Início de um load: esquece pedido e negociação de um load anterior.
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

/// O pedido do SET_HW_RENDER, se houve (e esquece ele).
pub fn take_pending() -> Option<HwRenderCallback> {
    lock(&PENDING).take()
}

/// video_refresh com RETRO_HW_FRAME_BUFFER_VALID: o frame está no FBO.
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
    // SAFETY: nome terminado em zero vindo do core; ponteiro de função ou NULL.
    unsafe { core::mem::transmute::<*const c_void, ProcAddressFn>(gl_proc(CStr::from_ptr(sym))) }
}

/// eglGetProcAddress e, se ele não achar (função do núcleo do GLES em EGL
/// antigo), a libGLESv3.so.
fn gl_proc(name: &CStr) -> *const c_void {
    static GLES: OnceLock<usize> = OnceLock::new();
    // SAFETY: nomes terminados em zero.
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

// u_fx: (efeito, largura e altura da textura em texels). Efeito 1: scanline
// (escurece as bordas de cima e de baixo de cada linha do jogo); 2: LCD
// (também as dos lados). highp: a posição em texels passa de mil.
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

/// Superfície EGL da janela atual.
struct WindowSurface {
    native: *mut ANativeWindow,
    surface: EGLSurface,
    /// Tamanho pedido ao buffer da janela (só na captura; 0x0 = o da Surface).
    geometry: (u32, u32),
}

/// Renderização por hardware da sessão: GLES (aqui) ou Vulkan (`hwvk.rs`),
/// conforme o core pediu. Vive na thread de emulação.
pub enum Hw {
    Gles(Box<Gles>),
    Vulkan(Box<VkHw>),
}

impl Hw {
    /// Cria o contexto do tipo pedido no SET_HW_RENDER e chama o
    /// context_reset do core. Na thread de emulação, com o lock da sessão.
    pub fn new(cb: HwRenderCallback, max_w: u32, max_h: u32) -> Result<Hw, String> {
        if cb.context_type == HW_CONTEXT_VULKAN {
            VkHw::new(cb).map(|v| Hw::Vulkan(Box::new(v)))
        } else {
            Gles::new(cb, max_w, max_h).map(|g| Hw::Gles(Box::new(g)))
        }
    }

    /// "Vulkan" ou "GLES", pro log.
    pub fn api(cb: &HwRenderCallback) -> &'static str {
        if cb.context_type == HW_CONTEXT_VULKAN { "Vulkan" } else { "GLES" }
    }

    /// Larga a superfície da janela (Surface sumiu ou trocou).
    pub fn drop_window(&mut self) {
        match self {
            Hw::Gles(g) => g.drop_window(),
            Hw::Vulkan(v) => v.drop_window(),
        }
    }

    /// Depois do retro_run: se saiu frame novo, desenha na janela.
    /// `window` é a da sessão, com o lock dela seguro pelo chamador.
    pub fn present(&mut self, window: Option<&Window>, view: crate::options::View) {
        let Some(frame) = take_frame() else { return };
        match self {
            Hw::Gles(g) => g.present(frame, window, view),
            Hw::Vulkan(v) => v.present(frame, window, view),
        }
    }

    /// context_destroy do core. Vem antes do retro_unload_game.
    pub fn context_destroy(&self) {
        match self {
            Hw::Gles(g) => g.context_destroy(),
            Hw::Vulkan(v) => v.context_destroy(),
        }
    }

    /// Fim da sessão.
    pub fn destroy(self) {
        match self {
            Hw::Gles(g) => g.destroy(),
            Hw::Vulkan(v) => v.destroy(),
        }
    }
}

/// Contexto EGL da sessão. Vive na thread de emulação.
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
    /// Cria o contexto (num pbuffer 1x1), o FBO e o shader da tela, e chama
    /// o context_reset do core. Na thread de emulação, com o lock da sessão.
    pub fn new(cb: HwRenderCallback, max_w: u32, max_h: u32) -> Result<Gles, String> {
        // SAFETY: EGL/GL na ordem da especificação; erros checados.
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

    /// Larga a superfície da janela (Surface sumiu ou trocou) e volta pro pbuffer.
    pub fn drop_window(&mut self) {
        if let Some(ws) = self.window.take() {
            // SAFETY: superfície criada em `ensure_surface`; o pbuffer é deste contexto.
            unsafe {
                eglMakeCurrent(self.display, self.pbuffer, self.pbuffer, self.context);
                eglDestroySurface(self.display, ws.surface);
            }
        }
    }

    /// Deixa ativa uma superfície EGL da janela `win`, com o buffer do
    /// tamanho do frame na captura. Recria se a janela ou o tamanho mudou.
    fn ensure_surface(&mut self, win: &Window, w: u32, h: u32) -> bool {
        let native = win.native();
        let geometry = if win.capture() { (w, h) } else { (0, 0) };
        if self.window.as_ref().is_some_and(|ws| ws.native == native && ws.geometry == geometry) {
            return true;
        }
        self.drop_window();
        // SAFETY: janela viva (o chamador segura o lock dela); sem superfície
        // EGL nela agora, então dá pra mudar a geometria.
        unsafe {
            // 0x0 volta ao tamanho da Surface; o formato é o da config do EGL.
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
            // Na tela, intervalo 0: o eglSwapBuffers não espera a tela pegar o
            // frame anterior (com 1, no LRPS2, essa espera levava ~1/4 do tempo
            // da thread que desenha e emula). Um frame ainda não mostrado é
            // trocado pelo novo; quem dita o ritmo é o áudio.
            // Na captura fica o padrão (1): o ImageReader conta um frame por
            // imagem e não pode perder nenhum.
            if !win.capture() {
                eglSwapInterval(self.display, 0);
            }
            self.window = Some(WindowSurface { native, surface, geometry });
        }
        true
    }

    /// Desenha o frame novo (`w` x `h` no FBO) na janela e troca o buffer.
    fn present(&mut self, (w, h): (u32, u32), window: Option<&Window>, view: crate::options::View) {
        let Some(win) = window else { return };
        let (w, h) = (w.min(self.fbo.width), h.min(self.fbo.height));
        if w == 0 || h == 0 || !self.ensure_surface(win, w, h) {
            return;
        }
        let Some(ws) = self.window.as_ref() else { return };
        let (gl, draw) = (&self.gl, &self.draw);
        // SAFETY: contexto ativo com a superfície da janela (ensure_surface).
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
            // O viewport do GL conta de baixo.
            let y = sh as i32 - y - vh;

            // O estado é do core, e ele lembra o que deixou ligado (o LRPS2
            // não religa o VAO dele se acha que continua ali): guarda tudo
            // que o desenho muda e devolve depois.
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

            // O frame ocupa o canto (0,0)-(w,h) da textura. bottom_left_origin:
            // a linha 0 é a de baixo, como na tela; senão, vira.
            // Com zoom, só o recorte (cx, cy, cw, ch), contado de cima no frame.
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

    /// Chama o context_destroy do core (contexto ativo). Vem antes do
    /// retro_unload_game, como no RetroArch: o SwanStation, por exemplo, volta
    /// pro renderizador por software aqui e conta com o jogo ainda carregado.
    pub fn context_destroy(&self) {
        if let Some(destroy) = self.cb.context_destroy {
            // SAFETY: callback do core, com o contexto ativo nesta thread.
            unsafe { destroy() };
        }
    }

    /// Fim da sessão: apaga tudo e solta o contexto desta thread.
    pub fn destroy(mut self) {
        self.drop_window();
        FBO.store(0, Relaxed);
        // SAFETY: objetos criados em `new`, com o contexto ativo.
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

/// O estado GL do core que o [Gles::present] muda: volta igual depois do
/// desenho, pro próximo retro_run achar tudo como deixou.
struct CoreState {
    draw_fbo: u32,
    read_fbo: u32,
    vao: u32,
    program: u32,
    active_texture: u32,
    /// Textura 2D e sampler da unidade 0, a que o desenho usa.
    texture0: u32,
    sampler0: u32,
    viewport: [i32; 4],
    color_mask: [u8; 4],
    clear_color: [f32; 4],
    /// Quais de [CoreState::CAPS] estavam ligados (o desenho desliga todos).
    enabled: [bool; 5],
}

impl CoreState {
    const CAPS: [u32; 5] = [gl::SCISSOR_TEST, gl::BLEND, gl::DEPTH_TEST, gl::STENCIL_TEST, gl::CULL_FACE];

    /// # Safety
    /// Contexto do core ativo nesta thread.
    unsafe fn save(gl: &Gl, draw: &GlDraw) -> CoreState {
        // SAFETY: só consultas, no contexto ativo (garantido por quem chama).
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
    /// O mesmo contexto do [CoreState::save].
    unsafe fn restore(&self, gl: &Gl, draw: &GlDraw) {
        // SAFETY: objetos do core, que continuam vivos (garantido por quem chama).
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

/// Config RGB8 que serve a janela e o pbuffer com GLES 3. Prefere sem alfa e
/// com o formato RGBX_8888: o ImageReader da captura é RGBX e recusa buffer
/// de outro formato.
///
/// # Safety
/// `display` inicializado.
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
    // SAFETY: arrays do tamanho informado.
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
/// Contexto ativo.
unsafe fn link_program(draw: &GlDraw) -> Result<u32, String> {
    // SAFETY: contexto ativo; fontes terminadas em zero.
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
