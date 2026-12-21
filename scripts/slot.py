"""Render the original cradle, lip and lighting atlas with Pillow and NumPy.

Work at 3x and filter down to 2x. The cartridge enters at y=43. Both metal
edges meet there so the scissor line stays hidden at fractional scales.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

OUT = Path(__file__).resolve().parents[1] / 'assets' / 'gallery'
S = 3
SIZE = (480 * S, 108 * S)
GOLD = '765135 cd9755 ffe5a6 ac7236 7f572d f1ca86 896038'
RNG = np.random.default_rng(777)


def plate(canvas, box, ramp, radius=0, *, horizontal=False, grain=0, soft=0):
    mask = Image.new('L', SIZE)
    pen = ImageDraw.Draw(mask)
    points = [round(c * S) for c in box]
    if len(points) == 4:
        pen.rounded_rectangle(points, radius=radius * S, fill=255)
    else:
        pen.polygon(points, fill=255)
    if soft:
        mask = mask.filter(ImageFilter.GaussianBlur(S * soft))
    x, y, r, b = mask.getbbox()
    axis = points[::2] if horizontal else points[1::2]
    pos = np.arange(x, r) if horizontal else np.arange(y, b)
    colors = np.array([tuple(bytes.fromhex(h)) for h in ramp.split()])
    stops = np.linspace(min(axis), max(axis), len(colors))
    gradient = np.stack([np.interp(pos, stops, v) for v in colors.T], axis=-1)
    data = np.broadcast_to(gradient[None, :] if horizontal else gradient[:, None], (b-y, r-x, 3))
    if grain:
        data = data + RNG.normal(0, grain, (b-y, r-x, 1))
    canvas.paste(Image.fromarray(np.uint8(data.clip(0, 255))), (x, y), mask.crop((x, y, r, b)))


def save(canvas, name):
    canvas.resize((960, 216), Image.Resampling.LANCZOS).save(OUT / f'{name}.png', optimize=True)


# Recessed well, spring fingers, guide rails and the shadow on the gallery floor.
tray = Image.new('RGBA', SIZE)
plate(tray, [36, 62, 444, 62, 470, 87, 10, 87], '130e0b 030305', soft=7)
plate(tray, [52, 7, 428, 7, 472, 58, 472, 77, 8, 77, 8, 58], '504d48 19181b', grain=5)
plate(tray, [52, 7, 428, 7, 472, 58, 8, 58], 'b3afa3 726e62 4b4842 242327', grain=6)
plate(tray, [52, 7, 428, 9], GOLD, 1, horizontal=True)
plate(tray, [74, 13, 406, 13, 432, 47, 48, 47], GOLD, horizontal=True)
plate(tray, [75, 15, 405, 15, 427, 45, 53, 45], '19181b 08080b 363236')
plate(tray, [78, 19, 402, 19, 415, 44, 65, 44], '020203 09090c')
for i in range(38):
    x = 89 + i * 8
    plate(tray, [x, 30, x+5, 42], '352711 886439 edcf84 584120 261b14', 1)
for i in range(4):
    x = 23 + i * 6
    for a, d in [(x, 1), (480-x, -1)]:
        plate(tray, [a, 49, a+25*d, 17, a+28*d, 17, a+3*d, 49], '393734 191a19')
for x in [75, 405]:
    plate(tray, [x-5, 9, x+5, 9, x, 13], 'fae1ab b48a55')
save(tray, 'cradle')

face = Image.new('RGBA', SIZE)
plate(face, [8, 58, 472, 89], '3a3834 59544c 272627 202125 4a4742 29292d', 9, horizontal=True, grain=5)
plate(face, [14, 83, 466, 85], GOLD, 1, horizontal=True)
plate(face, [46, 43, 434, 43, 471, 58, 9, 58], '242428 54504a 373435 131416', grain=5)
plate(face, [47, 43, 433, 45], GOLD, 1, horizontal=True)
plate(face, [15, 58, 465, 60], GOLD, 1, horizontal=True)
for cx in [33, 447]:
    plate(face, [cx-5, 67, cx+5, 77], '0a0908 857459', 5)
    plate(face, [cx-4, 68, cx+4, 76], '8e8270 221f1c', 4)
    plate(face, [cx-2, 71, cx+2, 73], '161414')
for x in [53, 351]:
    plate(face, [x, 71, x+76, 73], '171718 716956', 1)
save(face, 'lip')

# Top row of power.png contains three defocused gallery walls and one soft
# contact shadow. Crossfade to the matching wall as the empty case recedes.
atlas = Image.new('RGBA', (768, 480))
for i, theme in enumerate(['night', 'ivory', 'walnut']):
    wall = Image.open(OUT / f'{theme}.jpg').resize((192, 96), Image.Resampling.LANCZOS)
    atlas.paste(wall.filter(ImageFilter.GaussianBlur(1.5)), (i * 192, 0))
shadow = Image.new('RGBA', (192, 96))
ImageDraw.Draw(shadow).rounded_rectangle((18, 11, 174, 85), radius=8, fill=(10, 6, 8, 255))
atlas.paste(shadow.filter(ImageFilter.GaussianBlur(5)), (576, 0))

# Eight small inlays share the same brass housing. Left column is the unlit
# faceplate and right column is the luminous lens with its spill on the enamel.
for i, (enamel, led, hot) in enumerate([
    ('c27154 902c27 4b1519 9e4032', 'ff762b', 'fff1a5'),  # FC
    ('bcbdb8 777979 4d5054 888982', 'fa3323', 'ffd4ac'),  # NES
    ('dfddc6 b3b1a1 867f72 b3b09b', 'abe248', 'f3ffc3'),  # GB
    ('7bd4bd 207a78 134143 368883', '28e0c3', 'c4fff8'),  # GBC
    ('968fda 584c94 272448 4a427c', '6dbbff', 'e3fcff'),  # GBA
    ('d0cedc 8a869e 49445b 9c98ad', 'b98cff', 'f2e6ff'),  # SNES
    ('dfd7ca b1a797 6c352a 9a8f80', 'ff8a38', 'fff0cc'),  # PCE
    ('9ca8b0 4f5c68 232d36 697885', '4ef0c8', 'e2fff7'),  # WSwan
]):
    bezel = Image.new('RGBA', SIZE)
    radius = [4, 1, 3, 7, 9, 8, 2, 6][i]
    plate(bezel, [147, 61, 333, 82], '0e0d0e 151417 928372', radius)
    plate(bezel, [149, 63, 331, 80], enamel, radius, grain=3)
    for side in [-1, 1]:
        for k in range([2, 5, 2, 3, 4, 4, 3, 3][i]):
            x = 240 + side * (49 + k * 8)
            slope = [-3, 0, -5, 0, 4 * side, 0, 2 * side, -3 * side][i]
            material = [GOLD, '1b1c20', '823953 492033', '97fff2 309a90', '262142 796eb7', '5a4f78 9e92c4', 'c9693b 5b2618', '284752 6ab7b2'][i]
            plate(bezel, [x-2, 67, x+2, 67, x+2+slope, 76, x-2+slope, 76], material, horizontal=True)
    plate(bezel, [202, 64, 278, 79], '090909 181715 776747', 7)
    plate(bezel, [204, 66, 276, 77], '090a0d 27252a', 5)
    plate(bezel, [214, 70, 266, 73], '241e1c 62564a', 2)
    glow = Image.new('RGBA', SIZE)
    for blur, color, pad in [(3, led, 2), (1, led, 1), (0, hot, 0)]:
        plate(glow, [214-pad, 70-pad, 266+pad, 73+pad], color, 2+pad, soft=blur)
    for column, layer in enumerate([bezel, glow]):
        crop = layer.crop((144*S, 60*S, 336*S, 84*S))
        atlas.paste(crop.resize((384, 48), Image.Resampling.LANCZOS), (column * 384, 96 + i * 48))
atlas.save(OUT / 'power.png', optimize=True)
