"""body.py: the base body, its skeleton and its skin weights -> build/body.blend + assets/soldier/skeleton.json.

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/body.py

Sources (fetch.py): MakeHuman base.obj + CC0 macro targets; MPFB2 game_engine rig + weights (CC0); MakeHuman system
assets (CC0): young_caucasian_male skin, high-poly eyes, eyebrow001, eyelashes01.
"""
import os, sys, math
import numpy as np
import bpy, mathutils

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

MH = os.path.join(SRC, "mh")
SA = os.path.join(SRC, "sa")

# ------------------------------------------------------------------ shape
V, UV, F = read_obj(os.path.join(MH, "base.obj"))
P0 = V.copy()
for name, w in MACRO.items():
    idx, d = read_target(os.path.join(MH, "targets", name + ".target"))
    P0[idx] += w * d

body_faces = [f for f in F if f[2] == "body"]
body_vidx = np.unique(np.concatenate([np.array(f[0]) for f in body_faces]))
joint_groups = {}
for vi, ti, g in F:
    if g and g.startswith("joint-"):
        joint_groups.setdefault(g, set()).update(vi)
joint_groups = {k: np.array(sorted(v)) for k, v in joint_groups.items()}

TH = {}
for side in ("max", "min"):
    TH[side] = read_target(os.path.join(MH, "targets", f"male-young-averagemuscle-averageweight-{side}height.target"))


def shaped(hw):
    P = P0.copy()
    idx, d = TH["max" if hw >= 0 else "min"]
    P[idx] += abs(hw) * d
    return P


def stature_mm(P):
    y = P[body_vidx, 1]
    return (y.max() - y.min()) * 100.0


