// SPDX-License-Identifier: MIT
//! C ABI pros cores em C/C++. Declarações em `core-api/include/anyconsole_ipc.h`.

use core::ffi::c_int;

use crate::{Channel, PadState};

/// Abre o canal a partir do fd recebido em `ICore::setInputChannel`.
/// Devolve NULL se o fd não for uma região válida.
///
/// No Windows, `fd` é o valor do HANDLE do mapeamento (recebido do shell).
/// Handles do Windows só usam os 32 bits de baixo, inclusive em 64 bits, então
/// cabem num int (a conversão estende o sinal, como manda a documentação).
#[unsafe(no_mangle)]
pub extern "C" fn aci_input_open(fd: c_int) -> *mut Channel {
    #[cfg(windows)]
    let fd = fd as isize;
    Channel::open(fd).map_or(core::ptr::null_mut(), Box::into_raw)
}

/// Lê a porta `port` em `*out`. Devolve false se a porta não existir ou se o
/// shell travou no meio de uma escrita; nesse caso `*out` fica intacto.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aci_input_poll(channel: *mut Channel, port: u32, out: *mut PadState) -> bool {
    // SAFETY: o chamador garante ponteiros vindos de aci_input_open e de uma
    // PadState válida, usados por uma thread de cada vez.
    let (Some(channel), Some(out)) = (unsafe { channel.as_mut() }, unsafe { out.as_mut() }) else {
        return false;
    };
    if channel.poll(port as usize) {
        *out = *channel.last();
        true
    } else {
        false
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn aci_input_close(channel: *mut Channel) {
    if !channel.is_null() {
        // SAFETY: veio de Box::into_raw em aci_input_open.
        drop(unsafe { Box::from_raw(channel) });
    }
}

/// Relógio do canal em ns (CLOCK_MONOTONIC no Android, QueryPerformanceCounter
/// no Windows), pra comparar com `AciPadState::time_ns`.
#[unsafe(no_mangle)]
pub extern "C" fn aci_now_ns() -> u64 {
    crate::now_ns()
}
