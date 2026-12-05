// SPDX-License-Identifier: MIT
//! Sessão libretro: carrega o core, roda a emulação numa thread própria e
//! atende os callbacks (vídeo, áudio, input, environment).
//!
//! Callbacks libretro não recebem ponteiro de contexto, então o estado vive em
//! estáticos. Um processo de core roda um jogo por vez (o shell sobe um
//! processo por core), então isso não limita nada.
//!
//! Locks: a thread de emulação segura SESSION durante retro_run(); os
//! callbacks, chamados de dentro de retro_run(), só tocam em IO. Quem vem de
//! fora (binder) pega SESSION pra save state, o que espera no máximo um frame.

use core::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyconsole_ipc::{Channel, PORTS, PadState};

use crate::android::*;
use crate::audio::Audio;
use crate::options::*;
use crate::retro::*;
use crate::video::Window;

struct Rom {
    fd: c_int,
    path: CString,
    data: Vec<u8>,
    size: usize,
    id: u64,
    /// Cópia num arquivo de verdade, pra cores com need_fullpath.
    copy: Option<PathBuf>,
}

impl Drop for Rom {
    fn drop(&mut self) {
        // SAFETY: fd duplicado em Rom::open.
        unsafe { close(self.fd) };
        if let Some(copy) = &self.copy {
            let _ = std::fs::remove_file(copy);
        }
    }
}

impl Rom {
    /// Duplica o fd recebido do shell. Cores sem need_fullpath recebem o
    /// conteúdo em memória. Os com need_fullpath querem abrir o arquivo
    /// eles mesmos, e /proc/self/fd/N não serve: o arquivo é de outro app e
    /// reabrir pelo caminho é negado. Pra esses a ROM é copiada pro cache do
    /// plugin, com a extensão certa (muitos cores decidem o formato por ela).
    fn open(fd: c_int, need_fullpath: bool, valid_extensions: &str, cache_dir: &CStr) -> Result<Rom, String> {
        // SAFETY: operações em fd próprio; erros checados.
        let (own, size) = unsafe {
            let own = fcntl(fd, F_DUPFD_CLOEXEC, 0);
            if own < 0 {
                return Err("não foi possível duplicar o fd da ROM".into());
            }
            let size = lseek(own, 0, SEEK_END);
            if size < 0 {
                close(own);
                return Err("não foi possível medir a ROM".into());
            }
            (own, size as usize)
        };
        let mut rom = Rom {
            fd: own,
            path: CString::new(format!("/proc/self/fd/{own}")).unwrap(),
            data: Vec::new(),
            size,
            id: 0,
            copy: None,
        };
        if !need_fullpath {
            // SAFETY: fd próprio, aberto acima.
            rom.data = unsafe { read_at(own, size, 0) }?;
            rom.id = fnv1a(&rom.data[..size.min(1 << 20)]) ^ size as u64;
            return Ok(rom);
        }

        let name = with_options(|o| o.rom_name.clone());
        let file_name = copy_name(name.as_deref(), valid_extensions);
        let dir = PathBuf::from(cache_dir.to_string_lossy().as_ref());
        // Um jogo por processo: o que sobrou de uma sessão anterior é lixo.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("cache da ROM: {e}"))?;
        let target = dir.join(&file_name);
        rom.copy = Some(target.clone());
        let mut out = std::fs::File::create(&target).map_err(|e| format!("cache da ROM: {e}"))?;
        let mut hash_head = Vec::new();
        let mut done = 0;
        while done < size {
            let len = (size - done).min(4 << 20);
            // SAFETY: fd próprio.
            let chunk = unsafe { read_at(own, len, done) }?;
            if hash_head.len() < 1 << 20 {
                let take = (1 << 20) - hash_head.len();
                hash_head.extend_from_slice(&chunk[..chunk.len().min(take)]);
            }
            std::io::Write::write_all(&mut out, &chunk).map_err(|e| format!("cache da ROM: {e}"))?;
            done += len;
        }
        rom.id = fnv1a(&hash_head) ^ size as u64;
        rom.path = CString::new(target.to_string_lossy().as_bytes()).map_err(|_| "caminho inválido".to_string())?;
        Ok(rom)
    }
}

unsafe fn read_at(fd: c_int, len: usize, offset: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; len];
    let mut done = 0;
    while done < len {
        // SAFETY: buf tem `len` bytes.
        let n = unsafe { pread(fd, buf.as_mut_ptr().add(done).cast(), len - done, (offset + done) as i64) };
        if n <= 0 {
            return Err(format!("leitura da ROM parou em {done} de {len} bytes"));
        }
        done += n as usize;
    }
    Ok(buf)
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

struct Session {
    lib: CoreLib,
    av: SystemAvInfo,
    _rom: Rom,
    sram_path: PathBuf,
}

