"""Paint an empty cartridge cradle, with separate rear tray, front lip and LED.
Run with Python 3, Pillow and numpy. All parts are original procedural art.
"""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

OUT = Path(__file__).resolve().parents[1]/'assets'/'gallery'
S=3
W,H=480*S,108*S
A=(W,H)

def shape(box,rad=0):
    mask=Image.new('L',A)
    pen=ImageDraw.Draw(mask)
    coords=[int(c*S) for c in box]
    if len(coords)==4:
        pen.rounded_rectangle(coords,radius=rad*S,fill=255)
    else:
        pen.polygon(coords,fill=255)
    return mask

def plate(canvas,box,ramp,rad=0,*,horizontal=False,grain=0,soft=0):
    mask=shape(box,rad)
    if soft:mask=mask.filter(ImageFilter.GaussianBlur(S*soft))
    extent=(box[::2] if horizontal else box[1::2])
    length=W if horizontal else H
    colors=np.array([tuple(bytes.fromhex(h)) for h in ramp.split()])
    gradient=np.array([np.interp(np.arange(length),np.linspace(min(extent)*S,max(extent)*S,len(colors)),v) for v in colors.T]).T
    field=np.broadcast_to(gradient[None,:,:] if horizontal else gradient[:,None,:],(H,W,3))
    if grain:
        field=field+np.random.default_rng(777).normal(0,grain,(H,W,1))
    canvas.paste(Image.fromarray(np.uint8(field.clip(0,255))),mask=mask)

def write(im,name):
    im.resize((W*2//3,H*2//3),Image.Resampling.LANCZOS).save(OUT/f'{name}.png',optimize=True)

gold='715439 c29654 ffdf8b a76e31 816035 fed491 966636'
tray=Image.new('RGBA',A)
plate(tray,[38,57,439,57,478,87,2,87],'070609 000000',soft=8)
plate(tray,[52,7,428,7,472,58,472,81,8,81,8,58],'504d48 27272c 1b1b20 151417',grain=7)
plate(tray,[52,7,428,7,472,58,8,58],'9c9b93 605e55 45423d 242327',grain=7)
plate(tray,[52,7,428,9],gold,1,horizontal=True)
plate(tray,[69,14,411,14,438,48,42,48],gold,horizontal=True)
plate(tray,[70,16,410,16,432,45,48,45],'19181b 08080b 141417')
plate(tray,[80,19,400,19,418,42,62,42],'020203 050507')
for i in range(38):
    x=89+i*8
    plate(tray,[x,30,x+5,40],'352711 b2935d 4c391f',1)
for i in range(4):
    x=23+i*6
    plate(tray,[x,49,x+25,17,x+28,17,x+3,49],'393734 191a19')
    plate(tray,[480-x,49,455-x,17,452-x,17,477-x,49],'393734 191a19')
write(tray,'cradle')
face=Image.new('RGBA',A)
plate(face,[8,58,472,89],'3a3834 565147 272627 202125 45423c 29292d',9,horizontal=True,grain=6)
plate(face,[14,83,466,85],gold,1,horizontal=True)
plate(face,[46,43,434,43,471,58,9,58],'242428 54504a 373435 131416',grain=5)
plate(face,[47,43,433,45],gold,1,horizontal=True)
plate(face,[15,58,465,60],gold,1,horizontal=True)
for cx in [33,447]:
    plate(face,[cx-5,67,cx+5,77],'0a0908 857459',5)
    plate(face,[cx-4,68,cx+4,76],'736b5e 221f1c',4)
    plate(face,[cx-2,71,cx+2,73],'161414')
plate(face,[207,65,273,78],'050504 817051',7)
plate(face,[209,67,271,76],'0f1012 252121',5)
plate(face,[214,70,266,73],'433328 805f3c',2)
write(face,'lip')
lamp=Image.new('RGBA',A)
for blur,color in [(10,'fd901c'),(4,'ffb144'),(1,'ffda7d'),(0,'fff4c7')]:
    plate(lamp,[214,70,266,73],color,2,soft=blur)
write(lamp,'power')
