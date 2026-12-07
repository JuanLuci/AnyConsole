// SPDX-License-Identifier: MIT
//! Interface de arquivos do libretro (`RETRO_ENVIRONMENT_GET_VFS_INTERFACE`,
//! versões 1 a 4 da `retro_vfs_interface`).
//!
//! Cores com `need_fullpath` abrem o jogo sozinhos pelo caminho. No Android o
//! jogo chega como fd de um arquivo de outro app, e `/proc/self/fd/N` não
//! reabre. Sem VFS a sessão copia a ROM pro cache do plugin (`host.rs`); com
//! VFS ela registra um caminho virtual ([`set_rom`]) e, quando o core abre
//! esse caminho, as leituras saem do fd da ROM (`pread`), sem cópia. Todo o
//! resto (BIOS, memory cards, saves) vai pro disco pela `std::fs`.
//!
//! No Windows não há ROM virtual: o jogo já é um arquivo, e a VFS é só a
//! `std::fs`. Como o core passa caminhos em UTF-8 e a `std::fs` abre com as
//! APIs "W", caminho com acento funciona (o `fopen` do CRT espera ANSI).
//!
//! Callbacks libretro não recebem contexto: a ROM virtual vive num estático.
//! Os handles são `Box` entregues ao core como ponteiros opacos.

use core::ffi::{CStr, c_char, c_int};
use std::ffi::CString;
use std::fs::{File, OpenOptions, ReadDir};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::{Arc, Mutex};

/// Versão da interface que oferecemos (a 4 só acrescenta `stat_64`).
pub const VERSION: u32 = 4;

pub const FILE_ACCESS_READ: u32 = 1 << 0;
pub const FILE_ACCESS_WRITE: u32 = 1 << 1;
pub const FILE_ACCESS_UPDATE_EXISTING: u32 = 1 << 2;

pub const SEEK_POSITION_START: c_int = 0;
pub const SEEK_POSITION_CURRENT: c_int = 1;
pub const SEEK_POSITION_END: c_int = 2;

pub const STAT_IS_VALID: c_int = 1 << 0;
pub const STAT_IS_DIRECTORY: c_int = 1 << 1;
pub const STAT_IS_CHARACTER_SPECIAL: c_int = 1 << 2;

/// `struct retro_vfs_file_handle`: opaco pro core.
pub struct FileHandle {
    path: CString,
    kind: Kind,
}

enum Kind {
    Disk(File),
    /// A ROM virtual: leituras posicionais no fd, com a posição guardada aqui.
    Rom { file: Arc<File>, size: u64, pos: u64 },
}

/// `struct retro_vfs_dir_handle`: opaco pro core.
pub struct DirHandle {
    entries: ReadDir,
    include_hidden: bool,
    /// Entrada atual: (nome, é pasta).
    current: Option<(CString, bool)>,
}

/// `struct retro_vfs_interface` (libretro.h). A ordem dos campos é o ABI.
#[repr(C)]
pub struct Interface {
    // v1
    pub get_path: unsafe extern "C" fn(*mut FileHandle) -> *const c_char,
    pub open: unsafe extern "C" fn(*const c_char, u32, u32) -> *mut FileHandle,
    pub close: unsafe extern "C" fn(*mut FileHandle) -> c_int,
    pub size: unsafe extern "C" fn(*mut FileHandle) -> i64,
    pub tell: unsafe extern "C" fn(*mut FileHandle) -> i64,
    pub seek: unsafe extern "C" fn(*mut FileHandle, i64, c_int) -> i64,
    pub read: unsafe extern "C" fn(*mut FileHandle, *mut u8, u64) -> i64,
    pub write: unsafe extern "C" fn(*mut FileHandle, *const u8, u64) -> i64,
    pub flush: unsafe extern "C" fn(*mut FileHandle) -> c_int,
    pub remove: unsafe extern "C" fn(*const c_char) -> c_int,
    pub rename: unsafe extern "C" fn(*const c_char, *const c_char) -> c_int,
    // v2
    pub truncate: unsafe extern "C" fn(*mut FileHandle, i64) -> i64,
    // v3
    pub stat: unsafe extern "C" fn(*const c_char, *mut i32) -> c_int,
    pub mkdir: unsafe extern "C" fn(*const c_char) -> c_int,
    pub opendir: unsafe extern "C" fn(*const c_char, bool) -> *mut DirHandle,
    pub readdir: unsafe extern "C" fn(*mut DirHandle) -> bool,
    pub dirent_get_name: unsafe extern "C" fn(*mut DirHandle) -> *const c_char,
    pub dirent_is_dir: unsafe extern "C" fn(*mut DirHandle) -> bool,
    pub closedir: unsafe extern "C" fn(*mut DirHandle) -> c_int,
    // v4
    pub stat_64: unsafe extern "C" fn(*const c_char, *mut i64) -> c_int,
}

