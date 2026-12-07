// SPDX-License-Identifier: MIT
//! Renderização por hardware (OpenGL) no corehost.
//!
//! Quando o core pede SET_HW_RENDER com OpenGL (compatibilidade ou core
//! profile), o corehost cria, depois do retro_load_game:
//! - uma janela escondida, que nunca aparece, numa thread própria que só
//!   atende mensagens (uma janela sem ninguém atendendo mensagens trava quem
//!   faz broadcast pro sistema);
//! - um contexto WGL na versão e no perfil pedidos (wglCreateContextAttribsARB,
//!   com o contexto legado de reserva quando o core aceita compatibilidade);
//! - um FBO do tamanho máximo do core, com depth/stencil se pedidos.
//!
//! O core desenha no FBO. No video_refresh com RETRO_HW_FRAME_BUFFER_VALID os
//! pixels são lidos (glReadPixels em BGRA, linhas invertidas quando
//! bottom_left_origin) direto pra região de frames, igual a um frame de
//! software: o shell não sabe a diferença.
//!
//! O contexto fica ativo só enquanto uma função do core roda ([`bind`]): a
//! emulação roda na thread `retro-emu` (resume) ou na dos comandos (step, save
//! state), e um contexto WGL só pode estar ativo numa thread por vez. Trocar
//! a cada frame custa pouco perto do glReadPixels, que já espera a GPU.

use core::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, mpsc};

use anyconsole_retro::env::HwHook;
use anyconsole_retro::gl::{self, Fbo, Gl};
use anyconsole_retro::retro::*;

use crate::win::*;

/// Pedido aceito no SET_HW_RENDER, esperando o fim do retro_load_game.
static PENDING: Mutex<Option<HwRenderCallback>> = Mutex::new(None);
static HW: Mutex<Option<Hw>> = Mutex::new(None);
/// FBO do core, lido sem lock: o core chama get_current_framebuffer de dentro
/// do context_reset e do retro_run.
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
    /// glReadPixels vai pra cá antes de virar (e ganhar alfa) na região de frames.
    scratch: Vec<u8>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn log(msg: &str) {
    eprintln!("[corehost] {msg}");
}

/// O que o corehost registra no `env`: prefere OpenGL core profile (o que os
/// cores modernos pedem quando ouvem isso) e aceita OpenGL de compatibilidade.
pub fn hook() -> HwHook {
    HwHook { preferred: HW_CONTEXT_OPENGL_CORE, request, vulkan: None }
}

fn request(cb: &mut HwRenderCallback) -> bool {
    let name = match cb.context_type {
        HW_CONTEXT_OPENGL => "OpenGL",
        HW_CONTEXT_OPENGL_CORE => "OpenGL core",
        other => {
            log(&format!("SET_HW_RENDER: contexto tipo {other} não suportado no Windows (só OpenGL)"));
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

/// O pedido do SET_HW_RENDER, se houve (e esquece ele).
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
    // SAFETY: nome terminado em zero vindo do core; ponteiro de função ou NULL.
    unsafe { core::mem::transmute::<*const c_void, ProcAddressFn>(gl_proc(CStr::from_ptr(sym))) }
}

/// Endereço de uma função GL: wglGetProcAddress acha as extensões e o que
/// veio depois do GL 1.1; o resto (glClear, glReadPixels...) só a
/// opengl32.dll exporta.
fn gl_proc(name: &CStr) -> *const c_void {
    // SAFETY: nome terminado em zero; opengl32 está linkada, então carregada.
    unsafe {
        let p = wglGetProcAddress(name.as_ptr());
        // Alguns drivers devolvem 1, 2, 3 ou -1 em vez de NULL.
        if !matches!(p as isize, -1..=3) {
            return p;
        }
        let module = GetModuleHandleW(wide("opengl32.dll").as_ptr());
        if module == 0 { core::ptr::null() } else { GetProcAddress(module as *mut c_void, name.as_ptr()) }
    }
}

/// Cria a janela, o contexto e o FBO (`max_w`x`max_h`) e chama o
/// context_reset do core. Devolve a descrição do contexto pro log.
pub fn start(cb: HwRenderCallback, max_w: u32, max_h: u32) -> Result<String, String> {
    let window = HiddenWindow::create()?;
    // SAFETY: janela viva (CS_OWNDC: o DC é dela até ser destruída).
    let dc = unsafe { GetDC(window.hwnd) };
    if dc == 0 {
        return Err("GetDC da janela escondida falhou".into());
    }
    // SAFETY: DC válido; o contexto criado fica ativo nesta thread até o fim.
    unsafe {
        let ctx = create_context(dc, &cb)?;
        if wglMakeCurrent(dc, ctx) == 0 {
            wglDeleteContext(ctx);
            return Err("wglMakeCurrent falhou".into());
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
        // Com o contexto ativo e sem segurar o HW: o core pode chamar
        // get_proc_address e get_current_framebuffer daqui.
        if let Some(reset) = cb.context_reset {
            reset();
        }
        wglMakeCurrent(0, 0);
        Ok(desc)
    }
}

/// Pixel format da janela e contexto na versão/perfil pedidos.
///
/// # Safety
/// `dc` é o DC da janela escondida.
unsafe fn create_context(dc: HDC, cb: &HwRenderCallback) -> Result<HGLRC, String> {
    let core_profile = cb.context_type == HW_CONTEXT_OPENGL_CORE;
    // SAFETY: estruturas preenchidas como o Win32 pede; erros checados.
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
            return Err("nenhum pixel format com OpenGL na janela escondida".into());
        }
        // O contexto legado vem primeiro: sem um contexto ativo não dá pra
        // pegar o wglCreateContextAttribsARB.
        let legacy = wglCreateContext(dc);
        if legacy == 0 {
            return Err("wglCreateContext falhou (driver sem OpenGL?)".into());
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
            // Core profile sem versão: 3.2 é a primeira que tem core profile.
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
                "o driver não criou um contexto OpenGL {}.{} core profile",
                cb.version_major.max(3),
                cb.version_minor
            ));
        }
        // Compatibilidade: o legado costuma ser a versão mais alta que o driver tem.
        log("wglCreateContextAttribsARB falhou; usando o contexto legado");
        Ok(legacy)
    }
}

