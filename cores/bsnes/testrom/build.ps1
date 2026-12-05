# SPDX-License-Identifier: MIT
# Monta uma ROM de SNES mínima (anyconsole-input.sfc) que mostra os botões do
# controle 1 em 12 faixas horizontais de 18 linhas: branca se o botão está
# apertado, preta se não. Serve pra conferir o input sem tela, lendo os
# frames salvos pelo headless (tools\headless\snes-input.ps1).
#
# Ordem das faixas, de cima pra baixo (bits 15..4 de $4218/$4219):
#   B, Y, Select, Start, Cima, Baixo, Esquerda, Direita, A, X, L, R
#
# Só branco e preto porque o bsnes passa a cor por uma curva de gama
# (colorEmulation, sem opção no core libretro); os extremos não mudam.
#
# Como funciona: a cada vblank, depois da leitura automática do controle,
# o programa monta em $0000 uma tabela de HDMA (modo 3 em $2121/$2122: a
# cada 18 linhas troca a cor 0 da paleta, o fundo). Montada à mão (65816),
# sem assembler.
$ErrorActionPreference = "Stop"
$out = Join-Path $PSScriptRoot "build"
New-Item -ItemType Directory -Force $out | Out-Null
$rom = New-Object byte[] 0x8000   # 32 KB, LoROM: o arquivo inteiro aparece em $00:8000

$code = @(
    0x78,                   # 8000  sei
    0x18, 0xFB,             # 8001  clc / xce        modo nativo
    0xE2, 0x30,             # 8003  sep #$30         A, X, Y de 8 bits
    0xA9, 0x8F,             # 8005  lda #$8F
    0x8D, 0x00, 0x21,       # 8007  sta $2100        tela apagada enquanto configura
    0x9C, 0x2C, 0x21,       # 800A  stz $212C        nenhuma camada: só a cor de fundo
    0x9C, 0x30, 0x21,       # 800D  stz $2130
    0x9C, 0x31, 0x21,       # 8010  stz $2131        sem color math
    0xA9, 0x03,             # 8013  lda #$03
    0x8D, 0x00, 0x43,       # 8015  sta $4300        HDMA 0: modo 3 (p, p, p+1, p+1), direto
    0xA9, 0x21,             # 8018  lda #$21
    0x8D, 0x01, 0x43,       # 801A  sta $4301        destino $2121 (e $2122)
    0x9C, 0x02, 0x43,       # 801D  stz $4302
    0x9C, 0x03, 0x43,       # 8020  stz $4303
    0x9C, 0x04, 0x43,       # 8023  stz $4304        tabela em $00:0000
    0x64, 0x00,             # 8026  stz $00          tabela vazia no primeiro quadro
    0xA9, 0x01,             # 8028  lda #$01
    0x8D, 0x00, 0x42,       # 802A  sta $4200        leitura automática do controle, sem NMI
    0x8D, 0x0C, 0x42,       # 802D  sta $420C        liga o HDMA 0
    0xA9, 0x0F,             # 8030  lda #$0F
    0x8D, 0x00, 0x21,       # 8032  sta $2100        tela acesa, brilho máximo
    # laço (8035): espera o vblank
    0xAD, 0x12, 0x42,       # 8035  lda $4212
    0x10, 0xFB,             # 8038  bpl $8035
    # espera a leitura automática terminar
    0xAD, 0x12, 0x42,       # 803A  lda $4212
    0x29, 0x01,             # 803D  and #$01
    0xD0, 0xF9,             # 803F  bne $803A
    0xC2, 0x20,             # 8041  rep #$20
    0xAD, 0x18, 0x42,       # 8043  lda $4218        16 bits: B Y Sel St Ci Ba Es Di A X L R 0 0 0 0
    0x85, 0x40,             # 8046  sta $40
    0xE2, 0x20,             # 8048  sep #$20
    0xA2, 0x00,             # 804A  ldx #$00
    0xA0, 0x0C,             # 804C  ldy #12
    # faixa (804E): 18 linhas, cor 0 = branco ou preto
    0xA9, 0x12,             # 804E  lda #18
    0x95, 0x00,             # 8050  sta $00,x        linhas
    0x74, 0x01,             # 8052  stz $01,x        $2121 = 0
    0x74, 0x02,             # 8054  stz $02,x        $2121 = 0
    0xC2, 0x20,             # 8056  rep #$20
    0x06, 0x40,             # 8058  asl $40          próximo botão no carry
    0xE2, 0x20,             # 805A  sep #$20
    0xA9, 0x00,             # 805C  lda #$00
    0x90, 0x02,             # 805E  bcc $8062
    0xA9, 0xFF,             # 8060  lda #$FF
    0x95, 0x03,             # 8062  sta $03,x        $2122 = byte baixo
    0x29, 0x7F,             # 8064  and #$7F
    0x95, 0x04,             # 8066  sta $04,x        $2122 = byte alto
    0xE8, 0xE8, 0xE8, 0xE8, 0xE8, # 8068  inx x5
    0x88,                   # 806D  dey
    0xD0, 0xDE,             # 806E  bne $804E
    0x74, 0x00,             # 8070  stz $00,x        fim da tabela
    # espera o vblank acabar pra não repetir no mesmo quadro
    0xAD, 0x12, 0x42,       # 8072  lda $4212
    0x30, 0xFB,             # 8075  bmi $8072
    0x80, 0xBC,             # 8077  bra $8035
    0x40                    # 8079  rti              interrupções (nenhuma ligada)
)
for ($i = 0; $i -lt $code.Count; $i++) { $rom[$i] = [byte]$code[$i] }

# Cabeçalho interno em $7FC0 (LoROM).
$title = [Text.Encoding]::ASCII.GetBytes("ANYCONSOLE INPUT TEST")   # 21 caracteres
[Array]::Copy($title, 0, $rom, 0x7FC0, 21)
$rom[0x7FD5] = 0x20   # LoROM, velocidade normal
$rom[0x7FD6] = 0x00   # só ROM
$rom[0x7FD7] = 0x05   # 32 KB
$rom[0x7FD8] = 0x00   # sem SRAM
$rom[0x7FD9] = 0x01   # América do Norte (60 Hz)
$rom[0x7FDA] = 0x00
$rom[0x7FDB] = 0x00

# Vetores: tudo no rti em $8079, menos o reset do modo emulação.
foreach ($v in 0x7FE4, 0x7FE6, 0x7FE8, 0x7FEA, 0x7FEE, 0x7FF4, 0x7FF8, 0x7FFA, 0x7FFE) {
    $rom[$v] = 0x79; $rom[$v + 1] = 0x80
}
$rom[0x7FFC] = 0x00; $rom[0x7FFD] = 0x80

# Checksum: soma dos bytes com o campo zerado e o complemento em FFFF.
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
