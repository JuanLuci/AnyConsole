// SPDX-License-Identifier: MIT
//! Callback `environment` do libretro, comum às sessões do Android (`host.rs`)
//! e do Windows (`anyconsole-winhost`, `session.rs`), e o estado que ele
//! consulta.
//!
//! Aqui fica só o que não depende de plataforma: opções do core
//! (SET_VARIABLES / GET_VARIABLE, ver `options.rs`), log do core
//! (GET_LOG_INTERFACE, pelo shim em `csrc/log.c`), pastas de sistema e de
//! saves, a interface de arquivos (GET_VFS_INTERFACE, ver `vfs.rs`) e os
//! comandos informativos. O que é da plataforma entra por fora:
//! o formato de pixel fica no estado da sessão, que passa o atômico dela pra
//! [`environment`], o log vai pra função registrada com [`set_logger`] e a
//! renderização por hardware (SET_HW_RENDER / GET_PREFERRED_HW_RENDER) vai
//! pro [`HwHook`] registrado com [`set_hw_hook`]: o contexto (WGL no Windows,
//! EGL no Android) é de cada plataforma.
//!
//! Callbacks libretro não recebem ponteiro de contexto, então o estado vive em
//! estáticos. Nas duas plataformas um processo roda um core por vez.

use core::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use crate::options::Options;
use crate::retro::*;
use crate::vfs;

/// Opções do shell e variáveis do core. Ver `options.rs`.
static OPTIONS: Mutex<Option<Options>> = Mutex::new(None);
/// (pasta de sistema/BIOS, pasta de saves). Ponteiros entregues ao core
/// precisam viver pra sempre.
static DIRS: OnceLock<(CString, CString)> = OnceLock::new();
static LOGGER: OnceLock<fn(Level, &str)> = OnceLock::new();
static HW_HOOK: Mutex<Option<HwHook>> = Mutex::new(None);
/// Frame que roda sem aparecer (run-ahead): o vídeo dele é descartado.
pub static FRAME_HIDDEN: AtomicBool = AtomicBool::new(false);
/// Frame sem som (acelerado, câmera lenta, voltando no tempo, run-ahead).
pub static FRAME_QUIET: AtomicBool = AtomicBool::new(false);

/// Troca de disco do core (SET_DISK_CONTROL_(EXT_)INTERFACE).
static DISK: Mutex<Option<DiskControl>> = Mutex::new(None);

