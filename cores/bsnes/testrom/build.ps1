# SPDX-License-Identifier: MIT
# Assembles a minimal SNES ROM (anyconsole-input.sfc) that shows the buttons of
# controller 1 as 12 horizontal bands of 18 lines: white if the button is
# pressed, black if not. Used to check input without a screen, by reading the
# frames saved by the headless (tools\headless\snes-input.ps1).
#
# Band order, top to bottom (bits 15..4 of $4218/$4219):
#   B, Y, Select, Start, Up, Down, Left, Right, A, X, L, R
#
# Only white and black because bsnes passes the color through a gamma curve
# (colorEmulation, with no option in the libretro core); the extremes don't change.
#
# How it works: on each vblank, after the automatic controller read, the
# program builds an HDMA table at $0000 (mode 3 on $2121/$2122: every 18
# lines it changes palette color 0, the background). Hand-assembled (65816),
# no assembler.
$ErrorActionPreference = "Stop"
$out = Join-Path $PSScriptRoot "build"
New-Item -ItemType Directory -Force $out | Out-Null
$rom = New-Object byte[] 0x8000   # 32 KB, LoROM: the whole file shows up at $00:8000

$code = @(
    0x78,                   # 8000  sei
    0x18, 0xFB,             # 8001  clc / xce        native mode
    0xE2, 0x30,             # 8003  sep #$30         8-bit A, X, Y
    0xA9, 0x8F,             # 8005  lda #$8F
    0x8D, 0x00, 0x21,       # 8007  sta $2100        screen off while configuring
    0x9C, 0x2C, 0x21,       # 800A  stz $212C        no layers: only the background color
    0x9C, 0x30, 0x21,       # 800D  stz $2130
    0x9C, 0x31, 0x21,       # 8010  stz $2131        no color math
    0xA9, 0x03,             # 8013  lda #$03
    0x8D, 0x00, 0x43,       # 8015  sta $4300        HDMA 0: mode 3 (p, p, p+1, p+1), direct
    0xA9, 0x21,             # 8018  lda #$21
    0x8D, 0x01, 0x43,       # 801A  sta $4301        destination $2121 (and $2122)
    0x9C, 0x02, 0x43,       # 801D  stz $4302
    0x9C, 0x03, 0x43,       # 8020  stz $4303
    0x9C, 0x04, 0x43,       # 8023  stz $4304        table at $00:0000
    0x64, 0x00,             # 8026  stz $00          empty table on the first frame
    0xA9, 0x01,             # 8028  lda #$01
    0x8D, 0x00, 0x42,       # 802A  sta $4200        automatic controller read, no NMI
    0x8D, 0x0C, 0x42,       # 802D  sta $420C        enables HDMA 0
    0xA9, 0x0F,             # 8030  lda #$0F
    0x8D, 0x00, 0x21,       # 8032  sta $2100        screen on, full brightness
    # loop (8035): wait for vblank
    0xAD, 0x12, 0x42,       # 8035  lda $4212
    0x10, 0xFB,             # 8038  bpl $8035
    # wait for the automatic read to finish
    0xAD, 0x12, 0x42,       # 803A  lda $4212
    0x29, 0x01,             # 803D  and #$01
    0xD0, 0xF9,             # 803F  bne $803A
    0xC2, 0x20,             # 8041  rep #$20
    0xAD, 0x18, 0x42,       # 8043  lda $4218        16 bits: B Y Sel St Up Dn Lf Rt A X L R 0 0 0 0
    0x85, 0x40,             # 8046  sta $40
    0xE2, 0x20,             # 8048  sep #$20
    0xA2, 0x00,             # 804A  ldx #$00
    0xA0, 0x0C,             # 804C  ldy #12
    # band (804E): 18 lines, color 0 = white or black
    0xA9, 0x12,             # 804E  lda #18
    0x95, 0x00,             # 8050  sta $00,x        lines
    0x74, 0x01,             # 8052  stz $01,x        $2121 = 0
    0x74, 0x02,             # 8054  stz $02,x        $2121 = 0
    0xC2, 0x20,             # 8056  rep #$20
    0x06, 0x40,             # 8058  asl $40          next button into carry
    0xE2, 0x20,             # 805A  sep #$20
    0xA9, 0x00,             # 805C  lda #$00
    0x90, 0x02,             # 805E  bcc $8062
    0xA9, 0xFF,             # 8060  lda #$FF
    0x95, 0x03,             # 8062  sta $03,x        $2122 = low byte
    0x29, 0x7F,             # 8064  and #$7F
    0x95, 0x04,             # 8066  sta $04,x        $2122 = high byte
    0xE8, 0xE8, 0xE8, 0xE8, 0xE8, # 8068  inx x5
    0x88,                   # 806D  dey
    0xD0, 0xDE,             # 806E  bne $804E
    0x74, 0x00,             # 8070  stz $00,x        end of table
    # wait for vblank to end so it doesn't repeat in the same frame
    0xAD, 0x12, 0x42,       # 8072  lda $4212
    0x30, 0xFB,             # 8075  bmi $8072
    0x80, 0xBC,             # 8077  bra $8035
    0x40                    # 8079  rti              interrupts (none enabled)
)
for ($i = 0; $i -lt $code.Count; $i++) { $rom[$i] = [byte]$code[$i] }

# Internal header at $7FC0 (LoROM).
$title = [Text.Encoding]::ASCII.GetBytes("ANYCONSOLE INPUT TEST")   # 21 characters
[Array]::Copy($title, 0, $rom, 0x7FC0, 21)
$rom[0x7FD5] = 0x20   # LoROM, normal speed
$rom[0x7FD6] = 0x00   # ROM only
$rom[0x7FD7] = 0x05   # 32 KB
$rom[0x7FD8] = 0x00   # no SRAM
$rom[0x7FD9] = 0x01   # North America (60 Hz)
$rom[0x7FDA] = 0x00
$rom[0x7FDB] = 0x00

# Vectors: all at the rti at $8079, except the emulation-mode reset.
foreach ($v in 0x7FE4, 0x7FE6, 0x7FE8, 0x7FEA, 0x7FEE, 0x7FF4, 0x7FF8, 0x7FFA, 0x7FFE) {
    $rom[$v] = 0x79; $rom[$v + 1] = 0x80
}
$rom[0x7FFC] = 0x00; $rom[0x7FFD] = 0x80

# Checksum: sum of the bytes with the field zeroed and the complement at FFFF.
$rom[0x7FDC] = 0xFF; $rom[0x7FDD] = 0xFF; $rom[0x7FDE] = 0; $rom[0x7FDF] = 0
$sum = 0
foreach ($b in $rom) { $sum += $b }
$sum = $sum -band 0xFFFF
$inv = $sum -bxor 0xFFFF
$rom[0x7FDC] = [byte]($inv -band 0xFF); $rom[0x7FDD] = [byte]($inv -shr 8)
$rom[0x7FDE] = [byte]($sum -band 0xFF); $rom[0x7FDF] = [byte]($sum -shr 8)

$path = Join-Path $out "anyconsole-input.sfc"
[IO.File]::WriteAllBytes($path, $rom)
Get-Item $path | Select-Object FullName, Length
