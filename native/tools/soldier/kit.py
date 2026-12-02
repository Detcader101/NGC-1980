"""kit.py: the 1980 Marine rifleman's kit, item by item, modelled by script to its dimensions and worn on the
garments of garments.py -> build/kit.blend

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/kit.py

Items and their sources: findings part 3 (the dimension table). Each item is its own object with thickness, bound
to the skeleton (rigid to one bone for hard items; weights from the body for what bends with him: vest, belt,
suspenders), so the outfit is data (a list of item names: kit_items in skeleton.json).
"""
import os, sys, math
import numpy as np
import bpy, bmesh
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa
import surf, mats

bpy.ops.wm.open_mainfile(filepath=os.path.join(BUILD, "garments.blend"))
scene = bpy.context.scene
arm = bpy.data.objects["soldier"]; body = bpy.data.objects["body"]; suit = bpy.data.objects["utilities"]
B = arm.data.bones
TEX = mats.TEX
ITEMS = {}

# ------------------------------------------------------------------ materials
lin = mats.srgb_to_lin
# second pass: the webbing's own colour / normal / ORM tile (textures.py, 200 mm) instead of constants
M_WEB = mats.principled("webbing_od", color_tex=os.path.join(TEX, "web_c.png"), normal_tex=os.path.join(TEX, "web_n.png"),
                        normal_strength=0.6, orm_tex=os.path.join(TEX, "web_orm.png"), uv_scale=1 / 0.20)
VEST_RGB = (66, 69, 49)        # OD ballistic nylon (darker than the first pass's 84, 86, 60: the 1980 photograph)
M_VEST_PLAIN = mats.principled("vest_nylon_plain", color=lin(VEST_RGB), normal_tex=os.path.join(TEX, "web_n.png"),
                               normal_strength=0.45, orm_tex=os.path.join(TEX, "web_orm.png"), uv_scale=1 / 0.20)
M_COVER = mats.principled("mitchell_cover", color_tex=os.path.join(TEX, "mitchell_c.png"), rough=0.9, uv_scale=1 / 0.5)
_n = M_COVER.node_tree                      # the cover's cotton weave (its own scale: the twill tile at 50 mm)
_t = _n.nodes.new("ShaderNodeTexImage"); _t.image = mats.img(os.path.join(TEX, "twill_n.png"), True)
_m = _n.nodes.new("ShaderNodeMapping"); _m.inputs["Scale"].default_value = (10, 10, 1)
_u = _n.nodes.new("ShaderNodeUVMap"); _u.uv_map = "UVMap"
_n.links.new(_u.outputs["UV"], _m.inputs["Vector"]); _n.links.new(_m.outputs["Vector"], _t.inputs["Vector"])
_nm = _n.nodes.new("ShaderNodeNormalMap"); _nm.inputs["Strength"].default_value = 0.5
_n.links.new(_t.outputs["Color"], _nm.inputs["Color"]); _n.links.new(_nm.outputs["Normal"], _n.nodes["Principled BSDF"].inputs["Normal"])
M_LINER = mats.principled("helmet_liner", color=lin((40, 42, 30)), rough=0.7)
M_BLACK = mats.principled("black_fittings", color=lin((22, 22, 20)), rough=0.4, metal=0.0)
M_STEEL = mats.principled("blackened_steel", color=lin((40, 40, 38)), rough=0.45, metal=0.8)


def finish(ob, mat, bevel=None, solid=None, solid_offset=-1, mat2=None):
    for m in ([mat] + ([mat2] if mat2 else [])):
        ob.data.materials.append(m)
    if solid:
        s = ob.modifiers.new("thick", "SOLIDIFY"); s.thickness = solid; s.offset = solid_offset; s.use_rim = True
        if mat2:
            s.material_offset = 1; s.material_offset_rim = 1
    if bevel:
        b = ob.modifiers.new("bevel", "BEVEL"); b.width = bevel; b.segments = 3; b.limit_method = "ANGLE"
    surf.apply_mods(ob)
    return ob


def uv_box(ob, size=1.0):
    bpy.ops.object.select_all(action="DESELECT"); bpy.context.view_layer.objects.active = ob; ob.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.cube_project(cube_size=size); bpy.ops.object.mode_set(mode="OBJECT"); ob.select_set(False)


def join(name, parts):
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join(); parts[0].name = name
    return parts[0]


