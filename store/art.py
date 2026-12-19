"""Generate gallery plates from the uncaptioned art. Needs Pillow and NumPy."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageOps, ImageFilter
import numpy as np

HERE = Path(__file__).resolve().parent
GALLERY = HERE.parent/'assets'/'gallery'
GALLERY.mkdir(parents=True, exist_ok=True)
HALL = Image.open(HERE/'sources/hall.jpg').convert('L')
Y, X = np.mgrid[0:704,0:1440]
x, y = (X - 720)/720, Y/704
rng = np.random.default_rng(23)
base = np.array(HALL.resize((1440,704)),dtype=float)/255
noise = rng.standard_normal(x.shape)

# A soft, static pool of light. Only the floating motes move each frame.
for name, wall, highlights, floor, trim in [
    ('night', [14,15,18], [108,89,63], [65,61,56], [226,186,107]),
    ('ivory', [241,234,218], [40,32,21], [229,217,192], [160,125,76]),
    ('walnut', [33,20,16], [128,72,35], [103,62,33], [241,166,85]),
]:
    light = np.exp(-x*x/(0.11+0.33*y)) * (1-y**3)
    slats = (np.cos(x*160)+.3*np.cos(x*315))*np.exp(-((abs(x)-.75)/.18)**2)
    beam = np.exp(-x*x/(.016+.30*y*y)) * np.exp(-y*.68)
    f = (.43*base+.13*light+.35*beam+.024*slats)*(1-np.abs(x)**4)
    if name=='ivory': f=(f-.44)*1.64
    if name=='walnut': f+=.024*(np.sin(305*x+1.3*np.sin(y*7))+np.cos(482*x+.9*np.sin(y*9)))
    fade = np.clip((1-y)*4,0,1)*np.clip(y*10+.15,0,1)
    arr=np.array(wall)+(f[...,None]*highlights+noise[...,None]*1.45)*fade[...,None]
    Image.fromarray(np.uint8(np.clip(arr,0,255))).save(GALLERY/(name+'.jpg'),quality=90,optimize=True,subsampling=0)
    # Low elliptical base in its own RGBA layer so framing can track the cartridge.
    yy,xx=np.mgrid[0:228,0:960];u=(xx-480)/424;v=(yy-88)/54
    img=np.zeros((228,960,4));img[:,:,3]=130*np.exp(-u*u*1.7-(v-.99)**2*.82)
    edge=np.sqrt(np.clip(1-u*u,0,1)); bevel=np.exp(-((u+.63)/.15)**2)*.94+np.exp(-((u-.79)/.08)**2)*.86
    material=np.array(floor);gold=np.array(trim)
    def paint(mask,col):
        img[mask,:3]=np.broadcast_to(col, img[:,:,:3].shape)[mask];img[mask,3]=255
    side=(abs(u)<1)&(v>0)&(v-edge<.72)
    paint(side,material*(.53+.25*bevel)[...,None]);paint(side&(v-edge>.62),gold*(.38+.46*bevel)[...,None]);paint(side&(v-edge<.091),gold*(.71+.62*bevel)[...,None]);
    r=np.sqrt(u*u+v*v); grain=rng.standard_normal(r.shape)
    surface=material*(1.1-.18*v-.15*u+.08*bevel)[...,None]+grain[...,None]*2
    paint(r<=1,surface);paint(abs(r-.94)<.007,gold*.72);paint(abs(r-.917)<.003,gold*.61);paint(abs(r-.996)<.008,gold)
    img[:,:,:3]*=(1-.76*np.exp(-u*u*7-v*v*5))[...,None]
    Image.fromarray(np.uint8(np.clip(img,0,255))).resize((768,182),Image.Resampling.LANCZOS).save(GALLERY/(name+'-base.png'),optimize=True)

# Repeated brass engraving for the Store shell.
tile=Image.new('RGBA',(512,512)); d=ImageDraw.Draw(tile)
for y in range(0,513,128):
    for x in range((y//128%2)*128,514,256):
        d.rounded_rectangle((x-44,y-50,x+44,y+50),9,outline=(255,224,161,37),width=4)
        d.rounded_rectangle((x-33,y-22,x+33,y+36),5,outline=(255,224,161,32),width=4)
        d.line((x-20,y-34,x+20,y-34),fill=(255,224,161,45),width=4)
        a=x+128
        for q in (a,a-512):d.polygon([(q-14,y),(q-3,y-4),(q,y-20),(q+3,y-4),(q+14,y),(q+3,y+4),(q,y+20),(q-3,y+4)],fill=(255,224,161,44))
tile.save(HERE/'pattern.png',optimize=True)
icon=Image.open(HERE/'sources/vitrine.jpg').convert('RGB');ImageOps.fit(icon,(768,768),method=Image.Resampling.LANCZOS).save(HERE/'icon.png',optimize=True)
# Panoramic key art in a pool of light, with a soft continuation of the studio wall.
w,h=1920,1080
back=ImageOps.fit(icon,(w,h),centering=(.5,.48)).filter(ImageFilter.GaussianBlur(85));back=Image.blend(Image.new('RGB',(w,h),(11,15,19)),back,.32)
center=ImageOps.fit(icon,(1080,1080),method=Image.Resampling.LANCZOS)
yy,xx=np.mgrid[0:h,0:h];mask=np.clip((.5-np.abs(xx/h-.5))*7,0,1);mask=mask*mask*(3-2*mask)
back.paste(center,((w-h)//2,0),Image.fromarray(np.uint8(mask*255)))
back.save(HERE/'cover.jpg',quality=95,optimize=True,subsampling=0)

# Static title lettering. The system font is used for rasterization on macOS only.
from PIL import ImageFont
import sys
if sys.platform == 'darwin':
    face=ImageFont.truetype('/System/Library/Fonts/Supplemental/Georgia.ttf',102)
    word='Pocket Museum'
    x0,y0,x1,y1=face.getbbox(word)
    mark=Image.new('RGBA',(x1-x0+8,y1-y0+8),(255,255,255,0))
    ImageDraw.Draw(mark).text((4-x0,4-y0),word,font=face,fill='white')
    mark.save(GALLERY/'word.png')
