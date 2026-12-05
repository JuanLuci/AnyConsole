// SPDX-License-Identifier: MIT
//! Sessão libretro do corehost: carrega o core, roda a emulação numa thread
//! própria e atende os callbacks (vídeo, áudio, input, environment).
//!
//! TODO: unificar com `runtime/retro/src/host.rs` (a sessão do Android). Os
//! dois têm a mesma lógica (callbacks, SRAM, save state, ritmo); o que muda é
//! a saída de vídeo (Surface x shared memory), o áudio (AAudio x WASAPI) e de
//! onde vêm os comandos (JNI x linhas no stdin). Ficou duplicado de propósito
//! enquanto o adaptador Android está sendo mexido em paralelo.
//!
//! Callbacks libretro não recebem ponteiro de contexto, então o estado vive em
//! estáticos. Um corehost roda um jogo e termina (como o processo do core no
//! Android), então isso não limita nada.
//!
//! Locks: a thread de emulação segura SESSION durante retro_run(); os
//! callbacks, chamados de dentro de retro_run(), só tocam em IO. Comandos do
//! shell pegam SESSION entre frames (esperam no máximo um frame).

use core::ffi::{CStr, c_char, c_uint, c_void};
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use anyconsole_ipc::frame::{FORMAT_XRGB8888, SharedFrames};
use anyconsole_ipc::{Channel, PORTS, PadState};
use anyconsole_retro::retro::*;

use crate::audio::Audio;
use crate::protocol::Command;

pub struct Options {
    pub core: PathBuf,
    pub input_handle: Option<isize>,
    pub frame_handle: Option<isize>,
    pub save_dir: PathBuf,
    pub system_dir: PathBuf,
    pub audio: bool,
}

struct Session {
    lib: CoreLib,
    av: SystemAvInfo,
    sram_path: PathBuf,
    reset: Option<unsafe extern "C" fn()>,
    /// O core pode guardar ponteiros pro conteúdo e pro caminho da ROM.
    _rom: Vec<u8>,
    _rom_path: CString,
}

/// Estado tocado pelos callbacks (thread de emulação) e pelos comandos.
struct Io {
    frames: Mutex<Option<SharedFrames>>,
    input: Mutex<Option<Box<Channel>>>,
    pads: Mutex<[PadState; PORTS]>,
    audio: Mutex<Option<Audio>>,
    /// Amostras do callback de amostra única, enviadas no fim do frame.
    pending: Mutex<Vec<i16>>,
    pixel_format: AtomicU32,
    /// Já avisou que o frame não cabe na região?
    warned_size: AtomicBool,
}

const EMPTY_PAD: PadState = PadState { time_ns: 0, buttons: 0, axes: [0.0; 6] };

static IO: Io = Io {
    frames: Mutex::new(None),
    input: Mutex::new(None),
    pads: Mutex::new([EMPTY_PAD; PORTS]),
    audio: Mutex::new(None),
    pending: Mutex::new(Vec::new()),
    pixel_format: AtomicU32::new(PIXEL_FORMAT_0RGB1555),
    warned_size: AtomicBool::new(false),
};

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// A DLL, carregada no início; vai pra Session no `load`.
static LIB: Mutex<Option<CoreLib>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static QUIT: AtomicBool = AtomicBool::new(false);
static AUDIO_ENABLED: AtomicBool = AtomicBool::new(true);
/// Frames rodados desde o load.
static FRAME: AtomicU64 = AtomicU64::new(0);
/// (pasta de sistema/BIOS, pasta de saves). Ponteiros entregues ao core
/// precisam viver pra sempre.
static DIRS: OnceLock<(CString, CString)> = OnceLock::new();

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn log(msg: &str) {
    eprintln!("[corehost] {msg}");
}