/// `struct retro_vfs_interface_info`.
#[repr(C)]
pub struct InterfaceInfo {
    pub required_interface_version: u32,
    pub iface: *const Interface,
}

pub static INTERFACE: Interface = Interface {
    get_path,
    open,
    close,
    size,
    tell,
    seek,
    read,
    write,
    flush,
    remove,
    rename,
    truncate,
    stat,
    mkdir,
    opendir,
    readdir,
    dirent_get_name,
    dirent_is_dir,
    closedir,
    stat_64,
};

struct VirtualRom {
    path: CString,
    file: Arc<File>,
    size: u64,
}

/// Arquivos virtuais do jogo: o principal primeiro, depois os extras (trilhas
/// de um .cue, discos de um .m3u), todos na mesma pasta virtual.
static ROM: Mutex<Vec<VirtualRom>> = Mutex::new(Vec::new());
/// O core pediu a VFS desde o último [`reset`]?
static REQUESTED: AtomicBool = AtomicBool::new(false);
/// Quantas vezes o core abriu a ROM virtual principal desde o último [`set_rom`].
static ROM_OPENS: AtomicU32 = AtomicU32::new(0);

fn rom() -> std::sync::MutexGuard<'static, Vec<VirtualRom>> {
    ROM.lock().unwrap_or_else(|e| e.into_inner())
}

/// GET_VFS_INTERFACE: entrega a interface se a versão pedida for uma que
/// temos, e anota que o core vai usá-la.
///
/// # Safety
/// `info` aponta pra uma `retro_vfs_interface_info` válida.
pub unsafe fn get_interface(info: *mut InterfaceInfo) -> bool {
    // SAFETY: ver acima.
    unsafe {
        if (*info).required_interface_version > VERSION {
            return false;
        }
        (*info).required_interface_version = VERSION;
        (*info).iface = &INTERFACE;
    }
    REQUESTED.store(true, Relaxed);
    true
}

/// Nova sessão: esquece se o core anterior pediu a VFS. Chamar antes do
/// `retro_set_environment`, que é onde os cores pedem.
pub fn reset() {
    REQUESTED.store(false, Relaxed);
}

/// O core pediu a VFS (no `retro_set_environment` ou no `retro_init`)?
pub fn requested() -> bool {
    REQUESTED.load(Relaxed)
}

/// Registra a ROM virtual: abrir `path` pela VFS lê de `file` (só leitura).
/// O caminho não precisa existir no disco.
/// Troca os arquivos virtuais anteriores por este, o principal.
pub fn set_rom(path: CString, file: File, size: u64) {
    ROM_OPENS.store(0, Relaxed);
    *rom() = vec![VirtualRom { path, file: Arc::new(file), size }];
}

/// Mais um arquivo do jogo, depois do [`set_rom`] (mesmo esquema: só leitura,
/// o caminho não precisa existir no disco).
pub fn add_file(path: CString, file: File, size: u64) {
    rom().push(VirtualRom { path, file: Arc::new(file), size });
}

/// Fim da sessão. Handles que o core ainda tenha abertos continuam lendo.
pub fn clear_rom() {
    rom().clear();
}

/// Quantas vezes o core abriu a ROM virtual principal desde o [`set_rom`].
pub fn rom_opens() -> u32 {
    ROM_OPENS.load(Relaxed)
}

/// O arquivo virtual de `path`, se houver, e se é o principal. O nome é
/// comparado sem diferenciar maiúsculas: .cue feitos no Windows costumam
/// escrever o nome da trilha com outra caixa.
fn virtual_rom(path: &CStr) -> Option<(Arc<File>, u64, bool)> {
    let path = path.to_bytes();
    let roms = rom();
    let i = roms.iter().position(|r| r.path.as_bytes().eq_ignore_ascii_case(path))?;
    Some((roms[i].file.clone(), roms[i].size, i == 0))
}

/// O arquivo virtual de `path` e o tamanho, pra quem lê o jogo por fora do
/// core (o hash das conquistas).
#[allow(dead_code)]
pub(crate) fn virtual_file(path: &CStr) -> Option<(Arc<File>, u64)> {
    virtual_rom(path).map(|(file, size, _)| (file, size))
}

/// Caminho vindo do core (UTF-8 no Windows, bytes crus no resto).
fn to_path(path: &CStr) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(path.to_bytes())))
    }
    #[cfg(not(unix))]
    {
        path.to_str().ok().map(PathBuf::from)
    }
}

/// # Safety
/// `p` é NULL ou uma string terminada em zero.
unsafe fn arg<'a>(p: *const c_char) -> Option<&'a CStr> {
    // SAFETY: ver acima.
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) })
}

/// Leitura posicional (`pread` no Unix), sem mexer na posição do fd.
fn read_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<usize> {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileExt::read_at(file, buf, offset)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::FileExt::seek_read(file, buf, offset)
    }
}

