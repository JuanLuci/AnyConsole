// SPDX-License-Identifier: MIT
//! RetroAchievements no processo do core. O rc_client do rcheevos (pela cola
//! em `csrc/cheevos.c`) roda aqui, perto da memória do jogo; a rede fica com o
//! shell, porque o plugin não tem permissão de internet:
//!
//! - o shell passa usuário, token, modo hardcore e console por `setOption`
//!   antes do `loadGame` (ver as chaves `OPTION_*`);
//! - cada pedido HTTP do rcheevos entra numa fila; o shell busca a fila e os
//!   eventos (conquista desbloqueada...) com `pollCheevos`, faz os pedidos e
//!   devolve cada resposta com `answerCheevos`;
//! - `getCheevos` lista as conquistas do jogo pro menu.
//!
//! Locks: CLIENT segura toda chamada ao rc_client (frame, idle, respostas,
//! lista), então as respostas que chegam pela thread do binder não cruzam com
//! o do_frame. PENDING (fila e eventos) é pego por dentro dos callbacks.

use core::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ffi::CString;
use std::fs::File;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::options::json;

/// Chaves de `setOption` (vêm do shell antes do loadGame).
pub const OPTION_USER: &str = "anyconsole.cheevos_user";
pub const OPTION_TOKEN: &str = "anyconsole.cheevos_token";
pub const OPTION_HARDCORE: &str = "anyconsole.cheevos_hardcore";
pub const OPTION_CONSOLE: &str = "anyconsole.cheevos_console";

struct Config {
    user: String,
    token: String,
    hardcore: bool,
    console: u32,
}

static CONFIG: Mutex<Config> = Mutex::new(Config { user: String::new(), token: String::new(), hardcore: false, console: 0 });

/// Pedidos HTTP esperando o shell, eventos pro shell e os callbacks do
/// rcheevos de cada pedido (id, callback, dado), guardados como endereço.
struct Pending {
    requests: Vec<String>,
    events: Vec<String>,
    callbacks: Vec<(u32, usize, usize)>,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending { requests: Vec::new(), events: Vec::new(), callbacks: Vec::new() });
static CLIENT: Mutex<()> = Mutex::new(());
static ACTIVE: AtomicBool = AtomicBool::new(false);
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
/// Coletor do `acc_list` (uma conquista por chamada de `acr_cheevos_item`).
static ITEMS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

type MemoryData = unsafe extern "C" fn(c_uint) -> *mut c_void;
type MemorySize = unsafe extern "C" fn(c_uint) -> usize;

unsafe extern "C" {
    fn acc_memory_map(map: *const c_void);
    fn acc_start(
        user: *const c_char,
        token: *const c_char,
        hardcore: c_int,
        console: u32,
        path: *const c_char,
        data: *const u8,
        size: usize,
        memory_data: MemoryData,
        memory_size: MemorySize,
    ) -> c_int;
    fn acc_stop();
    fn acc_frame();
    fn acc_idle();
    fn acc_reset();
    fn acc_state_loaded();
    fn acc_hardcore() -> c_int;
    fn acc_list() -> c_int;
    fn acc_deliver(callback: *mut c_void, data: *mut c_void, status: c_int, body: *const c_char, length: usize);
}

/// Opção das conquistas? Guarda e devolve true; as outras seguem pro env.
/// O token não passa pelo log nem pelas opções do core.
pub fn set_option(key: &str, value: &str) -> bool {
    let mut c = lock(&CONFIG);
    match key {
        OPTION_USER => c.user = value.to_owned(),
        OPTION_TOKEN => c.token = value.to_owned(),
        OPTION_HARDCORE => c.hardcore = value == "on",
        OPTION_CONSOLE => c.console = value.parse().unwrap_or(0),
        _ => return false,
    }
    true
}

/// SET_MEMORY_MAPS do core (registrado no env): a cola copia o mapa.
///
/// # Safety
/// `map` é NULL ou um `retro_memory_map` válido durante a chamada.
pub unsafe fn memory_map(map: *const c_void) {
    let _c = lock(&CLIENT);
    // SAFETY: ver acima; a cola copia tudo.
    unsafe { acc_memory_map(map) };
}

/// Jogo novo: esquece o mapa do anterior (antes do retro_set_environment).
pub fn forget_map() {
    // SAFETY: NULL limpa o mapa.
    unsafe { memory_map(core::ptr::null()) };
}

