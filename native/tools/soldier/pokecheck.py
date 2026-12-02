"""pokecheck.py: where the coat comes out through the vest, per pose (second pass; a guard for the armhole fault).

  ~/.local/share/ngc1980/blender-python native/tools/soldier/pokecheck.py BUILD/posed.blend POSE [POSE ...] [--list]

From every outer vertex of the vest's shell (material 0, normal away from the trunk's axis) a ray goes 40 mm outward;
a hit on the coat whose normal faces the same way (the coat's outer side seen from inside it) means the coat is
outside the vest there. Sleeves beside the vest are hit on their inner side and are not counted. The collar's top rim
gives a handful of hits by construction (rays from the rim meet the coat's collar standing above it).
"""
import sys, bpy, bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree
args = [a for a in sys.argv[sys.argv.index(__file__) + 1:] if a != "--list"]
LIST = "--list" in sys.argv
bpy.ops.wm.open_mainfile(filepath=args[0])
arm = bpy.data.objects["soldier"]
for pose in args[1:]:
    act = bpy.data.actions.get(pose); arm.animation_data_create(); arm.animation_data.action = act
    if act.slots: arm.animation_data.action_slot = act.slots[0]
    bpy.context.scene.frame_set(1)
    dg = bpy.context.evaluated_depsgraph_get()
    def ev(name):
        o = bpy.data.objects[name]; e = o.evaluated_get(dg); me = e.to_mesh()
        bm = bmesh.new(); bm.from_mesh(me); bm.transform(o.matrix_world); bm.normal_update(); e.to_mesh_clear(); return bm
    vb = ev("vest"); sb = ev("utilities")
    st = BVHTree.FromBMesh(sb)
    # the vest's own shell: faces of the vest's material 0 (vest_nylon), outer side = normal away from the trunk axis
    pk = []; n_out = 0
    for v in vb.verts:
        if not v.link_faces or v.link_faces[0].material_index != 0:
            continue
        ax = Vector((0, -0.015, v.co.z))
        if v.normal.dot(v.co - ax) <= 0:
            continue
        n_out += 1
        hit = st.ray_cast(v.co + v.normal * 0.0005, v.normal, 0.04)
        if hit[0] is not None and hit[1].dot(v.normal) > 0.3:
            pk.append(v.co.copy())
    zs = sorted(p.z for p in pk)
    if LIST:
        print(pose, [tuple(round(c, 3) for c in p) for p in pk])
    print(pose, "outer vest verts", n_out, "coat outside the vest at", len(pk), "z range", (round(zs[0], 3), round(zs[-1], 3)) if zs else None,
          "his left", sum(1 for p in pk if p.x < 0), "right", sum(1 for p in pk if p.x > 0))
