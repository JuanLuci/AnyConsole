// SPDX-License-Identifier: MIT
fn main() {
    println!("cargo::rerun-if-changed=csrc/log.c");
    // O shim de log entra em todos os alvos: o env.rs serve ao host do
    // Android e ao corehost do Windows (no MSVC, o cc acha o cl.exe sozinho).
    cc::Build::new().file("csrc/log.c").opt_level(2).compile("anyconsole_retro_log");
}
