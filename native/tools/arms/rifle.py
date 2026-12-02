"""rifle.py: the M21 (the accurized M14) and its ART II telescope and mount, built from the trace and the dimension
constants -> BUILD/rifle.blend (the near level: static parts and every moving part as its own object, origin at its
pivot, named as arms.json names it).

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/arms/rifle.py

Stations s are mm forward of the butt plate (Blender y = s / 1000); heights mm above the bore axis (Blender z); x mm to
the rifle's right. Feature stations are read off the trace (trace.json; part 1 of the findings has the table) and
the manuals: the barrel's 22 in (TM 9-1005-223-10) puts the breech face at s = 506 behind a muzzle at 1065 under the
flash suppressor; the sight radius comes out at 688 mm (26.75 in, 679 mm, in the M14's marksmanship manual: 1.3 %).
"""
import os, sys, math
import numpy as np
import bpy, bmesh
from mathutils import Vector, Matrix, Euler

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa
import geom as G
from mats import all_materials

bpy.ops.wm.read_factory_settings(use_empty=True)
M = all_materials()
mm = 0.001
TW = (1.2, 0.3)          # walnut tile (textures.py)
TP = 0.12                # parkerized tile
TA = 0.1                 # anodized tile
P = {}                   # the parts: name -> object
STATIC = []              # objects merged into the static near mesh


def recalc(ob):
    bm = bmesh.new(); bm.from_mesh(ob.data); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(ob.data); bm.free()
    return ob


def part(ob, static=True):
    (STATIC if static else []).append(ob)
    return ob


# ------------------------------------------------------------------ the trace: stock top and bottom per station
tr = load_json(os.path.join(HERE, "trace.json"))
st = {s: (t, b) for s, t, b in tr["stations"] if t is not None}


def trace_at(s, which, win=3):
    """Running median over +-win stations (5 mm each) of the trace's top (0) or bottom (1), mm."""
    c = int(round(s / 5.0)) * 5
    ks = [k for k in range(c - 5 * win, c + 5 * win + 1, 5) if k in st]
    return float(np.median([st[k][which] for k in ks]))


def interp(table, s):
    xs, ys = zip(*table)
    return float(np.interp(s, xs, ys))


# ------------------------------------------------------------------ stock (walnut), s 7 .. 862
# top: the comb from the trace (s < 290); beside the receiver and under the handguard the wood's top edge (est. from the
# photograph: the wood comes up to 6 mm below the bore line along the receiver, 4 mm under the handguard).
# bottom: the trace, except under the trigger guard (s 318..410: the guard's bow is its own part) and the magazine
# well. Half-widths: est. (top photograph and the parts' figures): butt 22, wrist 17.5, receiver 24, fore-end 23 -> 19.
W_TAB = [(7, 21.5), (60, 22.0), (180, 21.0), (250, 18.5), (285, 17.5), (310, 21.0), (340, 24.0), (470, 24.0),
         (520, 23.0), (700, 21.5), (850, 19.0), (862, 18.0)]
N_TAB = [(7, 3.2), (200, 2.8), (285, 2.3), (330, 3.2), (480, 3.6), (862, 3.4)]       # superellipse exponent (est.)
TOP_FIXED = [(292, -16), (305, -12), (320, -9), (335, -7), (470, -7), (500, -4), (862, -4)]
STK_S = sorted(set(list(range(7, 300, 6)) + list(range(300, 863, 8)) + [862]))
rings = []
for s in STK_S:
    top = trace_at(s, 0) if s < 290 else interp(TOP_FIXED, s)
    if s < 290 and s > 275:
        top = interp([(275, trace_at(275, 0)), (292, -16)], s)
    if 318 <= s <= 412:
        bot = interp([(318, trace_at(318, 1)), (412, trace_at(412, 1))], s)
    else:
        bot = trace_at(s, 1)
    if s > 840:                      # the stock's nose closes up under the front band
        bot = interp([(840, trace_at(840, 1)), (862, -22)], s)
    w = interp(W_TAB, s); n = interp(N_TAB, s)
    rings.append(G.superellipse(w * mm, top * mm, bot * mm, n, n + 0.4, 40))
stock = G.loft("stock", [s * mm for s in STK_S], rings, TW, M["walnut"])
part(stock)

# butt plate (steel, 6 mm): the stock's first section, a shell with the trap door's outline as a slight step
r0 = rings[0]
bp = G.loft("butt_plate", [0.0, 0.0045, 0.0072], [r0 * 0.995, r0 * 1.004, r0 * 1.0], (TP, TP), M["steel"])
part(bp)
part(G.box("butt_trap", (0, -0.0004, (np.mean(r0[:, 1]) - 0.012)), (0.026, 0.002, 0.050), 0.0008, M["steel"], TP))

