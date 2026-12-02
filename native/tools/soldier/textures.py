"""textures.py: the prints and cloths drawn by our own code (no photograph of any pattern) -> build/tex/*.png

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/textures.py

ERDL "lowland" (green-dominant) leaf pattern, from its published description: four colours (light green ground,
dark green, brown, black) in ragged leaf-like shapes, the black as thin branch / twig marks. The Mitchell cover's
green side: cloud-like splotches of dark green and brown with small light leaf marks on a mid green. Shapes are
band-limited fractal fields (power-law spectra, so the edges are ragged) thresholded at the coverage of each colour;
every texture tiles because it is built in the frequency domain on a torus. Colours are our estimates in sRGB
(no colour standard for the 1970s prints was found), checked against the 10 June 1980 photograph by eye.
"""
import os, sys
import numpy as np
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *  # noqa

TEX = os.path.join(BUILD, "tex"); os.makedirs(TEX, exist_ok=True)


def srgb(c):
    c = np.asarray(c, dtype=np.float64) / 255.0
    return c  # images are saved as sRGB bytes; we work in sRGB here


def field(N, mm_per_px, feature_mm, beta, seed, aniso=1.0, angle=0.0):
    rng = np.random.default_rng(seed)
    F = np.fft.fft2(rng.standard_normal((N, N)))
    kx = np.fft.fftfreq(N)[None, :] / mm_per_px; ky = np.fft.fftfreq(N)[:, None] / mm_per_px   # cycles per mm
    c, s = np.cos(angle), np.sin(angle)
    u = (kx * c + ky * s) * aniso; v = (-kx * s + ky * c) / aniso
    k = np.sqrt(u * u + v * v)
    k0 = 1.0 / feature_mm
    filt = 1.0 / (k * k + k0 * k0) ** (beta / 2) * np.exp(-(k * 3.0) ** 2)   # no detail finer than ~3 mm
    f = np.real(np.fft.ifft2(F * filt))
    return (f - f.mean()) / f.std()


def save(name, rgb, alpha=None):
    h, w = rgb.shape[:2]
    a = np.ones((h, w, 1)) if alpha is None else alpha[..., None]
    px = np.concatenate([np.clip(rgb, 0, 1), a], axis=2)[::-1]   # Blender images start at the bottom row
    im = bpy.data.images.new(name, w, h, alpha=True)
    im.colorspace_settings.name = "sRGB" if not name.endswith("_n") else "Non-Color"
    im.pixels.foreach_set(px.astype(np.float32).ravel())
    im.filepath_raw = os.path.join(TEX, name + ".png"); im.file_format = "PNG"; im.save()
    return im


def paint(layers, base, N):
    out = np.ones((N, N, 3)) * srgb(base)
    for mask, col in layers:
        out[mask] = srgb(col)
    return out


def q(f, cover):
    return f > np.quantile(f, 1 - cover)


# ---------------------------------------------------------------- ERDL lowland, 2048 px = 1100 mm (0.54 mm/px)
# Second pass, against the 10 June 1980 photograph (measured: k-means of four camouflage crops, findings "Second
# pass"): the photograph's print is darker and more contrasty than the first pass's, its light colour covers about a
# fifth of the cloth (ours had about two fifths) and is greyer, less yellow; its shapes are larger. Colours stay our
# estimates (no colour standard for the 1970s print was found; film and light shift the photograph's hues).
N, MM = 2048, 1100 / 2048
warp = field(N, MM, 54, 2.0, 11) * 0.35          # ragged edges: a fine field added before thresholding
dg = field(N, MM, 162, 3.2, 1, aniso=1.5, angle=0.5) + warp
br = field(N, MM, 126, 3.2, 2, aniso=1.6, angle=0.9) + warp
bk = field(N, MM, 126, 3.4, 3, aniso=1.4, angle=0.2)
bk_break = field(N, MM, 45, 2.5, 4)
black = (np.abs(bk) < np.quantile(np.abs(bk), 0.17)) & (bk_break > 0.0)
ERDL = dict(light=(112, 117, 88), dark=(50, 66, 48), brown=(82, 62, 44), black=(30, 29, 27))
erdl = paint([(q(dg, 0.60), ERDL["dark"]), (q(br, 0.32), ERDL["brown"]), (black, ERDL["black"])], ERDL["light"], N)
for k, c in ERDL.items():
    print("erdl", k, round(float((np.abs(erdl - srgb(c)).sum(-1) < 1e-6).mean()), 3))
