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
//!
//! Core com renderização por hardware (GLES ou Vulkan): ver `hw.rs`. O
//! contexto é da thread de emulação, que nesse caso também descarrega o
//! jogo no fim.

use core::ffi::{CStr, c_int, c_uint, c_void};
use std::ffi::CString;
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyconsole_ipc::{Channel, PORTS, PadState};

use crate::android::*;
use crate::audio::Audio;
use crate::env::{self, Level, cstr_or, rom_id, sram_name, with_options};
use crate::hw::{self, Hw};
use crate::options::*;
use crate::rewind::Rewind;
use crate::retro::*;
use crate::vfs;
use crate::video::Window;

struct Rom {
    fd: c_int,
    path: CString,
    data: Vec<u8>,
    size: usize,
    id: u64,
    /// Cópias em arquivos de verdade (a ROM e os extras), pra cores com
    /// need_fullpath sem VFS.
    copies: Vec<PathBuf>,
    /// Caminho virtual registrado na VFS (cores com need_fullpath e VFS).
    virtual_path: bool,
}

impl Drop for Rom {
    fn drop(&mut self) {
        // SAFETY: fd duplicado em Rom::open.
        unsafe { close(self.fd) };
        for copy in &self.copies {
            let _ = std::fs::remove_file(copy);
        }
        if self.virtual_path {
            vfs::clear_rom();
        }
    }
}

impl Rom {
    /// Duplica o fd recebido do shell. Cores sem need_fullpath recebem o
    /// conteúdo em memória. Os com need_fullpath querem abrir o arquivo
    /// eles mesmos, e /proc/self/fd/N não serve: o arquivo é de outro app e
    /// reabrir pelo caminho é negado. Se o core pediu a VFS do libretro, ele
    /// recebe um caminho virtual no cache do plugin, servido pelo fd (vfs.rs);
    /// senão a ROM é copiada pra esse caminho. Nos dois casos o nome tem a
    /// extensão certa (muitos cores decidem o formato por ela).
    ///
    /// Os arquivos extras (trilhas de um .cue, discos de um .m3u) vão pra
    /// mesma pasta, virtual ou copiados, com o nome que o shell deu. Cores
    /// sem need_fullpath recebem só a ROM; os extras são descartados.
    fn open(
        fd: c_int,
        extras: Vec<(String, std::fs::File)>,
        need_fullpath: bool,
        use_vfs: bool,
        valid_extensions: &str,
        cache_dir: &CStr,
    ) -> Result<Rom, String> {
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
            copies: Vec::new(),
            virtual_path: false,
        };
        let name = with_options(|o| o.rom_name.clone());
        let file_name = copy_name(name.as_deref(), valid_extensions);
        let dir = PathBuf::from(cache_dir.to_string_lossy().as_ref());
        // Um jogo por processo: o que sobrou de uma sessão anterior é lixo.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("cache da ROM: {e}"))?;
        let target = dir.join(&file_name);
        let target_c = CString::new(target.to_string_lossy().as_bytes()).map_err(|_| "caminho inválido".to_string())?;

        if !need_fullpath {
            // SAFETY: fd próprio, aberto acima.
            rom.data = unsafe { read_at(own, size, 0) }?;
            rom.id = rom_id(&rom.data, size);
            // Mesmo com os bytes na mão, tem core que olha o nome do caminho:
            // o Stella valida a extensão, o Gearsystem e o SameBoy escolhem o
            // console por ela. O caminho leva o nome do jogo e é um link pro
            // fd da ROM, então quem abrir lê o mesmo arquivo, sem cópia.
            match std::os::unix::fs::symlink(format!("/proc/self/fd/{own}"), &target) {
                Ok(()) => rom.path = target_c,
                Err(e) => log(LOG_WARN, &format!("link com o nome da ROM: {e}")),
            }
            return Ok(rom);
        }
        // O mesmo nome da ROM não pode vir de novo como extra.
        let extras: Vec<_> = extras.into_iter().filter(|(n, _)| !n.eq_ignore_ascii_case(&file_name)).collect();