def box(name, w, d, h, bevel=0.008, seg=3):
    """A box w (x) by d (y, out from the body) by h (z), origin at the centre of its back face's top edge."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co = Vector((v.co.x * w, (v.co.y + 0.5) * d, (v.co.z - 0.5) * h))
    me = bpy.data.meshes.new(name); bm.to_mesh(me); bm.free()
    ob = bpy.data.objects.new(name, me); scene.collection.objects.link(ob)
    if bevel:
        b = ob.modifiers.new("bevel", "BEVEL"); b.width = bevel; b.segments = seg
        surf.apply_mods(ob)
    for p in ob.data.polygons:
        p.use_smooth = True
    return ob


def place(ob, origin, n_out, up=(0, 0, 1)):
    n = Vector(n_out).normalized(); u = Vector(up)
    x = u.cross(n).normalized(); z = n.cross(x).normalized()
    m = Matrix((x, n, z)).transposed().to_4x4(); m.translation = Vector(origin)
    ob.data.transform(m); ob.data.update()
    return ob


def tube_mesh(name, pts, radius, sides=8):
    """A tube (closed at the ends) along a polyline of Vectors, radius in metres."""
    V, F = [], []
    n = len(pts)
    for k, p in enumerate(pts):
        t = (pts[min(k + 1, n - 1)] - pts[max(k - 1, 0)]).normalized()
        a = t.orthogonal().normalized(); b = t.cross(a)
        for s in range(sides):
            ang = 2 * math.pi * s / sides
            V.append(p + (a * math.cos(ang) + b * math.sin(ang)) * radius)
    for k in range(n - 1):
        for s in range(sides):
            s2 = (s + 1) % sides
            F.append([k * sides + s, k * sides + s2, (k + 1) * sides + s2, (k + 1) * sides + s])
    F.append(list(range(sides))[::-1]); F.append([(n - 1) * sides + s for s in range(sides)])
    return surf.mesh_obj(name, V, F)


def box_lattice(xs, ys, zs):
    """The surface of the box [-1, 1]^3 as quads on the lattice xs x ys x zs (each from -1 to 1), outward."""
    ids, V, F = {}, [], []
    def vid(i, j, k):
        key = (i, j, k)
        if key not in ids:
            ids[key] = len(V); V.append((xs[i], ys[j], zs[k]))
        return ids[key]
    nx, ny, nz = len(xs) - 1, len(ys) - 1, len(zs) - 1
    for i, s in ((0, -1), (nx, 1)):
        for j in range(ny):
            for k in range(nz):
                q = [vid(i, j, k), vid(i, j + 1, k), vid(i, j + 1, k + 1), vid(i, j, k + 1)]
                F.append(q if s > 0 else q[::-1])
    for j, s in ((0, -1), (ny, 1)):
        for k in range(nz):
            for i in range(nx):
                q = [vid(i, j, k), vid(i, j, k + 1), vid(i + 1, j, k + 1), vid(i + 1, j, k)]
                F.append(q if s > 0 else q[::-1])
    for k, s in ((0, -1), (nz, 1)):
        for i in range(nx):
            for j in range(ny):
                q = [vid(i, j, k), vid(i + 1, j, k), vid(i + 1, j + 1, k), vid(i, j + 1, k)]
                F.append(q if s > 0 else q[::-1])
    return np.array(V), F


def pouch(name, w, d, h, flap, bulge, mat, origin, n_out, up=(0, 0, 1), snaps=1, curve=0.0, keeper=False,
          seg=(5, 3, 8), round_n=4.5):
    """A soft stitched pouch (LC-1 nylon): a rounded box (superellipsoid of exponent round_n) w across, d out from
    the body, h tall, its back flat, its front pillowed by `bulge`, optionally curved round the hip (`curve`: depth
    lost at the sides, m); a flap with thickness over the top coming `flap` down the front and sides, its hem a
    little loose; snaps (small domes) or the plastic slide keeper on the flap's front. Placed with the centre of its
    back face at origin, facing n_out. Returns one object (mat on the body and flap, black fittings on the rest)."""
    zf = 1 - 2 * flap / h
    zs = sorted(set(np.round(np.concatenate([np.linspace(-1, zf, seg[2]), [zf + (1 - zf) * 0.5, 1.0]]), 6)))
    xs = np.linspace(-1, 1, seg[0] + 1); ys = np.linspace(-1, 1, seg[1] + 1)
    L, F = box_lattice(xs, ys, np.array(zs))
    s = (np.abs(L) ** round_n).sum(1) ** (1 / round_n)
    P = L / s[:, None] * np.array([w / 2, d / 2, h / 2])
    back = L[:, 1] <= -0.999
    P[back, 1] = -d / 2
    fr = np.clip((P[:, 1] + d / 2) / d, 0, 1)
    X, Z = P[:, 0] / (w / 2), P[:, 2] / (h / 2)
    P[:, 1] += bulge * np.clip(1 - X ** 2, 0, 1) * np.clip(1 - Z ** 2, 0, 1) ** 0.7 * fr
    P[:, 1] -= curve * X ** 2 * fr
    body = surf.mesh_obj(name, P, F)
    # the flap: the faces at and above the flap line, except the back, lifted off the body
    fl = [f for f in F if min(L[v][2] for v in f) >= zf - 1e-6 and not all(L[v][1] <= -0.999 for v in f)]
    used = sorted({v for f in fl for v in f}); rm = {o: k for k, o in enumerate(used)}
    bm = bmesh.new(); bm.from_mesh(body.data); bm.normal_update(); bm.verts.ensure_lookup_table()
    nrm = {v: bm.verts[v].normal.copy() for v in used}; bm.free()
    FP = []
    for v in used:
        p = Vector(P[v]) + nrm[v] * 0.0022
        if abs(L[v][2] - zf) < 1e-6 and L[v][1] > -0.999:      # the hem hangs a little loose
            p += Vector((0, 0, -0.004)) + nrm[v] * 0.0015
        FP.append(p)
    flap_ob = surf.mesh_obj(name + "_flap", FP, [[rm[v] for v in f] for f in fl])
    sm = flap_ob.modifiers.new("thick", "SOLIDIFY"); sm.thickness = 0.0022; sm.offset = 1; sm.use_rim = True
    surf.apply_mods(flap_ob)
    parts = [body, flap_ob]
    front_y = d / 2 + bulge * 0.6 + 0.0045
    zc = h / 2 - flap + 0.006
    if keeper:   # the plastic slide keeper the flap's tab goes through (one hand: push, lift)
        k_ = box(name + "_keeper", 0.024, 0.007, 0.030, 0.002)
        for v in k_.data.vertices:
            v.co += Vector((0, front_y - 0.004, zc + 0.012))
        parts.append(k_)
    else:
        for xk in ([0.0] if snaps == 1 else np.linspace(-w * 0.28, w * 0.28, snaps)):
            V_, F_ = [], []
            for r_, z_ in ((0.0045, 0.0), (0.0040, 0.0018), (0.0, 0.0026)):
                for a in range(8 if r_ else 1):
                    ang = 2 * math.pi * a / 8
                    V_.append((xk + r_ * math.cos(ang), front_y + z_ - 0.001, zc + r_ * math.sin(ang)))
            F_ = [[a, (a + 1) % 8, 8 + (a + 1) % 8, 8 + a] for a in range(8)] + [[8 + a, 8 + (a + 1) % 8, 16] for a in range(8)]
            parts.append(surf.mesh_obj(name + "_snap", V_, F_))
    for o in parts[2:]:
        o.data.materials.append(M_BLACK)
    for o in parts[:2]:
        o.data.materials.append(mat)
    ob = join(name, parts[:2] + parts[2:])
    uv_box(ob, 1.0)
    # into place: local x across, y out, z up
    n = Vector(n_out).normalized(); u = Vector(up)
    xx = u.cross(n).normalized(); zz = n.cross(xx).normalized()
    m = Matrix((xx, n, zz)).transposed().to_4x4(); m.translation = Vector(origin) + n * (d / 2)
    ob.data.transform(m); ob.data.update()
    return ob


def vest_maps(arc_plate, arc_top, circ):
    """The M1955 vest's relief in its own UVs (u = azimuth, v = arc length / VEST_VSPAN): height field -> normal map,
    cavity occlusion + roughness (ORM) and colour. arc_plate / arc_top: per azimuth (NAz), the arc length from the
    hem to the top of the plate rows and to the collar's base; circ: rows of (mean arc, circumference)."""
    N = 1024
    uu, vv = np.meshgrid((np.arange(N) + 0.5) / N, (np.arange(N) + 0.5) / N)
    vm = vv * VEST_VSPAN                                      # metres up from the hem
    th = uu * 2 * np.pi
    ia = (uu * NAz).astype(int) % NAz
    ap, at = np.asarray(arc_plate)[ia], np.asarray(arc_top)[ia]
    ca, cc = np.array([c[0] for c in circ]), np.array([c[1] for c in circ])
    cm = np.interp(vm, ca, cc)                                # metres per unit u at this height
    um = uu * cm
    h = np.zeros((N, N))
    S = lambda e0, e1, x: np.clip((x - e0) / (e1 - e0), 0, 1) ** 2 * (3 - 2 * np.clip((x - e0) / (e1 - e0), 0, 1))
    # hem binding
    h += 0.0006 * S(0.016, 0.012, vm)
    # Doron plate rows (lower torso, front and back): shingled, each row's lower edge over the row below
    plate = S(0.012, 0.016, vm) * S(0.004, -0.004, vm - ap)
    L = 0.052; f = np.mod((vm - 0.014) / L, 1.0)
    h += plate * 0.0013 * ((1 - f) ** 1.5 * S(0.0, 0.06, f))
    # the yoke over the shoulders: ribbed channels parallel to the hem
    yoke = S(-0.004, 0.004, vm - ap) * S(0.004, -0.004, vm - at)
    g = np.mod((vm - ap) / 0.030, 1.0)
    h += yoke * 0.0009 * np.sin(np.pi * g) ** 0.6
    # the collar: vertical channels
    col = S(-0.003, 0.003, vm - at)
    g2 = np.mod(um / 0.022, 1.0)
    h += col * 0.0010 * np.sin(np.pi * g2) ** 0.6
    h += 0.0005 * S(at + VEST_COLLAR - 0.010, at + VEST_COLLAR - 0.006, vm)   # the collar's top binding
    # the laced sides (his left and right, below the armpit): the gap recessed, cords crossing, eyelets at its edges
    lace = np.zeros((N, N))
    for c in (0.25, 0.75):
        du = (uu - c) * cm
        side = S(0.004, -0.004, vm - (ap - 0.015)) * S(0.020, 0.012, np.abs(du))
        gap = S(0.009, 0.007, np.abs(du)) * side
        ph = np.mod(vm / 0.026, 1.0)
        x1 = 0.0068 * (2 * np.abs(2 * ph - 1) - 1)
        cord = ((np.abs(du - x1) < 0.0016) | (np.abs(du + x1) < 0.0016)) * gap
        eye = (np.hypot(np.abs(du) - 0.0105, (np.mod(vm, 0.026) - 0.013)) < 0.0028) * side
        h += -0.0020 * gap + 0.0014 * cord + 0.0006 * eye
        lace = np.maximum(lace, gap)
    # the cloth's own small irregularity
    rng = np.random.default_rng(5)
    nz = np.real(np.fft.ifft2(np.fft.fft2(rng.standard_normal((N, N))) * np.exp(-((np.fft.fftfreq(N)[None, :] ** 2 + np.fft.fftfreq(N)[:, None] ** 2) * (N / 60) ** 2))))
    nz /= nz.std()
    h += 0.00012 * nz
    # normal map (OpenGL: +u = red, +v = green); texel sizes in metres
    dv = VEST_VSPAN / N; du = cm / N
    gx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / (2 * du)
    gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / (2 * dv)
    nrm = np.stack([-gx, -gy, np.ones_like(h)], -1); nrm /= np.linalg.norm(nrm, axis=-1, keepdims=True)
    mats.save_px((nrm * 0.5 + 0.5)[::-1], os.path.join(TEX, "vest_n.png"))
    # cavity occlusion: how far below its blurred neighbourhood a texel lies
    k = np.exp(-((np.fft.fftfreq(N)[None, :] ** 2 + np.fft.fftfreq(N)[:, None] ** 2) * (N / 25) ** 2))
    hb = np.real(np.fft.ifft2(np.fft.fft2(h) * k))
    cav = np.clip((hb - h) / 0.0008, 0, 1)
    ao = 1 - 0.55 * cav - 0.25 * lace
    rough = 0.64 + 0.05 * nz.clip(-2, 2) / 2 + 0.06 * cav
    mats.save_px(np.stack([ao, rough, np.zeros_like(ao)], -1)[::-1], os.path.join(TEX, "vest_orm.png"))
    ridge = np.clip((h - hb) / 0.0006, 0, 1)
    base = np.array(VEST_RGB) / 255.0
    col_ = base[None, None, :] * (1 + 0.07 * ridge - 0.10 * cav + 0.02 * nz.clip(-2, 2) / 2)[..., None]
    mats.save_px(col_[::-1], os.path.join(TEX, "vest_c.png"), noncolor=False)


