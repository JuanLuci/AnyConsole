# SPDX-License-Identifier: MIT
# Assembles a minimal Atari 2600 ROM (anyconsole-input.a26, 4 KB) that paints
# the background with a color encoding joystick 1. Used to check input
# without a screen, by reading a pixel of a frame saved by the headless.
#
# COLUBK = hue in bits 7..4 (Right $80, Left $40, Down $20,
# Up $10, straight from inverted SWCHA) and luminance $E with the button
# pressed or $4 without it. Nothing pressed: $04 (gray). Colors in Stella's
# NTSC palette.
#
# 262-line kernel (3 of VSYNC, 37 of VBLANK, 192 visible, 30 of
# overscan), hand-assembled (6502), no assembler.
$ErrorActionPreference = "Stop"
$out = Join-Path $PSScriptRoot "build"
New-Item -ItemType Directory -Force $out | Out-Null
$rom = New-Object byte[] 0x1000   # 4 KB at $F000

$code = @(
    0x78,                   # F000  sei
    0xD8,                   # F001  cld
    0xA2, 0xFF,             # F002  ldx #$FF
    0x9A,                   # F004  txs
    0xA9, 0x00,             # F005  lda #0
    0x95, 0x00,             # F007  sta $00,x        clears TIA and RAM
    0xCA,                   # F009  dex
    0xD0, 0xFB,             # F00A  bne $F007
    # frame (F00C)
    0xA9, 0x02,             # F00C  lda #2
    0x85, 0x00,             # F00E  sta VSYNC
    0x85, 0x02,             # F010  sta WSYNC
    0x85, 0x02,             # F012  sta WSYNC
    0x85, 0x02,             # F014  sta WSYNC
    0xA9, 0x00,             # F016  lda #0
    0x85, 0x00,             # F018  sta VSYNC
    0xA9, 0x02,             # F01A  lda #2
    0x85, 0x01,             # F01C  sta VBLANK
    0xAD, 0x80, 0x02,       # F01E  lda SWCHA        joystick, 0 = pressed
    0x49, 0xFF,             # F021  eor #$FF
    0x29, 0xF0,             # F023  and #$F0         player 1 only
    0xA6, 0x0C,             # F025  ldx INPT4        bit 7 = 0 with the button pressed
    0x30, 0x02,             # F027  bmi $F02B
    0x09, 0x0E,             # F029  ora #$0E
    0x09, 0x04,             # F02B  ora #$04
    0x85, 0x09,             # F02D  sta COLUBK
    0xA2, 0x25,             # F02F  ldx #37
    0x85, 0x02,             # F031  sta WSYNC
    0xCA,                   # F033  dex
    0xD0, 0xFB,             # F034  bne $F031
    0xA9, 0x00,             # F036  lda #0
    0x85, 0x01,             # F038  sta VBLANK
    0xA2, 0xC0,             # F03A  ldx #192
    0x85, 0x02,             # F03C  sta WSYNC
    0xCA,                   # F03E  dex
    0xD0, 0xFB,             # F03F  bne $F03C
    0xA9, 0x02,             # F041  lda #2
    0x85, 0x01,             # F043  sta VBLANK
    0xA2, 0x1E,             # F045  ldx #30
    0x85, 0x02,             # F047  sta WSYNC
    0xCA,                   # F049  dex
    0xD0, 0xFB,             # F04A  bne $F047
    0x4C, 0x0C, 0xF0        # F04C  jmp $F00C
)
for ($i = 0; $i -lt $code.Count; $i++) { $rom[$i] = [byte]$code[$i] }
# Reset and IRQ/BRK vectors: $F000.
$rom[0xFFC] = 0x00; $rom[0xFFD] = 0xF0
$rom[0xFFE] = 0x00; $rom[0xFFF] = 0xF0

$path = Join-Path $out "anyconsole-input.a26"
[IO.File]::WriteAllBytes($path, $rom)
Get-Item $path | Select-Object FullName, Length
