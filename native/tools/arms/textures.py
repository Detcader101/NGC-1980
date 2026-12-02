"""textures.py: the rifle's surface maps, made by script (numpy; seeded, so a rebuild gives the same bytes).

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/arms/textures.py

Writes BUILD/tex/<set>_{c,n,orm}.png (colour sRGB; normal tangent space, OpenGL +Y; ORM = glTF's packing: R occlusion,
G roughness, B metallic). The meshes' UVs are in metres divided by each set's TILE (rifle.py), so every set has one
texel density everywhere.
  walnut   the M21's stock: "walnut and impregnated with an epoxy" (FM 23-10 B-1b): a dark red-brown open grain, the
           pores filled and the surface a satin (roughness 0.38-0.5); straight grain along the stock with a slow figure.
           Colour from the Armemuseum photograph's wood (sampled: sRGB ~ 92/48/30 dark to 150/86/55 light).
  park     parkerized (manganese phosphate) steel: a dark grey with a green cast, a fine crystalline speckle, rough
           0.55-0.75, metallic 0.35 (a phosphate film over steel reads half dielectric), edges brighter where worn (wear.py
           is not made: see Improvements).
  anod     the mount's black anodized aluminium and the telescope's dull black finish: near black, rough 0.42.
  web      the M1 cotton web sling, olive drab: a twill weave in the normal map.
"""
import os, sys
import numpy as np
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

TEX = os.path.join(BUILD, "tex")
os.makedirs(TEX, exist_ok=True)
TILE = {"walnut": (1.2, 0.3), "park": (0.12, 0.12), "anod": (0.1, 0.1), "web": (0.05, 0.05)}   # metres per texture (u, v)


def save(px, name, srgb):
    h, w = px.shape[:2]
    if px.shape[2] == 3:
        px = np.concatenate([px, np.ones((h, w, 1), np.float32)], 2)
    im = bpy.data.images.new(name, w, h, alpha=True)
    im.colorspace_settings.name = "sRGB" if srgb else "Non-Color"
    im.pixels.foreach_set(np.clip(px[::-1], 0, 1).astype(np.float32).ravel())
    im.filepath_raw = os.path.join(TEX, name + ".png"); im.file_format = "PNG"; im.save()
    bpy.data.images.remove(im)


def value_noise(h, w, cy, cx, rng):
    """Tileable value noise: a (cy, cx) random grid, smoothly (cubic) interpolated up to (h, w)."""
    g = rng.random((cy, cx)).astype(np.float32)
    def up(a, n, axis):
        c = a.shape[axis]
        t = np.arange(n) * c / n
        i0 = np.floor(t).astype(int); f = (t - i0).astype(np.float32); f = f * f * (3 - 2 * f)
        i1 = (i0 + 1) % c
        a0 = np.take(a, i0, axis); a1 = np.take(a, i1, axis)
        sh = [1, 1]; sh[axis] = n
        return a0 + (a1 - a0) * f.reshape(sh)
    return up(up(g, h, 0), w, 1)


def fbm(h, w, cy, cx, octaves, seed, gain=0.5):
    rng = np.random.default_rng(seed)
    out = np.zeros((h, w), np.float32); amp = 1.0; tot = 0.0
    for o in range(octaves):
        out += amp * value_noise(h, w, cy << o, cx << o, rng); tot += amp; amp *= gain
    return out / tot