/// A interface de troca de disco que o core entregou.
pub fn disk_control() -> Option<DiskControl> {
    *DISK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Vibração pedida pelo core, por porta: (forte << 16) | fraca.
static RUMBLE: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
/// O core pediu a interface de vibração (GET_RUMBLE_INTERFACE).
static RUMBLE_USED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn set_rumble_state(port: c_uint, effect: c_uint, strength: u16) -> bool {
    let Some(slot) = RUMBLE.get(port as usize) else { return false };
    let (shift, keep) = if effect == 0 { (16, 0x0000_FFFF) } else { (0, 0xFFFF_0000) };
    // Laço de troca em vez de fetch_update: o nome dele muda entre versões do Rust.
    let mut v = slot.load(Relaxed);
    while let Err(now) = slot.compare_exchange_weak(v, (v & keep) | (u32::from(strength) << shift), Relaxed, Relaxed) {
        v = now;
    }
    true
}

/// Vibração da porta agora, (forte << 16) | fraca; None se o core não vibra.
pub fn rumble(port: usize) -> Option<u32> {
    if !RUMBLE_USED.load(Relaxed) {
        return None;
    }
    RUMBLE.get(port).map(|r| r.load(Relaxed))
}

/// Jogo novo: o core entrega as interfaces (vibração, discos) de novo se quiser.
pub fn reset_session_interfaces() {
    *DISK.lock().unwrap_or_else(|e| e.into_inner()) = None;
    RUMBLE_USED.store(false, Relaxed);
    for r in &RUMBLE {
        r.store(0, Relaxed);
    }
}

/// Quem atende a renderização por hardware na plataforma.
#[derive(Clone, Copy, Debug)]
pub struct HwHook {
    /// Resposta do GET_PREFERRED_HW_RENDER (um `HW_CONTEXT_*`).
    pub preferred: u32,
    /// SET_HW_RENDER: aceita ou recusa o pedido do core. Se aceitar, preenche
    /// `get_current_framebuffer` e `get_proc_address` e guarda uma cópia; o
    /// contexto é criado depois do retro_load_game, como libretro.h pede.
    pub request: fn(&mut HwRenderCallback) -> bool,
    /// Vulkan (libretro_vulkan.h), na plataforma que tem.
    pub vulkan: Option<VulkanHook>,
}

/// Os comandos do environment que só o Vulkan usa.
#[derive(Clone, Copy, Debug)]
pub struct VulkanHook {
    /// GET_HW_RENDER_INTERFACE: a interface da sessão atual (NULL sem sessão).
    pub interface: fn() -> *const c_void,
    /// SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE: guarda a do core.
    pub negotiation: unsafe fn(*const c_void) -> bool,
    /// GET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE_SUPPORT: preenche a versão.
    pub negotiation_support: unsafe fn(*mut c_void) -> bool,
}

/// Registra (ou tira, com None) quem atende a renderização por hardware. Sem
/// registro, o core ouve "não" e fica no software.
pub fn set_hw_hook(hook: Option<HwHook>) {
    *HW_HOOK.lock().unwrap_or_else(|e| e.into_inner()) = hook;
}

/// Quem guarda o mapa de memória do core (SET_MEMORY_MAPS); recebe o
/// ponteiro do `retro_memory_map` (ou NULL) e copia o que precisar.
static MEMORY_MAP_HOOK: Mutex<Option<unsafe fn(*const c_void)>> = Mutex::new(None);

pub fn set_memory_map_hook(hook: Option<unsafe fn(*const c_void)>) {
    *MEMORY_MAP_HOOK.lock().unwrap_or_else(|e| e.into_inner()) = hook;
}

fn hw_hook() -> Option<HwHook> {
    *HW_HOOK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Nível de uma mensagem de log do core (RETRO_LOG_DEBUG é descartado).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

pub fn with_options<R>(f: impl FnOnce(&mut Options) -> R) -> R {
    f(OPTIONS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Options::default))
}

/// Opção vinda do shell (`anyconsole.*` ou variável do core).
pub fn set_option(key: &str, value: &str) {
    with_options(|o| o.set(key, value));
}

/// Define as pastas de sistema/BIOS e de saves. Só a primeira chamada vale:
/// o core pode ter guardado os ponteiros entregues antes.
pub fn init_dirs(system: &CStr, save: &CStr) -> &'static (CString, CString) {
    DIRS.get_or_init(|| (system.to_owned(), save.to_owned()))
}

pub fn dirs() -> Option<&'static (CString, CString)> {
    DIRS.get()
}

/// Pra onde vão as mensagens do core. Só a primeira chamada vale; sem
/// nenhuma, vão pro stderr.
pub fn set_logger(f: fn(Level, &str)) {
    let _ = LOGGER.set(f);
}

pub(crate) fn log(level: Level, msg: &str) {
    match LOGGER.get() {
        Some(f) => f(level, msg),
        None => eprintln!("{msg}"),
    }
}