/// Lê até encher `buf` ou chegar no fim.
fn fill(buf: &mut [u8], mut read: impl FnMut(&mut [u8], usize) -> std::io::Result<usize>) -> i64 {
    let mut done = 0;
    while done < buf.len() {
        match read(&mut buf[done..], done) {
            Ok(0) => break,
            Ok(n) => done += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) if done > 0 => break,
            Err(_) => return -1,
        }
    }
    done as i64
}

/// # Safety
/// `h` é NULL ou um handle aberto por [`open`].
unsafe fn handle<'a>(h: *mut FileHandle) -> Option<&'a mut FileHandle> {
    // SAFETY: ver acima; o core não usa o mesmo handle em duas threads ao mesmo tempo.
    unsafe { h.as_mut() }
}

// ---- Funções da interface ----

unsafe extern "C" fn get_path(h: *mut FileHandle) -> *const c_char {
    // SAFETY: handle do core.
    unsafe { handle(h) }.map_or(core::ptr::null(), |h| h.path.as_ptr())
}

unsafe extern "C" fn open(path: *const c_char, mode: u32, _hints: u32) -> *mut FileHandle {
    // SAFETY: string do core.
    let Some(cpath) = (unsafe { arg(path) }) else { return core::ptr::null_mut() };
    let write = mode & FILE_ACCESS_WRITE != 0;
    if mode & (FILE_ACCESS_READ | FILE_ACCESS_WRITE) == 0 {
        return core::ptr::null_mut();
    }
    let kind = if let Some((file, size, main)) = virtual_rom(cpath) {
        if write {
            return core::ptr::null_mut(); // a ROM é só leitura
        }
        if main {
            ROM_OPENS.fetch_add(1, Relaxed);
        }
        crate::env::log(crate::env::Level::Info, &format!("VFS: arquivo do jogo aberto pelo fd ({})", cpath.to_string_lossy()));
        Kind::Rom { file, size, pos: 0 }
    } else {
        let Some(p) = to_path(cpath) else { return core::ptr::null_mut() };
        let mut o = OpenOptions::new();
        if !write {
            o.read(true);
        } else if mode & FILE_ACCESS_UPDATE_EXISTING != 0 {
            // Igual ao "r+b" da implementação de referência: não cria nem trunca.
            o.read(true).write(true);
        } else {
            o.read(mode & FILE_ACCESS_READ != 0).write(true).create(true).truncate(true);
        }
        match o.open(&p) {
            // Pasta não é arquivo (no Unix o open de pasta só leitura funciona).
            Ok(f) if f.metadata().is_ok_and(|m| m.is_dir()) => return core::ptr::null_mut(),
            Ok(f) => Kind::Disk(f),
            Err(_) => return core::ptr::null_mut(),
        }
    };
    Box::into_raw(Box::new(FileHandle { path: cpath.to_owned(), kind }))
}

unsafe extern "C" fn close(h: *mut FileHandle) -> c_int {
    if h.is_null() {
        return -1;
    }
    // SAFETY: criado por Box::into_raw em open; o core não usa mais depois.
    drop(unsafe { Box::from_raw(h) });
    0
}

unsafe extern "C" fn size(h: *mut FileHandle) -> i64 {
    // SAFETY: handle do core.
    match unsafe { handle(h) }.map(|h| &h.kind) {
        Some(Kind::Disk(f)) => f.metadata().map_or(-1, |m| m.len() as i64),
        Some(Kind::Rom { size, .. }) => *size as i64,
        None => -1,
    }
}

unsafe extern "C" fn tell(h: *mut FileHandle) -> i64 {
    // SAFETY: handle do core.
    match unsafe { handle(h) }.map(|h| &mut h.kind) {
        Some(Kind::Disk(f)) => f.stream_position().map_or(-1, |p| p as i64),
        Some(Kind::Rom { pos, .. }) => *pos as i64,
        None => -1,
    }
}

unsafe extern "C" fn seek(h: *mut FileHandle, offset: i64, whence: c_int) -> i64 {
    // SAFETY: handle do core.
    let Some(h) = (unsafe { handle(h) }) else { return -1 };
    match &mut h.kind {
        Kind::Disk(f) => {
            let to = match whence {
                SEEK_POSITION_START if offset >= 0 => SeekFrom::Start(offset as u64),
                SEEK_POSITION_CURRENT => SeekFrom::Current(offset),
                SEEK_POSITION_END => SeekFrom::End(offset),
                _ => return -1,
            };
            f.seek(to).map_or(-1, |_| 0)
        }
        Kind::Rom { size, pos, .. } => {
            let base = match whence {
                SEEK_POSITION_START => 0,
                SEEK_POSITION_CURRENT => *pos as i64,
                SEEK_POSITION_END => *size as i64,
                _ => return -1,
            };
            match base.checked_add(offset) {
                // Como no fseek, passar do fim vale; a leitura ali dá 0.
                Some(p) if p >= 0 => {
                    *pos = p as u64;
                    0
                }
                _ => -1,
            }
        }
    }
}

