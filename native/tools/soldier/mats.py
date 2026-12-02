"""mats.py: materials the glTF exporter understands (Principled BSDF fed by image textures), and Cycles baking."""
import os
import bpy

from common import BUILD, SRC

TEX = os.path.join(BUILD, "tex")


def img(path, noncolor=False):
    im = bpy.data.images.load(path, check_existing=True)
    if noncolor:
        im.colorspace_settings.name = "Non-Color"
    return im


def principled(name, color=None, color_tex=None, normal_tex=None, normal_strength=1.0, rough=0.8, metal=0.0,
               uv_scale=None, uv_layer=None, alpha_tex=False, orm_tex=None):
    m = bpy.data.materials.new(name); m.use_nodes = True
    nt = m.node_tree; b = nt.nodes["Principled BSDF"]
    b.inputs["Roughness"].default_value = rough; b.inputs["Metallic"].default_value = metal
    uvn = None
    if uv_scale or uv_layer:
        uvn = nt.nodes.new("ShaderNodeUVMap"); uvn.uv_map = uv_layer or "UVMap"
        if uv_scale:
            mp = nt.nodes.new("ShaderNodeMapping"); mp.inputs["Scale"].default_value = (uv_scale, uv_scale, 1)
            nt.links.new(uvn.outputs["UV"], mp.inputs["Vector"]); uvn = mp
    def tex(path, noncolor=False):
        t = nt.nodes.new("ShaderNodeTexImage"); t.image = img(path, noncolor)
        if uvn is not None:
            nt.links.new(uvn.outputs[0], t.inputs["Vector"])
        return t
    if color_tex:
        t = tex(color_tex); nt.links.new(t.outputs["Color"], b.inputs["Base Color"])
        if alpha_tex:
            nt.links.new(t.outputs["Alpha"], b.inputs["Alpha"])
    elif color:
        b.inputs["Base Color"].default_value = (*color, 1)
    if normal_tex:
        t = tex(normal_tex, True); nm = nt.nodes.new("ShaderNodeNormalMap"); nm.inputs["Strength"].default_value = normal_strength
        nt.links.new(t.outputs["Color"], nm.inputs["Color"]); nt.links.new(nm.outputs["Normal"], b.inputs["Normal"])
    if orm_tex:
        orm(m, tex(orm_tex, True))
    return m


def gltf_output_group():
    """The node group the glTF exporter reads the occlusion map from ("glTF Material Output", Blender 4-5)."""
    g = bpy.data.node_groups.get("glTF Material Output")
    if g is None:
        g = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        g.interface.new_socket("Occlusion", socket_type="NodeSocketFloat")
        g.interface.new_socket("Thickness", socket_type="NodeSocketFloat").default_value = 0.0
        g.nodes.new("NodeGroupOutput"); g.nodes.new("NodeGroupInput")
    return g


def orm(m, t):
    """Wire an occlusion-roughness-metallic image (glTF's packing: R occlusion, G roughness, B metallic) into m.
    Cycles uses roughness and metallic; the occlusion goes to the exporter's output group (the program uses it)."""
    nt = m.node_tree; b = nt.nodes["Principled BSDF"]
    sep = nt.nodes.new("ShaderNodeSeparateColor"); nt.links.new(t.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], b.inputs["Roughness"]); nt.links.new(sep.outputs["Blue"], b.inputs["Metallic"])
    go = nt.nodes.new("ShaderNodeGroup"); go.node_tree = gltf_output_group()
    nt.links.new(sep.outputs["Red"], go.inputs["Occlusion"])
    return m


