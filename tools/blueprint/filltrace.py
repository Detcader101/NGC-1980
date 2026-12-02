#!/usr/bin/env python3
# filltrace.py - read the side silhouette of a FILLED vector drawing (flat colours on a transparent background, e.g. the
# public-domain Commons car profiles) as polylines for polytrace.mjs: per pixel column the top is the first opaque pixel,
# the bottom the lowest pixel of the body (opaque and not tyre-dark and not a near-black shadow), skipping the wheel discs
# (circles round the given hub centres) so the bottom follows the arches. Run with Pillow (uv run --with pillow python -I).
#   filltrace.py image.png x0 x1 hubAx,hubAy,hubBx,hubBy radiusPx [stride] [dark] > lines.json   -> {"top": [[...]], "bottom": [[...]]}
import sys, json
from PIL import Image
img, x0, x1, hubs, rad = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), [float(v) for v in sys.argv[4].split(',')], float(sys.argv[5])
stride = int(sys.argv[6]) if len(sys.argv) > 6 else 4
dark = int(sys.argv[7]) if len(sys.argv) > 7 else 60   # darker than this (max channel) is tyre / outline / shadow
im = Image.open(img).convert('RGBA'); W, H = im.size; px = im.load()
hub = [(hubs[0], hubs[1]), (hubs[2], hubs[3])]
def opaque(x, y): return px[x, y][3] > 128
def body(x, y):
    r, g, b, a = px[x, y]
    if a <= 128 or max(r, g, b) < dark: return False         # transparent, outlines, tyres and the under-car shadow
    return all((x - hx) ** 2 + (y - hy) ** 2 > rad * rad for hx, hy in hub)
top, bot = [], []
for x in range(x0, x1 + 1, stride):
    t = next((y for y in range(H) if opaque(x, y)), None)
    b = next((y for y in range(H - 1, -1, -1) if body(x, y)), None)
    if t is not None and b is not None and b > t: top.append([x, t]); bot.append([x, b])
print(json.dumps({'top': [top], 'bottom': [bot]}))