unsafe extern "C" fn read(h: *mut FileHandle, s: *mut u8, len: u64) -> i64 {
    // SAFETY: handle do core.
    let Some(h) = (unsafe { handle(h) }) else { return -1 };
    if s.is_null() && len > 0 {
        return -1;
    }
    let Ok(len) = usize::try_from(len) else { return -1 };
    if len == 0 {
        return 0;
    }
    // SAFETY: o core entrega um buffer de `len` bytes.
    let buf = unsafe { core::slice::from_raw_parts_mut(s, len) };
    match &mut h.kind {
        Kind::Disk(f) => fill(buf, |b, _| f.read(b)),
        Kind::Rom { file, size, pos } => {
            let avail = size.saturating_sub(*pos).min(len as u64) as usize;
            let start = *pos;
            let n = fill(&mut buf[..avail], |b, done| read_at(file, b, start + done as u64));
            if n > 0 {
                *pos += n as u64;
            }
            n
        }
    }
}

unsafe extern "C" fn write(h: *mut FileHandle, s: *const u8, len: u64) -> i64 {
    // SAFETY: handle do core.
    let Some(h) = (unsafe { handle(h) }) else { return -1 };
    let Kind::Disk(f) = &mut h.kind else { return -1 };
    if s.is_null() && len > 0 {
        return -1;
    }
    let Ok(n) = usize::try_from(len) else { return -1 };
    if n == 0 {
        return 0;
    }
    // SAFETY: o core entrega um buffer de `len` bytes.
    let buf = unsafe { core::slice::from_raw_parts(s, n) };
    f.write_all(buf).map_or(-1, |_| len as i64)
}

unsafe extern "C" fn flush(h: *mut FileHandle) -> c_int {
    // SAFETY: handle do core.
    match unsafe { handle(h) }.map(|h| &mut h.kind) {
        Some(Kind::Disk(f)) => f.flush().map_or(-1, |_| 0),
        Some(Kind::Rom { .. }) => 0,
        None => -1,
    }
}

unsafe extern "C" fn remove(path: *const c_char) -> c_int {
    // SAFETY: string do core.
    let Some(cpath) = (unsafe { arg(path) }) else { return -1 };
    if virtual_rom(cpath).is_some() {
        return -1;
    }
    let Some(p) = to_path(cpath) else { return -1 };
    // Como o remove() do C: arquivo ou pasta vazia.
    let ok = if p.is_dir() { std::fs::remove_dir(&p) } else { std::fs::remove_file(&p) };
    if ok.is_ok() { 0 } else { -1 }
}

unsafe extern "C" fn rename(old: *const c_char, new: *const c_char) -> c_int {
    // SAFETY: strings do core.
    let (Some(old), Some(new)) = (unsafe { arg(old) }, unsafe { arg(new) }) else { return -1 };
    if virtual_rom(old).is_some() || virtual_rom(new).is_some() {
        return -1;
    }
    match (to_path(old), to_path(new)) {
        (Some(a), Some(b)) if std::fs::rename(&a, &b).is_ok() => 0,
        _ => -1,
    }
}

unsafe extern "C" fn truncate(h: *mut FileHandle, length: i64) -> i64 {
    // SAFETY: handle do core.
    match unsafe { handle(h) }.map(|h| &mut h.kind) {
        Some(Kind::Disk(f)) if length >= 0 => f.set_len(length as u64).map_or(-1, |_| 0),
        _ => -1,
    }
}

/// Flags RETRO_VFS_STAT e tamanho; 0 se o caminho não existe.
fn stat_path(cpath: &CStr) -> (c_int, i64) {
    if let Some((_, size, _)) = virtual_rom(cpath) {
        return (STAT_IS_VALID, size as i64);
    }
    let Some(meta) = to_path(cpath).and_then(|p| std::fs::metadata(p).ok()) else { return (0, 0) };
    let mut flags = STAT_IS_VALID;
    if meta.is_dir() {
        flags |= STAT_IS_DIRECTORY;
    }
    #[cfg(unix)]
    if std::os::unix::fs::FileTypeExt::is_char_device(&meta.file_type()) {
        flags |= STAT_IS_CHARACTER_SPECIAL;
    }
    (flags, meta.len() as i64)
}

unsafe extern "C" fn stat(path: *const c_char, size: *mut i32) -> c_int {
    // SAFETY: string do core.
    let Some(cpath) = (unsafe { arg(path) }) else { return 0 };
    let (flags, len) = stat_path(cpath);
    if flags != 0 && !size.is_null() {
        // Como a implementação de referência: satura em vez de truncar.
        // SAFETY: ponteiro do core.
        unsafe { *size = len.min(i32::MAX as i64) as i32 };
    }
    flags
}