# ------------------------------------------------------------------ handguard (walnut), s 505 .. 858: a vented shell
HG_S = [488, 495, 502, 512] + list(range(520, 850, 10)) + [850, 858]
SLOTS = [(528, 566), (584, 622), (640, 678), (696, 734), (752, 790)]   # five vent slots each side (photograph)
def hg_ring(s, inset=0.0):
    top = interp([(488, 18.5), (505, 19.5), (700, 20.0), (858, 17.5)], s) - inset
    w = interp([(488, 17.0), (505, 17.5), (858, 15.0)], s) + (0.8 if inset == 0 else 0) - inset   # a lip over the stock: the joint reads
    return G.superellipse(w * mm, top * mm, -2 * mm, 2.6, 6.0, 32)
def hg_keep(i, j):
    s0 = HG_S[i]
    if any(a <= s0 < b for a, b in SLOTS) and (j in (10, 11, 12) or j in (20, 21, 22)):
        return False
    return True
hg = G.loft("handguard", [s * mm for s in HG_S], [hg_ring(s) for s in HG_S], TW, M["walnut"], keep=hg_keep)
hg_in = G.loft("handguard_in", [s * mm for s in HG_S], [hg_ring(s, 2.5) for s in HG_S], TW, M["mark"], caps=False, flip=True)
part(hg); part(hg_in)
# the handguard's front and rear clips (steel bands)
part(G.lathe("hg_clip_r", [(0.486, 0.0), (0.486, 0.0182), (0.492, 0.0182), (0.492, 0.0)], 32, (TP, TP), mat=M["steel"], caps=(False, False)))

# ------------------------------------------------------------------ receiver (steel), s 300 .. 506
# a machined body: the heel with the rear-sight base, the bolt channel between two rails, the ring the barrel screws
# into. Half-width 15 mm (est. 1.18 in across, top photograph); bottom 8 mm below the axis (in the stock).
def rec_top(s):
    return interp([(300, -14), (318, -9), (323, 9.5), (437, 9.5), (440, 4), (470, 4), (472, 15.0), (506, 16.5)], s)
REC_S = [300, 305, 312, 318, 323, 330, 360, 400, 434, 437, 440, 455, 468, 470, 472, 480, 490, 500, 506]
rec = G.loft("receiver", [s * mm for s in REC_S],
             [G.superellipse(interp([(300, 12.5), (323, 15), (470, 15), (472, 16), (506, 16)], s) * mm, rec_top(s) * mm,
                             -9 * mm, 7.0, 7.0, 32) for s in REC_S], (TP, TP), M["steel"], smooth=False)
part(rec)
for side in (-1, 1):   # the bolt channel's rails, 5 mm wide, to +12
    part(G.box("rail_%d" % side, (side * 0.0115, 0.455, 0.0085), (0.006, 0.034, 0.009), 0.0008, M["steel"], TP))
# the operating rod's track on the right side (a slot the handle rides in) and the right wall's ejection relief
part(G.box("op_track", (0.0165, 0.452, -0.001), (0.004, 0.11, 0.009), 0.0006, M["steel"], TP))
# the cartridge clip guide: a bridge over the channel's rear, in front of the rear sight (the ART II's second screw)
part(G.box("clip_guide", (0.0, 0.426, 0.0215), (0.024, 0.022, 0.011), 0.0010, M["steel"], TP))
part(G.box("clip_guide_slot", (0.0, 0.426, 0.0262), (0.010, 0.0222, 0.002), 0.0002, M["mark"], TP))
# the selector shaft lock (the M21 is semi-automatic only: the selector's place on the right rear of the receiver)
sel = G.cyl("selector", (0.0175, 0.345, 0.002), "x", 0.0062, 0.005, 20, M["steel"], TP, 0.0006)
P["selector"] = sel
# the bolt lock (left side, behind the magazine well) and the receiver's heel stamp
part(G.box("bolt_lock", (-0.0158, 0.412, -0.010), (0.003, 0.012, 0.010), 0.0005, M["steel"], TP))

# markings on the heel's top (the M14's four lines: name, calibre and model, maker, serial; the serial is not a real
# rifle's: 1056812 is made up)
def text(name, body, c, size, rot_z=0.0):
    cu = bpy.data.curves.new(name, "FONT"); cu.body = body; cu.size = size; cu.align_x = "CENTER"; cu.align_y = "CENTER"
    cu.extrude = 0.00012
    ob = bpy.data.objects.new(name, cu); G.collection().objects.link(ob)
    ob.location = c; ob.rotation_euler = (0, 0, rot_z)
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg))
    me.transform(ob.matrix_world)
    bpy.data.objects.remove(ob); bpy.data.curves.remove(cu)
    o2 = bpy.data.objects.new(name, me); G.collection().objects.link(o2)
    me.materials.append(M["mark"])
    G.box_uv(o2, TP)
    return o2
for k, line in enumerate(["U.S. RIFLE", "7.62-MM M14", "SPRINGFIELD ARMORY", "1056812"]):
    part(text("mark_%d" % k, line, (0.0, 0.3455 - 0.0034 * k, 0.0096), 0.0022))

# ------------------------------------------------------------------ the bolt (moves: back 0.098 m) and the op rod
bolt = G.lathe("bolt", [(0.420, 0.0), (0.420, 0.0085), (0.424, 0.0095), (0.500, 0.0095), (0.505, 0.0088), (0.506, 0.0)],
               20, (TP, TP), mat=M["steel"], caps=(False, False))
