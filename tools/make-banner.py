"""AnyConsole README banner (docs/media/banner.svg).

Pixel art drawn on a 480x120 grid and written as an SVG of crisp rects, so the
title needs no font. Run from the repository root:

    python tools/make-banner.py docs/media/banner.svg [preview.png]

The PNG preview is optional and needs Pillow.
"""
import math
import random
import sys

W, H = 480, 120
random.seed(7)
px = [[None] * W for _ in range(H)]


def put(x, y, c):
    if 0 <= x < W and 0 <= y < H and c:
        px[y][x] = c


def get(x, y):
    return px[y][x] if 0 <= x < W and 0 <= y < H else None


def rect(x0, y0, x1, y1, c):
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            put(x, y, c)


def hexrgb(c):
    return tuple(int(c[i:i + 2], 16) for i in (1, 3, 5))


def mix(a, b, t):
    ra, rb = hexrgb(a), hexrgb(b)
    return "#%02X%02X%02X" % tuple(round(ra[i] + (rb[i] - ra[i]) * t) for i in range(3))


def line(x0, y0, x1, y1, c):
    n = max(abs(x1 - x0), abs(y1 - y0), 1)
    for i in range(n + 1):
        put(round(x0 + (x1 - x0) * i / n), round(y0 + (y1 - y0) * i / n), c)


def box(x0, y0, x1, y1, fill, light, shade, outline, round_=True):
    rect(x0, y0, x1, y1, outline)
    rect(x0 + 1, y0 + 1, x1 - 1, y1 - 1, fill)
    rect(x0 + 1, y0 + 1, x1 - 1, y0 + 1, light)
    rect(x0 + 1, y1 - 1, x1 - 1, y1 - 1, shade)
    rect(x1 - 1, y0 + 1, x1 - 1, y1 - 1, shade)
    if round_:
        for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
            px[y][x] = None


# ---------------------------------------------------------------- wall
WALL_TOP, WALL_BOT = "#0E1220", "#1B2236"
for y in range(0, 89):
    t = y / 88
    band = math.floor(t * 6) / 6
    nxt = min(band + 1 / 6, 1)
    frac = t * 6 - math.floor(t * 6)
    for x in range(W):
        use_next = frac > 0.75 and (x + y) % 2 == 0
        put(x, y, mix(WALL_TOP, WALL_BOT, nxt if use_next else band))

# TV glow on the wall
GX, GY = 426, 66
for y in range(0, 89):
    for x in range(300, W):
        d = math.hypot((x - GX) * 0.9, y - GY)
        t = max(0.0, 1 - d / 58) * 0.42
        if t > 0:
            # quantise to steps and dither between them
            q = t * 8
            lo = math.floor(q)
            k = lo + (1 if (q - lo) > (0.25 if (x + y) % 2 else 0.75) else 0)
            put(x, y, mix(px[y][x], "#3B4C7A", k / 8))

# a few stars of light dust over the title side
for _ in range(26):
    x, y = random.randrange(4, 250), random.randrange(3, 26)
    put(x, y, mix(px[y][x], "#AAB4D0", 0.35))

# ---------------------------------------------------------------- desk
for y in range(89, 106):
    for x in range(W):
        c = "#7A5638" if (y % 3) else "#82603F"
        put(x, y, c)
for _ in range(60):
    x, y, n = random.randrange(W), random.randrange(90, 106), random.randrange(4, 18)
    rect(x, y, x + n, y, "#6C4B30")
rect(0, 89, W - 1, 89, "#5E4230")          # back edge, in shadow
rect(0, 106, W - 1, 106, "#A2774D")        # front edge highlight
rect(0, 107, W - 1, 119, "#4C3323")
rect(0, 117, W - 1, 119, "#3B2819")
for x in range(0, W, 96):
    rect(x, 108, x, 116, "#3B2819")

# TV light on the desk
for y in range(93, 106):
    for x in range(372, 476):
        d = math.hypot((x - GX) * 0.6, (y - 93) * 2.2)
        if d < 22 or (d < 32 and (x + y) % 2 == 0):
            put(x, y, mix(px[y][x], "#8C7CF0", 0.16 if d < 22 else 0.1))

# ---------------------------------------------------------------- shelf
SX = 266
rect(SX + 2, 36, SX + 110, 36, "#9A7250")
rect(SX + 2, 37, SX + 110, 38, "#5E4230")
for bx in (SX + 12, SX + 98):
    for i in range(6):
        rect(bx, 39 + i, bx + 5 - i, 39 + i, "#3A2A1E")

