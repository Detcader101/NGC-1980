"""garments.py: the 1980 utilities (ERDL coat worn outside the trousers, trousers bloused into the boots) and the
black leather combat boots, on the body of body.py -> build/garments.blend

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/garments.py

Shells: MakeHuman's CC0 male_casualsuit03 (a shirt worn outside the trousers: the cut of the utility coat over the
utility trousers) fitted to our body by its mhclo, with its sculpted fold normal map (the plan's "folds as baked
normal maps") and AO. Re-made by script: cloth thickness (Solidify 2.5 mm: hems, cuffs, collar show an edge), the
coat's two lower bellows pockets and the trousers' cargo pockets with flaps, the trouser legs bloused into the boots;
the ERDL print (textures.py) baked with the AO into the shell's own UV atlas (2048 px: ~1 mm a texel). Boots:
MakeHuman CC0 shoes02 as the foot (sole, toe box) with a 10-inch shaft grown by script from the lower leg.
The body is culled under the cloth with each garment's own delete_verts list (no skin can poke through).
"""
import os, sys, math
import numpy as np
import bpy, bmesh
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa
import surf, mats
import boots as boots_mod

SA = os.path.join(SRC, "sa")
bpy.ops.wm.open_mainfile(filepath=os.path.join(BUILD, "body.blend"))
P = np.load(os.path.join(BUILD, "P_mh.npy"))
body_vidx = np.load(os.path.join(BUILD, "body_vidx.npy"))
ground = json.load(open(os.path.join(BUILD, "frame.json")))["ground_mp"]
body = bpy.data.objects["body"]; arm = bpy.data.objects["soldier"]
scene = bpy.context.scene
BOOT_TOP = 0.255     # 10-inch shaft measured from the ground (10 in = 0.254 m), FM 21-15 p.18 "boots, combat, leather, black"


def fitted(name, folder):
    pv, puv, pf = read_obj(f"{SA}/clothes/{folder}/{folder}.obj")
    clo = read_mhclo(f"{SA}/clothes/{folder}/{folder}.mhclo")
    co = mh_final(fit_mhclo(clo, P), ground)
    ob = surf.mesh_obj(name, co, [f[0] for f in pf])
    lay = ob.data.uv_layers.new(name="UVMap")
    lay.data.foreach_set("uv", np.array([puv[t] for f in pf for t in f[1]], dtype=np.float32).ravel())
    return ob, clo


suit, suit_clo = fitted("utilities", "male_casualsuit03")
shoe_clo = read_mhclo(f"{SA}/clothes/shoes02/shoes02.mhclo")   # only its list of the foot's skin to cull

# ------------------------------------------------------------------ an unculled copy of the skin for projections
skin_tree, _ = surf.bvh(body)
src = body.copy(); src.data = body.data.copy(); src.name = "weights_src"; scene.collection.objects.link(src)

# ------------------------------------------------------------------ cull the body under the cloth
old2new = {int(o): i for i, o in enumerate(body_vidx)}
dele = {old2new[v] for v in set(suit_clo["delete"]) | set(shoe_clo["delete"]) if v in old2new}
bm = bmesh.new(); bm.from_mesh(body.data); bm.verts.ensure_lookup_table()
kill = [f for f in bm.faces if any(v.index in dele for v in f.verts)]
# also the lower leg inside the boot shaft
kill += [f for f in bm.faces if all(v.co.z < BOOT_TOP - 0.02 for v in f.verts) and f not in kill]
bmesh.ops.delete(bm, geom=list(set(kill)), context="FACES")
bm.to_mesh(body.data); bm.free()
print("body faces after culling", len(body.data.polygons))

# ------------------------------------------------------------------ trousers: which vertices (by UV island)
uv = suit.data.uv_layers["UVMap"].data
is_tr = np.zeros(len(suit.data.vertices), bool)
for p in suit.data.polygons:
    for li in p.loop_indices:
        u, v = uv[li].uv
        if u < 0.8 and v > 0.42:
            is_tr[suit.data.loops[li].vertex_index] = True

# blouse the legs: below the boot top the cloth is drawn in onto the skin (inside the shaft), above it billows out
for v in suit.data.vertices:
    if not is_tr[v.index]:
        continue
    z = v.co.z
    if z < BOOT_TOP + 0.005:
        loc, nrm, _, _ = skin_tree.find_nearest(v.co)
        v.co = loc + nrm * 0.004
    elif z < BOOT_TOP + 0.075:
        loc, nrm, _, _ = skin_tree.find_nearest(v.co)
        t = (z - BOOT_TOP) / 0.075
        target = loc + nrm * (0.004 + 0.022 * math.sin(math.pi * t) ** 0.8)
        f = 1 - t ** 3
        v.co = v.co.lerp(target, f)