lug = G.box("bolt_lug", (0.0, 0.499, 0.0075), (0.007, 0.009, 0.004), 0.0005, M["bright"], TP)
roller = G.cyl("bolt_roller", (0.0102, 0.468, 0.0045), "x", 0.0034, 0.004, 14, M["bright"], TP)
bolt = G.join("bolt", [bolt, lug, roller])
G.set_origin(bolt, (0, 0.506, 0))
P["bolt"] = bolt
op_rod = G.box("op_rod_bar", (0.0130, 0.660, -0.004), (0.006, 0.420, 0.008), 0.0012, M["steel"], TP)
handle = G.box("op_rod_handle", (0.0235, 0.462, 0.000), (0.016, 0.016, 0.010), 0.0022, M["steel"], TP, segs=2)
knob = G.cyl("op_rod_knob", (0.0300, 0.462, 0.0), "x", 0.0062, 0.006, 16, M["steel"], TP, 0.001)
op = G.join("op_rod", [op_rod, handle, knob])
G.set_origin(op, (0, 0.506, 0))
P["op_rod"] = op

# ------------------------------------------------------------------ barrel, gas system, flash suppressor (steel)
# barrel 22 in from the breech face (s 506) to the muzzle (1065), which is inside the suppressor; radii est. from the
# trace (+1 mm a side: the trace loses the metal's bright edges) and the M14's profile drawing (TM -20 fig. 2-1)
bar = G.lathe("barrel", [(0.506, 0.0), (0.506, 0.0145), (0.540, 0.0145), (0.548, 0.0122), (0.650, 0.0108),
                         (0.860, 0.0092), (1.065, 0.0083), (1.065, 0.0040), (1.0, 0.0038)], 24, (TP, TP), mat=M["steel"],
              caps=(False, False))
part(bar)
GZ = -0.0170   # the gas cylinder's axis (trace: the lower edge at -30 mm with a 11.5 mm radius)
part(G.lathe("gas_cylinder", [(0.862, 0.0), (0.862, 0.0105), (0.866, 0.0115), (0.921, 0.0115), (0.925, 0.0105), (0.925, 0.0)],
             24, (TP, TP), cz=GZ, mat=M["steel"], caps=(False, False)))
part(G.lathe("gas_plug", [(0.925, 0.0), (0.925, 0.0095), (0.933, 0.0095), (0.936, 0.0080), (0.936, 0.0)], 6, (TP, TP),
             cz=GZ, mat=M["steel"], caps=(False, False), smooth=False))
# the two bands that hold the cylinder to the barrel (front band at the stock's nose; lock at the cylinder's front)
for s0, s1 in ((0.862, 0.874), (0.909, 0.921)):
    b1 = G.box("gas_band_%d" % int(s0 * 1000), (0, 0.5 * (s0 + s1), -0.0085), (0.020, s1 - s0, 0.024), 0.002, M["steel"], TP, segs=2)
    part(b1)
part(G.box("spindle_valve", (0.0118, 0.905, GZ), (0.004, 0.006, 0.008), 0.0008, M["steel"], TP))
part(G.box("front_swivel_lug", (0, 0.912, GZ - 0.0125), (0.006, 0.010, 0.006), 0.001, M["steel"], TP))
part(G.cyl("front_swivel", (0, 0.912, GZ - 0.0105), "z", 0.0068, 0.003, 16, M["steel"], TP))   # lies flat when the sling hangs
# the flash suppressor: s 1035 .. 1125, 21 mm across, five slots in the upper and side faces, a solid bottom rib
# (FM 23-8 3a(3): "a wide rib on the bottom to reduce muzzle climb")
FS = [(1.035, 0.0), (1.035, 0.0090), (1.040, 0.0096), (1.070, 0.0096), (1.120, 0.0096), (1.125, 0.0090), (1.125, 0.0055),
      (1.105, 0.0050)]
def fs_keep(i, j):
    return not (i == 3 and (j % 6) in (1, 2) and 3 <= j <= 26) if True else True
part(G.lathe("flash_suppressor", FS, 30, (TP, TP), mat=M["steel"], caps=(False, False), keep=fs_keep))
part(G.lathe("fs_bore", [(1.124, 0.0055), (1.070, 0.0050), (1.070, 0.0)], 16, (TP, TP), mat=M["mark"], caps=(False, False)))
# bayonet lug under the suppressor's rear
part(G.box("bayonet_lug", (0, 1.033, -0.0150), (0.007, 0.020, 0.006), 0.001, M["steel"], TP))
# front sight: base clamped on the suppressor, two protective ears, the blade (top 30 mm above the bore: the trace;
# the blade 0.062 in wide, the National Match's)
part(G.box("fsight_base", (0, 1.043, 0.0125), (0.012, 0.016, 0.006), 0.001, M["steel"], TP))
for side in (-1, 1):
    part(G.box("fsight_ear_%d" % side, (side * 0.0062, 1.043, 0.0215), (0.0022, 0.014, 0.018), 0.0006, M["steel"], TP))
