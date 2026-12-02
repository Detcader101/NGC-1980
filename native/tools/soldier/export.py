"""export.py: levels of detail, the GLB and the data beside it -> native/assets/soldier/

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/export.py

Writes soldier.glb (Y up, metres, facing -Z, soles at y = 0): one skin (the full skeleton), the near level as one mesh
per kit item (the outfit is data: a variant hides or swaps items), the middle and far levels as one merged mesh each,
and the clips rest + four stress poses. Beside it, skeleton.json: bones with parents and rest transforms, the eye,
sockets, hit capsules, the joint sets of the middle and far levels, the kit items and the counts.
"""
import os, sys, math
import numpy as np
import bpy, bmesh
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa
import surf

bpy.ops.wm.open_mainfile(filepath=os.path.join(BUILD, "posed.blend"))
scene = bpy.context.scene
arm = bpy.data.objects["soldier"]
# the unculled skin (weights_src) gives the hit capsules: its vertices grouped by their dominant bone
_ws = bpy.data.objects["weights_src"]
_gi = {vg.index: vg.name for vg in _ws.vertex_groups}
acc = {}
for v in _ws.data.vertices:
    if v.groups:
        d = max(v.groups, key=lambda x: x.weight)
        acc.setdefault(_gi[d.group], []).append(v.co.copy())
for n in ("weights_src", "rifle_standin"):
    if n in bpy.data.objects:
        bpy.data.objects.remove(bpy.data.objects[n])
meta = json.load(open(os.path.join(BUILD, "body_meta.json")))
kit_items = json.load(open(os.path.join(BUILD, "kit_items.json")))

# ------------------------------------------------------------------ boots on the ground: lift everything by the sole
meshes = [o for o in bpy.data.objects if o.type == "MESH"]
sole = min(v.co.z for v in bpy.data.objects["boots"].data.vertices)
lift = -sole
for o in meshes:
    o.data.transform(Matrix.Translation((0, 0, lift)))
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode="EDIT")
for b in arm.data.edit_bones:
    b.head.z += lift; b.tail.z += lift
bpy.ops.object.mode_set(mode="OBJECT")
for a in bpy.data.actions:       # root-moving poses carry absolute offsets: unchanged (they are relative to rest)
    pass

