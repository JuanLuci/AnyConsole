# SPDX-License-Identifier: MIT
# Monta uma ROM de Master System mínima (anyconsole-input.sms) que pinta a
# tela com uma cor que codifica os botões do controle 1. Serve pra conferir
# o input sem tela, lendo o pixel de um frame salvo pelo headless.
#
# A cor 0 da paleta (CRAM, --BBGGRR) recebe a porta $DC invertida a cada
# quadro: R = Cima (bit 0) e Baixo (bit 1), G = Esquerda e Direita,
# B = Botão 1 e Botão 2. Cada canal tem 2 bits (0, 85, 170 ou 255).
#   nada: preto          Cima: R=85      Botão 1: B=85
#   Botão 1 + Direita: G=170 B=85
#
# Montada à mão (Z80), sem assembler.
$ErrorActionPreference = "Stop"
$out = Join-Path $PSScriptRoot "build"
New-Item -ItemType Directory -Force $out | Out-Null
$rom = New-Object byte[] 0x8000   # 32 KB, sem mapper

$code = @(
    0xF3,                   # 0000  di
    0xED, 0x56,             # 0001  im 1
    0x31, 0xF0, 0xDF,       # 0003  ld sp,$DFF0
    0x21, 0x26, 0x00,       # 0006  ld hl,regs
    0x06, 0x16,             # 0009  ld b,22
    0x0E, 0xBF,             # 000B  ld c,$BF
    0xED, 0xB3,             # 000D  otir             registradores do VDP
    # laço (000F): espera o vblank (bit 7 do status, mesmo sem interrupção)
    0xDB, 0xBF,             # 000F  in a,($BF)
    0x07,                   # 0011  rlca
    0x30, 0xFB,             # 0012  jr nc,$000F
    0xDB, 0xDC,             # 0014  in a,($DC)       controle 1, 0 = apertado
    0x2F,                   # 0016  cpl
    0xE6, 0x3F,             # 0017  and $3F
    0x47,                   # 0019  ld b,a
    0xAF,                   # 001A  xor a
    0xD3, 0xBF,             # 001B  out ($BF),a
    0x3E, 0xC0,             # 001D  ld a,$C0
    0xD3, 0xBF,             # 001F  out ($BF),a      endereço: CRAM 0
    0x78,                   # 0021  ld a,b
    0xD3, 0xBE,             # 0022  out ($BE),a
    0x18, 0xE9,             # 0024  jr $000F
    # regs (0026): valor, $80 | registrador
    0x04, 0x80,             # modo 4
    0xC0, 0x81,             # tela ligada, sem interrupção
    0xFF, 0x82,             # tabela de nomes em $3800
    0xFF, 0x83,
    0xFF, 0x84,
    0xFF, 0x85,             # sprites em $3F00
    0xFB, 0x86,
    0x00, 0x87,             # borda: cor 16
    0x00, 0x88,
    0x00, 0x89,
    0xFF, 0x8A
)
for ($i = 0; $i -lt $code.Count; $i++) { $rom[$i] = [byte]$code[$i] }
$rom[0x66] = 0xED; $rom[0x67] = 0x45   # NMI (botão Pause): retn

# Cabeçalho em $7FF0: "TMR SEGA", checksum de $0000-$7FEF, Master System
# exportação, 32 KB.
$tmr = [Text.Encoding]::ASCII.GetBytes("TMR SEGA")
[Array]::Copy($tmr, 0, $rom, 0x7FF0, 8)
$sum = 0
for ($i = 0; $i -lt 0x7FF0; $i++) { $sum += $rom[$i] }
$rom[0x7FFA] = [byte]($sum -band 0xFF); $rom[0x7FFB] = [byte](($sum -shr 8) -band 0xFF)
$rom[0x7FFF] = 0x4C

$path = Join-Path $out "anyconsole-input.sms"
[IO.File]::WriteAllBytes($path, $rom)
Get-Item $path | Select-Object FullName, Length