unsafe extern "C" fn stat_64(path: *const c_char, size: *mut i64) -> c_int {
    // SAFETY: string do core.
    let Some(cpath) = (unsafe { arg(path) }) else { return 0 };
    let (flags, len) = stat_path(cpath);
    if flags != 0 && !size.is_null() {
        // SAFETY: ponteiro do core.
        unsafe { *size = len };
    }
    flags
}

unsafe extern "C" fn mkdir(dir: *const c_char) -> c_int {
    // SAFETY: string do core.
    let Some(p) = (unsafe { arg(dir) }).and_then(to_path) else { return -1 };
    match std::fs::create_dir(&p) {
        Ok(()) => 0,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => -2,
        Err(_) => -1,
    }
}

unsafe extern "C" fn opendir(dir: *const c_char, include_hidden: bool) -> *mut DirHandle {
    // SAFETY: string do core.
    let Some(p) = (unsafe { arg(dir) }).and_then(to_path) else { return core::ptr::null_mut() };
    match std::fs::read_dir(p) {
        Ok(entries) => Box::into_raw(Box::new(DirHandle { entries, include_hidden, current: None })),
        Err(_) => core::ptr::null_mut(),
    }
}

fn hidden(entry: &std::fs::DirEntry) -> bool {
    if entry.file_name().to_string_lossy().starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 2;
        if entry.metadata().is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0) {
            return true;
        }
    }
    false
}

unsafe extern "C" fn readdir(d: *mut DirHandle) -> bool {
    // SAFETY: handle de opendir.
    let Some(d) = (unsafe { d.as_mut() }) else { return false };
    d.current = None;
    for entry in d.entries.by_ref() {
        let Ok(entry) = entry else { continue };
        if !d.include_hidden && hidden(&entry) {
            continue;
        }
        #[cfg(unix)]
        let name = {
            use std::os::unix::ffi::OsStrExt;
            entry.file_name().as_bytes().to_vec()
        };
        #[cfg(not(unix))]
        let name = entry.file_name().to_string_lossy().into_owned().into_bytes();
        let Ok(name) = CString::new(name) else { continue };
        // Segue links simbólicos, como o stat() da implementação de referência.
        let is_dir = std::fs::metadata(entry.path()).is_ok_and(|m| m.is_dir());
        d.current = Some((name, is_dir));
        return true;
    }
    false
}

unsafe extern "C" fn dirent_get_name(d: *mut DirHandle) -> *const c_char {
    // SAFETY: handle de opendir.
    unsafe { d.as_ref() }.and_then(|d| d.current.as_ref()).map_or(core::ptr::null(), |(n, _)| n.as_ptr())
}

unsafe extern "C" fn dirent_is_dir(d: *mut DirHandle) -> bool {
    // SAFETY: handle de opendir.
    unsafe { d.as_ref() }.and_then(|d| d.current.as_ref()).is_some_and(|(_, dir)| *dir)
}

unsafe extern "C" fn closedir(d: *mut DirHandle) -> c_int {
    if d.is_null() {
        return -1;
    }
    // SAFETY: criado por Box::into_raw em opendir.
    drop(unsafe { Box::from_raw(d) });
    0
}

