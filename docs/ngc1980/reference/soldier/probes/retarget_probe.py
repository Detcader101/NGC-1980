# Feasibility: retarget a 100STYLE BVH walk onto the UAL (Rigify-like) rig by world-space rotation deltas from the
# rest poses, hips scaled by leg length; report foot height / slip on source and target. argv: bvh glb first last
import bpy, sys, math, json
from mathutils import Matrix, Vector
a = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else sys.argv[1:]
bvh, glb, f0, f1 = a[0], a[1], int(a[2]), int(a[3])
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_anim.bvh(filepath=bvh, global_scale=0.01, use_fps_scale=False, update_scene_fps=True)
S = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
bpy.ops.import_scene.gltf(filepath=glb)
T = [o for o in bpy.data.objects if o.type == 'ARMATURE' and o != S][0]
if T.animation_data: T.animation_data.action = None
M = {'Hips': 'DEF-hips', 'Chest': 'DEF-spine.001', 'Chest2': 'DEF-spine.002', 'Chest4': 'DEF-spine.003', 'Neck': 'DEF-neck', 'Head': 'DEF-head',
     'LeftCollar': 'DEF-shoulder.L', 'LeftShoulder': 'DEF-upper_arm.L', 'LeftElbow': 'DEF-forearm.L', 'LeftWrist': 'DEF-hand.L',
     'RightCollar': 'DEF-shoulder.R', 'RightShoulder': 'DEF-upper_arm.R', 'RightElbow': 'DEF-forearm.R', 'RightWrist': 'DEF-hand.R',
     'LeftHip': 'DEF-thigh.L', 'LeftKnee': 'DEF-shin.L', 'LeftAnkle': 'DEF-foot.L', 'LeftToe': 'DEF-toe.L',
     'RightHip': 'DEF-thigh.R', 'RightKnee': 'DEF-shin.R', 'RightAnkle': 'DEF-foot.R', 'RightToe': 'DEF-toe.R'}
M = {k: v for k, v in M.items() if k in S.data.bones and v in T.data.bones}
order = [b.name for b in T.data.bones if b.name in M.values()]   # parents before children
inv = {v: k for k, v in M.items()}
srest = {k: (S.matrix_world @ S.data.bones[k].matrix_local) for k in M}
trest = {v: (T.matrix_world @ T.data.bones[v].matrix_local) for v in M.values()}
legS = (S.data.bones['LeftHip'].head_local - S.data.bones['LeftAnkle'].head_local).length * S.matrix_world.to_scale()[0]
legT = (T.matrix_world @ T.data.bones['DEF-thigh.L'].head_local - T.matrix_world @ T.data.bones['DEF-foot.L'].head_local).length
k = legT / legS
sc = bpy.context.scene; rec = {'src': [], 'tgt': []}
for f in range(f0, f1 + 1):
    sc.frame_set(f)
    for tn in order:
        sn = inv[tn]; sw = S.matrix_world @ S.pose.bones[sn].matrix
        D = sw.to_quaternion() @ srest[sn].to_quaternion().inverted()
        rot = D @ trest[tn].to_quaternion()
        pb = T.pose.bones[tn]
        if tn == 'DEF-hips':
            off = (sw.translation - srest[sn].translation) * k
            loc = Vector((trest[tn].translation.x + sw.translation.x * k, trest[tn].translation.y + sw.translation.y * k, sw.translation.z * k))   # BVH rest hips sit at the origin: height is absolute
        else:
            loc = (T.matrix_world @ pb.matrix).translation
        pb.matrix = T.matrix_world.inverted() @ Matrix.LocRotScale(loc, rot, Vector((1, 1, 1)))
        bpy.context.view_layer.update()
        pb.keyframe_insert('rotation_quaternion', frame=f)
        if tn == 'DEF-hips': pb.keyframe_insert('location', frame=f)
    for side, (sb, tb) in {'L': ('LeftToe', 'DEF-toe.L')}.items():
        rec['src'].append(list((S.matrix_world @ S.pose.bones[sb].head)))
        rec['tgt'].append(list((T.matrix_world @ T.pose.bones[tb].head)))
def stats(P, fps):
    z = [p[2] for p in P]; lo = min(z); slips = []; cur = None
    for i, p in enumerate(P):
        if p[2] < lo + 0.03:
            if cur is None: cur = p
        elif cur is not None:
            slips.append(math.hypot(P[i - 1][0] - cur[0], P[i - 1][1] - cur[1])); cur = None
    slips.sort(); return {'min_z': round(lo, 3), 'contacts': len(slips), 'slip_median_cm': round(100 * slips[len(slips) // 2], 1) if slips else None, 'slip_p95_cm': round(100 * slips[int(0.95 * (len(slips) - 1))], 1) if slips else None}
print('RETARGET ' + json.dumps({'mapped': len(M), 'leg_src_m': round(legS, 3), 'leg_tgt_m': round(legT, 3), 'scale_k': round(k, 3), 'frames': f1 - f0 + 1, 'src_toeL': stats(rec['src'], 60), 'tgt_toeL': stats(rec['tgt'], 60)}))