/// Contexto ativo nesta thread enquanto o guarda existir (nada, sem
/// renderização por hardware). Não aninhar: o Drop solta o contexto.
pub struct Bound(bool);

pub fn bind() -> Bound {
    let hw = lock(&HW);
    let Some(h) = hw.as_ref() else { return Bound(false) };
    // SAFETY: DC e contexto vivos enquanto HW for Some.
    let ok = unsafe { wglMakeCurrent(h.dc, h.ctx) } != 0;
    if !ok && !WARNED_BIND.swap(true, Relaxed) {
        log("wglMakeCurrent falhou; o frame pode sair errado");
    }
    Bound(ok)
}

impl Drop for Bound {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: solta o contexto ativo nesta thread.
            unsafe { wglMakeCurrent(0, 0) };
        }
    }
}

/// Tamanho do frame que cabe no FBO (o core não deveria passar do máximo
/// que declarou; se passar, corta e avisa uma vez).
pub fn clamp(width: u32, height: u32) -> (u32, u32) {
    let hw = lock(&HW);
    let Some(h) = hw.as_ref() else { return (0, 0) };
    let size = (width.min(h.fbo.width), height.min(h.fbo.height));
    if size != (width, height) && !WARNED_SIZE.swap(true, Relaxed) {
        log(&format!("frame {width}x{height} maior que o FBO ({}x{}); cortando", h.fbo.width, h.fbo.height));
    }
    size
}

/// Lê o frame do FBO pra `dst` em XRGB8888. Chamado de dentro do
/// video_refresh, com o contexto ativo (o retro_run roda dentro de um [`bind`]).
pub fn read_frame(width: u32, height: u32, dst: &mut [u8], dst_pitch: usize) {
    let mut hw = lock(&HW);
    let Some(h) = hw.as_mut() else { return };
    let (w, ht) = (width as usize, height as usize);
    h.scratch.resize(w * ht * 4, 0);
    let gl = &h.gl;
    // SAFETY: contexto ativo; o scratch tem w*h*4 bytes e as linhas vêm sem
    // folga (PACK_ALIGNMENT 4, PACK_ROW_LENGTH 0). O estado do core que a
    // leitura muda é restaurado.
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

/// Chama o context_destroy do core. Precisa de um [`bind`] ativo; vem
/// depois do retro_unload_game e antes do retro_deinit, como no RetroArch.
pub fn context_destroy() {
    let destroy = lock(&HW).as_ref().and_then(|h| h.cb.context_destroy);
    if let Some(destroy) = destroy {
        // SAFETY: callback do core, com o contexto ativo (ver acima).
        unsafe { destroy() };
    }
}

/// Apaga o contexto e fecha a janela. Depois do retro_deinit, sem [`bind`] ativo.
pub fn teardown() {
    let Some(h) = lock(&HW).take() else { return };
    FBO.store(0, Relaxed);
    // SAFETY: contexto criado em start, não ativo em nenhuma thread agora;
    // apagar o contexto apaga o FBO junto.
    unsafe { wglDeleteContext(h.ctx) };
    // A janela fecha no Drop de `h`.
}

/// Janela escondida (nunca recebe ShowWindow) com uma thread atendendo as
/// mensagens dela. Só existe pro WGL ter um DC.
struct HiddenWindow {
    hwnd: HWND,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl HiddenWindow {
    fn create() -> Result<HiddenWindow, String> {
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("gl-janela".into())
            .spawn(move || {
                // SAFETY: a janela é desta thread; o loop atende as mensagens
                // dela até o WM_DESTROY.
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
            .map_err(|e| format!("thread da janela GL: {e}"))?;
        let hwnd = rx.recv().unwrap_or(0);
        if hwnd == 0 {
            let _ = thread.join();
            return Err("não consegui criar a janela escondida do OpenGL".into());
        }
        Ok(HiddenWindow { hwnd, thread: Some(thread) })
    }
}

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // SAFETY: janela viva; WM_CLOSE vira DestroyWindow na thread dela.
        unsafe { PostMessageW(self.hwnd, WM_CLOSE, 0, 0) };
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == WM_DESTROY {
        // SAFETY: encerra o loop de mensagens desta thread.
        unsafe { PostQuitMessage(0) };
        return 0;
    }
    // SAFETY: repasse padrão.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// # Safety
/// Chamar na thread que vai atender as mensagens da janela.
unsafe fn create_hidden_window() -> HWND {
    let class = wide("AnyConsoleGL");
    // SAFETY: estruturas válidas durante as chamadas.
    unsafe {
        let instance = GetModuleHandleW(core::ptr::null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            // CS_OWNDC: o DC (e o pixel format) é da janela, não emprestado.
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
        // Falha se a classe já existe (segunda sessão no processo): tudo bem.
        RegisterClassExW(&wc);
        // Sem WS_VISIBLE e sem ShowWindow: nunca aparece. Toolwindow e
        // noactivate pra não ir pra barra de tarefas nem roubar foco se alguém
        // a mostrar por engano.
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