# fit two measures by MakeHuman's own CC0 measure targets (secant on each): the upper arm, joint to joint, to the
# ANSUR acromion-radiale less the acromion's offset above the joint (~45 mm, our estimate: 340 - 45 = 295 mm), and
# the natural waist circumference (convex hull of the trunk's slice: a tape lies over hollows) to 833 mm.
def _hull_perim(xy):
    pts = sorted(map(tuple, xy))
    cr = lambda o, a, b: (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    lo, hi = [], []
    for q in pts:
        while len(lo) >= 2 and cr(lo[-2], lo[-1], q) <= 0: lo.pop()
        lo.append(q)
    for q in reversed(pts):
        while len(hi) >= 2 and cr(hi[-2], hi[-1], q) <= 0: hi.pop()
        hi.append(q)
    h = lo[:-1] + hi[:-1]
    return sum(math.dist(h[i], h[(i + 1) % len(h)]) for i in range(len(h)))


def upperarm_mm(P):
    a = P[joint_groups["joint-l-shoulder"]].mean(0); b = P[joint_groups["joint-l-elbow"]].mean(0)
    return np.linalg.norm(a - b) * 100


def waist_mm(P):
    q = P[body_vidx]; y0 = q[:, 1].min()
    best = 1e9
    for z in np.arange(10.2, 12.0, 0.05):           # decimetres above the soles
        sl = q[(np.abs(q[:, 1] - y0 - z) < 0.08) & (np.abs(q[:, 0]) < 2.2)]
        if len(sl) > 20:
            best = min(best, _hull_perim(sl[:, [0, 2]]) * 100)
    return best


def secant(f, target, a=0.0, b=0.5, lo=-1.0, hi=1.0):
    fa, fb = f(a) - target, f(b) - target
    for _ in range(6):
        if abs(fb - fa) < 1e-9: break
        c = max(lo, min(hi, b - fb * (b - a) / (fb - fa)))
        a, fa, b, fb = b, fb, c, f(c) - target
    return b


def with_target(base, name, w):
    idx, d = read_target(os.path.join(MH, "targets", name + ".target"))
    out = base.copy(); out[idx] += w * d; return out


UA_W = secant(lambda w: upperarm_mm(with_target(P0, "measure-upperarm-length-incr", w)), 295.0, 0.0, 0.5, 0.0, 1.0)
P0 = with_target(P0, "measure-upperarm-length-incr", UA_W)
WAIST_W = secant(lambda w: waist_mm(with_target(P0, "measure-waist-circ-incr" if w >= 0 else "measure-waist-circ-decr", abs(w))), 833.0)
P0 = with_target(P0, "measure-waist-circ-incr" if WAIST_W >= 0 else "measure-waist-circ-decr", abs(WAIST_W))
print(f"upper arm weight {UA_W:+.3f} -> {upperarm_mm(P0):.1f} mm; waist weight {WAIST_W:+.3f} -> {waist_mm(P0):.1f} mm")

# solve the height target's weight so that stature = ANSUR 50th (secant on a near-linear response)
a, b = 0.0, 0.5
fa, fb = stature_mm(shaped(a)) - ANSUR50["stature"], stature_mm(shaped(b)) - ANSUR50["stature"]
for _ in range(6):
    c = b - fb * (b - a) / (fb - fa)
    c = max(-1.0, min(1.0, c))
    a, fa, b, fb = b, fb, c, stature_mm(shaped(c)) - ANSUR50["stature"]
HW = b
P = shaped(HW)
print(f"height weight {HW:+.4f} stature {stature_mm(P):.1f} mm")

# Second pass: chest circumference and hip breadth fitted to ANSUR by MakeHuman's CC0 bust / hips circumference
# targets applied to the SKIN ONLY (the body group's vertices): the joint markers that place the bones do not move, so
# the skeleton's rest transforms stay exactly as the first pass made them (another job builds on them). Measured as
# measure.py does: chest = convex hull of the trunk's deepest slice between 1.20 and 1.36 m (the arms of the A-pose
# are well outside |x| < 0.24 m there); hip breadth = widest x extent of the skin between 0.86 and 1.00 m, hands
# (|x| > 0.25 m) left out.
_Wd = json.load(open(os.path.join(SRC, "mpfb", "weights.game_engine.json")))["weights"]
_dom = {}
for _bn, _lst in _Wd.items():
    for _vi, _w in _lst:
        if _w > _dom.get(_vi, ("", 0.0))[1]:
            _dom[_vi] = (_bn, _w)
TRUNK_V = np.array(sorted(v for v, (bn, _) in _dom.items() if bn in ("pelvis", "spine_01", "spine_02", "spine_03",
                                                                       "clavicle_l", "clavicle_r")))
CHEST_H = 12.7   # dm above the soles: ANSUR chest height (nipple level) for this stature, our reading of the table


def chest_mm(P):
    """Chest circumference at the nipple level round the trunk-dominant skin (MPFB weights): the arms excluded."""
    y0 = P[body_vidx, 1].min(); q = P[TRUNK_V]
    sl = q[np.abs(q[:, 1] - y0 - CHEST_H) < 0.10]
    return _hull_perim(sl[:, [0, 2]]) * 100


def hipb_mm(P):
    q = P[body_vidx]; y0 = q[:, 1].min(); best = 0
    for z in np.arange(8.6, 10.0, 0.05):
        sl = q[(np.abs(q[:, 1] - y0 - z) < 0.06) & (np.abs(q[:, 0]) < 2.5)]
        if len(sl) > 20:
            best = max(best, (sl[:, 0].max() - sl[:, 0].min()) * 100)
    return best


def with_skin_target(base, name, w):
    idx, d = read_target(os.path.join(MH, "targets", name + ".target"))
    keep = np.isin(idx, body_vidx)
    out = base.copy(); out[idx[keep]] += w * d[keep]; return out


FIT2 = {"chest_circ": dict(measured_mm=round(float(chest_mm(P)), 1), note="at 1.27 m round the trunk-dominant skin: "
                           "within 4 % of ANSUR, not fitted (the first pass's -10 % was its slice, at 1.20 m)")}
for meas, fn, tgt, nm in (("hip_breadth", hipb_mm, ANSUR50["hip_breadth"], "measure-hips-circ"),
                          ("waist_circ", waist_mm, ANSUR50["waist_circ"], "measure-waist-circ")):
    before = fn(P)
    wv = secant(lambda w: fn(with_skin_target(P, nm + ("-incr" if w >= 0 else "-decr"), abs(w))), tgt)
    P = with_skin_target(P, nm + ("-incr" if wv >= 0 else "-decr"), abs(wv))
    FIT2[meas] = dict(weight=round(float(wv), 4), before_mm=round(float(before), 1), after_mm=round(float(fn(P)), 1))
    print(f"{meas}: {nm} {wv:+.3f}, {before:.1f} -> {fn(P):.1f} mm (ANSUR {tgt})")

# MPFB orientation first (facing -Y, Z up, metres): (x, -z, y) * 0.1; turned to face +Y at the end.
def mp(p):
    p = np.asarray(p)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], axis=-1) * 0.1


