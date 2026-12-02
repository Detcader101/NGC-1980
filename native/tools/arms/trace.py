"""trace.py: the rifle's side silhouette from the Armemuseum photograph (public domain; the lower rifle, its left side),
scaled by the manual's overall length, into the weapon's frame.

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/arms/trace.py

Writes native/tools/arms/trace.json (committed: the model is generated from it) and BUILD/trace_mask.png (1 px = 1 mm,
the bore axis horizontal; for fit.py). How:
  1. dark metal (luminance < 0.42) or warm wood (< 0.66 with R - B >= 0.06) on the grey card, its grey shadow left out; closed per column over gaps < 9 px (the barrel's highlight line);
     the background flooded from the border, so the holes inside the outline (the trigger guard's bow) stay holes;
  2. the bore axis: a straight line fitted to the barrel's centre between the front sight and the gas cylinder
     (columns 80..360 px: only the barrel there);
  3. the outline turned about the muzzle so the axis is level, scaled so the muzzle-to-butt extent along the axis is
     OVERALL (TM 9-1005-223-10: 44.3 in), resampled at 1 mm;
  4. per station s (mm forward of the butt plate; z = s - OVERALL in the weapon's frame): the top and bottom of the
     envelope and of the stock's own run (the largest run through the stock band), in mm above the bore axis.
The photograph shows the left side; the rifle is mirror-symmetric in silhouette, so the left side's outline is the side
view (the operating-rod handle on the right is masked out of the right side's view anyway).
"""
import os, sys
import numpy as np
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

PHOTO = os.path.join(REF, "m14-armemuseum-pd.jpg")
im = bpy.data.images.load(PHOTO)
w, h = im.size
a = np.array(im.pixels[:], np.float32).reshape(h, w, im.channels)[::-1, :, :3]   # row 0 = top
L = a @ np.array([0.2126, 0.7152, 0.0722], np.float32)
Y0, Y1 = 560, 960                                   # the lower rifle's band (rows)
warm = a[Y0:Y1, :, 0] - a[Y0:Y1, :, 2]
m = (L[Y0:Y1] < 0.42) | ((L[Y0:Y1] < 0.66) & (warm >= 0.06))   # dark metal, or warm wood; the card's shadow is grey (warmth < 0.05)
# close vertical gaps < 9 px
for x in range(m.shape[1]):
    col = np.where(m[:, x])[0]
    if len(col) > 1:
        g = np.diff(col)
        for i in np.where((g > 1) & (g < 9))[0]:
            m[col[i]:col[i + 1], x] = True
# flood the background from the border (4-neighbour, iterative): what it does not reach is the rifle
bg = np.zeros_like(m)
bg[0, :] = ~m[0, :]; bg[-1, :] = ~m[-1, :]; bg[:, 0] = ~m[:, 0]; bg[:, -1] = ~m[:, -1]
free = ~m
while True:
    n = bg.copy()
    n[1:] |= bg[:-1]; n[:-1] |= bg[1:]; n[:, 1:] |= bg[:, :-1]; n[:, :-1] |= bg[:, 1:]
    n &= free
    if n.sum() == bg.sum():
        break
    bg = n
sil = ~bg
# the bore axis from the barrel's centre (columns 80..360)
xs, ys = [], []
for x in range(80, 361, 4):
    col = np.where(sil[:, x])[0]
    if len(col):
        runs = np.split(col, np.where(np.diff(col) > 1)[0] + 1)
        r = max(runs, key=len)
        xs.append(x); ys.append(Y0 + 0.5 * (r[0] + r[-1]))
k, c = np.polyfit(xs, ys, 1)
ang = math.atan(k)                                  # image y down; positive k: axis falls to the right
ux, uy = math.cos(ang), math.sin(ang)               # along the axis toward the butt (image coords)
nx, ny = uy, -ux                                    # "up" off the axis (image y down)
pts = np.argwhere(sil)                              # (row, col)
py = pts[:, 0] + Y0; px = pts[:, 1]
along = (px - 0) * ux + (py - c) * uy               # from the axis point at column 0
up = (px - 0) * nx + (py - c) * ny
a0, a1 = along.min(), along.max()
scale = (a1 - a0) / (OVERALL * 1000.0)              # px per mm
mm_s = (a1 - along) / scale                          # mm forward of the butt plate
mm_u = up / scale
S = int(round(OVERALL * 1000)); U0, U1 = -260, 90    # canvas: stations 0..S, heights -260..90 mm
canvas = np.zeros((U1 - U0, S + 1), bool)
# inverse resample at 1 mm: for every canvas cell, the photo pixel it falls on
ss, uu = np.meshgrid(np.arange(S + 1), np.arange(U1, U0, -1))
al = a1 - ss * scale; upp = uu * scale
qx = al * ux + upp * nx; qy = c + al * uy + upp * ny
qi = np.round(qy - Y0).astype(int); qj = np.round(qx).astype(int)
ok = (qi >= 0) & (qi < sil.shape[0]) & (qj >= 0) & (qj < sil.shape[1])
canvas[ok] = sil[qi[ok], qj[ok]]
rows_up = np.arange(U1, U0, -1)                     # canvas row -> mm up
stations = []
for s in range(0, S + 1, 5):
    col = np.where(canvas[:, s])[0]
    if not len(col):
        stations.append([s, None, None]); continue
    stations.append([s, int(rows_up[col[0]]), int(rows_up[col[-1]])])
out = {
    "source": "docs/ngc1980/reference/m14/m14-armemuseum-pd.jpg (Armemuseum, Stockholm; public domain; the lower rifle, left side)",
    "calibration": {"overall_mm": S, "px_per_mm": round(float(scale), 5), "axis_tilt_deg": round(math.degrees(ang), 4),
                    "axis_row_at_col0": round(float(c), 2), "threshold": "L < 0.42 or (L < 0.66 and R-B >= 0.06)"},
    "frame": "station s = mm forward of the butt plate's rearmost point; heights in mm above the bore axis (up +)",
    "stations": stations,
}
save_json(os.path.join(HERE, "trace.json"), out)
img = bpy.data.images.new("mask", canvas.shape[1], canvas.shape[0], alpha=False)
px4 = np.ones(canvas.shape + (4,), np.float32)
px4[canvas, :3] = 0.0
img.pixels.foreach_set(px4[::-1].ravel())
img.filepath_raw = os.path.join(BUILD, "trace_mask.png"); img.file_format = "PNG"; img.save()
print("trace: %d stations, %.4f px/mm, axis tilt %.3f deg, mask %s" % (len(stations), scale, math.degrees(ang), img.filepath_raw))
