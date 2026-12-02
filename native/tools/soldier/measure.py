"""measure.py: the built body measured like an ANSUR subject (barefoot, rest pose), against the ANSUR 1988 table.
  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/measure.py  -> build/measures.json (+ printed table)

How each is taken (surface landmarks approximated from the mesh; the A-pose rest is what ANSUR's standing
measures assume for heights and breadths of the trunk; arm lengths are joint-to-joint):
  stature: sole to vertex; heights: of the named landmark; circumferences: convex-hull perimeter of a horizontal
  slice (a tape lies over hollows) of the trunk's own vertices (dominant bone in the trunk); breadths: x extent.
"""
import os, sys, math
import numpy as np
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

bpy.ops.wm.open_mainfile(filepath=os.path.join(BUILD, "body.blend"))
body = bpy.data.objects["body"]; arm = bpy.data.objects["soldier"]; B = arm.data.bones
V = np.array([v.co[:] for v in body.data.vertices])
gi = {g.index: g.name for g in body.vertex_groups}
dom = np.array([gi[max(v.groups, key=lambda g: g.weight).group] if v.groups else "" for v in body.data.vertices])
TRUNK = np.isin(dom, ["pelvis", "spine_01", "spine_02", "spine_03", "clavicle_l", "clavicle_r"])
HEAD = np.isin(dom, ["head", "neck_01"])


def hull_perimeter(xy):
    pts = sorted(map(tuple, xy))
    if len(pts) < 3:
        return 0.0
    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    lo, hi = [], []
    for p in pts:
        while len(lo) >= 2 and cross(lo[-2], lo[-1], p) <= 0:
            lo.pop()
        lo.append(p)
    for p in reversed(pts):
        while len(hi) >= 2 and cross(hi[-2], hi[-1], p) <= 0:
            hi.pop()
        hi.append(p)
    h = lo[:-1] + hi[:-1]
    return sum(math.dist(h[i], h[(i + 1) % len(h)]) for i in range(len(h)))


def slice_(mask, z, tol=0.008):
    return V[mask & (np.abs(V[:, 2] - z) < tol)]


def circ(mask, z):
    s = slice_(mask, z)
    return hull_perimeter(s[:, :2]) * 1000


m = {}
m["stature"] = V[:, 2].max() * 1000
sh_l = B["upperarm_l"].head_local
# acromion: the top of the shoulder 25 mm lateral of the joint centre (surface)
near = V[(np.abs(V[:, 0] - (sh_l.x - 0.025)) < 0.012) & (np.abs(V[:, 1] - sh_l.y) < 0.03)]
m["acromion_h"] = near[:, 2].max() * 1000
m["biacromial"] = 2 * (abs(sh_l.x) + 0.025) * 1000
cerv = V[(np.abs(V[:, 0]) < 0.01) & (V[:, 1] < B["neck_01"].head_local.y)]
m["cervicale_h"] = B["neck_01"].head_local.z * 1000
z_chest = None
best = 0
for z in np.arange(1.20, 1.36, 0.005):
    s = slice_(TRUNK, z)
    if len(s) > 10 and s[:, 1].max() - s[:, 1].min() > best:
        best = s[:, 1].max() - s[:, 1].min(); z_chest = z
m["chest_circ"] = circ(TRUNK, z_chest)
s = slice_(TRUNK, z_chest); m["chest_breadth"] = (s[:, 0].max() - s[:, 0].min()) * 1000; m["chest_depth"] = best * 1000
wz = min(np.arange(1.02, 1.20, 0.005), key=lambda z: circ(TRUNK, z) if len(slice_(TRUNK, z)) > 10 else 1e9)
m["waist_circ"] = circ(TRUNK, wz); m["waist_h"] = wz * 1000
hips = V[(V[:, 2] > 0.80) & (V[:, 2] < 1.0) & np.isin(dom, ["pelvis", "thigh_l", "thigh_r"])]
m["hip_breadth"] = (hips[:, 0].max() - hips[:, 0].min()) * 1000
crotch = V[(np.abs(V[:, 0]) < 0.012) & (V[:, 2] > 0.6) & (V[:, 2] < 1.0)]
m["crotch_h"] = crotch[:, 2].min() * 1000
m["knee_h"] = B["calf_l"].head_local.z * 1000
m["upperarm"] = (B["lowerarm_l"].head_local - B["upperarm_l"].head_local).length * 1000
m["forearm"] = (B["hand_l"].head_local - B["lowerarm_l"].head_local).length * 1000
hand = V[np.isin(dom, [n for n in gi.values() if n.endswith("_l") and n.split("_")[0] in ("hand", "index", "middle", "ring", "pinky", "thumb")])]
w = np.array(B["hand_l"].head_local)
m["hand_len"] = np.linalg.norm(hand - w, axis=1).max() * 1000
foot = V[np.isin(dom, ["foot_l", "ball_l"]) & (V[:, 2] < 0.10)]
m["foot_len"] = (foot[:, 1].max() - foot[:, 1].min()) * 1000
m["foot_breadth"] = (foot[:, 0].max() - foot[:, 0].min()) * 1000
eye_z = json.load(open(os.path.join(BUILD, "body_meta.json")))["eye_mid"][2]
hz = eye_z + 0.025
m["head_circ"] = circ(HEAD, hz)
s = slice_(HEAD, hz); m["head_breadth"] = (s[:, 0].max() - s[:, 0].min()) * 1000; m["head_len"] = (s[:, 1].max() - s[:, 1].min()) * 1000
m["neck_circ"] = circ(HEAD, B["neck_01"].head_local.z + 0.03)
m["eye_h"] = eye_z * 1000
rows = []
for k, v in m.items():
    a = ANSUR50.get(k)
    rows.append((k, round(v, 1), a, None if a is None else round(100 * (v - a) / a, 1)))
