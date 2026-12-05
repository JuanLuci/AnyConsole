// SPDX-License-Identifier: MIT
//! Região de memória compartilhada no Windows: um mapeamento de arquivo
//! anônimo (`CreateFileMappingW` sobre o pagefile), sem nome.
//!
//! Como o core recebe a região: o shell duplica o HANDLE do mapeamento com
//! [`SharedMemory::share`] (acesso reduzido ao que o core precisa e herdável),
//! passa o número do handle na linha de comando do processo do core e fecha a
//! cópia dele depois do `CreateProcess`. O core abre com
//! [`SharedMemory::open`], que duplica o handle de novo (o chamador pode
//! fechar o dele, como o `fcntl(F_DUPFD)` do Android).
//!
//! Por que herança e não nome: um mapeamento com nome (`Local\...`) pode ser
//! aberto por qualquer processo da sessão que adivinhe o nome; o handle
//! herdado só existe no processo filho. Pra um core que já está rodando, o
//! shell pode usar `DuplicateHandle` direto no processo dele; o valor que
//! chega em `open` é o mesmo tipo de coisa.
//!
//! O acesso é travado pelo próprio handle: o canal de input vai pro core com
//! `FILE_MAP_READ` (o core não consegue mapear pra escrita), o equivalente do
//! `ASharedMemory_setProt(PROT_READ)` do Android.

use core::ffi::c_void;
use core::ptr;

use crate::sys::windows::*;

pub use crate::sys::windows::{FILE_MAP_READ, FILE_MAP_WRITE, HANDLE};

pub struct SharedMemory {
    handle: HANDLE,
    ptr: *mut u8,
    len: usize,
    writable: bool,
}

// SAFETY: o SharedMemory é dono do handle e da view; a sincronização do
// conteúdo é responsabilidade de quem usa (tudo atômico ou seqlock).
unsafe impl Send for SharedMemory {}
unsafe impl Sync for SharedMemory {}

impl SharedMemory {
    /// Cria uma região zerada de `len` bytes, mapeada pra leitura e escrita.
    pub fn create(len: usize) -> Option<SharedMemory> {
        if len == 0 {
            return None;
        }
        // SAFETY: argumentos válidos; falhas checadas e handles fechados.
        unsafe {
            let size = len as u64;
            let handle = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                ptr::null(),
                PAGE_READWRITE,
                (size >> 32) as u32,
                size as u32,
                ptr::null(),
            );
            if handle == 0 {
                return None;
            }
            let view = MapViewOfFile(handle, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, len);
            if view.is_null() {
                CloseHandle(handle);
                return None;
            }
            Some(SharedMemory { handle, ptr: view.cast(), len, writable: true })
        }
    }

    /// Abre uma região recebida de outro processo. Duplica o handle, então
    /// quem chamou pode fechar o dele. `min_len` é o tamanho mínimo esperado;
    /// a view mapeia a região inteira. Com `writable` falso, mapeia só pra
    /// leitura (e funciona com um handle que só tem `FILE_MAP_READ`).
    pub fn open(handle: HANDLE, min_len: usize, writable: bool) -> Option<SharedMemory> {
        if handle == 0 || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: idem; a região só é devolvida depois de conferir o tamanho.
        unsafe {
            let me = GetCurrentProcess();
            let mut own: HANDLE = 0;
            if DuplicateHandle(me, handle, me, &mut own, 0, 0, DUPLICATE_SAME_ACCESS) == 0 {
                return None;
            }
            let access = if writable { FILE_MAP_READ | FILE_MAP_WRITE } else { FILE_MAP_READ };
            let view = MapViewOfFile(own, access, 0, 0, 0);
            if view.is_null() {
                CloseHandle(own);
                return None;
            }
            let mut info: MEMORY_BASIC_INFORMATION = core::mem::zeroed();
            let got = VirtualQuery(view, &mut info, size_of::<MEMORY_BASIC_INFORMATION>());
            // RegionSize vem arredondado pra página: é >= o tamanho pedido em create.
            let len = if got == 0 { 0 } else { info.RegionSize };
            let shm = SharedMemory { handle: own, ptr: view.cast(), len, writable };
            if len < min_len {
                return None; // Drop desfaz o mapeamento
            }
            Some(shm)
        }
    }

    /// Duplica o handle com acesso `access` (ex.: [`FILE_MAP_READ`]) pra
    /// entregar a outro processo. Com `inheritable`, o handle passa pro filho
    /// criado em seguida (o `Command` da std cria processos com herança
    /// ligada). Quem chamou fecha a cópia com [`close_handle`] depois de criar
    /// o processo.
    pub fn share(&self, access: u32, inheritable: bool) -> Option<HANDLE> {
        // SAFETY: handle próprio e válido.
        unsafe {
            let me = GetCurrentProcess();
            let mut dup: HANDLE = 0;
            if DuplicateHandle(me, self.handle, me, &mut dup, access, inheritable as BOOL, 0) == 0 {
                return None;
            }
            Some(dup)
        }
    }

    pub fn handle(&self) -> HANDLE {
        self.handle
    }

    pub fn as_ptr(&self) -> *mut u8 {
        self.ptr
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn writable(&self) -> bool {
        self.writable
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        // SAFETY: view e handle obtidos em create/open e ainda não liberados.
        unsafe {
            UnmapViewOfFile(self.ptr as *const c_void);
            CloseHandle(self.handle);
        }
    }
}

