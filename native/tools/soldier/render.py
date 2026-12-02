"""render.py: look at the model without the game's window (Cycles on the CPU, 2 threads, low samples).

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/render.py BLEND OUTDIR VIEW[,VIEW...] [pose=NAME] [w=W h=H spp=N]

VIEW: front, q3 (three-quarter), side, back (at 3 m), head, hands, kit, feet, far25, far80, far250, mask_front, mask_side
(orthographic flat masks for measuring), or name:dist:yaw:height:lens for a free camera.
pose=NAME applies an action of that name (poses.py) to the armature first.
"""
import os, sys, math
import bpy, mathutils

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

args = sys.argv[sys.argv.index(__file__) + 1:] if __file__ in sys.argv else sys.argv[1:]
blend, outdir, views = args[0], args[1], args[2].split(",")
opts = dict(a.split("=", 1) for a in args[3:])
W, H, SPP = int(opts.get("w", 900)), int(opts.get("h", 1200)), int(opts.get("spp", 24))
if blend.endswith(".glb"):          # read the exported file back and look at that
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=blend)
    if "only" in opts:              # e.g. only=lod0_ or only=soldier_lod1
        for o in bpy.data.objects:
            if o.type == "MESH" and not o.name.startswith(opts["only"]):
                o.hide_render = True
else:
    bpy.ops.wm.open_mainfile(filepath=blend)
scene = bpy.context.scene
os.makedirs(outdir, exist_ok=True)

arm = next((o for o in bpy.data.objects if o.type == "ARMATURE"), None)
if "pose" in opts and arm:
    act = bpy.data.actions.get(opts["pose"]) or next((a for a in bpy.data.actions if a.name.startswith(opts["pose"])), None)
    arm.animation_data_create(); arm.animation_data.action = act
    if hasattr(arm.animation_data, "action_slot") and act and act.slots:
        arm.animation_data.action_slot = act.slots[0]
    scene.frame_set(int(opts.get("frame", 1)))
if "show" in opts:
    for n in opts["show"].split("+"):
        if n in bpy.data.objects:
            bpy.data.objects[n].hide_render = False
if "hide" in opts:
    for n in opts["hide"].split("+"):
        for o in bpy.data.objects:
            if o.name == n:
                o.hide_render = True

# --- world: physical sky + sun, a ground plane
sc = scene
sc.render.engine = "CYCLES"
sc.cycles.device = "CPU"
sc.render.threads_mode = "FIXED"; sc.render.threads = int(opts.get("threads", 4))
sc.cycles.samples = SPP
sc.cycles.use_denoising = True
sc.cycles.max_bounces = 6
sc.render.resolution_x, sc.render.resolution_y = W, H
sc.render.film_transparent = False
sc.view_settings.view_transform = "AgX"
sc.view_settings.look = "None"; sc.view_settings.exposure = float(opts.get("ev", -1.0))
world = bpy.data.worlds.new("sky"); sc.world = world; world.use_nodes = True
nt = world.node_tree; nt.nodes.clear()
sky = nt.nodes.new("ShaderNodeTexSky")
try:
    sky.sky_type = "MULTIPLE_SCATTERING"
except Exception:
    sky.sky_type = "NISHITA"
sky.sun_elevation = math.radians(38); sky.sun_rotation = math.radians(150)
bg = nt.nodes.new("ShaderNodeBackground"); bg.inputs["Strength"].default_value = 0.35
out = nt.nodes.new("ShaderNodeOutputWorld")
nt.links.new(sky.outputs["Color"], bg.inputs["Color"]); nt.links.new(bg.outputs["Background"], out.inputs["Surface"])

