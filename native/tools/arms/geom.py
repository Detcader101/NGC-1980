"""geom.py: the shapes the rifle is made of, as meshes with UVs in metres / tile (one texel density per material).

Blender frame (common.py): x = the rifle's right, y = station s (m forward of the butt plate), z = up off the bore axis.
  loft(...)    superellipse sections along stations (the stock, the receiver, the handguard): smooth normals from the
               surface, arc-length UVs (u along the stations, v around), seam on the bottom centre line
  lathe(...)   a profile r(s) turned about an axis parallel to y (barrel, suppressor, telescope); `keep` drops quads
               (slots, ports)
  box(...)     a bevelled box (fittings), UVs by box projection
  cyl(...)     a short cylinder along any axis (pins, knobs, screws)
"""
import math
import numpy as np
import bpy, bmesh
from mathutils import Vector, Matrix

COLL = None


def collection():
    global COLL
    if COLL is None:
        COLL = bpy.context.scene.collection
    return COLL


def superellipse(w, top, bot, nT, nB, N, lean=0.0):
    """Closed ring of N points (x, z) clockwise from the bottom centre: half-width w at height ym = (top + bot) / 2,
    upper half exponent nT, lower nB (2 = round, ~8 = boxy); lean narrows the upper half toward the top (tumblehome)."""
    ym = 0.5 * (top + bot); hu = top - ym; hd = ym - bot
    pts = []
    for i in range(N):
        t = 2 * math.pi * i / N - math.pi / 2          # -pi/2 = bottom
        c, s = math.cos(t), math.sin(t)
        n = nT if s > 0 else nB
        x = w * math.copysign(abs(c) ** (2.0 / n), c)
        z = math.copysign(abs(s) ** (2.0 / n), s)
        if s > 0:
            x *= 1.0 - lean * z
            z = ym + hu * z
        else:
            z = ym + hd * z
        pts.append((x, z))
    return np.array(pts)


def make_mesh(name, V, F, uv=None, mat=None, smooth=True, parent=None):
    """V (n,3), F list of index tuples, uv: per-face list of per-corner (u, v) or None."""
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in V], [], [tuple(f) for f in F])
    if uv is not None:
        lay = me.uv_layers.new(name="UVMap")
        k = 0
        for fi, poly in enumerate(me.polygons):
            for j, li in enumerate(poly.loop_indices):
                lay.data[li].uv = uv[fi][j]
    me.validate(clean_customdata=False)
    for p in me.polygons:
        p.use_smooth = smooth
    ob = bpy.data.objects.new(name, me)
    collection().objects.link(ob)
    if mat is not None:
        me.materials.append(mat)
    if parent is not None:
        ob.parent = parent
    return ob


def loft(name, ys, rings, tile, mat=None, caps=True, keep=None, smooth=True, flip=False):
    """ys: stations (m); rings: list of (N, 2) arrays (x, z), each starting at the bottom centre, clockwise seen from
    behind (x right, z up). UV: u = distance along y / tile[0], v = arc length from the bottom centre / tile[1]."""
    N = len(rings[0]); S = len(ys)
    V = []
    for y, r in zip(ys, rings):
        for x, z in r:
            V.append((x, y, z))
    V = np.array(V)
    F, UV = [], []
    arcs = []
    for r in rings:
        rr = np.vstack([r, r[:1]])
        arcs.append(np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(rr, axis=0), axis=1))]))
    for i in range(S - 1):
        for j in range(N):
            if keep is not None and not keep(i, j):
                continue
            a, b = i * N + j, i * N + (j + 1) % N
            c, d = (i + 1) * N + (j + 1) % N, (i + 1) * N + j
            f = (a, d, c, b) if not flip else (a, b, c, d)
            F.append(f)
            u0, u1 = ys[i] / tile[0], ys[i + 1] / tile[0]
            va, vb = arcs[i][j] / tile[1], arcs[i][j + 1] / tile[1]
            vc, vd = arcs[i + 1][j + 1] / tile[1], arcs[i + 1][j] / tile[1]
            UV.append([(u0, va), (u1, vd), (u1, vc), (u0, vb)] if not flip else [(u0, va), (u0, vb), (u1, vc), (u1, vd)])
    if caps:
        for i, rev in ((0, True), (S - 1, False)):
            base = len(V)
            ctr = V[i * N:(i + 1) * N].mean(axis=0)
            V = np.vstack([V, ctr[None]])
            for j in range(N):
                a, b = i * N + j, i * N + (j + 1) % N
                f = (base, a, b) if rev else (base, b, a)
                if flip:
                    f = f[::-1]
                F.append(f)
                UV.append([((V[k][0]) / tile[1], (V[k][2]) / tile[1]) for k in f])
    return make_mesh(name, V, F, UV, mat, smooth)


