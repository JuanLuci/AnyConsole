// SPDX-License-Identifier: MIT
//! Canal de input no Windows: mesmo layout do Android ([`InputBlock`]) num
//! mapeamento de arquivo anônimo. O shell cria; o core abre a partir de um
//! HANDLE herdado ou duplicado (ver [`crate::shm`]).

use crate::shm::{FILE_MAP_READ, HANDLE, SharedMemory};
use crate::{InputBlock, PORTS, PadState, REGION_SIZE};

pub struct Channel {
    shm: SharedMemory,
    /// Último estado lido com `poll`, por canal (cada canal tem um leitor só).
    last: PadState,
}

impl Channel {
    /// Lado do shell: cria a região e preenche o cabeçalho.
    pub fn create() -> Option<Box<Channel>> {
        let shm = SharedMemory::create(REGION_SIZE)?;
        let channel = Box::new(Channel { shm, last: PadState::default() });
        channel.block().init();
        Some(channel)
    }

    /// Lado do core: abre a região recebida do shell, só pra leitura.
    /// Duplica o handle, então quem chamou pode fechar o dele.
    pub fn open(handle: HANDLE) -> Option<Box<Channel>> {
        let shm = SharedMemory::open(handle, REGION_SIZE, false)?;
        let channel = Box::new(Channel { shm, last: PadState::default() });
        channel.block().is_valid().then_some(channel)
    }

    /// Handle pra entregar ao core: somente leitura e, com `inheritable`,
    /// herdável pelo próximo processo criado. Quem chamou fecha com
    /// [`crate::shm::close_handle`] depois do `CreateProcess`.
    pub fn share_read_only(&self, inheritable: bool) -> Option<HANDLE> {
        self.shm.share(FILE_MAP_READ, inheritable)
    }

    fn block(&self) -> &InputBlock {
        // SAFETY: a view tem pelo menos REGION_SIZE bytes, alinhada em página,
        // e vive enquanto `self` existir. Todos os campos são atômicos.
        unsafe { &*(self.shm.as_ptr() as *const InputBlock) }
    }

    pub fn handle(&self) -> HANDLE {
        self.shm.handle()
    }

    pub fn write(&self, port: usize, state: &PadState) -> bool {
        if !self.shm.writable() || port >= PORTS {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shm::close_handle;

    #[test]
    fn shell_writes_core_reads() {
        let shell = Channel::create().unwrap();
        let handle = shell.share_read_only(false).unwrap();
        let mut core = Channel::open(handle).unwrap();
        close_handle(handle);

        let state = PadState { time_ns: 7, buttons: 0b11, axes: [0.5, 0.0, 0.0, 0.0, 0.0, 1.0], ..Default::default() };
        assert!(shell.write(1, &state));
        assert!(core.poll(1));
        assert_eq!(*core.last(), state);
        // O core não escreve, e porta inexistente é recusada.
        assert!(!core.write(1, &state));
        assert!(!core.poll(PORTS));
    }

    #[test]
    fn open_rejects_region_without_header() {
        let shm = SharedMemory::create(REGION_SIZE).unwrap();
        assert!(Channel::open(shm.handle()).is_none());
    }
}
