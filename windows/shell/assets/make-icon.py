# SPDX-License-Identifier: MIT
# Generates the provisional anyconsole.ico and anyconsole-64.rgba (Grafite palette colors, without
# the product's accent color, which hasn't been chosen yet). Only the Python
# standard library: draws with supersampling, writes PNGs and packs them into an .ico.
#
#   python windows/shell/assets/make-icon.py
import os
import struct
import zlib

BG = (0x17, 0x1A, 0x20)
FG = (0xEE, 0xF0, 0xF4)
SIZES = [16, 24, 32, 48, 64, 128, 256]
SS = 4  # samples per axis


def inside(x, y):
    """Shape in 0..1 coordinates: (inside the background, inside the drawing)."""
    # Square with rounded corners.
    r = 0.22
    cx = min(max(x, r), 1 - r)
    cy = min(max(y, r), 1 - r)
    bg = (x - cx) ** 2 + (y - cy) ** 2 <= r * r
    if not bg:
        return False, False
    # Cross-shaped d-pad on the left.
    dx, dy, arm, half = 0.33, 0.5, 0.17, 0.055
    cross = (abs(x - dx) <= arm and abs(y - dy) <= half) or (abs(x - dx) <= half and abs(y - dy) <= arm)
    # Two buttons on the right, diagonally.
    b1 = (x - 0.63) ** 2 + (y - 0.56) ** 2 <= 0.075 ** 2
    b2 = (x - 0.76) ** 2 + (y - 0.43) ** 2 <= 0.075 ** 2
    return True, cross or b1 or b2


def render(size):
    rows = []
    for py in range(size):
        row = bytearray([0])  # PNG filter: none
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
    """The pixels of render(size) without the PNG around them."""
    png = render(size)
    # IDAT is the second chunk: 8 of signature + 25 of IHDR.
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
    # Window icon (the shell loads it with include_bytes): raw 64x64 RGBA.
    with open(os.path.join(os.path.dirname(path), "anyconsole-64.rgba"), "wb") as f:
        f.write(rgba(64))
    print(path, len(out), "bytes")


main()
