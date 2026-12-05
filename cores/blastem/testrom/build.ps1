# SPDX-License-Identifier: MIT
# Monta uma ROM de Mega Drive mínima (anyconsole-input.md, 64 KB) que pinta a
# tela com uma cor que codifica os botões do controle 1. Serve pra conferir o
# input sem tela, lendo o pixel de um frame salvo pelo headless.
#
# A cor 0 da CRAM (o fundo) recebe o controle de 3 botões invertido:
#   vermelho = Cima, Baixo, Esquerda
#   verde    = Direita, B, C
#   azul     = A, Start
# Cada canal tem 3 bits (o BlastEm converte pros níveis do DAC do console).
#
# Montada à mão (68000), sem assembler. Escreve "SEGA" no TMSS nos modelos
# que têm.
$ErrorActionPreference = "Stop"
$out = Join-Path $PSScriptRoot "build"
New-Item -ItemType Directory -Force $out | Out-Null
$rom = New-Object byte[] 0x10000

function Put-Words([int]$at, [int[]]$words) {
    foreach ($w in $words) {
        $rom[$at] = [byte](($w -shr 8) -band 0xFF); $rom[$at + 1] = [byte]($w -band 0xFF); $at += 2
    }
}
function Put-Long([int]$at, [long]$v) { Put-Words $at @([int](($v -shr 16) -band 0xFFFF), [int]($v -band 0xFFFF)) }
function Put-Text([int]$at, [string]$s, [int]$len) {
    $b = [Text.Encoding]::ASCII.GetBytes($s.PadRight($len).Substring(0, $len))
    [Array]::Copy($b, 0, $rom, $at, $len)
}

# Vetores: pilha, reset em $200, o resto no rte em $29C.
Put-Long 0x000 0x00FFFE00
Put-Long 0x004 0x00000200
for ($v = 0x008; $v -lt 0x100; $v += 4) { Put-Long $v 0x0000029C }

# Cabeçalho.
Put-Text 0x100 "SEGA MEGA DRIVE" 16
Put-Text 0x110 "(C)ANYC 2026.DEC" 16
Put-Text 0x120 "ANYCONSOLE INPUT TEST" 48
Put-Text 0x150 "ANYCONSOLE INPUT TEST" 48
Put-Text 0x180 "GM 00000000-00" 14
Put-Text 0x190 "J" 16
Put-Long 0x1A0 0x00000000; Put-Long 0x1A4 0x0000FFFF
Put-Long 0x1A8 0x00FF0000; Put-Long 0x1AC 0x00FFFFFF
Put-Text 0x1B0 "" 64
Put-Text 0x1F0 "JUE" 16

Put-Words 0x200 @(
    0x46FC, 0x2700,                         # 200  move.w #$2700,sr        sem interrupções
    0x1039, 0x00A1, 0x0001,                 # 204  move.b $A10001,d0       versão do console
    0x0200, 0x000F,                         # 20A  andi.b #$0F,d0
    0x670A,                                 # 20E  beq.s $21A              sem TMSS
    0x23FC, 0x5345, 0x4741, 0x00A1, 0x4000, # 210  move.l #'SEGA',$A14000
    0x41F9, 0x00C0, 0x0004,                 # 21A  lea $C00004,a0          controle do VDP
    0x43F9, 0x00C0, 0x0000,                 # 220  lea $C00000,a1          dados do VDP
    0x30BC, 0x8004,                         # 226  reg 0 = $04
    0x30BC, 0x8144,                         # 22A  reg 1 = $44: modo 5, tela ligada
    0x30BC, 0x8700,                         # 22E  reg 7 = 0: fundo = cor 0
    0x30BC, 0x8C81,                         # 232  reg 12 = $81: 320 pontos
    0x30BC, 0x8F02,                         # 236  reg 15 = 2: incremento
    0x13FC, 0x0040, 0x00A1, 0x0009,         # 23A  move.b #$40,$A10009     TH do controle 1 como saída
    # laço (242)
    0x13FC, 0x0040, 0x00A1, 0x0003,         # 242  TH=1
    0x4E71, 0x4E71,                         # 24A  nop / nop
    0x1039, 0x00A1, 0x0003,                 # 24E  move.b $A10003,d0       C B Dir Esq Baixo Cima
    0x13FC, 0x0000, 0x00A1, 0x0003,         # 254  TH=0
    0x4E71, 0x4E71,                         # 25C  nop / nop
    0x1239, 0x00A1, 0x0003,                 # 260  move.b $A10003,d1       Start A
    0x4600,                                 # 266  not.b d0                1 = apertado
    0x4601,                                 # 268  not.b d1
    0x0240, 0x003F,                         # 26A  andi.w #$3F,d0
    0x0241, 0x0030,                         # 26E  andi.w #$30,d1
    0xE549,                                 # 272  lsl.w #2,d1
    0x8041,                                 # 274  or.w d1,d0              St A C B Dir Esq Baixo Cima
    0x3400,                                 # 276  move.w d0,d2
    0x0242, 0x0007,                         # 278  andi.w #7,d2
    0xE34A,                                 # 27C  lsl.w #1,d2             vermelho, bits 1-3
    0x3600,                                 # 27E  move.w d0,d3
    0x0243, 0x0038,                         # 280  andi.w #$38,d3
    0xE54B,                                 # 284  lsl.w #2,d3             verde, bits 5-7
    0x8443,                                 # 286  or.w d3,d2
    0x3600,                                 # 288  move.w d0,d3
    0x0243, 0x00C0,                         # 28A  andi.w #$C0,d3
    0xE74B,                                 # 28E  lsl.w #3,d3             azul, bits 9-10
    0x8443,                                 # 290  or.w d3,d2
    0x20BC, 0xC000, 0x0000,                 # 292  move.l #$C0000000,(a0)  CRAM, endereço 0
    0x3282,                                 # 298  move.w d2,(a1)
    0x60A6,                                 # 29A  bra.s $242
    0x4E73                                  # 29C  rte
)

# Checksum do cabeçalho: soma das words de $200 ao fim.
$sum = 0
for ($i = 0x200; $i -lt $rom.Length; $i += 2) { $sum = ($sum + ($rom[$i] -shl 8) + $rom[$i + 1]) -band 0xFFFF }
Put-Words 0x18E @($sum)

$path = Join-Path $out "anyconsole-input.md"
[IO.File]::WriteAllBytes($path, $rom)
Get-Item $path | Select-Object FullName, Length