part(G.box("fsight_blade", (0, 1.043, 0.0225), (0.00158, 0.0045, 0.016), 0.0002, M["steel"], TP))
part(G.lathe("fs_collar", [(1.026, 0.0), (1.026, 0.0125), (1.036, 0.0125), (1.036, 0.0)], 24, (TP, TP), cz=-0.002, mat=M["steel"], caps=(False, False)))

# ------------------------------------------------------------------ rear sight (steel): base, aperture (moves), knobs
part(G.box("rsight_base", (0, 0.388, 0.0145), (0.022, 0.044, 0.010), 0.0012, M["steel"], TP))
for side in (-1, 1):
    part(G.box("rsight_ear_%d" % side, (side * 0.0085, 0.377, 0.0255), (0.004, 0.020, 0.012), 0.0008, M["steel"], TP))
# the aperture: a plate with a 1.32 mm hole (0.052 in, the National Match aperture), its centre on the sight line
# at +29 mm; moves up with the elevation pinion (one click 1 MOA at 25 m: 0.7 cm; FM 23-8)
ap = G.box("rear_aperture", (0, 0.3770, 0.0285), (0.012, 0.0028, 0.011), 0.0006, M["steel"], TP)
apb = bmesh.new(); apb.from_mesh(ap.data)
# a hole: drill by removing the faces whose centre is within the aperture of the axis, on the plate's two big faces
for f in list(apb.faces):
    c = f.calc_center_median()
    if abs(f.normal.y) > 0.9 and math.hypot(c.x, c.z - 0.029) < 0.0009:
        apb.faces.remove(f)
apb.to_mesh(ap.data); apb.free()
G.set_origin(ap, (0, 0.3770, 0.0205))
P["rear_aperture"] = ap
P["rear_elev_knob"] = G.cyl("rear_elev_knob", (-0.0170, 0.380, 0.0175), "x", 0.0088, 0.0062, 24, M["steel"], TP, 0.0006)
G.set_origin(P["rear_elev_knob"], (-0.0170, 0.380, 0.0175))
P["rear_wind_knob"] = G.cyl("rear_wind_knob", (0.0160, 0.380, 0.0175), "x", 0.0062, 0.0052, 20, M["steel"], TP, 0.0006)
G.set_origin(P["rear_wind_knob"], (0.0160, 0.380, 0.0175))

# ------------------------------------------------------------------ trigger guard, trigger, safety, magazine release
TG = []
TG.append(G.box("tg_plate", (0, 0.370, -0.060), (0.018, 0.100, 0.006), 0.0015, M["steel"], TP, segs=2))
TG.append(G.box("tg_front", (0, 0.404, -0.069), (0.016, 0.016, 0.016), 0.0020, M["steel"], TP, segs=2))   # the guard's front under the well (trace: -77 mm)
# the bow: a bent strip around the trigger, as a lathe-like swept ring (a torus segment in the y-z plane)
bow_v, bow_f, bow_uv = [], [], []
seg, rad, cy, cz, thick, wid = 18, 0.0220, 0.360, -0.0695, 0.0040, 0.0095
for i in range(seg + 1):
    a = math.pi * i / seg
    cyc, czc = cy + rad * math.cos(a), cz - rad * math.sin(a)
    nyc, nzc = math.cos(a), -math.sin(a)
    for k, (dx, dr) in enumerate(((-wid / 2, 0), (wid / 2, 0), (wid / 2, thick), (-wid / 2, thick))):
        bow_v.append((dx, cyc + nyc * dr, czc + nzc * dr))
for i in range(seg):
    for k in range(4):
        a0, a1 = i * 4 + k, i * 4 + (k + 1) % 4
        bow_f.append((a0, a1, a1 + 4, a0 + 4)); bow_uv.append([(0, 0), (1, 0), (1, 1), (0, 1)])
TG.append(recalc(G.make_mesh("tg_bow", bow_v, bow_f, bow_uv, M["steel"], smooth=True)))
part(G.join("trigger_guard", TG))
trig = G.box("trigger", (0, 0.356, -0.068), (0.0055, 0.006, 0.026), 0.0012, M["steel"], TP, segs=2, rot=(-12, 0, 0))
G.set_origin(trig, (0, 0.358, -0.056))
P["trigger"] = trig
safe = G.box("safety", (0, 0.392, -0.067), (0.0075, 0.010, 0.012), 0.0012, M["steel"], TP, segs=2)
G.set_origin(safe, (0, 0.392, -0.060))
P["safety"] = safe
mrel = G.box("mag_release", (0, 0.410, -0.066), (0.010, 0.006, 0.016), 0.0010, M["steel"], TP, rot=(15, 0, 0))
G.set_origin(mrel, (0, 0.410, -0.058))
P["mag_release"] = mrel

# ------------------------------------------------------------------ magazine (steel, 20 rounds): s 414 .. 480
mag = G.box("magazine_body", (0, 0.447, -0.066), (0.0245, 0.066, 0.140), 0.0018, M["steel"], TP, segs=2)
ribs = [G.box("mag_rib_%d" % k, (side * 0.0125, 0.447, -0.070 - 0.022 * k), (0.0012, 0.050, 0.004), 0.0005, M["steel"], TP)
        for k in range(3) for side in (-1, 1)]