        if use_vfs {
            // SAFETY: fd próprio.
            rom.id = rom_id(&unsafe { read_at(own, size.min(1 << 20), 0) }?, size);
            // A VFS fica com um fd próprio, fechado quando o último handle
            // do core fechar: um handle esquecido aberto nunca lê de um fd
            // já fechado e reaproveitado por outro arquivo.
            // SAFETY: fd próprio; o novo fd passa a ser do File.
            let file = unsafe {
                let vfs_fd = fcntl(own, F_DUPFD_CLOEXEC, 0);
                if vfs_fd < 0 {
                    return Err("não foi possível duplicar o fd da ROM".into());
                }
                std::fs::File::from_raw_fd(vfs_fd)
            };
            vfs::set_rom(target_c.clone(), file, size as u64);
            rom.virtual_path = true;
            rom.path = target_c;
            log(LOG_INFO, &format!("ROM pela VFS, sem cópia: {} ({size} bytes)", target.display()));
            for (name, file) in extras {
                let path = dir.join(&name);
                let len = file.metadata().map(|m| m.len()).map_err(|e| format!("{name}: {e}"))?;
                let c = CString::new(path.to_string_lossy().as_bytes()).map_err(|_| format!("{name}: nome inválido"))?;
                vfs::add_file(c, file, len);
                log(LOG_INFO, &format!("arquivo extra pela VFS: {name} ({len} bytes)"));
            }
            return Ok(rom);
        }

        // A cópia é do jogo inteiro (um ISO de PS2 passa de 4 GB): sem espaço,
        // avisa antes em vez de encher o armazenamento e falhar no meio.
        let needed = size as u64 + extras.iter().filter_map(|(_, f)| f.metadata().ok()).map(|m| m.len()).sum::<u64>();
        if let Some(free) = free_bytes(&dir)
            && needed > free
        {
            return Err(format!(
                "sem espaço pra copiar o jogo: este core precisa de uma cópia de {} e só há {} livres no aparelho",
                gigabytes(needed),
                gigabytes(free)
            ));
        }

        for (name, mut file) in extras {
            let path = dir.join(&name);
            rom.copies.push(path.clone());
            let mut out = std::fs::File::create(&path).map_err(|e| format!("cache de {name}: {e}"))?;
            let len = std::io::copy(&mut file, &mut out).map_err(|e| format!("cache de {name}: {e}"))?;
            log(LOG_INFO, &format!("arquivo extra copiado pro cache: {name} ({len} bytes)"));
        }
        rom.copies.push(target.clone());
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
        rom.id = rom_id(&hash_head, size);
        rom.path = target_c;
        log(LOG_INFO, &format!("ROM copiada pro cache (core sem VFS): {} ({size} bytes)", target.display()));
        Ok(rom)
    }
}

/// Espaço livre (pra apps) no sistema de arquivos de `dir`.
fn free_bytes(dir: &std::path::Path) -> Option<u64> {
    let path = CString::new(dir.to_string_lossy().as_bytes()).ok()?;
    // struct statvfs do bionic 64 bits: f_bsize, f_frsize, f_blocks, f_bfree,
    // f_bavail, ... todos de 8 bytes (112 no total); o buffer sobra.
    let mut buf = [0u64; 32];
    // SAFETY: caminho terminado em zero; buffer maior que a struct.
    if unsafe { statvfs(path.as_ptr(), buf.as_mut_ptr().cast()) } != 0 {
        return None;
    }
    Some(buf[1].saturating_mul(buf[4]))
}

