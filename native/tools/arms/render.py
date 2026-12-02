"""render.py: look at the rifle without the game's window (Cycles on the CPU, at most 4 threads, low samples).

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/arms/render.py BLEND|GLB OUTDIR VIEW[,VIEW...] [opts]

VIEW: name:dist:yaw:pitch:s:z:lens   a camera `dist` m from the point (x 0, station s m, height z m), yaw 0 = from the
      rifle's right, 90 = from behind, 180 = from the left, -90 = from the front; pitch up; lens mm (36 mm film)
      fit_side                       orthographic, the trace's canvas (1 px = 1 mm, s 0..1125, z -260..90), from the right
      fit_top                        orthographic from above, s 0..1125, x -60..60
opts: w= h= spp= threads= (<= 4) ev=; hide=a+b (object name prefixes); only=prefix; mask=1 (flat black on white);
      pose=k:v+k:v (set a moving part: arms.json's names; 'bolt:0.098' moves it back, 'cap_rear:105' turns it, ...);
      ground=0 (no ground plane); bg=r,g,b (a flat background instead of the sky)
"""
import os, sys, math
import bpy, mathutils

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

args = sys.argv[sys.argv.index(__file__) + 1:] if __file__ in sys.argv else sys.argv[1:]
src, outdir, views = args[0], args[1], args[2].split(",")
opts = dict(a.split("=", 1) for a in args[3:])
W, H, SPP = int(opts.get("w", 900)), int(opts.get("h", 600)), int(opts.get("spp", 24))
if src.endswith(".glb"):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=src)
else:
    bpy.ops.wm.open_mainfile(filepath=src)
sc = bpy.context.scene
os.makedirs(outdir, exist_ok=True)
objs = [o for o in bpy.data.objects if o.type == "MESH"]
if "only" in opts:
    for o in objs:
        o.hide_render = not any(o.name.startswith(p) for p in opts["only"].split("+"))
if "hide" in opts:
    for o in objs:
        if any(o.name.startswith(p) or o.name.startswith("lod0_" + p) for p in opts["hide"].split("+")):
            o.hide_render = True

# moving parts: arms.json's travel table (export.py writes it; rifle.blend is read before export exists, so the table
# of axes is repeated here from the same source, travel.json in BUILD)
if "pose" in opts:
    trv = load_json(os.path.join(BUILD, "travel.json"))
    for kv in opts["pose"].split("+"):
        k, v = kv.split(":"); v = float(v)
        o = bpy.data.objects.get("lod0_" + k) or bpy.data.objects.get(k)
        t = trv[k]
        ax = mathutils.Vector(t["axis_blender"])
        if t["kind"] == "translate":
            o.location = o.location + ax * v
        elif t["kind"] == "rotate":
            o.rotation_mode = "QUATERNION"
            o.rotation_quaternion = mathutils.Quaternion(ax, math.radians(v)) @ o.rotation_quaternion
        elif t["kind"] == "shape":
            o.data.shape_keys.key_blocks[t["key"]].value = v
    bpy.context.view_layer.update()

sc.render.engine = "CYCLES"; sc.cycles.device = "CPU"
sc.render.threads_mode = "FIXED"; sc.render.threads = min(4, int(opts.get("threads", 4)))
sc.cycles.samples = SPP; sc.cycles.use_denoising = True; sc.cycles.max_bounces = 6
sc.render.resolution_x, sc.render.resolution_y = W, H
sc.view_settings.view_transform = "AgX"; sc.view_settings.look = "None"; sc.view_settings.exposure = float(opts.get("ev", -2.3))
world = bpy.data.worlds.new("sky"); sc.world = world; world.use_nodes = True
nt = world.node_tree; nt.nodes.clear()
out = nt.nodes.new("ShaderNodeOutputWorld"); bgn = nt.nodes.new("ShaderNodeBackground")
nt.links.new(bgn.outputs["Background"], out.inputs["Surface"])
mask = opts.get("mask") == "1"
if mask or "bg" in opts:
    bgn.inputs["Color"].default_value = (1, 1, 1, 1) if mask else tuple(float(x) for x in opts["bg"].split(",")) + (1,)
    bgn.inputs["Strength"].default_value = 1.0