# cartridge console
box(SX + 4, 25, SX + 40, 35, "#B4B4BC", "#D2D2D8", "#8E8E98", "#4A4A52")
rect(SX + 16, 24, SX + 28, 25, "#4A4A52")
box(SX + 17, 15, SX + 27, 24, "#6E6E78", "#8A8A94", "#56565E", "#2E2E34", round_=False)
rect(SX + 19, 17, SX + 25, 21, "#F5C04A")
rect(SX + 19, 17, SX + 25, 17, "#FFE08A")
rect(SX + 8, 30, SX + 12, 31, "#7A7A86")
rect(SX + 32, 30, SX + 36, 31, "#7A7A86")
put(SX + 22, 31, "#FF7A59")

# game cases
for i, c in enumerate(("#FF7A59", "#F5C04A", "#3FC1B0", "#8C7CF0", "#3A3F4A")):
    x = SX + 44 + i * 4
    top = 19 + (i % 2)
    rect(x, top, x + 3, 35, "#11141C")
    rect(x, top + 1, x + 2, 35, c)
    rect(x, top + 1, x + 2, top + 1, mix(c, "#FFFFFF", 0.35))
    rect(x, top + 5, x + 2, top + 6, mix(c, "#FFFFFF", 0.6))

# handheld
box(SX + 66, 13, SX + 79, 35, "#C9C4B6", "#DEDACE", "#A8A397", "#4A4740")
rect(SX + 68, 15, SX + 77, 24, "#5B5E6A")
rect(SX + 69, 16, SX + 76, 23, "#9BBC6A")
rect(SX + 69, 22, SX + 76, 23, "#6E8F4A")
rect(SX + 71, 19, SX + 72, 21, "#3E5A2A")
put(SX + 75, 18, "#3E5A2A")
rect(SX + 69, 28, SX + 71, 28, "#3A3A40")
rect(SX + 70, 27, SX + 70, 29, "#3A3A40")
put(SX + 75, 29, "#B04A6A")
put(SX + 77, 27, "#B04A6A")
for i in range(3):
    line(SX + 74 + i * 2, 33, SX + 75 + i * 2, 32, "#8A8579")

# disc console
box(SX + 83, 24, SX + 108, 35, "#E4E4EA", "#F6F6FA", "#C4C4CC", "#6A6A74")
rect(SX + 89, 23, SX + 102, 24, "#6A6A74")
rect(SX + 90, 24, SX + 101, 24, "#D0D0D8")
rect(SX + 87, 30, SX + 89, 31, "#A0A0AA")
put(SX + 103, 31, "#3FC1B0")
put(SX + 104, 31, "#3FC1B0")

# poster with the four families, on the wall above the shelf
rect(SX + 50, 2, SX + 74, 10, "#11141C")
for i, c in enumerate(("#FF7A59", "#F5C04A", "#3FC1B0", "#8C7CF0")):
    rect(SX + 51 + i * 6, 3, SX + 55 + i * 6, 9, mix(c, "#1B2236", 0.25))

# ---------------------------------------------------------------- TV
TX0, TY0, TX1, TY1 = 392, 40, 460, 95
box(TX0, TY0, TX1, TY1, "#A39D8D", "#BDB7A7", "#7C7668", "#3A372F")
rect(TX1 - 2, TY0 + 2, TX1 - 1, TY1 - 1, "#7C7668")
rect(TX0 + 5, 45, 444, 88, "#2B2B30")
SC = (TX0 + 8, 48, 441, 85)
bands = [(48, "#2E2A66"), (57, "#4B3A88"), (64, "#7A4E98"), (70, "#C0607A"), (74, "#E9906A")]
for y in range(SC[1], SC[3] + 1):
    c = bands[0][1]
    for by, bc in bands:
        if y >= by:
            c = bc
    rect(SC[0], y, SC[2], y, c)
# screen: a little platformer
rect(SC[0], 78, SC[2], SC[3], "#3FC1B0")
for x in range(SC[0], SC[2] + 1, 4):
    rect(x, 78, x + 1, 78, "#7FE0D2")
    rect(x + 2, 81, x + 3, 81, "#2A8F84")