floor = G.box("mag_floor", (0, 0.447, -0.1375), (0.027, 0.070, 0.004), 0.0012, M["steel"], TP, segs=2)
mag = G.join("magazine", [mag, floor] + ribs)
G.set_origin(mag, (0, 0.447, -0.040))
P["magazine"] = mag

# ------------------------------------------------------------------ sling swivels and the sling (M1 web, slack)
part(G.box("butt_swivel_plate", (0, 0.150, trace_at(150, 1) * mm + 0.0012), (0.010, 0.030, 0.003), 0.0008, M["steel"], TP))
part(G.cyl("butt_swivel", (0, 0.150, trace_at(150, 1) * mm - 0.0015), "z", 0.0068, 0.003, 16, M["steel"], TP))
A = Vector((0, 0.150, trace_at(150, 1) * mm - 0.010)); B = Vector((0, 0.912, GZ - 0.012))
sv, sf, suv = [], [], []
NS = 40; SAG = 0.130; WS = 0.0318 / 2; TH = 0.0022
for i in range(NS + 1):
    t = i / NS
    p = A.lerp(B, t); p.z -= SAG * 4 * t * (1 - t)
    tw = math.radians(70) * math.sin(math.pi * t)          # the slack strap turns its face to the side (photographs)
    ex = Vector((math.cos(tw), 0, math.sin(tw))); ez = Vector((-math.sin(tw), 0, math.cos(tw)))
    for dx, dz in ((-WS, 0), (WS, 0), (WS, TH), (-WS, TH)):
        sv.append(tuple(p + ex * dx + ez * dz))
for i in range(NS):
    for k in range(4):
        a0, a1 = i * 4 + k, i * 4 + (k + 1) % 4
        sf.append((a0, a0 + 4, a1 + 4, a1))
        L = (B - A).length / NS
        suv.append([(i * L / 0.05, 0), (( i + 1) * L / 0.05, 0), ((i + 1) * L / 0.05, 0.64), (i * L / 0.05, 0.64)])
sling = recalc(G.make_mesh("sling", sv, sf, suv, M["web"], smooth=False))
# the taut form as a shape key (the sling pulled straight: the hasty sling's line)
sling.shape_key_add(name="Basis")
sk = sling.shape_key_add(name="taut")
for i in range(NS + 1):
    t = i / NS
    for k in range(4):
        v = sk.data[i * 4 + k]; v.co.z += SAG * 4 * t * (1 - t)
P["sling"] = sling

# ------------------------------------------------------------------ the ART II mount (black anodized aluminium)
# a side plate on the receiver's left (the mounting guide grooves and the threaded hole), a spring-loaded base up to
# the rings, two thumbscrews: one into the receiver's left side, one into the clip guide (FM 23-10 B-8b; TC 23-14
# fig. 2-19). Sizes est. from TC 23-14 fig. 2-15 / 2-19 scaled by the receiver.
MOUNT = []
SZ = 0.064                 # the telescope's axis above the bore (est.: clears the rear sight's ears by 6 mm)
def shaped(name, y0, y1, x0, x1, z0, z1, n=7.0, taper=0.010, steps=14):
    """A machined bar along y: a rounded-rectangle section (superellipse n), its ends drawn in over `taper` m."""
    ys = [y0 + (y1 - y0) * k / steps for k in range(steps + 1)]
    ys = sorted(set(ys + [y0 + taper * 0.15, y0 + taper * 0.5, y1 - taper * 0.5, y1 - taper * 0.15]))
    rings = []
    for y in ys:
        e = min(y - y0, y1 - y) / taper
        k = 1.0 if e >= 1 else math.sqrt(max(0.0, 1 - (1 - e) ** 2)) * 0.6 + 0.4
        hw = 0.5 * (x1 - x0) * k; hz = 0.5 * (z1 - z0)
        r = G.superellipse(hw, hz, -hz, n, n, 24)
        rings.append(r + np.array([0.5 * (x0 + x1), 0.5 * (z0 + z1)]))
    return G.loft(name, ys, rings, (TA, TA), M["anod"])
# the side plate on the receiver's left (rounded ends), its lower lip in the mounting guide groove
MOUNT.append(shaped("mount_plate", 0.352, 0.462, -0.0232, -0.0172, -0.009, 0.030, 8.0, 0.012))
MOUNT.append(shaped("mount_lip", 0.360, 0.454, -0.0178, -0.0150, -0.006, -0.001, 6.0, 0.006))
# two risers up to the rings' rail, each a tapered post (the plate between them open: the receiver shows)
for k, yy in enumerate((0.392, 0.522)):
    if yy > 0.47:   # the front ring stands on the rail's front overhang, carried by a gusset
        MOUNT.append(shaped("mount_gusset", 0.440, 0.470, -0.0232, -0.0130, 0.026, 0.046, 5.0, 0.010))
    else:
        MOUNT.append(shaped("mount_riser_%d" % k, yy - 0.020, yy + 0.020, -0.0232, -0.0140, 0.026, 0.046, 6.0, 0.008))
