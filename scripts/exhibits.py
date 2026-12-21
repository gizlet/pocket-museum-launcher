"""Repaint the original Pocket Museum material atlases. Requires Pillow and NumPy.

    python scripts/exhibits.py /path/to/GizletSans-Bold.ttf

Each atlas has a front, back and spine in one row, with the socket and top
below. Monochrome plastic takes the collection colour in the shader. The GBC
has a separate circuit board on the right that moves behind the acrylic. The
box packs its manual and tray in a half-resolution strip beside the spine.
"""

import math
import sys
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageColor, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parents[1] / 'assets' / 'exhibits'
# Height, thickness, inner edge of the label, in artwork pixels.
SHAPES = {
    'gb': (684, 84, (62, 174, 476, 425, 16)),
    'gbc': (684, 84, (62, 174, 476, 425, 16)),
    'gba': (357, 84, (77, 99, 446, 222, 12)),
    'fc': (390, 92, (45, 59, 510, 275, 12)),
    'nes': (660, 84, (190, 39, 368, 451, 8)),
    'snes': (414, 98, (74, 68, 452, 256, 14)),
    'pce': (678, 34, (58, 134, 484, 402, 12)),
    'wswan': (402, 72, (56, 96, 488, 234, 12)),
    'box': (732, 132, (21, 58, 558, 636, 4)),
}
GOLD = '#dfb56e'
CREAM = '#ffedc3'
INK = '#19232a'


@lru_cache(None)
def font(size):
    return ImageFont.truetype(sys.argv[1], size)


def rgb(c):
    return (c,) * 3 if isinstance(c, int) else ImageColor.getrgb(c)


def gradient(w, h, stops, angle=0):
    t = np.linspace(0, 1, h)[:, None] * (1 - angle) + np.linspace(0, 1, w)[None, :] * angle
    ramps = zip(*(rgb(s) for s in stops))
    return Image.fromarray(np.dstack([np.interp(t, np.linspace(0, 1, len(stops)), r) for r in ramps]).astype('uint8'))