save_json(os.path.join(BUILD, "measures.json"), rows)
print("| Measure | Model (mm) | ANSUR 1988 men 50th (mm) | Difference |")
print("|---|---:|---:|---:|")
for k, v, a, d in rows:
    print(f"| {k} | {v:.0f} | {'' if a is None else a} | {'' if d is None else f'{d:+.1f} %'} |")

# ------------------------------------------------------------------ second pass: the trunk measured arms-down
# The four "method weak" rows of the first pass (A-pose: arms out over the lats, thighs spread): the arms are rotated
# down to the sides (upper arms 5 degrees off vertical, the forearms with them) by the armature, the posed skin is
# evaluated, and chest, neck and hips are taken from it as ANSUR takes them: chest circumference at the nipple level
# (the deepest chest slice) round the trunk's own vertices with the lats now in place; neck circumference just below
# the larynx, perpendicular to the neck's axis; hip breadth across the buttocks / trochanters at their widest, from the
# pelvis- and thigh-dominant vertices above the crotch; biacromial between the acromion landmarks (the top of the
# shoulder's bony point: the trunk / clavicle surface's lateral end at the shoulder's top).
import mathutils
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode="POSE")
for s_ in "lr":
    pb = arm.pose.bones[f"upperarm_{s_}"]; b = B[f"upperarm_{s_}"]
    cur = (B[f"lowerarm_{s_}"].head_local - b.head_local).normalized()
    tgt = mathutils.Vector((math.copysign(math.sin(math.radians(5)), cur.x), 0.0, -math.cos(math.radians(5))))
    R = cur.rotation_difference(tgt).to_matrix()
    M = b.matrix_local.to_3x3()
    pb.rotation_mode = "QUATERNION"; pb.rotation_quaternion = (M.inverted() @ R @ M).to_quaternion()
bpy.ops.object.mode_set(mode="OBJECT")
dg = bpy.context.evaluated_depsgraph_get()
e = body.evaluated_get(dg); me = e.to_mesh()
VD = np.array([(body.matrix_world @ v.co)[:] for v in me.vertices]); e.to_mesh_clear()
V0 = V; V = VD
m2 = {}
z_ch = 1.27            # ANSUR's chest height (nipple level) for this stature; the first pass took the deepest slice
m2["chest_circ"] = circ(TRUNK, z_ch)       # between 1.20 and 1.36 m, which fell at 1.20 (below the chest)
s = slice_(TRUNK, z_ch); m2["chest_breadth"] = (s[:, 0].max() - s[:, 0].min()) * 1000
m2["chest_depth"] = (s[:, 1].max() - s[:, 1].min()) * 1000
nk = B["neck_01"].head_local; hd = B["head"].head_local
ax = (hd - nk).normalized(); c0 = nk + (hd - nk) * 0.35
d = (V - np.array(c0)) @ np.array(ax)
ring = V[HEAD & (np.abs(d) < 0.006)]
u = np.array(ax.orthogonal().normalized()); w = np.cross(np.array(ax), u)
m2["neck_circ"] = hull_perimeter(np.stack([ring @ u, ring @ w], 1)) * 1000
hipv = V[np.isin(dom, ["pelvis", "thigh_l", "thigh_r"]) & (V[:, 2] > m["crotch_h"] / 1000 + 0.02) & (V[:, 2] < 1.0)]
hb, hz_ = 0, None
for z in np.arange(0.86, 1.0, 0.005):
    s = hipv[np.abs(hipv[:, 2] - z) < 0.006]
    if len(s) > 10 and s[:, 0].max() - s[:, 0].min() > hb:
        hb = s[:, 0].max() - s[:, 0].min(); hz_ = z
m2["hip_breadth"] = hb * 1000
tc = V[np.isin(dom, ["clavicle_l", "clavicle_r", "spine_03"])]
acz = tc[:, 2].max() - 0.06
top = tc[tc[:, 2] > acz]
# the acromion: the lateral end of the shoulder's top surface (trunk / clavicle skin above acz)
m2["biacromial"] = (top[:, 0].max() - top[:, 0].min()) * 1000
m2["waist_circ"] = circ(TRUNK, wz)
rows2 = []
for k, v in m2.items():
    a = ANSUR50.get(k)
    rows2.append((k, round(v, 1), a, round(100 * (v - a) / a, 1)))
save_json(os.path.join(BUILD, "measures_armsdown.json"), rows2)
print("arms-down (second pass):")
for k, v, a, d_ in rows2:
    print(f"| {k} (arms down) | {v:.0f} | {a} | {d_:+.1f} % |")
