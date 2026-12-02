"""poses.py: the poses as tables.

Two parts:
1. **The rifleman's poses** (soldier2, importable without Blender: `from poses import RIFLEMAN, M16A1`): the postures
   the motion step (`motion.py`) bakes into `soldier.clips` as clips of one frame, and where the rifle sits in each.
   The crate `ngc-soldier` (`pose.rs`) layers them over the locomotion: the legs from the clips, the torso from these
   tables, the hands on the rifle by inverse kinematics, the fingers closed on the grip and the handguard.
2. **The rest pose and the stress poses** (soldier-body1) as actions (clips of one key) and an M16A1-length stand-in
   rifle -> build/posed.blend, when run as a script:

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/poses.py

Each pose is a table of joint rotations given about the axes of the standing figure at rest (X = his right,
Y = forward, Z = up; degrees, Euler "XYZ": X applied first), applied to each bone about its head and carried by its
parent. Signs: +X raises a hanging limb forward and tips an upright bone back; +Y about the forward axis tips an
upright bone's top to his right (and swings a hanging left limb out); +Z about the vertical turns a bone to his left.
"""

# ---------------------------------------------------------------- the rifleman (soldier2)
# M16A1 from ngc-infantry's measured model (weaponmodels/m16.rs `anchors` and `sight`; weapons.data.json length 0.99,
# sight height 0.066): the weapon's frame has its origin at the rear sight's aperture on the sight line, -Z toward the
# muzzle, +Y up, metres.
M16A1 = dict(grip=[0.0, -0.168, 0.05], fore=[0.0, -0.07, -0.31], butt=[0.0, -0.105, 0.35],
             muzzle=[0.0, -0.066, -0.64], front_sight=[0.0, 0.0, -0.5], cheek=[0.0, -0.03, 0.2],
             eye_relief=0.075, sight_height=0.066, length=0.99)

# The right eye (the one behind the sights) from the eye bone (the eyeballs' midpoint), along its +X (his right): half
# MakeHuman's interpupillary distance of 62 mm.
RIGHT_EYE_X = 0.031

# Where the butt's centre goes: the right shoulder pocket, given from the right shoulder joint at rest (model frame:
# metres, +X his right, +Y up, -Z forward), carried by the right clavicle. Medial of the joint and in front of it, where
# the pectoral meets the deltoid, at the joint's height: the M16's straight stock puts the butt plate (4 in tall) high,
# its heel level with the top of the shoulder (our estimate).
POCKET_FROM_SHOULDER = [-0.045, 0.015, -0.075]

# The support hand's palm from the rifle's `fore` anchor (weapon frame): under the handguard (radius about 30 mm),
# 110 mm to the rear of the anchor, by the delta ring. pose.rs has the same constant (`SUPPORT`): keep them in step.
SUPPORT = [0.0, -0.03, 0.11]
# The kneeling knee's joint above the ground (m): the kneecap and the trousers under it (ours, from the body's mesh).
KNEE_H = 0.06

# The fingers: per finger bone (knuckle, middle, tip) a curl about the bone's own X axis (degrees), or (curl, twist,
# spread); the thumb's three bones the same. soldier4: fitted round the M16A1's pistol grip and handguard
# (`fit_grip` in motion.py writes GRIP_FIT beside these and the crate reads the clips' fingers).
GRIP_R = dict(index=(8, 12, 8), middle=(78, 88, 55), ring=(80, 90, 55), pinky=(82, 92, 55), thumb=(0, 28, 30))
GRIP_L = dict(index=(55, 60, 35), middle=(60, 65, 40), ring=(62, 68, 40), pinky=(64, 70, 40), thumb=(0, 15, 20))