def normal_from_height(hgt, strength, du, dv):
    """Tangent-space normal (OpenGL: green up = +v) from a height map in metres; du, dv = metres per texel."""
    gx = (np.roll(hgt, -1, 1) - np.roll(hgt, 1, 1)) / (2 * du)
    gy = (np.roll(hgt, 1, 0) - np.roll(hgt, -1, 0)) / (2 * dv)    # row 0 is the top (v = 1)
    n = np.stack([-gx * strength, -gy * strength, np.ones_like(gx)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return n * 0.5 + 0.5


def srgb_lin(c):
    c = np.asarray(c, np.float32) / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def lin_srgb(c):
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(np.maximum(c, 0), 1 / 2.4) - 0.055)


# ---------------------------------------------------------------- walnut: u along the stock (1.2 m), v around (0.3 m)
H, W = 512, 2048
du, dv = TILE["walnut"][0] / W, TILE["walnut"][1] / H
# the grain: rings cut at a shallow angle, so long bands along u whose phase wanders with a slow figure
fig = fbm(H, W, 3, 4, 4, 11)
warp = fbm(H, W, 6, 2, 3, 12)
v = np.linspace(0, 1, H, endpoint=False)[:, None].astype(np.float32)
rings = np.sin((v * 58.0 + warp * 2.2 + fig * 1.2 + 0.35 * fbm(H, W, 24, 6, 2, 16)) * 2 * np.pi)
late = np.clip(rings * 0.5 + 0.5, 0, 1) ** 3.0                      # the dark late wood, narrow
streak = fbm(H, W, 64, 3, 3, 13)                                   # long fine streaks along the grain
pores = (fbm(H, W, 128, 12, 2, 14) > 0.70).astype(np.float32)        # open pores, elongated along u, filled dark
t = np.clip(0.16 * late + 0.30 * (streak - 0.5) * 2 + 0.45 * (fig - 0.5) + 0.12 * pores + 0.42, 0, 1)
dark, light = srgb_lin([34, 17, 10]), srgb_lin([92, 48, 28])
col = (light[None, None] * (1 - t[..., None]) + dark[None, None] * t[..., None]) * (0.75 + 0.5 * fbm(H, W, 2, 5, 3, 15))[..., None]
save(lin_srgb(col), "walnut_c", True)
hgt = -0.00004 * late - 0.00003 * pores + 0.00001 * streak
save(normal_from_height(hgt, 1.0, du, dv), "walnut_n", False)
orm = np.stack([np.ones_like(t), 0.46 + 0.12 * pores + 0.06 * late, np.zeros_like(t)], -1)
save(orm, "walnut_orm", False)

# ---------------------------------------------------------------- parkerized steel (0.12 m square)
H = W = 512
du = dv = TILE["park"][0] / W
sp = fbm(H, W, 128, 128, 2, 21)                                   # crystalline speckle (~0.2 mm)
mott = fbm(H, W, 4, 4, 4, 22)                                      # a slow mottle of the finish
t = np.clip(0.6 * sp + 0.6 * (mott - 0.5), 0, 1)
base_a, base_b = srgb_lin([46, 49, 46]), srgb_lin([70, 72, 66])
col = base_a[None, None] * (1 - t[..., None]) + base_b[None, None] * t[..., None]
save(lin_srgb(col), "park_c", True)
save(normal_from_height(0.000012 * sp, 1.0, du, dv), "park_n", False)
save(np.stack([np.ones_like(t), 0.56 + 0.18 * (1 - sp) + 0.06 * mott, np.full_like(t, 0.35)], -1), "park_orm", False)

# ---------------------------------------------------------------- black anodized / the telescope's dull black (0.1 m)
H = W = 256
du = dv = TILE["anod"][0] / W
sp = fbm(H, W, 64, 64, 2, 31); mott = fbm(H, W, 4, 4, 3, 32)
col = np.ones((H, W, 3), np.float32) * srgb_lin([26, 27, 28])[None, None] * (0.9 + 0.2 * mott[..., None])
save(lin_srgb(col), "anod_c", True)
save(normal_from_height(0.000004 * sp, 1.0, du, dv), "anod_n", False)
save(np.stack([np.ones_like(sp), 0.40 + 0.08 * sp, np.full_like(sp, 0.15)], -1), "anod_orm", False)

# ---------------------------------------------------------------- olive drab web (0.05 m)
H = W = 256
du = dv = TILE["web"][0] / W
uu, vv = np.meshgrid(np.arange(W), np.arange(H))
twill = np.sin((uu + vv) * 2 * np.pi / 8.0) * 0.5 + 0.5                # a 2/2 twill's diagonal, 1.6 mm pitch
thread = np.sin(vv * 2 * np.pi / 4.0) * 0.5 + 0.5
fuzz = fbm(H, W, 32, 32, 3, 41)
t = 0.5 * twill + 0.2 * thread + 0.3 * fuzz
od_a, od_b = srgb_lin([62, 64, 40]), srgb_lin([96, 96, 62])
col = od_a[None, None] * (1 - t[..., None]) + od_b[None, None] * t[..., None]
save(lin_srgb(col), "web_c", True)
save(normal_from_height(0.00015 * twill + 0.00005 * thread, 1.0, du, dv), "web_n", False)
save(np.stack([0.85 + 0.15 * t, np.full_like(t, 0.9), np.zeros_like(t)], -1), "web_orm", False)
print("textures:", sorted(os.listdir(TEX)))