/// Começa as conquistas do jogo recém-carregado, se o shell mandou a conta.
/// `path` é o caminho do jogo (ou só o nome, quando vem `data`): o hash sai
/// dos bytes em `data` ou do arquivo, lido por [`acr_file_open`].
pub fn start(path: &CStr, data: &[u8], memory_data: MemoryData, memory_size: MemorySize) {
    let (user, token, hardcore, console) = {
        let c = lock(&CONFIG);
        (c.user.clone(), c.token.clone(), c.hardcore, c.console)
    };
    if user.is_empty() || token.is_empty() {
        return;
    }
    let (Ok(user), Ok(token)) = (CString::new(user), CString::new(token)) else { return };
    {
        let mut p = lock(&PENDING);
        p.requests.clear();
        p.events.clear();
        p.callbacks.clear();
    }
    let _c = lock(&CLIENT);
    // SAFETY: strings e buffer vivos durante a chamada (o rcheevos calcula o
    // hash nela e copia o que guarda); funções do core carregado.
    let ok = unsafe {
        acc_start(
            user.as_ptr(),
            token.as_ptr(),
            c_int::from(hardcore),
            console,
            path.as_ptr(),
            if data.is_empty() { core::ptr::null() } else { data.as_ptr() },
            data.len(),
            memory_data,
            memory_size,
        )
    };
    ACTIVE.store(ok != 0, Release);
}

/// Fim do jogo. Respostas que ainda cheguem são descartadas.
pub fn stop() {
    if !ACTIVE.swap(false, AcqRel) {
        return;
    }
    let _c = lock(&CLIENT);
    lock(&PENDING).callbacks.clear();
    // SAFETY: sem chamadas em andamento (lock).
    unsafe { acc_stop() };
}

pub fn active() -> bool {
    ACTIVE.load(Acquire)
}

/// Modo hardcore ligado neste jogo: nada de carregar estado, trapaça, voltar
/// no tempo nem câmera lenta (as regras do RetroAchievements).
pub fn hardcore() -> bool {
    active() && lock(&CONFIG).hardcore
}

/// Depois de cada frame de verdade (não no voltar no tempo).
pub fn frame() {
    if active() {
        let _c = lock(&CLIENT);
        // SAFETY: entre frames, na thread de emulação.
        unsafe { acc_frame() };
    }
}

/// Jogo parado (pausa, menu, voltando no tempo): mantém a sessão viva.
pub fn idle() {
    if active() {
        let _c = lock(&CLIENT);
        // SAFETY: idem.
        unsafe { acc_idle() };
    }
}

/// O jogo foi reiniciado.
pub fn reset() {
    if active() {
        let _c = lock(&CLIENT);
        // SAFETY: idem.
        unsafe { acc_reset() };
    }
}

/// Um estado foi carregado: as conquistas recomeçam a contar.
pub fn state_loaded() {
    if active() {
        let _c = lock(&CLIENT);
        // SAFETY: idem.
        unsafe { acc_state_loaded() };
    }
}

