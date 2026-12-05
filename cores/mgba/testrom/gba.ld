/* SPDX-License-Identifier: MIT */
ENTRY(_start)
SECTIONS {
    . = 0x08000000;
    .text : { KEEP(*(.header)) *(.text .text.*) *(.rodata .rodata.*) }
    /* Sem .data/.bss: tudo vive na pilha. */
    /DISCARD/ : { *(.data .data.* .bss .bss.* .ARM.exidx* .comment) }
}