/// Atende um comando do `environment`. A sessão registra no core uma função
/// `extern "C"` que chama esta com o atômico onde guarda o formato de pixel.
///
/// # Safety
/// `data` tem que ser o que libretro.h define pra `cmd` (é o core quem chama).
pub unsafe fn environment(cmd: c_uint, data: *mut c_void, pixel_format: &AtomicU32) -> bool {
    // SAFETY: o tipo de `data` é definido por `cmd` em libretro.h.
    unsafe {
        match cmd {
            ENV_GET_CAN_DUPE if !data.is_null() => {
                *(data as *mut bool) = true;
                true
            }
            ENV_SET_PIXEL_FORMAT if !data.is_null() => {
                let format = *(data as *const u32);
                if format <= PIXEL_FORMAT_RGB565 {
                    pixel_format.store(format, Relaxed);
                    true
                } else {
                    false
                }
            }
            ENV_GET_SYSTEM_DIRECTORY | ENV_GET_SAVE_DIRECTORY if !data.is_null() => match DIRS.get() {
                Some((system, save)) => {
                    let dir = if cmd == ENV_GET_SYSTEM_DIRECTORY { system } else { save };
                    *(data as *mut *const c_char) = dir.as_ptr();
                    true
                }
                None => false,
            },
            ENV_GET_VARIABLE_UPDATE if !data.is_null() => {
                *(data as *mut bool) = with_options(Options::take_updated);
                true
            }
            // Sem GET_CORE_OPTIONS_VERSION, o core declara as opções com
            // SET_VARIABLES, que é o que implementamos.
            ENV_GET_CORE_OPTIONS_VERSION => false,
            ENV_SET_VARIABLES if !data.is_null() => {
                let mut var = data as *const RetroVariable;
                with_options(|o| {
                    while !(*var).key.is_null() {
                        if !(*var).value.is_null() {
                            let key = CStr::from_ptr((*var).key).to_string_lossy();
                            o.declare(&key, &CStr::from_ptr((*var).value).to_string_lossy());
                        }
                        var = var.add(1);
                    }
                });
                true
            }
            ENV_GET_VARIABLE if !data.is_null() => {
                let var = data as *mut RetroVariable;
                if (*var).key.is_null() {
                    return false;
                }
                let key = CStr::from_ptr((*var).key).to_string_lossy();
                // O ponteiro aponta pra uma CString guardada nas opções.
                let value = with_options(|o| o.get(&key).map(|v| v.as_ptr()));
                (*var).value = value.unwrap_or(core::ptr::null());
                value.is_some()
            }
            ENV_GET_LOG_INTERFACE if !data.is_null() => {
                (*(data as *mut RetroLogCallback)).log = anyconsole_retro_log;
                true
            }
            ENV_GET_CORE_ASSETS_DIRECTORY if !data.is_null() => match DIRS.get() {
                Some((system, _)) => {
                    *(data as *mut *const c_char) = system.as_ptr();
                    true
                }
                None => false,
            },
            ENV_GET_LANGUAGE if !data.is_null() => {
                *(data as *mut c_uint) = 0; // inglês
                true
            }
            ENV_GET_INPUT_BITMASKS => true,
            ENV_GET_DISK_CONTROL_INTERFACE_VERSION if !data.is_null() => {
                *(data as *mut c_uint) = 1;
                true
            }
            ENV_SET_DISK_CONTROL_INTERFACE if !data.is_null() => {
                let mut d = DiskControl::default();
                // Só os campos da interface antiga existem do lado do core.
                core::ptr::copy_nonoverlapping(
                    data as *const u8,
                    (&raw mut d).cast::<u8>(),
                    DISK_CONTROL_BASIC_FIELDS * size_of::<usize>(),
                );
                *DISK.lock().unwrap_or_else(|e| e.into_inner()) = Some(d);
                true
            }
            ENV_SET_DISK_CONTROL_EXT_INTERFACE if !data.is_null() => {
                *DISK.lock().unwrap_or_else(|e| e.into_inner()) = Some(*(data as *const DiskControl));
                true
            }
            ENV_GET_RUMBLE_INTERFACE if !data.is_null() => {
                (*(data as *mut RumbleInterface)).set_rumble_state = Some(set_rumble_state);
                RUMBLE_USED.store(true, Relaxed);
                true
            }
            // Arquivos pela nossa VFS: no Android, a ROM sai do fd sem cópia (vfs.rs).
            ENV_GET_VFS_INTERFACE if !data.is_null() => vfs::get_interface(data.cast()),
            ENV_GET_AUDIO_VIDEO_ENABLE if !data.is_null() => {
                // O core pode pular o trabalho do que não vai aparecer nem tocar.
                let video = !FRAME_HIDDEN.load(Relaxed);
                let audio = with_options(|o| o.audio) && !FRAME_QUIET.load(Relaxed);
                *(data as *mut c_int) = i32::from(video) | if audio { 2 } else { 0 };
                true
            }
            // Aceitas sem fazer nada: informativas pro frontend.
            ENV_SET_PERFORMANCE_LEVEL
            | ENV_SET_INPUT_DESCRIPTORS
            | ENV_SET_SUPPORT_NO_GAME
            | ENV_SET_CONTROLLER_INFO => true,
            // O mapa de memória serve às conquistas (cheevos.rs), onde houver.
            ENV_SET_MEMORY_MAPS => {
                if let Some(hook) = *MEMORY_MAP_HOOK.lock().unwrap_or_else(|e| e.into_inner()) {
                    hook(data.cast_const());
                }
                true
            }
            // A proporção vale na hora; o resto do av_info fica com o do load.
            ENV_SET_GEOMETRY if !data.is_null() => {
                crate::video::set_core_aspect((*(data as *const GameGeometry)).aspect_ratio);
                true
            }
            ENV_SET_SYSTEM_AV_INFO if !data.is_null() => {
                crate::video::set_core_aspect((*(data as *const SystemAvInfo)).geometry.aspect_ratio);
                true
            }
            ENV_SET_GEOMETRY | ENV_SET_SYSTEM_AV_INFO | ENV_SHUTDOWN => true,
            // O hook é copiado pra fora do lock: o `request` pode logar etc.
            ENV_SET_HW_RENDER if !data.is_null() => match hw_hook() {
                Some(hook) => (hook.request)(&mut *(data as *mut HwRenderCallback)),
                None => false,
            },
            ENV_GET_PREFERRED_HW_RENDER if !data.is_null() => match hw_hook() {
                Some(hook) => {
                    *(data as *mut c_uint) = hook.preferred;
                    true
                }
                None => false,
            },
            ENV_GET_HW_RENDER_INTERFACE if !data.is_null() => match hw_hook().and_then(|h| h.vulkan) {
                Some(vk) => {
                    let iface = (vk.interface)();
                    *(data as *mut *const c_void) = iface;
                    !iface.is_null()
                }
                None => false,
            },
            ENV_SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE if !data.is_null() => {
                match hw_hook().and_then(|h| h.vulkan) {
                    Some(vk) => (vk.negotiation)(data),
                    None => false,
                }
            }
            ENV_GET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE_SUPPORT if !data.is_null() => {
                match hw_hook().and_then(|h| h.vulkan) {
                    Some(vk) => (vk.negotiation_support)(data),
                    None => false,
                }
            }
            // Rumble, câmera etc.: ainda não.
            _ => false,
        }
    }
}