def lathe(name, prof, N, tile, cx=0.0, cz=0.0, mat=None, caps=(True, True), keep=None, smooth=True, phase=0.0):
    """prof: list of (y, r) along the axis through (cx, *, cz) parallel to y. Ring point j at angle phase + 2 pi j / N
    measured from the bottom (-z) toward +x. Smooth shading; a hard step in r gives a crease by repeated stations."""
    rings = []
    for y, r in prof:
        rings.append(np.array([(cx + r * math.sin(phase + 2 * math.pi * j / N), cz - r * math.cos(phase + 2 * math.pi * j / N))
                               for j in range(N)]))
    ys = [p[0] for p in prof]
    ob = loft(name, ys, rings, tile, mat, caps=False, keep=keep, smooth=smooth)
    if caps[0] or caps[1]:
        me = ob.data
        bm = bmesh.new(); bm.from_mesh(me)
        bm.verts.ensure_lookup_table()
        uvl = bm.loops.layers.uv.active
        for end, on in ((0, caps[0]), (len(prof) - 1, caps[1])):
            if not on or prof[end][1] <= 1e-6:
                continue
            vs = [bm.verts[end * N + j] for j in range(N)]
            f = bm.faces.new(vs if end == 0 else vs[::-1])
            f.smooth = False
            for l in f.loops:
                l[uvl].uv = ((l.vert.co.x - cx) / tile[1], (l.vert.co.z - cz) / tile[1])
        bm.to_mesh(me); bm.free()
    return ob


def box(name, c, size, bevel=0.0005, mat=None, tile=0.1, segs=1, rot=None):
    """A bevelled box centred at c (x, y, z) with size (sx, sy, sz); rot: Euler (rx, ry, rz) in degrees."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    if bevel > 0:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=bevel, segments=segs, profile=0.5, affect="EDGES")
    me = bpy.data.meshes.new(name); bm.to_mesh(me); bm.free()
    ob = bpy.data.objects.new(name, me); collection().objects.link(ob)
    if rot:
        me.transform(Matrix.LocRotScale(None, __import__("mathutils").Euler([math.radians(a) for a in rot]), None))
    me.transform(Matrix.Translation(Vector(c)))
    box_uv(ob, tile)
    if mat is not None:
        me.materials.append(mat)
    for p in me.polygons:
        p.use_smooth = False
    return ob


def cyl(name, c, axis, r, length, N=16, mat=None, tile=0.1, bevel=0.0):
    """A cylinder centred at c along axis 'x', 'y' or 'z'."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=N, radius1=r, radius2=r, depth=length)
    if bevel > 0:
        rim = [e for e in bm.edges if len(e.link_faces) == 2 and abs(e.link_faces[0].normal.dot(e.link_faces[1].normal)) < 0.5]
        bmesh.ops.bevel(bm, geom=rim, offset=bevel, segments=1, profile=0.5, affect="EDGES")
    me = bpy.data.meshes.new(name); bm.to_mesh(me); bm.free()
    rot = {"x": Matrix.Rotation(math.pi / 2, 4, "Y"), "y": Matrix.Rotation(math.pi / 2, 4, "X"), "z": Matrix.Identity(4)}[axis]
    me.transform(rot); me.transform(Matrix.Translation(Vector(c)))
    ob = bpy.data.objects.new(name, me); collection().objects.link(ob)
    box_uv(ob, tile)
    if mat is not None:
        me.materials.append(mat)
    for p in me.polygons:
        p.use_smooth = abs(p.normal.dot(Vector({"x": (1, 0, 0), "y": (0, 1, 0), "z": (0, 0, 1)}[axis]))) < 0.5
    return ob


def box_uv(ob, tile):
    """UVs by box projection in metres / tile: each face projected along its dominant normal axis."""
    me = ob.data
    if not me.uv_layers:
        me.uv_layers.new(name="UVMap")
    lay = me.uv_layers.active
    for p in me.polygons:
        n = p.normal; ax = max(range(3), key=lambda k: abs(n[k]))
        for li in p.loop_indices:
            co = me.vertices[me.loops[li].vertex_index].co
            u, v = [(co.y, co.z), (co.x, co.z), (co.x, co.y)][ax]
            lay.data[li].uv = (u / tile, v / tile)


def join(name, obs):
    """Join objects into one (materials kept per face)."""
    obs = [o for o in obs if o is not None]
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.join()
    ob = bpy.context.view_layer.objects.active
    ob.name = name; ob.data.name = name
    return ob


def set_origin(ob, p):
    """Move ob's origin to the point p (world) without moving its mesh."""
    p = Vector(p)
    ob.data.transform(Matrix.Translation(-p + ob.location))
    ob.location = p


def tris(ob):
    return sum(len(p.vertices) - 2 for p in ob.data.polygons)
