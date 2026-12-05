// SPDX-License-Identifier: MIT
fn main() {
    println!("cargo::rerun-if-changed=csrc/log.c");
    // O shim de log só entra no Android (o único alvo que usa o host.rs hoje).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        cc::Build::new().file("csrc/log.c").opt_level(2).compile("anyconsole_retro_log");
    }
}
