"""boots.py: the black leather combat boot with the direct-molded sole (DMS) of 1980, modelled by script.

Called by garments.py. What a 1980 Marine wore: "boots, combat, leather, black, direct molded sole" (FM 21-15, 1977,
p. 18: DMS boots are not resoled, only their heels are replaced at 7/16 in of wear): black full-grain leather, a
toe cap stitched over the vamp, quarters over the vamp, a heel counter and a back stay, a gusseted tongue, black
eyelets up the facings to the top, a 10-inch shaft (BOOT_TOP), a black rubber sole moulded onto the upper with a
ledge round it, a heel block, a raised waist and a lug tread. Dull leather, not wet.

How: each boot is a signed-distance field (sdf.py): the foot's skin pushed out by the leather and the sock, a toe box
(superellipsoid) over the toes, a straight conical shaft fitted round the leg (horizontal rays to the leg's skin,
convexified, fitted linear in height, then enlarged until it encloses every section), cut at the sole and at the
shaft's top. A coarse grid (5.5 mm) gives the exported upper; a fine grid (2.2 mm) with the surface detail (the
toe cap's edge, the quarters' edge, the counter, the back stay, the facings and the recessed tongue, the top binding,
the flex creases behind the toe cap and at the ankle, a little leather unevenness) gives the high surface whose
normals, occlusion and masks are baked onto the upper's UVs by garments.py. The sole is geometry (rings round the
footprint and a polar grid under it, lugs as blocks), the eyelets and the laces too.
"""
import math
import numpy as np
import bpy, bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import sdf, surf

SOLE_Z = -0.022684471681714058   # lug bottoms = the first pass's sole: the skeleton's rest lift depends on it (fixed)
H_LO, H_HI = 0.0055, 0.0022
LEATHER = 0.0045                 # skin to the leather's outer face over the foot (sock 2 mm + leather 2.5 mm)
SHAFT_MARGIN = 0.0095            # leg section (convexified) to the shaft's outer face: trousers inside, then leather
LACE_W = 0.011                   # half the gap between the facings (the tongue shows in it)
EYELET_STEP = 0.0185


def _leg_tube(tree, ankle, knee, z_lo, z_hi):
    """The shaft: per height a convexified leg section (support function of horizontal ray hits toward the leg axis),
    each direction's radius fitted linear in height and raised until it encloses every section, plus the margin."""
    zs = np.arange(z_lo, z_hi + 1e-9, 0.01); NT = 48
    th = 2 * np.pi * np.arange(NT) / NT
    R = np.full((len(zs), NT), np.nan); C = np.zeros((len(zs), 2))
    for k, z in enumerate(zs):
        t = (z - ankle.z) / (knee.z - ankle.z); c = ankle.lerp(knee, t)
        C[k] = (c.x, c.y)
        for i in range(NT):
            d = Vector((math.sin(th[i]), math.cos(th[i]), 0.0))
            o = Vector((c.x, c.y, z))
            hit, _, _, _ = tree.ray_cast(o + d * 0.25, -d, 0.25)
            if hit is not None:
                R[k, i] = (hit - o).length
    # convexify: support function h(theta) = max_i r_i cos(theta_i - theta)
    H = np.zeros_like(R)
    for k in range(len(zs)):
        r = np.nan_to_num(R[k], nan=0.0)
        H[k] = np.max(r[None, :] * np.maximum(np.cos(th[None, :] - th[:, None]), 0), axis=1)
    # stiff leather: the sections smoothed in height (gaussian, 3 cm) but never inside the leg; smoothed round too
    k = np.exp(-0.5 * ((zs[:, None] - zs[None, :]) / 0.03) ** 2); k /= k.sum(1, keepdims=True)
    Hs = np.maximum(k @ H, H)
    for _ in range(2):
        Hs = np.maximum(Hs, (np.roll(Hs, 1, 1) + np.roll(Hs, -1, 1) + 2 * Hs) / 4)
    RT = Hs + SHAFT_MARGIN
    A = np.stack([np.ones_like(zs), zs], 1)
    ccoef, *_ = np.linalg.lstsq(A, C, rcond=None)          # centre linear in z (on the ankle-knee line)

    def field(P):
        z = P[..., 2]
        c = ccoef[0] + z[..., None] * ccoef[1]
        zi = np.clip((z - zs[0]) / (zs[1] - zs[0]), 0, len(zs) - 1.001)   # below the range: the lowest section
        z0 = np.floor(zi).astype(int); fz = zi - z0
        q = P[..., :2] - c
        r = np.linalg.norm(q, axis=-1)
        a = np.mod(np.arctan2(q[..., 0], q[..., 1]), 2 * np.pi) / (2 * np.pi) * NT
        i0 = np.floor(a).astype(int) % NT; i1 = (i0 + 1) % NT; f = a - np.floor(a)
        rt = ((RT[z0, i0] * (1 - f) + RT[z0, i1] * f) * (1 - fz) + (RT[z0 + 1, i0] * (1 - f) + RT[z0 + 1, i1] * f) * fz)
        return r - rt, c
    return field


