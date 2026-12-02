"""export.py: the three levels, the GLB and the data beside it -> native/assets/arms/

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/arms/export.py

m21.glb (Y up, metres, the muzzle toward -Z, the bore axis on y = 0, the butt plate's rear at z = 0):
  node `m21` (the near level): `lod0_static` (every fixed part, one mesh, a primitive per material) and each moving
  part as its own node, origin at its pivot (arms.json `parts`); the telescope's parts are children of `lod0_scope`;
  `m21_lod1` and `m21_lod2`: one mesh each, every part merged where it rests.
arms.json beside it: the frame, the parts' travel (axis and pivot in the weapon's frame), the sockets, the telescope's
optics, the levels' budgets and counts, the materials' roles, the sources.

Budgets (argued in the findings, part 4): near 30-40k triangles (the first-person weapon is the largest thing on the
player's screen: 20-35 % of a 1440p frame), middle ~4.5k (another soldier's rifle at 5-40 m), far ~700 (40-250 m).
"""
import os, sys, math, shutil
import bpy
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

bpy.ops.wm.open_mainfile(filepath=os.path.join(BUILD, "rifle.blend"))
scene = bpy.context.scene
TRAVEL = load_json(os.path.join(BUILD, "travel.json"))
SOCK = load_json(os.path.join(BUILD, "sockets.json"))
near = [o for o in bpy.data.objects if o.type == "MESH" and o.name.startswith("lod0_")]


def gl(v):
    """Blender (x, y, z) -> the weapon's glTF frame (x, z, -y)."""
    return [round(v[0], 6), round(v[2], 6), round(-v[1], 6)]




# ------------------------------------------------------------------ the middle and far levels
def merged_copy(name, min_part=0.0):
    dg = bpy.context.evaluated_depsgraph_get()
    parts = []
    for o in near:
        me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))   # shape keys and modifiers as they rest
        me.transform(o.matrix_world)
        c = bpy.data.objects.new(name + "_" + o.name, me); scene.collection.objects.link(c)
        parts.append(c)
    bpy.ops.object.select_all(action="DESELECT")
    for c in parts:
        c.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    ob = bpy.context.view_layer.objects.active
    ob.name = name; ob.data.name = name
    # weld the coincident seams so the decimator collapses across them
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.remove_doubles(threshold=0.0002); bpy.ops.object.mode_set(mode="OBJECT")
    if min_part > 0:   # leave out the loose pieces smaller than min_part (m, their box's diagonal): screws, ribs, marks
        bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.separate(type="LOOSE"); bpy.ops.object.mode_set(mode="OBJECT")
        pieces = [o for o in bpy.context.selected_objects]
        keep = []
        for o in pieces:
            d = Vector(o.dimensions).length
            if d < min_part:
                bpy.data.objects.remove(o)
            else:
                keep.append(o)
        bpy.ops.object.select_all(action="DESELECT")
        for o in keep:
            o.select_set(True)
        bpy.context.view_layer.objects.active = keep[0]
        bpy.ops.object.join()
        ob = bpy.context.view_layer.objects.active; ob.name = name; ob.data.name = name
    return ob


def decimate(ob, target):
    t0 = sum(len(p.vertices) - 2 for p in ob.data.polygons)
    m = ob.modifiers.new("dec", "DECIMATE"); m.ratio = min(1.0, target / t0); m.use_collapse_triangulate = True
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier=m.name)
    for p in ob.data.polygons:
        p.use_smooth = True
    ob.data.validate()
    return ob




lod1 = decimate(merged_copy("m21_lod1", 0.012), 4500)
lod2 = decimate(merged_copy("m21_lod2", 0.022), 1100)
tri = lambda o: sum(len(p.vertices) - 2 for p in o.data.polygons)

# ------------------------------------------------------------------ export
out_glb = os.path.join(ASSETS, "m21.glb")
bpy.ops.object.select_all(action="DESELECT")
bpy.ops.export_scene.gltf(filepath=out_glb, export_format="GLB", export_yup=True, export_apply=False,
                          export_morph=True, export_morph_normal=False, export_animations=False,
                          export_image_format="AUTO", export_tangents=False, export_extras=False,
                          export_cameras=False, export_lights=False)