BELT_TILE = 0.0508   # the belt's eyelets: two staggered rows (FM 21-15 p. 90 figure); spacing 2 in, our reading


def belt_tile():
    """One tile of the LC-1 belt (BELT_TILE along x BELT_W across): woven nylon, the bound edges, two staggered rows
    of black eyelets -> belt_c / belt_n / belt_orm."""
    W_, H_ = 256, 288
    u, v = np.meshgrid((np.arange(W_) + 0.5) / W_ * BELT_TILE, (np.arange(H_) + 0.5) / H_ * 0.057)
    h = 0.00008 * np.sin((u + v) * 2 * np.pi / 0.0011)                       # twill
    edge = (v < 0.0035) | (v > 0.057 - 0.0035)
    h += 0.0005 * edge
    metal = np.zeros_like(u); hole = np.zeros_like(u)
    for cu, cv in ((0.25, 0.0145), (0.75, 0.0425)):
        for k in (-1, 0, 1):
            r = np.hypot(u - (cu + k) * BELT_TILE, v - cv)
            metal = np.maximum(metal, ((r < 0.0042) & (r > 0.0021)) * 1.0)
            hole = np.maximum(hole, (r <= 0.0021) * 1.0)
    h += 0.0008 * metal - 0.0015 * hole
    du, dv = BELT_TILE / W_, 0.057 / H_
    gx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / (2 * du); gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / (2 * dv)
    nrm = np.stack([-gx, -gy, np.ones_like(h)], -1); nrm /= np.linalg.norm(nrm, axis=-1, keepdims=True)
    mats.save_px((nrm * 0.5 + 0.5)[::-1], os.path.join(TEX, "belt_n.png"))
    web = np.array((56, 58, 40)) / 255.0; blk = np.array((26, 26, 25)) / 255.0
    col = web[None, None, :] * (1 - metal - hole)[..., None] + blk[None, None, :] * metal[..., None] + 0.02 * hole[..., None]
    col *= (1 + 0.05 * edge)[..., None]
    mats.save_px(col[::-1], os.path.join(TEX, "belt_c.png"), noncolor=False)
    orm = np.stack([1 - 0.6 * hole, 0.75 - 0.33 * metal, 0.8 * metal], -1)
    mats.save_px(orm[::-1], os.path.join(TEX, "belt_orm.png"))


