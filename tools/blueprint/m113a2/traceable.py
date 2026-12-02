# traceable.py - the traceable copies of TM 55-2350-224-14 fig. 1-4 (M113A2 / M113A3 side and rear views) for
# trace3view.mjs.   uv run --with pillow python -I traceable.py <fig1-4.jpeg> <out-prefix>
# Whitens what is not the hull outline: the roof clutter aft of the cupola (stowage frames; not modelled, not fitted),
# the approach / departure angle lines and the M113A3 fuel-tank callout aft of the hull; writes the side and rear crops
# and clean copies for the dev page overlay. Scale 2.287 px/in both ways (191.5 in hull = 438 px; 98.3 in = 224.8 px).
import sys
from PIL import Image, ImageDraw
src, pre = sys.argv[1], sys.argv[2]
orig = Image.open(src).convert('L'); im = orig.copy(); d = ImageDraw.Draw(im); W = 255
d.rectangle([358, 226, 640, 256], fill=W)        # roof stowage frames aft of the cupola
d.rectangle([150, 320, 202, 440], fill=W)        # 22.5 deg approach line and arrow ahead of the nose
d.rectangle([643, 300, 720, 440], fill=W)        # 13.5 deg departure line, the M113A3 callout
for img, tag in ((im, 'traceable-'), (orig, '')):
    img.crop((180, 190, 720, 440)).save(f'{pre}-{tag}side.png')
    img.crop((760, 225, 1080, 440)).save(f'{pre}-{tag}rear.png')