# ------------------------------------------------------------------ textures: colour maps as JPEG (no alpha), smaller GLB
for im in list(bpy.data.images):
    if not im.filepath or im.name.startswith(("eyebrow", "eyelash")):
        continue
    src = bpy.path.abspath(im.filepath)
    if src.lower().endswith(".png") and os.path.exists(src):
        w, h = im.size
        if max(w, h) > 2048:
            im.scale(2048, 2048 * h // w)
        dst = os.path.join(BUILD, "tex", "jpg", os.path.basename(src)[:-4] + ".jpg")
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        sc = scene.render.image_settings
        sc.file_format = "JPEG"; sc.quality = 90; sc.color_mode = "RGB"
        im.save_render(dst, scene=scene)
        cs = im.colorspace_settings.name
        im.filepath = dst; im.reload(); im.colorspace_settings.name = cs

# ------------------------------------------------------------------ the levels
NEAR_ITEMS = [o for o in meshes]
tri = lambda o: sum(len(p.vertices) - 2 for p in o.evaluated_get(bpy.context.evaluated_depsgraph_get()).data.polygons)


def apply_all(o):
    bpy.ops.object.select_all(action="DESELECT"); bpy.context.view_layer.objects.active = o; o.select_set(True)
    for m in list(o.modifiers):
        if m.type != "ARMATURE":
            bpy.ops.object.modifier_apply(modifier=m.name)
    o.select_set(False)


for o in meshes:
    apply_all(o)
    me = o.data
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.triangulate(bm, faces=bm.faces[:]); bm.to_mesh(me); bm.free()
near_tris = {o.name: len(o.data.polygons) for o in meshes}


def lod(name, ratio_of, drop, bones_keep):
    parts = []
    for o in meshes:
        if o.name in drop:
            continue
        c = o.copy(); c.data = o.data.copy(); scene.collection.objects.link(c); c.name = f"{name}_{o.name}"
        r = ratio_of(o)
        if r < 1:
            # second pass: Blender's collapse decimation breaks equal-cost ties in a run-dependent order (the vest's
            # middle and far levels differed between two rebuilds); a fixed 0.05 mm jitter (invisible at 25 m and beyond) makes the costs distinct
            jit = np.random.default_rng(len(o.name) * 7919 + len(c.data.vertices))
            co = np.empty(len(c.data.vertices) * 3); c.data.vertices.foreach_get("co", co)
            co += jit.uniform(-5e-5, 5e-5, co.shape); c.data.vertices.foreach_set("co", co); c.data.update()
            d = c.modifiers.new("dec", "DECIMATE"); d.ratio = r; d.use_collapse_triangulate = True
            if o.name == "vest":
                # the vest is broad, nearly flat panels: the collapse decimator's ties left its UVs and weights
                # run-dependent; a planar dissolve (deterministic) does the same job here
                d.decimate_type = "DISSOLVE"; d.angle_limit = math.radians(20 if r > 0.05 else 45)
                d.use_dissolve_boundaries = False
            bpy.ops.object.select_all(action="DESELECT"); bpy.context.view_layer.objects.active = c; c.select_set(True)
            bpy.ops.object.modifier_move_to_index(modifier="dec", index=0)
            bpy.ops.object.modifier_apply(modifier="dec")
        parts.append(c)
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join(); ob = parts[0]; ob.name = name
    ob.data.validate(clean_customdata=False)
    bm = bmesh.new(); bm.from_mesh(ob.data)
    bmesh.ops.dissolve_degenerate(bm, dist=1e-5, edges=bm.edges[:])
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    surf.canonical(bm)            # the decimation's output order varies between runs (second pass): sort it
    bm.to_mesh(ob.data); bm.free()
    # fold the weights of dropped joints into their nearest kept ancestor
    if bones_keep:
        B = arm.data.bones
        def keep_of(n):
            while n not in bones_keep:
                n = B[n].parent.name
            return n
        for vg in list(ob.vertex_groups):
            if vg.name in bones_keep or vg.name not in B:
                continue
            tgt = ob.vertex_groups.get(keep_of(vg.name)) or ob.vertex_groups.new(name=keep_of(vg.name))
            for v in ob.data.vertices:
                for g in v.groups:
                    if g.group == vg.index:
                        tgt.add([v.index], g.weight, "ADD")
            ob.vertex_groups.remove(vg)
        bpy.ops.object.select_all(action="DESELECT"); bpy.context.view_layer.objects.active = ob; ob.select_set(True)
        bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
        bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)
        ob.select_set(False)
    return ob


MID_BONES = ["Root", "pelvis", "spine_01", "spine_02", "spine_03", "neck_01", "head", "clavicle_l", "clavicle_r",
             "upperarm_l", "upperarm_r", "lowerarm_l", "lowerarm_r", "hand_l", "hand_r", "thigh_l", "thigh_r",
             "calf_l", "calf_r", "foot_l", "foot_r", "ball_l", "ball_r", "weapon_r"]
FAR_BONES = ["Root", "pelvis", "spine_02", "head", "upperarm_l", "upperarm_r", "lowerarm_l", "lowerarm_r", "hand_l",
             "hand_r", "thigh_l", "thigh_r", "calf_l", "calf_r", "foot_l", "foot_r"]
# budgets (SOLDIER.md "Tiers", findings): near 40-60k triangles, middle 5-8k, far 1-2k
mid = lod("soldier_lod1", lambda o: 0.24 if o.name == "body" else (0.12 if o.name == "helmet" else 0.075),
          {"eyebrows", "eyelashes", "eyes", "utilities_chest_pockets"}, set(MID_BONES))
far = lod("soldier_lod2", lambda o: 0.035 if o.name == "body" else (0.025 if o.name == "helmet" else (0.03 if o.name == "boots" else 0.012)),
          {"eyebrows", "eyelashes", "eyes", "first_aid_case", "utilities_pockets", "utilities_chest_pockets"}, set(FAR_BONES))
for o in meshes:
    o.name = "lod0_" + o.name
for o in bpy.data.objects:
    if o.type == "MESH":
        o.data.name = o.name

