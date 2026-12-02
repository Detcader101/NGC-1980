"""fit.py: the model's side silhouette against the trace of the photograph (1 px = 1 mm, the same canvas).

  ~/.local/share/ngc1980/blender-python native/tools/arms/fit.py MODEL_MASK.png [--json out.json] [--overlay out.png]

IoU of the two filled silhouettes; per 5 mm station the gap between their top and bottom edges (mm); the worst
stations; an overlay (trace red, model blue, both dark). The model's mask is render.py's fit_side view with the parts
the photographed rifle does not carry hidden (telescope, mount, sling, magazine).
"""
import os, sys, json
import numpy as np
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

args = sys.argv[sys.argv.index(__file__) + 1:] if __file__ in sys.argv else sys.argv[1:]


def load(p):
    im = bpy.data.images.load(os.path.abspath(p)); w, h = im.size
    a = np.array(im.pixels[:], np.float32).reshape(h, w, im.channels)[::-1, :, :3].mean(2)
    return a < 0.5


tr = load(os.path.join(BUILD, "trace_mask.png"))
mo = load(args[0])
assert tr.shape == mo.shape, (tr.shape, mo.shape)
inter = (tr & mo).sum(); union = (tr | mo).sum()
iou = inter / union
rows_up = np.arange(90, -260, -1)
gaps = []
for s in range(0, tr.shape[1], 5):
    a, b = np.where(tr[:, s])[0], np.where(mo[:, s])[0]
    if len(a) > 4 and len(b) > 4:     # (the photograph's butt edge and the muzzle's last column are single pixels)
        gaps.append((s, int(rows_up[b[0]] - rows_up[a[0]]), int(rows_up[b[-1]] - rows_up[a[-1]])))
worst_top = sorted(gaps, key=lambda g: -abs(g[1]))[:6]
worst_bot = sorted(gaps, key=lambda g: -abs(g[2]))[:6]
mx = max(max(abs(g[1]), abs(g[2])) for g in gaps)
med = float(np.median([max(abs(g[1]), abs(g[2])) for g in gaps]))
res = {"iou": round(float(iou), 4), "max_edge_gap_mm": mx, "max_edge_gap_pct_of_length": round(100 * mx / 1125, 2),
       "median_edge_gap_mm": med, "worst_top": worst_top, "worst_bottom": worst_bot, "stations": len(gaps)}
print(json.dumps(res))
if "--json" in args:
    save_json(args[args.index("--json") + 1], res)
if "--overlay" in args:
    o = np.ones(tr.shape + (4,), np.float32)
    o[tr & ~mo] = (0.85, 0.15, 0.1, 1); o[mo & ~tr] = (0.1, 0.3, 0.9, 1); o[tr & mo] = (0.15, 0.15, 0.15, 1)
    img = bpy.data.images.new("ov", tr.shape[1], tr.shape[0], alpha=True)
    img.pixels.foreach_set(o[::-1].ravel()); img.filepath_raw = os.path.abspath(args[args.index("--overlay") + 1])
    img.file_format = "PNG"; img.save()
