// SPDX-License-Identifier: MIT
//! Região ashmem mapeada: o lado do shell cria, o lado do core abre.

use core::ffi::{c_int, c_void};
use core::ptr;

use crate::sys::android::*;
use crate::{InputBlock, PORTS, PadState, REGION_SIZE};

pub struct Channel {
    fd: c_int,
    ptr: *mut c_void,
    writable: bool,
    /// Último estado lido com `poll`, por canal (cada canal tem um leitor só).
    last: PadState,
}

// SAFETY: o Channel é dono do mapeamento e do fd; pode mudar de thread, desde
// que uma thread por vez o use (o que &mut / Mutex já garantem).
unsafe impl Send for Channel {}

impl Channel {
    /// Lado do shell: cria a região, preenche o cabeçalho e trava o fd em
    /// somente leitura. O mapeamento do shell continua gravável, mas qualquer
    /// mapeamento novo (o do core) só lê.
    pub fn create() -> Option<Box<Channel>> {
        // SAFETY: chamadas de sistema com argumentos válidos; cada falha é
        // tratada e o que foi aberto é fechado.
        unsafe {
            let fd = ASharedMemory_create(c"anyconsole-input".as_ptr(), REGION_SIZE);
            if fd < 0 {
                return None;
            }
            let ptr = mmap(ptr::null_mut(), REGION_SIZE, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
            if ptr == MAP_FAILED {
                close(fd);
                return None;
            }
            let channel = Box::new(Channel { fd, ptr, writable: true, last: PadState::default() });
            channel.block().init();
            if ASharedMemory_setProt(fd, PROT_READ) != 0 {
                return None; // Drop fecha tudo
            }
            Some(channel)
        }
    }

    /// Lado do core: abre a região recebida pelo AIDL. Duplica o fd, então
    /// quem chamou pode fechar o dele.
    pub fn open(fd: c_int) -> Option<Box<Channel>> {
        // SAFETY: idem; a região só é usada depois de validar tamanho e cabeçalho.
        unsafe {
            let own = fcntl(fd, F_DUPFD_CLOEXEC, 0);
            if own < 0 {
                return None;
            }
            if ASharedMemory_getSize(own) < REGION_SIZE {
                close(own);
                return None;
            }
            let ptr = mmap(ptr::null_mut(), REGION_SIZE, PROT_READ, MAP_SHARED, own, 0);
            if ptr == MAP_FAILED {
                close(own);
                return None;
            }
            let channel = Box::new(Channel { fd: own, ptr, writable: false, last: PadState::default() });
            if !channel.block().is_valid() {
                return None;
            }
            Some(channel)
        }
    }

    fn block(&self) -> &InputBlock {
        // SAFETY: `ptr` é um mapeamento de REGION_SIZE bytes, alinhado em
        // página, vivo enquanto `self` existir. Todos os campos são atômicos,
        // então o acesso concorrente do outro processo é bem definido.
        unsafe { &*(self.ptr as *const InputBlock) }
    }

    pub fn fd(&self) -> c_int {
        self.fd
    }

    pub fn write(&self, port: usize, state: &PadState) -> bool {
        if !self.writable || port >= PORTS {
            return false;
        }
        self.block().slots[port].write(state);
        true
    }

    /// Lê a porta e guarda o resultado em [`Channel::last`].
    pub fn poll(&mut self, port: usize) -> bool {
        if port >= PORTS {
            return false;
        }
        match self.block().slots[port].read() {
            Some(state) => {
                self.last = state;
                true
            }
            None => false,
        }
    }

    pub fn last(&self) -> &PadState {
        &self.last
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        // SAFETY: ptr e fd foram obtidos em create/open e não foram liberados.
        unsafe {
            munmap(self.ptr, REGION_SIZE);
            close(self.fd);
        }
    }
}