/// A ROM virtual e o REQUESTED são globais: os testes que mexem neles
/// (aqui e em env.rs) rodam um de cada vez.
#[cfg(test)]
pub(crate) fn test_serial() -> std::sync::MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::test_serial as serial;

    /// Pasta temporária própria de cada teste, apagada no fim.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("anyconsole-vfs-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn c(&self, name: &str) -> CString {
            CString::new(self.0.join(name).to_str().unwrap()).unwrap()
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn vfs() -> &'static Interface {
        let mut info = InterfaceInfo { required_interface_version: 3, iface: core::ptr::null() };
        // SAFETY: struct válida.
        assert!(unsafe { get_interface(&mut info) });
        assert_eq!(info.required_interface_version, VERSION);
        // SAFETY: aponta pro estático INTERFACE.
        unsafe { &*info.iface }
    }

    fn read_all(v: &Interface, h: *mut FileHandle) -> Vec<u8> {
        let mut out = Vec::new();
        let mut buf = [0u8; 7]; // de propósito pequeno e ímpar
        loop {
            // SAFETY: handle aberto; buffer do tamanho informado.
            let n = unsafe { (v.read)(h, buf.as_mut_ptr(), buf.len() as u64) };
            assert!(n >= 0);
            if n == 0 {
                return out;
            }
            out.extend_from_slice(&buf[..n as usize]);
        }
    }

    #[test]
    fn version_negotiation() {
        let _g = serial();
        reset();
        assert!(!requested());
        let mut info = InterfaceInfo { required_interface_version: VERSION + 1, iface: core::ptr::null() };
        // SAFETY: struct válida.
        assert!(!unsafe { get_interface(&mut info) }, "versão mais nova que a nossa é recusada");
        assert!(info.iface.is_null());
        assert!(!requested());
        for wanted in 1..=VERSION {
            info.required_interface_version = wanted;
            // SAFETY: idem.
            assert!(unsafe { get_interface(&mut info) });
            assert_eq!(info.required_interface_version, VERSION);
            assert!(core::ptr::eq(info.iface, &INTERFACE));
        }
        assert!(requested());
        reset();
        assert!(!requested());
    }

    #[test]
    fn disk_files_read_write_seek() {
        let _g = serial();
        let v = vfs();
        let dir = TempDir::new("disk");
        // Acento de propósito: no Windows o caminho chega em UTF-8 e tem que
        // abrir pelas APIs "W" (o fopen do CRT esperaria ANSI).
        let path = dir.c("Memória ção.srm");
        // SAFETY: chamadas da interface com argumentos válidos, como um core faria.
        unsafe {
            assert!((v.open)(path.as_ptr(), FILE_ACCESS_READ, 0).is_null(), "ler arquivo que não existe");
            assert!(
                (v.open)(path.as_ptr(), FILE_ACCESS_WRITE | FILE_ACCESS_UPDATE_EXISTING, 0).is_null(),
                "UPDATE_EXISTING não cria"
            );
            assert!((v.open)(path.as_ptr(), 0, 0).is_null(), "sem leitura nem escrita");

            let h = (v.open)(path.as_ptr(), FILE_ACCESS_WRITE, 0);
            assert!(!h.is_null());
            assert_eq!(CStr::from_ptr((v.get_path)(h)), path.as_c_str());
            assert_eq!((v.write)(h, b"abcdefgh".as_ptr(), 8), 8);
            assert_eq!((v.tell)(h), 8);
            assert_eq!((v.flush)(h), 0);
            assert_eq!((v.size)(h), 8);
            let mut b = [0u8; 4];
            assert_eq!((v.read)(h, b.as_mut_ptr(), 4), -1, "aberto só pra escrita");
            assert_eq!((v.close)(h), 0);
            assert_eq!(std::fs::read(dir.0.join("Memória ção.srm")).unwrap(), b"abcdefgh");

            let h = (v.open)(path.as_ptr(), FILE_ACCESS_READ_WRITE_UPDATE, 0);
            assert!(!h.is_null());
            assert_eq!((v.size)(h), 8, "UPDATE_EXISTING não trunca");
            assert_eq!((v.seek)(h, -3, SEEK_POSITION_END), 0);
            assert_eq!((v.read)(h, b.as_mut_ptr(), 4), 3);
            assert_eq!(&b[..3], b"fgh");
            assert_eq!((v.seek)(h, 1, SEEK_POSITION_START), 0);
            assert_eq!((v.write)(h, b"XY".as_ptr(), 2), 2);
            assert_eq!((v.seek)(h, -1, SEEK_POSITION_CURRENT), 0);
            assert_eq!((v.tell)(h), 2);
            assert_eq!((v.seek)(h, -1, SEEK_POSITION_START), -1);
            assert_eq!((v.seek)(h, 0, 9), -1);
            assert_eq!((v.truncate)(h, 5), 0);
            assert_eq!((v.size)(h), 5);
            assert_eq!((v.seek)(h, 0, SEEK_POSITION_START), 0);
            assert_eq!(read_all(v, h), b"aXYde");
            assert_eq!((v.close)(h), 0);
            assert_eq!((v.close)(core::ptr::null_mut()), -1);

            // WRITE sem UPDATE_EXISTING trunca o que existia.
            let h = (v.open)(path.as_ptr(), FILE_ACCESS_READ | FILE_ACCESS_WRITE, 0);
            assert_eq!((v.size)(h), 0);
            assert_eq!((v.close)(h), 0);
        }
    }

    const FILE_ACCESS_READ_WRITE_UPDATE: u32 = FILE_ACCESS_READ | FILE_ACCESS_WRITE | FILE_ACCESS_UPDATE_EXISTING;

    #[test]
    fn paths_and_directories() {
        let _g = serial();
        let v = vfs();
        let dir = TempDir::new("dirs");
        let sub = dir.c("memcards");
        let a = dir.c("a.txt");
        let b = dir.c("b.txt");
        let hidden_file = dir.c(".oculto");
        std::fs::write(dir.0.join("a.txt"), b"12345").unwrap();
        std::fs::write(dir.0.join(".oculto"), b"").unwrap();
        // SAFETY: chamadas da interface com argumentos válidos.
        unsafe {
            assert_eq!((v.mkdir)(sub.as_ptr()), 0);
            assert_eq!((v.mkdir)(sub.as_ptr()), -2, "já existe");
            assert_eq!((v.mkdir)(dir.c("nao/existe").as_ptr()), -1);
            assert!((v.open)(sub.as_ptr(), FILE_ACCESS_READ, 0).is_null(), "pasta não abre como arquivo");

            let mut size32 = -1i32;
            let mut size64 = -1i64;
            assert_eq!((v.stat)(a.as_ptr(), &mut size32), STAT_IS_VALID);
            assert_eq!(size32, 5);
            assert_eq!((v.stat_64)(a.as_ptr(), &mut size64), STAT_IS_VALID);
            assert_eq!(size64, 5);
            assert_eq!((v.stat)(sub.as_ptr(), core::ptr::null_mut()), STAT_IS_VALID | STAT_IS_DIRECTORY);
            assert_eq!((v.stat)(b.as_ptr(), &mut size32), 0);
            assert_eq!((v.stat)(core::ptr::null(), &mut size32), 0);

            assert_eq!((v.rename)(a.as_ptr(), b.as_ptr()), 0);
            assert_eq!((v.stat)(a.as_ptr(), core::ptr::null_mut()), 0);
            assert_eq!((v.rename)(a.as_ptr(), b.as_ptr()), -1);

            let list = |include_hidden: bool| {
                let root = CString::new(dir.0.to_str().unwrap()).unwrap();
                let d = (v.opendir)(root.as_ptr(), include_hidden);
                assert!(!d.is_null());
                assert!((v.dirent_get_name)(d).is_null(), "antes do primeiro readdir");
                let mut names = Vec::new();
                while (v.readdir)(d) {
                    let name = CStr::from_ptr((v.dirent_get_name)(d)).to_str().unwrap().to_owned();
                    names.push((name, (v.dirent_is_dir)(d)));
                }
                assert!(!(v.readdir)(d));
                assert_eq!((v.closedir)(d), 0);
                names.sort();
                names
            };
            assert_eq!(list(false), [("b.txt".to_owned(), false), ("memcards".to_owned(), true)]);
            assert_eq!(list(true).len(), 3);
            assert!((v.opendir)(dir.c("nao_existe").as_ptr(), true).is_null());

            assert_eq!((v.remove)(b.as_ptr()), 0);
            assert_eq!((v.remove)(b.as_ptr()), -1);
            assert_eq!((v.remove)(sub.as_ptr()), 0, "pasta vazia sai, como no remove() do C");
            assert_eq!((v.remove)(hidden_file.as_ptr()), 0);
        }
    }

    #[test]
    fn virtual_rom_reads_from_the_fd() {
        let _g = serial();
        let v = vfs();
        let dir = TempDir::new("rom");
        let real = dir.0.join("original.bin");
        let content: Vec<u8> = (0..10_000u32).map(|i| (i * 7 % 251) as u8).collect();
        std::fs::write(&real, &content).unwrap();
        // Caminho que não existe no disco, com a extensão que o core espera.
        let fake = dir.c("rom/Jogo (BR).bin");
        set_rom(fake.clone(), File::open(&real).unwrap(), content.len() as u64);
        // SAFETY: chamadas da interface com argumentos válidos.
        unsafe {
            let mut size = 0i64;
            assert_eq!((v.stat_64)(fake.as_ptr(), &mut size), STAT_IS_VALID);
            assert_eq!(size, content.len() as i64);
            assert!((v.open)(fake.as_ptr(), FILE_ACCESS_WRITE, 0).is_null(), "ROM é só leitura");
            assert!((v.open)(fake.as_ptr(), FILE_ACCESS_READ_WRITE_UPDATE, 0).is_null());
            assert_eq!((v.remove)(fake.as_ptr()), -1);
            assert_eq!((v.rename)(fake.as_ptr(), dir.c("x").as_ptr()), -1);

            let h1 = (v.open)(fake.as_ptr(), FILE_ACCESS_READ, 0);
            let h2 = (v.open)(fake.as_ptr(), FILE_ACCESS_READ, 0);
            assert!(!h1.is_null() && !h2.is_null());
            assert_eq!(rom_opens(), 2);
            assert_eq!(CStr::from_ptr((v.get_path)(h1)), fake.as_c_str());
            assert_eq!((v.size)(h1), content.len() as i64);
            assert_eq!(read_all(v, h1), content);

            // Cada handle tem a própria posição.
            let mut b = [0u8; 16];
            assert_eq!((v.seek)(h2, 2352, SEEK_POSITION_START), 0);
            assert_eq!((v.read)(h2, b.as_mut_ptr(), 16), 16);
            assert_eq!(b, content[2352..2368]);
            assert_eq!((v.tell)(h2), 2368);
            assert_eq!((v.seek)(h2, -4, SEEK_POSITION_END), 0);
            assert_eq!((v.read)(h2, b.as_mut_ptr(), 16), 4);
            assert_eq!(b[..4], content[content.len() - 4..]);
            assert_eq!((v.read)(h2, b.as_mut_ptr(), 16), 0, "fim do arquivo");
            assert_eq!((v.seek)(h2, 100, SEEK_POSITION_END), 0, "passar do fim vale");
            assert_eq!((v.read)(h2, b.as_mut_ptr(), 16), 0);
            assert_eq!((v.seek)(h2, -1, SEEK_POSITION_START), -1);
            assert_eq!((v.write)(h2, b.as_ptr(), 1), -1);
            assert_eq!((v.truncate)(h2, 0), -1);
            assert_eq!((v.flush)(h2), 0);

            // Fim da sessão: o handle aberto continua lendo; o caminho some.
            clear_rom();
            assert_eq!((v.seek)(h2, 0, SEEK_POSITION_START), 0);
            assert_eq!((v.read)(h2, b.as_mut_ptr(), 4), 4);
            assert_eq!(b[..4], content[..4]);
            assert_eq!((v.close)(h1), 0);
            assert_eq!((v.close)(h2), 0);
            assert!((v.open)(fake.as_ptr(), FILE_ACCESS_READ, 0).is_null());
            assert_eq!((v.stat)(fake.as_ptr(), core::ptr::null_mut()), 0);
        }
    }

    #[test]
    fn extra_files_share_the_virtual_folder() {
        let _g = serial();
        let v = vfs();
        let dir = TempDir::new("cue");
        let cue = dir.0.join("a.cue");
        let bin = dir.0.join("b.bin");
        std::fs::write(&cue, b"FILE \"JOGO.BIN\" BINARY\n").unwrap();
        std::fs::write(&bin, [7u8; 3000]).unwrap();
        let fake_cue = dir.c("rom/Jogo.cue");
        let fake_bin = dir.c("rom/Jogo.bin");
        set_rom(fake_cue.clone(), File::open(&cue).unwrap(), 23);
        add_file(fake_bin.clone(), File::open(&bin).unwrap(), 3000);
        // SAFETY: chamadas da interface com argumentos válidos.
        unsafe {
            // Como o .cue escreve: outra caixa no nome.
            let upper = dir.c("rom/JOGO.BIN");
            let mut size = 0i64;
            assert_eq!((v.stat_64)(upper.as_ptr(), &mut size), STAT_IS_VALID);
            assert_eq!(size, 3000);
            let h = (v.open)(upper.as_ptr(), FILE_ACCESS_READ, 0);
            assert!(!h.is_null());
            assert_eq!(read_all(v, h), vec![7u8; 3000]);
            assert_eq!((v.close)(h), 0);
            assert_eq!(rom_opens(), 0, "extra não conta como abrir o jogo");
            assert!((v.open)(fake_bin.as_ptr(), FILE_ACCESS_WRITE, 0).is_null(), "extra é só leitura");
            assert_eq!((v.remove)(fake_bin.as_ptr()), -1);

            let h = (v.open)(fake_cue.as_ptr(), FILE_ACCESS_READ, 0);
            assert_eq!(read_all(v, h).len(), 23);
            assert_eq!((v.close)(h), 0);
            assert_eq!(rom_opens(), 1);

            // Jogo novo: os extras do anterior somem.
            set_rom(fake_cue.clone(), File::open(&cue).unwrap(), 23);
            assert!((v.open)(fake_bin.as_ptr(), FILE_ACCESS_READ, 0).is_null());
            clear_rom();
        }
    }

    #[test]
    fn null_handles_fail_cleanly() {
        let _g = serial();
        let v = vfs();
        let mut b = [0u8; 4];
        // SAFETY: NULL é aceito por todas as funções.
        unsafe {
            assert!((v.get_path)(core::ptr::null_mut()).is_null());
            assert!((v.open)(core::ptr::null(), FILE_ACCESS_READ, 0).is_null());
            assert_eq!((v.size)(core::ptr::null_mut()), -1);
            assert_eq!((v.tell)(core::ptr::null_mut()), -1);
            assert_eq!((v.seek)(core::ptr::null_mut(), 0, SEEK_POSITION_START), -1);
            assert_eq!((v.read)(core::ptr::null_mut(), b.as_mut_ptr(), 4), -1);
            assert_eq!((v.write)(core::ptr::null_mut(), b.as_ptr(), 4), -1);
            assert_eq!((v.flush)(core::ptr::null_mut()), -1);
            assert_eq!((v.truncate)(core::ptr::null_mut(), 0), -1);
            assert_eq!((v.remove)(core::ptr::null()), -1);
            assert_eq!((v.rename)(core::ptr::null(), core::ptr::null()), -1);
            assert_eq!((v.mkdir)(core::ptr::null()), -1);
            assert!((v.opendir)(core::ptr::null(), false).is_null());
            assert!(!(v.readdir)(core::ptr::null_mut()));
            assert!((v.dirent_get_name)(core::ptr::null_mut()).is_null());
            assert!(!(v.dirent_is_dir)(core::ptr::null_mut()));
            assert_eq!((v.closedir)(core::ptr::null_mut()), -1);
        }
    }
}