if not mask:
    sky = nt.nodes.new("ShaderNodeTexSky")
    try:
        sky.sky_type = "MULTIPLE_SCATTERING"
    except Exception:
        sky.sky_type = "NISHITA"
    sky.sun_elevation = math.radians(float(opts.get("sun", 40))); sky.sun_rotation = math.radians(float(opts.get("sunaz", 130)))
    if "bg" not in opts:
        nt.links.new(sky.outputs["Color"], bgn.inputs["Color"]); bgn.inputs["Strength"].default_value = 0.35
    else:   # light from the sky, background flat: a second background mixed by "is camera ray"
        lp = nt.nodes.new("ShaderNodeLightPath"); b2 = nt.nodes.new("ShaderNodeBackground"); mx = nt.nodes.new("ShaderNodeMixShader")
        nt.links.new(sky.outputs["Color"], b2.inputs["Color"]); b2.inputs["Strength"].default_value = 0.35
        nt.links.new(lp.outputs["Is Camera Ray"], mx.inputs[0]); nt.links.new(b2.outputs[0], mx.inputs[1])
        nt.links.new(bgn.outputs[0], mx.inputs[2]); nt.links.new(mx.outputs[0], out.inputs["Surface"])
    if opts.get("ground", "1") == "1":
        zmin = min((o.matrix_world @ mathutils.Vector(c)).z for o in objs if not o.hide_render for c in o.bound_box)
        bpy.ops.mesh.primitive_plane_add(size=200, location=(0, 0.5, zmin - 0.002))
        gp = bpy.context.active_object; gm = bpy.data.materials.new("ground"); gm.use_nodes = True
        b = gm.node_tree.nodes["Principled BSDF"]; b.inputs["Base Color"].default_value = (0.16, 0.15, 0.12, 1); b.inputs["Roughness"].default_value = 0.9
        gp.data.materials.append(gm)
else:
    blk = bpy.data.materials.new("mask_black"); blk.use_nodes = True
    n2 = blk.node_tree; n2.nodes.clear()
    em = n2.nodes.new("ShaderNodeEmission"); em.inputs["Color"].default_value = (0, 0, 0, 1)
    o2 = n2.nodes.new("ShaderNodeOutputMaterial"); n2.links.new(em.outputs[0], o2.inputs["Surface"])
    for o in objs:
        o.data.materials.clear(); o.data.materials.append(blk)
    sc.cycles.samples = 1; sc.cycles.use_denoising = False
    sc.view_settings.view_transform = "Standard"; sc.view_settings.exposure = 0
    sc.cycles.filter_width = 0.01

cd = bpy.data.cameras.new("cam"); cam = bpy.data.objects.new("cam", cd); sc.collection.objects.link(cam); sc.camera = cam
cd.clip_start = 0.005; cd.clip_end = 500; cd.sensor_width = 36


def look(loc, target, lens=50, ortho=None):
    cam.location = loc
    d = mathutils.Vector(target) - mathutils.Vector(loc)
    cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    if ortho:
        cd.type = "ORTHO"; cd.ortho_scale = ortho
    else:
        cd.type = "PERSP"; cd.lens = lens


for v in views:
    if v == "fit_side":
        sc.render.resolution_x, sc.render.resolution_y = 1126, 350
        look((3.0, 0.5625, -0.085), (0, 0.5625, -0.085), ortho=1.126)
    elif v == "fit_top":
        sc.render.resolution_x, sc.render.resolution_y = 1126, 120
        cam.location = (0, 0.5625, 3.0); cam.rotation_euler = (0, 0, math.radians(-90)); cd.type = "ORTHO"; cd.ortho_scale = 1.126
    else:
        n, *f = v.split(":"); dist, yaw, pitch, s, z, lens = [float(x) for x in f]; v = n
        y, p = math.radians(yaw), math.radians(pitch)
        tgt = (0, s, z)
        loc = (dist * math.cos(p) * math.cos(y), s - dist * math.cos(p) * math.sin(y), z + dist * math.sin(p))
        look(loc, tgt, lens)
    sc.render.filepath = os.path.join(outdir, v + ".png")
    bpy.ops.render.render(write_still=True)
    print("rendered", sc.render.filepath)