rect(SC[0], 82, SC[2], SC[3], "#2A8F84")
rect(420, 68, 428, 70, "#F5C04A")
rect(420, 68, 428, 68, "#FFE08A")
rect(424, 63, 425, 64, "#FFE08A")             # coin
rect(410, 72, 412, 77, "#FF7A59")             # hero
rect(410, 72, 412, 73, "#FFD9C8")
put(411, 74, "#2B2B30")
put(436, 52, "#FFFFFF")
put(408, 55, "#FFFFFF")
put(430, 50, "#C8C0FF")
for y in range(SC[1], SC[3] + 1, 2):         # scanlines
    for x in range(SC[0], SC[2] + 1):
        px[y][x] = mix(px[y][x], "#000000", 0.18)
for i in range(5):                            # glare
    put(SC[0] + 1 + i, SC[1] + 1, mix(px[SC[1] + 1][SC[0] + 1 + i], "#FFFFFF", 0.5))
for xy in ((SC[0], SC[1]), (SC[2], SC[1]), (SC[0], SC[3]), (SC[2], SC[3])):
    put(*xy, "#2B2B30")
# side panel
for ky in (52, 60):
    rect(448, ky, 453, ky + 4, "#2B2B30")
    rect(449, ky + 1, 452, ky + 3, "#55524A")
    put(450, ky + 1, "#8A8578")
for gy in range(70, 86, 2):
    rect(448, gy, 455, gy, "#6A6458")
rect(TX0 + 6, 96, TX0 + 14, 97, "#2B2B30")
rect(TX1 - 14, 96, TX1 - 6, 97, "#2B2B30")

# ---------------------------------------------------------------- early-2000s black console
CX0, CY0, CX1, CY1 = 304, 82, 372, 97
rect(CX0, CY0, CX1, CY1, "#0B0B0E")
rect(CX0 + 1, CY0 + 1, CX1 - 1, CY1 - 1, "#1C1C23")
rect(CX0 + 1, CY0 + 1, CX1 - 1, CY0 + 1, "#4A4A57")
rect(CX0 + 1, CY0 + 2, CX1 - 1, CY0 + 2, "#33333E")
rect(CX0 + 15, CY0 + 3, CX1 - 1, 88, "#24242D")
rect(CX0 + 15, 89, CX1 - 1, 89, "#0B0B0E")
for x in range(CX0 + 1, CX0 + 14):
    rect(x, CY0 + 3, x, CY1 - 1, "#2C2C36" if x % 2 else "#121217")
rect(CX0 + 14, CY0 + 3, CX0 + 14, CY1 - 1, "#0B0B0E")
for x0 in (CX0 + 20, CX0 + 31):
    rect(x0, 92, x0 + 7, 95, "#34343F")
    rect(x0 + 1, 93, x0 + 6, 94, "#08080A")
rect(CX1 - 8, 85, CX1 - 3, 87, "#34343F")
put(CX1 - 10, 86, "#4A8BFF")
rect(CX1 - 8, 92, CX1 - 3, 94, "#34343F")
put(CX1 - 10, 93, "#5BE07A")
rect(CX0 + 1, 98, CX1 + 1, 98, "#5E4230")    # shadow on the desk

# ---------------------------------------------------------------- controller, dropped on the desk
OX, OY = 256, 91          # 38 x 15, seen from above; the left half is drawn, the right half mirrors it
K = "#0B0B0E"
HALF = [
    "...KKKKKKKKK.......",
    "..KSSSSSSSSSKKKKKKK",
    ".KTTTTWWWWTTTTTTTTT",
    "KBBBBWWAAWWBBBBBBBB",
    "KBBBWWWaaWWWBBBBBBB",
    "KBBBWAAWWAAWBBBXXBB",
    "KBBBWaaWWaaWBBBBBBR",
    "KBBBWWWAAWWWBBBBBBB",
    "KBBBBWWaaWWBBBBBBBX",
    "KBBBBBWWWWBBBKKKKBB",
    "KBBBBBBBBBBBKhhhmKB",
    "KLLLLLLLLLLLKhmmmKL",
    "KLLLLLLLLLLLKmmmdKK",
    ".KLLLLLLLLLLKmmddK.",
    "..KKKKKKKKKK.KKKK..",
]
PAL = {"K": K, "S": "#4A4A56", "T": "#363641", "B": "#25252D", "L": "#1E1E25", "W": "#16161B",
       "A": "#5C5C68", "a": "#44444F", "X": "#0E0E12", "R": "#FF3B3B",
       "h": "#6A6A78", "m": "#45454F", "d": "#2E2E38"}