# ------------------------------------------------------------------ helmet: M1 shell + Mitchell cover + band + straps
# M1 steel helmet: 279 mm long, 235-241 mm wide, 178 mm high (findings 3a; reference/people SOURCES)
HL, HW, HH = 0.279, 0.238, 0.178
bv = np.array([v.co[:] for v in body.data.vertices])
head = bv[(bv[:, 2] > 1.62) & (bv[:, 2] < 1.72) & (np.abs(bv[:, 0]) < 0.12)]
crown = bv[:, 2].max()
hc = Vector(((head[:, 0].max() + head[:, 0].min()) / 2, (head[:, 1].max() + head[:, 1].min()) / 2, 0))
SUSP = 0.032                      # liner suspension: shell crown this far above the scalp
top = crown + SUSP + 0.004
FRONT_RAISE = 0.050               # the visor's rim stands this much above the side rim
NA = 40                           # second pass: 40 x 17 (was 48 x 24), rows dense at the brim's flare and the crown
TS = sorted({0.0, 0.035, 0.08} | {round(math.sin(math.pi / 2 * u), 6) for u in np.linspace(0.12, 1.0, 14)})
NT = len(TS) - 1
HELMET_TILT = 4.0                 # degrees, front up (pivot in the head): the brim just above the brows (photo)


def shell_point(phi, t, grow=0.0):
    """phi 0 = front (+Y); t 0 = rim .. 1 = crown. Superelliptic sections, rounded dome, flared brim."""
    cf = max(0.0, math.cos(phi)) ** 2
    z0 = FRONT_RAISE * cf + 0.006 * max(0.0, -math.cos(phi)) ** 2       # rim height above the lowest point
    z = z0 + (HH - z0) * (t ** 1.0)
    g = max(0.0, 1 - (z / HH) ** 2.3) ** (1 / 2.3)
    flare = 0.010 * max(0.0, 1 - (z - z0) / 0.028) ** 2
    a, b = HL / 2 - 0.010 + flare + grow, HW / 2 - 0.010 + flare + grow
    c, s = math.cos(phi), math.sin(phi)
    p = 2.6
    r = (abs(c / a) ** p + abs(s / b) ** p) ** (-1 / p) * g
    return Vector((r * s, r * c, z))


def shell_mesh(name, grow=0.0, tmax=1.0):
    V, F, U = [], [], []
    for j in range(NT + 1):
        t = TS[j] * tmax
        for i in range(NA):
            phi = 2 * math.pi * i / NA
            V.append(shell_point(phi, t, grow)); U.append((i / NA * 0.8, t * 0.25))
    V.append(Vector((0, 0, HH + grow))); U.append((0.4, 0.26))
    for j in range(NT):
        for i in range(NA):
            a, b = j * NA + i, j * NA + (i + 1) % NA
            F.append([a, a + NA, b + NA, b])
    pole = len(V) - 1
    for i in range(NA):
        F.append([NT * NA + (i + 1) % NA, NT * NA + i, pole])
    return surf.mesh_obj(name, V, F, U)


hm = shell_mesh("helmet")
# the cover's cloth: slack wrinkles as a small displacement
tx = bpy.data.textures.new("cover_wr", "CLOUDS"); tx.noise_scale = 0.03
d = hm.modifiers.new("wr", "DISPLACE"); d.texture = tx; d.strength = 0.002; d.mid_level = 0.5; d.texture_coords = "LOCAL"
finish(hm, M_COVER, solid=0.006, solid_offset=-1, mat2=M_LINER)
def _rim(phi):
    c = math.cos(phi)
    return FRONT_RAISE * max(0.0, c) ** 2 + 0.006 * max(0.0, -c) ** 2
# the band (25 mm elastic) runs all round, parallel to the rim, 48-72 mm above it, 4 mm proud of the cover
V, F, U = [], [], []
for i in range(NA * 2):
    phi = 2 * math.pi * i / (NA * 2); z0 = _rim(phi)
    for dz in (0.048, 0.072):
        V.append(shell_point(phi, dz / (HH - z0), 0.004)); U.append((i / NA * 0.4, dz))
for i in range(NA * 2):
    a_, b_ = 2 * i, 2 * ((i + 1) % (NA * 2))
    F.append([a_, b_, b_ + 1, a_ + 1])
band = surf.mesh_obj("helmet_band", V, F, U)
finish(band, M_BLACK, solid=0.002, solid_offset=1)
straps = []
for sx in (-1, 1):
    # chin straps (19 mm) hanging free from the bales at the sides, as in the 1980 photograph: down past the cheek,
    # the ribbon turning a little as it falls, a buckle on one side, the hook on the other
    V, F, U = [], [], []
    b0 = shell_point(math.pi / 2 * sx, 0.035, 0.002)
    N_ = 10
    for k in range(N_ + 1):
        f = k / N_
        p = Vector((b0.x - sx * (0.004 * f + 0.020 * f * f), b0.y + 0.016 * f - 0.002 * f * f, b0.z - 0.078 * f + 0.006 * f * f))
        tw = math.radians(25 * f * f) * sx
        w = Vector((0, math.cos(tw), -math.sin(tw) * 0.2)).normalized() * 0.0095
        V += [p - w, p + w]; U += [(0, f * 0.08), (0.019, f * 0.08)]
        if k:
            F.append([2 * k - 2, 2 * k - 1, 2 * k + 1, 2 * k])
    st = finish(surf.mesh_obj("chinstrap", V, F, U), M_WEB, solid=0.0012)
    end = Vector(V[-1]).lerp(Vector(V[-2]), 0.5)
    bk = box("chin_buckle" if sx < 0 else "chin_hook", 0.004, 0.022 if sx < 0 else 0.012, 0.026 if sx < 0 else 0.018, 0.001)
    for v in bk.data.vertices:
        v.co += end + Vector((0, -0.011 if sx < 0 else -0.006, 0.004))
    straps += [st, finish(bk, M_STEEL)]
helmet = join("helmet", [hm, band] + straps)
# sit it on the head: tipped HELMET_TILT front up about a pivot inside the head, its crown centred over the skull
pivot = Vector((0, 0, HH - 0.10))
R_ = Matrix.Translation(pivot) @ Matrix.Rotation(math.radians(HELMET_TILT), 4, "X") @ Matrix.Translation(-pivot)
helmet.data.transform(R_)
crown_ = R_ @ Vector((0, 0, HH))
helmet.data.transform(Matrix.Translation(Vector((hc.x, hc.y - 0.004, top)) - crown_))
surf.rigid(helmet, "head", arm); ITEMS["helmet"] = dict(bone="head", source="M1 shell 279 x 238 x 178 mm; Mitchell cover green side (photo 1980-06-10)")