# The postures (soldier4: the second pass, to the survey: findings soldier4 part 1; FM 23-9 (1989) ch. 3).
# "legs": the lower body of a still pose (the locomotion's clips replace it when he moves); "legs_of": another
# pose's legs; "place": how the legs meet the ground ("lie": prone, the lowest of the trunk and hips at `lie`; "kneel":
# the kneeling knees on the ground (`kneel_sides`), the other foot flat by IK); "torso": pelvis up (the spine, the neck,
# the head, the clavicles); "weapon": where the rifle is: "eye" = on the sight line through the eye (aimed; the crate
# places it from the eye each tick), or "pocket" = the butt in the shoulder pocket with the bore pitched / turned
# (degrees: pitch + muzzle up, yaw + muzzle to his left, cant + top to his right), or "chest" = held at a point (model
# frame). The aimed torsos are solved by motion.py (`solve_aim`): these are their starting guesses, bounds ("solve")
# and the position's limits ("limits": the trunk's forward lean, the head's cant and pitch, degrees) and eye height.
RIFLEMAN = {
    # standing: a fighting stance (FM 23-9: "executes a facing movement to his firing side, and spreads his feet a
    # comfortable distance apart"): the hips turned 32 degrees to his right, the left foot ahead, the right foot
    # turned out, the knees soft, the weight even
    "stand": dict(legs={"pelvis": (0, 0, -32), "thigh_l": (6, -3.0, 20), "thigh_r": (-3, 3.0, -8),
                        "calf_l": (-8, 0, 0), "calf_r": (-6, 0, 0), "foot_l": (3, 3.0, 0), "foot_r": (3, -3.0, 0)}),
    # at the ready (low ready): upright, the shoulders turned back toward his front, the head level
    "stand_ready": dict(legs_of="stand",
                        torso={"spine_01": (-2, 0, 9), "spine_02": (-2, 0, 8), "spine_03": (-1, 0, 6),
                               "neck_01": (-4, 0, 0), "head": (2, 0, 0), "clavicle_r": (0, -3, 4)},
                        weapon=("pocket", dict(pitch=-35.0, yaw=24.0, cant=10.0, drop=0.03))),
    # aimed: upright over the hips, the shoulders level, the right shoulder up into the butt, the cheek down on the
    # stock with the head little canted (the first pass: 11 degrees forward, 27 degrees of head cant)
    "stand_aim": dict(legs_of="stand",
                      torso={"spine_01": (-1, 0, 4), "spine_02": (-1, 0, 2), "spine_03": (0, 0, 0),
                             "neck_01": (-14, 0, 0), "head": (4, 6, 0), "clavicle_r": (0, -10, 0),
                             "clavicle_l": (0, 0, 6)},
                      weapon=("eye", {}), eye=1.60, limits=dict(trunk=7, side=5, roll=12, pitch=20),
                      solve={"spine_01": [(0, -6, 6), (2, -14, 14)], "spine_02": [(0, -6, 6), (2, -14, 14)],
                             "spine_03": [(0, -8, 6), (1, -6, 8), (2, -16, 14)],
                             "neck_01": [(0, -16, 12), (1, -10, 10)], "head": [(0, -12, 12), (1, -10, 10)],
                             "clavicle_r": [(1, -16, 14), (2, -32, 14)]}),
    # kneeling (FM 23-9 kneeling unsupported: the firing knee on the ground; here high, at the controller's crouched
    # eye of 1.12 m, the support elbow free above the knee): the body turned 30 degrees to his right, the right knee
    # down with the toes tucked under, the left shin upright with the foot flat toward his front
    "kneel": dict(legs={"pelvis": (0, 0, -30), "thigh_r": (-4, 2, 0), "calf_r": (-82, 0, 0),
                        "thigh_l": (78, -6, 22), "calf_l": (-84, 0, 0)},
                  place="kneel", left_foot_yaw=-10.0),
    "kneel_ready": dict(legs_of="kneel",
                        torso={"spine_01": (-6, 0, 10), "spine_02": (-4, 0, 8), "spine_03": (-2, 0, 6),
                               "neck_01": (-2, 0, 0), "head": (4, 0, 0), "clavicle_r": (0, -3, 4)},
                        weapon=("pocket", dict(pitch=-30.0, yaw=24.0, cant=10.0, drop=0.03))),
    "kneel_aim": dict(legs_of="kneel",
                      torso={"spine_01": (-6, 0, 8), "spine_02": (-3, 0, 6), "spine_03": (-1, 0, 4),
                             "neck_01": (-14, 0, 0), "head": (4, 6, 0), "clavicle_r": (0, -10, 0),
                             "clavicle_l": (0, 0, 6)},
                      weapon=("eye", {}), eye=1.12, limits=dict(trunk=16, side=6, roll=12, pitch=20),
                      solve={"spine_01": [(0, -10, 6), (2, -14, 14)], "spine_02": [(0, -8, 6), (2, -14, 14)],
                             "spine_03": [(0, -8, 6), (1, -6, 8), (2, -16, 14)],
                             "neck_01": [(0, -16, 12), (1, -10, 10)], "head": [(0, -12, 12), (1, -10, 10)],
                             "clavicle_r": [(1, -16, 14), (2, -32, 14)]}),
    # the way down to prone and up from it (a key of the stance chain, at its own eye height): on both knees, the
    # body pitched forward over them ("drops to his knees ... rolls onto his nonfiring side", FM 23-9), the rifle low
    "kneel_low": dict(legs={"pelvis": (0, 0, -10), "thigh_l": (12, -4, 2), "thigh_r": (12, 4, -2),
                            "calf_l": (-100, 0, 0), "calf_r": (-100, 0, 0)},
                      place="kneel", kneel_sides="lr",
                      torso={"spine_01": (-28, 0, 4), "spine_02": (-22, 0, 3), "spine_03": (-14, 0, 2),
                             "neck_01": (22, 0, 0), "head": (18, 0, 0), "clavicle_r": (0, -3, 4)},
                      weapon=("pocket", dict(pitch=-60.0, yaw=24.0, cant=10.0, drop=0.02))),
    # sprinting: the rifle lowered across the body, the muzzle down to his left (the first pass: port arms, the muzzle
    # up, which the arms had to swing 110 degrees down from to aim)
    "sprint_low": dict(torso={"spine_01": (-3, 0, 0), "spine_02": (-2, 0, 0), "spine_03": (-1, 0, 0),
                              "neck_01": (2, 0, 0), "head": (2, 0, 0), "clavicle_r": (0, -2, 2)},
                       weapon=("pocket", dict(pitch=-45.0, yaw=28.0, cant=18.0, drop=0.03))),
    # prone (FM 23-9 prone unsupported): the body 10 degrees to the left of the line of fire, the legs spread "a
    # comfortable distance apart", turned out with the heels close to the ground (the inside of each foot down), the
    # chest up on the elbows, the support elbow under the rifle, the shoulders level, the head up behind the sights
    "prone_aim": dict(legs={"pelvis": (-90, 0, 10), "thigh_l": (10, 12, 75, "zxy"),
                            "thigh_r": (10, -12, -75, "zxy"), "calf_l": (-8, 0, 0), "calf_r": (-8, 0, 0),
                            "foot_l": (-15, 0, 0), "foot_r": (-15, 0, 0)},
                      place="lie", lie=0.13,
                      torso={"spine_01": (12, 0, -6), "spine_02": (14, 0, -8), "spine_03": (12, 0, -8),
                             "neck_01": (4, 0, 0), "head": (24, 6, 0), "clavicle_r": (0, -10, 0),
                             "clavicle_l": (0, 4, -2)},
                      weapon=("eye", {}), eye=0.36, limits=dict(roll=14, pitch=25, side=20),
                      solve={"spine_01": [(0, -16, 16), (1, -12, 12), (2, -16, 12)],
                             "spine_02": [(0, -16, 16), (1, -12, 12), (2, -16, 12)],
                             "spine_03": [(0, -16, 12), (1, -12, 12), (2, -16, 12)],
                             "neck_01": [(0, -16, 12), (1, -10, 10)], "head": [(0, -12, 12), (1, -10, 10)],
                             "clavicle_r": [(1, -14, 14), (2, -20, 14)],
                             "clavicle_l": [(1, -16, 16), (2, -16, 16)]}),
}

