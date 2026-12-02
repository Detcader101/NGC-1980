"""surf.py: building on a body's surface (rest pose), shared by garments.py and kit.py."""
import numpy as np
import bpy, bmesh, mathutils
from mathutils import Vector
from mathutils.bvhtree import BVHTree


def bvh(*objs):
    """One BVH over the evaluated (modifiers applied, rest pose) surfaces of objs, in world space."""
    dg = bpy.context.evaluated_depsgraph_get()
    bm = bmesh.new()
    for ob in objs:
        arm_mods = [m for m in ob.modifiers if m.type == "ARMATURE"]
        for m in arm_mods:
            m.show_viewport = False
        dg.update()
        e = ob.evaluated_get(dg)
        me = e.to_mesh()
        me.transform(ob.matrix_world)
        bm.from_mesh(me)
        e.to_mesh_clear()
        for m in arm_mods:
            m.show_viewport = True
    bm.normal_update()
    return BVHTree.FromBMesh(bm), bm


def project(tree, p, n_out, reach=0.35):
    """The outermost hit on the surface seen from outside along -n_out (location, normal) or (None, None)."""
    p = Vector(p); n = Vector(n_out).normalized()
    hit, nrm, _, _ = tree.ray_cast(p + n * reach, -n, reach * 2)
    if hit is None:
        hit, nrm, _, _ = tree.find_nearest(p)
        if hit is None:
            return None, None
    if nrm.dot(n) < 0:
        nrm = -nrm
    return hit, nrm


def mesh_obj(name, verts, faces, uvs=None, coll=None):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    if uvs is not None:
        lay = me.uv_layers.new(name="UVMap")
        lay.data.foreach_set("uv", np.array([uvs[i] for f in faces for i in f], dtype=np.float32).ravel())
    me.validate(); me.update()
    for p in me.polygons:
        p.use_smooth = True
    ob = bpy.data.objects.new(name, me)
    (coll or bpy.context.scene.collection).objects.link(ob)
    return ob


def project_axis(tree, p, a, b):
    """Hit on a shell seen from inside: ray from the nearest point of segment a-b out through p."""
    p, a, b = Vector(p), Vector(a), Vector(b)
    ab = b - a; t = max(0.0, min(1.0, (p - a).dot(ab) / ab.dot(ab)))
    o = a + ab * t; d = (p - o).normalized()
    hit, nrm, _, _ = tree.ray_cast(o, d, 0.6)
    if hit is None:
        return None, None
    if nrm.dot(d) < 0:
        nrm = -nrm
    return hit, nrm


def patch(tree, center, n_out, up, w, h, nu=10, nv=12, offset=0.003, bulge=0.0, bulge_pow=0.5, taper=0.0, axis=None):
    """A rectangle conformed to the surface: grid laid on the plane (center, n_out, up), each point projected onto the
    surface and lifted by offset + bulge * (pillow profile). UVs in metres. Returns (verts, faces, uvs)."""
    n = Vector(n_out).normalized(); u = Vector(up).cross(n).normalized(); v = n.cross(u).normalized()
    c = Vector(center)
    V, UV = [], []
    for j in range(nv + 1):
        for i in range(nu + 1):
            s, t = i / nu - 0.5, j / nv - 0.5
            ww = w * (1 - taper * (t + 0.5))
            p = c + u * (s * ww) + v * (t * h)
            hit, nrm = project_axis(tree, p, *axis) if axis else project(tree, p, n)
            if hit is None:
                hit, nrm = p, n
            prof = (max(0.0, 1 - (2 * s) ** 2) * max(0.0, 1 - (2 * t) ** 2)) ** bulge_pow
            V.append(hit + nrm * (offset + bulge * prof)); UV.append((s * ww, t * h))
    F = [[j * (nu + 1) + i, j * (nu + 1) + i + 1, (j + 1) * (nu + 1) + i + 1, (j + 1) * (nu + 1) + i]
         for j in range(nv) for i in range(nu)]
    return V, F, UV