# ------------------------------------------------------------------ M1955 armor vest, sampled over the coat
# A grid (azimuth x meridian) whose points are found by rays from inside the torso out to the coat: horizontal rays
# from a vertical axis up to the armpits, then rays tilted up from a centre in the upper chest over the shoulders to
# the neck. Armholes = the side sectors above the armpit at low tilt. Second pass: the shell stands 9 mm off the coat
# and bridges the chest's hollows (VEST_CONVEX), 14 mm thick; a 48 mm stand-up collar; its relief (the Doron plates'
# overlapping rows over the lower torso, the ribbed ballistic-nylon yoke over the shoulders, the collar's channels,
# the edge binding, the laced sides) is drawn by vest_maps() as a height field in the vest's own UVs and turned into
# normal, ORM and colour maps; a rope ridge on the right shoulder; two bellows pockets with flaps and snaps.
VEST_BOT, Z_AX, Z_C = 1.000, 1.300, 1.360
VEST_OFF, VEST_CONVEX, VEST_THICK, VEST_COLLAR = 0.009, 0.75, 0.014, 0.048
VEST_VSPAN = 0.80
suit_tree, _ = surf.bvh(suit)
NAz, NZ, NE = 64, 18, 12
rows = []
for j in range(NZ + NE + 1):
    row = []
    for i in range(NAz):
        th = 2 * math.pi * i / NAz
        if j <= NZ:
            z = VEST_BOT + (Z_C - VEST_BOT) * j / NZ
            o = Vector((0, -0.015, z)); d = Vector((math.sin(th), math.cos(th), 0))
            e = 0.0
        else:
            e = math.radians(74) * (j - NZ) / NE
            o = Vector((0, -0.015, Z_C)); d = Vector((math.sin(th) * math.cos(e), math.cos(th) * math.cos(e), math.sin(e)))
            z = None
        hit, nrm, _, _ = suit_tree.ray_cast(o, d, 0.5)
        if hit is None:
            hit, nrm = o + d * 0.15, d
        if nrm.dot(d) < 0:
            nrm = -nrm
        row.append((hit + d * VEST_OFF, th, (hit.z if z is None else z), e))
    rows.append(row)
# the vest is stiff: over the lower torso it bridges the hollows of the chest and back instead of following them.
# Each horizontal row is pulled toward its convex section (support function round the axis; the armhole sectors,
# where the rays meet the sleeves, left out)
ax0 = Vector((0, -0.015, 0))
for j in range(NZ + 1):
    pts = rows[j]
    keep = [k for k, r in enumerate(pts) if not (abs(math.sin(r[1])) > 0.78 and r[2] > Z_AX - 0.02)]
    rad = {k: (Vector((pts[k][0].x, pts[k][0].y, 0)) - ax0).length for k in keep}
    for k, r in enumerate(pts):
        if k not in rad:
            continue
        hk = max(rad[m] * math.cos(pts[m][1] - r[1]) for m in keep if math.cos(pts[m][1] - r[1]) > 0)
        w = VEST_CONVEX * (1 - 0.6 * max(0.0, (r[2] - 1.22) / 0.14))       # less toward the shoulders
        dvec = Vector((math.sin(r[1]), math.cos(r[1]), 0))
        p = r[0] + dvec * (max(hk, rad[k]) - rad[k]) * w
        pts[k] = (p, r[1], r[2], r[3])
V = [r[0] for row in rows for r in row]
# UVs for the vest's own maps: u = azimuth / 2 pi (front centre = 0, under the zip), v = arc length up each meridian
# from the hem, in metres / VEST_VSPAN
arc = [[0.0] * NAz]
for j in range(1, len(rows)):
    arc.append([arc[-1][i] + (rows[j][i][0] - rows[j - 1][i][0]).length for i in range(NAz)])
U = [(rows[j][i][1] / (2 * math.pi), arc[j][i] / VEST_VSPAN) for j in range(len(rows)) for i in range(NAz)]
F = []
for j in range(len(rows) - 1):
    for i in range(NAz):
        a_, b_ = j * NAz + i, j * NAz + (i + 1) % NAz
        cells = [rows[j][i], rows[j][(i + 1) % NAz], rows[j + 1][i], rows[j + 1][(i + 1) % NAz]]
        side = max(abs(math.sin(c[1])) for c in cells)
        hz = max(c[2] for c in cells)
        tilt = min(c[3] for c in cells)
        if side > 0.80 and hz > Z_AX and tilt < math.radians(33):
            continue                                                       # armhole
        if side > 0.95 and tilt < math.radians(38):
            continue
        F.append([a_, b_, b_ + NAz, a_ + NAz])
vest = surf.mesh_obj("vest", V, F)
lay = vest.data.uv_layers.new(name="UVMap")
for p in vest.data.polygons:                          # per loop, so that the faces across the front seam wrap
    us = [U[vest.data.loops[li].vertex_index] for li in p.loop_indices]
    wrap = max(u for u, _ in us) - min(u for u, _ in us) > 0.5
    for li, (u, v) in zip(p.loop_indices, us):
        lay.data[li].uv = (u + 1.0 if wrap and u < 0.5 else u, v)
bm = bmesh.new(); bm.from_mesh(vest.data)
bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
for _ in range(4):
    bmesh.ops.smooth_vert(bm, verts=[v for v in bm.verts if not v.is_boundary], factor=0.5,
                          use_axis_x=True, use_axis_y=True, use_axis_z=True)
# stand-up collar: the neck edge raised VEST_COLLAR, flaring out a little (the 1980 photograph: up to the jaw)
bm.edges.ensure_lookup_table()
uvl = bm.loops.layers.uv["UVMap"]
neck = [e for e in bm.edges if e.is_boundary and all(v.co.z > 1.44 for v in e.verts)]
if neck:
    src_v = {v for e in neck for v in e.verts}
    r = bmesh.ops.extrude_edge_only(bm, edges=neck)
    newv = [g for g in r["geom"] if isinstance(g, bmesh.types.BMVert)]
    src_uv = {}
    for v in src_v:
        for l in v.link_loops:
            src_uv[v.co.to_tuple(6)] = l[uvl].uv.copy()
    for v in newv:
        base = src_uv.get(v.co.to_tuple(6))
        v.co += Vector((0, 0, VEST_COLLAR)) + Vector((v.co.x, v.co.y + 0.015, 0)).normalized() * 0.008
        for l in v.link_loops:
            if base is not None:
                l[uvl].uv = (l[uvl].uv.x, base.y + VEST_COLLAR / VEST_VSPAN)
    # the collar's middle ring, so that it curves rather than folds
    mid = bmesh.ops.subdivide_edges(bm, edges=[e for e in bm.edges if (e.verts[0] in newv) != (e.verts[1] in newv)], cuts=1)
    for v in [g for g in mid["geom_inner"] if isinstance(g, bmesh.types.BMVert)]:
        v.co += Vector((v.co.x, v.co.y + 0.015, 0)).normalized() * -0.002