# Elbow directions for the arms' inverse kinematics (model frame of the pose: where each elbow should point).
# soldier4: the support elbow down, under the rifle ("the nonfiring elbow is positioned firmly under the rifle",
# FM 23-9); the first pass's (-0.6, -0.8) put it 25 cm out to his left. Prone it points in toward the rifle.
ELBOW_POLE = {"stand": {"l": [-0.2, -1.0, 0.1], "r": [0.7, -0.7, 0.2]},
              "prone": {"l": [0.3, -1.0, 0.0], "r": [0.35, -1.0, 0.0]}}


# ---------------------------------------------------------------- the stress poses (soldier-body1): Blender
if __name__ == "__main__":
    import os, sys, math
    import numpy as np
    import bpy, bmesh
    from mathutils import Vector, Matrix, Quaternion, Euler

    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    from common import *  # noqa
    import surf, mats

    bpy.ops.wm.open_mainfile(filepath=os.path.join(BUILD, "kit.blend"))
    scene = bpy.context.scene
    arm = bpy.data.objects["soldier"]; PB = arm.pose.bones
    bpy.context.view_layer.objects.active = arm


    def qworld(rx=0, ry=0, rz=0, order="XYZ"):
        return Euler((math.radians(rx), math.radians(ry), math.radians(rz)), order).to_quaternion()


    def setrot(name, rx=0, ry=0, rz=0, order="XYZ"):
        """order 'XYZ' applies X first; 'ZYX' applies Z, then Y, then X (all about the standing figure's axes)."""
        pb = PB[name]; R = pb.bone.matrix_local.to_quaternion()
        pb.rotation_mode = "QUATERNION"
        pb.rotation_quaternion = R.inverted() @ qworld(rx, ry, rz, order) @ R


    def setloc(name, d):
        pb = PB[name]; R = pb.bone.matrix_local.to_quaternion()
        pb.location = R.inverted() @ Vector(d)


    def reset():
        for pb in PB:
            pb.rotation_mode = "QUATERNION"; pb.rotation_quaternion = (1, 0, 0, 0); pb.location = (0, 0, 0)
            pb.scale = (1, 1, 1)
        for c in [c for pb in PB for c in pb.constraints]:
            c.id_data.pose.bones[c.id_data.pose.bones.find(c.name)] if False else None


    def fingers_grip(side, curl=70, thumb=40):
        for f in ("index", "middle", "ring", "pinky"):
            for k, w in ((1, 1.0), (2, 1.2), (3, 0.8)):
                pb = PB[f"{f}_0{k}_{side}"]; pb.rotation_mode = "XYZ"
                pb.rotation_euler = (math.radians(curl * w), 0, 0)
        for k in (2, 3):
            pb = PB[f"thumb_0{k}_{side}"]; pb.rotation_mode = "XYZ"; pb.rotation_euler = (math.radians(thumb), 0, 0)


    def key(name):
        act = bpy.data.actions.new(name); arm.animation_data_create(); arm.animation_data.action = act
        for pb in PB:
            if pb.rotation_mode != "QUATERNION":            # one rotation mode per bone for the glTF exporter
                q_ = pb.rotation_euler.to_quaternion(); pb.rotation_mode = "QUATERNION"; pb.rotation_quaternion = q_
            for path in ("location", "rotation_quaternion", "scale"):
                pb.keyframe_insert(path, frame=1)
        act.use_fake_user = True
        arm.animation_data.action = None
        return act


    def plant_feet(ref):
        """Shift the root so that the lower foot's ball is where it was at rest (z) and the feet stay put (x, y)."""
        bpy.context.view_layer.update()
        cur = (arm.matrix_world @ PB["ball_l"].head + arm.matrix_world @ PB["ball_r"].head) / 2
        d = ref - cur
        PB["Root"].location = PB["Root"].location + PB["Root"].bone.matrix_local.to_quaternion().inverted() @ Vector((d.x, d.y, d.z))


    bpy.context.view_layer.update()
    rest_ball = (PB["ball_l"].head + PB["ball_r"].head) / 2

    # ---------------------------------------------------------------- rest
    reset(); key("rest")

    # ---------------------------------------------------------------- relaxed stand (arms down past the kit, weight on the right)
    reset()
    for s_, sx in (("l", -1), ("r", 1)):
        setrot(f"clavicle_{s_}", 0, -4 * sx, 0)
        setrot(f"upperarm_{s_}", 3, sx * 37, 0)
        setrot(f"lowerarm_{s_}", 0, 0, 0)
        setrot(f"hand_{s_}", 0, 0, 0)
        fingers_grip(s_, 18, 10)
    setrot("thigh_l", 0, 0, 3); setrot("thigh_r", 0, 0, -1); setrot("pelvis", 0, -2, 0); setrot("spine_02", 0, 2, 0)
    setrot("head", -3, 0, 0)
    plant_feet(rest_ball)
    key("stand")

    # ---------------------------------------------------------------- arms overhead (shoulders and clavicles to the limit)
    reset()
    setrot("clavicle_l", 0, 22, 0); setrot("clavicle_r", 0, -22, 0)
    setrot("upperarm_l", 0, 118, 0); setrot("upperarm_r", 0, -118, 0)
    setrot("lowerarm_l", 15, 0, 0); setrot("lowerarm_r", 15, 0, 0)
    setrot("spine_03", -6, 0, 0)
    key("stress_arms_overhead")

    # ---------------------------------------------------------------- deep crouch (full squat, heels down)
    reset()
    for s, sx in (("l", -1), ("r", 1)):
        setrot(f"thigh_{s}", 118, 0, -12 * sx)
        setrot(f"calf_{s}", -140, 0, 0)
        setrot(f"foot_{s}", 30, 0, 0)
        setrot(f"upperarm_{s}", 35, 0, -10 * sx)
        setrot(f"lowerarm_{s}", 25, 0, 0)
    setrot("spine_01", -18, 0, 0); setrot("spine_02", -14, 0, 0); setrot("spine_03", -8, 0, 0); setrot("neck_01", 18, 0, 0)
    setrot("head", 12, 0, 0)
    plant_feet(rest_ball)
    key("stress_deep_crouch")

    # ---------------------------------------------------------------- prone on the elbows (face down, chest raised)
    reset()
    setrot("Root", -90, 0, 0)
    setrot("spine_01", 12, 0, 0); setrot("spine_02", 12, 0, 0); setrot("spine_03", 10, 0, 0)
    setrot("neck_01", 18, 0, 0); setrot("head", 16, 0, 0)
    for s, sx in (("l", -1), ("r", 1)):
        setrot(f"upperarm_{s}", 62, 38 * sx, 0, "ZYX")     # brought in to the side, then forward: elbow under the chest
        setrot(f"lowerarm_{s}", 80, 0, -12 * sx)
        setrot(f"thigh_{s}", 0, 0, -12 * sx)
        setrot(f"foot_{s}", -55, 0, 0)
    bpy.context.view_layer.update()
    lowest = min((arm.matrix_world @ PB[b].head).z for b in ("thigh_l", "pelvis", "calf_l", "calf_r"))
    PB["Root"].location = PB["Root"].bone.matrix_local.to_quaternion().inverted() @ Vector((0, 0, -lowest + 0.11))
    key("stress_prone_elbows")

    # ---------------------------------------------------------------- rifle shouldered (standing, IK hands, baked)
    reset()
    setrot("spine_01", -5, 0, 12); setrot("spine_02", -6, 0, 10); setrot("spine_03", -5, 0, 6)
    setrot("neck_01", -16, 0, -12); setrot("head", -16, -10, -8)
    setrot("clavicle_r", 0, -14, 0)
    for s, sx in (("l", -1), ("r", 1)):
        setrot(f"thigh_{s}", 0, 0, -6 * sx)
    bpy.context.view_layer.update()
    mw = arm.matrix_world
    head_m = mw @ PB["head"].matrix
    eye_rest = Vector(json.load(open(os.path.join(BUILD, "body_meta.json")))["eye_r"])
    eye_r = head_m @ (PB["head"].bone.matrix_local.inverted() @ eye_rest)
    sh = mw @ PB["upperarm_r"].head
    butt = sh + Vector((-0.05, 0.05, 0.02))
    fwd_aim = Vector((0, 1, 0))
    q = eye_r + fwd_aim * 0.28 - Vector((0, 0, 0.068))      # under the eye at the rear sight: sight height 68 mm
    axis_dir = (q - butt).normalized()
    up = Vector((0, 0, 1)); side = axis_dir.cross(up).normalized(); upv = side.cross(axis_dir).normalized()
    # M16A1 stand-in, 0.99 m (TM 9-1005-249-10): butt at 0, receiver 0.25-0.50, handguard 0.50-0.80, barrel to 0.99
    rifle_parts = []
    def seg(name, a, b, wy, wz, dz=0.0, col=(30, 30, 28)):
        o = surf.mesh_obj(name, [], [])
        bm = bmesh.new(); bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            v.co = Vector(((v.co.x + 0.5) * (b - a) + a, v.co.y * wy, v.co.z * wz + dz))
        bm.to_mesh(o.data); bm.free()
        o.data.materials.append(mats.principled("rifle_" + name, color=mats.srgb_to_lin(col), rough=0.5))
        rifle_parts.append(o)
    seg("stock", 0.0, 0.25, 0.040, 0.075, -0.012)
    seg("receiver", 0.25, 0.50, 0.032, 0.060, 0.0)
    seg("carry_handle", 0.30, 0.46, 0.020, 0.030, 0.050)
    seg("grip", 0.28, 0.32, 0.028, 0.090, -0.070)
    seg("magazine", 0.38, 0.45, 0.022, 0.150, -0.095)
    seg("handguard", 0.50, 0.80, 0.050, 0.050, 0.0)
    seg("front_sight", 0.76, 0.79, 0.012, 0.070, 0.035)
    seg("barrel", 0.80, 0.99, 0.015, 0.015, 0.0)
    rifle = rifle_parts[0]
    bpy.ops.object.select_all(action="DESELECT")
    for o in rifle_parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = rifle; bpy.ops.object.join(); rifle.name = "rifle_standin"
    rot = Matrix((axis_dir, -side, upv)).transposed()     # local x = along the bore, y = left, z = up
    rifle.matrix_world = Matrix.Translation(butt) @ rot.to_4x4()
    grip = butt + axis_dir * 0.30 - upv * 0.075 - side * 0.0
    hguard = butt + axis_dir * 0.62 - upv * 0.035
    bpy.context.view_layer.objects.active = arm
    targets = {}
    for s, p, pole in (("r", grip, Vector((0.45, -0.1, 1.15))), ("l", hguard, Vector((-0.35, 0.1, 1.0)))):
        e = bpy.data.objects.new(f"ik_t_{s}", None); scene.collection.objects.link(e); e.location = p
        pl = bpy.data.objects.new(f"ik_p_{s}", None); scene.collection.objects.link(pl); pl.location = pole
        c = PB[f"lowerarm_{s}"].constraints.new("IK"); c.target = e; c.pole_target = pl; c.chain_count = 2
        c.pole_angle = math.radians(-90 if s == "r" else -90)
        targets[s] = (e, pl, c)
    fingers_grip("r", 75, 45); fingers_grip("l", 60, 30)
    bpy.context.view_layer.update()
    # bake the IK to plain rotations (visual transform), then remove the constraints
    mats_ = {bn: PB[bn].matrix.copy() for s in ("l", "r") for bn in (f"upperarm_{s}", f"lowerarm_{s}")}
    for s in ("l", "r"):
        PB[f"lowerarm_{s}"].constraints.remove(targets[s][2])
    for s in ("l", "r"):
        for bn in (f"upperarm_{s}", f"lowerarm_{s}"):
            PB[bn].matrix = mats_[bn]
            bpy.context.view_layer.update()
    for s in ("l", "r"):
        for o in targets[s][:2]:
            bpy.data.objects.remove(o)
    key("stress_rifle_shouldered")
    reset()
    rifle.hide_render = True
    save_json(os.path.join(BUILD, "rifle_pose.json"), {"butt": butt[:], "axis": axis_dir[:], "up": upv[:]})
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(BUILD, "posed.blend"))
    print("poses", [a.name for a in bpy.data.actions])