class Boot:
    """One boot (sx = -1 his left, +1 his right), built round that side's skin."""

    def __init__(self, sx, co, faces, ankle, knee, boot_top):
        self.sx, self.top = sx, boot_top
        sel = [f for f in faces if all(co[i][2] < 0.24 for i in f) and np.mean([co[i][0] for i in f]) * sx > 0]
        idx = sorted({i for f in sel for i in f}); rm = {o: k for k, o in enumerate(idx)}
        self.skin_v = np.array([co[i] for i in idx])
        self.tree = BVHTree.FromPolygons([Vector(p) for p in self.skin_v], [[rm[i] for i in f] for f in sel])
        low = self.skin_v[self.skin_v[:, 2] < 0.03]
        self.y_hb, self.y_tip = low[:, 1].min(), low[:, 1].max()
        self.L = self.y_tip - self.y_hb
        ball = self.skin_v[(np.abs(self.skin_v[:, 1] - (self.y_hb + 0.73 * self.L)) < 0.012) & (self.skin_v[:, 2] < 0.05)]
        self.x_ball, self.half_ball = (ball[:, 0].max() + ball[:, 0].min()) / 2, (ball[:, 0].max() - ball[:, 0].min()) / 2
        self.tube = _leg_tube(self.tree, ankle, knee, 0.10, boot_top + 0.01)
        self.v_th = 0.150            # the throat (where the lacing ends on the instep), from the heel's back
        self.v_ball = 0.73 * self.L

    # -------------------------------------------------------------- the field
    def spring(self, v):
        """Toe spring: the sole and the upper's bottom rise toward the toe tip (m)."""
        return 0.009 * sdf.smoothstep(self.L - 0.045, self.L + 0.016, v) ** 2

    def base(self, P):
        z = P[..., 2]; v = P[..., 1] - self.y_hb
        # the foot's skin, pushed out by sock and leather (only where it can matter: the foot and the ankle)
        d_skin = np.full(P.shape[:-1], 1.0)
        m = z < 0.17
        pts = P[m]; out = np.empty(len(pts))
        fn = self.tree.find_nearest
        for k, p in enumerate(pts):
            loc, nrm, _, dist = fn(Vector(p))
            out[k] = dist if (Vector(p) - loc).dot(nrm) >= 0 else -dist
        d_skin[m] = out
        foot = d_skin - LEATHER
        # toe box: superellipse in plan (n 2.6, squarer than an ellipse), rounded in height
        cx = self.x_ball - self.sx * 0.004
        ax, az = self.half_ball + 0.0035, 0.054
        dy = P[..., 1] - (self.y_hb + self.v_ball)
        ay = np.where(dy > 0, self.L + 0.0135 - self.v_ball, 0.075)
        n = 2.6
        rr = (np.abs((P[..., 0] - cx) / ax) ** n + np.abs(dy / ay) ** n) ** (1 / n)
        r3 = np.sqrt(rr ** 2 + (z / az) ** 2)
        toe = (r3 - 1) * 0.045
        foot = sdf.smin(foot, toe, 0.012)
        tube, c = self.tube(P)
        d = sdf.smin(foot, tube, 0.010)
        # cuts: into the sole at the bottom (following the toe spring), the shaft's top
        d = sdf.smax(d, (-0.003 + self.spring(v)) - z, 0.007)   # the leather turns in under the last
        d = np.maximum(d, z - self.top)
        return d, c

    def detail(self, P, c):
        """Surface relief in metres (positive = raised) on the fine grid: panels, facings, tongue, creases."""
        x, y, z = P[..., 0], P[..., 1], P[..., 2]
        v = y - self.y_hb; S = sdf.smoothstep
        dx = x - c[..., 0]; dyc = y - c[..., 1]
        e = 0.0005                                                     # edge half-width of a panel's step
        rel = np.zeros(P.shape[:-1])
        # toe cap: in front of a U-shaped line across the vamp (the cap's sides sweep back to the sole)
        du = x - (self.x_ball - self.sx * 0.004)
        vcap = self.L - 0.058 - 13.0 * du ** 2
        cap = S(-e, e, v - vcap) * S(0.082, 0.078, z)
        rel += 0.0013 * cap
        # quarters over the vamp: behind a line falling from the throat to the sole
        vq = self.v_th - 0.010 - 0.55 * np.clip(0.075 - z, 0, None)
        quarter = S(e, -e, v - vq)
        rel += 0.0008 * quarter
        # heel counter: a curved panel round the heel, highest at the back
        vctr = 0.088 - 0.62 * z
        ctr = S(e, -e, v - vctr) * S(0.074, 0.070, z)
        rel += 0.0011 * ctr
        # back stay: a strip up the back centre
        back = (dyc < 0) * S(0.0115, 0.0105, np.abs(dx)) * S(0.035, 0.045, z)
        rel += 0.0010 * back
        # the lacing: facings either side of the gap, the tongue recessed in it (front, above the throat)
        front = (dyc > 0) & (v < self.v_th) & (z > 0.045)
        adx = np.abs(dx)
        tongue = front * S(LACE_W, LACE_W - 0.001, adx)
        facing = front * S(LACE_W - 0.0005, LACE_W + 0.0005, adx) * S(LACE_W + 0.0135, LACE_W + 0.0125, adx)
        rel += -0.0024 * tongue + 0.0009 * facing
        # the top binding
        rel += 0.0010 * S(self.top - 0.011, self.top - 0.010, z)
        # flex creases behind the toe cap (across the vamp) and round the ankle's front and sides
        n1 = sdf.noise3(P, 0.020, 7); n2 = sdf.noise3(P, 0.009, 8)
        def creases(s, lam, amp):
            g = np.abs(np.sin(np.pi * s / lam)) ** 0.55 - 0.62
            return amp * g
        w1 = np.exp(-((v - (self.v_ball - 0.012)) / 0.024) ** 2) * S(0.028, 0.045, z) * (1 - cap) * (dyc > 0)
        rel += w1 * creases(v + 0.0035 * n1 + 0.10 * du ** 2 * 10, 0.0085, 0.0007)
        frontness = np.clip(dyc / (np.hypot(dx, dyc) + 1e-6), 0, 1) ** 0.6
        w2 = np.exp(-((z - 0.112) / 0.032) ** 2) * frontness * (1 - tongue)
        rel += w2 * creases(z + 0.30 * adx + 0.004 * n1, 0.0105, 0.0008)
        # the leather is not a perfect surface: soft undulation, no hammered look
        rel += 0.00022 * n1
        masks = dict(cap=cap, ctr=ctr, tongue=tongue, crease=np.clip(w1 + w2, 0, 1))
        return rel, masks

    # -------------------------------------------------------------- meshes
    def _box(self, h):
        x0, x1 = self.skin_v[:, 0].min() - 0.045, self.skin_v[:, 0].max() + 0.045
        return (x0, self.y_hb - 0.055, -0.012), (x1, self.y_tip + 0.04, self.top + 0.008)

    def mesh(self, fine):
        h = H_HI if fine else H_LO
        G, o = sdf.grid(*self._box(h), h)
        P = G.reshape(-1, 3)
        d, c = self.base(P)
        fields = None
        if fine:
            rel, masks = self.detail(P, c)
            d = d - rel
        D = d.reshape(G.shape[:3])
        border = np.concatenate([D[0].ravel(), D[-1].ravel(), D[:, 0].ravel(), D[:, -1].ravel(), D[:, :, 0].ravel(), D[:, :, -1].ravel()])
        assert border.min() > 0, "boot field reaches the grid's border"
        V, Q = sdf.surface_nets(D, o, h)
        if fine:
            # the masks at the vertices (nearest grid point), for the bake of colour and roughness
            ijk = np.clip(np.round((V - o) / h).astype(int), 0, np.array(G.shape[:3]) - 1)
            flat = np.ravel_multi_index(ijk.T, G.shape[:3])
            fields = {k: m.reshape(-1)[flat] if np.ndim(m) else np.zeros(len(V)) for k, m in masks.items()}
        return V, Q, fields


