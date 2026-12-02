"""motion.py: the soldier's motion -> native/assets/soldier/soldier.skel, soldier.clips, clips.json

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/motion.py [--preview DIR]

Reads the committed body (`soldier.glb`: the skin's 63 joints and their rest), the motion sources under
`native/tools/blueprint/src/soldier/` (gitignored; `motion_sources.json` names them with their hashes and licences)
and the rifleman's tables (`poses.py`), and writes what the crate `ngc-soldier` reads without a glTF reader:

- **locomotion clips** retargeted onto the skeleton: 100STYLE (CC BY 4.0, Ian Mason) walk and run, the Quaternius
  Universal Animation Library (CC0) sprint and crouched walk / idle. Each: one gait cycle from a left foot strike to
  the next, chosen in a straight stretch, made to loop (the end's difference spread over the cycle), its root motion
  taken out (the pelvis's offset from a root moving at constant speed along -Z), its strides stretched to our gaits
  (walk 1.52 m/s at 120 steps a minute: USMC quick time; run 2.74 m/s at 180: double time; sprint 5.5 m/s at 200;
  crouched 1.4 m/s at 110) by moving each ankle along the travel about the pelvis and solving the leg by two-bone
  inverse kinematics (the pelvis lowered where a leg cannot reach), resampled to 60 frames a second, the foot
  contacts marked;
- **poses** (clips of one frame) from `poses.py`'s tables: standing, the ready and aimed torsos (the aimed ones solved
  so that the rifle on the sight line through the eye puts its butt in the shoulder pocket), sprint at port arms,
  prone aimed; with the rifle's frame relative to the chest (`spine_03`) and the finger curls.

Retarget: world rotation deltas from matched rests (soldier0's `retarget_probe.py`), with each target bone first
turned from its own rest direction onto the source's (our body rests in an A-pose, the sources in a T-pose), the
sources turned to face -Z, the pelvis's path scaled by leg length. Bones the sources lack (fingers, twists, eye,
weapon, IK) keep their rest relative to their parent; the crate drives them.

The formats are documented in `native/crates/ngc-soldier/src/skelfile.rs`. Deterministic: the same inputs give the
same bytes (`--check` runs twice and compares).
"""
import os, sys, json, struct, hashlib, csv
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from skel import (Skeleton, ASSETS, ROOT, qmul, qinv, qrot, qnorm, qaxis, qfromto, qslerp, qangle, two_bone_ik)
from srcmotion import read_bvh, read_gltf_clip
import poses as P

SRC = os.path.join(ROOT, "native", "tools", "blueprint", "src", "soldier")
FWD = np.array([0.0, 0.0, -1.0])
UP = np.array([0.0, 1.0, 0.0])
OUT_FPS = 60

# target bone <- source bone (100STYLE BVH / UAL glTF)
MAP_BVH = {"pelvis": "Hips", "spine_01": "Chest", "spine_02": "Chest3", "spine_03": "Chest4", "neck_01": "Neck",
           "head": "Head", "clavicle_l": "LeftCollar", "upperarm_l": "LeftShoulder", "lowerarm_l": "LeftElbow",
           "hand_l": "LeftWrist", "clavicle_r": "RightCollar", "upperarm_r": "RightShoulder",
           "lowerarm_r": "RightElbow", "hand_r": "RightWrist", "thigh_l": "LeftHip", "calf_l": "LeftKnee",
           "foot_l": "LeftAnkle", "ball_l": "LeftToe", "thigh_r": "RightHip", "calf_r": "RightKnee",
           "foot_r": "RightAnkle", "ball_r": "RightToe"}
CHILD_BVH = {"Hips": "Chest", "Chest": "Chest2", "Chest3": "Chest4", "Chest4": "Neck", "Neck": "Head", "Head": None,
             "LeftCollar": "LeftShoulder", "LeftShoulder": "LeftElbow", "LeftElbow": "LeftWrist", "LeftWrist": None,
             "RightCollar": "RightShoulder", "RightShoulder": "RightElbow", "RightElbow": "RightWrist",
             "RightWrist": None, "LeftHip": "LeftKnee", "LeftKnee": "LeftAnkle", "LeftAnkle": "LeftToe",
             "LeftToe": None, "RightHip": "RightKnee", "RightKnee": "RightAnkle", "RightAnkle": "RightToe",
             "RightToe": None}
MAP_UAL = {"pelvis": "DEF-hips", "spine_01": "DEF-spine.001", "spine_02": "DEF-spine.002",
           "spine_03": "DEF-spine.003", "neck_01": "DEF-neck", "head": "DEF-head", "clavicle_l": "DEF-shoulder.L",
           "upperarm_l": "DEF-upper_arm.L", "lowerarm_l": "DEF-forearm.L", "hand_l": "DEF-hand.L",
           "clavicle_r": "DEF-shoulder.R", "upperarm_r": "DEF-upper_arm.R", "lowerarm_r": "DEF-forearm.R",
           "hand_r": "DEF-hand.R", "thigh_l": "DEF-thigh.L", "calf_l": "DEF-shin.L", "foot_l": "DEF-foot.L",
           "ball_l": "DEF-toe.L", "thigh_r": "DEF-thigh.R", "calf_r": "DEF-shin.R", "foot_r": "DEF-foot.R",
           "ball_r": "DEF-toe.R"}

# The gait clips: name, source, the travel's direction (degrees from his front, + to his right), our speed (m/s) and
# cycle (s: two steps). soldier4: every clip of one tier at one cadence (walk 120, run 180 steps a minute: USMC quick
# and double time) so that the directions blend on one phase; the backward and sideways gaits from their own captures
# (100STYLE BW / BR / SW / SR), at the controller's speeds (backwards x 0.6, sideways at a run x 0.8: data.rs).
GAITS = [
    dict(name="walk", src="bvh", cut="FW", dir=0, v=1.52, T=1.0, stance_knee=8, knee_min=3),
    dict(name="run", src="bvh", cut="FR", dir=0, v=2.74, T=2.0 / 3.0, knee_min=15),
    dict(name="back_walk", src="bvh", cut="BW", dir=180, v=0.912, T=1.0, stance_knee=10, knee_min=5),
    dict(name="back_run", src="bvh", cut="BR", dir=180, v=1.644, T=2.0 / 3.0, knee_min=12),
    dict(name="side_walk_r", src="bvh", cut="SW", dir=90, v=1.52, T=2.0 / 3.0, knee_min=8, wide_drop=True),
    dict(name="side_walk_l", src="bvh", cut="SW", dir=-90, v=1.52, T=2.0 / 3.0, knee_min=8, wide_drop=True),
    dict(name="side_run_r", src="bvh", cut="SR", dir=90, v=2.192, T=0.55, knee_min=15, wide_drop=True),
    dict(name="side_run_l", src="bvh", cut="SR", dir=-90, v=2.192, T=0.55, knee_min=15, wide_drop=True),
    dict(name="sprint", src="ual", file="ual/AnimationLibrary_Godot_Standard.glb", clip="Sprint_Loop", dir=0, v=5.5,
         T=0.6, stance_knee=38, knee_min=20, flat_pendulum=True),
    dict(name="crouch_walk", src="ual", file="ual/AnimationLibrary_Godot_Standard.glb", clip="Crouch_Fwd_Loop", dir=0,
         v=1.4, T=1.1, narrow=0.62, stance_knee=85, knee_min=45, flat_pendulum=True),
]
# What a gait's pelvis may do (the survey, findings soldier4 part 1): its rise and fall and its sway across the travel,
# peak to peak (m). Walking: about 5 cm each (Inman, Saunders; 100STYLE FW measured 2.6-5 cm); running: 6-9 cm of
# rise and fall (100STYLE FR 8.6 cm), less sway.
PELVIS_PP = {"walk": (0.050, 0.045), "run": (0.085, 0.035), "sprint": (0.090, 0.030), "crouch": (0.050, 0.045)}


def tier_of(name):
    return "run" if "run" in name else "sprint" if name == "sprint" else "crouch" if "crouch" in name else "walk"


def dir_vec(deg):
    """The travel's unit vector in the model frame for a direction (degrees from his front, + to his right)."""
    a = np.radians(deg)
    return np.array([np.sin(a), 0.0, -np.cos(a)])