ground = mp(P[body_vidx])[:, 2].min()
def MP(p):
    q = mp(p); q[..., 2] -= ground; return q


# ------------------------------------------------------------------ scene
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def link(ob):
    scene.collection.objects.link(ob); return ob


def make_mesh(name, verts, faces, uv_faces=None, uvs=None):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    if uvs is not None and len(uvs):
        lay = me.uv_layers.new(name="UVMap")
        flat = [uvs[t] for tf in uv_faces for t in tf]
        lay.data.foreach_set("uv", np.array(flat, dtype=np.float32).ravel())
    me.validate(); me.update()
    for p in me.polygons:
        p.use_smooth = True
    return link(bpy.data.objects.new(name, me))


old2new = -np.ones(len(V), dtype=np.int64)
old2new[body_vidx] = np.arange(len(body_vidx))
body = make_mesh("body", MP(P[body_vidx]), [[int(old2new[i]) for i in f[0]] for f in body_faces],
                 [f[1] for f in body_faces], UV)

# ------------------------------------------------------------------ rig (MPFB2 game_engine) + extras
rig = json.load(open(os.path.join(SRC, "mpfb", "rig.game_engine.json")))


def locate(spec):
    if spec["strategy"] == "CUBE":
        return MP(P[joint_groups[spec["cube_name"]]].mean(axis=0))
    if spec["strategy"] == "MEAN":
        return MP(P[spec["vertex_indices"]].mean(axis=0))
    if spec["strategy"] == "VERTEX":
        return MP(P[spec["vertex_index"]])
    raise ValueError(spec)


arm_data = bpy.data.armatures.new("soldier")
arm = link(bpy.data.objects.new("soldier", arm_data))
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode="EDIT")
eb = arm_data.edit_bones
order = []
def add(name):
    if name in order: return
    par = rig[name]["parent"]
    if par: add(par)
    order.append(name)
for n in rig: add(n)
for n in order:
    r = rig[n]
    b = eb.new(n)
    b.head = locate(r["head"]); b.tail = locate(r["tail"])
    if (b.tail - b.head).length < 1e-4:
        b.tail = b.head + mathutils.Vector((0, 0, 0.05))
    b.roll = r["roll"]
    if r["parent"]:
        b.parent = eb[r["parent"]]
    b.use_connect = False

# twist bones (UE layout): upper-arm twist near the shoulder, forearm twist near the wrist
for s in ("l", "r"):
    ua, la = eb[f"upperarm_{s}"], eb[f"lowerarm_{s}"]
    t = eb.new(f"upperarm_twist_01_{s}")
    t.head = ua.head.lerp(ua.tail, 0.0); t.tail = ua.head.lerp(ua.tail, 0.5); t.roll = ua.roll; t.parent = ua
    t = eb.new(f"lowerarm_twist_01_{s}")
    t.head = la.head.lerp(la.tail, 0.5); t.tail = la.tail; t.roll = la.roll; t.parent = la
bpy.ops.object.mode_set(mode="OBJECT")

# ------------------------------------------------------------------ weights (MPFB2 game_engine), twist split, <=4
W = json.load(open(os.path.join(SRC, "mpfb", "weights.game_engine.json")))["weights"]
groups = {}
for bone, pairs in W.items():
    vg = body.vertex_groups.new(name=bone); groups[bone] = vg
    for vi, w in pairs:
        n = old2new[vi]
        if n >= 0 and w > 0:
            vg.add([int(n)], float(w), "REPLACE")