def smooth_mesh(ob, it, fac=0.5):
    bm = bmesh.new(); bm.from_mesh(ob.data)
    for _ in range(it):
        bmesh.ops.smooth_vert(bm, verts=bm.verts[:], factor=fac, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    bm.normal_update(); bm.to_mesh(ob.data); bm.free()


def decimate(ob, tris):
    """Collapse-decimate ob to about `tris` triangles (the baked normal map carries what it loses)."""
    have = sum(len(p.vertices) - 2 for p in ob.data.polygons)
    if have <= tris:
        return
    d = ob.modifiers.new("dec", "DECIMATE"); d.ratio = tris / have; d.use_collapse_triangulate = True
    surf.apply_mods(ob)


def footprint(V, z_max, cxy, n=72):
    """Polar outline (radius per angle) of the upper's vertices below z_max, around cxy, smoothed."""
    q = V[V[:, 2] < z_max][:, :2] - cxy
    a = np.mod(np.arctan2(q[:, 0], q[:, 1]), 2 * np.pi); r = np.linalg.norm(q, axis=1)
    R = np.zeros(n)
    b = (a / (2 * np.pi) * n).astype(int) % n
    np.maximum.at(R, b, r)
    for _ in range(3):
        R = np.maximum(R, (np.roll(R, 1) + np.roll(R, -1) + 2 * R) / 4)   # fill notches, never shrink
    R = (np.roll(R, 1) + np.roll(R, -1) + 2 * R) / 4
    return R


def sole(boot, V_lo):
    """The DMS sole: a ledge round the upper, a lip, an outsole whose bottom steps between heel block, raised waist
    and tread, and lugs (blocks) under the heel and the forefoot. Returns (verts, faces)."""
    v_of = lambda y: y - boot.y_hb
    cxy = np.array([boot.x_ball * 0.5 + np.mean(V_lo[:, 0]) * 0.5, boot.y_hb + 0.48 * boot.L])
    n = 52
    R = footprint(V_lo, 0.022, cxy, n)
    ang = 2 * np.pi * np.arange(n) / n
    dirs = np.stack([np.sin(ang), np.cos(ang)], 1)
    S = sdf.smoothstep
    LUG = 0.0045

    def zbot(v):   # bottom of the outsole (above the lugs): heel block and tread low, the waist raised
        waist = S(0.072, 0.080, v) * S(0.160, 0.150, v)
        return (SOLE_Z + LUG) * (1 - waist) + (-0.0115) * waist + boot.spring(v)
    prof = [(0.0050, 0.0022), (0.0043, 0.0047), (-0.0010, 0.0053), (-0.0022, 0.0041), (-0.0034, 0.0051)]
    Vs, F = [], []
    for k, (zo, ro) in enumerate(prof):
        for i in range(n):
            p = cxy + dirs[i] * (R[i] + ro)
            Vs.append((p[0], p[1], zo + boot.spring(v_of(p[1]))))
    for (zo, ro) in ((0.0015, 0.0048), (0.0, 0.0034)):
        for i in range(n):
            p = cxy + dirs[i] * (R[i] + ro)
            Vs.append((p[0], p[1], zbot(v_of(p[1])) + zo))
    nr = len(prof) + 2
    # bottom: polar grid inward
    for f in (0.86, 0.6, 0.32):
        for i in range(n):
            p = cxy + dirs[i] * (R[i] + 0.0034) * f
            Vs.append((p[0], p[1], zbot(v_of(p[1]))))
    nr2 = nr + 3
    c = len(Vs); Vs.append((cxy[0], cxy[1], zbot(v_of(cxy[1]))))
    for r in range(nr2 - 1):
        for i in range(n):
            a, b = r * n + i, r * n + (i + 1) % n
            F.append([a, a + n, b + n, b])
    for i in range(n):
        F.append([(nr2 - 1) * n + i, c, (nr2 - 1) * n + (i + 1) % n])
    # top cap (under the upper, hidden): a fan
    ct = len(Vs); Vs.append((cxy[0], cxy[1], 0.0050))
    for i in range(n):
        F.append([(i + 1) % n, i, ct])
    # lugs: bars round the edge every 12 mm, staggered blocks inside; heel block and tread only
    lugs = []
    O = cxy + dirs * R[:, None]; O2 = np.vstack([O, O[:1]])
    per = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(O2, axis=0), axis=1))])
    step = 0.012
    for s in np.arange(0.004, per[-1], step):
        i = min(np.searchsorted(per, s, "right") - 1, n - 1); f = (s - per[i]) / (per[i + 1] - per[i])
        p = O2[i] * (1 - f) + O2[i + 1] * f
        t = O2[i + 1] - O2[i]; t /= np.linalg.norm(t)
        nout = np.array([t[1], -t[0]])
        if np.dot(nout, p - cxy) < 0:
            nout = -nout
        lugs.append((p + nout * 0.0022 - nout * 0.0055, nout, 0.011, 0.0062))
    for gy in np.arange(-0.16, 0.17, 0.019):
        for k, gx in enumerate(np.arange(-0.057, 0.058, 0.019)):
            p = cxy + np.array([gx + (0.008 if int(round(gy / 0.016)) % 2 else 0.0), gy])
            q = p - cxy; a = math.atan2(q[0], q[1]) % (2 * math.pi); ii = int(a / (2 * math.pi) * n) % n
            if np.linalg.norm(q) < R[ii] - 0.020:
                lugs.append((p, np.array([0.0, 1.0]), 0.009, 0.0060))
    for p, nout, ln, wd in lugs:
        v = v_of(p[1])
        if 0.068 < v < 0.164 or v > boot.L + 0.002:
            continue
        zb = zbot(v); tang = np.array([-nout[1], nout[0]])
        top = [p + nout * ln / 2 * a + tang * wd / 2 * b for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        bot = [p + nout * (ln / 2 - 0.0008) * a + tang * (wd / 2 - 0.0008) * b for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        b0 = len(Vs)
        for q in top:
            Vs.append((q[0], q[1], zb + 0.0006))
        for q in bot:
            Vs.append((q[0], q[1], SOLE_Z + boot.spring(v)))
        for i in range(4):
            j = (i + 1) % 4
            F.append([b0 + i, b0 + j, b0 + 4 + j, b0 + 4 + i])
        F.append([b0 + 7, b0 + 6, b0 + 5, b0 + 4])
    return Vs, F


def eyelets_and_laces(boot, tree, c_of):
    """Eyelets on both facings from the throat to the top, laces crossing between them. Returns two (verts, faces)."""
    # the front profile along the centre line: rays from a pivot inside the ankle, swept from forward (the throat on
    # the instep) up to nearly vertical (the front of the shaft at the top), in order along the lacing
    prof = []
    c0 = c_of(0.05)
    piv = Vector((c0[0], c0[1] - 0.010, 0.045))
    for a in np.radians(np.arange(2.0, 86.0, 0.5)):
        d = Vector((0.0, math.cos(a), math.sin(a)))
        hit, nrm, _, _ = tree.ray_cast(piv, d, 0.5)
        if hit is None:
            continue
        if nrm.dot(d) < 0:
            nrm = -nrm
        if hit.y - boot.y_hb < boot.v_th - 0.008 and hit.z < boot.top - 0.011 and hit.z > 0.05:
            if not prof or (hit - prof[-1][0]).length > 0.002:
                prof.append((hit, nrm))
    pts = [p for p, _ in prof]
    L = np.concatenate([[0], np.cumsum([(pts[i + 1] - pts[i]).length for i in range(len(pts) - 1)])])
    s_list = np.arange(0.012, L[-1] - 0.006, EYELET_STEP)
    eV, eF, lV, lF = [], [], [], []
    holes = {-1: [], 1: []}
    for s in s_list:
        i = min(np.searchsorted(L, s), len(pts) - 1)
        p, nrm = prof[i]
        c = c_of(p.z)
        for side in (-1, 1):
            q = Vector((c[0] + side * (LACE_W + 0.0062), p.y, p.z))
            hit, hn, _, _ = tree.ray_cast(q + nrm * 0.03, -nrm, 0.06)
            if hit is None:
                continue
            if hn.dot(nrm) < 0:
                hn = -hn
            holes[side].append((hit, hn))
            # a washer: 6 segments, top and outer wall (the hole is dark)
            ax = hn.normalized(); t1 = ax.orthogonal().normalized(); t2 = ax.cross(t1)
            b0 = len(eV)
            for k in range(6):
                a = 2 * math.pi * k / 6; dvec = t1 * math.cos(a) + t2 * math.sin(a)
                eV += [hit + ax * 0.0012 + dvec * 0.0022, hit + ax * 0.0012 + dvec * 0.0040, hit - ax * 0.0006 + dvec * 0.0043]
            for k in range(6):
                j = (k + 1) % 6
                eF.append([b0 + 3 * k, b0 + 3 * j, b0 + 3 * j + 1, b0 + 3 * k + 1])
                eF.append([b0 + 3 * k + 1, b0 + 3 * j + 1, b0 + 3 * j + 2, b0 + 3 * k + 2])
    # laces: from each eyelet across to the next one up on the other side (a criss-cross), flat 3.5 x 1.2 mm
    def lace(a, na, b, nb):
        nonlocal lV, lF
        N = 3; b0 = len(lV)
        for k in range(N + 1):
            f = k / N
            p = a.lerp(b, f) + (na.lerp(nb, f)).normalized() * (0.0014 + 0.0016 * math.sin(math.pi * f))
            t = (b - a).normalized(); nn = na.lerp(nb, f).normalized(); w = t.cross(nn).normalized()
            for (u, h) in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                lV.append(p + w * 0.00175 * u + nn * 0.0006 * h)
        for k in range(N):
            for j in range(4):
                j2 = (j + 1) % 4
                lF.append([b0 + 4 * k + j, b0 + 4 * k + j2, b0 + 4 * (k + 1) + j2, b0 + 4 * (k + 1) + j])
    m = min(len(holes[-1]), len(holes[1]))
    for k in range(m - 1):
        lace(holes[-1][k][0], holes[-1][k][1], holes[1][k + 1][0], holes[1][k + 1][1])
        lace(holes[1][k][0], holes[1][k][1], holes[-1][k + 1][0], holes[-1][k + 1][1])
    if m:
        lace(holes[-1][0][0], holes[-1][0][1], holes[1][0][0], holes[1][0][1])   # the bar across the bottom pair
    return (eV, eF), (lV, lF), m


def build(co, faces, bones, boot_top):
    """Both boots. Returns dict: upper_lo, upper_hi (objects, joined both sides), sole, eyelets, laces (objects),
    fields (per-vertex masks of upper_hi), info."""
    parts = {k: [] for k in ("lo", "hi", "sole", "eye", "lace")}
    fields_all = []
    info = {}
    for sx, s_ in ((-1, "l"), (1, "r")):
        ankle = bones[f"foot_{s_}"].head_local.copy(); knee = bones[f"calf_{s_}"].head_local.copy()
        bt = Boot(sx, co, faces, ankle, knee, boot_top)
        V, Q, _ = bt.mesh(False)
        lo = surf.mesh_obj(f"boot_lo_{s_}", V, Q.tolist()); smooth_mesh(lo, 3); decimate(lo, 2150)
        V2, Q2, fl = bt.mesh(True)
        hi = surf.mesh_obj(f"boot_hi_{s_}", V2, Q2.tolist()); smooth_mesh(hi, 1, 0.4)
        Vlo = np.array([v.co[:] for v in lo.data.vertices])
        sV, sF = sole(bt, Vlo)
        so = surf.mesh_obj(f"boot_sole_{s_}", sV, sF)
        htree = BVHTree.FromObject(hi, bpy.context.evaluated_depsgraph_get())
        c_of = lambda z, bt=bt: bt.tube(np.array([[0.0, 0.0, z]]))[1][0]
        (eV, eF), (lV, lF), npair = eyelets_and_laces(bt, htree, c_of)
        parts["lo"].append(lo); parts["hi"].append(hi); parts["sole"].append(so)
        parts["eye"].append(surf.mesh_obj(f"boot_eyelets_{s_}", eV, eF))
        parts["lace"].append(surf.mesh_obj(f"boot_laces_{s_}", lV, lF))
        fields_all.append(fl)
        info[s_] = dict(length_mm=round((bt.L + 0.0135 + 0.0047) * 1000), eyelet_pairs=npair,
                        foot_length_mm=round(bt.L * 1000), lo_quads=len(Q), hi_quads=len(Q2))
    out = {}
    for k, name in (("lo", "boot_upper"), ("hi", "boot_upper_hi"), ("sole", "boot_sole"), ("eye", "boot_eyelets"),
                    ("lace", "boot_laces")):
        bpy.ops.object.select_all(action="DESELECT")
        for o in parts[k]:
            o.select_set(True)
        bpy.context.view_layer.objects.active = parts[k][0]
        bpy.ops.object.join(); parts[k][0].name = name; out[k] = parts[k][0]
    out["fields"] = {k: np.concatenate([f[k] for f in fields_all]) for k in fields_all[0]}
    out["info"] = info
    return out