class Panel:
    def __init__(self, w, h, stops=(193, 173, 148, 120), angle=.32):
        self.image = gradient(w, h, stops, angle)
        self.pen = ImageDraw.Draw(self.image, 'RGBA')

    def rect(self, x, y, w, h, color, r=0, line=0):
        box = x, y, x + w - 1, y + h - 1
        if isinstance(color, list):
            mask = Image.new('L', (w, h))
            ImageDraw.Draw(mask).rounded_rectangle((0, 0, w - 1, h - 1), r, 255)
            self.image.paste(gradient(w, h, color), (x, y), mask)
        else:
            c = rgb(color) if isinstance(color, int) else color
            self.pen.rounded_rectangle(box, r, None if line else c, c if line else None, line)

    def text(self, x, y, s, size, color, italic=False):
        brush = font(size)
        left, top, right, bottom = brush.getbbox(s)
        w, h = right - left + 8, bottom - top + 6
        mask = Image.new('L', (w + h // 3, h))
        ImageDraw.Draw(mask).text((4 - left, 3 - top), s, font=brush, fill=255)
        if italic:
            mask = mask.transform(mask.size, Image.Transform.AFFINE, (1, .23, -.23 * h, 0, 1, 0), Image.Resampling.BICUBIC)
            w += int(.23 * h)
        self.image.paste(rgb(color), (int(x - w // 2), int(y - h // 2), int(x - w // 2) + mask.width, int(y - h // 2) + h), mask)

    def medallion(self, x, y, r, color):
        self.rect(x - r, y - r, 2 * r + 1, 2 * r + 1, color, r)

    def screw(self, x, y):
        self.medallion(x, y + 2, 18, '#ffffff80')
        self.medallion(x, y - 1, 17, 40)
        self.medallion(x, y, 14, ['#090807', '#504b48'])
        self.medallion(x, y, 11, ['#69645b', '#fff3da', '#a0937b', '#594f40'])
        self.medallion(x, y, 7, '#373026')
        for i in range(3):
            a = i * math.tau / 3
            self.pen.line((x, y, x + 8 * math.cos(a), y + 8 * math.sin(a)), '#15120b', 3)

    def pins(self, x, y, w, h):
        self.rect(x - 4, y - 2, w + 8, h + 4, '#21211d', 3)
        self.rect(x, y, w, h, '#143c37')
        for i in range(32):
            left = x + round(i * w / 32) + 2
            width = round((i + 1) * w / 32) - round(i * w / 32) - 4
            # A chamfer, a glancing reflection and the short stroke left by
            # the socket spring. Keep adjacent fingers individually readable.
            self.rect(left, y, width, h, ['#785124', '#c68b3e', '#ffda74', '#fff3be', '#b07931'], 2)
            self.rect(left, y + 2, 2, h - 4, '#fff6b5b0')
            self.rect(left + width - 2, y + 1, 2, h - 2, '#562b1380')
            self.rect(left + width // 2, y + h // 3 + i % 3, 1, h // 2, '#84461577')

    def inset(self, x, y, w, h, r):
        self.rect(x, y + 3, w, h, '#ffffff62', r)
        self.rect(x, y - 3, w, h, '#00000082', r)
        self.rect(x + 3, y + 1, w - 6, h - 4, [86, 128, 148, 165], r - 2)

    def wear(self, seed):
        # Keep handling marks at the pressure points. A faint dark line just
        # above a lighter edge reads as a shallow scratch in the moulding.
        w, h = self.image.size
        rng = np.random.default_rng(seed)
        for right in (False, True):
            for bottom in (False, True):
                for _ in range(11):
                    x, y = int(rng.integers(4, 23)), int(rng.integers(9, 64))
                    if right:
                        x = w - x
                    if bottom:
                        y = h - y
                    dx, dy = int(rng.integers(-3, 4)), int(rng.integers(-7, 11))
                    self.pen.line((x + 1, y, x + dx + 1, y + dy), '#39261130', 1)
                    self.pen.line((x, y, x + dx, y + dy), '#fff9e263', 2)
        for _ in range(12):
            x = int(rng.integers(32, w - 60))
            y = int(rng.integers(3, 10))
            if rng.integers(2):
                y = h - y
            end = x + int(rng.integers(4, 28))
            self.pen.line((x, y, end, y - 2), '#15161037', 1)
            self.pen.line((x, y + 1, end, y - 1), '#fff8df53', 2)

    def barcode(self, x, y, w, h):
        rng = np.random.default_rng(1989)
        end = x + w
        while x < end - 4:
            n = int(rng.integers(1, 5))
            self.rect(x, y, n, h, INK)
            x += n + int(rng.integers(1, 5))

    def star(self, x, y, r, color):
        self.pen.polygon([(x, y - r), (x + 3, y - 3), (x + r, y), (x + 3, y + 3), (x, y + r), (x - 3, y + 3), (x - r, y), (x - 3, y - 3)], color)

    def mount(self, frame):
        # Both the installed cover and the miniature are separate print meshes.
        x, y, w, h, r = frame
        self.rect(x, y, w, h, INK, r)


def die():
    # Greyscale relief. The shader supplies the changing colours, keeping
    # the north star legible in the dark field at any angle.
    p = Panel(84, 84, (27, 37))
    for radius, colour in [(35, [251, 152, 247]), (32, 61), (30, [251, 170, 241]), (22, 53)]:
        p.medallion(42, 42, radius, colour)
    for i in range(16):
        a = i * math.tau / 16
        p.medallion(42 + round(26 * math.cos(a)), 42 + round(26 * math.sin(a)), 2, 58)
    p.star(42, 42, 22, '#ffffff')
    for x in (31, 53):
        for y in (31, 53):
            p.medallion(x, y, 2, 217)
    return p.image


def board():
    p = Panel(600, 684, ('#082e29', '#26564b', '#0a2429'))
    rng = np.random.default_rng(28)
    for i in range(45):
        x = 39 + i * 11
        y = 49 + i * 8 if i < 22 else 233 - (i - 22) * 6
        p.pen.line([(x, 23), (x, y), (x + 33, y + 33), (x + 33, 572)],
                   '#6fa880' if i % 5 else '#e0b769', 3)
        p.medallion(x + 33, 572, 4, '#ffcd78')
        p.medallion(x + 33, 572, 2, '#282312')
    # Solder mask, plated vias, polarized components and silk-screen keys.
    for x, y in [(299, 258), (297, 290), (323, 99), (525, 318), (299, 409), (303, 440)]:
        p.rect(x - 9, y - 12, 19, 25, '#112f2b', 3)
        p.rect(x - 7, y - 10, 15, 21, ['#fff2cf', '#8a9180', '#fff4cd'], 2)
        p.rect(x - 7, y - 5, 15, 11, '#a36739', 1)
    for x, y in [(84, 202), (138, 202), (192, 202), (246, 202), (300, 202), (321, 475)]:
        p.medallion(x, y, 9, '#192e27')
        p.medallion(x, y, 7, ['#fff6b6', '#eeb553', '#ffe39a'])
        p.medallion(x, y, 3, '#382e1b')
    for x, y in [(347, 302), (401, 302), (455, 302), (509, 302)]:
        p.rect(x, y, 39, 18, ['#fff2c1', '#737363', '#ebedda'], 2)
        p.rect(x + 9, y, 21, 18, '#492e24', 1)
    for x, y, w, h, label in [(78, 233, 198, 241, 'ROM  32 M'), (341, 345, 164, 124, 'SRAM'), (84, 74, 157, 93, 'PM  01')]:
        p.rect(x - 19, y - 9, w + 38, h + 18, '#154138', 6)
        p.rect(x - 19, y - 9, w + 38, h + 18, '#cace99', 6, 2)
        for k in range(12):
            p.rect(x - 14, y + 4 + k * (h - 10) // 12, w + 28, 6, ['#c6c6ab', '#797e68'])
        p.rect(x, y, w, h, ['#454847', '#111c1b', '#202a28'], 8)
        p.rect(x + 4, y + 4, w - 8, h - 8, '#6a6d5e', 6, 2)
        p.medallion(x + 17, y + 16, 6, '#a19270')
        p.text(x + w // 2, y + h // 2, label, 23, '#cfc69f')
    for x in range(74, 510, 53):
        p.rect(x, 510, 34, 16, ['#f7dea2', '#746e54'], 2)
        p.rect(x + 7, 510, 20, 16, '#5a4737')
    for r, color in [(106, '#151917'), (103, '#f8bf52'), (97, '#535749'), (94, ['#696f6a', '#fefddd', '#888f7f', '#f8f6d4']), (81, '#1c1c1c48')]:
        p.medallion(417, 176, r, color)
    p.pen.arc((330, 89, 504, 263), 196, 284, '#fffbe9', 4)
    p.pen.arc((330, 89, 504, 263), 10, 99, '#5a604e', 4)
    for x in (312, 490):
        p.rect(x, 155, 31, 40, ['#424a47', '#fff9d9', '#969f93', '#d6d1a1'], 4)
        p.medallion(x + 15, 175, 6, '#717063')
    p.text(417, 135, '3 V', 22, '#444445')
    p.text(417, 179, '+', 52, '#4d5047')
    p.text(417, 220, 'CR 2025', 19, '#616051')
    p.rect(78, 393, 198, 3, '#44443e')
    p.text(177, 428, 'PM-108', 18, '#cfceb5')
    for _ in range(24):
        x, y = int(rng.integers(85, 255)), int(rng.integers(272, 320))
        p.pen.line((x, y, x + 13, y - 3), '#ffffff14')
    p.pins(62, 586, 476, 91)
    return p.image


def shell(kind, back):
    h, _, frame = SHAPES[kind]
    short = h < 430
    p = Panel(600, h, (207, 190, 165, 158, 134))
    p.rect(10, 10, 580, h - 20, '#00000054', 15, 4)
    p.rect(14, 14, 572, h - 28, '#ffffff50', 12, 2)
    if kind == 'gb':
        p.rect(13 if back else 515, 9, 72, 57, '#00000048', 6, 4)
    if kind == 'gba':
        p.rect(2, 4, 596, 77, [222, 183, 175, 135], 11)
        p.rect(0, 78, 600, 9, [71, 34, 101, 179])
        for x in (23, 540):
            p.inset(x, 93, 37, h - 114, 5)
            p.rect(x + 9, 99, 19, h - 122, '#00000021', 3)
    if kind == 'snes':
        # Wide rounded 16-bit cartridge with recessed side flutes and arched brow ribs.
        for x in (18, 548):
            p.inset(x, 70, 34, h - 128, 8)
            for j in range(5):
                p.rect(x + 7, 86 + j * 48, 20, 30, [96, 138, 188], 4)
    if kind == 'pce':
        # Laminated thin card: clean top grip band and dark contact edge.
        p.rect(18, 18, 564, 92, [218, 205, 194, 176], 10)
        p.rect(22, 110, 556, 6, '#c9693b', 2)
        p.rect(28, h - 108, 544, 86, ['#2a2f34', '#161b20', '#20262c'], 10)
        p.rect(36, h - 100, 528, 70, '#5a6368', 6, 2)
        p.rect(48, h - 86, 504, 10, '#0f1419', 3)
    if kind == 'wswan':
        # Compact wide shell with raised finger ridge and slim asymmetric notches.
        p.rect(4, 5, 592, 68, [224, 196, 178, 146], 10)
        p.rect(0, 72, 600, 8, [70, 94, 112, 168])
        for x in (16, 552):
            p.inset(x, 96, 32, h - 128, 5)
            for j in range(6):
                p.rect(x + 6, 110 + j * 40, 20, 12, [74, 110, 166], 3)
    if kind == 'gbc':
        for x in [27, 560]:
            p.inset(x, 23, 13, 634, 6)
        for x in (47, 553):
            for y in (44, 642):
                p.medallion(x, y, 13, 79)
                p.medallion(x, y - 2, 11, 212)
                p.medallion(x, y, 6, 147)
    if back:
        if kind == 'gbc':
            p.rect(107, 503, 386, 54, '#18191be0', 5)
            p.rect(109, 505, 382, 50, GOLD, 5, 2)
        elif kind == 'pce':
            # Smooth card back with technical plate and bottom contact window, no screws.
            y, height = 176, 236
            for row in range(3):
                p.rect(76, 48 + 14 * row, 448, 8, [96, 146, 212], 4)
            p.inset(73, y - 5, 454, height + 10, 10)
            p.rect(78, y, 444, height, ['#293132', '#13191e'], 8)
            p.rect(84, y + 6, 432, height - 12, '#debd83', 5, 2)
            p.rect(148, y + round(height * .595), 304, 3, '#d0a464')
            for x in (103, 497):
                p.star(x, y + height // 2, 11, GOLD)
            p.pins(52, h - 38, 496, 26)
        else:
            back_plate = {
                'snes': (108, 152),
                'wswan': (104, 148),
            }.get(kind, (101, 144) if short else (167, 276))
            y, height = back_plate
            p.inset(73, y - 5, 454, height + 10, 10)
            p.rect(78, y, 444, height, ['#293132', '#13191e'], 8)
            p.rect(84, y + 6, 432, height - 12, '#debd83', 5, 2)
            p.rect(148, y + round(height * .595), 304, 3, '#d0a464')
            for x in (103, 497):
                p.star(x, y + height // 2, 11, GOLD)
            if kind in ('snes', 'wswan'):
                for row in range(3):
                    p.rect(88, 30 + 16 * row, 424, 9, [84, 138, 212], 4)
            elif not short:
                for row in range(4):
                    p.rect(78, 60 + 16 * row, 444, 9, [79, 137, 227], 4)
                for x in (95, 488):
                    p.inset(x, 485, 17, 107, 5)
            p.pins(69, h - 29, 462, 30)
        if kind != 'pce':
            p.screw(300, h - 62)
        if kind in ('nes', 'fc', 'snes'):
            for x in (51, 549):
                p.screw(x, 50)
    else:
        if kind in ('gbc', 'gb', 'gba'):
            cy, height, size = (42, 53, 38) if short else (99, 87, 51)
            p.inset(91, cy - height // 2, 418, height, height // 2)
            for x in (12, 521):
                for j in range(3 if short else 5):
                    p.rect(x, cy + (j - (1 if short else 2)) * (12 if short else 17) - 4, 67, 10, [69, 101, 183, 225], 4)
            for dy, color in [(4, 235), (-2, 45), (0, 67)]:
                p.text(300, cy + dy, 'POCKET  ' + kind.upper(), size, color, True)
            if kind == 'gb':
                p.rect(513, 0, 87, 64, 174)
        if kind == 'snes':
            for x in (20, 448):
                for j in range(3):
                    p.rect(x, 18 + j * 13, 132, 8, [82, 118, 208], 3)
            p.inset(160, 15, 280, 40, 19)
            for dy, color in [(3, 235), (-1, 45), (0, 72)]:
                p.text(300, 35 + dy, 'POCKET  SNES', 28, color, True)
        if kind == 'pce':
            p.inset(98, 29, 404, 66, 30)
            for dy, color in [(3, 238), (-2, 42), (0, 68)]:
                p.text(300, 62 + dy, 'POCKET  PCE', 40, color, True)
            p.pins(54, h - 60, 492, 34)
        if kind == 'wswan':
            p.inset(112, 14, 376, 48, 22)
            for x in (16, 506):
                for j in range(3):
                    p.rect(x, 22 + j * 12, 78, 7, [70, 112, 186, 220], 3)
            for dy, color in [(3, 235), (-1, 44), (0, 70)]:
                p.text(300, 38 + dy, 'POCKET  WS', 33, color, True)
        if kind == 'fc':
            for j in range(4):
                p.rect(20, 9 + j * 9, 560, 8, [78, 114, 219], 3)
            for x in (15, 570):
                p.inset(x, 61, 15, 261, 6)
        if kind == 'nes':
            p.inset(45, 13, 119, 620, 8)
            p.rect(48, 16, 113, 614, 66, 6)
            for j in range(20):
                p.rect(50, 20 + j * 30, 109, 25, [219, 181, 129, 96], 3)
        x, y, w, height, r = frame
        p.inset(x - 11, y - 9, w + 22, height + 19, r + 8)
        p.rect(x - 7, y - 6, w + 14, height + 13, ['#473316', '#f0ce84', '#915a2d', '#fce1a7'], r + 4)
        p.rect(x - 3, y - 2, w + 6, height + 5, '#36291d', r + 2)
        p.mount(frame)
        if kind not in ('gba', 'pce'):
            center = y + height + (h - y - height) * .48
            for dy, color in [(3, '#ffffff94'), (0, '#00000080')]:
                p.pen.polygon([(278, center - 7 + dy), (322, center - 7 + dy), (300, center + 12 + dy)], color)
        if short:
            p.pins(71, h - 17, 458, 19)
    p.wear(h * 2 + int(back))
    if kind == 'gbc':
        a = Image.new('L', (600, h), 255)
        brush = ImageDraw.Draw(a)
        # Optical density rises along the double wall and stiffening ribs.
        for i, density in [(0, 205), (5, 155), (10, 72 if back else 115)]:
            brush.rounded_rectangle((41 + i, 30 + i, 559 - i, 655 - i), 23, density)
        for x in (56, 538):
            p.rect(x, 46, 6, 584, '#ffffff60', 3)
            brush.rectangle((x, 46, x + 5, 630), 181)
        if back:
            for y in (55, 483):
                p.rect(60, y, 480, 5, '#ffffff65', 2)
                brush.rectangle((60, y, 540, y + 4), 157)
            brush.rectangle((106, 501, 494, 559), 255)
            brush.ellipse((279, h - 83, 321, h - 41), 255)
        else:
            brush.rounded_rectangle((86, 50, 514, 150), 44, 231)
            brush.rounded_rectangle((49, 163, 551, 609), 19, 255)
        p.image.putalpha(a)
    return p.image


def registration(p, x, y):
    p.pen.ellipse((x - 9, y - 9, x + 9, y + 9), outline=GOLD, width=2)
    p.rect(x - 14, y - 1, 29, 2, GOLD)
    p.rect(x - 1, y - 14, 2, 29, GOLD)


def carton(back):
    p = Panel(600, 732, ('#183d3c', '#10292e', '#15242b'))
    if back:
        p.rect(17, 15, 566, 701, GOLD, 5, 2)
        p.text(300, 56, 'POCKET MUSEUM', 39, CREAM)
        for x in (60, 540):
            registration(p, x, 56)
        # An illustration and two magnified details, or two miniature
        # woodcuts beside the generated landscape when no cover is supplied.
        for x, y, w, h in [(42, 105, 336, 273), (397, 105, 161, 126), (397, 252, 161, 126)]:
            p.rect(x - 5, y - 5, w + 10, h + 10, GOLD, 4, 2)
            p.mount((x, y, w, h, 3))
        p.rect(397, 105, 161, 126, ['#233451', '#c06d4c', '#edbd80'])
        p.medallion(480, 162, 37, '#ffe9a6')
        for x, y in [(397, 166), (460, 196), (498, 153)]:
            p.pen.polygon([(x, 230), (x + 30, y), (min(557, x + 70), 230)], '#183439')
        p.rect(397, 252, 161, 126, ['#0c272c', '#2a5b60'])
        for x, y, r in [(427, 283, 8), (480, 314, 31), (526, 343, 11), (520, 277, 7), (433, 347, 8)]:
            p.star(x, y, r, CREAM)
        for y in (406, 555):
            p.rect(42, y, 516, 2, GOLD)
        p.rect(330, 579, 227, 111, CREAM, 5)
        p.barcode(345, 589, 197, 48)
        for x in (345, 443, 539):
            p.rect(x, 589, 3, 55, INK)
        for i, color in enumerate(('#67bcc0', '#cd667c', '#efc15e', '#fff1d4', '#749d8f', '#415754')):
            p.rect(163 + i * 22, 652, 18, 14, color)
    else:
        p.mount(SHAPES['box'][2])
        p.rect(17, 54, 566, 644, GOLD, 5, 2)
        for x in (158, 442):
            p.star(x, 29, 12, GOLD)
        for x in (35, 467):
            p.rect(x, 28, 98, 3, GOLD)
        p.rect(45, 713, 510, 2, GOLD)
        for x, color in [(3, '#00000091'), (7, '#ffffff50'), (12, '#00000040')]:
            p.rect(x, 0, 4, 732, color)
    p.wear(191 + int(back))
    return p.image


def manual():
    p = Panel(600, 732, ('#295352', '#0c2026', '#162a32'))
    p.rect(7, 7, 586, 718, '#55827d', 9, 5)
    p.rect(15, 15, 570, 702, '#051215', 12, 8)
    # A folded, saddle-stitched booklet. The cast shadow, exposed leaves
    # and raised cover line up with the stepped profile in the lid mesh.
    p.rect(45, 48, 519, 651, '#00000085', 14)
    for inset, color in [(49, '#5b4f3b'), (51, '#b29966'), (53, '#fff7df')]:
        p.rect(inset, inset, 600 - 2 * inset, 732 - 2 * inset, color, 7)
    p.rect(55, 55, 490, 622, ['#ffeab4', '#fff7df', '#ffebc0'], 6)
    p.rect(70, 73, 456, 582, '#b89553', 3, 3)
    p.rect(89, 154, 422, 290, '#223d39', 3)
    p.rect(96, 161, 408, 276, INK, 3)
    p.text(300, 114, 'MANUAL', 57, '#224343')
    for x in (124, 476):
        p.star(x, 114, 16, '#b46437')
    p.rect(71, 591, 454, 63, ['#255955', '#13353a'])
    for x, c in [(58, '#43372461'), (63, '#ffffffa0'), (68, '#32191135')]:
        p.rect(x, 65, 4, 600, c)
    for y in (200, 505):
        p.rect(55, y, 6, 35, ['#625532', '#ebebdf', '#514728'], 2)
    p.pen.polygon([(491, 676), (545, 622), (545, 676)], '#bb9659')
    p.pen.polygon([(491, 676), (491, 622), (545, 622)], '#fffaf1')
    return p.image


def tray():
    p = Panel(600, 732, ('#407476', '#1a4446', '#102b33'))
    p.rect(6, 6, 588, 720, '#99a996', 7, 3)
    p.rect(12, 12, 576, 708, '#0b2229', 11, 6)
    p.rect(20, 20, 560, 692, '#4f7771', 13, 3)
    for y in (52, 680):
        for x in (115, 359):
            p.rect(x, y, 126, 5, '#09272d', 2)
            p.rect(x, y + 5, 126, 3, '#ffffff33', 2)
        p.star(300, y, 16, GOLD)
    for x, y, r, color in [(39, 79, 34, '#517f77'), (43, 83, 32, '#112b32'),
                            (49, 89, 29, '#1e3a3c'), (54, 94, 26, '#07181f'),
                            (68, 108, 20, '#09141b'), (76, 116, 14, '#13272c')]:
        p.rect(x, y, 600 - 2 * x, 732 - 2 * y, color, r)
    # Sparse diagonal nap below the cartridge. Keep the centre unmarked.
    for y in range(128, 609, 6):
        for x in range(84 + y % 10, 514, 9):
            p.pen.line((x, y + 2, x + 3, y), '#92b6a021', 2)
    for x in (32, 568):
        for y in (235, 497):
            p.rect(x - 20, y - 35, 40, 78, '#061d24', 9)
            p.rect(x - 16, y - 33, 32, 67, ['#849e91', '#4b7570', '#14363b'], 7)
            p.rect(x - 11, y - 25, 22, 6, '#ced2a9', 3)
            for i in range(3):
                p.rect(x - 10, y + i * 8, 20, 4, '#11292e', 2)
    return p.image


def clip():
    # Unrolled profile of a spring clip. The gold witness line is on the
    # short bevel between its raised top and the wall inside the recess.
    p = Panel(124, 56, ('#0e262c', '#5a8e82', '#45706d', '#274748', '#0b1d22'), 1)
    p.rect(4, 4, 54, 48, ['#6d9487', '#3f6967', '#214444'], 7)
    for x in (20, 28, 36):
        p.rect(x, 10, 4, 36, '#153336', 2)
        p.rect(x + 4, 10, 2, 36, '#79a593', 1)
    p.rect(48, 4, 6, 48, ['#ffe7ae', '#c7954b', '#edcc79'])
    return p.image


def edges(kind, h, d):
    side = Panel(d, h, (81, 158, 173, 135, 146, 87), 1)
    base = Panel(600, d, (116, 94, 130))
    top = Panel(600, d, (145, 198, 170, 188, 145))
    if kind == 'box':
        side = Panel(d, h, ('#132929', '#285350', '#132c30'), 1)
        side.rect(0, 0, d, 121, INK)
        for x in (7, d - 9):
            side.rect(x, 0, 2, h, GOLD)
        for y in (119, 600, 661):
            side.rect(12, y, d - 24, 2, GOLD)
        side.star(d // 2, 70, 29, GOLD)
        for x in (29, d - 32):
            side.rect(x, 0, 3, 117, '#0000005f')
        for p in (base, top):
            p.rect(0, 0, 600, d, ['#183936', '#1d4641'])
            p.rect(8, 8, 584, d - 16, GOLD, 3, 2)
            p.text(300, d // 2, 'POCKET MUSEUM', 44, CREAM)
            p.rect(14, d - 18, 572, 3, '#081914')
    elif kind == 'pce':
        side = Panel(d, h, (118, 196, 212, 186, 192, 118), 1)
        side.rect(d // 2 - 1, 0, 2, h, '#00000060')
        side.rect(d // 2 + 1, 0, 1, h, '#ffffff65')
        top.rect(0, d // 2 - 1, 600, 2, [108, 148, 212])
        base.rect(30, 4, 540, d - 8, [16, 36, 22], 4)
        base.pins(52, d // 2 - 12, 496, 24)
    else:
        for j in range(6):
            side.rect(7, 22 + j * 10, d - 14, 8, [71, 136, 218], 3)
        for y in (102, h - 81):
            side.inset(11, y, d - 22, 33, 4)
        side.rect(d // 2 - 2, 0, 4, h, '#00000090')
        side.rect(d // 2 + 2, 0, 2, h, '#ffffff75')
        top.rect(0, d // 2 - 2, 600, 4, [77, 132, 221])
        base.rect(31, 10, 538, d - 20, [11, 35, 16], 6)
        base.pins(52, d // 2 - 16, 496, 32)
    return side.image, base.image, top.image


def paint(kind, h, d):
    w = 1200 + d
    acrylic = kind == 'gbc'
    extra = 600 if acrylic else 320 if kind == 'box' else 0
    edge = max(d, 84)
    atlas = Image.new('RGBA' if acrylic else 'RGB', (max(w + extra, 1284), h + edge), '#777777')
    for back in (False, True):
        atlas.paste(carton(back) if kind == 'box' else shell(kind, back), (600 * int(back), 0))
    for panel, position in zip(edges(kind, h, d), [(1200, 0), (0, h), (600, h)]):
        atlas.paste(panel, position)
    atlas.paste(die(), (1200, h))
    if acrylic:
        atlas.paste(board(), (w, 0))
    elif kind == 'box':
        for panel, y in [(manual(), 10), (tray(), 396)]:
            atlas.paste(panel.resize((300, 366), Image.Resampling.LANCZOS), (1342, y))
        atlas.paste(clip(), (1342, 772))
    # Use the same random grain every build. Leave enough contrast to survive a mip level.
    arr = np.array(atlas)
    noise = np.random.default_rng(h).normal(0, 1.8, (atlas.height, atlas.width, 1))
    # Omit grain from the substrate that is always covered by the print.
    x, y, width, height, _ = SHAPES[kind][2]
    noise[y:y + height, x:x + width] = 0
    arr[:, :, :3] = np.clip(arr[:, :, :3].astype('float32') + noise, 0, 255)
    texture = Image.fromarray(arr)
    if not acrylic:
        texture = texture.quantize(160, dither=Image.Dither.NONE)
    texture.save(OUT / f'{kind}.png', optimize=True)


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    selected = sys.argv[2:] or list(SHAPES)
    for key in selected:
        height, depth, _ = SHAPES[key]
        paint(key, height, depth)
