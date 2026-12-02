# traceable.py - the traceable copies of MS52223(AT) sheet 1 (M60A3 side and front views) for trace3view.mjs.
#   uv run --with pillow python -I traceable.py ms52223-sheet1.png ms52223-sheet1-traceable.png
# Whitens what is not the vehicle outline: the gun-elevation lines, the half-length gun tube, the M85 barrel, the
# antenna and the reversed-gun outline; then writes per-view crops with the scan anisotropy corrected.
import sys
from PIL import Image, ImageDraw
im = Image.open(sys.argv[1]).convert('L'); d = ImageDraw.Draw(im); W = 255
# gun-elevation lines (20 deg up, 10 deg down) meeting at the trunnion (1175, 1905) and their arcs/arrows
d.line([(640, 1712), (1172, 1903)], fill=W, width=7)
d.line([(640, 1999), (1172, 1906)], fill=W, width=7)
d.rectangle([600, 1700, 760, 2060], fill=W)        # the arcs, arrowheads and '20' '10' labels left of the gun
# the gun tube forward of the shield (drawn at half length: its length comes from the labels)
d.rectangle([800, 1872, 994, 1942], fill=W)
# the cupola M85 barrel and its arrow-shaped flash hider (thin, forward of the cupola)
d.rectangle([1170, 1752, 1268, 1772], fill=W)
# the antenna mast and ball on the rear turret roof
d.rectangle([1655, 1640, 1680, 1795], fill=W)
# the reversed-gun dashed outline aft of the hull
d.rectangle([2035, 1860, 2140, 1960], fill=W)
# the approach / departure angle arcs (34 deg 45 min, 44 deg 30 min): they close regions under the front and rear runs
d.rectangle([900, 2165, 955, 2301], fill=W)
d.rectangle([1908, 2180, 1960, 2301], fill=W)
# extension lines touching the outline: the cupola periscope (x 1437) and the trunnion (x 1177) above the turret
d.rectangle([1434, 1585, 1441, 1700], fill=W)   # (stops above the periscope head)
d.rectangle([1356, 1550, 1364, 1727], fill=W)   # the turret centre line above the roof
d.rectangle([1540, 1909, 1725, 1946], fill=W)   # the stowed tow cable under the bustle: it closes the open air between the bustle and the deck (Reforger 82 photo)
d.rectangle([1173, 1655, 1181, 1828], fill=W)
d.rectangle([1464, 1595, 1472, 1726], fill=W)   # the cupola centre line above the cupola roof
im.save(sys.argv[2])
# per-view crops resampled so 1 px is the same length both ways (the scan is anisotropic: vertical px/in reads
# 4.227 in the side view (82-9/16 label) against 4.192 horizontal (273-1/2), and 4.253 in the front view (129-3/16,
# 136-3/8) against 4.182 (143))
side = im.crop((780, 1550, 2150, 2300)); side = side.resize((side.width, round(side.height * 4.192 / 4.227)), Image.LANCZOS)
side.save(sys.argv[2].replace('.png', '-side.png'))
front = im.crop((1050, 400, 1900, 1100)); front = front.resize((front.width, round(front.height * 4.182 / 4.253)), Image.LANCZOS)
front.save(sys.argv[2].replace('.png', '-front.png'))
# the same crops of the untouched drawing, for the dev page's red overlay (game/dev/ref/)
orig = Image.open(sys.argv[1]).convert('L')
s2 = orig.crop((780, 1550, 2150, 2300)); s2 = s2.resize((s2.width, round(s2.height * 4.192 / 4.227)), Image.LANCZOS); s2.save(sys.argv[2].replace('-traceable.png', '-side.png'))
f2 = orig.crop((1050, 400, 1900, 1100)); f2 = f2.resize((f2.width, round(f2.height * 4.182 / 4.253)), Image.LANCZOS); f2.save(sys.argv[2].replace('-traceable.png', '-front.png'))
