# SPDX-License-Identifier: MIT
# Assembles a minimal PC Engine ROM (anyconsole-input.pce, 8 KB) that paints
# the screen with a color encoding the buttons of controller 1. Used to check
# input without a screen, by reading a pixel of a frame saved by the headless.
#
# VCE color 0 (and $100, the border) gets the inverted controller, 8 bits:
#   blue  (bits 0-2) = I, II, Select
#   red   (3-5)      = Run, Up, Right
#   green (6-7)      = Down, Left
# Each channel has 3 bits (0 to 7 → 0 to 255).
#
# Hand-assembled (HuC6280), no assembler. On reset MPR7 points to bank 0,
# so the code sits at the start of the file, at $E000.
$ErrorActionPreference = "Stop"
$out = Join-Path $PSScriptRoot "build"
New-Item -ItemType Directory -Force $out | Out-Null
$rom = New-Object byte[] 0x2000

$code = @(
    0x78,                   # E000  sei
    0xD4,                   # E001  csh              7,16 MHz
    0xD8,                   # E002  cld
    0xA2, 0xFF,             # E003  ldx #$FF
    0x9A,                   # E005  txs
    0xA9, 0xFF,             # E006  lda #$FF
    0x53, 0x01,             # E008  tam #$01         MPR0 = I/O page at $0000
    0xA9, 0xF8,             # E00A  lda #$F8
    0x53, 0x02,             # E00C  tam #$02         MPR1 = RAM at $2000 (zero page and stack)
    # VDC: st0 register, st1/st2 value. 256x224, no background or sprites.
    0x03, 0x05, 0x13, 0x00, 0x23, 0x00,   # CR  = 0
    0x03, 0x09, 0x13, 0x00, 0x23, 0x00,   # MWR = 0
    0x03, 0x0A, 0x13, 0x02, 0x23, 0x02,   # HSR
    0x03, 0x0B, 0x13, 0x1F, 0x23, 0x03,   # HDR: 256 pixels
    0x03, 0x0C, 0x13, 0x02, 0x23, 0x0F,   # VPR
    0x03, 0x0D, 0x13, 0xEF, 0x23, 0x00,   # VDW
    0x03, 0x0E, 0x13, 0x04, 0x23, 0x00,   # VCR
    0x9C, 0x00, 0x04,       # E038  stz $0400        VCE: 5 MHz clock
    # loop (E03B): read the controller
    0xA9, 0x01,             # E03B  lda #$01
    0x8D, 0x00, 0x10,       # E03D  sta $1000        SEL=1
    0xA9, 0x03,             # E040  lda #$03
    0x8D, 0x00, 0x10,       # E042  sta $1000        CLR=1: back to controller 1
    0xA9, 0x01,             # E045  lda #$01
    0x8D, 0x00, 0x10,       # E047  sta $1000
    0xEA, 0xEA,             # E04A  nop / nop
    0xAD, 0x00, 0x10,       # E04C  lda $1000        D-pad: Up, Right, Down, Left
    0x29, 0x0F,             # E04F  and #$0F
    0x0A, 0x0A, 0x0A, 0x0A, # E051  asl x4
    0x85, 0x20,             # E055  sta $20
    0x9C, 0x00, 0x10,       # E057  stz $1000        SEL=0
    0xEA, 0xEA,             # E05A  nop / nop
    0xAD, 0x00, 0x10,       # E05C  lda $1000        buttons: I, II, Select, Run
    0x29, 0x0F,             # E05F  and #$0F
    0x05, 0x20,             # E061  ora $20
    0x49, 0xFF,             # E063  eor #$FF         1 = pressed
    0x85, 0x21,             # E065  sta $21
    0x9C, 0x02, 0x04,       # E067  stz $0402
    0x9C, 0x03, 0x04,       # E06A  stz $0403        VCE: color 0
    0x8D, 0x04, 0x04,       # E06D  sta $0404
    0x9C, 0x05, 0x04,       # E070  stz $0405
    0x9C, 0x02, 0x04,       # E073  stz $0402
    0xA9, 0x01,             # E076  lda #$01
    0x8D, 0x03, 0x04,       # E078  sta $0403        VCE: color $100 (border)
    0xA5, 0x21,             # E07B  lda $21
    0x8D, 0x04, 0x04,       # E07D  sta $0404
    0x9C, 0x05, 0x04,       # E080  stz $0405
    0x80, 0xB6,             # E083  bra $E03B
    0x40                    # E085  rti              interrupts (none enabled)
)
for ($i = 0; $i -lt $code.Count; $i++) { $rom[$i] = [byte]$code[$i] }
# Vectors at $FFF6-$FFFF: all at the rti, except reset.
foreach ($v in 0x1FF6, 0x1FF8, 0x1FFA, 0x1FFC) { $rom[$v] = 0x85; $rom[$v + 1] = 0xE0 }
$rom[0x1FFE] = 0x00; $rom[0x1FFF] = 0xE0

$path = Join-Path $out "anyconsole-input.pce"
[IO.File]::WriteAllBytes($path, $rom)
Get-Item $path | Select-Object FullName, Length
