"""Repaint the original Pocket Museum material atlases. Requires Pillow and NumPy.

    python scripts/exhibits.py /path/to/GizletSans-Bold.ttf

Each atlas has a front, back and spine in one row, with the socket and top
below. Monochrome plastic takes the collection colour in the shader. The GBC
has a separate circuit board on the right that moves behind the acrylic.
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
    'nes': (660, 84, (219, 39, 328, 442, 6)),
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
        self.rect(x, y, w, h, '#394538')
        for i in range(32):
            self.rect(x + int(i * w / 32) + 2, y, round(w / 32) - 4, h, ['#654523', '#e1ac56', '#ffdf95', '#a37736'], 1)

    def inset(self, x, y, w, h, r):
        self.rect(x, y + 3, w, h, '#ffffff62', r)
        self.rect(x, y - 3, w, h, '#00000082', r)
        self.rect(x + 3, y + 1, w - 6, h - 4, [86, 128, 148, 165], r - 2)

    def barcode(self, x, y, w, h):
        rng = np.random.default_rng(1989)
        end = x + w
        while x < end - 4:
            n = int(rng.integers(1, 5))
            self.rect(x, y, n, h, INK)
            x += n + int(rng.integers(1, 5))

    def star(self, x, y, r, color):
        self.pen.polygon([(x, y - r), (x + 3, y - 3), (x + r, y), (x + 3, y + 3), (x, y + r), (x - 3, y + 3), (x - r, y), (x - 3, y - 3)], color)

    def paper(self, frame):
        x, y, w, h, r = frame
        self.rect(x, y, w, h, ['#f8f3dc', '#fff8dc', '#e5cea2'], r)
        # Guilloche lines surround the accession number on an unillustrated card.
        for i in range(20):
            self.pen.line([(x + u, y + h * (.56 + i * .012 + .045 * math.sin(.025 * u + .2 * i))) for u in range(0, w, 3)], '#b5814035')
        top = int(.18 * h)
        self.rect(x, y, w, top, '#173c38', r)
        self.rect(x, y + top - r, w, r, '#173c38')
        self.rect(x, y + top, w, 4, GOLD)
        self.text(x + w // 2, y + top // 2, 'P O C K E T   M U S E U M', min(27, round(top * .5), w // 14), CREAM)
        for u in (x + 23, x + w - 23):
            self.star(u, y + top // 2, 10, GOLD)
        self.rect(x + 10, y + 9, w - 20, h - 18, '#a7793f92', 5, 2)
        self.rect(x + 24, y + round(.78 * h), w - 48, 2, '#ac7947')
        self.barcode(x + round(.62 * w), y + round(.83 * h), round(.3 * w), round(.08 * h))


def board():
    p = Panel(600, 684, ('#19362e', '#365149', '#122725'))
    rng = np.random.default_rng(28)
    for i in range(47):
        x = 38 + i * 11
        y = int(rng.integers(48, 490))
        p.pen.line([(x, 18), (x, y), (x + 23, y + 23), (x + 23, 576)], ('#78a482' if i % 3 else '#d8a664'), 3)
        p.medallion(x + 23, 575, 4, '#ffcd78')
    for x, y, w, h, label in [(78, 233, 198, 241, 'ROM  32 M'), (341, 345, 164, 124, 'SRAM'), (84, 74, 157, 93, 'PM  01')]:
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
    p.text(417, 135, '3 V', 22, '#616051')
    p.text(417, 179, '+', 52, '#4d5047')
    p.text(417, 220, 'CR 2025', 19, '#616051')
    p.pins(62, 586, 476, 91)
    return p.image


def shell(kind, back):
    h, _, frame = SHAPES[kind]
    short = h < 400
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
        else:
            y, height = (101, 144) if short else (167, 276)
            p.inset(73, y - 5, 454, height + 10, 10)
            p.rect(78, y, 444, height, ['#293132', '#13191e'], 8)
            p.rect(84, y + 6, 432, height - 12, '#debd83', 5, 2)
            p.text(300, y + height * .22, 'P O C K E T   M U S E U M', 22 if short else 25, GOLD)
            p.text(300, y + height * .81, 'KEEP DRY     /     DO NOT BEND', 16 if short else 19, CREAM)
            for x in (103, 497):
                p.star(x, y + height // 2, 9, GOLD)
            if not short:
                for row in range(4):
                    p.rect(78, 60 + 16 * row, 444, 9, [79, 137, 227], 4)
                for x in (95, 488):
                    p.inset(x, 485, 17, 107, 5)
            p.pins(69, h - 24, 462, 25)
        p.screw(300, h - 62)
        if kind in ('nes', 'fc'):
            for x in (51, 549):
                p.screw(x, 50)
    else:
        if kind in ('gbc', 'gb', 'gba'):
            cy, height, size = (43, 46, 32) if short else (99, 87, 45)
            p.inset(91, cy - height // 2, 418, height, height // 2)
            for x in (12, 521):
                for j in range(3 if short else 5):
                    p.rect(x, cy + (j - (1 if short else 2)) * (12 if short else 17) - 4, 67, 10, [69, 101, 183, 225], 4)
            for dy, color in [(3, 221), (-1, 45), (0, 72)]:
                p.text(300, cy + dy, 'POCKET  ' + kind.upper(), size, color, True)
            if kind == 'gb':
                p.rect(513, 0, 87, 64, 174)
        if kind == 'fc':
            for j in range(4):
                p.rect(20, 9 + j * 9, 560, 8, [78, 114, 219], 3)
            for x in (15, 570):
                p.inset(x, 61, 15, 261, 6)
        if kind == 'nes':
            p.inset(58, 13, 124, 620, 8)
            p.rect(61, 16, 118, 614, 66, 6)
            for j in range(20):
                p.rect(63, 20 + j * 30, 114, 25, [219, 181, 129, 96], 3)
        x, y, w, height, r = frame
        p.inset(x - 11, y - 9, w + 22, height + 19, r + 8)
        p.rect(x - 6, y - 5, w + 12, height + 11, ['#473316', '#f0ce84', '#915a2d', '#fce1a7'], r + 4)
        p.rect(x - 3, y - 2, w + 6, height + 5, '#36291d', r + 2)
        p.paper(frame)
        if kind != 'gba':
            center = y + height + (h - y - height) * .48
            for dy, color in [(3, '#ffffff94'), (0, '#00000080')]:
                p.pen.polygon([(278, center - 7 + dy), (322, center - 7 + dy), (300, center + 12 + dy)], color)
        if short:
            p.pins(71, h - 11, 458, 13)
    if kind == 'gbc':
        a = Image.new('L', (600, h), 255)
        brush = ImageDraw.Draw(a)
        if back:
            brush.rounded_rectangle((42, 37, 558, 649), 22, 97)
            brush.rectangle((106, 501, 494, 559), 255)
            brush.ellipse((279, h - 83, 321, h - 41), 255)
        else:
            brush.rounded_rectangle((42, 27, 558, 651), 28, 124)
            brush.rounded_rectangle((86, 50, 514, 150), 44, 231)
            brush.rounded_rectangle((49, 163, 551, 609), 19, 255)
        p.image.putalpha(a)
    return p.image


def carton(back):
    p = Panel(600, 732, ('#183d3c', '#10292e', '#15242b'))
    if back:
        p.rect(17, 15, 566, 701, GOLD, 3, 2)
        p.text(300, 55, 'P O C K E T    M U S E U M', 24, GOLD)
        p.rect(41, 93, 518, 303, GOLD, 5, 2)
        p.paper((45, 97, 510, 295, 3))
        p.rect(44, 560, 511, 2, GOLD)
        p.rect(353, 594, 198, 90, CREAM, 2)
        p.barcode(366, 604, 172, 68)
        p.text(188, 655, 'ARCHIVE   EDITION', 22, GOLD)
    else:
        p.paper(SHAPES['box'][2])
        p.rect(17, 54, 566, 644, GOLD, 5, 2)
        p.text(372, 29, 'P O C K E T   M U S E U M', 19, CREAM)
        for x in (197, 547):
            p.star(x, 29, 9, GOLD)
        p.rect(45, 713, 510, 2, GOLD)
        for x, color in [(3, '#00000091'), (7, '#ffffff50'), (12, '#00000040')]:
            p.rect(x, 0, 4, 732, color)
    return p.image


def edges(kind, h, d):
    side = Panel(d, h, (81, 158, 173, 135, 146, 87), 1)
    base = Panel(600, d, (116, 94, 130))
    top = Panel(600, d, (145, 198, 170, 188, 145))
    if kind == 'box':
        side = Panel(d, h, ('#132929', '#285350', '#132c30'), 1)
        side.rect(0, 0, d, 83, INK)
        for x in (7, d - 9):
            side.rect(x, 0, 2, h, GOLD)
        for y in (82, h - 86):
            side.rect(0, y, d, 3, GOLD)
        for p in (base, top):
            p.rect(0, 0, 600, d, ['#183936', '#1d4641'])
            p.rect(8, 8, 584, d - 16, GOLD, 3, 2)
            p.text(300, d // 2, 'P O C K E T    M U S E U M', 29, CREAM)
            p.rect(14, d - 18, 572, 3, '#081914')
    else:
        for j in range(6):
            side.rect(7, 22 + j * 10, d - 14, 8, [71, 136, 218], 3)
        for y in (102, h - 81):
            side.inset(11, y, d - 22, 33, 4)
        side.rect(d // 2 - 2, 0, 4, h, '#00000090')
        side.rect(d // 2 + 2, 0, 2, h, '#ffffff75')
        top.rect(0, d // 2 - 2, 600, 4, [77, 132, 221])
        base.rect(31, 10, 538, d - 20, [11, 35, 16], 6)
        base.pins(52, d // 2 - 12, 496, 24)
    return side.image, base.image, top.image


def paint(kind, h, d):
    w = 1200 + d
    acrylic = kind == 'gbc'
    atlas = Image.new('RGBA' if acrylic else 'RGB', (w + 600 * acrylic, h + d), '#777777')
    for back in (False, True):
        atlas.paste(carton(back) if kind == 'box' else shell(kind, back), (600 * int(back), 0))
    for panel, position in zip(edges(kind, h, d), [(1200, 0), (0, h), (600, h)]):
        atlas.paste(panel, position)
    if acrylic:
        atlas.paste(board(), (w, 0))
    # Use the same random grain every build. Leave enough contrast to survive a mip level.
    arr = np.array(atlas)
    noise = np.random.default_rng(h).normal(0, 2.1, (atlas.height, atlas.width, 1))
    arr[:, :, :3] = np.clip(arr[:, :, :3].astype('float32') + noise, 0, 255)
    texture = Image.fromarray(arr)
    if not acrylic:
        texture = texture.quantize(160, dither=Image.Dither.NONE)
    texture.save(OUT / f'{kind}.png', optimize=True)


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for key, (height, depth, _) in SHAPES.items():
        paint(key, height, depth)
