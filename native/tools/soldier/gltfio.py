"""gltfio.py: a small glTF 2.0 binary reader / writer for the motion step (numpy only; no Blender needed).

Reads the nodes (TRS), the skin (joints, inverse bind matrices), the meshes' positions / joints / weights and the
animations (sampler input times and outputs per node path); writes a copy of a GLB with extra animations (the preview
files the pose renders load). Quaternions are glTF's (x, y, z, w) throughout.
"""
import json, struct
import numpy as np

CT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
NC = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Glb:
    def __init__(self, path):
        b = open(path, "rb").read()
        assert b[:4] == b"glTF", path
        n = struct.unpack("<I", b[12:16])[0]
        self.json = json.loads(b[20:20 + n])
        o = 20 + n
        self.bin = b""
        if o < len(b):
            m = struct.unpack("<I", b[o:o + 4])[0]
            self.bin = b[o + 8:o + 8 + m]
        self.nodes = self.json["nodes"]
        self.names = [nd.get("name", f"node{i}") for i, nd in enumerate(self.nodes)]
        self.parent = [-1] * len(self.nodes)
        for i, nd in enumerate(self.nodes):
            for c in nd.get("children", []):
                self.parent[c] = i

    def accessor(self, i):
        a = self.json["accessors"][i]
        bv = self.json["bufferViews"][a["bufferView"]]
        dt = np.dtype(CT[a["componentType"]])
        k = NC[a["type"]]
        off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        stride = bv.get("byteStride", 0)
        cnt = a["count"]
        if stride and stride != dt.itemsize * k:
            rows = [np.frombuffer(self.bin, dt, k, off + r * stride) for r in range(cnt)]
            arr = np.array(rows)
        else:
            arr = np.frombuffer(self.bin, dt, cnt * k, off).reshape(cnt, k)
        if a.get("normalized"):
            arr = arr.astype(np.float64) / np.iinfo(dt).max
        return arr

    def trs(self, i):
        nd = self.nodes[i]
        t = np.array(nd.get("translation", [0, 0, 0]), dtype=np.float64)
        r = np.array(nd.get("rotation", [0, 0, 0, 1]), dtype=np.float64)
        s = np.array(nd.get("scale", [1, 1, 1]), dtype=np.float64)
        return t, r, s

    def node(self, name):
        return self.names.index(name)

    def animations(self):
        """{name: {node_index: {path: (times, values)}}}"""
        out = {}
        for an in self.json.get("animations", []):
            d = {}
            for ch in an["channels"]:
                s = an["samplers"][ch["sampler"]]
                d.setdefault(ch["target"]["node"], {})[ch["target"]["path"]] = (
                    self.accessor(s["input"])[:, 0].astype(np.float64), self.accessor(s["output"]).astype(np.float64))
            out[an.get("name", f"anim{len(out)}")] = d
        return out


def write_with_animations(src, dst, anims):
    """Copy the GLB at `src` to `dst`, replacing its animations by `anims`: [(name, times (F,), {node: {path: values}})]
    (values (F, 3) for translation / scale, (F, 4) for rotation). Used for preview renders only."""
    g = Glb(src)
    js = json.loads(json.dumps(g.json))
    blob = bytearray(g.bin)
    while len(blob) % 4:
        blob += b"\0"
    js["animations"] = []

    def add(arr, typ, minmax=False):
        arr = np.ascontiguousarray(arr, dtype=np.float32)
        off = len(blob)
        blob.extend(arr.tobytes())
        while len(blob) % 4:
            blob.extend(b"\0")
        js["bufferViews"].append({"buffer": 0, "byteOffset": off, "byteLength": arr.nbytes})
        acc = {"bufferView": len(js["bufferViews"]) - 1, "componentType": 5126, "count": int(arr.shape[0]), "type": typ}
        if minmax:
            acc["min"] = [float(arr.min())]
            acc["max"] = [float(arr.max())]
        js["accessors"].append(acc)
        return len(js["accessors"]) - 1

    for name, times, chans in anims:
        ti = add(np.asarray(times).reshape(-1, 1), "SCALAR", True)
        an = {"name": name, "samplers": [], "channels": []}
        for nodei, paths in chans.items():
            for path, vals in paths.items():
                vi = add(vals, "VEC4" if path == "rotation" else "VEC3")
                an["samplers"].append({"input": ti, "output": vi, "interpolation": "LINEAR"})
                an["channels"].append({"sampler": len(an["samplers"]) - 1, "target": {"node": int(nodei), "path": path}})
        js["animations"].append(an)
    js["buffers"][0]["byteLength"] = len(blob)
    jb = json.dumps(js, separators=(",", ":")).encode()
    while len(jb) % 4:
        jb += b" "
    out = bytearray(b"glTF" + struct.pack("<II", 2, 12 + 8 + len(jb) + 8 + len(blob)))
    out += struct.pack("<I", len(jb)) + b"JSON" + jb
    out += struct.pack("<I", len(blob)) + b"BIN\0" + bytes(blob)
    open(dst, "wb").write(bytes(out))