/// "3,9 GB" / "850 MB".
fn gigabytes(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1.0 { format!("{gb:.1} GB").replace('.', ",") } else { format!("{:.0} MB", bytes as f64 / 1e6) }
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

struct Session {
    lib: CoreLib,
    av: SystemAvInfo,
    _rom: Rom,
    sram_path: PathBuf,
    /// Pedido do SET_HW_RENDER aceito: a thread de emulação cria o contexto.
    hw: Option<HwRenderCallback>,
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

const EMPTY_PAD: PadState = PadState { time_ns: 0, buttons: 0, axes: [0.0; 6], pointer: [0.0; 2], pointer_flags: 0 };

static IO: Io = Io {
    window: Mutex::new(None),
    input: Mutex::new(None),
    pads: Mutex::new([EMPTY_PAD; PORTS]),
    audio: Mutex::new(None),
    pending: Mutex::new(Vec::new()),
    pixel_format: AtomicU32::new(PIXEL_FORMAT_0RGB1555),
};

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// Arquivos extras do próximo jogo (`ICore.addFile`), consumidos pelo load.
static EXTRAS: Mutex<Vec<(String, std::fs::File)>> = Mutex::new(Vec::new());
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
// Contadores da sessão pro getStats (contador de FPS do shell).
static RUNS: AtomicU64 = AtomicU64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
/// Taxa nativa do console (bits de f64), atualizada a cada frame.
static TARGET_FPS: AtomicU64 = AtomicU64::new(0);
/// Tempo de trabalho de cada frame (emular e desenhar, sem a espera do
/// ritmo), em ns: a soma da sessão e o pior desde a última leitura.
static WORK_NS: AtomicU64 = AtomicU64::new(0);
static WORK_MAX_NS: AtomicU64 = AtomicU64::new(0);
/// Espera dentro do frame que não é trabalho: a fila do som cheia e o buffer
/// da tela ocupado (ANativeWindow_lock). Descontada do [`WORK_NS`].
pub(crate) static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Este frame não vai pra tela (acelerado: a tela já mostrou um há pouco).
static SKIP_PRESENT: AtomicBool = AtomicBool::new(false);
/// Acelerado, no máximo um frame na tela a cada tanto: o buffer da janela
/// espera a tela (60 Hz), e desenhar todos prenderia o jogo nessa taxa.
const FAST_PRESENT_EVERY: Duration = Duration::from_micros(16_000);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- API usada pelo JNI ----

/// Guarda um arquivo extra pro próximo [`load`]. O fd é duplicado.
pub fn add_file(name: &str, fd: c_int) -> Result<(), String> {
    let name = extra_name(name).ok_or_else(|| format!("nome de arquivo inválido: {name:?}"))?;
    // SAFETY: fd vindo do binder, válido durante a chamada; o duplicado passa a ser do File.
    let file = unsafe {
        let own = fcntl(fd, F_DUPFD_CLOEXEC, 0);
        if own < 0 {
            return Err(format!("não foi possível duplicar o fd de {name}"));
        }
        std::fs::File::from_raw_fd(own)
    };
    let mut extras = lock(&EXTRAS);
    extras.retain(|(n, _)| n != &name);
    extras.push((name, file));
    Ok(())
}

pub fn load(
    lib_name: &CStr,
    system_dir: &CStr,
    save_dir: &CStr,
    cache_dir: &CStr,
    rom_fd: c_int,
    java_vm: *mut c_void,
) -> Result<(), String> {
    // Troca de jogo: encerra a sessão anterior mas fica com a Surface e o
    // canal de input, que o shell pode ter entregue antes do loadGame.
    stop_session();
    env::reset_session_interfaces();
    env::FRAME_HIDDEN.store(false, Relaxed);
    env::FRAME_QUIET.store(false, Relaxed);
    crate::video::forget_viewport();
    // Os extras valem só pra este load, dê certo ou não.
    let extras = std::mem::take(&mut *lock(&EXTRAS));
    env::set_logger(core_log);
    env::set_hw_hook(Some(hw::hook()));
    let (system_dir, save_dir) = env::init_dirs(system_dir, save_dir);
    for dir in [system_dir, save_dir] {
        let _ = std::fs::create_dir_all(dir.to_string_lossy().as_ref());
    }

    let lib = CoreLib::open(lib_name)?;
    lib.give_java_vm(java_vm);
    // SAFETY: funções do core, chamadas na ordem exigida por libretro.h.
    unsafe {
        let api = (lib.api_version)();
        if api != API_VERSION {
            return Err(format!("core usa a API libretro {api}, esperado {API_VERSION}"));
        }
        IO.pixel_format.store(PIXEL_FORMAT_0RGB1555, Relaxed);
        with_options(Options::reset_core);
        vfs::reset();
        env::set_memory_map_hook(Some(crate::cheevos::memory_map));
        crate::cheevos::forget_map();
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
        // O core pede a VFS no retro_set_environment ou no retro_init: a
        // esta altura já se sabe se ele abre a ROM por ela.
        let use_vfs = vfs::requested() && !with_options(|o| o.copy_rom);
        let rom = match Rom::open(rom_fd, extras, info.need_fullpath, use_vfs, &extensions, cache_dir) {
            Ok(rom) => rom,
            Err(e) => {
                (lib.deinit)();
                return Err(e);
            }
        };
        hw::reset(); // só vale o pedido (e a negociação) feito durante este load
        let game = GameInfo {
            path: rom.path.as_ptr(),
            data: if rom.data.is_empty() { core::ptr::null() } else { rom.data.as_ptr().cast() },
            size: rom.size,
            meta: core::ptr::null(),
        };
        if !(lib.load_game)(&game) {
            hw::take_pending();
            (lib.deinit)();
            if rom.virtual_path && vfs::rom_opens() == 0 {
                // Pediu a VFS mas abriu a ROM por fora dela (fopen direto).
                return Err(format!("{name} recusou a ROM (não abriu o caminho virtual pela VFS)"));
            }
            return Err(format!("{name} recusou a ROM"));
        }

        let mut av: SystemAvInfo = core::mem::zeroed();
        (lib.get_system_av_info)(&mut av);
        crate::video::set_core_aspect(av.geometry.aspect_ratio);
        for port in 0..PORTS as c_uint {
            (lib.set_controller_port_device)(port, DEVICE_JOYPAD);
        }

        let sram_path = PathBuf::from(save_dir.to_string_lossy().as_ref())
            .join(sram_name(&name, rom.id));
        let session = Session { lib, av, _rom: rom, sram_path, hw: hw::take_pending() };
        load_sram(&session);
        // Conquistas (se o shell mandou a conta): o hash sai dos bytes da ROM
        // (com o nome do jogo, pela extensão) ou do arquivo.
        {
            let rom = &session._rom;
            let name = with_options(|o| o.rom_name.clone()).and_then(|n| CString::new(n).ok());
            let path = match (&name, rom.data.is_empty()) {
                (Some(n), false) => n.as_c_str(),
                _ => rom.path.as_c_str(),
            };
            crate::cheevos::start(path, &rom.data, session.lib.get_memory_data, session.lib.get_memory_size);
        }

        log(
            LOG_INFO,
            &format!(
                "{name} {version}: {}x{} a {:.2} fps, áudio {:.0} Hz, {}, save {}",
                av.geometry.base_width,
                av.geometry.base_height,
                av.timing.fps,
                av.timing.sample_rate,
                session.hw.as_ref().map_or("software", Hw::api),
                session.sram_path.display()
            ),
        );
        *lock(&SESSION) = Some(session);
    }

    RUNS.store(0, Relaxed);
    FRAMES.store(0, Relaxed);
    WORK_NS.store(0, Relaxed);
    WORK_MAX_NS.store(0, Relaxed);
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
    env::reset_session_interfaces();
    lock(&IO.window).take();
    lock(&IO.input).take();
}

fn stop_session() {
    RUNNING.store(false, Release);
    if let Some(t) = lock(&THREAD).take() {
        let _ = t.join();
    }
    crate::cheevos::stop();
    // Com GLES a thread de emulação já descarregou o jogo (precisa do contexto).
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
    if !crate::cheevos::set_option(key, value) {
        env::set_option(key, value);
    }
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

/// As variáveis que o core declarou, em JSON (ver `Options::describe`).
pub fn options_json() -> String {
    with_options(|o| o.describe())
}

/// Contadores da sessão, em JSON (ver ICore.getStats). Sem lock: só atômicos.
/// Vibração da porta 0..3 pro shell (ICore.getRumble): (forte << 8) | fraca,
/// de 0 a 255 cada, ou -1 se o core não vibra.
pub fn rumble(port: usize) -> i32 {
    match env::rumble(port) {
        // Byte de cima de cada motor (o core manda de 0 a 65535).
        Some(v) if RUNNING.load(Acquire) => ((v >> 24 & 0xFF) << 8 | (v >> 8 & 0xFF)) as i32,
        Some(_) => 0,
        None => -1,
    }
}

pub fn stats_json() -> String {
    if !RUNNING.load(Acquire) {
        return "{}".into();
    }
    let fps = f64::from_bits(TARGET_FPS.load(Relaxed));
    let mut out = format!(r#"{{"runs":{},"frames":{}"#, RUNS.load(Relaxed), FRAMES.load(Relaxed));
    if fps.is_finite() && fps > 0.0 {
        out += &format!(r#","fps":{fps:.4}"#);
    }
    // O pior frame vale desde a leitura anterior: zera ao ler.
    out += &format!(r#","work_ns":{},"work_max_ns":{}"#, WORK_NS.load(Relaxed), WORK_MAX_NS.swap(0, Relaxed));
    out + "}"
}

/// Reinicia o jogo (o botão de reset do console). Entre frames, com o lock da sessão.
pub fn reset() -> bool {
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return false };
    let Some(reset) = s.lib.reset_fn() else { return false };
    // SAFETY: jogo carregado; entre frames.
    unsafe { reset() };
    crate::cheevos::reset();
    true
}

/// Discos do jogo em JSON (ICore.getDiscs): `{"index","count","labels"}`,
/// ou "{}" se o core não troca disco.
pub fn discs_json() -> String {
    let guard = lock(&SESSION);
    let disk = guard.as_ref().and(env::disk_control());
    let Some((d, count, index)) = disk.and_then(|d| Some((d, d.get_num_images?, d.get_image_index?))) else {
        return "{}".into();
    };
    // SAFETY: entre frames (lock da sessão); funções da interface do core.
    unsafe {
        let n = count();
        let labels: Vec<String> = (0..n).map(|k| disc_label(&d, k).map_or("null".into(), |l| json(&l))).collect();
        format!(r#"{{"index":{},"count":{n},"labels":[{}]}}"#, index(), labels.join(","))
    }
}

/// Nome do disco: o rótulo que o core dá ou o nome do arquivo sem extensão.
unsafe fn disc_label(d: &DiskControl, k: c_uint) -> Option<String> {
    let mut buf = [0 as core::ffi::c_char; 512];
    // SAFETY: buffer com o tamanho informado; o core escreve uma string C.
    unsafe {
        if let Some(f) = d.get_image_label {
            if f(k, buf.as_mut_ptr(), buf.len()) && buf[0] != 0 {
                return Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned());
            }
        }
        if let Some(f) = d.get_image_path {
            if f(k, buf.as_mut_ptr(), buf.len()) && buf[0] != 0 {
                let path = CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
                let name = std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned();
                return Some(name);
            }
        }
    }
    None
}

/// Troca pro disco `index`: abre a bandeja, troca e fecha.
pub fn set_disc(index: u32) -> bool {
    let guard = lock(&SESSION);
    if guard.is_none() {
        return false;
    }
    let Some(d) = env::disk_control() else { return false };
    let (Some(eject), Some(set)) = (d.set_eject_state, d.set_image_index) else { return false };
    // SAFETY: entre frames (lock da sessão).
    unsafe {
        eject(true);
        let ok = set(index);
        eject(false) && ok
    }
}

/// Trapaças (ICore.setCheats): uma por linha, todas ligadas; substitui as
/// anteriores. False se o core não tem trapaças.
pub fn set_cheats(codes: &str) -> bool {
    // Conquistas em hardcore: sem trapaça.
    if crate::cheevos::hardcore() && !codes.trim().is_empty() {
        return false;
    }
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return false };
    let Some((reset, set)) = s.lib.cheat_fns() else { return false };
    // SAFETY: entre frames (lock da sessão); códigos terminados em zero.
    unsafe {
        reset();
        for (i, code) in codes.lines().map(str::trim).filter(|c| !c.is_empty()).enumerate() {
            let Ok(c) = CString::new(code) else { continue };
            set(i as c_uint, true, c.as_ptr());
        }
    }
    true
}

pub fn load_state(state: &[u8]) -> bool {
    // Conquistas em hardcore: sem carregar estado.
    if crate::cheevos::hardcore() {
        return false;
    }
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return false };
    // SAFETY: entre frames; o core valida o conteúdo.
    let ok = unsafe { (s.lib.unserialize)(state.as_ptr().cast(), state.len()) };
    if ok {
        crate::cheevos::state_loaded();
    }
    ok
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

    let mut hw = match start_hw() {
        Ok(hw) => hw,
        Err(e) => {
            log(LOG_ERROR, &format!("renderização por hardware: {e}"));
            return;
        }
    };

    // Voltar no tempo: a fita, quantos frames faltam pro próximo estado e o
    // buffer de serializar (reaproveitado, o estado tem até 16 MB).
    let mut tape = Rewind::new(REWIND_BUDGET);
    let mut tape_wait = 0u32;
    let mut scratch = Vec::new();
    let mut next = Instant::now();
    let mut last_shown = Instant::now();
    while RUNNING.load(Acquire) {
        if lock(&IO.window).is_none() {
            // Sem tela (app no fundo): pausa a emulação e larga a superfície EGL.
            if let Some(hw) = hw.as_mut() {
                hw.drop_window();
            }
            crate::cheevos::idle();
            std::thread::sleep(Duration::from_millis(20));
            next = Instant::now();
            continue;
        }
        let (view, mut speed, mut rewind_on, rewinding, runahead) =
            with_options(|o| (o.view, o.speed, o.rewind, o.rewinding, o.runahead));
        // Conquistas em hardcore: sem voltar no tempo nem câmera lenta.
        if crate::cheevos::hardcore() {
            rewind_on = false;
            speed = speed.max(1.0);
        }
        let rewinding = rewind_on && rewinding;
        // Acelerado, em câmera lenta ou voltando no tempo o som fica mudo
        // (como no RetroArch): tocado no ritmo certo ele seria só chiado ou eco.
        let normal = speed == 1.0 && !rewinding;
        env::FRAME_QUIET.store(!normal, Relaxed);
        let skip = speed > 1.0 && last_shown.elapsed() < FAST_PRESENT_EVERY;
        SKIP_PRESENT.store(skip, Relaxed);
        if !skip {
            last_shown = Instant::now();
        }
        WAIT_NS.store(0, Relaxed);
        let work = Instant::now();
        let fps = {
            let guard = lock(&SESSION);
            let Some(s) = guard.as_ref() else { break };
            // SAFETY: jogo carregado; só esta thread chama retro_run.
            unsafe {
                if rewinding {
                    // Um passo pra trás por frame; no começo da fita, fica parado.
                    if let Some(state) = tape.step_back() {
                        if (s.lib.unserialize)(state.as_ptr().cast(), state.len()) {
                            (s.lib.run)();
                        }
                    }
                } else {
                    if runahead > 0 {
                        run_ahead(s, runahead, &mut scratch);
                    } else {
                        (s.lib.run)();
                    }
                    if rewind_on {
                        record(s, &mut tape, &mut tape_wait, &mut scratch);
                    }
                }
            }
            // Conquistas: só os frames que andam pra frente contam.
            if rewinding { crate::cheevos::idle() } else { crate::cheevos::frame() }
            s.av.timing.fps
        };
        if !rewind_on && !tape.is_empty() {
            tape.clear();
        }
        RUNS.fetch_add(1, Relaxed);
        TARGET_FPS.store(fps.to_bits(), Relaxed);
        if let Some(hw) = hw.as_mut().filter(|_| !skip) {
            // Com o lock da janela: o shell não troca a Surface no meio do desenho.
            hw.present(lock(&IO.window).as_ref(), view);
        }
        let spent = u64::try_from(work.elapsed().as_nanos()).unwrap_or(u64::MAX).saturating_sub(WAIT_NS.load(Relaxed));
        WORK_NS.fetch_add(spent, Relaxed);
        WORK_MAX_NS.fetch_max(spent, Relaxed);
        flush_pending_audio();

        // Com áudio, a espera pela fila já dita o ritmo. Sem áudio, ou fora da
        // velocidade normal, dorme (a não ser que o shell tenha pedido
        // velocidade máxima).
        if throttle && (!normal || lock(&IO.audio).is_none()) {
            let fps = if fps > 1.0 { fps } else { 60.0 };
            next += Duration::from_secs_f64(1.0 / (fps * f64::from(speed)));
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else {
                next = now;
            }
        }
    }
    if let Some(hw) = hw {
        stop_hw(hw);
    }
}

/// Memória da fita de voltar no tempo (as diferenças; o estado atual fica fora).
const REWIND_BUDGET: usize = 48 << 20;

/// Serializa o jogo em `buf` (redimensionado pro tamanho do core).
///
/// # Safety
/// Na thread de emulação, entre frames.
unsafe fn serialize_into(s: &Session, buf: &mut Vec<u8>) -> bool {
    // SAFETY: garantido por quem chama; buffer do tamanho pedido pelo core.
    unsafe {
        let size = (s.lib.serialize_size)();
        if size == 0 {
            return false;
        }
        buf.resize(size, 0);
        (s.lib.serialize)(buf.as_mut_ptr().cast(), size)
    }
}

/// Guarda o estado na fita de voltar no tempo, de tantos em tantos frames
/// (pelo tamanho do estado; ver `rewind::interval_for`).
///
/// # Safety
/// Na thread de emulação, entre frames.
unsafe fn record(s: &Session, tape: &mut Rewind, wait: &mut u32, buf: &mut Vec<u8>) {
    if *wait > 0 {
        *wait -= 1;
        return;
    }
    // SAFETY: garantido por quem chama.
    let size = unsafe { (s.lib.serialize_size)() };
    let Some(interval) = crate::rewind::interval_for(size) else {
        // Estado grande demais: tenta de novo daqui a uns segundos (o tamanho pode mudar).
        *wait = 600;
        return;
    };
    // SAFETY: idem.
    if unsafe { serialize_into(s, buf) } {
        tape.push(buf);
    }
    *wait = interval - 1;
}

/// Run-ahead: roda o frame de verdade sem mostrar, guarda o estado, roda
/// `frames` à frente (só o último aparece, sem som) e volta pro estado
/// guardado. O jogo responde `frames` frames antes, ao custo de rodar
/// `frames + 1` por frame. Se o core não serializa, fica o frame normal.
///
/// # Safety
/// Na thread de emulação, entre frames.
unsafe fn run_ahead(s: &Session, frames: u8, buf: &mut Vec<u8>) {
    let quiet = env::FRAME_QUIET.load(Relaxed);
    // SAFETY: garantido por quem chama.
    unsafe {
        env::FRAME_HIDDEN.store(true, Relaxed);
        (s.lib.run)();
        if !serialize_into(s, buf) {
            env::FRAME_HIDDEN.store(false, Relaxed);
            return;
        }
        env::FRAME_QUIET.store(true, Relaxed);
        for i in 0..frames {
            env::FRAME_HIDDEN.store(i + 1 < frames, Relaxed);
            (s.lib.run)();
        }
        env::FRAME_HIDDEN.store(false, Relaxed);
        env::FRAME_QUIET.store(quiet, Relaxed);
        (s.lib.unserialize)(buf.as_ptr().cast(), buf.len());
    }
}

/// Contexto EGL da sessão, se o core pediu GLES. Chama o context_reset do
/// core, então segura a sessão (o binder não roda save state no meio).
fn start_hw() -> Result<Option<Hw>, String> {
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return Ok(None) };
    let Some(cb) = s.hw else { return Ok(None) };
    let g = s.av.geometry;
    Hw::new(cb, g.max_width.max(g.base_width), g.max_height.max(g.base_height)).map(Some)
}

/// Fim de uma sessão GLES, na thread de emulação: avisa o core que o
/// contexto vai sumir (ele apaga os objetos GL dele), descarrega o jogo e
/// desmonta o EGL.
fn stop_hw(hw: Hw) {
    if let Some(s) = lock(&SESSION).take() {
        flush_sram(&s);
        // SAFETY: jogo carregado em load(); contexto ativo nesta thread.
        unsafe {
            // Mesma ordem do RetroArch: o contexto some antes do jogo.
            hw.context_destroy();
            (s.lib.unload_game)();
            (s.lib.deinit)();
        }
    }
    hw.destroy();
}

fn flush_pending_audio() {
    let samples = std::mem::take(&mut *lock(&IO.pending));
    if !samples.is_empty() {
        write_audio(&samples);
    }
}

fn write_audio(samples: &[i16]) {
    if env::FRAME_QUIET.load(Relaxed) {
        return;
    }
    if let Some(audio) = lock(&IO.audio).as_mut() {
        let t = Instant::now();
        audio.write(samples);
        WAIT_NS.fetch_add(u64::try_from(t.elapsed().as_nanos()).unwrap_or(0), Relaxed);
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
    // SAFETY: chamado pelo core, com `data` do tipo que `cmd` pede. Ver env.rs.
    unsafe { env::environment(cmd, data, &IO.pixel_format) }
}

unsafe extern "C" fn video_refresh(data: *const c_void, width: c_uint, height: c_uint, pitch: usize) {
    // data == NULL: frame repetido (GET_CAN_DUPE); a janela já mostra o anterior.
    // Frame escondido (run-ahead): não aparece nem conta.
    if data.is_null() || env::FRAME_HIDDEN.load(Relaxed) {
        return;
    }
    FRAMES.fetch_add(1, Relaxed);
    if data == HW_FRAME_BUFFER_VALID {
        // Frame no FBO: a thread de emulação desenha depois do retro_run.
        hw::frame_ready(width, height);
        return;
    }
    if SKIP_PRESENT.load(Relaxed) {
        return;
    }
    let view = with_options(|o| o.view);
    if let Some(window) = lock(&IO.window).as_mut() {
        window.present(data, width, height, pitch, IO.pixel_format.load(Relaxed), view);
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
    let base = device & 0xFF;
    if base == DEVICE_POINTER || base == DEVICE_LIGHTGUN {
        let aim = crate::video::viewport().map(|vp| {
            let (x, y, inside) = crate::video::to_frame(&vp, pad.pointer[0], pad.pointer[1]);
            Aim { x, y, inside, down: pad.pointer_flags & anyconsole_ipc::POINTER_DOWN != 0 }
        });
        return pointer_value(pad.buttons, aim, device, index, id);
    }
    input_value(pad.buttons, &pad.axes, device, index, id)
}

/// Mensagens do core (ver env.rs) no logcat.
fn core_log(level: Level, msg: &str) {
    let prio = match level {
        Level::Info => LOG_INFO,
        Level::Warn => LOG_WARN,
        Level::Error => LOG_ERROR,
    };
    log(prio, msg);
}