/// Carrega a DLL e abre as regiões de input e de frames. A thread de
/// emulação sobe aqui e fica parada até o `resume`.
pub fn start(opts: &Options) -> Result<std::thread::JoinHandle<()>, String> {
    for dir in [&opts.save_dir, &opts.system_dir] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let to_c = |p: &Path| CString::new(p.to_string_lossy().as_bytes()).map_err(|_| "caminho com NUL".to_string());
    let _ = DIRS.set((to_c(&opts.system_dir)?, to_c(&opts.save_dir)?));
    AUDIO_ENABLED.store(opts.audio, Relaxed);

    if let Some(h) = opts.input_handle {
        let channel = Channel::open(h).ok_or_else(|| format!("canal de input inválido (handle {h})"))?;
        *lock(&IO.input) = Some(channel);
    }
    if let Some(h) = opts.frame_handle {
        let frames = SharedFrames::open(h).ok_or_else(|| format!("região de frames inválida (handle {h})"))?;
        *lock(&IO.frames) = Some(frames);
    }
    *lock(&LIB) = Some(CoreLib::open(&opts.core)?);

    std::thread::Builder::new().name("retro-emu".into()).spawn(emu_loop).map_err(|e| format!("thread de emulação: {e}"))
}

/// Atende um comando do shell e devolve a linha de resposta.
pub fn handle(cmd: Command) -> String {
    let result = match cmd {
        Command::Load(path) => load(Path::new(path)),
        Command::Resume => resume(),
        Command::Pause => {
            pause();
            Ok(format!("frame={}", FRAME.load(Acquire)))
        }
        Command::Step(n) => step(n),
        Command::SaveState(path) => save_state(Path::new(path)),
        Command::LoadState(path) => load_state(Path::new(path)),
        Command::SaveSram => with_session(|s| Ok(if flush_sram(s) { String::new() } else { "sram=none".into() })),
        Command::Reset => with_session(|s| match s.reset {
            // SAFETY: entre frames, com o lock da sessão.
            Some(reset) => unsafe {
                reset();
                Ok(String::new())
            },
            None => Err("o core não exporta retro_reset".into()),
        }),
        Command::Status => Ok(format!(
            "frame={} running={} loaded={}",
            FRAME.load(Acquire),
            RUNNING.load(Acquire) as u8,
            lock(&SESSION).is_some() as u8
        )),
        Command::Quit => {
            shutdown();
            Ok(String::new())
        }
    };
    match result {
        Ok(s) if s.is_empty() => "ok".into(),
        Ok(s) => format!("ok {s}"),
        Err(e) => format!("err {}", e.replace('\n', " ")),
    }
}

fn with_session<T>(f: impl FnOnce(&Session) -> Result<T, String>) -> Result<T, String> {
    let guard = lock(&SESSION);
    f(guard.as_ref().ok_or("nenhum jogo carregado")?)
}