def log(*a):
    print(*a, flush=True)


# ---------------------------------------------------------------- the target
SK = Skeleton()
J = len(SK)
I = SK.i
LEG = {s: (I(f"thigh_{s}"), I(f"calf_{s}"), I(f"foot_{s}"), I(f"ball_{s}")) for s in "lr"}
ANKLE_REST = {s: SK.rest_wp[LEG[s][2]].copy() for s in "lr"}
BALL_REST = {s: SK.rest_wp[LEG[s][3]].copy() for s in "lr"}
LEG_LEN = float(np.linalg.norm(SK.rest_wp[I("thigh_l")] - SK.rest_wp[I("calf_l")]) +
                np.linalg.norm(SK.rest_wp[I("calf_l")] - SK.rest_wp[I("foot_l")]))


def yaw_q(a):
    return qaxis(UP, a)


def yaw_of(v):
    """Heading of a horizontal vector, 0 = -Z, + toward -X (to the left, counter-clockwise from above)."""
    return np.arctan2(-v[..., 0], -v[..., 2])


# ---------------------------------------------------------------- retarget one source cycle
def source_facing(src, mp, wr):
    """The source's facing per frame (unit, horizontal): its rest facing (from the ankles to the toes) carried by the
    hips' rotation."""
    rwr, rwp = src.rest_world()
    toes = [src.i(mp[f"ball_{s}"]) for s in "lr"]
    ank = [src.i(mp[f"foot_{s}"]) for s in "lr"]
    face = sum(rwp[t] - rwp[k] for t, k in zip(toes, ank))
    face[1] = 0
    face /= np.linalg.norm(face)
    hips = src.i(mp["pelvis"])
    hf = qrot(wr[:, hips], qrot(qinv(rwr[hips]), face))
    hf[:, 1] = 0
    return face, hf / np.linalg.norm(hf, axis=-1, keepdims=True)


def retarget(src, mp, child_of, a, b, name, direction=None):
    """Frames a..b (b = a full cycle later) of `src` onto our skeleton: (lr (F, J, 4) local rotations, pelvis model
    positions (F, 3) before root-motion removal, cycle displacement (3,), leg scale). The source is turned so that its
    mean facing over the cycle is -Z (soldier4: for every direction of travel; the first pass turned the travel onto
    -Z, which is the same thing for a forward gait); `direction` None: an in-place clip (UAL), turned by its rest."""
    s_lr = src.lr[a:b + 1].copy()
    s_lt = src.root_t[a:b + 1].copy()
    F = s_lr.shape[0]
    u = np.linspace(0, 1, F)
    # make it loop: spread the end's difference from the start over the cycle (rotations; translations but the
    # travelling root's horizontal)
    for k in range(len(src.names)):
        d = qmul(s_lr[0, k], qinv(s_lr[-1, k]))
        s_lr[:, k] = qnorm(qmul(qslerp(np.tile([0, 0, 0, 1.0], (F, 1)), np.tile(d, (F, 1)), u), s_lr[:, k]))
    wr, wp = src.fk(s_lr, s_lt)
    rwr, rwp = src.rest_world()
    face, hf = source_facing(src, mp, wr)
    hips = src.i(mp["pelvis"])
    disp = wp[-1, hips] - wp[0, hips]
    disp[1] = 0
    if direction is None:
        if np.linalg.norm(disp) > 0.05:
            fm = disp / np.linalg.norm(disp)
        else:                                   # in place: the facing of the hips over the cycle
            fm = hf.mean(axis=0)
            fm /= np.linalg.norm(fm)
    Fq = yaw_q(yaw_of(FWD) - yaw_of(face))          # source rest facing -> -Z
    if direction is None:
        G = yaw_q(yaw_of(FWD) - yaw_of(fm))         # source travel (or facing, in place) -> -Z
    else:
        G = yaw_q(yaw_of(dir_vec(direction)) - yaw_of(disp))   # source travel -> the clip's direction exactly
    # leg length scale
    lh = src.i(mp["thigh_l"])
    lk = src.i(mp["calf_l"])
    la = src.i(mp["foot_l"])
    leg_s = np.linalg.norm(rwp[lh] - rwp[lk]) + np.linalg.norm(rwp[lk] - rwp[la])
    k = LEG_LEN / leg_s
    out_wr = np.zeros((F, J, 4))
    for t in range(J):
        nm = SK.names[t]
        p = SK.parent[t]
        if nm in mp:
            sj = src.i(mp[nm])
            if child_of is not None:
                c = child_of[mp[nm]]
                ds = (rwp[src.i(c)] - rwp[sj]) if c is not None else qrot(rwr[sj], src.end[sj])
            else:
                ds = qrot(rwr[sj], [0, 1.0, 0])     # glTF from Blender: a bone's +Y runs along it
            ds = qrot(Fq, ds / np.linalg.norm(ds))
            dt = qrot(SK.rest_wr[t], [0, 1.0, 0])
            ralign = qfromto(dt, ds)
            delta = qmul(qmul(G, wr[:, sj]), qinv(qmul(Fq, rwr[sj])))
            out_wr[:, t] = qnorm(qmul(delta, qmul(ralign, SK.rest_wr[t])))
        else:
            out_wr[:, t] = qmul(out_wr[:, p], SK.r[t]) if p >= 0 else SK.rest_wr[t]
    lr = SK.locals_from_world(out_wr)
    # unmapped joints: their rest local exactly
    for t in range(J):
        if SK.names[t] not in mp:
            lr[:, t] = SK.r[t]
    pel = qrot(G, wp[:, hips] - wp[0, hips] * np.array([1, 0, 1.0])) * k
    return lr, pel, qrot(G, disp) * k, k


def pelvis_local(pos):
    """Model-space pelvis positions (F, 3) -> the pelvis's local translation (in Root's frame)."""
    r0 = I("Root")
    return qrot(qinv(SK.rest_wr[r0]), pos - SK.rest_wp[r0])


def frames_fk(lr, pel):
    lt = np.tile(SK.t[None], (lr.shape[0], 1, 1))
    lt[:, I("pelvis")] = pelvis_local(pel)
    return SK.fk(lr, lt)


def ground_pelvis(lr, pel):
    """Raise or lower the pelvis path so that the standing foot's ankle is at its rest height (5th percentile of the
    lower ankle over the cycle)."""
    _, wp = frames_fk(lr, pel)
    low = np.minimum(wp[:, LEG["l"][2], 1], wp[:, LEG["r"][2], 1])
    pel = pel.copy()
    pel[:, 1] += ANKLE_REST["l"][1] - np.percentile(low, 5)
    return pel


def leg_ik(lr, pel, targets, pole_from_knee=True, foot_w=None):
    """Move each ankle to `targets[s]` (F, 3) by two-bone IK on thigh / calf, keeping the foot's model rotation (or
    setting it to `foot_w[s]`). The legs must reach (see `leg_ik_rocker`). Returns lr."""
    lr = lr.copy()
    wr, wp = frames_fk(lr, pel)
    for s in "lr":
        th, ca, fo, _ = LEG[s]
        a, b, c = wp[:, th], wp[:, ca], wp[:, fo]
        pole = b - 0.5 * (a + c) if pole_from_knee else np.tile(FWD, (len(a), 1))
        bad = np.linalg.norm(pole, axis=-1) < 1e-4
        pole[bad] = FWD
        rr, rm = two_bone_ik(a, b, c, targets[s], pole)
        fw = wr[:, fo].copy() if foot_w is None else foot_w[s]
        th_w = qmul(rr, wr[:, th])
        ca_w = qmul(rr, qmul(rm, wr[:, ca]))
        par = wr[:, SK.parent[th]]
        lr[:, th] = qnorm(qmul(qinv(par), th_w))
        lr[:, ca] = qnorm(qmul(qinv(th_w), ca_w))
        lr[:, fo] = qnorm(qmul(qinv(ca_w), fw))
    return lr


