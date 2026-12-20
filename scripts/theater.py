"""Paint the original offline miniature. Run with Python 3 and Pillow.

All the cutouts use the same 320 by 200 registration marks, including the
animated details. Pack them into one sheet in painter's order (src/theater.rs).
No external artwork, fonts or game data are used.
"""

from functools import lru_cache
from math import cos, hypot, pi, sin, sqrt
from pathlib import Path
from random import Random

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[1] / 'assets' / 'theater'
RNG = Random(413)
rand, pick = RNG.randint, RNG.choice


@lru_cache(None)
def rgb(color):
    return tuple(bytes.fromhex(color)) if isinstance(color, str) else color


def mix(a, b, t):
    t = max(0, min(1, t))
    return tuple(round(x + (y - x) * t) for x, y in zip(rgb(a), rgb(b)))


def ramp(stops, t):
    for (i, a), (j, b) in zip(stops, stops[1:]):
        if t <= j:
            return mix(a, b, (t - i) / (j - i))
    return rgb(stops[-1][1])


class Layer:
    def __init__(self, w=320, h=200):
        self.im = Image.new('RGBA', (w, h))
        self.pen = ImageDraw.Draw(self.im)

    def bar(self, color, x, y, w=1, h=1):
        if w > 0 and h > 0:
            self.pen.rectangle((x, y, x + w - 1, y + h - 1), rgb(color))

    def line(self, color, *points):
        self.pen.line(points, rgb(color))

    def poly(self, color, *points):
        self.pen.polygon(points, rgb(color))

    def oval(self, color, x, y, w, h):
        self.pen.ellipse((x - w, y - h, x + w, y + h), rgb(color))

    def light(self, x, y, radius, color, power):
        haze = Layer(2 * radius + 1, 2 * radius + 1)
        for r in range(radius, 0, -1):
            opacity = round(power * (1 - r / (radius + 1)) ** 2)
            haze.oval((*rgb(color), opacity), radius, radius, r, r)
        self.im.alpha_composite(haze.im, (x - radius, y - radius))