/// Estado tocado pelos callbacks (thread de emulação) e pelo binder.
struct Io {
    window: Mutex<Option<Window>>,
    input: Mutex<Option<Box<Channel>>>,
    pads: Mutex<[PadState; PORTS]>,
    audio: Mutex<Option<Audio>>,
    /// Amostras do callback de amostra única, enviadas no fim do frame.
    pending: Mutex<Vec<i16>>,
    pixel_format: AtomicU32,
}

const EMPTY_PAD: PadState = PadState { time_ns: 0, buttons: 0, axes: [0.0; 6] };

static IO: Io = Io {
    window: Mutex::new(None),
    input: Mutex::new(None),
    pads: Mutex::new([EMPTY_PAD; PORTS]),
    audio: Mutex::new(None),
    pending: Mutex::new(Vec::new()),
    pixel_format: AtomicU32::new(PIXEL_FORMAT_0RGB1555),
};

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// Opções do shell e variáveis do core. Ver options.rs.
static OPTIONS: Mutex<Option<Options>> = Mutex::new(None);
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// (pasta de sistema/BIOS, pasta de saves). Ponteiros entregues ao core
/// precisam viver pra sempre.
static DIRS: OnceLock<(CString, CString)> = OnceLock::new();

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn with_options<R>(f: impl FnOnce(&mut Options) -> R) -> R {
    f(lock(&OPTIONS).get_or_insert_with(Options::default))
}

// ---- API usada pelo JNI ----

pub fn load(
    lib_name: &CStr,
    system_dir: &CStr,
    save_dir: &CStr,
    cache_dir: &CStr,
    rom_fd: c_int,
) -> Result<(), String> {
    // Troca de jogo: encerra a sessão anterior mas fica com a Surface e o
    // canal de input, que o shell pode ter entregue antes do loadGame.
    stop_session();
    let (system_dir, save_dir) = DIRS.get_or_init(|| (system_dir.to_owned(), save_dir.to_owned()));
    for dir in [system_dir, save_dir] {
        let _ = std::fs::create_dir_all(dir.to_string_lossy().as_ref());
    }

    let lib = CoreLib::open(lib_name)?;
    // SAFETY: funções do core, chamadas na ordem exigida por libretro.h.
    unsafe {
        let api = (lib.api_version)();
        if api != API_VERSION {
            return Err(format!("core usa a API libretro {api}, esperado {API_VERSION}"));
        }
        IO.pixel_format.store(PIXEL_FORMAT_0RGB1555, Relaxed);
        with_options(Options::reset_core);
        (lib.set_environment)(environment);
        (lib.set_video_refresh)(video_refresh);
        (lib.set_audio_sample)(audio_sample);
        (lib.set_audio_sample_batch)(audio_sample_batch);
        (lib.set_input_poll)(input_poll);
        (lib.set_input_state)(input_state);
        (lib.init)();

        let mut info: SystemInfo = core::mem::zeroed();
        (lib.get_system_info)(&mut info);
        let name = cstr_or(info.library_name, "core");
        let version = cstr_or(info.library_version, "?");

        let extensions = cstr_or(info.valid_extensions, "");
        let rom = match Rom::open(rom_fd, info.need_fullpath, &extensions, cache_dir) {
            Ok(rom) => rom,
            Err(e) => {
                (lib.deinit)();
                return Err(e);
            }
        };
        let game = GameInfo {
            path: rom.path.as_ptr(),
            data: if rom.data.is_empty() { core::ptr::null() } else { rom.data.as_ptr().cast() },
            size: rom.size,
            meta: core::ptr::null(),
        };
        if !(lib.load_game)(&game) {
            (lib.deinit)();
            return Err(format!("{name} recusou a ROM"));
        }

        let mut av: SystemAvInfo = core::mem::zeroed();
        (lib.get_system_av_info)(&mut av);
        for port in 0..PORTS as c_uint {
            (lib.set_controller_port_device)(port, DEVICE_JOYPAD);
        }

        let sram_path = PathBuf::from(save_dir.to_string_lossy().as_ref())
            .join(format!("{}-{:016x}.srm", sanitize(&name), rom.id));
        let session = Session { lib, av, _rom: rom, sram_path };
        load_sram(&session);

        log(
            LOG_INFO,
            &format!(
                "{name} {version}: {}x{} a {:.2} fps, áudio {:.0} Hz, save {}",
                av.geometry.base_width,
                av.geometry.base_height,
                av.timing.fps,
                av.timing.sample_rate,
                session.sram_path.display()
            ),
        );
        *lock(&SESSION) = Some(session);
    }

    RUNNING.store(true, Release);
    *lock(&THREAD) = Some(
        std::thread::Builder::new()
            .name("retro-emu".into())
            .spawn(emu_loop)
            .map_err(|e| format!("thread de emulação: {e}"))?,
    );
    Ok(())
}

