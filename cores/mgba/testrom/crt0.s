@ SPDX-License-Identifier: MIT
@ Cabeçalho de cartucho GBA + entrada. Sem logo da Nintendo: só roda com a
@ BIOS de alto nível do emulador (que não confere o logo).
    .section .header, "ax"
    .arm
    .global _start
_start:
    b       entry
    .fill   156, 1, 0               @ 0x04: logo (vazio de propósito)
    .ascii  "ANYCONSOLE  "          @ 0xA0: título, 12 bytes
    .ascii  "ZACT"                  @ 0xAC: código do jogo
    .ascii  "00"                    @ 0xB0: fabricante
    .byte   0x96                    @ 0xB2: valor fixo
    .byte   0, 0                    @ 0xB3: unidade, dispositivo
    .fill   7, 1, 0                 @ 0xB5: reservado
    .byte   0                       @ 0xBC: versão
    .byte   0                       @ 0xBD: checksum (preenchido pelo build)
    .byte   0, 0                    @ 0xBE: reservado
entry:
    mov     r0, #0x1F               @ modo System, IRQ/FIQ desligados no CPSR
    msr     cpsr_c, r0
    ldr     sp, =0x03007F00
    bl      main
1:  b       1b
