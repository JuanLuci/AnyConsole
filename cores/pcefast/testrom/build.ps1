# SPDX-License-Identifier: MIT
# Monta uma ROM de PC Engine mínima (anyconsole-input.pce, 8 KB) que pinta a
# tela com uma cor que codifica os botões do controle 1. Serve pra conferir o
# input sem tela, lendo o pixel de um frame salvo pelo headless.
#
# A cor 0 do VCE (e a $100, da borda) recebe o controle invertido, 8 bits:
#   azul  (bits 0-2) = I, II, Select
#   vermelho (3-5)   = Run, Cima, Direita
#   verde (6-7)      = Baixo, Esquerda
# Cada canal tem 3 bits (0 a 7 → 0 a 255).
#
# Montada à mão (HuC6280), sem assembler. No reset o MPR7 aponta pro banco 0,
# então o código fica no começo do arquivo, em $E000.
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
    0x53, 0x01,             # E008  tam #$01         MPR0 = página de I/O em $0000
    0xA9, 0xF8,             # E00A  lda #$F8
    0x53, 0x02,             # E00C  tam #$02         MPR1 = RAM em $2000 (página zero e pilha)
    # VDC: st0 registrador, st1/st2 valor. 256x224, sem fundo nem sprites.
    0x03, 0x05, 0x13, 0x00, 0x23, 0x00,   # CR  = 0
    0x03, 0x09, 0x13, 0x00, 0x23, 0x00,   # MWR = 0
    0x03, 0x0A, 0x13, 0x02, 0x23, 0x02,   # HSR
    0x03, 0x0B, 0x13, 0x1F, 0x23, 0x03,   # HDR: 256 pontos
    0x03, 0x0C, 0x13, 0x02, 0x23, 0x0F,   # VPR
    0x03, 0x0D, 0x13, 0xEF, 0x23, 0x00,   # VDW
    0x03, 0x0E, 0x13, 0x04, 0x23, 0x00,   # VCR
    0x9C, 0x00, 0x04,       # E038  stz $0400        VCE: relógio de 5 MHz
    # laço (E03B): lê o controle
    0xA9, 0x01,             # E03B  lda #$01
    0x8D, 0x00, 0x10,       # E03D  sta $1000        SEL=1
    0xA9, 0x03,             # E040  lda #$03
    0x8D, 0x00, 0x10,       # E042  sta $1000        CLR=1: volta pro controle 1
    0xA9, 0x01,             # E045  lda #$01
    0x8D, 0x00, 0x10,       # E047  sta $1000
    0xEA, 0xEA,             # E04A  nop / nop
    0xAD, 0x00, 0x10,       # E04C  lda $1000        direcional: Cima, Direita, Baixo, Esquerda
    0x29, 0x0F,             # E04F  and #$0F
    0x0A, 0x0A, 0x0A, 0x0A, # E051  asl x4
    0x85, 0x20,             # E055  sta $20
    0x9C, 0x00, 0x10,       # E057  stz $1000        SEL=0
    0xEA, 0xEA,             # E05A  nop / nop
    0xAD, 0x00, 0x10,       # E05C  lda $1000        botões: I, II, Select, Run
    0x29, 0x0F,             # E05F  and #$0F
    0x05, 0x20,             # E061  ora $20
    0x49, 0xFF,             # E063  eor #$FF         1 = apertado
    0x85, 0x21,             # E065  sta $21
    0x9C, 0x02, 0x04,       # E067  stz $0402
    0x9C, 0x03, 0x04,       # E06A  stz $0403        VCE: cor 0
    0x8D, 0x04, 0x04,       # E06D  sta $0404
    0x9C, 0x05, 0x04,       # E070  stz $0405
    0x9C, 0x02, 0x04,       # E073  stz $0402
    0xA9, 0x01,             # E076  lda #$01
    0x8D, 0x03, 0x04,       # E078  sta $0403        VCE: cor $100 (borda)
    0xA5, 0x21,             # E07B  lda $21
    0x8D, 0x04, 0x04,       # E07D  sta $0404
    0x9C, 0x05, 0x04,       # E080  stz $0405
    0x80, 0xB6,             # E083  bra $E03B
    0x40                    # E085  rti              interrupções (nenhuma ligada)
)
for ($i = 0; $i -lt $code.Count; $i++) { $rom[$i] = [byte]$code[$i] }
# Vetores em $FFF6-$FFFF: tudo no rti, menos o reset.
foreach ($v in 0x1FF6, 0x1FF8, 0x1FFA, 0x1FFC) { $rom[$v] = 0x85; $rom[$v + 1] = 0xE0 }
$rom[0x1FFE] = 0x00; $rom[0x1FFF] = 0xE0

$path = Join-Path $out "anyconsole-input.pce"
[IO.File]::WriteAllBytes($path, $rom)
Get-Item $path | Select-Object FullName, Length
