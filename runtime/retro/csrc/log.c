// SPDX-License-Identifier: MIT
// retro_log_printf_t é variádica (estilo printf), e Rust estável não define
// funções variádicas. Este shim formata a mensagem e repassa pro Rust.
#include <stdarg.h>
#include <stdio.h>

void anyconsole_retro_log_sink(int level, const char *message);

void anyconsole_retro_log(int level, const char *fmt, ...) {
    char buf[1024];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(buf, sizeof buf, fmt, ap);
    va_end(ap);
    anyconsole_retro_log_sink(level, buf);
}