# ------------------------------------------------------------------ export
out = os.path.join(ASSETS, "soldier.glb")
bpy.ops.object.select_all(action="SELECT")
bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", use_selection=True, export_yup=True,
                          export_apply=False, export_skins=True, export_def_bones=False, export_influence_nb=4,
                          export_animations=True, export_animation_mode="ACTIONS", export_force_sampling=True,
                          export_frame_range=False, export_anim_single_armature=True, export_image_format="AUTO",
                          export_materials="EXPORT", export_morph=False, export_extras=False)

# ------------------------------------------------------------------ skeleton.json (glTF frame: x, z, -y of Blender)
def g(v):
    return [round(v[0], 5), round(v[2], 5), round(-v[1], 5)]


bones = []
for b in arm.data.bones:
    m = b.matrix_local if b.parent is None else b.parent.matrix_local.inverted() @ b.matrix_local
    t, q, _ = m.decompose()
    bones.append(dict(name=b.name, parent=b.parent.name if b.parent else None, head=g(b.head_local), tail=g(b.tail_local),
                      rest_local_translation=[round(x, 5) for x in t], rest_local_rotation_wxyz=[round(x, 6) for x in q]))
# hit capsules: from the bare skin's vertices dominated by each bone (radius = 75th percentile distance to the bone
# axis; the cloth and kit add 5-25 mm, not counted: armour is the vest's own item)
acc = {k: [p + Vector((0, 0, lift)) for p in v] for k, v in acc.items()}
caps = []
for b in arm.data.bones:
    pts = acc.get(b.name)
    if not pts or len(pts) < 30 or b.name.startswith(("index", "middle", "ring", "pinky", "thumb")):
        continue
    h, t = b.head_local, b.tail_local; ax = t - h; L2 = ax.length_squared
    ds, us = [], []
    for p in pts:
        u = max(0.0, min(1.0, (p - h).dot(ax) / L2)); ds.append((p - (h + ax * u)).length); us.append(u)
    caps.append(dict(bone=b.name, a=g(h), b=g(t), radius=round(float(np.percentile(ds, 75)), 4)))
eye = Vector(meta["eye_mid"]) + Vector((0, 0, lift))
rp = json.load(open(os.path.join(BUILD, "rifle_pose.json")))
B = arm.data.bones
sk = dict(
    file="soldier.glb", units="metres", up="+Y", forward="-Z (the figure faces -Z)", ground="soles at y = 0",
    boot_sole_lift_m=round(lift, 4), stature_barefoot_m=ANSUR50["stature"] / 1000, joints=len(bones),
    eye=dict(bone="eye", point=g(eye), note="midpoint of the eyeball centres; cornea front %.3f m ahead" % (meta["cornea_front_y"] - meta["eye_mid"][1])),
    sockets=dict(weapon_grip=dict(bone="weapon_r", point=g(B["weapon_r"].head_local)),
                 support_hand=dict(bone="hand_l", note="handguard 0.62 m from the butt in the shouldered pose"),
                 cheek=dict(bone="head", note="stock comb under the right eye, 68 mm below the sight line"),
                 helmet=dict(bone="head"), rifle_shouldered=dict(butt=g(Vector(rp["butt"]) + Vector((0, 0, lift))),
                                                                axis=g(rp["axis"]), up=g(rp["up"]))),
    bones=bones, hit_capsules=caps, tiers=dict(
        near=dict(bones="all", meshes=sorted(o.name for o in bpy.data.objects if o.name.startswith("lod0_"))),
        mid=dict(bones=MID_BONES, mesh="soldier_lod1"), far=dict(bones=FAR_BONES, mesh="soldier_lod2")),
    kit_items=kit_items, clips=[a.name for a in bpy.data.actions],
    triangles=dict(near=sum(near_tris.values()), near_by_item=near_tris, mid=len(mid.data.polygons) if all(len(p.vertices) == 3 for p in mid.data.polygons) else None,
                   far=len(far.data.polygons)),
)
save_json(os.path.join(ASSETS, "skeleton.json"), sk)
print("exported", out, os.path.getsize(out), "near", sum(near_tris.values()), "mid", len(mid.data.polygons), "far", len(far.data.polygons))
