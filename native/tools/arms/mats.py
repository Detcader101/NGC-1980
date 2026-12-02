"""mats.py: the rifle's materials (Principled BSDF fed by image textures: what the glTF exporter writes as PBR).

Names are an interface: the program finds the telescope's eyepiece glass by the material `lens_ocular` and draws the
telescope's picture there (scope.rs); `glass_objective` is the front lens seen from outside.
"""
import os
import bpy
from common import BUILD

TEX = os.path.join(BUILD, "tex")


def gltf_output_group():
    g = bpy.data.node_groups.get("glTF Material Output")
    if g is None:
        g = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        g.interface.new_socket("Occlusion", socket_type="NodeSocketFloat")
        g.interface.new_socket("Thickness", socket_type="NodeSocketFloat").default_value = 0.0
        g.nodes.new("NodeGroupOutput"); g.nodes.new("NodeGroupInput")
    return g


def textured(name, key, normal_strength=1.0):
    m = bpy.data.materials.new(name); m.use_nodes = True
    nt = m.node_tree; b = nt.nodes["Principled BSDF"]
    def tex(suffix, noncolor):
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(os.path.join(TEX, "%s_%s.png" % (key, suffix)), check_existing=True)
        if noncolor:
            t.image.colorspace_settings.name = "Non-Color"
        return t
    c = tex("c", False); nt.links.new(c.outputs["Color"], b.inputs["Base Color"])
    n = tex("n", True); nm = nt.nodes.new("ShaderNodeNormalMap"); nm.inputs["Strength"].default_value = normal_strength
    nt.links.new(n.outputs["Color"], nm.inputs["Color"]); nt.links.new(nm.outputs["Normal"], b.inputs["Normal"])
    o = tex("orm", True)
    sep = nt.nodes.new("ShaderNodeSeparateColor"); nt.links.new(o.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], b.inputs["Roughness"]); nt.links.new(sep.outputs["Blue"], b.inputs["Metallic"])
    go = nt.nodes.new("ShaderNodeGroup"); go.node_tree = gltf_output_group()
    nt.links.new(sep.outputs["Red"], go.inputs["Occlusion"])
    return m


def plain(name, color, rough, metal=0.0, ior=1.5, coat=0.0):
    m = bpy.data.materials.new(name); m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough; b.inputs["Metallic"].default_value = metal
    b.inputs["IOR"].default_value = ior
    if coat:
        b.inputs["Coat Weight"].default_value = coat
    return m


def all_materials():
    return {
        "walnut": textured("walnut", "walnut", 0.6),
        "steel": textured("steel_parkerized", "park", 1.0),
        "anod": textured("alu_anodized", "anod", 0.6),
        "web": textured("web_od", "web", 1.0),
        # the lenses: magnesium fluoride coated (TC 23-14 2-3b(2)): a deep violet-blue reflection, little else
        "glass": plain("glass_objective", (0.020, 0.018, 0.040), 0.03, 0.0, 1.52, 1.0),
        "lens": plain("lens_ocular", (0.012, 0.012, 0.020), 0.03, 0.0, 1.52, 1.0),
        "mark": plain("marking", (0.012, 0.012, 0.012), 0.8, 0.2),
        "bright": plain("steel_bright", (0.55, 0.55, 0.53), 0.32, 1.0),   # worn bearing faces: bolt roller, lugs
    }
