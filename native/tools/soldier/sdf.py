"""sdf.py: signed-distance modelling helpers (numpy) and a surface-nets mesher, shared by the boots and the pouches.

A part is written as a signed distance field on a regular grid (negative inside), combined with smooth unions, and
meshed by surface nets (one vertex per cell that the surface crosses, one quad per crossed grid edge): quads only,
closed, with no fixed topology to fight. A coarse grid gives the exported low mesh, a fine grid with the surface
detail (seams, overlays, creases) gives the high mesh whose normals are baked onto the low one.
"""
import numpy as np


def smin(a, b, k):
    """Polynomial smooth minimum (union with a fillet of about k)."""
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0.0, 1.0)
    return b + (a - b) * h - k * h * (1.0 - h)


def smax(a, b, k):
    return -smin(-a, -b, k)


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def noise3(P, scale, seed, n=7):
    """A cheap smooth 3D noise (sum of n plane waves in random directions), about unit variance, scale in metres."""
    rng = np.random.default_rng(seed)
    out = np.zeros(P.shape[:-1])
    for _ in range(n):
        d = rng.standard_normal(3); d /= np.linalg.norm(d)
        f = rng.uniform(0.7, 1.4) / scale
        out += np.sin((P @ d) * f * 2 * np.pi + rng.uniform(0, 2 * np.pi))
    return out * np.sqrt(2.0 / n)


def grid(lo, hi, h):
    """Grid points (nx, ny, nz, 3) covering the box lo..hi at spacing h, and its origin."""
    lo = np.asarray(lo, float); hi = np.asarray(hi, float)
    n = np.ceil((hi - lo) / h).astype(int) + 1
    ax = [lo[i] + h * np.arange(n[i]) for i in range(3)]
    X, Y, Z = np.meshgrid(*ax, indexing="ij")
    return np.stack([X, Y, Z], -1), lo


def surface_nets(D, origin, h):
    """Quad mesh of the zero level of D (nx, ny, nz; negative inside). The field must be positive on the grid's
    border. Returns (verts (N,3), quads (M,4)) with outward winding."""
    shp = np.array(D.shape)
    acc = np.zeros(tuple(shp - 1) + (3,)); cnt = np.zeros(tuple(shp - 1))
    edges = []
    for ax in range(3):
        s0 = [slice(None)] * 3; s1 = [slice(None)] * 3
        s0[ax] = slice(0, -1); s1[ax] = slice(1, None)
        d0 = D[tuple(s0)]; d1 = D[tuple(s1)]
        ch = (d0 < 0) != (d1 < 0)
        idx = np.argwhere(ch)
        a, b = d0[ch], d1[ch]
        t = a / (a - b)
        pos = idx.astype(float); pos[:, ax] += t
        o0, o1 = (ax + 1) % 3, (ax + 2) % 3
        for da in (0, -1):
            for db in (0, -1):
                c = idx.copy(); c[:, o0] += da; c[:, o1] += db
                ok = (c[:, o0] >= 0) & (c[:, o0] < shp[o0] - 1) & (c[:, o1] >= 0) & (c[:, o1] < shp[o1] - 1)
                np.add.at(acc, (c[ok, 0], c[ok, 1], c[ok, 2]), pos[ok])
                np.add.at(cnt, (c[ok, 0], c[ok, 1], c[ok, 2]), 1)
        edges.append((ax, idx, a < 0))
    vid = -np.ones(cnt.shape, np.int64)
    m = cnt > 0
    vid[m] = np.arange(m.sum())
    V = origin + (acc[m] / cnt[m][:, None]) * h
    Q = []
    for ax, idx, inside_low in edges:
        o0, o1 = (ax + 1) % 3, (ax + 2) % 3
        cells = []
        for da, db in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
            c = idx.copy(); c[:, o0] += da; c[:, o1] += db
            cells.append(c)
        ok = np.ones(len(idx), bool)
        for c in cells:
            ok &= (c[:, o0] >= 0) & (c[:, o0] < shp[o0] - 1) & (c[:, o1] >= 0) & (c[:, o1] < shp[o1] - 1)
        q = np.stack([vid[c[ok, 0], c[ok, 1], c[ok, 2]] for c in cells], 1)
        flip = ~inside_low[ok]
        q[flip] = q[flip][:, ::-1]
        Q.append(q)
    Q = np.concatenate(Q)
    Q = Q[(Q >= 0).all(1)]
    return V, Q