pub fn unload() {
    stop_session();
    lock(&IO.window).take();
    lock(&IO.input).take();
}

fn stop_session() {
    RUNNING.store(false, Release);
    if let Some(t) = lock(&THREAD).take() {
        let _ = t.join();
    }
    if let Some(s) = lock(&SESSION).take() {
        flush_sram(&s);
        // SAFETY: jogo carregado em load().
        unsafe {
            (s.lib.unload_game)();
            (s.lib.deinit)();
        }
        // A lib do core continua carregada: o shell encerra o processo do
        // core no fim da sessão, que é o jeito confiável de zerar um core libretro.
    }
    lock(&IO.audio).take();
}

pub fn set_window(window: Option<Window>) {
    let visible = window.is_some();
    *lock(&IO.window) = window;
    if let Some(audio) = lock(&IO.audio).as_mut() {
        if visible { audio.start() } else { audio.pause() }
    }
    if !visible {
        // App foi pro fundo: garante o save de bateria no disco.
        if let Some(s) = lock(&SESSION).as_ref() {
            flush_sram(s);
        }
    }
}

pub fn set_option(key: &str, value: &str) {
    with_options(|o| o.set(key, value));
}

/// A Surface atual é de captura (ImageReader)? Ver options.rs.
pub fn capture() -> bool {
    with_options(|o| o.capture)
}

pub fn set_input(channel: Option<Box<Channel>>) {
    *lock(&IO.input) = channel;
}

pub fn save_state() -> Option<Vec<u8>> {
    let guard = lock(&SESSION);
    let s = guard.as_ref()?;
    // SAFETY: entre frames (lock da sessão); buffer do tamanho pedido pelo core.
    unsafe {
        let size = (s.lib.serialize_size)();
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size];
        (s.lib.serialize)(buf.as_mut_ptr().cast(), size).then_some(buf)
    }
}

pub fn load_state(state: &[u8]) -> bool {
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return false };
    // SAFETY: entre frames; o core valida o conteúdo.
    unsafe { (s.lib.unserialize)(state.as_ptr().cast(), state.len()) }
}

// ---- Thread de emulação ----

fn emu_loop() {
    // O áudio abre aqui e não em load(): load() roda numa thread do binder,
    // atendendo o shell, e o AAudio aberto nela se identifica com o pacote do
    // shell e o uid do plugin. O audioserver recusa essa mistura.
    let (audio_on, throttle) = with_options(|o| (o.audio, o.throttle));
    let timing = lock(&SESSION).as_ref().map(|s| (s.av.timing.sample_rate, s.av.timing.fps));
    if let (Some((rate, fps)), true, true) = (timing, audio_on, throttle) {
        *lock(&IO.audio) = Audio::open(rate, fps);
    }

    let mut next = Instant::now();
    while RUNNING.load(Acquire) {
        if lock(&IO.window).is_none() {
            // Sem tela (app no fundo): pausa a emulação.
            std::thread::sleep(Duration::from_millis(20));
            next = Instant::now();
            continue;
        }
        let fps = {
            let guard = lock(&SESSION);
            let Some(s) = guard.as_ref() else { break };
            // SAFETY: jogo carregado; só esta thread chama retro_run.
            unsafe { (s.lib.run)() };
            s.av.timing.fps
        };
        flush_pending_audio();

        // Com áudio, a espera pela fila já dita o ritmo. Sem áudio, dorme
        // (a não ser que o shell tenha pedido velocidade máxima).
        if throttle && lock(&IO.audio).is_none() {
            next += Duration::from_secs_f64(1.0 / if fps > 1.0 { fps } else { 60.0 });
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else {
                next = now;
            }
        }
    }
}

fn flush_pending_audio() {
    let samples = std::mem::take(&mut *lock(&IO.pending));
    if !samples.is_empty() {
        write_audio(&samples);
    }
}

fn write_audio(samples: &[i16]) {
    if let Some(audio) = lock(&IO.audio).as_mut() {
        audio.write(samples);
    }
}

// ---- SRAM (save de bateria) ----

fn load_sram(s: &Session) {
    let Ok(bytes) = std::fs::read(&s.sram_path) else { return };
    // SAFETY: região de memória do core, do tamanho que ele informa.
    unsafe {
        let data = (s.lib.get_memory_data)(MEMORY_SAVE_RAM) as *mut u8;
        let size = (s.lib.get_memory_size)(MEMORY_SAVE_RAM);
        if !data.is_null() && size > 0 {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), data, size.min(bytes.len()));
        }
    }
}