# the rail the rings stand on: from behind the rear ring to the front ring, its top under the rings' bases
MOUNT.append(shaped("mount_rail", 0.372, 0.536, -0.0175, 0.0035, 0.0425, 0.0505, 8.0, 0.010))
# the spring housing under the rear ring (the base is spring-loaded: FM 23-10 B-8b)
MOUNT.append(G.cyl("mount_spring", (-0.0175, 0.392, 0.040), "y", 0.0045, 0.030, 16, M["anod"], TA, 0.0006))
for k, (yy, zz) in enumerate(((0.405, 0.004), (0.426, 0.0215))):
    MOUNT.append(G.cyl("thumbscrew_%d" % k, (-0.0275, yy, zz), "x", 0.0070, 0.008, 20, M["anod"], TA, 0.0008))
    MOUNT.append(G.cyl("thumbscrew_shank_%d" % k, (-0.0225, yy, zz), "x", 0.0030, 0.006, 12, M["steel"], TP))

# ------------------------------------------------------------------ the telescope (moves: the cam lifts its rear)
# a commercial 3-9x40 on a one-inch tube: profile from the M21 photographs (eyepiece to objective 322 mm, est.)
SC = []
s_eye, s_obj = 0.308, 0.630
prof = [(s_eye, 0.0150), (s_eye + 0.0012, 0.0188), (s_eye + 0.004, 0.0192), (s_eye + 0.030, 0.0190),
        (s_eye + 0.036, 0.0172), (s_eye + 0.068, 0.0172), (s_eye + 0.074, 0.0127), (0.450, 0.0127),
        (0.492, 0.0127), (0.545, 0.0127), (0.552, 0.0140), (0.585, 0.0238), (0.590, 0.0242), (s_obj - 0.002, 0.0242),
        (s_obj, 0.0225), (s_obj, 0.0205)]
tube = G.lathe("scope_tube", prof, 40, (TA, TA), cz=SZ, mat=M["anod"], caps=(False, False))
SC.append(tube)
# the turret saddle and the two turret bases (elevation on top, windage on the right; TC 23-14 fig. 2-14 / 2-20)
SC.append(G.lathe("saddle", [(0.452, 0.0), (0.452, 0.0150), (0.490, 0.0150), (0.490, 0.0)], 32, (TA, TA), cz=SZ, mat=M["anod"], caps=(False, False)))
SC.append(G.cyl("turret_base_e", (0, 0.471, SZ + 0.0175), "z", 0.0105, 0.010, 28, M["anod"], TA, 0.0008))
SC.append(G.cyl("turret_base_w", (0.0175, 0.471, SZ), "x", 0.0105, 0.010, 28, M["anod"], TA, 0.0008))
# the rings (two, on the tube; their bases into the mount's bridge)
for k, yy in enumerate((0.392, 0.522)):
    r_ring = G.lathe("ring_%d" % k, [(yy - 0.006, 0.0), (yy - 0.006, 0.0146), (yy + 0.006, 0.0146), (yy + 0.006, 0.0)], 32,
                     (TA, TA), cz=SZ, mat=M["anod"], caps=(False, False))
    SC.append(r_ring)
    SC.append(G.box("ring_base_%d" % k, (-0.0060, yy, SZ - 0.0150), (0.016, 0.012, 0.012), 0.0012, M["anod"], TA))
    SC.append(G.cyl("ring_screw_%d" % k, (0.0150, yy, SZ - 0.004), "x", 0.0026, 0.004, 10, M["steel"], TP))
# the glass: eyepiece (lens_ocular: the program draws the telescope's picture on it) and objective
eye_g = G.lathe("lens_ocular", [(s_eye + 0.0015, 0.0), (s_eye + 0.0015, 0.0150)], 40, (TA, TA), cz=SZ, mat=M["lens"], caps=(True, False))
obj_g = G.lathe("lens_objective", [(s_obj - 0.006, 0.0205), (s_obj - 0.006, 0.0)], 40, (TA, TA), cz=SZ, mat=M["glass"], caps=(False, True))
scope = G.join("scope", SC)
G.set_origin(scope, (0, 0.522, SZ))         # pivots about the front ring; the cam lifts the rear ring
P["scope"] = scope
P["lens_ocular"] = eye_g; P["lens_objective"] = obj_g
# the power ring (ART II: a separate power ring, its arm down to the ballistic cam) with 24 knurl ribs
pr = G.lathe("power_ring", [(0.346, 0.0), (0.346, 0.0182), (0.372, 0.0182), (0.372, 0.0)], 48, (TA, TA), cz=SZ, mat=M["anod"], caps=(False, False))
ribs = [G.box("pr_rib_%d" % k, (0.0186 * math.sin(2 * math.pi * k / 24), 0.359, SZ - 0.0186 * math.cos(2 * math.pi * k / 24)),
              (0.0018, 0.022, 0.0018), 0.0003, M["anod"], TA, rot=(0, -math.degrees(2 * math.pi * k / 24), 0)) for k in range(24)]