unsafe extern "C" {
    /// csrc/log.c: formata a mensagem (printf) e chama o sink abaixo.
    fn anyconsole_retro_log(level: c_int, fmt: *const c_char, ...);
}

#[unsafe(no_mangle)]
extern "C" fn anyconsole_retro_log_sink(level: c_int, message: *const c_char) {
    if message.is_null() || level < 1 {
        return; // RETRO_LOG_DEBUG fica de fora: cores são verborrágicos
    }
    // SAFETY: string terminada em zero montada pelo shim.
    let text = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    let level = match level {
        1 => Level::Info,
        2 => Level::Warn,
        _ => Level::Error,
    };
    log(level, &format!("[core] {}", text.trim_end()));
}

// ---- Utilidades das sessões ----

/// String C do core, ou `fallback` se for NULL.
///
/// # Safety
/// `p` é NULL ou uma string terminada em zero válida durante a chamada.
pub unsafe fn cstr_or(p: *const c_char, fallback: &str) -> String {
    if p.is_null() {
        fallback.into()
    } else {
        // SAFETY: ver acima.
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

pub fn sanitize(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect()
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Identidade de uma ROM: hash do primeiro MiB (`head` pode ter mais, o resto
/// é ignorado) com o tamanho total.
pub fn rom_id(head: &[u8], size: usize) -> u64 {
    fnv1a(&head[..head.len().min(1 << 20)]) ^ size as u64
}

/// Nome do arquivo de SRAM. Igual nas duas plataformas: o save de uma vale na outra.
pub fn sram_name(core_name: &str, rom_id: u64) -> String {
    format!("{}-{rom_id:016x}.srm", sanitize(core_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    /// As opções são globais: os testes que mexem nelas rodam um de cada vez.
    static SERIAL: Mutex<()> = Mutex::new(());
    static LOGGED: Mutex<Vec<(Level, String)>> = Mutex::new(Vec::new());

    fn serial() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn env(cmd: c_uint, data: *mut c_void) -> bool {
        static FORMAT: AtomicU32 = AtomicU32::new(PIXEL_FORMAT_0RGB1555);
        // SAFETY: cada teste passa o tipo certo pra `cmd`.
        unsafe { environment(cmd, data, &FORMAT) }
    }

    fn get_variable(key: &CStr) -> Option<String> {
        let mut var = RetroVariable { key: key.as_ptr(), value: core::ptr::null() };
        let found = env(ENV_GET_VARIABLE, (&raw mut var).cast());
        assert_eq!(found, !var.value.is_null());
        // SAFETY: CString guardada nas opções.
        found.then(|| unsafe { CStr::from_ptr(var.value) }.to_string_lossy().into_owned())
    }

    #[test]
    fn variables_round_trip_through_environment() {
        let _g = serial();
        with_options(Options::reset_core);
        assert!(!env(ENV_GET_CORE_OPTIONS_VERSION, core::ptr::null_mut()));
        let mut vars = [
            RetroVariable { key: c"teste_bios".as_ptr(), value: c"Pular a BIOS; OFF|ON".as_ptr() },
            RetroVariable { key: c"teste_cor".as_ptr(), value: c"Paleta; padrão|cinza".as_ptr() },
            RetroVariable { key: core::ptr::null(), value: core::ptr::null() },
        ];
        assert!(env(ENV_SET_VARIABLES, vars.as_mut_ptr().cast()));
        assert_eq!(get_variable(c"teste_bios").as_deref(), Some("OFF"));
        assert_eq!(get_variable(c"teste_cor").as_deref(), Some("padrão"));
        assert_eq!(get_variable(c"nao_existe"), None);

        let mut updated = false;
        assert!(env(ENV_GET_VARIABLE_UPDATE, (&raw mut updated).cast()));
        assert!(!updated);
        set_option("teste_bios", "ON");
        assert!(env(ENV_GET_VARIABLE_UPDATE, (&raw mut updated).cast()));
        assert!(updated);
        assert_eq!(get_variable(c"teste_bios").as_deref(), Some("ON"));
        set_option("teste_bios", "talvez"); // fora da lista: volta ao padrão
        assert_eq!(get_variable(c"teste_bios").as_deref(), Some("OFF"));
        set_option("teste_bios", "OFF");
    }

    #[test]
    fn pixel_format_goes_to_the_session_atomic() {
        let format = AtomicU32::new(PIXEL_FORMAT_0RGB1555);
        let mut f = PIXEL_FORMAT_RGB565;
        // SAFETY: SET_PIXEL_FORMAT recebe *const u32.
        unsafe {
            assert!(environment(ENV_SET_PIXEL_FORMAT, (&raw mut f).cast(), &format));
            assert_eq!(format.load(Relaxed), PIXEL_FORMAT_RGB565);
            f = 7;
            assert!(!environment(ENV_SET_PIXEL_FORMAT, (&raw mut f).cast(), &format));
            assert_eq!(format.load(Relaxed), PIXEL_FORMAT_RGB565);
        }
    }

    #[test]
    fn rumble_interface_keeps_both_motors_per_port() {
        let _g = serial();
        reset_session_interfaces();
        assert_eq!(rumble(0), None, "o core ainda não pediu");
        let mut iface = RumbleInterface { set_rumble_state: None };
        assert!(env(ENV_GET_RUMBLE_INTERFACE, (&raw mut iface).cast()));
        let set = iface.set_rumble_state.expect("interface preenchida");
        // SAFETY: a função que o environment entregou.
        unsafe {
            assert!(set(0, 0, 0xFFFF));
            assert!(set(0, 1, 0x1234));
            assert!(set(1, 1, 7));
            assert!(!set(9, 0, 1), "porta que não existe");
        }
        assert_eq!(rumble(0), Some(0xFFFF_1234));
        assert_eq!(rumble(1), Some(7));
        // SAFETY: idem.
        unsafe { assert!(set(0, 0, 0)) };
        assert_eq!(rumble(0), Some(0x1234));
        reset_session_interfaces();
        assert_eq!(rumble(0), None);
    }

    #[test]
    fn disk_control_old_interface_has_no_labels() {
        let _g = serial();
        reset_session_interfaces();
        assert!(disk_control().is_none());
        unsafe extern "C" fn three() -> c_uint {
            3
        }
        let mut basic = [0usize; DISK_CONTROL_BASIC_FIELDS];
        basic[4] = three as usize; // get_num_images
        assert!(env(ENV_SET_DISK_CONTROL_INTERFACE, basic.as_mut_ptr().cast()));
        let d = disk_control().expect("interface guardada");
        // SAFETY: a função do teste.
        assert_eq!(unsafe { d.get_num_images.unwrap()() }, 3);
        assert!(d.get_image_label.is_none() && d.get_image_path.is_none());
        let mut version: c_uint = 0;
        assert!(env(ENV_GET_DISK_CONTROL_INTERFACE_VERSION, (&raw mut version).cast()));
        assert_eq!(version, 1);
        reset_session_interfaces();
        assert!(disk_control().is_none());
    }

    #[test]
    fn audio_video_enable_follows_the_audio_option() {
        let _g = serial();
        let mut flags: c_int = 0;
        set_option("anyconsole.audio", "off");
        assert!(env(ENV_GET_AUDIO_VIDEO_ENABLE, (&raw mut flags).cast()));
        assert_eq!(flags, 1);
        set_option("anyconsole.audio", "on");
        assert!(env(ENV_GET_AUDIO_VIDEO_ENABLE, (&raw mut flags).cast()));
        assert_eq!(flags, 3);
    }

    #[test]
    fn informational_and_unknown_commands() {
        let mut lang: c_uint = 99;
        assert!(env(ENV_GET_LANGUAGE, (&raw mut lang).cast()));
        assert_eq!(lang, 0);
        assert!(env(ENV_GET_INPUT_BITMASKS, core::ptr::null_mut()));
        assert!(env(ENV_SET_PERFORMANCE_LEVEL, core::ptr::null_mut()));
        let mut dupe = false;
        assert!(env(ENV_GET_CAN_DUPE, (&raw mut dupe).cast()));
        assert!(dupe);
        assert!(!env(13, core::ptr::null_mut()), "SET_DISK_CONTROL_INTERFACE não é suportado");
    }

    fn hw_request(cb: &mut HwRenderCallback) -> bool {
        unsafe extern "C" fn fb() -> usize {
            7
        }
        if cb.context_type != HW_CONTEXT_OPENGL_CORE {
            return false;
        }
        cb.get_current_framebuffer = Some(fb);
        true
    }

    #[test]
    fn hw_render_goes_to_the_platform_hook() {
        let _g = serial();
        let mut cb = HwRenderCallback {
            context_type: HW_CONTEXT_OPENGL_CORE,
            context_reset: None,
            get_current_framebuffer: None,
            get_proc_address: None,
            depth: true,
            stencil: false,
            bottom_left_origin: true,
            version_major: 3,
            version_minor: 3,
            cache_context: false,
            context_destroy: None,
            debug_context: false,
        };
        let mut preferred: c_uint = 99;
        set_hw_hook(None);
        assert!(!env(ENV_SET_HW_RENDER, (&raw mut cb).cast()), "sem hook: só software");
        assert!(!env(ENV_GET_PREFERRED_HW_RENDER, (&raw mut preferred).cast()));

        set_hw_hook(Some(HwHook { preferred: HW_CONTEXT_OPENGL_CORE, request: hw_request, vulkan: None }));
        assert!(env(ENV_GET_PREFERRED_HW_RENDER, (&raw mut preferred).cast()));
        assert_eq!(preferred, HW_CONTEXT_OPENGL_CORE);
        assert!(env(ENV_SET_HW_RENDER, (&raw mut cb).cast()));
        // SAFETY: preenchido pelo hook acima.
        assert_eq!(unsafe { cb.get_current_framebuffer.unwrap()() }, 7);
        cb.context_type = HW_CONTEXT_VULKAN;
        assert!(!env(ENV_SET_HW_RENDER, (&raw mut cb).cast()), "o hook recusa o que não sabe criar");
        set_hw_hook(None);
    }

    #[test]
    fn vfs_interface_is_offered() {
        let _g = vfs::test_serial();
        vfs::reset();
        let mut info = vfs::InterfaceInfo { required_interface_version: 3, iface: core::ptr::null() };
        assert!(env(ENV_GET_VFS_INTERFACE, (&raw mut info).cast()));
        assert_eq!(info.required_interface_version, vfs::VERSION);
        assert!(core::ptr::eq(info.iface, &vfs::INTERFACE));
        assert!(vfs::requested());
        assert!(!env(ENV_GET_VFS_INTERFACE, core::ptr::null_mut()));
        vfs::reset();
    }

    #[test]
    fn directories_are_fixed_by_the_first_call() {
        let (system, save) = init_dirs(c"sistema", c"saves");
        assert_eq!(init_dirs(c"outra", c"outra").0, *system);
        let mut p: *const c_char = core::ptr::null();
        assert!(env(ENV_GET_SAVE_DIRECTORY, (&raw mut p).cast()));
        assert_eq!(p, save.as_ptr());
        assert!(env(ENV_GET_CORE_ASSETS_DIRECTORY, (&raw mut p).cast()));
        assert_eq!(p, system.as_ptr());
    }

    #[test]
    fn core_log_goes_through_the_c_shim() {
        set_logger(|level, msg| LOGGED.lock().unwrap().push((level, msg.to_owned())));
        let mut cb = MaybeUninit::<RetroLogCallback>::uninit();
        assert!(env(ENV_GET_LOG_INTERFACE, cb.as_mut_ptr().cast()));
        // SAFETY: preenchido acima; formato printf com os argumentos certos.
        unsafe {
            let log = (*cb.as_ptr()).log;
            log(0, c"debug %d\n".as_ptr(), 1 as c_int);
            log(1, c"%s carregou %d bytes\n".as_ptr(), c"teste".as_ptr(), 42 as c_int);
            log(2, c"aviso\n".as_ptr());
            log(3, c"erro %.1f\n".as_ptr(), 2.5f64);
        }
        let logged = LOGGED.lock().unwrap();
        assert_eq!(
            *logged,
            [
                (Level::Info, "[core] teste carregou 42 bytes".to_owned()),
                (Level::Warn, "[core] aviso".to_owned()),
                (Level::Error, "[core] erro 2.5".to_owned()),
            ]
        );
    }

    #[test]
    fn sram_name_and_rom_id() {
        assert_eq!(sanitize("mGBA 0.10"), "mgba_0_10");
        assert_eq!(sram_name("mGBA", 0xab), "mgba-00000000000000ab.srm");
        let big = vec![7u8; (1 << 20) + 10];
        assert_eq!(rom_id(&big, big.len()), rom_id(&big[..1 << 20], big.len()));
        assert_ne!(rom_id(b"abc", 3), rom_id(b"abd", 3));
        assert_eq!(rom_id(&[], 0), 0xcbf29ce484222325);
    }
}