def strap(tree, pts, n_dirs, width, offset=0.004, step=0.02, thick_side=None):
    """A flat strap laid along a path on the surface: pts are rough guide points, n_dirs the outward direction to
    look from at each. Returns (verts, faces, uvs) of a strip (2 verts per station), uv in metres."""
    P, N = [], []
    for k in range(len(pts) - 1):
        a, b = Vector(pts[k]), Vector(pts[k + 1])
        na, nb = Vector(n_dirs[k]), Vector(n_dirs[k + 1])
        m = max(1, int((b - a).length / step))
        for i in range(m + (1 if k == len(pts) - 2 else 0)):
            f = i / m
            p = a.lerp(b, f); nd = na.lerp(nb, f).normalized()
            hit, nrm = project(tree, p, nd)
            if hit is not None:
                P.append(hit); N.append(nrm)
    # smooth the path and normals a little
    for _ in range(3):
        P = [P[0]] + [(P[i - 1] + P[i] * 2 + P[i + 1]) / 4 for i in range(1, len(P) - 1)] + [P[-1]]
        N = [N[0]] + [(N[i - 1] + N[i] * 2 + N[i + 1]).normalized() for i in range(1, len(N) - 1)] + [N[-1]]
    V, UV, F, L = [], [], [], 0.0
    for i, (p, n) in enumerate(zip(P, N)):
        t = (P[min(i + 1, len(P) - 1)] - P[max(i - 1, 0)]).normalized()
        s = t.cross(n).normalized()
        q = p + n * offset
        if i:
            L += (P[i] - P[i - 1]).length
        V += [q - s * width / 2, q + s * width / 2]; UV += [(0, L), (width, L)]
        if i:
            k = 2 * i
            F.append([k - 2, k - 1, k + 1, k])
    return V, F, UV


def bind(ob, src, arm, smooth_iter=0):
    """Weights from src (nearest face, interpolated), cleaned, <= 4, normalised; parented to the armature."""
    for vg in src.vertex_groups:
        if vg.name not in ob.vertex_groups:
            ob.vertex_groups.new(name=vg.name)
    dt = ob.modifiers.new("dt", "DATA_TRANSFER"); dt.object = src
    dt.use_vert_data = True; dt.data_types_verts = {"VGROUP_WEIGHTS"}; dt.vert_mapping = "POLYINTERP_NEAREST"
    dt.layers_vgroup_select_src = "ALL"; dt.layers_vgroup_select_dst = "NAME"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = ob; ob.select_set(True)
    bpy.ops.object.modifier_move_to_index(modifier="dt", index=0)
    bpy.ops.object.modifier_apply(modifier="dt")
    if smooth_iter:
        ob.vertex_groups.active_index = 0
        bpy.ops.object.mode_set(mode="WEIGHT_PAINT")
        bpy.ops.object.vertex_group_smooth(group_select_mode="ALL", factor=0.5, repeat=smooth_iter)
        bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.object.vertex_group_clean(group_select_mode="ALL", limit=0.01)
    bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
    bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)
    ob.parent = arm
    if not any(m.type == "ARMATURE" for m in ob.modifiers):
        m = ob.modifiers.new("Armature", "ARMATURE"); m.object = arm
    ob.select_set(False)


def rigid(ob, bone, arm):
    """Bind every vertex of ob to one bone."""
    vg = ob.vertex_groups.new(name=bone); vg.add(list(range(len(ob.data.vertices))), 1.0, "REPLACE")
    ob.parent = arm
    m = ob.modifiers.new("Armature", "ARMATURE"); m.object = arm


def apply_mods(ob, keep=("ARMATURE",)):
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = ob; ob.select_set(True)
    for m in list(ob.modifiers):
        if m.type not in keep:
            bpy.ops.object.modifier_apply(modifier=m.name)
    ob.select_set(False)


def canonical(bm):
    """Sort a bmesh's vertices, edges and faces by position (second pass: some bmesh operators, e.g. subdivide_edges,
    create elements in an order that changes from run to run, which made soldier.glb differ between two rebuilds)."""
    for v in bm.verts:                   # and quantise to 1 micrometre: a subdivided edge's midpoint can differ in its
        v.co = [round(c, 6) for c in v.co]   # last bit with the edge's (run-dependent) direction
    key = lambda co: tuple(round(c, 6) for c in co)
    uvl = bm.loops.layers.uv.active; dl = bm.verts.layers.deform.active
    def vkey(v):                         # position, then (for coincident vertices) their UVs and weights
        k = key(v.co)
        if uvl is not None:
            k += tuple(sorted((round(l[uvl].uv.x, 6), round(l[uvl].uv.y, 6)) for l in v.link_loops))
        if dl is not None:
            k += tuple(sorted((g, round(w, 6)) for g, w in v[dl].items()))
        return k
    def by(seq, k):                      # BMElemSeq.sort wants a number: rank the elements by the tuple key
        rank = {e: i for i, e in enumerate(sorted(seq, key=k))}
        seq.sort(key=lambda e: rank[e])
    by(bm.verts, vkey)
    bm.verts.index_update()
    by(bm.edges, lambda e: tuple(sorted((e.verts[0].index, e.verts[1].index))))
    by(bm.faces, lambda f: tuple(sorted(v.index for v in f.verts)) + (len(f.verts),))
    bm.verts.index_update(); bm.edges.index_update(); bm.faces.index_update()
