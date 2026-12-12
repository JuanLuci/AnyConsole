// SPDX-License-Identifier: MPL-2.0
// retro_log_printf_t is variadic (printf style), and stable Rust can't define
// variadic functions. This shim formats the message and hands it to Rust.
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