bm.normal_update()
out = sum((f.normal.dot(Vector((f.calc_center_median().x, f.calc_center_median().y + 0.015, 0))) for f in bm.faces))
if out < 0:
    bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
surf.canonical(bm)                     # the subdivision's element order varies between runs: fix it
bm.to_mesh(vest.data); bm.free()
circ = [(sum(arc[j]) / NAz, sum((rows[j][(i + 1) % NAz][0] - rows[j][i][0]).length for i in range(NAz))) for j in range(len(rows))]
vest_maps([arc[14][i] for i in range(NAz)], [arc[-1][i] for i in range(NAz)], circ)   # row 14: z 1.28, the plates' top
M_VEST = mats.principled("vest_nylon", color_tex=os.path.join(TEX, "vest_c.png"), normal_tex=os.path.join(TEX, "vest_n.png"),
                         orm_tex=os.path.join(TEX, "vest_orm.png"))
finish(vest, M_VEST, solid=VEST_THICK, solid_offset=1)
ITEMS["vest"] = dict(bone="weights", source="M1955 armor vest (photo 1980-06-10; NPS-FM-09-118): shell 14 mm, collar 48 mm, plate rows, ribbed yoke, rope ridge, laced sides, two bellows pockets")

# vest's zip placket (front centre) with the zip on it, the rope ridge, two lower bellows pockets
vtree, _ = surf.bvh(vest)
V, F, U = surf.strap(vtree, [(0, 0.3, VEST_BOT + 0.01), (0, 0.3, 1.25), (0, 0.3, 1.46 + VEST_COLLAR * 0.8)], [(0, 1, 0)] * 3, 0.026, offset=0.0015)
zip_ = finish(surf.mesh_obj("vest_zip", V, F, U), M_VEST_PLAIN, solid=0.003, solid_offset=1)
V, F, U = surf.strap(vtree, [(0, 0.3, VEST_BOT + 0.015), (0, 0.3, 1.25), (0, 0.3, 1.46 + VEST_COLLAR * 0.75)], [(0, 1, 0)] * 3, 0.007, offset=0.0048)
zteeth = finish(surf.mesh_obj("vest_zip_teeth", V, F, U), M_BLACK, solid=0.0015, solid_offset=1)
# rope ridge: a cord sewn in a fold over the right shoulder, front to back along the armhole (stops the rifle's sling
# slipping off the shoulder)
rp = []
for t in np.linspace(0, 1, 13):
    a = math.pi * (0.10 + 0.80 * t)                                  # front (t 0) over the top to the back (t 1)
    guide = Vector((0.183, 0.100 * math.cos(a) - 0.012, 1.36 + 0.105 * math.sin(a)))
    hit, nrm = surf.project(vtree, guide, (0.25, math.cos(a), math.sin(a) * 1.2))
    if hit is not None:
        rp.append((hit, nrm))
ridge = finish(tube_mesh("rope_ridge", [p + n * 0.0045 for p, n in rp], 0.0065, 8), M_VEST_PLAIN)
vp = []
for sx in (-1, 1):
    hit, nrm = surf.project(vtree, (0.090 * sx, 0.12, 1.095), (0.25 * sx, 1, 0))
    nrm = Vector((nrm.x, nrm.y, 0)).normalized()
    vp.append(pouch(f"vest_pocket_{'l' if sx < 0 else 'r'}", 0.160, 0.026, 0.135, flap=0.046, bulge=0.010,
                    mat=M_VEST_PLAIN, origin=hit + nrm * 0.001, n_out=nrm, snaps=1, curve=0.0))
vest = join("vest", [vest, zip_, zteeth, ridge] + vp)

# ------------------------------------------------------------------ LC-1 individual equipment belt (2.25 in)
BELT_Z, BELT_W = 1.035, 0.057
otree, _ = surf.bvh(vest, suit)
axis = Vector((0, -0.01, BELT_Z))
NB = 96
ring = []
for i in range(NB):
    th = 2 * math.pi * i / NB
    dvec = Vector((math.sin(th), math.cos(th), 0))
    hit, nrm = surf.project(otree, axis, dvec, reach=0.28)
    ring.append(hit + dvec * 0.0025)
V, F, U, L = [], [], [], 0.0
for i, p in enumerate(ring):
    if i:
        L += (p - ring[i - 1]).length
    V += [p - Vector((0, 0, BELT_W / 2)), p + Vector((0, 0, BELT_W / 2))]; U += [(L, 0), (L, BELT_W)]
for i in range(NB):
    a, b = 2 * i, 2 * ((i + 1) % NB)
    F.append([a, b, b + 1, a + 1])
belt_tile()
M_BELT = mats.principled("belt_web", color_tex=os.path.join(TEX, "belt_c.png"), normal_tex=os.path.join(TEX, "belt_n.png"),
                         orm_tex=os.path.join(TEX, "belt_orm.png"))
U = [(u / BELT_TILE, v / BELT_W) for u, v in U]     # the belt's tile: one eyelet pair per BELT_TILE along it
belt = finish(surf.mesh_obj("belt", V, F, U), M_BELT, solid=0.003, solid_offset=1)
front = ring[0]
# the quick-release buckle (two black halves), FM 21-15 p. 90-91
buckle = place(box("buckle", 0.074, 0.011, 0.052, 0.004), front + Vector((0, 0.003, 0.026)), (0, 1, 0))
latch = place(box("buckle_latch", 0.030, 0.006, 0.044, 0.002), front + Vector((0, 0.014, 0.022)), (0, 1, 0))
finish(buckle, M_BLACK); finish(latch, M_BLACK)
belt = join("belt", [belt, buckle, latch])


def belt_point(th):
    """Outer belt surface at angle th (0 = front, + toward his right), with its outward normal."""
    k = int(round(th / (2 * math.pi) * NB)) % NB
    p, q = ring[(k - 1) % NB], ring[(k + 1) % NB]
    t = (q - p).normalized(); n = t.cross(Vector((0, 0, 1))).normalized()
    if n.dot(Vector((ring[k].x, ring[k].y, 0))) < 0:
        n = -n
    return ring[k] + n * 0.004, n