# ------------------------------------------------------------------ arms.json
parts = {}
for k, t in TRAVEL.items():
    d = dict(node="lod0_" + k, kind=t["kind"], axis=gl(t["axis_blender"]), pivot=gl(t["pivot_blender"]),
             range=t["range"], unit=t["unit"], note=t["note"])
    if "per_click" in t:
        d["per_click"] = t["per_click"]
    if "key" in t:
        d["morph"] = t["key"]
    parts[k] = d
sockets = {}
for k, s in SOCK.items():
    d = dict(point=gl(s["p"]), note=s["note"])
    if "fwd" in s:
        d["forward"] = gl(s["fwd"]); d["up"] = gl(s["up"]) if "up" in s else None
    sockets[k] = d
counts = {o.name: sum(len(p.vertices) - 2 for p in o.data.polygons) for o in near}
data = {
    "file": "m21.glb",
    "subject": "US Army M21 sniper rifle (accurized M14 National Match) with the Adjustable Ranging Telescope II on its side mount, c. 1980 (docs/ngc1980/findings/native-arms.md part 0)",
    "frame": "metres; +Y up; the muzzle toward -Z; the bore axis is x = 0, y = 0; z = 0 at the butt plate's rearmost point; +X the rifle's right",
    "length_m": OVERALL, "barrel_m": BARREL,
    "levels": {
        "near": {"nodes": "m21 and its children (lod0_*)", "triangles": sum(counts.values()), "budget": "30-40k", "for": "first person and <= 5 m"},
        "middle": {"nodes": "m21_lod1", "triangles": tri(lod1), "budget": "~4.5k", "for": "5-40 m"},
        "far": {"nodes": "m21_lod2", "triangles": tri(lod2), "budget": "~700", "for": "40-250 m"},
    },
    "near_counts": counts,
    "parts": parts,
    "sockets": sockets,
    "optics": {
        "kind": "ART II (Adjustable Ranging Telescope): a commercial 3-9x with a ranging reticle and a ballistic cam (TC 23-14 2-3)",
        "magnification": list(MAG), "objective_m": OBJECTIVE, "tube_m": TUBE_DIA,
        "fov_true_deg": [round(math.degrees(fov_rad(f)), 3) for f in FOV_FT_100YD], "fov_note": "est.: 34 / 13 ft at 100 yd",
        "eye_relief_m": EYE_RELIEF, "exit_pupil_m": [OBJECTIVE / MAG[0], OBJECTIVE / MAG[1]],
        "click_moa": CLICK_MOA, "zero_m": ZERO, "cam_range_m": list(RANGE_CAM),
        "focal_plane": "second", "reticle": "art2",
        "reticle_art2": {"post_m_at_range": RETICLE_ART2_POST, "dot_m_at_range": RETICLE_ART2_DOT},
        "reticle_art1": {"stadia_vertical_m_at_range": RETICLE_ART1_STADIA[0], "stadia_horizontal_m_at_range": RETICLE_ART1_STADIA[1]},
        "eyepiece_node": "lod0_lens_ocular", "eyepiece_material": "lens_ocular",
        "axis_point": sockets["scope_axis_rear"]["point"], "axis_forward": [0, 0, -1],
    },
    "materials": {"walnut": "the stock and handguard", "steel_parkerized": "the metal", "alu_anodized": "the mount and telescope",
                  "glass_objective": "the front lens", "lens_ocular": "the eyepiece: the program draws the telescope's picture here",
                  "web_od": "the sling", "marking": "stamped markings, the handguard's inside, bores", "steel_bright": "worn bearing faces"},
    "sources": "docs/ngc1980/reference/m14/SOURCES.md",
}
save_json(os.path.join(ASSETS, "arms.json"), data)
print("exported", out_glb, "near", sum(counts.values()), "lod1", tri(lod1), "lod2", tri(lod2))