fn load(path: &Path) -> Result<String, String> {
    let rom = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let rom_path = CString::new(path.to_string_lossy().as_bytes()).map_err(|_| "caminho com NUL")?;
    let (_, save_dir) = DIRS.get().ok_or("pastas não configuradas")?;
    // Core libretro não é confiável pra reiniciar no mesmo processo: um jogo por corehost.
    let Some(lib) = lock(&LIB).take() else {
        return Err("este corehost já carregou um jogo; suba outro processo pra trocar de jogo".into());
    };

    // SAFETY: funções do core, chamadas na ordem exigida por libretro.h.
    unsafe {
        let api = (lib.api_version)();
        if api != API_VERSION {
            return Err(format!("core usa a API libretro {api}, esperado {API_VERSION}"));
        }
        IO.pixel_format.store(PIXEL_FORMAT_0RGB1555, Relaxed);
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

        let game = GameInfo {
            path: rom_path.as_ptr(),
            // Com need_fullpath o core lê o arquivo sozinho pelo caminho.
            data: if info.need_fullpath { core::ptr::null() } else { rom.as_ptr().cast() },
            size: rom.len(),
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

        // Mesmo nome de arquivo do Android: o save de um vale no outro.
        let id = fnv1a(&rom[..rom.len().min(1 << 20)]) ^ rom.len() as u64;
        let sram_path = PathBuf::from(save_dir.to_string_lossy().as_ref())
            .join(format!("{}-{:016x}.srm", sanitize(&name), id));
        let reset = {
            let p = crate::win::GetProcAddress(lib.handle(), c"retro_reset".as_ptr());
            (!p.is_null()).then(|| core::mem::transmute::<*mut c_void, unsafe extern "C" fn()>(p))
        };
        let session = Session { lib, av, sram_path, reset, _rom: rom, _rom_path: rom_path };
        load_sram(&session);
        log(&format!(
            "{name} {version}: {}x{} a {:.2} fps, áudio {:.0} Hz, save {}",
            av.geometry.base_width,
            av.geometry.base_height,
            av.timing.fps,
            av.timing.sample_rate,
            session.sram_path.display()
        ));

        if AUDIO_ENABLED.load(Relaxed) {
            match Audio::open(av.timing.sample_rate, av.timing.fps) {
                Ok(audio) => *lock(&IO.audio) = Some(audio),
                Err(e) => log(&format!("sem áudio ({e}); ritmo pelo timer")),
            }
        }
        FRAME.store(0, Release);
        *lock(&SESSION) = Some(session);

        let g = av.geometry;
        Ok(format!(
            "core={} version={} width={} height={} max_width={} max_height={} fps={} rate={}",
            name.replace(' ', "_"),
            version.replace(' ', "_"),
            g.base_width,
            g.base_height,
            g.max_width,
            g.max_height,
            av.timing.fps,
            av.timing.sample_rate
        ))
    }
}

fn resume() -> Result<String, String> {
    if lock(&SESSION).is_none() {
        return Err("nenhum jogo carregado".into());
    }
    if let Some(audio) = lock(&IO.audio).as_ref() {
        audio.set_playing(true);
    }
    RUNNING.store(true, Release);
    Ok(String::new())
}

fn pause() {
    RUNNING.store(false, Release);
    // Pegar o lock espera o frame em andamento terminar.
    if let Some(s) = lock(&SESSION).as_ref() {
        flush_sram(s);
    }
    if let Some(audio) = lock(&IO.audio).as_ref() {
        audio.set_playing(false);
    }
}

fn step(n: u64) -> Result<String, String> {
    if RUNNING.load(Acquire) {
        return Err("a emulação está rodando; mande pause antes de step".into());
    }
    if lock(&SESSION).is_none() {
        return Err("nenhum jogo carregado".into());
    }
    for _ in 0..n {
        run_frame();
    }
    Ok(format!("frame={}", FRAME.load(Acquire)))
}

fn save_state(path: &Path) -> Result<String, String> {
    let bytes = with_session(|s| {
        // SAFETY: entre frames (lock da sessão); buffer do tamanho pedido pelo core.
        unsafe {
            let size = (s.lib.serialize_size)();
            if size == 0 {
                return Err("o core não suporta save state".into());
            }
            let mut buf = vec![0u8; size];
            if !(s.lib.serialize)(buf.as_mut_ptr().cast(), size) {
                return Err("retro_serialize falhou".into());
            }
            Ok(buf)
        }
    })?;
    write_atomic(path, &bytes)?;
    Ok(format!("bytes={}", bytes.len()))
}

fn load_state(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    with_session(|s| {
        // SAFETY: entre frames; o core valida o conteúdo.
        if unsafe { (s.lib.unserialize)(bytes.as_ptr().cast(), bytes.len()) } {
            Ok(String::new())
        } else {
            Err("o core recusou o save state".into())
        }
    })
}

/// Fim do processo: para a emulação, grava o SRAM e descarrega o jogo.
pub fn shutdown() {
    RUNNING.store(false, Release);
    QUIT.store(true, Release);
    if let Some(s) = lock(&SESSION).take() {
        flush_sram(&s);
        // SAFETY: jogo carregado em load().
        unsafe {
            (s.lib.unload_game)();
            (s.lib.deinit)();
        }
        // A DLL continua carregada até o processo sair.
    }
    lock(&IO.audio).take();
}

/// Grava em `path.tmp` e renomeia por cima: nunca deixa um arquivo pela metade.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)
        .and_then(|_| std::fs::rename(&tmp, path)) // MoveFileEx com REPLACE_EXISTING
        .map_err(|e| format!("{}: {e}", path.display()))
}