save("erdl_c", erdl)

# ---------------------------------------------------------------- Mitchell cover, green side, 1024 px = 500 mm
N2, MM2 = 1024, 500 / 1024
cl = field(N2, MM2, 70, 3.0, 21, aniso=1.2) + field(N2, MM2, 15, 2.2, 22) * 0.4
br2 = field(N2, MM2, 45, 3.0, 23) + field(N2, MM2, 12, 2.2, 24) * 0.4
lf = field(N2, MM2, 12, 2.8, 25, aniso=1.3, angle=1.0)
MIT = dict(base=(104, 112, 62), dark=(50, 66, 36), brown=(96, 78, 48), leaf=(146, 150, 92))
mit = paint([(q(cl, 0.38), MIT["dark"]), (q(br2, 0.18), MIT["brown"]), (q(lf, 0.05), MIT["leaf"])], MIT["base"], N2)
save("mitchell_c", mit)

# ---------------------------------------------------------------- nylon webbing / duck: twill normal map, 512 px = 50 mm
N3 = 512
y, x = np.mgrid[0:N3, 0:N3] / N3
ph = (x + y) * 2 * np.pi * 70           # diagonal twill ribs, 1.4 per mm (repeat 0.7 mm across the diagonal)
h = np.sin(ph) + 0.25 * field(N3, 50 / N3, 2, 2.0, 31)
gx = np.roll(h, -1, 1) - np.roll(h, 1, 1); gy = np.roll(h, -1, 0) - np.roll(h, 1, 0)
nrm = np.stack([-gx * 0.6, gy * 0.6, np.ones_like(h)], -1); nrm /= np.linalg.norm(nrm, axis=-1, keepdims=True)
save("twill_n", nrm * 0.5 + 0.5)

# ---------------------------------------------------------------- second pass: the webbing's own maps, 1024 px = 200 mm
# A constant roughness made the pouches read as moulded plastic. Nylon duck: the twill (0.7 mm repeat), the yarn's
# irregularity, and over a few centimetres the cloth's uneven fading and handling marks: colour mottling (a few per
# cent), roughness 0.70-0.86 (the worn, fuzzed fibres rougher), occlusion in the weave's valleys.
N4, M4 = 1024, 200 / 1024
y, x = np.mgrid[0:N4, 0:N4] / N4
ph = (x + y) * 2 * np.pi * (200 / 0.7)
fz = field(N4, M4, 1.5, 2.0, 41)
h = 0.5 * np.sin(ph) + 0.35 * fz
gx = np.roll(h, -1, 1) - np.roll(h, 1, 1); gy = np.roll(h, -1, 0) - np.roll(h, 1, 0)
nrm = np.stack([-gx * 0.35, gy * 0.35, np.ones_like(h)], -1); nrm /= np.linalg.norm(nrm, axis=-1, keepdims=True)
save("web_n", nrm * 0.5 + 0.5)
mot = field(N4, M4, 45, 2.6, 42); wear = field(N4, M4, 12, 2.2, 43)
base = srgb((56, 58, 40))
save("web_c", base[None, None, :] * (1 + 0.045 * mot + 0.02 * wear)[..., None])
ao = 0.88 + 0.12 * (0.5 + 0.5 * np.sin(ph))
rough = np.clip(0.78 + 0.04 * mot + 0.03 * wear, 0.66, 0.9)
orm = np.stack([ao, rough, np.zeros_like(ao)], -1)
im_ = save("web_orm", orm)
print("textures written to", TEX)