arm = G.box("pr_arm", (-0.0140, 0.352, SZ - 0.025), (0.004, 0.008, 0.022), 0.0008, M["anod"], TA)
pr = G.join("power_ring", [pr, arm] + ribs)
G.set_origin(pr, (0, 0.359, SZ))
P["power_ring"] = pr
# the ballistic cam under the rear ring: a plate whose edge rises with the power ring's turn (the 300-900 m cam)
cam = G.box("cam", (-0.0140, 0.360, SZ - 0.036), (0.004, 0.024, 0.010), 0.0010, M["steel"], TP)
G.set_origin(cam, (-0.0140, 0.360, SZ - 0.031))
P["cam"] = cam
# the turret caps (moved off to dial: they are the caps over the elevation and windage dials)
P["cap_elev"] = G.cyl("cap_elev", (0, 0.471, SZ + 0.0285), "z", 0.0098, 0.012, 28, M["anod"], TA, 0.0010)
G.set_origin(P["cap_elev"], (0, 0.471, SZ + 0.0225))
P["cap_wind"] = G.cyl("cap_wind", (0.0285, 0.471, SZ), "x", 0.0098, 0.012, 28, M["anod"], TA, 0.0010)
G.set_origin(P["cap_wind"], (0.0225, 0.471, SZ))
# lens caps: flip-up covers on hinges at the top of each bell (open: turned 105 degrees)
P["cap_rear"] = G.cyl("cap_rear", (0, s_eye - 0.004, SZ), "y", 0.0205, 0.005, 32, M["anod"], TA, 0.0008)
G.set_origin(P["cap_rear"], (0, s_eye - 0.004, SZ + 0.0215))
P["cap_front"] = G.cyl("cap_front", (0, s_obj + 0.004, SZ), "y", 0.0255, 0.005, 32, M["anod"], TA, 0.0008)
G.set_origin(P["cap_front"], (0, s_obj + 0.004, SZ + 0.0265))

P["mount"] = G.join("mount", MOUNT)

# ------------------------------------------------------------------ the static near mesh and the hierarchy
static = G.join("static", STATIC)
root = bpy.data.objects.new("m21", None); G.collection().objects.link(root)
static.parent = root
for k, o in P.items():
    o.name = k
    o.parent = root
for k in ("power_ring", "cam", "cap_elev", "cap_wind", "cap_rear", "cap_front", "lens_ocular", "lens_objective"):
    o = P[k]; mw = o.matrix_world.copy(); o.parent = P["scope"]; o.matrix_world = mw
bpy.context.view_layer.update()
# names for the near level: lod0_<part>
for o in [static] + list(P.values()):
    o.name = "lod0_" + o.name
    o.data.name = o.name
counts = {o.name: G.tris(o) for o in [static] + list(P.values())}
save_json(os.path.join(BUILD, "near_counts.json"), counts)
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(BUILD, "rifle.blend"))
print("rifle: near %d triangles in %d objects" % (sum(counts.values()), len(counts)))

# ------------------------------------------------------------------ moving parts' travel and the sockets (Blender frame;
# export.py writes them into arms.json in the weapon's frame). Ranges: the source, or "est." with the reasoning.
def piv(k):
    return list(P[k].matrix_world.translation)