def bake_from(hi, lo, kind, size, out_path, extrusion=0.003, ray=0.010, samples=16, margin=6):
    """Bake hi (the detailed surface) onto lo's UVs: kind 'NORMAL' (tangent space), 'AO' or 'EMIT' (hi's material
    emits a field). Writes a size x size PNG (Non-Color) at out_path and returns its pixels (size, size, 4), top row
    first. Only hi and lo are visible to the bake."""
    import numpy as np
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"; sc.cycles.device = "CPU"
    sc.render.threads_mode = "FIXED"; sc.render.threads = 4
    sc.cycles.samples = samples if kind == "AO" else 1
    hidden = [o for o in sc.objects if o not in (hi, lo) and not o.hide_render]
    for o in hidden:
        o.hide_render = True
    old = list(lo.data.materials)
    tm = bpy.data.materials.new("bake_target"); tm.use_nodes = True
    im = bpy.data.images.new(os.path.basename(out_path), size, size, alpha=False, float_buffer=True)
    im.colorspace_settings.name = "Non-Color"
    t = tm.node_tree.nodes.new("ShaderNodeTexImage"); t.image = im; tm.node_tree.nodes.active = t
    lo.data.materials.clear(); lo.data.materials.append(tm)
    bpy.ops.object.select_all(action="DESELECT")
    hi.select_set(True); lo.select_set(True); bpy.context.view_layer.objects.active = lo
    bk = sc.render.bake
    bk.margin = margin; bk.use_selected_to_active = True; bk.use_cage = False
    bk.cage_extrusion = extrusion; bk.max_ray_distance = ray
    if kind == "NORMAL":
        bpy.ops.object.bake(type="NORMAL", normal_space="TANGENT", margin=margin, use_selected_to_active=True)
    elif kind == "AO":
        bpy.ops.object.bake(type="AO", margin=margin, use_selected_to_active=True)
    else:
        bpy.ops.object.bake(type="EMIT", margin=margin, use_selected_to_active=True)
    px = np.array(im.pixels[:], dtype=np.float32).reshape(size, size, 4)[::-1]
    lo.data.materials.clear()
    for m in old:
        lo.data.materials.append(m)
    bpy.data.materials.remove(tm)
    for o in hidden:
        o.hide_render = False
    bpy.ops.object.select_all(action="DESELECT")
    return px


def save_px(px, path, noncolor=True):
    """Write pixels (h, w, 3|4) floats, top row first, as an 8-bit PNG."""
    import numpy as np
    h, w = px.shape[:2]
    if px.shape[2] == 3:
        px = np.concatenate([px, np.ones((h, w, 1), np.float32)], 2)
    im = bpy.data.images.new(os.path.basename(path), w, h, alpha=True)
    im.colorspace_settings.name = "Non-Color" if noncolor else "sRGB"
    im.pixels.foreach_set(np.clip(px[::-1], 0, 1).astype(np.float32).ravel())
    im.filepath_raw = path; im.file_format = "PNG"; im.save()
    bpy.data.images.remove(im)
    return path


def srgb_to_lin(c):
    return tuple((x / 255 / 12.92) if x / 255 <= 0.04045 else ((x / 255 + 0.055) / 1.055) ** 2.4 for x in c)


def bake(ob, mat_for_bake, kind, size, out_path, margin=8):
    """Bake one pass of ob (with mat_for_bake temporarily) into a new size x size image at out_path.
    kind: 'COLOR' (albedo), 'NORMAL' (tangent space), 'AO'."""
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"; sc.cycles.device = "CPU"
    sc.render.threads_mode = "FIXED"; sc.render.threads = 2
    sc.cycles.samples = 1 if kind != "AO" else 16
    old = list(ob.data.materials)
    ob.data.materials.clear(); ob.data.materials.append(mat_for_bake)
    im = bpy.data.images.new(os.path.basename(out_path), size, size, alpha=False)
    if kind != "COLOR":
        im.colorspace_settings.name = "Non-Color"
    nt = mat_for_bake.node_tree
    t = nt.nodes.new("ShaderNodeTexImage"); t.image = im
    for n in nt.nodes:
        n.select = False
    t.select = True; nt.nodes.active = t
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = ob; ob.select_set(True)
    bk = sc.render.bake
    bk.margin = margin; bk.use_selected_to_active = False
    if kind == "COLOR":
        bk.use_pass_direct = False; bk.use_pass_indirect = False; bk.use_pass_color = True
        bpy.ops.object.bake(type="DIFFUSE", pass_filter={"COLOR"}, margin=margin)
    elif kind == "NORMAL":
        bpy.ops.object.bake(type="NORMAL", normal_space="TANGENT", margin=margin)
    else:
        bpy.ops.object.bake(type="AO", margin=margin)
    im.filepath_raw = out_path; im.file_format = "PNG"; im.save()
    nt.nodes.remove(t)
    ob.data.materials.clear()
    for m in old:
        ob.data.materials.append(m)
    ob.select_set(False)
    return im
