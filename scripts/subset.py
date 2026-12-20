"""Bake the fallback for desktop or older Runtime 1 images using fonttools."""
from pathlib import Path
import re,sys
from fontTools import subset
from fontTools.ttLib import TTFont

root=Path(__file__).resolve().parents[1]
text=''.join(p.read_text() for p in [*(root/'src').glob('*.rs'), *(root/'src/ui').glob('*.rs')])
extras={int(m,16) for m in re.findall(r'\\u\{([0-9a-fA-F]+)\}',text)}
# Include the UI, demo labels, kana and common title punctuation. On devices,
# the full system font is preferred to display names from the user's library.
extra_chars='… ★ · — ‹ › ～ ！ ？ ０１２３４５６７８９'
points=set(range(32,127))|set(range(0x3040,0x3100))|{ord(c) for c in text+extra_chars if ord(c)>126}|extras
font=TTFont(sys.argv[1],recalcTimestamp=False)
ss=subset.Subsetter();ss.populate(unicodes=points);ss.subset(font)
font.save(root/'assets/font.ttf');print('Fallback glyphs',len(font.getBestCmap()))
