"""dump_preview.py: the crate's pose dump (examples/posedump.rs) -> preview.glb + weapons.json for render_pose.py.

  ~/.local/share/ngc1980/blender-python native/tools/soldier/dump_preview.py DUMP.json OUTDIR
The placement (feet and heading) is baked into the Root joint, so the renders follow him.
"""
import os, sys, json
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from skel import Skeleton, qmul, qaxis, qrot, qinv
from gltfio import write_with_animations
from skel import ASSETS

d = json.load(open(sys.argv[1]))
out = sys.argv[2]
os.makedirs(out, exist_ok=True)
SK = Skeleton()
root = SK.i("Root")
anims, weapons = [], {}
for name, clip in d.items():
    fr = clip["frames"]
    n = len(fr)
    R = np.array([f["r"] for f in fr])           # (n, J, 4)
    P = np.array([f["p"] for f in fr])
    at = np.array([f["at"] for f in fr])
    yaw = np.array([f["yaw"] for f in fr])
    yq = qaxis(np.tile([0, 1.0, 0], (n, 1)), yaw)
    R[:, root] = qmul(yq, R[:, root])            # Root's parent is the identity: its local is its world
    rootT = at + qrot(yq, np.tile(SK.t[root], (n, 1)))
    chans = {}
    for k in range(len(SK)):
        chans[SK.nodes[k]] = {"rotation": R[:, k]}
    chans[SK.nodes[root]]["translation"] = rootT
    chans[SK.nodes[SK.i("pelvis")]]["translation"] = P
    times = np.arange(n) / 60.0
    if n == 1:
        times = np.array([0, 1 / 60.0])
        for c in chans.values():
            for k2 in c:
                c[k2] = np.repeat(c[k2], 2, axis=0)
    anims.append((name, times, chans))
    weapons[name] = [dict(q=f["wq"], o=f["wo"]) for f in fr]
write_with_animations(os.path.join(ASSETS, "soldier.glb"), os.path.join(out, "preview.glb"), anims)
json.dump(weapons, open(os.path.join(out, "weapons.json"), "w"))
print("preview", out, list(d.keys()))