TRAVEL = {
    "bolt": dict(kind="translate", axis_blender=[0, -1, 0], range=[0.0, 0.098], unit="m",
                 note="back from the breech face to the receiver's heel (est.: the channel's length; the M14's stroke)"),
    "op_rod": dict(kind="translate", axis_blender=[0, -1, 0], range=[0.0, 0.098], unit="m", note="with the bolt"),
    "trigger": dict(kind="rotate", axis_blender=[-1, 0, 0], range=[0.0, 9.0], unit="deg",
                    note="the pull: the blade's foot goes back ~6 mm (est.); 4.5-4.75 lb (FM 23-10 B-1d)"),
    "safety": dict(kind="rotate", axis_blender=[-1, 0, 0], range=[0.0, 14.0], unit="deg",
                   note="0 = fire (forward), 14 = safe (pushed back into the trigger guard; TM 9-1005-223-10 2-2)"),
    "mag_release": dict(kind="rotate", axis_blender=[1, 0, 0], range=[0.0, 10.0], unit="deg", note="pressed forward (est.)"),
    "magazine": dict(kind="translate", axis_blender=[0, 0, -1], range=[0.0, 0.12], unit="m",
                     note="seated .. clear of the well (the M14's is rocked in front first: the program adds 8 deg)"),
    "selector": dict(kind="rotate", axis_blender=[1, 0, 0], range=[0.0, 0.0], unit="deg",
                     note="the M21's selector shaft lock: semi-automatic only (an M14 with a selector turns it 180 deg: 'A' up = automatic, TM -10 2-2a)"),
    "rear_aperture": dict(kind="translate", axis_blender=[0, 0, 1], range=[0.0, 0.0080], unit="m", per_click=0.000198,
                          note="one click 1 MOA (FM 23-8 para 4: 0.7 cm at 25 m) = 0.198 mm on a 679 mm sight radius"),
    "rear_elev_knob": dict(kind="rotate", axis_blender=[1, 0, 0], range=[0.0, 360.0], unit="deg", per_click=9.0,
                           note="clockwise to elevate (TM -10 2-2e); 40 clicks a turn (est.)"),
    "rear_wind_knob": dict(kind="rotate", axis_blender=[1, 0, 0], range=[-180.0, 180.0], unit="deg", per_click=9.0, note="est."),
    "sling": dict(kind="shape", key="taut", axis_blender=[0, 0, 0], range=[0.0, 1.0], unit="weight", note="slack .. taut"),
    "scope": dict(kind="rotate", axis_blender=[-1, 0, 0], range=[0.0, 0.70], unit="deg",
                  note="the ballistic cam lifts the rear ring: the 300 m zero to the 900 m line (arms.rs: the cam's table from the round's ballistics)"),
    "power_ring": dict(kind="rotate", axis_blender=[0, 1, 0], range=[0.0, 150.0], unit="deg",
                       note="3x .. 9x over 150 deg (est.); locked to the cam in the auto-ranging mode (FM 23-10 B-8a(4))"),
    "cam": dict(kind="rotate", axis_blender=[0, 1, 0], range=[0.0, 150.0], unit="deg", note="turns with the power ring"),
    "cap_elev": dict(kind="rotate", axis_blender=[0, 0, -1], range=[-720.0, 720.0], unit="deg", per_click=9.0,
                     note="the elevation dial: 0.5 MOA a click (TC 23-14 2-3b(3)); 40 clicks a turn (est.); UP arrow raises the strike"),
    "cap_wind": dict(kind="rotate", axis_blender=[-1, 0, 0], range=[-720.0, 720.0], unit="deg", per_click=9.0,
                     note="the windage dial: 0.5 MOA a click; R arrow moves the strike right"),
    "cap_rear": dict(kind="rotate", axis_blender=[1, 0, 0], range=[0.0, 105.0], unit="deg", note="flip-up cover, opens forward over the ocular bell, out of the eye's way (est.)"),
    "cap_front": dict(kind="rotate", axis_blender=[1, 0, 0], range=[0.0, 105.0], unit="deg", note="flip-up cover (est.)"),
}
for k, t in TRAVEL.items():
    t["pivot_blender"] = piv(k)
save_json(os.path.join(BUILD, "travel.json"), TRAVEL)
SOCKETS = {   # point (Blender), and where it matters a direction ("fwd") and an up
    "grip_r": dict(p=[0.0, 0.288, -0.062], fwd=[0, 0.46, 0.89], up=[0, -0.89, 0.46],
                   note="the right hand's palm on the pistol grip; fwd runs up the grip (the hand's fingers wrap around it)"),
    "trigger": dict(p=[0.0, 0.3565, -0.072], note="the trigger finger's pad on the blade"),
    "support_l": dict(p=[0.0, 0.600, -0.050], fwd=[0, 1, 0], up=[0, 0, 1],
                      note="the support hand under the fore-end, ahead of the magazine (prone and sitting: by the front of the sling's loop)"),
    "butt": dict(p=[0.0, 0.0, -0.101], fwd=[0, 1, 0], up=[0, 0, 1], note="the butt plate's centre against the shoulder pocket"),
    "cheek": dict(p=[-0.012, 0.200, -0.029], note="the cheek on the comb's left top edge (a right-handed firer)"),
    "eye_scope": dict(p=[0.0, 0.308 - EYE_RELIEF, 0.064], fwd=[0, 1, 0], up=[0, 0, 1],
                      note="the eye on the telescope's axis at its eye relief behind the eyepiece (est. 84 mm)"),
    "eye_irons": dict(p=[0.0, 0.270, 0.029], fwd=[0, 1, 0], up=[0, 0, 1],
                      note="the eye on the iron sights' line, 90 mm behind the aperture (the line passes under the telescope)"),
    "muzzle": dict(p=[0.0, 1.1252, 0.0], fwd=[0, 1, 0], up=[0, 0, 1], note="the flash suppressor's mouth"),
    "ejection": dict(p=[0.010, 0.460, 0.012], fwd=[0.7, 0, 0.7], note="the case leaves up and to the right"),
    "mag_well": dict(p=[0.0, 0.447, -0.040], fwd=[0, 0, -1], note="the magazine's seat"),
    "sling_front": dict(p=[0.0, 0.912, -0.029], note="the front swivel"),
    "sling_rear": dict(p=list(A + Vector((0, 0, 0.004))), note="the butt swivel"),
    "scope_axis_rear": dict(p=[0.0, 0.308, 0.064], fwd=[0, 1, 0], up=[0, 0, 1], note="the eyepiece's centre (the lens_ocular disc)"),
    "scope_axis_front": dict(p=[0.0, 0.630, 0.064], note="the objective's centre"),
    "front_sight": dict(p=[0.0, 1.043, 0.0298], note="the blade's top"),
    "rear_sight": dict(p=[0.0, 0.3770, 0.029], note="the aperture's centre"),
}
save_json(os.path.join(BUILD, "sockets.json"), SOCKETS)
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(BUILD, "rifle.blend"))
