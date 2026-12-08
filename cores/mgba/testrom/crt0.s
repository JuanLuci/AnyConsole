@ SPDX-License-Identifier: MIT
@ GBA cartridge header + entry point. No Nintendo logo: only runs with the
@ emulator's high-level BIOS (which doesn't check the logo).
    .section .header, "ax"
    .arm
    .global _start
_start:
    b       entry
    .fill   156, 1, 0               @ 0x04: logo (empty on purpose)
    .ascii  "ANYCONSOLE  "          @ 0xA0: title, 12 bytes
    .ascii  "ZACT"                  @ 0xAC: game code
    .ascii  "00"                    @ 0xB0: maker
    .byte   0x96                    @ 0xB2: fixed value
    .byte   0, 0                    @ 0xB3: unit, device
    .fill   7, 1, 0                 @ 0xB5: reserved
    .byte   0                       @ 0xBC: version
    .byte   0                       @ 0xBD: checksum (filled in by the build)
    .byte   0, 0                    @ 0xBE: reserved
entry:
    mov     r0, #0x1F               @ System mode, IRQ/FIQ disabled in CPSR
    msr     cpsr_c, r0
    ldr     sp, =0x03007F00
    bl      main
1:  b       1b
