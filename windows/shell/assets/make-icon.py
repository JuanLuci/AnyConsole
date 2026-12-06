# SPDX-License-Identifier: MIT
# Gera o anyconsole.ico e o anyconsole-64.rgba provisórios (cores da paleta Grafite, sem a cor de
# destaque do produto, que ainda não foi escolhida). Só a biblioteca padrão do
# Python: desenha com supersampling, grava PNGs e junta num .ico.
#
#   python windows/shell/assets/make-icon.py
import os
import struct
import zlib

BG = (0x17, 0x1A, 0x20)
FG = (0xEE, 0xF0, 0xF4)
SIZES = [16, 24, 32, 48, 64, 128, 256]
SS = 4  # amostras por eixo


def inside(x, y):
    """Forma em coordenadas 0..1: (dentro do fundo, dentro do desenho)."""
    # Quadrado de cantos arredondados.
    r = 0.22
    cx = min(max(x, r), 1 - r)
    cy = min(max(y, r), 1 - r)
    bg = (x - cx) ** 2 + (y - cy) ** 2 <= r * r
    if not bg:
        return False, False
    # Direcional em cruz à esquerda.
    dx, dy, arm, half = 0.33, 0.5, 0.17, 0.055
    cross = (abs(x - dx) <= arm and abs(y - dy) <= half) or (abs(x - dx) <= half and abs(y - dy) <= arm)
    # Dois botões à direita, na diagonal.
    b1 = (x - 0.63) ** 2 + (y - 0.56) ** 2 <= 0.075 ** 2
    b2 = (x - 0.76) ** 2 + (y - 0.43) ** 2 <= 0.075 ** 2
    return True, cross or b1 or b2


def render(size):
    rows = []
    for py in range(size):
        row = bytearray([0])  # filtro PNG: nenhum
        for px in range(size):
            cover = fg = 0
            for sy in range(SS):
                for sx in range(SS):
                    x = (px + (sx + 0.5) / SS) / size
                    y = (py + (sy + 0.5) / SS) / size
                    b, f = inside(x, y)
                    cover += b
                    fg += f
            n = SS * SS
            a = cover / n
            t = fg / cover if cover else 0
            rgb = [round(BG[i] + (FG[i] - BG[i]) * t) for i in range(3)]
            row += bytes(rgb + [round(a * 255)])
        rows.append(bytes(row))
    raw = b"".join(rows)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def rgba(size):
    """Os pixels de render(size) sem o PNG em volta."""
    png = render(size)
    # IDAT é o segundo chunk: 8 de assinatura + 25 do IHDR.
    n = struct.unpack(">I", png[33:37])[0]
    raw = zlib.decompress(png[41:41 + n])
    stride = size * 4 + 1
    return b"".join(raw[i * stride + 1:(i + 1) * stride] for i in range(size))


def main():
    images = [render(s) for s in SIZES]
    out = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    offset = 6 + 16 * len(images)
    for s, png in zip(SIZES, images):
        out += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(png), offset)
        offset += len(png)
    for png in images:
        out += png
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "anyconsole.ico")
    with open(path, "wb") as f:
        f.write(out)
    # Ícone da janela (o shell carrega com include_bytes): 64x64 RGBA cru.
    with open(os.path.join(os.path.dirname(path), "anyconsole-64.rgba"), "wb") as f:
        f.write(rgba(64))
    print(path, len(out), "bytes")


main()