bm = bmesh.new(); bm.from_mesh(suit.data)
bmesh.ops.delete(bm, geom=[f for f in bm.faces if all(v.co.z < BOOT_TOP - 0.06 for v in f.verts)], context="FACES")
bm.to_mesh(suit.data); bm.free()

# ------------------------------------------------------------------ boots (boots.py): upper, sole, eyelets, laces
V, UVs, F = read_obj(os.path.join(SRC, "mh", "base.obj"))
co = mh_final(P, ground)
bt = boots_mod.build(co, [f[0] for f in F if f[2] == "body"], arm.data.bones, BOOT_TOP)
print("boots", bt["info"])

# ------------------------------------------------------------------ pockets (coat: two lower bellows; trousers: cargo)
suit_tree, _ = surf.bvh(suit)
pocket_parts = []
def pocket(name, center, n_out, w, h, flap_h, bulge, axis):
    V, Fc, U = surf.patch(suit_tree, center, n_out, (0, 0, 1), w, h, 6, 7, offset=0.002, bulge=bulge, axis=axis)
    ob = surf.mesh_obj(name, V, Fc, U); pocket_parts.append(ob)
    top = Vector(center) + Vector((0, 0, h / 2 - flap_h / 2 + 0.008))
    V, Fc, U = surf.patch(suit_tree, top, n_out, (0, 0, 1), w + 0.012, flap_h, 6, 2, offset=0.002 + bulge + 0.003, bulge=0.002, axis=axis)
    ob = surf.mesh_obj(name + "_flap", V, Fc, U); pocket_parts.append(ob)

bones = arm.data.bones
for sx in (-1, 1):   # facing +Y: his left at -X
    s_ = 'l' if sx < 0 else 'r'
    th = bones[f"thigh_{s_}"]
    spine = (Vector((0, -0.02, 0.80)), Vector((0, -0.02, 1.15)))
    pocket(f"coat_pocket_{s_}", (0.095 * sx, 0.10, 0.905), (0.25 * sx, 1, -0.1), 0.165, 0.17, 0.06, 0.012, spine)
    pocket(f"cargo_pocket_{s_}", (0.17 * sx, 0.05, 0.63), (sx, 0.35, 0), 0.16, 0.21, 0.07, 0.014,
           (th.head_local, th.tail_local))
bpy.ops.object.select_all(action="DESELECT")
for ob in pocket_parts:
    ob.select_set(True)
bpy.context.view_layer.objects.active = pocket_parts[0]
bpy.ops.object.join()
pockets = pocket_parts[0]; pockets.name = "utilities_pockets"
s = pockets.modifiers.new("thick", "SOLIDIFY"); s.thickness = 0.002; s.offset = 1
# the utility coat's two chest pockets with slanted flaps (second pass): under the vest in this outfit, a separate item
# (utilities_chest_pockets) for the outfits without it; kept low (2 mm off, 5 mm bulge) so that the vest covers them
chest_parts = []
for sx in (-1, 1):
    tilt = Vector((0.20 * sx, 0, 1)).normalized()            # the flap slants down toward the front edge
    c_ = Vector((0.095 * sx, 0.12, 1.300))
    V, Fc, U = surf.patch(suit_tree, c_, (0.30 * sx, 1, 0.05), tilt, 0.135, 0.150, 6, 7, offset=0.0015, bulge=0.005,
                          axis=(Vector((0, -0.02, 1.15)), Vector((0, -0.02, 1.45))))
    chest_parts.append(surf.mesh_obj(f"chest_pocket_{sx}", V, Fc, U))
    top = c_ + tilt * (0.150 / 2 - 0.050 / 2 + 0.008)
    V, Fc, U = surf.patch(suit_tree, top, (0.30 * sx, 1, 0.05), tilt, 0.147, 0.050, 6, 2, offset=0.0075, bulge=0.002,
                          axis=(Vector((0, -0.02, 1.15)), Vector((0, -0.02, 1.45))))
    chest_parts.append(surf.mesh_obj(f"chest_pocket_flap_{sx}", V, Fc, U))
bpy.ops.object.select_all(action="DESELECT")
for ob in chest_parts:
    ob.select_set(True)
bpy.context.view_layer.objects.active = chest_parts[0]
bpy.ops.object.join()
chest = chest_parts[0]; chest.name = "utilities_chest_pockets"
s = chest.modifiers.new("thick", "SOLIDIFY"); s.thickness = 0.002; s.offset = 1