/// Evento sem nome, de reset automático: o core avisa o shell que publicou
/// um frame (ver `frame`), pra o shell não precisar ficar consultando a
/// região. Passa pro core do mesmo jeito que a região: [`Event::share`]
/// herdável, número na linha de comando e [`Event::open`] do outro lado.
pub struct Event(HANDLE);

// SAFETY: um handle de evento pode ser usado de qualquer thread.
unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Event {
    pub fn create() -> Option<Event> {
        // SAFETY: sem nome e sem atributos; falha checada.
        let h = unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) };
        (h != 0).then_some(Event(h))
    }

    /// Abre um evento recebido de outro processo (duplica o handle).
    pub fn open(handle: HANDLE) -> Option<Event> {
        if handle == 0 || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: duplicar um handle inválido só falha.
        unsafe {
            let me = GetCurrentProcess();
            let mut own: HANDLE = 0;
            (DuplicateHandle(me, handle, me, &mut own, 0, 0, DUPLICATE_SAME_ACCESS) != 0).then_some(Event(own))
        }
    }

    /// Cópia pro core: só pode sinalizar (`EVENT_MODIFY_STATE`), não esperar.
    /// Quem chamou fecha com [`close_handle`] depois de criar o processo.
    pub fn share(&self, inheritable: bool) -> Option<HANDLE> {
        // SAFETY: handle próprio e válido.
        unsafe {
            let me = GetCurrentProcess();
            let mut dup: HANDLE = 0;
            (DuplicateHandle(me, self.0, me, &mut dup, EVENT_MODIFY_STATE, inheritable as BOOL, 0) != 0).then_some(dup)
        }
    }

    pub fn signal(&self) {
        // SAFETY: handle próprio e válido.
        unsafe { SetEvent(self.0) };
    }

    /// Espera o sinal por até `ms` milissegundos (0 só consulta). Consome o
    /// sinal: vários frames antes da espera viram um aviso só.
    pub fn wait(&self, ms: u32) -> bool {
        // SAFETY: handle próprio e válido.
        unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
    }

    pub fn handle(&self) -> HANDLE {
        self.0
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: handle obtido em create/open e ainda não fechado.
        unsafe { CloseHandle(self.0) };
    }
}

/// Fecha um handle devolvido por [`SharedMemory::share`] ou [`Event::share`].
pub fn close_handle(handle: HANDLE) {
    if handle != 0 && handle != INVALID_HANDLE_VALUE {
        // SAFETY: o chamador garante que o handle é dele e não foi fechado.
        unsafe { CloseHandle(handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_share_and_open_read_only() {
        let shm = SharedMemory::create(10_000).unwrap();
        // SAFETY: região de 10 000 bytes, mapeada pra escrita.
        unsafe { shm.as_ptr().add(9_999).write(0xAB) };
        let ro = shm.share(FILE_MAP_READ, false).unwrap();
        let other = SharedMemory::open(ro, 10_000, false).unwrap();
        close_handle(ro); // open duplicou: o original pode ir embora
        assert!(other.len() >= 10_000);
        // SAFETY: idem, só leitura.
        assert_eq!(unsafe { other.as_ptr().add(9_999).read() }, 0xAB);
        // Handle só de leitura não mapeia pra escrita.
        let ro = shm.share(FILE_MAP_READ, false).unwrap();
        assert!(SharedMemory::open(ro, 10_000, true).is_none());
        close_handle(ro);
    }

    #[test]
    fn open_rejects_small_or_bogus_regions() {
        let shm = SharedMemory::create(4096).unwrap();
        assert!(SharedMemory::open(shm.handle(), 1 << 20, false).is_none());
        assert!(SharedMemory::open(0, 1, false).is_none());
        assert!(SharedMemory::open(0x7FFF_FFF0, 1, false).is_none());
    }

    #[test]
    fn event_signals_once_through_a_shared_handle() {
        let shell = Event::create().unwrap();
        let h = shell.share(false).unwrap();
        let core = Event::open(h).unwrap();
        close_handle(h);
        assert!(!shell.wait(0), "começa sem sinal");
        core.signal();
        core.signal();
        assert!(shell.wait(0));
        assert!(!shell.wait(0), "reset automático: dois sinais, um aviso");
        assert!(Event::open(0).is_none());
    }
}