fn flush_sram(s: &Session) {
    // SAFETY: idem.
    let bytes = unsafe {
        let data = (s.lib.get_memory_data)(MEMORY_SAVE_RAM) as *const u8;
        let size = (s.lib.get_memory_size)(MEMORY_SAVE_RAM);
        if data.is_null() || size == 0 {
            return;
        }
        std::slice::from_raw_parts(data, size).to_vec()
    };
    // Grava num temporário e renomeia: nunca deixa um save pela metade.
    let tmp = s.sram_path.with_extension("srm.tmp");
    if std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, &s.sram_path)).is_err() {
        log(LOG_WARN, &format!("não consegui gravar {}", s.sram_path.display()));
    }
}

// ---- Callbacks libretro ----

unsafe extern "C" fn environment(cmd: c_uint, data: *mut c_void) -> bool {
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
                    IO.pixel_format.store(format, Relaxed);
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
            ENV_GET_AUDIO_VIDEO_ENABLE if !data.is_null() => {
                let audio = with_options(|o| o.audio);
                *(data as *mut c_int) = 1 | if audio { 2 } else { 0 };
                true
            }
            // Aceitas sem fazer nada: informativas pro frontend.
            ENV_SET_PERFORMANCE_LEVEL
            | ENV_SET_INPUT_DESCRIPTORS
            | ENV_SET_SUPPORT_NO_GAME
            | ENV_SET_CONTROLLER_INFO
            | ENV_SET_MEMORY_MAPS => true,
            ENV_SET_GEOMETRY | ENV_SET_SYSTEM_AV_INFO | ENV_SHUTDOWN => true,
            // Renderização por hardware, rumble, câmera etc.: ainda não.
            _ => false,
        }
    }
}

unsafe extern "C" fn video_refresh(data: *const c_void, width: c_uint, height: c_uint, pitch: usize) {
    // data == NULL: frame repetido (GET_CAN_DUPE); a janela já mostra o anterior.
    if data.is_null() {
        return;
    }
    if let Some(window) = lock(&IO.window).as_mut() {
        window.present(data, width, height, pitch, IO.pixel_format.load(Relaxed));
    }
}

unsafe extern "C" fn audio_sample(left: i16, right: i16) {
    lock(&IO.pending).extend_from_slice(&[left, right]);
}

unsafe extern "C" fn audio_sample_batch(data: *const i16, frames: usize) -> usize {
    if !data.is_null() && frames > 0 {
        // SAFETY: o core entrega `frames` pares estéreo.
        write_audio(unsafe { std::slice::from_raw_parts(data, frames * 2) });
    }
    frames
}

unsafe extern "C" fn input_poll() {
    let mut input = lock(&IO.input);
    let Some(channel) = input.as_mut() else { return };
    let mut pads = lock(&IO.pads);
    for (port, pad) in pads.iter_mut().enumerate() {
        if channel.poll(port) {
            *pad = *channel.last();
        }
    }
}

unsafe extern "C" fn input_state(port: c_uint, device: c_uint, index: c_uint, id: c_uint) -> i16 {
    let pads = lock(&IO.pads);
    let Some(pad) = pads.get(port as usize) else { return 0 };
    // Dispositivos podem vir com subclasse (RETRO_DEVICE_SUBCLASS): a base é o byte baixo.
    match device & 0xFF {
        DEVICE_JOYPAD if id == DEVICE_ID_JOYPAD_MASK => {
            (0..16).filter(|&i| pad.buttons & joypad_bit(i) != 0).fold(0i16, |m, i| m | (1 << i))
        }
        DEVICE_JOYPAD => (pad.buttons & joypad_bit(id) != 0) as i16,
        DEVICE_ANALOG
            if index <= DEVICE_INDEX_ANALOG_RIGHT && (id == DEVICE_ID_ANALOG_X || id == DEVICE_ID_ANALOG_Y) =>
        {
            let v = pad.axes[(index * 2 + id) as usize];
            (v.clamp(-1.0, 1.0) * 32767.0) as i16
        }
        _ => 0,
    }
}

fn cstr_or(p: *const c_char, fallback: &str) -> String {
    if p.is_null() {
        fallback.into()
    } else {
        // SAFETY: string C do core, válida enquanto a lib estiver carregada.
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

fn sanitize(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect()
}

// ---- Tipos e log ----

#[repr(C)]
struct RetroVariable {
    key: *const c_char,
    value: *const c_char,
}

#[repr(C)]
struct RetroLogCallback {
    log: unsafe extern "C" fn(level: c_int, fmt: *const c_char, ...),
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
    let prio = match level {
        1 => LOG_INFO,
        2 => LOG_WARN,
        _ => LOG_ERROR,
    };
    log(prio, &format!("[core] {}", text.trim_end()));
}
