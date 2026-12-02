"""skel.py: the soldier's skeleton as the motion step sees it (numpy only), and the quaternion helpers.

The skeleton is read from the committed `native/assets/soldier/soldier.glb` itself: the skin's 63 joints in the skin's
order (the order `soldier.skel` keeps and the program's joint entities follow), each with its parent and its rest
local translation and rotation exactly as the glTF nodes hold them (Blender's bone frames: a bone's +Y runs along it).
The model frame is the glTF's: metres, Y up, the figure facing -Z, his right +X, the soles at y 0.

Quaternions are (x, y, z, w) arrays; every function takes stacks (..., 4).
"""
import os
import numpy as np
from gltfio import Glb

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
ASSETS = os.path.join(ROOT, "native", "assets", "soldier")
GLB = os.path.join(ASSETS, "soldier.glb")


# ---------------------------------------------------------------- quaternions (x, y, z, w)
def qmul(a, b):
    ax, ay, az, aw = np.moveaxis(np.asarray(a, dtype=np.float64), -1, 0)
    bx, by, bz, bw = np.moveaxis(np.asarray(b, dtype=np.float64), -1, 0)
    return np.stack([aw * bx + ax * bw + ay * bz - az * by,
                     aw * by - ax * bz + ay * bw + az * bx,
                     aw * bz + ax * by - ay * bx + az * bw,
                     aw * bw - ax * bx - ay * by - az * bz], axis=-1)


def qinv(q):
    q = np.asarray(q, dtype=np.float64)
    return q * np.array([-1, -1, -1, 1.0])


def qrot(q, v):
    q = np.asarray(q, dtype=np.float64)
    v = np.asarray(v, dtype=np.float64)
    u = q[..., :3]
    w = q[..., 3:4]
    t = 2.0 * np.cross(u, v)
    return v + w * t + np.cross(u, t)


def qnorm(q):
    q = np.asarray(q, dtype=np.float64)
    return q / np.linalg.norm(q, axis=-1, keepdims=True)


def qaxis(axis, ang):
    axis = np.asarray(axis, dtype=np.float64)
    axis = axis / np.linalg.norm(axis, axis=-1, keepdims=True)
    ang = np.asarray(ang, dtype=np.float64)[..., None]
    return np.concatenate([axis * np.sin(ang / 2), np.cos(ang / 2)], axis=-1)


def qfromto(a, b):
    """The shortest rotation taking unit vector a onto unit vector b."""
    a = np.asarray(a, dtype=np.float64)
    b = np.asarray(b, dtype=np.float64)
    a = a / np.linalg.norm(a)
    b = b / np.linalg.norm(b)
    d = float(np.dot(a, b))
    if d < -0.999999:
        ax = np.cross([1.0, 0, 0], a)
        if np.linalg.norm(ax) < 1e-6:
            ax = np.cross([0, 1.0, 0], a)
        return qaxis(ax, np.pi)
    c = np.cross(a, b)
    return qnorm(np.array([c[0], c[1], c[2], 1.0 + d]))


def qslerp(a, b, t):
    a = np.asarray(a, dtype=np.float64)
    b = np.asarray(b, dtype=np.float64)
    t = np.asarray(t, dtype=np.float64)
    d = np.sum(a * b, axis=-1, keepdims=True)
    b = np.where(d < 0, -b, b)
    d = np.abs(d)
    th = np.arccos(np.clip(d, -1, 1))
    s = np.sin(th)
    tt = t[..., None] if t.ndim == a.ndim - 1 else t
    small = s < 1e-6
    wa = np.where(small, 1 - tt, np.sin((1 - tt) * th) / np.where(small, 1, s))
    wb = np.where(small, tt, np.sin(tt * th) / np.where(small, 1, s))
    return qnorm(wa * a + wb * b)


def qlog(q):
    """Rotation vector (axis * angle) of a unit quaternion, shortest arc."""
    q = np.asarray(q, dtype=np.float64)
    q = np.where(q[..., 3:4] < 0, -q, q)
    v = q[..., :3]
    s = np.linalg.norm(v, axis=-1, keepdims=True)
    ang = 2 * np.arctan2(s, q[..., 3:4])
    return np.where(s < 1e-9, 2 * v, v / np.where(s < 1e-9, 1, s) * ang)


def qexp(r):
    r = np.asarray(r, dtype=np.float64)
    a = np.linalg.norm(r, axis=-1, keepdims=True)
    ax = np.where(a < 1e-9, r * 0.5, r / np.where(a < 1e-9, 1, a) * np.sin(a / 2))
    return np.concatenate([ax, np.cos(a / 2)], axis=-1)