/// Pedidos e eventos desde a última vez, em JSON (ICore.pollCheevos):
/// `{"requests":[{"id","url","post","type"}],"events":[{"kind",...}]}`.
pub fn poll_json() -> String {
    let mut p = lock(&PENDING);
    let requests = std::mem::take(&mut p.requests).join(",");
    let events = std::mem::take(&mut p.events).join(",");
    format!(r#"{{"active":{},"requests":[{requests}],"events":[{events}]}}"#, active())
}

/// Resposta do shell ao pedido `id`: `status` HTTP (0 ou menos: sem rede).
pub fn answer(id: u32, status: i32, body: &[u8]) {
    let entry = {
        let mut p = lock(&PENDING);
        let i = p.callbacks.iter().position(|c| c.0 == id);
        i.map(|i| p.callbacks.swap_remove(i))
    };
    let Some((_, callback, data)) = entry else { return };
    // O rcheevos lê body_length bytes; o zero no fim é só por garantia.
    let mut buf = Vec::with_capacity(body.len() + 1);
    buf.extend_from_slice(body);
    buf.push(0);
    let _c = lock(&CLIENT);
    if !active() {
        return;
    }
    // SAFETY: callback e dado vieram do rcheevos pra este pedido e ainda valem
    // (o stop limpa a lista antes de destruir o cliente).
    unsafe { acc_deliver(callback as *mut c_void, data as *mut c_void, status, buf.as_ptr().cast(), body.len()) };
}

/// As conquistas do jogo em JSON (ICore.getCheevos):
/// `{"hardcore":false,"items":[{"id","title","description","points","unlocked","badge","progress","bucket"}]}`,
/// ou "{}" sem conquistas.
pub fn list_json() -> String {
    if !active() {
        return "{}".into();
    }
    let _c = lock(&CLIENT);
    lock(&ITEMS).clear();
    // SAFETY: com o lock do cliente.
    let (ok, hardcore) = unsafe { (acc_list(), acc_hardcore()) };
    if ok == 0 {
        return "{}".into();
    }
    let items = std::mem::take(&mut *lock(&ITEMS)).join(",");
    format!(r#"{{"hardcore":{},"items":[{items}]}}"#, hardcore != 0)
}

/// # Safety
/// `p` é NULL ou uma string C.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: ver acima.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

// ---- Chamados pela cola em C ----

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_cheevos_request(
    url: *const c_char,
    post: *const c_char,
    content_type: *const c_char,
    callback: *mut c_void,
    data: *mut c_void,
) {
    let id = NEXT_ID.fetch_add(1, Relaxed);
    // SAFETY: strings do rcheevos, válidas durante a chamada.
    let (url, post, kind) = unsafe { (text(url), text(post), text(content_type)) };
    let request = format!(r#"{{"id":{id},"url":{},"post":{},"type":{}}}"#, json(&url), json(&post), json(&kind));
    let mut p = lock(&PENDING);
    p.callbacks.push((id, callback as usize, data as usize));
    p.requests.push(request);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_cheevos_event(
    kind: c_int,
    id: u32,
    title: *const c_char,
    description: *const c_char,
    points: u32,
    badge: *const c_char,
    extra: *const c_char,
) {
    // SAFETY: strings do rcheevos (ou NULL), válidas durante a chamada.
    let (title, description, badge, extra) = unsafe { (text(title), text(description), text(badge), text(extra)) };
    let event = format!(
        r#"{{"kind":{kind},"id":{id},"title":{},"description":{},"points":{points},"badge":{},"extra":{}}}"#,
        json(&title),
        json(&description),
        json(&badge),
        json(&extra)
    );
    let mut p = lock(&PENDING);
    // Shell que não busca (sem tela): não deixa a fila crescer sem fim.
    if p.events.len() < 256 {
        p.events.push(event);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_cheevos_item(
    id: u32,
    title: *const c_char,
    description: *const c_char,
    points: u32,
    unlocked: c_int,
    badge: *const c_char,
    progress: *const c_char,
    bucket: c_int,
) {
    // SAFETY: strings do rcheevos, válidas durante a chamada.
    let (title, description, badge, progress) = unsafe { (text(title), text(description), text(badge), text(progress)) };
    lock(&ITEMS).push(format!(
        r#"{{"id":{id},"title":{},"description":{},"points":{points},"unlocked":{},"badge":{},"progress":{},"bucket":{bucket}}}"#,
        json(&title),
        json(&description),
        unlocked != 0,
        json(&badge),
        json(&progress)
    ));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_cheevos_log(message: *const c_char) {
    // SAFETY: string do rcheevos.
    let message = unsafe { text(message) };
    crate::android::log(crate::android::LOG_INFO, &format!("conquistas: {message}"));
}

// ---- Leitura do jogo pro hash (filereader do rcheevos) ----

struct Reader {
    file: Arc<File>,
    size: u64,
    pos: u64,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_open(path: *const c_char) -> *mut c_void {
    if path.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: string do rcheevos.
    let path = unsafe { CStr::from_ptr(path) };
    // A ROM virtual (VFS) primeiro; senão, um arquivo de verdade (cópia).
    let found = crate::vfs::virtual_file(path).or_else(|| {
        use std::os::unix::ffi::OsStrExt;
        let f = File::open(std::ffi::OsStr::from_bytes(path.to_bytes())).ok()?;
        let size = f.metadata().ok()?.len();
        Some((Arc::new(f), size))
    });
    match found {
        Some((file, size)) => Box::into_raw(Box::new(Reader { file, size, pos: 0 })).cast(),
        None => core::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_seek(file: *mut c_void, offset: i64, origin: c_int) {
    // SAFETY: handle criado em acr_file_open.
    let r = unsafe { &mut *file.cast::<Reader>() };
    let base = match origin {
        1 => r.pos as i64,
        2 => r.size as i64,
        _ => 0,
    };
    r.pos = base.saturating_add(offset).max(0) as u64;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_tell(file: *mut c_void) -> i64 {
    // SAFETY: handle criado em acr_file_open.
    unsafe { (*file.cast::<Reader>()).pos as i64 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_read(file: *mut c_void, buffer: *mut c_void, bytes: usize) -> usize {
    use std::os::unix::fs::FileExt;
    // SAFETY: handle criado em acr_file_open; buffer com `bytes` bytes.
    let (r, buf) = unsafe { (&mut *file.cast::<Reader>(), core::slice::from_raw_parts_mut(buffer.cast::<u8>(), bytes)) };
    let mut done = 0;
    while done < buf.len() {
        match r.file.read_at(&mut buf[done..], r.pos + done as u64) {
            Ok(0) | Err(_) => break,
            Ok(n) => done += n,
        }
    }
    r.pos += done as u64;
    done
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn acr_file_close(file: *mut c_void) {
    if !file.is_null() {
        // SAFETY: handle criado em acr_file_open, fechado uma vez.
        drop(unsafe { Box::from_raw(file.cast::<Reader>()) });
    }
}