bones = arm_data.bones
bv = np.array([v.co[:] for v in body.data.vertices])
for s in ("l", "r"):
    for src, dst, near_head in ((f"upperarm_{s}", f"upperarm_twist_01_{s}", True), (f"lowerarm_{s}", f"lowerarm_twist_01_{s}", False)):
        bsrc = bones[src]
        h, t = np.array(bsrc.head_local), np.array(bsrc.tail_local)
        axis = t - h; L2 = axis @ axis
        vg_s, vg_d = groups[src], body.vertex_groups.new(name=dst)
        for v in body.data.vertices:
            for g in v.groups:
                if g.group == vg_s.index and g.weight > 0:
                    u = float(np.clip((np.array(v.co) - h) @ axis / L2, 0, 1))
                    f = (1 - u / 0.6) if near_head else (u - 0.35) / 0.65
                    f = float(np.clip(f, 0, 1)) * (0.5 if near_head else 1.0)
                    w = g.weight
                    vg_s.add([v.index], w * (1 - f), "REPLACE")
                    if f > 0:
                        vg_d.add([v.index], w * f, "REPLACE")
                    break

bpy.context.view_layer.objects.active = body
body.select_set(True)
bpy.ops.object.vertex_group_clean(group_select_mode="ALL", limit=0.01)
bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)

# ------------------------------------------------------------------ proxies: eyes, eyebrows, eyelashes (mhclo)
def proxy(name, objp, clop):
    pv, puv, pf = read_obj(objp)
    clo = read_mhclo(clop)
    fitted = fit_mhclo(clo, P)
    ob = make_mesh(name, MP(fitted), [f[0] for f in pf], [f[1] for f in pf], puv)
    vg = ob.vertex_groups.new(name="head")
    vg.add(list(range(len(fitted))), 1.0, "REPLACE")
    return ob


eyes = proxy("eyes", f"{SA}/eyes/high-poly/high-poly.obj", f"{SA}/eyes/high-poly/high-poly.mhclo")
brows = proxy("eyebrows", f"{SA}/eyebrows/eyebrow001/eyebrow001.obj", f"{SA}/eyebrows/eyebrow001/eyebrow001.mhclo")
lashes = proxy("eyelashes", f"{SA}/eyelashes/eyelashes01/eyelashes01.obj", f"{SA}/eyelashes/eyelashes01/eyelashes01.mhclo")

# ------------------------------------------------------------------ materials (Cycles + glTF-compatible principled)
def img(path):
    return bpy.data.images.load(path, check_existing=True)


def mat_tex(name, tex, rough=0.5, alpha=False, sss=0.0):
    m = bpy.data.materials.new(name); m.use_nodes = True
    nt = m.node_tree; bsdf = nt.nodes["Principled BSDF"]
    t = nt.nodes.new("ShaderNodeTexImage"); t.image = img(tex)
    nt.links.new(t.outputs["Color"], bsdf.inputs["Base Color"])
    if alpha:
        nt.links.new(t.outputs["Alpha"], bsdf.inputs["Alpha"])
        m.blend_method = "HASHED" if hasattr(m, "blend_method") else None
    bsdf.inputs["Roughness"].default_value = rough
    if sss:
        bsdf.inputs["Subsurface Weight"].default_value = sss
        bsdf.inputs["Subsurface Radius"].default_value = (0.010, 0.004, 0.002)  # metres: red scatters furthest
        bsdf.inputs["Subsurface Scale"].default_value = 1.0
    return m