def hang(ob, th, top_above_belt, h):
    """Move a pouch built in its own frame (back face centre at the origin, facing +y) onto the belt at angle th,
    hung on its ALICE clips with its top top_above_belt over the belt's top edge."""
    p, n = belt_point(th)
    n = Vector((n.x, n.y, 0)).normalized()
    x = Vector((0, 0, 1)).cross(n).normalized(); z = n.cross(x)
    m = Matrix((x, n, z)).transposed().to_4x4()
    m.translation = p + n * 0.004 + Vector((0, 0, BELT_Z + BELT_W / 2 + top_above_belt - h / 2 - p.z))
    ob.data.transform(m); ob.data.update()
    return ob


# ------------------------------------------------------------------ small-arms ammunition cases (two), on the belt
# FM 21-15 (1977) p. 92: each holds three 30-round M16 magazines, a fragmentation grenade pocket on each side, a
# plastic fastener "that can be opened and closed with one hand". Size: our estimate from the magazine (three
# 30-round magazines side by side, ~25 x 70 x 190 mm each, plus the cloth): no dimensioned drawing found.
def ammo_case(name, th):
    W, D, H = 0.105, 0.075, 0.190
    parts = [pouch(name, W, D, H, flap=0.062, bulge=0.007, mat=M_WEB, origin=(0, 0, 0), n_out=(0, 1, 0), keeper=True,
                   seg=(5, 3, 8))]
    for sx in (-1, 1):   # grenade pockets: a sleeve on each side with a snap strap
        parts.append(pouch(name + "_gren", 0.040, 0.030, 0.080, flap=0.022, bulge=0.004, mat=M_WEB,
                           origin=(sx * (W / 2 - 0.002), D * 0.55, -H * 0.20), n_out=(sx, 0, 0), seg=(3, 2, 4)))
    return hang(join(name, parts), th, 0.022, H)


cases = [ammo_case("ammo_case_l", -math.radians(36)), ammo_case("ammo_case_r", math.radians(36))]


# ------------------------------------------------------------------ 1-quart canteens in covers (two), E-tool carrier
# FM 21-15 p. 92: the cover carries the plastic canteen and the metal cup, with a small pocket for purification
# tablets. Sizes: our estimates (the 1-qt canteen ~ 190 x 140 x 75 mm with the cup): no dimensioned drawing found.
def canteen(name, th, sx):
    W, D, H = 0.145, 0.088, 0.195
    parts = [pouch(name, W, D, H, flap=0.048, bulge=0.010, mat=M_WEB, origin=(0, 0, 0), n_out=(0, 1, 0), snaps=2,
                   curve=0.022, round_n=3.2, seg=(6, 3, 7))]
    parts.append(pouch(name + "_tabs", 0.055, 0.016, 0.070, flap=0.020, bulge=0.003, mat=M_WEB,
                       origin=(sx * (W / 2 - 0.004), D * 0.5, -H * 0.12), n_out=(sx, 0.25, 0), seg=(2, 1, 3)))
    return hang(join(name, parts), th, 0.035, H)


cant = [canteen("canteen_l", -math.radians(116), -1), canteen("canteen_r", math.radians(116), 1)]
# LC-1 intrenching-tool carrier (FM 21-15 p. 92, "plastic"): a stiff case under a big flap; size: estimate (the
# folding tool's blade and folded handle)
etool = hang(pouch("etool_carrier", 0.172, 0.062, 0.255, flap=0.075, bulge=0.003, mat=M_WEB, origin=(0, 0, 0),
                   n_out=(0, 1, 0), snaps=1, round_n=6.0, seg=(5, 2, 8)), -math.radians(160), 0.050, 0.255)


# ------------------------------------------------------------------ LC-1 suspenders + first-aid case on the left strap
# FM 21-15 pp. 90-91: padded shoulder straps from the chest over the shoulders to a junction high on the back; below
# it one strap, then two, to the belt behind; in front a narrow strap from the pad's buckle down to a hook on the belt.
def pad(tree, pts, dirs, width, puff, offset, nac=4, step=0.02):
    """A strap laid on a surface, nac segments across with a pillowed section (puff at the middle)."""
    V0, F0, U0 = surf.strap(tree, pts, dirs, width, offset=offset, step=step)
    n_st = len(V0) // 2
    V, U, F = [], [], []
    for i in range(n_st):
        a, b = V0[2 * i], V0[2 * i + 1]
        if i and i < n_st - 1:
            t = (V0[2 * i + 2] + V0[2 * i + 3] - V0[2 * i - 2] - V0[2 * i - 1])
        else:
            t = (V0[min(2 * i + 2, len(V0) - 2)] + V0[min(2 * i + 3, len(V0) - 1)] - V0[max(2 * i - 2, 0)] - V0[max(2 * i - 1, 1)])
        nn = (b - a).cross(t).normalized()
        if nn.dot(a - Vector((0, -0.01, a.z))) < 0:
            nn = -nn
        for k in range(nac + 1):
            f = k / nac
            V.append(a.lerp(b, f) + nn * puff * math.sin(math.pi * f) ** 0.7); U.append((f * width, U0[2 * i][1]))
    for i in range(n_st - 1):
        for k in range(nac):
            a_ = i * (nac + 1) + k
            F.append([a_, a_ + 1, a_ + nac + 2, a_ + nac + 1])
    return V, F, U


stree, _ = surf.bvh(vest)
sus, hw = [], []
FRONT, BACK = 0.2, -0.2
for sx in (-1, 1):
    # front strap, belt hook to the pad's buckle
    V, F, U = surf.strap(stree, [(0.100 * sx, FRONT, 1.068), (0.112 * sx, FRONT, 1.235)], [(0.15 * sx, 1, 0)] * 2,
                         0.025, offset=0.003)
    sus.append(finish(surf.mesh_obj(f"suspender_front_{sx}", V, F, U), M_WEB, solid=0.003, solid_offset=1))
    # the pad, over the shoulder to the junction on the back
    pts = [(0.114 * sx, FRONT, 1.225), (0.120 * sx, FRONT, 1.36), (0.125 * sx, 0.02, 1.52), (0.112 * sx, BACK, 1.40),
           (0.045 * sx, BACK, 1.295)]
    dirs = [(0.15 * sx, 1, 0.1), (0.1 * sx, 1, 0.4), (0.3 * sx, 0, 1), (0.1 * sx, -1, 0.4), (0.05 * sx, -1, 0.1)]
    V, F, U = pad(stree, pts, dirs, 0.064, 0.004, 0.004, nac=3, step=0.028)
    sus.append(finish(surf.mesh_obj(f"suspender_pad_{sx}", V, F, U), M_WEB, solid=0.004, solid_offset=1))
    # the two lower back straps, from below the junction strap out to the belt
    V, F, U = surf.strap(otree, [(0.0, BACK, 1.19), (0.080 * sx, BACK, 1.068)], [(0, -1, 0)] * 2, 0.025, offset=0.006)
    sus.append(finish(surf.mesh_obj(f"suspender_back_{sx}", V, F, U), M_WEB, solid=0.003, solid_offset=1))
    for (pp, dd, w_, h_) in (((0.112 * sx, FRONT, 1.232), (0.15 * sx, 1, 0.1), 0.034, 0.020),     # pad's slide buckle
                             ((0.100 * sx, FRONT, 1.072), (0.15 * sx, 1, 0), 0.020, 0.030),        # hook at the belt
                             ((0.080 * sx, BACK, 1.072), (0.15 * sx, -1, 0), 0.020, 0.030)):       # hook behind
        hit, nrm = surf.project(otree, pp, dd)
        if hit is not None:
            hw.append(finish(place(box("susp_hw", w_, 0.005, h_, 0.0015), hit + nrm * 0.006 + Vector((0, 0, h_ / 2)), nrm), M_BLACK))