// ---- Thread de emulação ----

/// Roda um frame (se houver jogo). Devolve o fps do core.
fn run_frame() -> Option<f64> {
    let fps = {
        let guard = lock(&SESSION);
        let s = guard.as_ref()?;
        // SAFETY: jogo carregado; o lock da sessão serializa retro_run.
        unsafe { (s.lib.run)() };
        FRAME.fetch_add(1, AcqRel);
        s.av.timing.fps
    };
    let samples = std::mem::take(&mut *lock(&IO.pending));
    if !samples.is_empty() {
        write_audio(&samples);
    }
    Some(fps)
}

fn emu_loop() {
    let mut next = Instant::now();
    while !QUIT.load(Acquire) {
        if !RUNNING.load(Acquire) {
            std::thread::sleep(Duration::from_millis(5));
            next = Instant::now();
            continue;
        }
        let Some(fps) = run_frame() else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        // Com áudio, a escrita na fila já dita o ritmo. Sem áudio, timer.
        if lock(&IO.audio).is_none() {
            next += Duration::from_secs_f64(1.0 / if fps > 1.0 { fps } else { 60.0 });
            sleep_until(next);
            if Instant::now() > next + Duration::from_millis(100) {
                next = Instant::now(); // atrasou demais (máquina lenta): não tenta compensar
            }
        }
    }
}

/// Dorme até `deadline` com precisão de ~0,1 ms: `sleep` até perto (o
/// corehost pede timer de 1 ms com timeBeginPeriod) e o resto em yield.
fn sleep_until(deadline: Instant) {
    loop {
        let now = Instant::now();
        if now >= deadline {
            return;
        }
        let left = deadline - now;
        if left > Duration::from_millis(2) {
            std::thread::sleep(left - Duration::from_millis(2));
        } else {
            std::thread::yield_now();
        }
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
            log(&format!("SRAM carregado: {} bytes", size.min(bytes.len())));
        }
    }
}

/// Grava o SRAM. Devolve false se o jogo não tem save de bateria.
fn flush_sram(s: &Session) -> bool {
    // SAFETY: idem.
    let bytes = unsafe {
        let data = (s.lib.get_memory_data)(MEMORY_SAVE_RAM) as *const u8;
        let size = (s.lib.get_memory_size)(MEMORY_SAVE_RAM);
        if data.is_null() || size == 0 {
            return false;
        }
        std::slice::from_raw_parts(data, size).to_vec()
    };
    if let Err(e) = write_atomic(&s.sram_path, &bytes) {
        log(&format!("não consegui gravar o SRAM: {e}"));
    }
    true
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
                *(data as *mut bool) = false;
                true
            }
            ENV_SET_GEOMETRY | ENV_SET_SYSTEM_AV_INFO | ENV_SHUTDOWN => true,
            // Opções de core, log, renderização por hardware etc.: ainda não.
            _ => false,
        }
    }
}

unsafe extern "C" fn video_refresh(data: *const c_void, width: c_uint, height: c_uint, pitch: usize) {
    // data == NULL: frame repetido (GET_CAN_DUPE); a região já tem o anterior.
    if data.is_null() || width == 0 || height == 0 {
        return;
    }
    let mut frames = lock(&IO.frames);
    let Some(mut writer) = frames.as_mut().and_then(|f| f.writer()) else { return };
    let format = IO.pixel_format.load(Relaxed);
    let frame = FRAME.load(Acquire) + 1;
    let ok = writer.write(width, height, FORMAT_XRGB8888, frame, |dst, dst_pitch| {
        // SAFETY: o core garante `height` linhas de `pitch` bytes em `data`.
        unsafe { crate::pixels::convert(data.cast(), width as usize, height as usize, pitch, format, dst, dst_pitch) }
    });
    if !ok && !IO.warned_size.swap(true, Relaxed) {
        let (w, h) = writer.max_size();
        log(&format!("frame {width}x{height} não cabe na região de frames ({w}x{h}); descartando"));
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

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