def skin_maps():
    """Second pass: the CC0 skin was pale and waxy. A field Marine of 1980 in June: the same painted skin warmed and
    darkened (sun), with low-frequency colour variation (blotches, a little redness); a roughness map (0.42-0.62:
    smoother where the painted skin is lighter and redder, as oily skin is, rougher in its darker creases) packed as
    ORM; a tiling pore / fine-wrinkle normal map at 0.3 mm a texel. The eyebrows darkened and thickened so they
    read under the brim."""
    tex = os.path.join(BUILD, "tex"); os.makedirs(tex, exist_ok=True)
    im = bpy.data.images.load(f"{SA}/skins/young_caucasian_male/young_lightskinned_male_diffuse.png")
    w, h = im.size
    px = np.array(im.pixels[:], dtype=np.float32).reshape(h, w, 4)[::-1]
    rgb = px[..., :3].astype(np.float64)
    lin = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    rng = np.random.default_rng(17)
    def blur_noise(n, sigma_px, seed):
        r = np.random.default_rng(seed).standard_normal((n, n))
        k = np.exp(-((np.fft.fftfreq(n)[None, :] ** 2 + np.fft.fftfreq(n)[:, None] ** 2) * (2 * np.pi * sigma_px) ** 2 / 2))
        f = np.real(np.fft.ifft2(np.fft.fft2(r) * k)); return f / f.std()
    blot = blur_noise(w, 18, 21)
    tan = np.array([0.64, 0.50, 0.38])                    # sun: darker, warmer (linear multipliers)
    lin = lin * tan[None, None, :] * (1 + 0.06 * blot)[..., None]
    lin[..., 0] *= 1 + 0.04 * np.clip(blur_noise(w, 40, 22), 0, None)
    srgb = np.where(lin <= 0.0031308, lin * 12.92, 1.055 * np.power(np.clip(lin, 0, None), 1 / 2.4) - 0.055)
    out = np.concatenate([np.clip(srgb, 0, 1), np.ones((h, w, 1))], -1).astype(np.float32)
    def save(arr, name, colorspace):
        o = bpy.data.images.new(name, arr.shape[1], arr.shape[0], alpha=True)
        o.colorspace_settings.name = colorspace
        o.pixels.foreach_set(arr[::-1].ravel()); o.filepath_raw = os.path.join(tex, name + ".png"); o.file_format = "PNG"; o.save()
        return o.filepath_raw
    c_path = save(out, "skin_c", "sRGB")
    lum = rgb.mean(-1); red = rgb[..., 0] - rgb[..., 2]
    rough = 0.55 - 0.10 * np.clip((lum - lum.mean()) / (lum.std() + 1e-6), -1.5, 1.5) / 1.5 - 0.06 * np.clip(red - red.mean(), -0.2, 0.2) / 0.2
    rough = rough.reshape(h // 4, 4, w // 4, 4).mean((1, 3)); lum = lum[::4, ::4]   # 512 px: roughness varies slowly
    orm = np.stack([np.ones_like(lum), np.clip(rough, 0.38, 0.68), np.zeros_like(lum), np.ones_like(lum)], -1).astype(np.float32)
    o_path = save(orm, "skin_orm", "Non-Color")
    N = 512                                             # pores: a tiling height field, 512 px = 150 mm (scale 1/0.15)
    hp = 0.6 * blur_noise(N, 0.8, 24) + 0.3 * blur_noise(N, 2.5, 25)
    pores = blur_noise(N, 0.6, 26); hp -= 0.8 * np.clip(pores - 1.6, 0, None)
    gx = np.roll(hp, -1, 1) - np.roll(hp, 1, 1); gy = np.roll(hp, -1, 0) - np.roll(hp, 1, 0)
    nrm = np.stack([-gx * 0.05, -gy * 0.05, np.ones_like(hp)], -1); nrm /= np.linalg.norm(nrm, axis=-1, keepdims=True)
    n_path = save(np.concatenate([nrm * 0.5 + 0.5, np.ones((N, N, 1))], -1).astype(np.float32), "skin_pores_n", "Non-Color")
    bi = bpy.data.images.load(f"{SA}/eyebrows/eyebrow001/eyebrow001.png")
    bw, bh = bi.size
    bp = np.array(bi.pixels[:], dtype=np.float32).reshape(bh, bw, 4)[::-1].copy()
    bp[..., :3] = np.array([0.11, 0.08, 0.06])            # dark brown hair
    bp[..., 3] = np.clip(bp[..., 3] * 1.6, 0, 1)
    b_path = save(bp, "eyebrow_c", "sRGB")
    return c_path, o_path, n_path, b_path


skin_c, skin_orm, skin_n, brow_c = skin_maps()
sk = mat_tex("skin", skin_c, 0.55, sss=0.12)
nt_ = sk.node_tree; b_ = nt_.nodes["Principled BSDF"]
ti = nt_.nodes.new("ShaderNodeTexImage"); ti.image = img(skin_orm); ti.image.colorspace_settings.name = "Non-Color"
sep = nt_.nodes.new("ShaderNodeSeparateColor"); nt_.links.new(ti.outputs["Color"], sep.inputs["Color"])
nt_.links.new(sep.outputs["Green"], b_.inputs["Roughness"])
uvn = nt_.nodes.new("ShaderNodeUVMap"); uvn.uv_map = body.data.uv_layers[0].name
mp = nt_.nodes.new("ShaderNodeMapping"); mp.inputs["Scale"].default_value = (1 / 0.15, 1 / 0.15, 1)
nt_.links.new(uvn.outputs["UV"], mp.inputs["Vector"])
tn = nt_.nodes.new("ShaderNodeTexImage"); tn.image = img(skin_n); tn.image.colorspace_settings.name = "Non-Color"
nt_.links.new(mp.outputs["Vector"], tn.inputs["Vector"])
nm = nt_.nodes.new("ShaderNodeNormalMap"); nm.inputs["Strength"].default_value = 0.6
nt_.links.new(tn.outputs["Color"], nm.inputs["Color"]); nt_.links.new(nm.outputs["Normal"], b_.inputs["Normal"])
body.data.materials.append(sk)
eyes.data.materials.append(mat_tex("eye", f"{SA}/eyes/materials/brown_eye.png", 0.08))
brows.data.materials.append(mat_tex("eyebrow", brow_c, 0.7, alpha=True))
lashes.data.materials.append(mat_tex("eyelash", f"{SA}/eyelashes/eyelashes01/eyelashes01.png", 0.7, alpha=True))

# ------------------------------------------------------------------ parent, then turn everything to face +Y
for ob in bpy.data.objects:
    ob.rotation_euler = (0, 0, math.pi)
    ob.select_set(True)
bpy.context.view_layer.objects.active = arm
bpy.ops.object.transform_apply(location=False, rotation=True, scale=False, properties=False)
for ob in (body, eyes, brows, lashes):
    ob.parent = arm
    mod = ob.modifiers.new("Armature", "ARMATURE"); mod.object = arm

# ------------------------------------------------------------------ sockets: eye point, weapon grip, IK targets
ev = np.array([eyes.matrix_world @ v.co for v in eyes.data.vertices])
lx = ev[ev[:, 0] < 0]; rx = ev[ev[:, 0] > 0]   # facing +Y: his left is -X
eye_l, eye_r = lx.mean(axis=0), rx.mean(axis=0)
cornea_y = ev[:, 1].max()
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode="EDIT")
eb = arm_data.edit_bones
mid = mathutils.Vector(((eye_l + eye_r) / 2).tolist())
b = eb.new("eye"); b.head = mid; b.tail = mid + mathutils.Vector((0, 0.05, 0)); b.parent = eb["head"]
# weapon bone: in the right palm, between the wrist and the middle knuckle, 25 mm to the palm side (refined by the
# grip pose); the M16A1's pistol grip axis is aligned to it by the weapon job.
hr, mr = eb["hand_r"], eb["middle_01_r"]
g = hr.head.lerp(mr.head, 0.55)
palm = (eb["index_01_r"].head - eb["pinky_01_r"].head).cross(mr.head - hr.head).normalized()
b = eb.new("weapon_r"); b.head = g + palm * 0.025 * (1 if palm.z < 0 else -1); b.tail = b.head + (mr.head - hr.head).normalized() * 0.08
b.parent = hr
for n, at in (("ik_foot_l", "foot_l"), ("ik_foot_r", "foot_r"), ("ik_hand_l", "hand_l"), ("ik_hand_r", "hand_r")):
    b = eb.new(n); b.head = eb[at].head; b.tail = eb[at].head + mathutils.Vector((0, 0, 0.06)); b.parent = eb["Root"]
bpy.ops.object.mode_set(mode="OBJECT")
arm.data.display_type = "STICK"

bpy.ops.wm.save_as_mainfile(filepath=os.path.join(BUILD, "body.blend"))
meta = {"height_target_weight": HW, "upperarm_target_weight": UA_W, "waist_target_weight": WAIST_W, "macro": MACRO, "eye_mid": mid[:], "eye_l": eye_l.tolist(), "eye_r": eye_r.tolist(),
        "cornea_front_y": float(cornea_y), "verts": len(body.data.vertices), "faces": len(body.data.polygons), "fit2": FIT2}
save_json(os.path.join(BUILD, "body_meta.json"), meta)
print("body", meta)
np.save(os.path.join(BUILD, "P_mh.npy"), P)          # shaped base mesh, MakeHuman units: proxies fit to it
save_json(os.path.join(BUILD, "frame.json"), {"ground_mp": float(ground)})
np.save(os.path.join(BUILD, "body_vidx.npy"), body_vidx)   # body mesh vertex i = base.obj vertex body_vidx[i]