def qeuler_yxz(ry, rx, rz):
    """BVH channels 'Yrotation Xrotation Zrotation' (degrees): R = Ry Rx Rz."""
    d = np.pi / 180
    return qmul(qmul(qaxis([0, 1.0, 0], ry * d), qaxis([1.0, 0, 0], rx * d)), qaxis([0, 0, 1.0], rz * d))


def qangle(a, b):
    d = np.abs(np.sum(np.asarray(a) * np.asarray(b), axis=-1))
    return 2 * np.arccos(np.clip(d, -1, 1))


# ---------------------------------------------------------------- the target skeleton
class Skeleton:
    def __init__(self, path=GLB):
        g = Glb(path)
        self.glb = g
        sk = g.json["skins"][0]
        self.nodes = list(sk["joints"])
        self.names = [g.names[j] for j in self.nodes]
        self.index = {n: i for i, n in enumerate(self.names)}
        self.parent = []
        for j in self.nodes:
            p = g.parent[j]
            self.parent.append(self.nodes.index(p) if p in self.nodes else -1)
        self.t = np.zeros((len(self.nodes), 3))
        self.r = np.zeros((len(self.nodes), 4))
        for k, j in enumerate(self.nodes):
            t, r, _s = g.trs(j)
            self.t[k] = t
            self.r[k] = qnorm(r)
        for k, p in enumerate(self.parent):
            assert p < k, "parents before children"
        self.rest_wr, self.rest_wp = self.fk(self.r[None], self.t[None])
        self.rest_wr = self.rest_wr[0]
        self.rest_wp = self.rest_wp[0]

    def __len__(self):
        return len(self.names)

    def i(self, name):
        return self.index[name]

    def fk(self, lr, lt):
        """Local rotations (F, J, 4) and translations (F, J, 3) -> model-space rotations and positions."""
        F = lr.shape[0]
        J = len(self.names)
        wr = np.zeros((F, J, 4))
        wp = np.zeros((F, J, 3))
        for k in range(J):
            p = self.parent[k]
            if p < 0:
                wr[:, k] = lr[:, k]
                wp[:, k] = lt[:, k]
            else:
                wr[:, k] = qmul(wr[:, p], lr[:, k])
                wp[:, k] = wp[:, p] + qrot(wr[:, p], lt[:, k])
        return wr, wp

    def locals_from_world(self, wr):
        lr = np.zeros_like(wr)
        for k in range(len(self.names)):
            p = self.parent[k]
            lr[:, k] = wr[:, k] if p < 0 else qmul(qinv(wr[:, p]), wr[:, k])
        return qnorm(lr)

    def children(self, k):
        return [c for c, p in enumerate(self.parent) if p == k]


def two_bone_ik(a, b, c, t, pole, eps=1e-4):
    """Daniel Holden's two-bone solver on stacks: hip a, knee b, ankle c, target t, a bend direction `pole`
    (the direction the middle joint should go). Returns (r_root, r_mid) world-space delta rotations: apply r_root to
    the root bone's world rotation and r_mid to the middle bone's (after r_root)."""
    def nrm(v):
        return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)

    def dot(u, v):
        return np.clip(np.sum(u * v, axis=-1), -1, 1)
    lab = np.linalg.norm(b - a, axis=-1)
    lcb = np.linalg.norm(b - c, axis=-1)
    lat = np.clip(np.linalg.norm(t - a, axis=-1), eps, lab + lcb - eps)
    ac_ab_0 = np.arccos(dot(nrm(c - a), nrm(b - a)))
    ba_bc_0 = np.arccos(dot(nrm(a - b), nrm(c - b)))
    ac_at_0 = np.arccos(dot(nrm(c - a), nrm(t - a)))
    ac_ab_1 = np.arccos(np.clip((lcb * lcb - lab * lab - lat * lat) / (-2 * lab * lat), -1, 1))
    ba_bc_1 = np.arccos(np.clip((lat * lat - lab * lab - lcb * lcb) / (-2 * lab * lcb), -1, 1))
    axis0 = nrm(np.cross(c - a, pole))
    axis1 = nrm(np.cross(c - a, t - a))
    # where c-a and t-a are parallel, axis1 is undefined: no swing needed
    par = np.linalg.norm(np.cross(nrm(c - a), nrm(t - a)), axis=-1) < 1e-9
    axis1 = np.where(par[..., None], axis0, axis1)
    r0 = qaxis(axis0, ac_ab_1 - ac_ab_0)
    r1 = qaxis(axis0, ba_bc_1 - ba_bc_0)
    r2 = qaxis(axis1, np.where(par, 0.0, ac_at_0))
    return qmul(r2, r0), r1