def circ_smooth(x, width):
    """A loop's samples (F, ...) smoothed by a circular box filter `width` samples wide, applied twice."""
    n = x.shape[0]
    w = max(1, int(width))
    for _ in range(2):
        acc = np.zeros_like(x)
        for d in range(-(w // 2), w // 2 + 1):
            acc += np.roll(x, d, axis=0)
        x = acc / (2 * (w // 2) + 1)
    return x


HEEL_FROM_ANKLE = np.array([0.0, -ANKLE_REST["l"][1] + 0.012, 0.045])   # the heel's sole point, rest model frame


# The longest a leg is let reach in a gait, as a share of thigh + shank: the leg straight but for 3 degrees at the knee.
# (The first pass reached 0.985 of the length, which is a knee bent 20 degrees: the floor under every stretched frame.)
REACH_K = 0.99967


def reach_of(knee_deg):
    """A leg's reach (share of thigh + shank) with its knee bent `knee_deg`."""
    l1 = np.linalg.norm(SK.rest_wp[LEG["l"][0]] - SK.rest_wp[LEG["l"][1]])
    l2 = np.linalg.norm(SK.rest_wp[LEG["l"][1]] - SK.rest_wp[LEG["l"][2]])
    return float(np.sqrt(l1 * l1 + l2 * l2 + 2 * l1 * l2 * np.cos(np.radians(knee_deg))) / (l1 + l2))


def leg_ik_rocker(lr, pel, targets, trav, reach_k=REACH_K, wide=False):
    """Stride stretch that keeps the knees a man's (soldier4). Each ankle target the leg cannot reach is first brought
    in by rolling the foot as a walking foot rolls: a trailing foot (its ankle behind the hip along the travel) rises
    onto its ball (heel off, up to 45 degrees), a leading one rocks back on its heel (toes up, up to 25 degrees); only
    what is still out of reach lowers the pelvis, and that drop is smoothed round the loop (no dip in a frame). The
    first pass lowered the pelvis for every stretched frame with the feet held flat: its knees never straightened.
    Returns (lr, pel, info)."""
    lr = lr.copy()
    pel = pel.copy()
    F = lr.shape[0]
    wr, wp = frames_fk(lr, pel)
    # the roll is about his own left-right axis, the pivot chosen by the foot's place along his facing (behind the
    # hip: onto the ball; ahead: back on the heel), whichever way he travels (backwards the rear foot reaches back
    # onto its toes); a sideways gait does not roll its feet (they step across, not over the ball)
    side_axis = np.cross(UP, FWD)
    sideways = abs(trav @ FWD) < 0.5
    new_t = {}
    new_fw = {}
    roll = {}
    drop = np.zeros(F)
    for s in "lr":
        th, ca, fo, ba = LEG[s]
        l1 = np.linalg.norm(SK.rest_wp[th] - SK.rest_wp[ca])
        l2 = np.linalg.norm(SK.rest_wp[ca] - SK.rest_wp[fo])
        reach = (l1 + l2) * reach_k
        tg = targets[s].copy()
        fws = wr[:, fo].copy()
        rl = np.zeros(F)
        for f in range(F):
            hip = wp[f, th]
            if np.linalg.norm(tg[f] - hip) <= reach:
                continue
            if sideways:
                continue
            fq = qmul(wr[f, fo], qinv(SK.rest_wr[fo]))
            behind = (tg[f] - hip) @ FWD < 0
            if behind:      # pivot: the ball, the ankle rises round it
                piv = tg[f] + qrot(fq, SK.rest_wp[ba] - SK.rest_wp[fo])
                sign, lim = 1.0, np.radians(45)
            else:           # pivot: the heel, the toes come up
                piv = tg[f] + qrot(fq, HEEL_FROM_ANKLE)
                sign, lim = -1.0, np.radians(15)
            lo, hi = 0.0, lim
            best = None
            for _ in range(30):
                mid = 0.5 * (lo + hi)
                q = qaxis(side_axis, sign * mid)
                at = piv + qrot(q, tg[f] - piv)
                if np.linalg.norm(at - hip) > reach:
                    lo = mid
                else:
                    hi = mid
                    best = (mid, at, q)
            if best is None:
                q = qaxis(side_axis, sign * lim)
                best = (lim, piv + qrot(q, tg[f] - piv), q)
            rl[f] = np.degrees(best[0]) * sign
            tg[f] = best[1]
            fws[f] = qnorm(qmul(best[2], wr[f, fo]))
        # the roll eased in and out round the loop (a foot rolls over a few frames, not in one)
        rq = circ_smooth(rl[:, None], 5)[:, 0]
        for f in range(F):
            if abs(rq[f] - rl[f]) > 1e-6:
                fq = qmul(wr[f, fo], qinv(SK.rest_wr[fo]))
                hip_side = (targets[s][f] - wp[f, th]) @ FWD < 0
                piv = targets[s][f] + qrot(fq, (SK.rest_wp[ba] - SK.rest_wp[fo]) if hip_side else HEEL_FROM_ANKLE)
                q = qaxis(side_axis, np.radians(rq[f]))
                tg[f] = piv + qrot(q, targets[s][f] - piv)
                fws[f] = qnorm(qmul(q, wr[f, fo]))
        for f in range(F):
            d = tg[f] - wp[f, th]
            hz = np.hypot(d[0], d[2])
            need = -d[1] - np.sqrt(max(reach * reach - hz * hz, 0.0))
            drop[f] = max(drop[f], need)
        new_t[s], new_fw[s], roll[s] = tg, fws, rq
    drop = np.maximum(drop, 0.0)
    if drop.max() > 0:
        # the drop where it is needed (about double support: the pelvis's natural low point), its edges eased:
        # never less than a frame's need, never a constant lowering of the whole cycle (the first pass's bent knees)
        if wide:
            # a sideways shuffle: the drop spread over the cycle (a lower, steadier body, as a man side-steps fast)
            sm = circ_smooth(drop[:, None], max(3, F // 3))[:, 0]
            drop = sm + max(0.0, float(np.max(drop - sm)))
        for _ in range(3):
            drop = np.maximum(drop, circ_smooth(drop[:, None], 5)[:, 0])
    pel[:, 1] -= drop
    lr = leg_ik(lr, pel, new_t, foot_w=new_fw)
    info = dict(heel_rise_max_deg=round(float(max(roll["l"].max(), roll["r"].max())), 1),
                toe_up_max_deg=round(float(-min(roll["l"].min(), roll["r"].min())), 1),
                pelvis_drop_mm=[round(float(drop.min()) * 1000, 1), round(float(drop.max()) * 1000, 1)])
    return lr, pel, info


def resample(lr, pel, n):
    """A loop of F frames (the last = the first) to n frames at even phase (the n-th would be the first)."""
    F = lr.shape[0]
    out_r = np.zeros((n, J, 4))
    out_p = np.zeros((n, 3))
    for i in range(n):
        x = i * (F - 1) / n
        a = int(np.floor(x))
        u = x - a
        b = min(a + 1, F - 1)
        out_r[i] = qslerp(lr[a], lr[b], np.full(J, u))
        out_p[i] = pel[a] * (1 - u) + pel[b] * u
    return out_r, out_p


def contacts(lr, pel, v, fps, trav=FWD):
    """Per frame and foot: planted (ball low and slow in the world, the root moving at v along `trav`). `lr` is a loop
    whose last frame repeats the first; runs shorter than 3 frames (on or off) are removed, around the loop."""
    _, wp = frames_fk(lr, pel)
    m = lr.shape[0] - 1
    t = np.arange(m) / fps
    out = np.zeros((m + 1, 2), dtype=bool)
    for k, s in enumerate("lr"):
        ball = wp[:m, LEG[s][3]] + np.outer(t * v, trav)
        ank = wp[:m, LEG[s][2]]
        wrapd = trav * v * m / fps
        nxt = np.concatenate([ball[1:], ball[:1] + wrapd])
        prv = np.concatenate([ball[-1:] - wrapd, ball[:-1]])
        vel = (nxt - prv) * fps / 2
        hs = np.hypot(vel[:, 0], vel[:, 2])
        low = (wp[:m, LEG[s][3], 1] < BALL_REST[s][1] + 0.03) | (ank[:, 1] < ANKLE_REST[s][1] + 0.03)
        c = low & (hs < 0.2 + 0.25 * v)
        for val in (True, False):           # drop short runs of `val`
            i = 0
            while i < m:
                if c[i] == val and c[i - 1] != val:
                    j = i
                    while c[j % m] == val and j - i < m:
                        j += 1
                    if j - i < 2:
                        for q in range(i, j):
                            c[q % m] = not val
                    i = j
                else:
                    i += 1
        out[:m, k] = c
        out[m, k] = c[0]
    return out


def strikes(src, mp, foot="l"):
    """Frames where the source's foot is set down (the ankle slows below 0.4 m/s near the ground)."""
    wr, wp = src.fk()
    a = wp[:, src.i(mp[f"foot_{foot}"])]
    v = np.linalg.norm(np.diff(a, axis=0), axis=-1) * src.fps
    v = np.append(v, v[-1])
    low = a[:, 1] < np.percentile(a[:, 1], 30) + 0.03
    st = low & (v < 0.4)
    return [i for i in range(1, len(st)) if st[i] and not st[i - 1]], wp, wr


def choose_cycle(src, mp, name, direction=0):
    """Among the left-strike cycles of the source travelling within 25 degrees of `direction` (degrees from its own
    facing, + to its right), the straight, steady one whose end best matches its start (speed in the top 40 %)."""
    hs, wp, wr = strikes(src, mp)
    hips = src.i(mp["pelvis"])
    _, hf = source_facing(src, mp, wr)
    cyc = []
    durs = np.diff(hs)
    med = np.median(durs) if len(durs) else 0
    for a, b in zip(hs[:-1], hs[1:]):
        if not (0.8 * med <= b - a <= 1.25 * med):
            continue
        path = wp[a:b + 1, hips][:, [0, 2]]
        seg = np.linalg.norm(np.diff(path, axis=0), axis=-1).sum()
        dis = np.linalg.norm(path[-1] - path[0])
        if seg < 1e-6 or dis / seg < 0.95:
            continue
        d3 = np.array([path[-1][0] - path[0][0], 0.0, path[-1][1] - path[0][1]])
        f = hf[a:b + 1].mean(axis=0)
        f /= np.linalg.norm(f)
        right = np.cross(f, UP)               # his right (facing x up)
        ang = np.degrees(np.arctan2(d3 @ right, d3 @ f))
        if abs((ang - direction + 180) % 360 - 180) > 12:
            continue
        err = float(np.mean(qangle(src.lr[a], src.lr[b])))
        speed = dis / ((b - a) / src.fps)
        cyc.append((a, b, err, speed, ang))
    if not cyc:
        raise SystemExit(f"{name}: no clean cycle")
    sp = np.array([c[3] for c in cyc])
    good = [c for c in cyc if c[3] >= np.percentile(sp, 60)]
    best = min(good, key=lambda c: c[2])
    log(f"  {name}: {len(hs)} strikes, {len(cyc)} cycles toward {direction:+.0f} deg, median {med / src.fps:.3f} s; "
        f"chosen frames {best[0] + src.first}-{best[1] + src.first} ({best[4]:+.0f} deg) loop error "
        f"{np.degrees(best[2]):.2f} deg, {best[3]:.2f} m/s")
    return best


def limit_sway(pel, trav, tier):
    """The pelvis's rise and fall and its sway across the travel kept within the survey's peak-to-peak (each scaled
    about its mean only if larger)."""
    pel = pel.copy()
    up_pp, side_pp = PELVIS_PP[tier]
    side = np.cross(UP, trav)
    side /= np.linalg.norm(side)
    for axis, lim in ((UP, up_pp), (side, side_pp)):
        c = pel @ axis
        pp = c.max() - c.min()
        if pp > lim:
            m = c.mean()
            pel += np.outer((m + (c - m) * lim / pp) - c, axis)
    return pel


def pendulum_pelvis(pel, targets, con, knee_deg, flat=False):
    """The walking pelvis carried by the stance leg as by an inverted pendulum (soldier4): in each frame with a foot
    down, the pelvis as high as the planted legs allow with their knees at `knee_deg` (a walking man's stance knee:
    Perry's mid-stance 5-15 degrees), eased round the loop. The source's slow walk carried its pelvis lower (its knees
    at 20 degrees in mid-stance); stretched to quick time that read as a crouched shuffle. Returns (pel, info)."""
    pel = pel.copy()
    F = pel.shape[0]
    th = {s: SK.rest_wp[LEG[s][0]] - SK.rest_wp[I("pelvis")] for s in "lr"}
    l1 = np.linalg.norm(SK.rest_wp[LEG["l"][0]] - SK.rest_wp[LEG["l"][1]])
    l2 = np.linalg.norm(SK.rest_wp[LEG["l"][1]] - SK.rest_wp[LEG["l"][2]])
    k = np.radians(knee_deg)
    lk = np.sqrt(l1 * l1 + l2 * l2 + 2 * l1 * l2 * np.cos(k))
    want = np.full(F, np.nan)
    m = min(F, con.shape[0])
    for f in range(m):
        hs = []
        for i, s in enumerate("lr"):
            if not con[f, i]:
                continue
            hip = pel[f] + th[s]
            d = targets[s][f] - hip
            hz = np.hypot(d[0], d[2])
            if hz < lk:
                hs.append(targets[s][f][1] + np.sqrt(lk * lk - hz * hz) - th[s][1])
        if hs:
            want[f] = min(hs)
    ok = ~np.isnan(want)
    if ok.sum() < 3:
        return pel, dict(applied=False)
    idx = np.arange(F)
    want = np.interp(idx, idx[ok], want[ok], period=F)
    want = circ_smooth(want[:, None], 5)[:, 0]
    before = pel[:, 1].copy()
    if flat:            # one lift for the whole cycle (an in-place, keyed clip: its own rise and fall kept)
        want = before + float(np.median(want - before))
    pel[:, 1] = want
    return pel, dict(raised_mm=[round(float((want - before).min()) * 1000, 1),
                                round(float((want - before).max()) * 1000, 1)])


def gait(g):
    trav = dir_vec(g["dir"])
    if g["src"] == "bvh":
        cuts = {r["STYLE_NAME"]: r for r in csv.DictReader(open(os.path.join(SRC, "100style", "Frame_Cuts.csv")))}
        r = cuts["Neutral"]
        a0, b0 = int(r[g["cut"] + "_START"]), int(r[g["cut"] + "_STOP"])
        fname = f"100style/Neutral_{g['cut']}.bvh"
        src = read_bvh(os.path.join(SRC, fname), a0, b0)
        mp, child = MAP_BVH, CHILD_BVH
        a, b, err, sp, _ang = choose_cycle(src, mp, g["name"], g["dir"])
        source = f"{fname} frames {a + src.first}-{b + src.first} (100STYLE, CC BY 4.0)"
        lr, pel, disp, k = retarget(src, mp, child, a, b, g["name"], g["dir"])
    else:
        src = read_gltf_clip(os.path.join(SRC, g["file"]), g["clip"])
        mp, child = MAP_UAL, None
        a, b = 0, src.lr.shape[0] - 1
        source = f"{g['file']} clip {g['clip']} (Quaternius UAL, CC0)"
        lr, pel, disp, k = retarget(src, mp, child, a, b, g["name"], None)
    Ts = (b - a) / src.fps
    F = lr.shape[0]
    dist = float(np.linalg.norm(disp))
    v_src = dist / Ts
    pel_rm = pel.copy()
    u = np.linspace(0, 1, F)
    pel_rm -= np.outer(u, disp)                              # root motion out
    pel_rm = ground_pelvis(lr, pel_rm)
    info = dict(source=source, src_cycle_s=round(Ts, 4), leg_scale=round(k, 4), direction_deg=g["dir"])
    _, wp = frames_fk(lr, pel_rm)
    if dist < 0.05:
        # in place (UAL): the stance foot's backward speed is the clip's speed
        vz = []
        for s in "lr":
            z = wp[:, LEG[s][3], 2]
            vzs = np.gradient(z) * src.fps
            low = wp[:, LEG[s][3], 1] < BALL_REST[s][1] + 0.03
            vz += list(vzs[low & (vzs > 0)])
        v_src = float(np.median(vz)) if vz else 1.0
        dist = v_src * Ts
    con_src = contacts(lr, pel_rm, v_src, src.fps, trav)
    if g["src"] == "ual":
        # an in-place keyed loop starts anywhere: begin it at the left foot's strike, as the captures do, so that
        # every clip shares one phase (the first pass blended run into sprint with the feet half a step apart)
        m = F - 1
        on = [f for f in range(m) if con_src[f, 0] and not con_src[f - 1, 0]]
        if on:
            idx = np.append((np.arange(m) + on[0]) % m, on[0])
            lr, pel_rm, con_src = lr[idx], pel_rm[idx], con_src[idx]
            _, wp = frames_fk(lr, pel_rm)
            info["rolled_to_left_strike"] = int(on[0])
    T = g["T"]
    s_warp = g["v"] * T / dist
    info.update(src_speed=round(v_src, 3), src_steps_min=round(120 / Ts, 1), stride_scale=round(s_warp, 3),
                steps_min=round(120 / T, 1))
    # stride warp: each ankle's offset from the pelvis along the travel scaled about its own mean over the cycle
    # (the first pass scaled about the pelvis: a sideways gait would have widened its stance too)
    tg = {}
    for s in "lr":
        an = wp[:, LEG[s][2]].copy()
        rel = an - wp[:, I("pelvis")]
        along = rel @ trav
        m = along.mean()
        an += np.outer((m + (along - m) * s_warp) - along, trav)
        if "narrow" in g:
            px = wp[:, I("pelvis"), 0]
            an[:, 0] = px + (an[:, 0] - px) * g["narrow"]
        tg[s] = an
    pel_rm = limit_sway(pel_rm, trav, tier_of(g["name"]))
    if "stance_knee" in g:
        pel_rm, pend = pendulum_pelvis(pel_rm, tg, con_src, g["stance_knee"], g.get("flat_pendulum", False))
        info.update(pendulum=pend)
    lr, pel_rm, rk = leg_ik_rocker(lr, pel_rm, tg, trav, reach_of(g.get("knee_min", 3)),
                                   wide=g.get("wide_drop", False))
    info.update(rocker=rk)
    n = int(round(T * OUT_FPS))
    lr, pel_rm = resample(lr, pel_rm, n)
    T = n / OUT_FPS
    v = g["v"]
    idx = np.floor(np.arange(n) * (F - 1) / n + 0.5).astype(int) % (F - 1)
    con = con_src[idx]
    info.update(frames=n, cycle_s=round(T, 4), speed=v, contact_share=[round(float(con[:, 0].mean()), 3),
                                                                       round(float(con[:, 1].mean()), 3)])
    info.update(gait_stats(lr, pel_rm, con, trav, v, T))
    log(f"  {g['name']}: {json.dumps(info)}")
    return dict(name=g["name"], loop=True, speed=v, lr=lr, pel=pel_rm, con=con, weapon=None, info=info)


def knee_flex(wp, s):
    th, ca, fo, _ = LEG[s]
    u = wp[:, ca] - wp[:, th]
    w = wp[:, fo] - wp[:, ca]
    u /= np.linalg.norm(u, axis=-1, keepdims=True)
    w /= np.linalg.norm(w, axis=-1, keepdims=True)
    return np.degrees(np.arccos(np.clip((u * w).sum(-1), -1, 1)))


def gait_stats(lr, pel, con, trav, v, T):
    """The clip's knee at heel strike (the ankle's most forward point along the travel, relative to the pelvis), at
    mid-stance (a planted ankle under the hip) and its swing's peak; the pelvis's rise and fall and sway (mm)."""
    _, wp = frames_fk(lr, pel)
    n = lr.shape[0]
    hs, ms, sw = [], [], []
    for k, s in enumerate("lr"):
        kf = knee_flex(wp, s)
        along = (wp[:, LEG[s][2]] - wp[:, I("pelvis")]) @ trav
        for f in range(n):
            a, b, c = along[f - 1], along[f], along[(f + 1) % n]
            if b >= a and b > c:
                hs.append(kf[f])
            if con[f, k] and a > 0 >= b:
                ms.append(kf[f])
        sw.append(kf.max())
    side = np.cross(UP, trav)
    p = pel
    return dict(knee_heel_strike_deg=round(float(np.mean(hs)), 1) if hs else None,
                knee_mid_stance_deg=round(float(np.mean(ms)), 1) if ms else None,
                knee_swing_peak_deg=round(float(np.max(sw)), 1),
                pelvis_rise_fall_mm=round(float(np.ptp(p[:, 1])) * 1000, 1),
                pelvis_sway_mm=round(float(np.ptp(p @ side)) * 1000, 1))


# ---------------------------------------------------------------- the rifleman's poses
def fig_q(rx, ry, rz, order="xyz"):
    """The tables' rotation (degrees about his right, forward, up; X first) as a model-frame quaternion. soldier4:
    order "zxy" turns about the vertical first (a leg's twist about its own length), then X, then Y."""
    d = np.pi / 180
    X, Y, Z = qaxis([1.0, 0, 0], rx * d), qaxis([0, 0, -1.0], ry * d), qaxis([0, 1.0, 0], rz * d)
    if order == "zxy":
        return qmul(Y, qmul(X, Z))
    return qmul(Z, qmul(Y, X))


def table_locals(*tables):
    """Rest locals with each table's figure-axis rotations applied about each bone (carried by its parent)."""
    lr = SK.r.copy()
    for tb in tables:
        for nm, rot in tb.items():
            t = I(nm)
            W = SK.rest_wr[t]
            lr[t] = qnorm(qmul(lr[t], qmul(qinv(W), qmul(fig_q(*rot), W))))
    return lr


def weapon_frame(pitch, yaw, cant):
    """The weapon's frame rotation: its -Z along a bore pitched / turned (degrees), canted about the bore."""
    d = np.pi / 180
    return qmul(qaxis(UP, yaw * d), qmul(qaxis([1.0, 0, 0], pitch * d), qaxis([0, 0, -1.0], cant * d)))


def pocket_point(wr, wp):
    """The shoulder pocket in a posed skeleton (carried by the right clavicle)."""
    c = I("clavicle_r")
    off_rest = SK.rest_wp[I("upperarm_r")] + np.array(P.POCKET_FROM_SHOULDER) - SK.rest_wp[c]
    return wp[c] + qrot(wr[c], qrot(qinv(SK.rest_wr[c]), off_rest))


def pose_fk(lr, pel=None):
    lt = SK.t.copy()
    if pel is not None:
        lt[I("pelvis")] = pelvis_local(pel)
    wr, wp = SK.fk(lr[None], lt[None])
    return wr[0], wp[0]


def sight_eye(wr, wp):
    """The right eye (the one behind the sights): the eye bone is the midpoint of the eyeballs; the right eyeball is
    half the interpupillary distance (62 mm, MakeHuman's eyes) along the eye bone's +X (his right)."""
    return wp[I("eye")] + qrot(wr[I("eye")], [P.RIGHT_EYE_X, 0, 0])


def place_weapon(kind, opt, wr, wp):
    """(rotation, origin) of the weapon's frame in the model frame for a posed skeleton."""
    if kind == "eye":
        eye = sight_eye(wr, wp)
        q = weapon_frame(0, 0, 0)
        return q, eye + FWD * P.M16A1["eye_relief"]
    if kind == "pocket":
        q = weapon_frame(opt["pitch"], opt["yaw"], opt["cant"])
        butt = pocket_point(wr, wp) - UP * opt.get("drop", 0.0)
        return q, butt - qrot(q, P.M16A1["butt"])
    q = weapon_frame(opt["pitch"], opt["yaw"], opt["cant"])
    return q, np.array(opt["at"])


class Mesh:
    """The near body's and the helmet's vertices with their skin, for the aimed torsos' checks (stock against the
    cheek, the brim against the sight line)."""
    def __init__(self):
        g = SK.glb
        sk = g.json["skins"][0]
        self.ibm = g.accessor(sk["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.parts = {}
        for nm in ("lod0_body", "lod0_helmet"):
            m = g.json["meshes"][g.nodes[g.node(nm)]["mesh"]]
            vs, js, ws = [], [], []
            for p in m["primitives"]:
                if nm == "lod0_helmet" and g.json["materials"][p["material"]]["name"] not in ("mitchell_cover",
                                                                                              "helmet_liner"):
                    continue
                vs.append(g.accessor(p["attributes"]["POSITION"]))
                js.append(g.accessor(p["attributes"]["JOINTS_0"]))
                ws.append(g.accessor(p["attributes"]["WEIGHTS_0"]))
            self.parts[nm] = (np.concatenate(vs).astype(np.float64), np.concatenate(js).astype(int),
                              np.concatenate(ws).astype(np.float64))
        # keep the head's neighbourhood of the body only (face, neck)
        v, j, w = self.parts["lod0_body"]
        dom = j[np.arange(len(j)), np.argmax(w, axis=1)]
        keep = np.isin(dom, [SK.i("head"), SK.i("neck_01")]) & (v[:, 1] > 1.45)
        self.parts["lod0_body"] = (v[keep], j[keep], w[keep])

    def skin(self, nm, wr, wp):
        v, j, w = self.parts[nm]
        M = np.zeros((J, 4, 4))
        for k in range(J):
            R = np.eye(4)
            x, y, z, ww = wr[k]
            R[:3, :3] = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * ww), 2 * (x * z + y * ww)],
                         [2 * (x * y + z * ww), 1 - 2 * (x * x + z * z), 2 * (y * z - x * ww)],
                         [2 * (x * z - y * ww), 2 * (y * z + x * ww), 1 - 2 * (x * x + y * y)]]
            R[:3, 3] = wp[k]
            M[k] = R @ self.ibm[k]
        vh = np.concatenate([v, np.ones((len(v), 1))], axis=1)
        out = np.zeros((len(v), 3))
        for c in range(4):
            out += w[:, c:c + 1] * np.einsum("nij,nj->ni", M[j[:, c]], vh)[:, :3]
        return out


def stock_and_brim(mesh, wr, wp, q, o):
    """Depth of the stock inside the face (m, > 0 = inside) and the brim's clearance above the sight line (deg)."""
    face = mesh.skin("lod0_body", wr, wp)
    loc = qrot(qinv(q), face - o)          # the face in the weapon's frame
    # the stock (M16A1: the buffer tube on the bore line 66 mm under the sight line, the comb about 26 mm above it):
    # its comb at y -0.040 from z 0.06 to the butt at 0.35, 40 mm wide; the face is measured against the front part
    # (z 0.06-0.25: the cheek's weld), the rest of the stock is in the shoulder
    inz = (loc[:, 2] > 0.06) & (loc[:, 2] < 0.25)
    comb = -0.040 - (loc[:, 2] - 0.06) / 0.29 * 0.010
    inside = inz & (np.abs(loc[:, 0]) < 0.020) & (loc[:, 1] < comb) & (loc[:, 1] > -0.16)
    depth = float((comb - loc[:, 1])[inside].max()) if inside.any() else -float(
        np.min(np.where(inz & (np.abs(loc[:, 0]) < 0.020), loc[:, 1] - comb, 1.0)))
    helm = mesh.skin("lod0_helmet", wr, wp)
    eye = sight_eye(wr, wp)
    h = qrot(qinv(q), helm - eye)          # weapon-frame axes from the eye: -Z forward along the sight line
    ahead = h[:, 2] < -0.03
    lat = np.abs(h[:, 0]) < 0.25 * -h[:, 2]            # within 14 degrees of the sight line, left or right
    sel = ahead & lat
    ang = np.degrees(np.arctan2(h[sel, 1], -h[sel, 2])) if sel.any() else np.array([90.0])
    return depth, float(ang.min())


def head_attitude(wr):
    """The head's pitch (+ up) and roll (+ top to his right) in degrees, from its rest attitude."""
    k = I("head")
    dq = qmul(wr[k], qinv(SK.rest_wr[k]))
    f = qrot(dq, FWD)
    u = qrot(dq, UP)
    pitch = np.degrees(np.arcsin(np.clip(f[1], -1, 1)))
    right = np.cross(f, UP)
    right /= max(np.linalg.norm(right), 1e-9)
    roll = np.degrees(np.arctan2(u @ right, u @ np.cross(right, f)))
    return pitch, roll


def trunk_attitude(wp):
    """The trunk (pelvis to neck) forward of the vertical and toward his right, degrees."""
    t = wp[I("neck_01")] - wp[I("pelvis")]
    return np.degrees(np.arctan2(-t[2], t[1])), np.degrees(np.arctan2(t[0], t[1]))


def two_bone_mid(a, t, l1, l2, pole):
    d = t - a
    dist = np.clip(np.linalg.norm(d), abs(l1 - l2) + 1e-4, l1 + l2 - 1e-4)
    u = d / max(np.linalg.norm(d), 1e-9)
    w = pole - u * (pole @ u)
    if np.linalg.norm(w) < 1e-6:
        w = UP - u * (UP @ u)
    w /= np.linalg.norm(w)
    ca = np.clip((l1 * l1 + dist * dist - l2 * l2) / (2 * l1 * dist), -1, 1)
    return a + (u * ca + w * np.sqrt(max(0.0, 1 - ca * ca))) * l1


def elbows(wr, wp, q, o, prone=0.0):
    """Where the arms' inverse kinematics will put the elbows (an approximation of pose.rs's: shoulder to the palm's
    point on the rifle, the forearm and hand as one bone, the same elbow directions): (left, right)."""
    out = []
    tt = qmul(wr[I("spine_03")], qinv(SK.rest_wr[I("spine_03")]))
    pts = [o + qrot(q, np.array(P.M16A1["fore"]) + np.array(P.SUPPORT)),
           o + qrot(q, np.array(P.M16A1["grip"]) + np.array([0.014, 0, 0]))]
    for sd, s in enumerate("lr"):
        sh = wp[I(f"upperarm_{s}")]
        l1 = np.linalg.norm(SK.rest_wp[I(f"lowerarm_{s}")] - SK.rest_wp[I(f"upperarm_{s}")])
        l2 = np.linalg.norm(SK.rest_wp[I(f"hand_{s}")] - SK.rest_wp[I(f"lowerarm_{s}")]) + 0.075
        pole = qrot(tt, np.array(P.ELBOW_POLE["stand"][s])) * (1 - prone) + np.array(P.ELBOW_POLE["prone"][s]) * prone
        out.append(two_bone_mid(sh, pts[sd], l1, l2, pole))
    return out


def place_kneel(lr, tab):
    """The kneeling legs set on the ground: the pelvis moved so that the lower kneeling knee rests on the ground (its
    joint KNEE_H up); each kneeling foot (`kneel_sides`, default the right) turned about its ankle until its ball
    touches the ground (toes tucked under); the other foot put flat on the ground by the leg's IK where the table left
    it, turned `left_foot_yaw` degrees (+ to his left)."""
    sides = tab.get("kneel_sides", "r")
    pel = SK.rest_wp[I("pelvis")].copy()
    wr, wp = pose_fk(lr, pel)
    pel[1] += P.KNEE_H - min(wp[I(f"calf_{s}")][1] for s in sides)
    wr, wp = pose_fk(lr, pel)
    if "l" not in sides:
        th, ca, fo, ba = LEG["l"]
        tgt = wp[fo].copy()
        tgt[1] = ANKLE_REST["l"][1]
        flat = qmul(qaxis(UP, np.radians(tab.get("left_foot_yaw", 0.0))), SK.rest_wr[fo])
        lr = leg_ik(lr[None], pel[None], {"l": tgt[None], "r": wp[LEG["r"][2]][None]},
                    foot_w={"l": flat[None], "r": wr[LEG["r"][2]][None]})[0]
        wr, wp = pose_fk(lr, pel)
    for s in sides:
        fr = I(f"foot_{s}")
        for _ in range(60):
            h = wp[I(f"ball_{s}")][1] - BALL_REST[s][1]
            if abs(h) < 1e-4:
                break
            lr[fr] = qnorm(qmul(lr[fr], qaxis([1.0, 0, 0], np.radians(-6.0 * h / 0.1))))
            wr, wp = pose_fk(lr, pel)
    return lr, pel


def build_pose(name, tab, torso):
    """A pose's locals and pelvis from its tables: the legs (its own or another's: `legs_of`), the torso, the fingers,
    and its placement on the ground (`lie`: prone; `kneel`: on the right knee; else the standing foot's ankle)."""
    legs = tab.get("legs") or P.RIFLEMAN.get(tab.get("legs_of", ""), {}).get("legs", {})
    lr = table_locals(legs, torso)
    lr = fingers(lr, P.GRIP_R, "r")
    lr = fingers(lr, P.GRIP_L, "l")
    pel = SK.rest_wp[I("pelvis")].copy()
    place = tab.get("place") or P.RIFLEMAN.get(tab.get("legs_of", ""), {}).get("place")
    if place == "lie":
        wr, wp = pose_fk(lr)
        names = ["pelvis", "spine_01", "spine_02", "spine_03", "thigh_l", "thigh_r"]
        low = min(wp[I(n), 1] for n in names)
        pel[1] += tab.get("lie", 0.13) - low
    elif place == "kneel":
        lr, pel = place_kneel(lr, P.RIFLEMAN.get(tab.get("legs_of", name), tab))
    elif legs:
        pel = ground_pelvis(lr[None], pel[None])[0]
    wr, wp = pose_fk(lr, pel)
    return lr, pel, wr, wp


def pose_metrics(name, wr, wp, q, o, prone=0.0):
    pitch, roll = head_attitude(wr)
    tf, ts = trunk_attitude(wp)
    el = elbows(wr, wp, q, o, prone)
    bore_l = qrot(qinv(q), el[0] - o)
    sh = wp[I("upperarm_r")] - wp[I("upperarm_l")]
    return dict(eye_m=round(float(wp[I("eye")][1]), 3), head_pitch=round(float(pitch), 1),
                head_roll=round(float(roll), 1), trunk_fwd=round(float(tf), 1), trunk_side=round(float(ts), 1),
                shoulders_deg=round(float(np.degrees(np.arctan2(sh[2], sh[0]))), 1),
                right_shoulder_up_mm=round(float(sh[1]) * 1000, 0),
                left_elbow_off_bore_mm=round(float(bore_l[0]) * 1000, 0),
                elbows_up_mm=[round(float(el[0][1]) * 1000, 0), round(float(el[1][1]) * 1000, 0)])


def solve_aim(name, tab, mesh):
    """Turn the aimed torso until the butt sits in the shoulder pocket (the rifle on the sight line through the eye),
    keeping the brim above the sight line and the stock out of the cheek; coordinate descent on bounded angles.
    soldier4: and the rifleman's position as the manual sets it (FM 23-9, 1989, ch. 3; findings soldier4 part 1):
    the trunk upright (no hunch; `trunk`: the most forward lean, degrees), the head little canted (`roll`), the
    shoulders level, the eye at the controller's height (`eye`), prone the elbows on the ground."""
    base = dict(tab["torso"])
    keys = [(k, ax, lo, hi) for k, axes in tab["solve"].items() for (ax, lo, hi) in axes]
    prone = 1.0 if (tab.get("place") == "lie") else 0.0
    lim = tab.get("limits", {})

    def cost(tb):
        lr, pel, wr, wp = build_pose(name, tab, tb)
        q, o = place_weapon("eye", {}, wr, wp)
        butt = o + qrot(q, P.M16A1["butt"])
        e = np.linalg.norm(butt - pocket_point(wr, wp))
        reg = sum((np.array(tb[k]) - np.array(base.get(k, (0, 0, 0)))) @ (np.array(tb[k]) - np.array(base.get(k, (0, 0, 0)))) for k in tb) * 1e-6
        pitch, roll = head_attitude(wr)
        tf, ts = trunk_attitude(wp)
        depth, brim = stock_and_brim(mesh, wr, wp, q, o)
        c = (e * e + reg + 1e-5 * max(0, abs(pitch) - lim.get("pitch", 15)) ** 2 + 4 * max(0.0, depth - 0.004) ** 2
             + 2e-4 * max(0.0, 2.0 - brim) ** 2)
        c += 2e-5 * max(0.0, tf - lim.get("trunk", 90)) ** 2 + 2e-5 * max(0.0, abs(ts) - lim.get("side", 90)) ** 2
        c += 2e-5 * max(0.0, abs(roll) - lim.get("roll", 90)) ** 2
        if "eye" in tab:
            c += 0.5 * (wp[I("eye")][1] - tab["eye"]) ** 2
        if prone:
            el = elbows(wr, wp, q, o, prone)
            c += 2.0 * sum(max(0.0, x[1] - 0.075) ** 2 + max(0.0, 0.04 - x[1]) ** 2 for x in el)
            sh = wp[I("upperarm_r")][1] - wp[I("upperarm_l")][1]
            c += 0.2 * max(0.0, abs(sh) - 0.03) ** 2
        return c, e
    tb = {k: list(v) for k, v in base.items()}
    for k, *_ in keys:
        tb.setdefault(k, [0, 0, 0])
        base.setdefault(k, (0, 0, 0))
    best, err = cost(tb)
    step = 4.0
    while step > 0.05:
        moved = False
        for k, ax, lo, hi in keys:
            for sg in (1, -1):
                t2 = {kk: list(vv) for kk, vv in tb.items()}
                t2[k][ax] += sg * step
                if not lo <= t2[k][ax] - base[k][ax] <= hi:
                    continue
                c, e = cost(t2)
                if c < best:
                    best, err, tb, moved = c, e, t2, True
        if not moved:
            step /= 2
    tb = {k: tuple(round(x, 2) for x in v) for k, v in tb.items()}
    lr, pel, wr, wp = build_pose(name, tab, tb)
    q, o = place_weapon("eye", {}, wr, wp)
    depth, brim = stock_and_brim(mesh, wr, wp, q, o)
    met = pose_metrics(name, wr, wp, q, o, prone)
    log(f"  {name}: butt to pocket {err * 1000:.1f} mm; stock in the face {depth * 1000:.1f} mm; "
        f"brim {brim:.1f} deg above the sight line; {met}; torso {tb}")
    return tb, dict(butt_to_pocket_mm=round(err * 1000, 1), stock_in_face_mm=round(depth * 1000, 1),
                    brim_above_sight_deg=round(brim, 1), **met)


def fingers(lr, grip, side):
    for f in ("index", "middle", "ring", "pinky"):
        for n, a in enumerate(grip[f]):
            t = I(f"{f}_0{n + 1}_{side}")
            ax = [1.0, 0, 0] if np.isscalar(a) else None
            if ax is not None:
                lr[t] = qnorm(qmul(lr[t], qaxis(ax, np.radians(a))))
            else:
                lr[t] = qnorm(qmul(lr[t], fig_local(a)))
    for n, a in enumerate(grip["thumb"]):
        t = I(f"thumb_0{n + 1}_{side}")
        if np.isscalar(a):
            lr[t] = qnorm(qmul(lr[t], qaxis([1.0, 0, 0], np.radians(a))))
        else:
            lr[t] = qnorm(qmul(lr[t], fig_local(a)))
    return lr


def fig_local(a):
    """A finger joint's rotation about its own axes (degrees: X curl, Y twist along the bone, Z spread)."""
    d = np.pi / 180
    return qmul(qaxis([0, 0, 1.0], a[2] * d), qmul(qaxis([0, 1.0, 0], a[1] * d), qaxis([1.0, 0, 0], a[0] * d)))


POSE_ONLY = None


def pose_clips():
    mesh = Mesh()
    out = []
    checks = {}
    for name, tab in P.RIFLEMAN.items():
        if POSE_ONLY and name not in POSE_ONLY:
            continue
        torso = tab.get("torso", {})
        if tab.get("solve"):
            torso, checks[name] = solve_aim(name, tab, mesh)
        lr, pel, wr, wp = build_pose(name, tab, torso)
        weapon = None
        if "weapon" in tab:
            kind, opt = tab["weapon"]
            q, o = place_weapon(kind, opt, wr, wp)
            c = I("spine_03")
            weapon = (qnorm(qmul(qinv(wr[c]), q)), qrot(qinv(wr[c]), o - wp[c]), 1 if kind == "eye" else 0)
            if kind != "eye":
                depth, brim = stock_and_brim(mesh, wr, wp, q, o)
                checks[name] = dict(stock_in_face_mm=round(depth * 1000, 1),
                                    **pose_metrics(name, wr, wp, q, o, 1.0 if tab.get("place") == "lie" else 0.0))
        out.append(dict(name=name, loop=False, speed=0.0, lr=lr[None], pel=pel[None], con=np.ones((1, 2), bool),
                        weapon=weapon, info=dict(source="poses.py RIFLEMAN (ours)", **checks.get(name, {}))))
        log(f"  pose {name}: pelvis {np.round(pel, 3).tolist()} eye {np.round(wp[I('eye')], 3).tolist()} "
            f"{checks.get(name, {})}")
    return out


# ---------------------------------------------------------------- the files
def write_skel(path):
    """soldier.skel: see native/crates/ngc-soldier/src/skelfile.rs."""
    b = bytearray(b"NGCSKEL1")
    b += struct.pack("<I", J)
    for k in range(J):
        nm = SK.names[k].encode()
        b += struct.pack("<B", len(nm)) + nm
        b += struct.pack("<h", SK.parent[k])
        b += struct.pack("<3f", *SK.t[k]) + struct.pack("<4f", *SK.r[k])
    # the tiers' joint sets (skeleton.json), as indices
    tiers = json.load(open(os.path.join(ASSETS, "skeleton.json")))["tiers"]
    for t in ("mid", "far"):
        ids = [I(n) for n in tiers[t]["bones"]]
        b += struct.pack("<B", len(ids)) + bytes(ids)
    # the weapon's anchors (M16A1) and the shoulder pocket
    for key in ("grip", "fore", "butt", "muzzle", "cheek"):
        b += struct.pack("<3f", *P.M16A1[key])
    b += struct.pack("<3f", P.M16A1["eye_relief"], P.M16A1["length"], P.RIGHT_EYE_X)
    b += struct.pack("<3f", *P.POCKET_FROM_SHOULDER)
    for side in ("l", "r"):
        for k in ("stand", "prone"):
            b += struct.pack("<3f", *P.ELBOW_POLE[k][side])
    open(path, "wb").write(bytes(b))
    return bytes(b)


def write_clips(path, clips):
    """soldier.clips: see native/crates/ngc-soldier/src/skelfile.rs."""
    b = bytearray(b"NGCCLIP1")
    b += struct.pack("<II", len(clips), J)
    for c in clips:
        nm = c["name"].encode()
        n = c["lr"].shape[0]
        b += struct.pack("<B", len(nm)) + nm
        flags = (1 if c["loop"] else 0) | (2 if c["weapon"] is not None else 0) | (
            4 if c["weapon"] is not None and c["weapon"][2] else 0)
        b += struct.pack("<BIff", flags, n, OUT_FPS, c["speed"])
        if c["weapon"] is not None:
            b += struct.pack("<4f", *c["weapon"][0]) + struct.pack("<3f", *c["weapon"][1])
        lr = c["lr"].copy()
        # one hemisphere per joint along time (w >= 0 for the first frame, then the nearer sign)
        for f in range(n):
            for k in range(J):
                ref = lr[f - 1, k] if f else np.array([0, 0, 0, 1.0])
                if np.dot(lr[f, k], ref) < 0:
                    lr[f, k] = -lr[f, k]
        b += lr.astype("<f4").tobytes()
        b += pelvis_local(c["pel"]).astype("<f4").tobytes()
        con = (c["con"][:, 0].astype(np.uint8) | (c["con"][:, 1].astype(np.uint8) << 1))
        b += con.astype(np.uint8).tobytes()
    open(path, "wb").write(bytes(b))
    return bytes(b)


def preview(clips, path, extra=None):
    """A copy of the GLB with the clips as glTF animations (for renders: render_pose.py)."""
    from gltfio import write_with_animations
    anims = []
    for c in clips + (extra or []):
        n = c["lr"].shape[0]
        times = np.arange(max(n, 2)) / OUT_FPS
        chans = {}
        for k in range(J):
            rot = c["lr"][:, k]
            if n == 1:
                rot = np.repeat(rot, 2, axis=0)
            chans[SK.nodes[k]] = {"rotation": rot}
        pt = pelvis_local(c["pel"])
        chans[SK.nodes[I("pelvis")]]["translation"] = np.repeat(pt, 2, axis=0) if n == 1 else pt
        anims.append((c["name"], times, chans))
    write_with_animations(os.path.join(ASSETS, "soldier.glb"), path, anims)


def align_phases(clips):
    """The keyed loops started where their legs agree best with the captured gait they blend with (sprint with the
    run, the crouched walk with the walk): the roll whose thighs and shanks are nearest the reference's at the same
    phase (the contacts' agreement is reported)."""
    by = {c["name"]: c for c in clips}
    for name, ref in (("sprint", "run"), ("crouch_walk", "walk")):
        if name not in by or ref not in by:
            continue
        c, r = by[name], by[ref]
        n = c["lr"].shape[0]
        idx = (np.arange(n) * r["con"].shape[0] // n) % r["con"].shape[0]
        rc = r["con"][idx]
        legs = [LEG[sd][0] for sd in "lr"] + [LEG[sd][1] for sd in "lr"]
        rl = r["lr"][idx][:, legs]

        def dist(k):
            return float(np.mean(qangle(np.roll(c["lr"], -k, axis=0)[:, legs], rl)))
        best = min(range(n), key=dist)
        for key in ("lr", "pel", "con"):
            c[key] = np.roll(c[key], -best, axis=0)
        c["info"]["phase_rolled_to_match"] = [ref, int(best),
                                              round(float((c["con"] == rc).mean()), 3)]
        log(f"  {name}: rolled {best} frames to match {ref}'s contacts ({c['info']['phase_rolled_to_match'][2]})")


def main():
    args = sys.argv[1:]
    clips = []
    log("motion: gaits")
    only = args[args.index("--only") + 1].split(",") if "--only" in args else None
    for g in GAITS if "--poses" not in args else []:
        if only is None or g["name"] in only:
            clips.append(gait(g))
    align_phases(clips)
    if "--gaits" in args:            # look at the gaits' numbers only: nothing written
        return
    log("motion: poses")
    if "--poses" in args:            # the poses' numbers only: nothing written
        global POSE_ONLY
        POSE_ONLY = only
        pose_clips()
        return
    clips += pose_clips()
    sb = write_skel(os.path.join(ASSETS, "soldier.skel"))
    cb = write_clips(os.path.join(ASSETS, "soldier.clips"), clips)
    def fnv64(b):
        h = 0xcbf29ce484222325
        for x in b:
            h = ((h ^ x) * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
        return f"{h:016x}"
    summary = dict(generator="native/tools/soldier/motion.py", fps=OUT_FPS, joints=J,
                   skel_fnv64=fnv64(sb), clips_fnv64=fnv64(cb),
                   skel_sha256=hashlib.sha256(sb).hexdigest(), clips_sha256=hashlib.sha256(cb).hexdigest(),
                   clips=[dict(c["info"], name=c["name"], loop=c["loop"], speed=c["speed"], frames=int(c["lr"].shape[0]))
                          for c in clips])
    with open(os.path.join(ASSETS, "clips.json"), "w") as f:
        json.dump(summary, f, indent=1)
    log(f"motion: soldier.skel {len(sb)} bytes, soldier.clips {len(cb)} bytes, sha256 {summary['clips_sha256'][:16]}")
    if "--preview" in args:
        d = args[args.index("--preview") + 1]
        os.makedirs(d, exist_ok=True)
        preview(clips, os.path.join(d, "preview.glb"))
        wj = {}
        for c in clips:
            if c["weapon"] is None:
                continue
            wr, wp = frames_fk(c["lr"], c["pel"])
            k = I("spine_03")
            wj[c["name"]] = [dict(q=qmul(wr[f, k], c["weapon"][0]).tolist(),
                                  o=(wp[f, k] + qrot(wr[f, k], c["weapon"][1])).tolist()) for f in range(len(wr))]
        json.dump(wj, open(os.path.join(d, "weapons.json"), "w"))
        log(f"motion: preview {d}/preview.glb")


if __name__ == "__main__":
    main()