mask = any(v.startswith("mask") for v in views)
if not mask:
    # the ground under his lowest point (the build's blend files stand on the barefoot datum, the soles 22.7 mm below
    # it; the first pass's pictures had the soles sunk in the ground)
    dg = bpy.context.evaluated_depsgraph_get(); gz = 0.0
    for o in bpy.data.objects:
        if o.type == "MESH" and not o.hide_render:
            e = o.evaluated_get(dg); me = e.to_mesh()
            if len(me.vertices):
                gz = min(gz, min((o.matrix_world @ v.co).z for v in me.vertices))
            e.to_mesh_clear()
    bpy.ops.mesh.primitive_plane_add(size=4000, location=(0, 0, gz))
    gp = bpy.context.active_object; gm = bpy.data.materials.new("ground"); gm.use_nodes = True
    b = gm.node_tree.nodes["Principled BSDF"]; b.inputs["Base Color"].default_value = (0.20, 0.22, 0.15, 1); b.inputs["Roughness"].default_value = 0.95
    gp.data.materials.append(gm)

cam_data = bpy.data.cameras.new("cam"); cam = bpy.data.objects.new("cam", cam_data); sc.collection.objects.link(cam); sc.camera = cam

if mask:   # flat black silhouettes on white (Cycles: the Workbench engine needs a GPU context headless)
    blk = bpy.data.materials.new("mask_black"); blk.use_nodes = True
    nt2 = blk.node_tree; nt2.nodes.clear()
    em = nt2.nodes.new("ShaderNodeEmission"); em.inputs["Color"].default_value = (0, 0, 0, 1)
    o2 = nt2.nodes.new("ShaderNodeOutputMaterial"); nt2.links.new(em.outputs[0], o2.inputs["Surface"])
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear(); o.data.materials.append(blk)
    nt.nodes.clear()
    bg2 = nt.nodes.new("ShaderNodeBackground"); bg2.inputs["Color"].default_value = (1, 1, 1, 1); bg2.inputs["Strength"].default_value = 1
    o3 = nt.nodes.new("ShaderNodeOutputWorld"); nt.links.new(bg2.outputs[0], o3.inputs["Surface"])
    sc.cycles.samples = 1; sc.cycles.use_denoising = False
    sc.view_settings.view_transform = "Standard"; sc.view_settings.exposure = 0


def look(loc, target, lens=50, ortho=None):
    cam.location = loc
    d = mathutils.Vector(target) - mathutils.Vector(loc)
    cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    cam_data.lens = lens; cam_data.clip_start = 0.02; cam_data.clip_end = 2000
    if ortho:
        cam_data.type = "ORTHO"; cam_data.ortho_scale = ortho
    else:
        cam_data.type = "PERSP"


def around(dist, yaw_deg, h, th, lens, ty=0.0):
    y = math.radians(yaw_deg)   # 0 = in front of him (he faces +Y)
    look((dist * math.sin(y), ty + dist * math.cos(y), h), (0, ty, th), lens)


PRE = {  # name: (dist, yaw, cam height, target height, lens)
    "front": (3.0, 0, 1.2, 0.92, 40), "q3": (3.0, 40, 1.25, 0.92, 40), "side": (3.0, 90, 1.2, 0.92, 40),
    "back": (3.0, 180, 1.2, 0.92, 40), "head": (0.75, 25, 1.68, 1.62, 70), "hands": (0.9, 60, 1.0, 0.85, 55),
    "kit": (1.3, 25, 1.25, 1.15, 50), "feet": (1.0, 30, 0.35, 0.12, 50),
    "far25": (25, 30, 1.6, 0.9, 50), "far80": (80, 30, 1.6, 0.9, 50), "far250": (250, 30, 1.6, 0.9, 50),
}
for v in views:
    if v.startswith("mask_"):
        side = v == "mask_side"
        cam.location = (3.0, 0, 0.9) if side else (0, 3.0, 0.9)
        look(cam.location, (0, 0, 0.9), ortho=2.0)
    elif v in PRE:
        around(*PRE[v])
    else:
        n, *f = v.split(":"); v = n
        around(*[float(x) for x in f])
    sc.render.filepath = os.path.join(outdir, v + ".png")
    bpy.ops.render.render(write_still=True)
    print("rendered", sc.render.filepath)
