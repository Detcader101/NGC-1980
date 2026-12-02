"""compose.py: put renders side by side (same height), for the evidence sheets (a copy of the soldier pipeline's).
  blender-python compose.py OUT.png COLS H IMG [IMG ...]     (each image scaled to height H, panels in COLS columns)
"""
import sys, os
import numpy as np
import bpy

args = sys.argv[sys.argv.index(__file__) + 1:] if __file__ in sys.argv else sys.argv[1:]
out, cols, H, files = args[0], int(args[1]), int(args[2]), args[3:]
ims = []
for f in files:
    crop = None
    if "@" in f:                    # file@x0,y0,x1,y1 (pixels, top-left origin)
        f, c = f.split("@"); crop = [int(x) for x in c.split(",")]
    im = bpy.data.images.load(os.path.abspath(f))
    w, h = im.size
    if crop:
        a = np.array(im.pixels[:], dtype=np.float32).reshape(h, w, im.channels)
        x0, y0, x1, y1 = crop
        a = a[h - y1:h - y0, x0:x1]
        im = bpy.data.images.new("crop", x1 - x0, y1 - y0, alpha=True)
        if a.shape[2] == 3:
            a = np.concatenate([a, np.ones(a.shape[:2] + (1,), np.float32)], 2)
        im.pixels.foreach_set(a.ravel()); w, h = im.size
    im.scale(max(1, round(w * H / h)), H)
    w, h = im.size
    a = np.array(im.pixels[:], dtype=np.float32).reshape(h, w, im.channels if im.channels else 4)
    if a.shape[2] == 3:
        a = np.concatenate([a, np.ones((h, w, 1), np.float32)], 2)
    ims.append(a)
rows = [ims[i:i + cols] for i in range(0, len(ims), cols)]
W = max(sum(a.shape[1] for a in r) + 6 * (len(r) - 1) for r in rows)
M = np.ones((len(rows) * H + 6 * (len(rows) - 1), W, 4), np.float32)
for ri, r in enumerate(rows):
    y0 = (len(rows) - 1 - ri) * (H + 6); x = 0
    for a in r:
        M[y0:y0 + H, x:x + a.shape[1]] = a; x += a.shape[1] + 6
img = bpy.data.images.new("c", W, M.shape[0], alpha=True)
img.pixels.foreach_set(M.ravel()); img.filepath_raw = os.path.abspath(out); img.file_format = "PNG"; img.save()
print("composed", out, W, M.shape[0])
