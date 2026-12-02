"""Shared helpers for the soldier-body pipeline (run inside Blender's Python: ~/.local/share/ngc1980/blender-python).

Coordinates: MakeHuman files are Y-up decimetres, facing +Z. We build in Blender Z-up metres with the figure FACING +Y,
so that Blender's glTF exporter (Z-up -> Y-up, Blender +Y -> glTF -Z) writes him Y-up, facing -Z (SOLDIER.md).
  blender = (-x, z, y) * 0.1   (a 180-degree turn about the vertical from MakeHuman's own Blender orientation)
"""
import json, os, re
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
SRC = os.path.join(ROOT, "native", "tools", "blueprint", "src", "soldier-body")
BUILD = os.path.join(SRC, "build")
ASSETS = os.path.join(ROOT, "native", "assets", "soldier")
EVID = os.path.join(ROOT, "docs", "ngc1980", "evidence", "native-soldier-body")
for d in (BUILD, ASSETS, EVID):
    os.makedirs(d, exist_ok=True)

# --- the body we build: ANSUR 1988 men, 50th percentile (findings part 3c of native-soldier.md; mm) -------------
ANSUR50 = dict(stature=1756, acromion_h=1442, cervicale_h=1518, crotch_h=835, knee_h=503, iliocristale_h=1072,
               trochanterion_h=926, biacromial=397, bideltoid=491, chest_circ=986, chest_breadth=320, chest_depth=242,
               waist_circ=833, hip_breadth=341, neck_circ=408, head_circ=567, head_len=197, head_breadth=152,
               upperarm=340, forearm=269, hand_len=193, hand_breadth=90, foot_len=269, foot_breadth=100, span=1820)

# MakeHuman macro mix for a young male infantryman (see findings "The base body").
MACRO = {
    "caucasian-male-young": 1.0,
    "universal-male-young-averagemuscle-averageweight": 0.7,
    "universal-male-young-maxmuscle-averageweight": 0.3,   # muscle 0.65 on MakeHuman's 0..1 slider
    "male-young-averagemuscle-averageweight-idealproportions": 0.5,
}


def mh_to_bl(p):
    p = np.asarray(p, dtype=np.float64)
    return np.stack([-p[..., 0], p[..., 2], p[..., 1]], axis=-1) * 0.1


def read_obj(path):
    """Positions (N,3), uvs (M,2), faces [(vidx list, uvidx list, group)]: keeps file order (the targets' indices)."""
    V, T, F, g = [], [], [], None
    for line in open(path, encoding="utf-8", errors="replace"):
        if line.startswith("v "):
            V.append([float(x) for x in line.split()[1:4]])
        elif line.startswith("vt "):
            T.append([float(x) for x in line.split()[1:3]])
        elif line.startswith("g "):
            g = line.split(None, 1)[1].strip()
        elif line.startswith("f "):
            vi, ti = [], []
            for c in line.split()[1:]:
                a = c.split("/")
                vi.append(int(a[0]) - 1)
                ti.append(int(a[1]) - 1 if len(a) > 1 and a[1] else -1)
            F.append((vi, ti, g))
    return np.array(V), np.array(T) if T else np.zeros((0, 2)), F


def read_target(path):
    idx, d = [], []
    for line in open(path):
        if line[:1].isdigit():
            a = line.split()
            idx.append(int(a[0])); d.append([float(a[1]), float(a[2]), float(a[3])])
    return np.array(idx, dtype=np.int64), np.array(d).reshape(-1, 3)


def read_mhclo(path):
    """Returns dict with refs (K,3) int, w (K,3), off (K,3), scales [(a,b,dist) for x,y,z], delete_verts."""
    out = {"refs": [], "w": [], "off": [], "delete": []}
    mode = None
    for line in open(path, encoding="utf-8", errors="replace"):
        s = line.strip()
        if not s or s.startswith("#"):
            continue
        a = s.split()
        if a[0] in ("x_scale", "y_scale", "z_scale"):
            out[a[0]] = (int(a[1]), int(a[2]), float(a[3])); continue
        if a[0] == "verts":
            mode = "verts"; continue
        if a[0] == "delete_verts":
            mode = "delete"; continue
        if re.match(r"^-?\d", a[0]) and (len(a) == 9 and "." in s or (mode == "verts" and len(a) == 1)):
            if len(a) == 1:
                out["refs"].append([int(a[0])] * 3); out["w"].append([1, 0, 0]); out["off"].append([0, 0, 0])
            else:
                out["refs"].append([int(x) for x in a[:3]]); out["w"].append([float(x) for x in a[3:6]])
                out["off"].append([float(x) for x in a[6:9]])
        elif mode == "delete" and re.match(r"^\d", a[0]):
            for m in re.finditer(r"(\d+)\s*-\s*(\d+)|(\d+)", s):
                if m.group(3):
                    out["delete"].append(int(m.group(3)))
                else:
                    out["delete"] += list(range(int(m.group(1)), int(m.group(2)) + 1))
        elif re.match(r"^[a-z_]+$", a[0]):
            mode = None
    for k in ("refs", "w", "off"):
        out[k] = np.array(out[k])
    return out


def fit_mhclo(clo, base_mh):
    """MakeHuman's proxy fitting (proxy.py): barycentric on three base vertices + offset scaled per axis (MH units)."""
    sc = []
    for ax, key in enumerate(("x_scale", "y_scale", "z_scale")):
        a, b, dist = clo[key]
        sc.append(abs(base_mh[a, ax] - base_mh[b, ax]) / dist)
    r, w = clo["refs"], clo["w"]
    p = (base_mh[r[:, 0]] * w[:, :1] + base_mh[r[:, 1]] * w[:, 1:2] + base_mh[r[:, 2]] * w[:, 2:3])
    return p + clo["off"] * np.array(sc)


def save_json(path, obj):
    with open(path, "w") as f:
        json.dump(obj, f, indent=1, sort_keys=False)


def mh_final(p, ground_mp):
    """MakeHuman units -> the build's final frame (Z up, metres, facing +Y, soles at z = 0)."""
    p = np.asarray(p)
    q = np.stack([p[..., 0], -p[..., 2], p[..., 1]], axis=-1) * 0.1
    q[..., 2] -= ground_mp
    q[..., 0] *= -1; q[..., 1] *= -1
    return q