V, F, U = surf.strap(otree, [(0.0, BACK, 1.30), (0.0, BACK, 1.185)], [(0, -1, 0)] * 2, 0.032, offset=0.007)
sus.append(finish(surf.mesh_obj("suspender_back", V, F, U), M_WEB, solid=0.003, solid_offset=1))
hit, nrm = surf.project(otree, (0.0, BACK, 1.29), (0, -1, 0.1))
hw.append(finish(place(box("susp_junction", 0.046, 0.006, 0.026, 0.002), hit + nrm * 0.011 + Vector((0, 0, 0.013)), nrm), M_BLACK))
suspenders = join("suspenders", sus + hw)
# first aid dressing / compass case (FM 21-15 p. 92) on the left pad; size: estimate (a field dressing ~ 100 x 80 x 40 mm)
hit, nrm = surf.project(stree, (-0.118, 0.0, 1.31), (-0.15, 1, 0.1))
fa = pouch("first_aid_case", 0.088, 0.048, 0.112, flap=0.040, bulge=0.005, mat=M_WEB, origin=hit + nrm * 0.012,
           n_out=Vector((nrm.x, nrm.y, 0)).normalized(), snaps=1, seg=(3, 2, 5))

# ------------------------------------------------------------------ bind
src = bpy.data.objects.get("weights_src")
wsrc = src
VEST_BONES = {"pelvis", "spine_01", "spine_02", "spine_03", "clavicle_l", "clavicle_r"}
# Second pass, the armholes: with the arms overhead the coat's shoulder rose through the vest at the armhole, because
# the vest follows only the trunk and the clavicles. A copy of the vest takes the skin's full weights; near each
# shoulder joint (within ARM_R, fading out) the vest's own weights are blended toward them, the upper-arm share
# halved (the rim lifts with the shoulder but the stiff shell does not follow the arm). The collar is out of reach.
ARM_R0, ARM_R1, ARM_SHARE = 0.07, 0.16, 1.0
vest_full = vest.copy(); vest_full.data = vest.data.copy(); scene.collection.objects.link(vest_full)
surf.bind(vest_full, wsrc, arm, smooth_iter=4)
full_w = [{vest_full.vertex_groups[g.group].name: g.weight for g in v.groups} for v in vest_full.data.vertices]
bpy.data.objects.remove(vest_full)
for ob, how in ((vest, wsrc), (belt, wsrc), (suspenders, wsrc)):
    surf.bind(ob, how, arm, smooth_iter=4)
    # a stiff vest and its straps follow the trunk and the shoulder girdle only (no neck, head or arm bones):
    # with the arms overhead, arm weights tore the collar
    for vg in list(ob.vertex_groups):
        if vg.name not in VEST_BONES:
            ob.vertex_groups.remove(vg)
    bpy.ops.object.select_all(action="DESELECT"); bpy.context.view_layer.objects.active = ob; ob.select_set(True)
    bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)
    for v in ob.data.vertices:
        if not v.groups:
            ob.vertex_groups["spine_03" if v.co.z > 1.2 else "pelvis"].add([v.index], 1.0, "REPLACE")
    if ob is vest:
        sh = {s_: B[f"upperarm_{s_}"].head_local.copy() for s_ in "lr"}
        keep = VEST_BONES | {"upperarm_l", "upperarm_r", "upperarm_twist_01_l", "upperarm_twist_01_r"}
        n_cor = 0
        for v in ob.data.vertices:
            d = min((v.co - sh["l"]).length, (v.co - sh["r"]).length)
            if d >= ARM_R1:
                continue
            t = min(1.0, (ARM_R1 - d) / (ARM_R1 - ARM_R0)); t = t * t * (3 - 2 * t)
            own = {ob.vertex_groups[g.group].name: g.weight for g in v.groups}
            fw = {k: w * (ARM_SHARE if k.startswith("upperarm") else 1.0) for k, w in full_w[v.index].items() if k in keep}
            mix = {k: (1 - t) * own.get(k, 0.0) + t * fw.get(k, 0.0) for k in sorted(set(own) | set(fw))}
            top = sorted(mix.items(), key=lambda kv: (-kv[1], kv[0]))[:4]     # sorted: string sets vary per run
            tot = sum(w for _, w in top) or 1.0
            for k in own:
                ob.vertex_groups[k].remove([v.index])
            for k, w in top:
                if w > 0.005:
                    (ob.vertex_groups.get(k) or ob.vertex_groups.new(name=k)).add([v.index], w / tot, "REPLACE")
            n_cor += 1
        print("vest armhole corrective weights on", n_cor, "vertices")
    ob.select_set(False)
for ob, bone in ((cases[0], "pelvis"), (cases[1], "pelvis"), (cant[0], "pelvis"), (cant[1], "pelvis"),
                 (etool, "pelvis"), (fa, "spine_03")):
    surf.rigid(ob, bone, arm)
ITEMS.update({"belt": dict(bone="weights", source="LC-1 individual equipment belt, 57 mm (2.25 in) webbing"),
              "suspenders": dict(bone="weights", source="LC-1 suspenders (FM 21-15 pp. 90-91): pads 64 mm, straps 25-32 mm, buckles, hooks"),
              "ammo_case_l": dict(bone="pelvis"), "ammo_case_r": dict(bone="pelvis"),
              "canteen_l": dict(bone="pelvis"), "canteen_r": dict(bone="pelvis"),
              "etool_carrier": dict(bone="pelvis"), "first_aid_case": dict(bone="spine_03")})
ITEMS["utilities_chest_pockets"] = dict(bone="weights", source="utility coat chest pockets, slanted flaps (second pass)", note="under the vest: hide in outfits that wear it")
save_json(os.path.join(BUILD, "kit_items.json"), ITEMS)
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(BUILD, "kit.blend"))
print("kit", {o.name: len(o.data.polygons) for o in bpy.data.objects if o.type == "MESH"})
