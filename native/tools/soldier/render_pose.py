"""render_pose.py: look at the motion step's poses and clips without the game's window (Cycles, CPU, 2 threads).

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/render_pose.py PREVIEW_DIR OUTDIR JOB [JOB ...]

PREVIEW_DIR holds `preview.glb` (motion.py --preview, or the crate's pose dump: examples/posedump.rs) and
`weapons.json` (the rifle's frame per clip and frame, glTF model frame). JOB = clip:frame:view[:w:h], view = front,
q3, side, back, top (at 3 m), face (the head at 0.8 m from his right front) or dist,yaw,height,target_height,lens
[,target_x,target_y] (soldier4: the target offset from the pelvis, Blender axes).
The rifle is drawn as an M16A1-length stand-in (boxes at the measured anchors) where weapons.json has it.
"""
import os, sys, json, math
import bpy, mathutils
from mathutils import Vector, Quaternion, Matrix

args = sys.argv[sys.argv.index(__file__) + 1:] if __file__ in sys.argv else sys.argv[1:]
pdir, outdir, jobs = args[0], args[1], args[2:]
os.makedirs(outdir, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=os.path.join(pdir, "preview.glb"))
sc = bpy.context.scene
arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
for o in bpy.data.objects:
    if o.type == "MESH" and not o.name.startswith("lod0_"):
        o.hide_render = True
weapons = json.load(open(os.path.join(pdir, "weapons.json"))) if os.path.exists(os.path.join(pdir, "weapons.json")) else {}


def g2b(v):
    """glTF model frame -> Blender (Z up): (x, y, z) -> (x, -z, y)."""
    return Vector((v[0], -v[2], v[1]))


def qg2b(q):
    """A glTF (x, y, z, w) rotation -> Blender."""
    C = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0)))
    R = Quaternion((q[3], q[0], q[1], q[2])).to_matrix()
    return (C @ R @ C.transposed()).to_quaternion()


# the rifle stand-in in the weapon's frame (origin the rear sight on the sight line, -Z to the muzzle, +Y up)
mat = bpy.data.materials.new("rifle")
mat.use_nodes = True
mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.02, 0.02, 0.018, 1)
rifle = bpy.data.objects.new("rifle", bpy.data.meshes.new("rifle"))
sc.collection.objects.link(rifle)
import bmesh
bm = bmesh.new()
for (z0, z1, wx, y0, y1) in ((0.10, 0.35, 0.041, -0.135, -0.035), (-0.12, 0.10, 0.032, -0.10, -0.035),
                             (0.0, 0.08, 0.02, -0.035, 0.0), (0.03, 0.07, 0.028, -0.20, -0.10),
                             (-0.09, -0.02, 0.022, -0.25, -0.10), (-0.45, -0.12, 0.05, -0.10, -0.035),
                             (-0.52, -0.48, 0.012, -0.07, 0.0), (-0.64, -0.45, 0.015, -0.074, -0.058)):
    r = bmesh.ops.create_cube(bm, size=1.0)
    for v in r["verts"]:
        x, y, z = v.co
        gx, gy, gz = x * wx, y0 + (y + 0.5) * (y1 - y0), z0 + (z + 0.5) * (z1 - z0)
        v.co = Vector((gx, -gz, gy))          # weapon frame (glTF-like) -> Blender axes
bm.to_mesh(rifle.data)
bm.free()
rifle.data.materials.append(mat)
rifle.hide_render = True

sc.render.engine = "CYCLES"
sc.cycles.device = "CPU"
sc.render.threads_mode = "FIXED"
sc.render.threads = 2
sc.cycles.samples = 10
sc.cycles.use_denoising = True
sc.cycles.max_bounces = 4
sc.view_settings.view_transform = "AgX"
sc.view_settings.exposure = -1.0
world = bpy.data.worlds.new("sky")
sc.world = world
world.use_nodes = True
nt = world.node_tree
nt.nodes.clear()
sky = nt.nodes.new("ShaderNodeTexSky")
try:
    sky.sky_type = "MULTIPLE_SCATTERING"
except Exception:
    sky.sky_type = "NISHITA"