s = suit.modifiers.new("thick", "SOLIDIFY"); s.thickness = 0.0025; s.offset = -1

# ------------------------------------------------------------------ materials
# metres per UV unit of the shell (area ratio), so that the print is at its real size
a3 = sum(p.area for p in suit.data.polygons)
bm = bmesh.new(); bm.from_mesh(suit.data); lay = bm.loops.layers.uv["UVMap"]
a2 = 0.0
for f in bm.faces:
    l = [x[lay].uv for x in f.loops]
    a2 += 0.5 * abs(sum(l[i].x * l[(i + 1) % len(l)].y - l[(i + 1) % len(l)].x * l[i].y for i in range(len(l))))
bm.free()
m_per_uv = math.sqrt(a3 / a2)
TILE = 1.10   # the ERDL tile is drawn at 1100 mm (textures.py): second pass, shapes 1.35 x the first pass's (photo)
print(f"suit: {a3:.2f} m2 of cloth, {m_per_uv:.3f} m per UV unit")

# Second pass: the print is no longer baked into a 2048 atlas (1 mm a texel, soft at 0.7 m): the material samples the
# ERDL tile itself (2048 px per 1.1 m: 0.54 mm a texel) through the shell's UVs scaled to metres (glTF
# KHR_texture_transform), and the shell's own CC0 fold occlusion and normal maps through the plain UVs (occlusion in an
# ORM image with the cotton poplin's roughness). Where the shell's UV islands meet, the print breaks, as it does at a
# real garment's seams.
cs = f"{SA}/clothes/male_casualsuit03/male_casualsuit03"
aoi = mats.img(cs + "_ao.png", True); aw, ah = aoi.size
aop = np.array(aoi.pixels[:], dtype=np.float32).reshape(ah, aw, aoi.channels)[::-1][..., 0]
rng_ = np.random.default_rng(9)
orm_u = np.stack([0.35 + 0.65 * aop, 0.86 + 0.04 * (1 - aop), np.zeros_like(aop)], -1)
mats.save_px(orm_u, os.path.join(mats.TEX, "utilities_orm.png"))
nrm = mats.img(cs + "_normal.png", True).copy(); nrm.scale(2048, 2048)
nrm.filepath_raw = os.path.join(mats.TEX, "utilities_n.png"); nrm.file_format = "PNG"; nrm.save()
um = mats.principled("utilities", normal_tex=nrm.filepath_raw, orm_tex=os.path.join(mats.TEX, "utilities_orm.png"))
nt = um.node_tree; b = nt.nodes["Principled BSDF"]
uvn = nt.nodes.new("ShaderNodeUVMap"); uvn.uv_map = "UVMap"
mp = nt.nodes.new("ShaderNodeMapping"); mp.inputs["Scale"].default_value = (m_per_uv / TILE, m_per_uv / TILE, 1)
nt.links.new(uvn.outputs["UV"], mp.inputs["Vector"])
camo = nt.nodes.new("ShaderNodeTexImage"); camo.image = mats.img(os.path.join(mats.TEX, "erdl_c.png"))
nt.links.new(mp.outputs["Vector"], camo.inputs["Vector"]); nt.links.new(camo.outputs["Color"], b.inputs["Base Color"])
suit.data.materials.append(um)
pockets.data.materials.append(mats.principled("utilities_pockets", color_tex=os.path.join(mats.TEX, "erdl_c.png"),
                                              rough=0.88, uv_scale=1 / TILE))
chest.data.materials.append(pockets.data.materials[0])
# ------------------------------------------------------------------ the boots' maps: baked from the detailed upper
up, hi = bt["lo"], bt["hi"]
bpy.ops.object.select_all(action="DESELECT"); bpy.context.view_layer.objects.active = up; up.select_set(True)
up.data.uv_layers.new(name="UVMap")
bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.uv.smart_project(angle_limit=math.radians(55), island_margin=0.004, area_weight=0.0, correct_aspect=True,
                         scale_to_bounds=False)
bpy.ops.object.mode_set(mode="OBJECT"); up.select_set(False)
# per-vertex fields of the detailed upper -> an emission bake: R convexity, G toe-cap / counter (scuffed, polished),
# B creases
bm = bmesh.new(); bm.from_mesh(hi.data); bm.normal_update(); bm.verts.ensure_lookup_table()
cvx = np.zeros(len(bm.verts))
for v in bm.verts:
    nb = [e.other_vert(v).co for e in v.link_edges]
    if nb:
        m_ = sum(nb, Vector()) / len(nb)
        cvx[v.index] = (v.co - m_).dot(v.normal) / max(1e-6, sum((q - v.co).length for q in nb) / len(nb))