def cloud(p, x, y, width, height, shades):
    """Scalloped banks with a sunlit leading edge and a wind-sheared base."""
    edge, middle, base = shades
    knots = [(x, 2)]
    for i in range(1, 9):
        r = max(2, round(height * sin(pi * i / 10) * rand(45, 110) / 100))
        knots.append((x + round(width * i / 10), r))
    for dx, dy, col in [(0, 0, edge), (2, 2, middle), (0, 4, base)]:
        for cx, r in knots:
            if r <= dy:
                continue
            p.oval(col, cx + dx, y, max(r, width // 14), r - dy)
        p.bar(col, x - 2 * dy - 3, y, width + 3 * dy, 2)
    for i in range(1, height):
        inset = round(width * .18 * (i / height) ** 2)
        p.bar(base, x + inset - 5 + round(3 * sin(i * .7)), y + i, width - 2 * inset)
    for i in range(8):
        p.bar(pick(shades), x + rand(-8, width), y + rand(2, height), rand(4, 16))


def sky():
    p = Layer()
    sunset = [(0, '191d54'), (26, '574794'), (56, 'bd6294'),
              (82, 'ff9573'), (110, 'ffdd8c'), (126, 'fff8b2')]
    for y in range(127):
        col = ramp(sunset, 2 * (y // 2))
        for x in range(320):
            glow = max(0, 1 - hypot(x - 211, y - 63) / 122)
            p.bar(mix(col, 'ffbd7a', round(glow ** 2 * 22) / 24), x, y)
    for _ in range(144):
        x, y = rand(0, 319), rand(0, 57)
        p.bar(mix(p.im.getpixel((x, y)), 'fff8ee', rand(2, 9) / 10), x, y)
    for x, y in [(36, 33), (67, 14), (135, 38), (189, 15), (262, 26), (288, 11)]:
        p.bar('f8c4a9', x - 1, y, 3)
        p.bar('f8c4a9', x, y - 1, 1, 3)
        p.bar('fff7de', x, y)
        p.light(x, y, 6, 'ffc8a0', 110)
    # The upper sky holds a falling star and a very distant crescent.
    for i in range(38):
        p.bar(mix('ffe8bf', '615091', i / 38), 142 + i, 26 - i // 2)
    p.bar('fffced', 141, 26, 3)
    p.light(142, 26, 8, 'ffecbd', 135)
    moon = Layer()
    moon.oval('ffdcb6', 55, 34, 6, 6)
    moon.oval((0, 0, 0, 0), 53, 32, 6, 6)
    p.im.alpha_composite(moon.im)
    for radius, power in [(74, 198), (49, 220), (37, 210)]:
        p.light(212, 56, radius, 'ffca77', power)
    p.oval('ffdb8d', 212, 56, 31, 31)
    for i in range(-30, 31):
        r = round(sqrt(30 ** 2 - i ** 2))
        p.bar(mix('ffffed', 'ffe298', (i + 30) / 60), 212 - r, 56 + i, 2 * r + 1)
    for x, y, r in [(193, 46, 4), (198, 40, 2), (202, 44, 1), (231, 60, 3), (225, 66, 2)]:
        p.oval('fff0c0', x, y, r, r)
    for i in range(22):
        y, x = rand(41, 94), rand(0, 291)
        p.bar(mix(p.im.getpixel((x, y)), 'ffd8a3', 0.47), x, y, rand(6, 31))
    rose = ('ffbb93', 'ef8690', 'aa5f91')
    peach = ('ffdc9f', 'ffb37d', 'ec8983')
    cloud(p, -20, 62, 93, 19, rose)
    cloud(p, 244, 59, 93, 21, rose)
    cloud(p, 116, 77, 74, 10, peach)
    cloud(p, 211, 81, 112, 16, peach)
    cloud(p, 0, 85, 132, 15, peach)
    for x, y, w in [(179, 66, 30), (168, 64, 29), (224, 54, 38), (231, 52, 13),
                    (131, 59, 21), (151, 85, 62), (180, 89, 54), (43, 50, 28)]:
        p.bar('ffd294', x, y, w)
        p.bar('ffe6a3', x + 3, y - 1, w // 2)
    return p


def ridges(p):
    ranges = [
        ('ca7491', 'f19b82', [(0, 72), (40, 89), (55, 81), (101, 100), (126, 91),
                              (141, 95), (166, 77), (189, 98), (201, 94), (216, 101),
                              (244, 79), (252, 82), (278, 61), (308, 84), (320, 81)]),
        ('996297', 'cf7b8e', [(0, 73), (42, 78), (68, 92), (111, 112), (155, 94),
                              (177, 105), (195, 100), (213, 111), (243, 101),
                              (262, 92), (278, 95), (306, 71), (320, 80)]),
        ('64538e', '986493', [(0, 78), (35, 99), (51, 95), (83, 106), (120, 115),
                              (143, 110), (185, 118), (198, 113), (211, 119), (230, 116),
                              (251, 101), (279, 108), (320, 79)]),
    ]
    for shade, sun, peaks in ranges:
        for (x, y), (u, v) in zip(peaks, peaks[1:]):
            for i in range(x, u):
                f = (i - x) / (u - x)
                top = round(y + (v - y) * f + sin(i * .64) + rand(-1, 1))
                p.bar(shade, i, top, 1, 127 - top)
                if (y > v) == (x > 210):
                    depth = max(1, round(14 * sin(pi * f) + sin(i * .69) * 3))
                    p.bar(sun, i, top, 1, depth)
                if shade == '64538e':
                    p.bar(shade, i, top - rand(1, 4), 1, 5)
        for i in range(18):
            p.bar(sun, rand(0, 314), rand(112, 124), rand(4, 19))
    for i in range(40):
        p.bar(pick(['ffc794', 'de8c91', 'ffd992']), rand(74, 245), rand(119, 125))
    for y in range(125, 200):
        depth = y - 125
        p.bar(ramp([(0, 'f68c89'), (8, 'a26199'), (36, '3d427f'), (63, '221f47')], depth), 0, y, 320)
        for i in range(15):
            x = rand(2, 317)
            p.bar(pick(['ae6b99', 'cc7997', '5a4a8d', '855697']), x, y, rand(1, 9))
        for i in range(5):
            x = 211 + rand(-10 - depth, 10 + depth)
            p.bar(pick(['ffba83', 'ff9073', 'ffda8a']), x, y, rand(2, 12))
        p.bar('ffefae', 207 + rand(-11, 8), y, rand(2, 14))


def pine(p, x, y, h, dark, lit):
    p.bar(dark, x, y - h, 1, h)
    for i in range(2, round(h * .9)):
        w = round((i + (i % 5) * 2) * .18)
        p.line(dark, (x - w, y - h + i + 2), (x, y - h + i), (x + w, y - h + i + 2))
        if rand(0, 2):
            p.bar(lit, x + (w if x < 160 else -w), y - h + i + 2)


# The watch has a gilded clock in the central bell tower. All of its roofs
# pick up cool skylight on the left and a thin band of sunset on the right.
INK, TILE, SLATE, COPPER, GOLD, IVORY = '262145', '38376d', '555084', 'e37a63', 'ffbc66', 'fff7b8'


def tower(p, x, top, base, r, roof):
    lo, hi, eave = x - r, x + r, top + roof
    p.bar(INK, lo, eave, 2 * r + 1, base - eave)
    p.bar(TILE, lo + 1, eave + 2, r + 2, base - eave - 2)
    p.bar('705286', x + 1, eave + 3, r - 1, base - eave - 3)
    p.bar(COPPER, hi - 2, eave + 3, 2, base - eave - 3)
    p.bar(GOLD, hi, eave + 2, 1, base - eave - 2)
    for y in range(eave + 5, base - 3, 10):
        for i in range(lo + 2, hi - 1, 4):
            color = pick([INK, 'ff944e', GOLD, IVORY])
            p.bar(INK, i - 1, y + 1, 3, 5)
            p.bar(color, i, y, 1, 5)
            p.bar(color, i + 1, y + 1, 1, 4)
        p.bar(SLATE, lo, y + 7, r + 1)
        p.bar(COPPER, x + 1, y + 7, r)
    p.line(INK, (x, top - 5), (x, top + 2))
    p.bar(GOLD, x, top - 5)
    for i in range(roof + 1):
        w = round((r + 2) * (i / roof) ** 1.7)
        p.bar(INK, x - w, top + i, 2 * w + 1)
        p.bar('454781', x - w + 1, top + i, w - 1)
        p.bar('74608f', x + w // 2, top + i, w - w // 2)
        if i % 4 == 3:
            p.bar('6864a3', x - w, top + i, w)
        p.bar(GOLD if i % 4 else COPPER, x + w, top + i)
    p.bar(INK, lo - 2, eave + 1, r * 2 + 5, 2)
    p.bar('927198', lo - 1, eave + 1, r + 2)
    p.bar(GOLD, x + 1, eave + 1, r + 2)
    for i in range(lo + 1, hi, 3):
        p.bar(INK, i, eave + 3, 1, 2)
    if r >= 7:
        p.bar(COPPER, x - 2, top + 6, 5)
        p.bar(GOLD, x, top + 6, 3)


def island(p, x, y, w, h, shades):
    """Upward-facing turf ledges and downward broken basalt columns."""
    dark, mid, lit, grass = shades
    for i in range(-w, w + 1):
        profile = 1 - (abs(i) / w) ** 1.5
        r = round(h * profile * (.78 + .15 * cos(i * .37) + .07 * sin(i * 1.41)))
        if i % 5 == 0 or i == -w:
            color = pick([dark, mid, dark])
        p.bar(color, x + i, y, 1, r)
        if i % 5 == 4:
            p.bar(lit, x + i, y, 1, r // 2)
        if i % 4 == 0:
            p.bar(mid, x + i, y, 3, rand(2, 5))
        if i % 3 == 1:
            p.bar(grass, x + i - 2, y - 1, 4, rand(1, 3))
    for i in range(w // 4):
        p.bar(mid, x + rand(-w, w), y + rand(4, h), rand(1, 2), rand(1, 2))


def citadel():
    p = Layer()
    island(p, 100, 91, 58, 31, ('343268', '49447e', 'a66695', 'fd9967'))
    for x in range(50, 153, 3):
        pine(p, x, 91, rand(5, 22), TILE, '96648e')
    # Outer bailey, rose windows and clock tower.
    for t in [(69, 44, 90, 5, 14), (86, 31, 86, 5, 16), (129, 40, 87, 4, 12),
              (119, 48, 91, 7, 12), (103, 19, 85, 9, 24)]:
        tower(p, *t)
    p.line(INK, (103, 19), (103, 9))
    p.bar(GOLD, 103, 9)
    p.bar(GOLD, 102, 10, 3)
    for r, col in [(9, INK), (8, COPPER), (7, GOLD), (6, INK), (5, 'bc625d')]:
        p.oval(col, 103, 55, r, r)
    for x, y in [(103, 50), (108, 55), (103, 60), (98, 55)]:
        p.bar(IVORY, x, y)
    p.line(IVORY, (100, 52), (103, 55), (105, 52))
    p.light(103, 55, 8, 'ff9759', 145)
    # Pitched hall, two lantern galleries and three gatehouse turrets.
    p.bar(INK, 72, 72, 62, 17)
    p.poly('6f558a', (68, 73), (84, 62), (117, 62), (134, 73))
    for i in range(5):
        p.bar(TILE, 84 - i * 3, 63 + i * 2, 34 + 6 * i)
        p.bar(COPPER, 117 + i * 3, 63 + i * 2, 3)
    p.bar(GOLD, 84, 62, 37)
    for x in range(79, 134, 5):
        p.bar(SLATE, x - 1, 75, 4, 13)
        p.bar(INK, x, 76, 3, 10)
        p.bar(GOLD, x + 1, 76, 1, 7)
        p.bar(IVORY, x + 2, 77, 1, 4)
    for t in [(61, 55, 91, 5, 14), (79, 43, 88, 7, 17),
              (140, 51, 91, 5, 16), (121, 58, 89, 5, 11)]:
        tower(p, *t)
    p.bar(TILE, 53, 86, 96, 6)
    p.bar(COPPER, 53, 86, 96)
    p.bar(INK, 56, 88, 90, 3)
    for i in range(54, 150, 4):
        p.bar(SLATE, i, 84, 2, 7)
        p.bar(GOLD, i, 84, 2)
    for i in [48, 52, 57, 64, 74, 134, 143, 150, 153]:
        pine(p, i, 93, rand(6, 12), INK, '9e6382')
    for i, r in [(90, 7), (111, 3)]:
        p.oval(INK, i, 86, r + 1, r + 2)
        p.bar(INK, i - r, 86, 2 * r + 1, 6)
        p.oval('f58358', i, 86, r - 1, r)
        p.oval(IVORY, i, 87, r - 2, r - 1)
        p.bar(IVORY, i - r + 1, 87, 2 * r - 1, 4)
        for j in range(42):
            w = r + max(0, (j - 35) // 2)
            col = mix('f1f5fa', '8196e2', min(j / 13, (43 - j) / 14))
            p.bar(col, i - w, 91 + j, 2 * w)
            p.bar('75bede', i - w, 91 + j, 2)
            p.bar('ace6eb', i + w - 2, 91 + j, 2)
        for j in range(r + 3):
            p.oval(pick(['e9eaff', 'bce4fc']), i + rand(-r - 3, r + 3), rand(131, 133), rand(2, 4), rand(1, 4))
        for j in range(6):
            p.bar('e7e1ff', i + rand(-2 * r, r), rand(134, 137), rand(2, 8))
        p.light(i, 89, r * 2, 'ffe797', 172)
        p.light(i, 132, r * 2, 'b4deff', 170)
    return p


def reflection(city):
    # Fold the two streams and the spires into the lake. Keep this detached
    # from the lake plate so it tracks the island as the viewpoint moves.
    p = Layer(128, 24)
    ripples = Random(77)
    for y in range(24):
        dx = round(2 * sin(y * 1.68))
        for x in range(0, 128, 3):
            if ripples.random() < .27:
                continue
            u = x + 38 + dx
            col = city.getpixel((u, 128 - y * 4))
            if col[3] > 210:
                p.bar((*mix(col, '5a427a', .17), 124 - y * 4), x, y, ripples.randint(2, 6))
    return p.im


def banks():
    p = Layer()
    for x in [*range(0, 72, 3), *range(248, 320, 3)]:
        h = round(9 + (abs(160 - x) - 88) * .36)
        pine(p, x, 133, h + rand(-7, 6), '41407b', '79598b')
    for x in [*range(0, 68, 4), *range(259, 320, 4)]:
        h = round(12 + (abs(160 - x) - 88) * .52)
        pine(p, x, 139, h + rand(-7, 10), '24275a', '53457d')
    for x in range(320):
        width = min(x, 319 - x)
        if width < 74:
            rim = 127 + width // 7 + rand(-1, 1)
            p.bar('262451', x, rim, 1, 12 - width // 7)
            p.bar('64569b', x, 139 - width // 33, rand(1, 8))
    return p


NIGHT, BARK, WOOD, HONEY = '12142c', '34213b', '784159', 'f29157'


def jetty():
    p = Layer()
    # Ropes sag toward the small bollards framing the view of the landing.
    for side in [(8, 49, 84, 131), (218, 264, 306)]:
        for a, b in zip(side, side[1:]):
            for x in range(a, b):
                y = round(146 + 8 * sin(pi * (x - a) / (b - a)))
                p.bar(NIGHT, x, y, 1, 2)
                if x % 3:
                    p.bar(WOOD, x, y)
        for x in side:
            p.bar(NIGHT, x - 3, 141, 7, 20)
            p.bar(WOOD, x - 2, 142, 2, 18)
            for y in (141, 144, 147):
                p.bar(NIGHT, x - 4, y, 9, 2)
                p.bar(HONEY, x - 3, y, 7 if y == 141 else 3)
    for x in (49, 264):
        p.bar(NIGHT, x - 1, 127, 4, 33)
        p.bar('9c5351', x - 1, 134, 1, 25)
        p.poly(NIGHT, (x - 7, 122), (x + 7, 122), (x + 4, 136), (x - 4, 136))
        p.bar(NIGHT, x - 6, 134, 13, 2)
        p.bar('fa6535', x - 4, 123, 9, 10)
        p.bar(GOLD, x - 3, 124, 7, 8)
        p.bar(IVORY, x - 1, 125, 3, 7)
        p.bar('ffffed', x, 126, 1, 4)
        p.poly(NIGHT, (x - 8, 122), (x, 116), (x + 8, 122))
        p.line(WOOD, (x - 7, 121), (x, 116), (x + 3, 121))
        p.bar(NIGHT, x - 1, 114, 3, 4)
        p.bar(GOLD, x - 1, 114, 2)
        p.bar(HONEY, x - 5, 122, 11)
        p.bar(HONEY, x - 4, 134, 9)
        p.light(x, 128, 26, 'ff7d31', 150)
        p.light(x, 129, 11, 'ffbd4f', 144)
    p.bar(NIGHT, 0, 159, 320, 41)
    p.bar('9e5556', 0, 159, 320, 10)
    p.bar('edad64', 0, 159, 320, 2)
    p.bar('633147', 0, 166, 320, 4)
    for i in range(210):
        x, y = rand(0, 319), rand(160, 169)
        p.bar(pick([WOOD, 'cf705d', 'b85f52']), x, y, rand(2, 9))
    for x in range(0, 335, 16):
        offset = round((x - 165) * .05)
        p.line(BARK, (x, 159), (x + offset, 169))
        p.bar(HONEY, x + offset + 1, 168, 13)
        p.bar(BARK, x + offset + 2, 166, 2)
        p.bar('4a2947', x + offset, 170, 15, rand(2, 4))
        if x % 64 == 0:
            p.bar(BARK, x + offset, 170, 6, 20)
            p.bar(WOOD, x + offset, 172, 1, 13)
    return p


def traveler():
    p = Layer()
    # Heavy boots, a wind-swept indigo coat and a brass shoulder clasp.
    p.oval('361a3bd0', 172, 164, 17, 2)
    for x in (163, 172):
        p.bar(NIGHT, x, 154, 6, 11)
        p.bar(NIGHT, x - 2, 162, 7, 3)
        p.bar(WOOD, x, 157, 2, 5)
        p.bar(HONEY, x - 1, 161, 2)
    p.poly(NIGHT, (164, 138), (177, 138), (187, 157), (180, 156),
           (183, 160), (173, 159), (165, 161), (157, 158))
    p.poly('294372', (165, 141), (176, 142), (182, 154),
           (175, 150), (180, 157), (165, 159), (159, 157))
    p.poly('306083', (166, 142), (171, 148), (163, 157), (160, 156))
    p.line('6dafa7', (164, 142), (159, 156), (163, 157))
    p.poly(NIGHT, (169, 146), (170, 153), (166, 159), (174, 158))
    p.line(HONEY, (158, 157), (163, 159), (179, 158))
    p.line('bf7554', (172, 143), (161, 153))
    p.oval(GOLD, 170, 145, 2, 2)
    p.oval(IVORY, 170, 145, 1, 1)
    # The front of the hood is in shadow. A curl, gold lining and a pair
    # of warm eyes keep the profile legible against the distant mountains.
    p.poly(NIGHT, (158, 134), (159, 130), (164, 124), (172, 121),
           (180, 122), (185, 126), (179, 126), (181, 134), (178, 140),
           (162, 141), (159, 138))
    p.poly('254672', (160, 131), (165, 124), (172, 122), (178, 123),
           (183, 125), (176, 125), (179, 134), (176, 138), (163, 138))
    p.poly('497c91', (160, 131), (166, 124), (172, 122), (178, 123),
           (173, 124), (167, 129))
    p.line('ffe3a4', (159, 132), (164, 125), (172, 122), (179, 123))
    p.oval(NIGHT, 165, 135, 6, 5)
    p.line(GOLD, (159, 134), (163, 130), (167, 129), (171, 133))
    p.bar(IVORY, 161, 134, 1, 3)
    p.bar(IVORY, 166, 134, 2, 3)
    p.poly('832039', (161, 138), (179, 137), (180, 141), (171, 145), (160, 142))
    p.line('ff563b', (161, 139), (170, 140), (178, 138), (176, 141), (169, 143), (161, 141))
    p.bar('ff9361', 161, 139, 6)
    p.bar('ff6c44', 166, 141, 10)
    return p


def trees():
    """Two gnarled silhouettes frame the nearest edge of the miniature."""
    p = Layer()
    for right in (False, True):
        side = Layer(90, 200)
        offset = 11 if right else 0
        side.poly(NIGHT, (0, 43), (13, 61), (12, 81), (17, 103),
                  (27, 97), (41, 77), (30, 104), (19, 115), (22, 151),
                  (34, 168), (53, 180), (0, 184))
        side.line('443052', (8, 63), (13, 97), (12, 117), (16, 151), (23, 164))
        side.line('604065', (18, 117), (20, 150), (27, 162))
        side.poly(NIGHT, (0, 0), (49, 0), (23, 9), (12, 21), (10, 46),
                  (27, 32), (49, 29), (28, 36), (9, 64), (0, 99))
        for x, y, w in [(0, 15, 27), (23, 6, 18), (42, 0, 14), (51, 0, 13),
                        (6, 44, 19), (26, 30, 12), (38, 30, 8), (3, 87, 14),
                        (35, 83, 12), (21, 93, 9), (6, 140, 23), (27, 161, 13)]:
            if right and y > 50:
                y -= offset
            for dark, mid, lit in [('2a2853', '434277', '92618d'),
                                   (NIGHT, '20204a', '504177')]:
                for _ in range(24):
                    u, v = x + rand(-w, w), y + rand(-w // 2, w // 2)
                    r = rand(2, max(3, w // 2))
                    side.oval(mid, u, v, r, round(r * .7))
                    side.oval(dark, u - 1, v - 1, r, round(r * .7))
                    for i in range(3):
                        side.bar(pick([lit, mid]), u + r + rand(-1, 2), v + rand(-1, 2), rand(1, 2))
        for x, y in [(8, 51), (17, 46), (23, 34), (30, 33), (49, 9), (54, 4), (42, 84)]:
            for i in range(rand(7, 25)):
                side.bar('232044', x, y + i)
                if i % 2:
                    side.bar('473266', x + pick([-1, 0]), y + i, 2, 2)
        if right:
            p.im.alpha_composite(side.im.transpose(Image.Transpose.FLIP_LEFT_RIGHT), (230, 0))
        else:
            p.im.alpha_composite(side.im)
    return p


def meadow():
    p = Layer()
    for row in range(3):
        for x in range(320):
            edge = (abs(x - 161) / 160) ** 2
            y = round(180 + row * 9 - 18 * edge + 3 * sin(x * .098))
            h = rand(2, 8) + round(edge * rand(1, 9))
            u = x + rand(-5, 5)
            p.bar(NIGHT, x, y, 1, 200 - y)
            p.poly(pick([NIGHT, '222247', '273359', '303561']), (x - 1, y + 4), (u, y - h), (x + 1, y))
            if rand(0, 6) == 0:
                p.line('6786a0', (x, y - h // 2), (u, y - h))
            if rand(0, 8) == 0:
                col, high = pick([('c45864', 'ffaf61'), ('e28a44', 'ffe78e'),
                                  ('5954a0', 'ae82c6')])
                p.bar(col, u - 1, y - h - 1, 3, 2)
                p.bar(high, u, y - h - 2, 2, 2)
    return p


def sprites(sheet):
    """Eight phases of flowing cloth, falling water and wing beats."""
    p = Layer(512, 464)
    for i in range(8):
        angle = i * pi / 4
        for x in range(32):
            f = x / 32
            wave = sin(x * .27 - angle) * 3.8 * f
            y = 436 + round(6 + wave + 1.4 * sin(f * pi * 2 - angle) * f)
            w = round(5 - 2 * f)
            u = 32 * i + x
            p.bar('951834', u, y, 1, w + 1)
            p.bar('fa432c' if wave < 1 else 'db2b31', u, y, 1, w)
            p.bar('ff9261', u, y)
            if x > 18:
                p.bar('e6312a', u, y + w + (x - 17) // 4, 1, 2)
        for x in range(16):
            y = 456 + round(sin(x * .41 - angle) * x * .11)
            p.bar('dc3346', 16 * i + x, y, 1, 5 - x // 4)
            p.bar('ff8f4b', 16 * i + x, y)
        for x in range(24):
            if x in (0, 15, 16, 23):
                continue
            y = (i * 5 + x * 17) % 40
            p.bar(('fffbe2' if x % 4 else 'ccffff'), 320 + 24 * i + x,
                  148 + y, 1, min(40 - y, 1 + x % 7))
            if x % 2:
                p.bar('fffce5', 320 + 24 * i + x, 187 + rand(-2, 2), 1, rand(1, 3))
        x = 132 + i * 12
        dy = round(3 * sin(angle))
        p.line(INK, (x, 457 + dy), (x + 3, 456 + dy // 2), (x + 5, 458),
               (x + 7, 456 + dy // 2), (x + 10, 457 + dy))
        p.bar(INK, x + 4, 457, 3)
    p.light(371, 403, 3, 'fff991', 200)
    p.bar('fffae1', 371, 400, 1, 7)
    p.bar('fffae1', 369, 403, 5)
    p.light(380, 404, 4, 'ffb92f', 212)
    p.bar('fffdb0', 380, 404)
    p.light(404, 416, 16, 'ffbc43', 176)
    p.bar('fffbe0', 420, 401, 5)
    p.bar('ffefaf', 422, 400, 1, 3)
    sheet.alpha_composite(p.im)


def palette(sheet, kind):
    # Repaint the dusk lighting in teal, vermilion and handheld olive.
    moss = ['111f24', '263c39', '43593f', '657948', '939f53', 'bdc66e', 'dfe89a', 'f7fab8']

    @lru_cache(None)
    def shade(pixel):
        r, g, b, a = pixel
        value = (.27 * r + .55 * g + .18 * b) / 255
        if kind == 'olive':
            return (*rgb(moss[min(7, int(value * 8.2))]), a)
        if kind == 'teal':
            # Keep the sunset reflected in the gold, scarf and lanterns.
            amount = min(1, max(0, (b - g + 18) / 38))
            color = ramp([(0, '0a1020'), (.25, '1d495e'), (.5, '218793'),
                          (.73, '84e8d9'), (1, 'ffffcf')], value)
        else:
            amount = .9
            color = ramp([(0, '0b1021'), (.20, '292048'), (.45, '7f285f'),
                          (.66, 'ed5261'), (.83, 'ffa15a'), (1, 'ffeeb3')], value)
        return (*mix(pixel, color, amount), a)

    output = Image.new('RGBA', sheet.size)
    pixels = sheet.load()
    output.putdata([shade(pixels[x, y]) if pixels[x, y][3] else (0, 0, 0, 0)
                    for y in range(sheet.height) for x in range(sheet.width)])
    return output


def atlas():
    background = sky()
    ridges(background)
    sheet = Image.new('RGBA', (512, 464))
    sheet.paste(background.im, (0, 0))
    city = citadel().im
    sheet.paste(city.crop((0, 0, 176, 148)), (320, 0))
    sheet.paste(banks().im.crop((0, 72, 320, 144)), (0, 364))
    sheet.paste(reflection(city), (92, 368))
    sheet.paste(jetty().im.crop((0, 100, 320, 200)), (0, 200))
    sheet.paste(traveler().im.crop((148, 119, 196, 167)), (320, 400))
    tree = trees().im
    sheet.paste(tree.crop((0, 0, 90, 200)), (320, 200))
    sheet.paste(tree.crop((230, 0, 320, 200)), (410, 200))
    sheet.paste(meadow().im.crop((0, 136, 320, 200)), (0, 300))
    sprites(sheet)
    result = Image.new('RGBA', (1024, 928))
    result.paste(sheet, (0, 0))
    for name, pos in [('teal', (512, 0)), ('crimson', (0, 464)), ('olive', (512, 464))]:
        result.paste(palette(sheet, name), pos)
    return result


if __name__ == '__main__':
    OUT.mkdir(exist_ok=True)
    atlas().save(OUT / 'landing.png', optimize=True)