assert all(len(r) == 19 for r in HALF)
pad = [r + r[::-1] for r in HALF]
for gy, row in enumerate(pad):
    for gx, ch in enumerate(row):
        if ch == ".":
            continue
        # the right well holds the four face buttons instead of a d-pad
        put(OX + gx, OY + gy, PAL["W"] if gx >= 19 and ch in "Aa" else PAL[ch])
# face buttons, 2x2, where the mirrored d-pad arms were
for (x0, y0), c in (((29, 3), "#FF7A59"), ((27, 5), "#8C7CF0"), ((31, 5), "#F5C04A"), ((29, 7), "#3FC1B0")):
    rect(OX + x0, OY + y0, OX + x0 + 1, OY + y0, c)
    rect(OX + x0, OY + y0 + 1, OX + x0 + 1, OY + y0 + 1, mix(c, "#000000", 0.3))# cable to the console
rect(OX + 18, OY, OX + 19, OY, "#16161B")                       # where the cord leaves the pad
pts = [(OX + 18, OY), (OX + 18, OY - 1), (OX + 20, OY - 2), (OX + 34, OY - 2), (OX + 40, OY), (OX + 44, OY + 3),
       (CX0 + 10, 99), (CX0 + 21, 99), (CX0 + 23, 98), (CX0 + 23, 94)]
for (a, b), (c, d) in zip(pts, pts[1:]):
    line(a, b, c, d, "#0B0B0E")