bm.free()
fl = bt["fields"]
col = np.stack([np.clip(0.5 + cvx * 2.5, 0, 1), np.clip(fl["cap"] + fl["ctr"], 0, 1), np.clip(fl["crease"], 0, 1),
                np.ones(len(cvx))], 1)
ca = hi.data.color_attributes.new("fields", "FLOAT_COLOR", "POINT")
ca.data.foreach_set("color", col.astype(np.float32).ravel())
em = bpy.data.materials.new("fields_emit"); em.use_nodes = True
ent = em.node_tree; ent.nodes.clear()
an = ent.nodes.new("ShaderNodeAttribute"); an.attribute_name = "fields"
es = ent.nodes.new("ShaderNodeEmission"); oo = ent.nodes.new("ShaderNodeOutputMaterial")
ent.links.new(an.outputs["Color"], es.inputs["Color"]); ent.links.new(es.outputs[0], oo.inputs["Surface"])
hi.data.materials.append(em)
BS = 1024
nrm_px = mats.bake_from(hi, up, "NORMAL", BS, os.path.join(mats.TEX, "boots_n.png"))
ao_px = mats.bake_from(hi, up, "AO", BS, os.path.join(mats.TEX, "boots_ao.png"), samples=24)
fld = mats.bake_from(hi, up, "EMIT", BS, os.path.join(mats.TEX, "boots_fields.png"))
mats.save_px(nrm_px[..., :3], os.path.join(mats.TEX, "boots_n.png"))
ao = np.clip(ao_px[..., 0], 0, 1)
cv, scuff, crease = fld[..., 0], fld[..., 1], fld[..., 2]
yy, xx = np.mgrid[0:BS, 0:BS] / BS
grain = np.sin(xx * 517.0 + np.sin(yy * 61.0) * 3) * np.sin(yy * 431.0 + np.sin(xx * 47.0) * 3)   # mottling
# black leather, dull from the field: albedo ~1.2 % linear; wear (lighter, browner, rougher) on convex edges and on
# the toe cap and counter, kept slight; creases a little rougher; the polish holds best on the toe cap
wear = np.clip((cv - 0.56) * 6.0, 0, 1) * (0.35 + 0.65 * scuff) * 0.55
base = np.array([19, 18, 17]) / 255.0; worn = np.array([58, 52, 46]) / 255.0
colr = base[None, None, :] * (1 - wear[..., None]) + worn[None, None, :] * wear[..., None]
colr *= (0.96 + 0.04 * grain)[..., None]
mats.save_px(colr, os.path.join(mats.TEX, "boots_c.png"), noncolor=False)
rough = 0.47 - 0.07 * scuff + 0.14 * crease + 0.20 * wear + 0.03 * grain
orm = np.stack([0.25 + 0.75 * ao, np.clip(rough, 0.35, 0.9), np.zeros_like(ao)], -1)
mats.save_px(orm, os.path.join(mats.TEX, "boots_orm.png"))
bpy.data.objects.remove(hi)
up.data.materials.append(mats.principled("boots_leather", color_tex=os.path.join(mats.TEX, "boots_c.png"),
                                         normal_tex=os.path.join(mats.TEX, "boots_n.png"),
                                         orm_tex=os.path.join(mats.TEX, "boots_orm.png")))
bt["sole"].data.materials.append(mats.principled("boot_sole", color=mats.srgb_to_lin((16, 16, 15)), rough=0.82))
bt["lace"].data.materials.append(mats.principled("boot_lace", color=mats.srgb_to_lin((24, 24, 23)), rough=0.8))
bt["eye"].data.materials.append(mats.principled("boot_eyelet", color=mats.srgb_to_lin((40, 40, 38)), rough=0.42, metal=0.75))
bpy.ops.object.select_all(action="DESELECT")
for o in (bt["sole"], bt["lace"], bt["eye"]):
    o.select_set(True)
up.select_set(True); bpy.context.view_layer.objects.active = up
bpy.ops.object.join()
boots = up; boots.name = "boots"; boots.data.name = "boots"

# ------------------------------------------------------------------ weights
for ob in (suit, pockets, chest, boots):
    surf.bind(ob, src, arm)
src.hide_render = True   # kept: the unculled skin is the weight source for kit.py (not exported)
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(BUILD, "garments.blend"))
print("garments", {o.name: len(o.data.polygons) for o in (suit, pockets, boots, body)})