sky.sun_elevation = math.radians(38)
sky.sun_rotation = math.radians(150)
bg = nt.nodes.new("ShaderNodeBackground")
bg.inputs["Strength"].default_value = 0.35
out = nt.nodes.new("ShaderNodeOutputWorld")
nt.links.new(sky.outputs["Color"], bg.inputs["Color"])
nt.links.new(bg.outputs["Background"], out.inputs["Surface"])
bpy.ops.mesh.primitive_plane_add(size=400, location=(0, 0, 0))
gp = bpy.context.active_object
gm = bpy.data.materials.new("ground")
gm.use_nodes = True
gm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.20, 0.22, 0.15, 1)
gp.data.materials.append(gm)
# soldier4: the test worlds' ground (GROUND=slope: 20 degrees up along his front from the start; GROUND=stair: 0.18 m
# risers, 0.28 m treads from 0.5 m ahead), the model frame's -Z being Blender's +Y
G = os.environ.get("GROUND", "")
if G:
    gm2 = bpy.data.materials.new("ground2")
    gm2.use_nodes = True
    gm2.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.30, 0.28, 0.22, 1)
    bmg = bmesh.new() if "bmesh" in globals() else None
    import bmesh as _bm
    bmg = _bm.new()
    if G == "slope":
        t = math.tan(math.radians(20))
        vs = [bmg.verts.new(v) for v in ((-3, 0, 0.002), (3, 0, 0.002), (3, 12, 12 * t), (-3, 12, 12 * t))]
        bmg.faces.new(vs)
    else:
        for k in range(12):
            y0 = 0.5 + 0.28 * k
            h = 0.18 * (k + 1)
            r = _bm.ops.create_cube(bmg, size=1.0)
            for v in r["verts"]:
                x, y, z = v.co
                v.co = (x * 6, y0 + (y + 0.5) * (12 - y0), (z + 0.5) * h)
    me = bpy.data.meshes.new("g2")
    bmg.to_mesh(me)
    ob = bpy.data.objects.new("g2", me)
    sc.collection.objects.link(ob)
    me.materials.append(gm2)
cd = bpy.data.cameras.new("cam")
cam = bpy.data.objects.new("cam", cd)
sc.collection.objects.link(cam)
sc.camera = cam

PRE = {"front": (3.0, 0, 1.2, 0.92, 40), "q3": (3.0, 40, 1.25, 0.92, 40), "side": (3.0, 90, 1.2, 0.92, 40),
       "back": (3.0, 180, 1.2, 0.92, 40), "left": (3.0, -90, 1.2, 0.92, 40), "face": (0.8, 35, 1.62, 1.55, 60),
       "top": (2.6, 30, 3.2, 0.4, 35), "aimside": (1.2, 90, 1.5, 1.4, 45)}

for job in jobs:
    parts = job.split(":")
    clip, frame, view = parts[0], int(parts[1]), parts[2]
    W = int(parts[3]) if len(parts) > 3 else 480
    H = int(parts[4]) if len(parts) > 4 else 640
    act = bpy.data.actions.get(clip) or next(a for a in bpy.data.actions if a.name.startswith(clip))
    arm.animation_data_create()
    arm.animation_data.action = act
    if hasattr(arm.animation_data, "action_slot") and act.slots:
        arm.animation_data.action_slot = act.slots[0]
    fps = sc.render.fps / sc.render.fps_base
    sc.frame_set(int(round(frame * fps / 60.0)) + 1 if fps != 60 else frame + 1)
    bpy.context.view_layer.update()
    w = weapons.get(clip)
    if w:
        wf = w[min(frame, len(w) - 1)]
        rifle.hide_render = False
        rifle.matrix_world = Matrix.Translation(g2b(wf["o"])) @ qg2b(wf["q"]).to_matrix().to_4x4()
    else:
        rifle.hide_render = True
    # follow the pelvis horizontally
    pel = arm.matrix_world @ arm.pose.bones["pelvis"].head
    if view in PRE:
        dist, yaw, h, th, lens = PRE[view]
        ox = oy = 0.0
    else:
        vals = [float(x) for x in view.split(",")]
        dist, yaw, h, th, lens = vals[:5]
        # soldier4: an optional target offset from the pelvis (Blender x, y: his right, his front), for close views
        ox, oy = (vals[5], vals[6]) if len(vals) >= 7 else (0.0, 0.0)
    y = math.radians(yaw)
    cx, cy = pel.x + ox, pel.y + oy
    cam.location = (cx + dist * math.sin(y), cy + dist * math.cos(y), h)
    d = Vector((cx, cy, th)) - cam.location
    cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    cd.lens = lens
    cd.clip_start = 0.02
    sc.render.resolution_x, sc.render.resolution_y = W, H
    name = f"{clip}-{frame:03d}-{view.replace(',', '_')}"
    sc.render.filepath = os.path.join(outdir, name + ".png")
    bpy.ops.render.render(write_still=True)
    print("rendered", sc.render.filepath, flush=True)
