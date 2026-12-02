"""srcmotion.py: the motion sources as one shape for the retarget (numpy only).

`Source`: joint names and parents, rest local rotations and offsets (metres), per-frame local rotations and the
root's per-frame translation, the frame rate. Readers: a BVH file (100STYLE: Y up, centimetres, Euler channels in
the file's order) and a glTF clip (the Quaternius Universal Animation Library: its skin's joints and their
ancestors, sampled at the clip's own keys).
"""
import numpy as np
from gltfio import Glb
from skel import qmul, qaxis, qnorm, qrot, qinv

_AX = {"X": [1.0, 0, 0], "Y": [0, 1.0, 0], "Z": [0, 0, 1.0]}


class Source:
    names: list
    parent: list
    rest_r: np.ndarray       # (J, 4) rest local rotations
    off: np.ndarray          # (J, 3) rest local translations (metres)
    end: dict                # joint index -> end-site offset (metres) for leaves
    lr: np.ndarray           # (F, J, 4) local rotations per frame
    root_t: np.ndarray       # (F, J, 3) local translations per frame (BVH: only the root moves)
    fps: float

    def i(self, n):
        return self.names.index(n)

    def fk(self, lr=None, lt=None):
        lr = self.lr if lr is None else lr
        lt = self.root_t if lt is None else lt
        F, J = lr.shape[:2]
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

    def rest_world(self):
        wr, wp = self.fk(self.rest_r[None], self.off[None])
        return wr[0], wp[0]

    def bone_dir(self, k, child):
        """Rest model-space direction of joint k toward `child` (a joint name) or its end site."""
        wr, wp = self.rest_world()
        if child is not None:
            d = wp[self.i(child)] - wp[k]
        else:
            d = qrot(wr[k], self.end[k])
        return d / np.linalg.norm(d)


def read_bvh(path, first=None, last=None):
    tok = open(path).read().split()
    s = Source()
    s.names, s.parent, s.end = [], [], {}
    offs, chans = [], []
    stack = []
    i = 0
    cur = -1
    while tok[i] != "MOTION":
        t = tok[i]
        if t in ("ROOT", "JOINT"):
            s.names.append(tok[i + 1])
            s.parent.append(stack[-1] if stack else -1)
            cur = len(s.names) - 1
            i += 2
        elif t == "End":
            i += 2
            assert tok[i] == "{"
            assert tok[i + 1] == "OFFSET"
            s.end[cur] = np.array([float(x) for x in tok[i + 2:i + 5]]) * 0.01
            i += 6                       # { OFFSET x y z }
        elif t == "{":
            stack.append(cur)
            i += 1
        elif t == "}":
            stack.pop()
            i += 1
        elif t == "OFFSET":
            offs.append([float(x) for x in tok[i + 1:i + 4]])
            i += 4
        elif t == "CHANNELS":
            n = int(tok[i + 1])
            chans.append(tok[i + 2:i + 2 + n])
            i += 2 + n
        else:
            i += 1
    assert tok[i + 1] == "Frames:"
    nf = int(tok[i + 2])
    assert tok[i + 3] == "Frame" and tok[i + 4] == "Time:"
    dt = float(tok[i + 5])
    nch = sum(len(c) for c in chans)
    data = np.array(tok[i + 6:i + 6 + nf * nch], dtype=np.float64).reshape(nf, nch)
    a = 0 if first is None else first
    b = nf - 1 if last is None else last
    data = data[a:b + 1]
    F = data.shape[0]
    J = len(s.names)
    s.off = np.array(offs) * 0.01
    s.rest_r = np.tile([0, 0, 0, 1.0], (J, 1))
    s.lr = np.zeros((F, J, 4))
    s.root_t = np.tile(s.off[None], (F, 1, 1))
    c = 0
    for k, ch in enumerate(chans):
        q = np.tile([0, 0, 0, 1.0], (F, 1))
        for name in ch:
            col = data[:, c]
            c += 1
            if name.endswith("position"):
                s.root_t[:, k, "XYZ".index(name[0])] = col * 0.01
            else:
                q = qmul(q, qaxis(_AX[name[0]], np.radians(col)))
        s.lr[:, k] = q
    s.fps = round(1.0 / dt)
    s.first = a
    return s


def read_gltf_clip(path, clip):
    """One clip of a glTF file as a Source over the skin's joints and their ancestors."""
    g = Glb(path)
    sk = g.json["skins"][0]
    keep = set()
    for j in sk["joints"]:
        n = j
        while n >= 0:
            keep.add(n)
            n = g.parent[n]
    order = []

    def visit(n):
        order.append(n)
        for c in g.nodes[n].get("children", []):
            if c in keep:
                visit(c)
    for r in sorted(keep):
        if g.parent[r] < 0:
            visit(r)
    s = Source()
    s.names = [g.names[n] for n in order]
    s.parent = [order.index(g.parent[n]) if g.parent[n] in order else -1 for n in order]
    J = len(order)
    s.off = np.zeros((J, 3))
    s.rest_r = np.zeros((J, 4))
    for k, n in enumerate(order):
        t, r, _ = g.trs(n)
        s.off[k] = t
        s.rest_r[k] = qnorm(r)
    an = g.animations()[clip]
    times = None
    for d in an.values():
        for ts, _ in d.values():
            if times is None or len(ts) > len(times):
                times = ts
    F = len(times)
    s.lr = np.tile(s.rest_r[None], (F, 1, 1))
    s.root_t = np.tile(s.off[None], (F, 1, 1))
    for k, n in enumerate(order):
        d = an.get(n, {})
        if "rotation" in d:
            ts, v = d["rotation"]
            s.lr[:, k] = _sample_q(ts, v, times)
        if "translation" in d:
            ts, v = d["translation"]
            s.root_t[:, k] = np.stack([np.interp(times, ts, v[:, a]) for a in range(3)], axis=-1)
    s.fps = round((F - 1) / (times[-1] - times[0]))
    s.end = {}
    s.first = 0
    return s


def _sample_q(ts, v, times):
    from skel import qslerp
    out = np.zeros((len(times), 4))
    for n, t in enumerate(times):
        k = int(np.clip(np.searchsorted(ts, t) - 1, 0, len(ts) - 2)) if len(ts) > 1 else 0
        if len(ts) == 1:
            out[n] = v[0]
            continue
        u = np.clip((t - ts[k]) / (ts[k + 1] - ts[k]), 0, 1)
        out[n] = qslerp(v[k], v[k + 1], u)
    return qnorm(out)


__all__ = ["Source", "read_bvh", "read_gltf_clip", "qinv"]
