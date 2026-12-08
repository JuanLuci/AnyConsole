/* SPDX-License-Identifier: MIT */
ENTRY(_start)
SECTIONS {
    . = 0x08000000;
    .text : { KEEP(*(.header)) *(.text .text.*) *(.rodata .rodata.*) }
    /* No .data/.bss: everything lives on the stack. */
    /DISCARD/ : { *(.data .data.* .bss .bss.* .ARM.exidx* .comment) }
}