# ---------------------------------------------------------------- a disc lying on the desk
DX, DY = 228, 100
fam = ("#FF7A59", "#F5C04A", "#3FC1B0", "#8C7CF0")
for y in range(DY - 6, DY + 7):
    for x in range(DX - 16, DX + 17):
        e = ((x - DX) / 14.5) ** 2 + ((y - DY) / 5.4) ** 2
        if e <= 1:
            if y == DY and abs(x - DX) <= 2:
                c = "#4A3322"
            elif e < 0.17:
                c = "#C9CED8" if y < DY + 1 else "#9AA0AC"
            else:
                a = math.degrees(math.atan2((y - DY) * 2.7, x - DX)) % 360
                c = fam[int(((a + 45) % 360) // 90)]
                if e > 0.82:
                    c = mix(c, "#000000", 0.25)
            put(x, y, c)
for x in range(DX - 15, DX + 16):
    if get(x, DY + 5) is None or True:
        pass
rect(DX - 11, DY + 6, DX + 11, DY + 6, "#5E4230")

# ---------------------------------------------------------------- title
FONT = {
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "C": [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    "O": [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "n": [".....", ".....", "####.", "#...#", "#...#", "#...#", "#...#"],
    "y": [".....", ".....", "#...#", "#...#", "#...#", ".####", "....#", ".###."],
    "o": [".....", ".....", ".###.", "#...#", "#...#", "#...#", ".###."],
    "s": [".....", ".....", ".####", "#....", ".###.", "....#", "####."],
    "l": ["##.", ".#.", ".#.", ".#.", ".#.", ".#.", "###"],
    "e": [".....", ".....", ".###.", "#...#", "#####", "#....", ".###."],
    "v": [".....", ".....", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
    "r": [".....", ".....", "#.##.", "##..#", "#....", "#....", "#...."],
    "c": [".....", ".....", ".###.", "#....", "#....", "#...#", ".###."],
    "a": [".....", ".....", ".###.", "....#", ".####", "#...#", ".####"],
    "p": [".....", ".....", "####.", "#...#", "#...#", "####.", "#....", "#...."],
    "m": [".....", ".....", "##.#.", "#.#.#", "#.#.#", "#.#.#", "#.#.#"],
    "u": [".....", ".....", "#...#", "#...#", "#...#", "#..##", ".##.#"],
    "i": [".#.", "...", "##.", ".#.", ".#.", ".#.", "###"],
    "t": [".#..", ".#..", "####", ".#..", ".#..", ".#..", "..##"],
    "d": ["....#", "....#", ".####", "#...#", "#...#", "#...#", ".####"],
    "w": [".....", ".....", "#...#", "#...#", "#.#.#", "#.#.#", ".#.#."],
    ".": ["", "", "", "", "", "", "#"],
    ",": ["", "", "", "", "", ".#", ".#", "#."],
    " ": ["...", "...", "...", "...", "...", "...", "..."],
}


def text_width(s, scale):
    return sum((max(len(r) for r in FONT[ch]) + 1) * scale for ch in s) - scale


def draw_text(s, x, y, scale, color, shadow=None):
    for ch in s:
        g = FONT[ch]
        w = max(len(r) for r in g)
        for gy, row in enumerate(g):
            for gx, v in enumerate(row):
                if v == "#":
                    if shadow:
                        rect(x + gx * scale + 1, y + gy * scale + 1, x + gx * scale + scale, y + gy * scale + scale, shadow)
        for gy, row in enumerate(g):
            for gx, v in enumerate(row):
                if v == "#":
                    rect(x + gx * scale, y + gy * scale, x + gx * scale + scale - 1, y + gy * scale + scale - 1, color)
        x += (w + 1) * scale


# icon, drawn on the grid
IX, IY, IS = 16, 30, 36


def icon_px(x, y):
    # (x, y) in the icon's 0..36 space, sampled at the pixel centre
    u, v = x + 0.5, y + 0.5
    # rounded square
    r = 8
    cx, cy = min(max(u, r), IS - r), min(max(v, r), IS - r)
    if math.hypot(u - cx, v - cy) > r:
        return None
    c = "#16191F"
    if math.hypot(u - cx, v - cy) > r - 1 or u < 1 or v < 1 or u > IS - 1 or v > IS - 1:
        c = "#2E3546"
    dx, dy = u - 21, v - 15
    d = math.hypot(dx, dy)
    in_cart_gap = 3.5 <= u <= 16.5 and 15 <= v <= 31.5
    if not in_cart_gap:
        if 4.9 <= d <= 11.1:
            a = (math.degrees(math.atan2(dy, dx)) + 135) % 360
            seg = int(a // 90)
            if 4 < a % 90 < 86:
                c = ("#FF7A59", "#F5C04A", "#3FC1B0", "#8C7CF0")[seg]
        elif 2.6 <= d <= 3.6 or d <= 1.3:
            c = "#5A606C"
    return c


for y in range(IS):
    for x in range(IS):
        put(IX + x, IY + y, icon_px(x, y))
rect(IX + 5, IY + 16, IX + 15, IY + 30, "#EEF0F4")
for x, y in ((IX + 5, IY + 16), (IX + 15, IY + 16), (IX + 5, IY + 30), (IX + 15, IY + 30)):
    put(x, y, "#16191F")
rect(IX + 7, IY + 18, IX + 13, IY + 24, "#C9CED8")
rect(IX + 10, IY + 19, IX + 10, IY + 23, "#16191F")
rect(IX + 8, IY + 21, IX + 12, IY + 21, "#16191F")
rect(IX + 7, IY + 26, IX + 13, IY + 26, "#C9CED8")
rect(IX + 7, IY + 28, IX + 13, IY + 28, "#C9CED8")

TX = IX + IS + 9
draw_text("AnyConsole", TX, 32, 3, "#EEF0F4", shadow="#07090F")
draw_text("Every console, one app.", TX + 1, 60, 1, "#AEB6C8")

# ---------------------------------------------------------------- write
out_svg = sys.argv[1]
paths = {}
for y in range(H):
    x = 0
    while x < W:
        c = px[y][x]
        n = 1
        while x + n < W and px[y][x + n] == c:
            n += 1
        if c:
            paths.setdefault(c, []).append(f"M{x} {y}h{n}v1h-{n}z")
        x += n
body = "".join(f'<path fill="{c}" d="{"".join(p)}"/>' for c, p in paths.items())
svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W * 3}" height="{H * 3}" '
       f'shape-rendering="crispEdges"><title>AnyConsole: every console, one app</title>{body}</svg>\n')
open(out_svg, "w", encoding="utf-8", newline="\n").write(svg)
print(len(svg), "bytes")

if len(sys.argv) > 2:
    # optional PNG preview at the same 3x size (needs Pillow)
    from PIL import Image
    im = Image.new("RGB", (W, H), "#000000")
    for y in range(H):
        for x in range(W):
            if px[y][x]:
                im.putpixel((x, y), hexrgb(px[y][x]))
    im.resize((W * 3, H * 3), Image.NEAREST).save(sys.argv[2])
