"""Shared constants and helpers for the arms pipeline (run inside Blender's Python: ~/.local/share/ngc1980/blender-python).

The subject (docs/ngc1980/findings/native-arms.md, part 0): the US Army's M21 sniper rifle (an accurized M14 National
Match rifle) with the Adjustable Ranging Telescope II on its spring-loaded side mount, as the Army had it around 1980.

THE WEAPON'S FRAME (every number below, every socket in arms.json):
  metres; the bore axis is the line y = 0, x = 0; the muzzle points to -Z (as the soldier faces -Z); +Y up; +X to the
  rifle's right (the side of the operating-rod handle); z = 0 is the plane of the butt plate's rearmost point.
  In Blender we build Z-up with the muzzle toward +Y, so that Blender's glTF exporter (Z-up -> Y-up, Blender +Y -> glTF
  -Z) writes the frame above:   blender (x, y, z) = (X, -Z, Y).   Station s (m forward of the butt plate) = blender y.
Every dimension is a named constant with its source; "est." marks an estimate with its reasoning.
"""
import json, math, os
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
SRC = os.path.join(ROOT, "native", "tools", "blueprint", "src", "arms")     # gitignored downloads and build
BUILD = os.path.join(SRC, "build")
ASSETS = os.path.join(ROOT, "native", "assets", "arms")
REF = os.path.join(ROOT, "docs", "ngc1980", "reference", "m14")
EVID = os.path.join(ROOT, "docs", "ngc1980", "evidence", "native-arms")
for d in (BUILD, ASSETS, EVID):
    os.makedirs(d, exist_ok=True)

IN = 0.0254
LB = 0.45359237

# ---------------------------------------------------------------- the rifle (TM 9-1005-223-10, March 1972, para 1-6a;
# FM 23-8, May 1965, para 4; FM 23-10 (1994) app. B for the M21's differences)
OVERALL = 44.3 * IN          # 1.1252 m, "Length w/flash suppressor 44.3 in" (TM -10 1-6a; FM 23-8: 44 1/4 in)
BARREL = 22.0 * IN           # 0.5588 m, "Length of barrel 22 in" (TM -10 1-6a), breech face to muzzle
MASS_RIFLE = 9.1 * LB        # 4.13 kg "Weight w/equipment 9.1 lb" (TM -10) (empty magazine, sling, cleaning kit)
CAP = 20                     # "Magazine cartridge capacity 20 rd" (TM -10)
RPM = 750                    # "Rate of fire semi-auto/automatic 1-750 rpm" (TM -10); the M21 is semi-automatic only
SIGHT_CLICK_MOA = 1.0        # FM 23-8 para 4: one click moves the strike 0.7 cm at 25 m (0.96 MOA)
TRIGGER_PULL_LB = (4.5, 4.75)   # FM 23-10 B-1d: the M21's reworked trigger

# The silhouette and the stations come from the trace (trace.py: the Armemuseum photograph, public domain, scaled by
# OVERALL); the cross-section widths are estimates from the top photograph (Springfield Armory NHS, public domain) and
# the parts' own figures, marked in DIMS.
BORE_DIA = 0.00762
BARREL_MUZZLE_DIA = 0.0150   # est. from the trace (the light barrel at the front band ~0.6 in)
FLASH_SUPP_DIA = 0.0222      # trace: 0.85-0.9 in across the suppressor's body
FLASH_SUPP_LEN = 0.0905      # trace
RECEIVER_W = 0.0300          # est.: 1.18 in across the receiver's walls (top photograph scaled by the bolt's lugs)
STOCK_W_GRIP = 0.0390        # est.: the wrist, top photograph
STOCK_W_BUTT = 0.0430        # est.: the butt plate is 1.7 in wide (top photograph at the butt)
FORE_W = 0.0480              # est.: the fore-end at the magazine well, 1.9 in

# ---------------------------------------------------------------- the telescope (TC 23-14 June 1989 para 2-3; FM 23-10
# app. B-7, B-8; the commercial 3-9x40 they were made from: est.)
MAG = (3.0, 9.0)             # "a commercially procured 3 to 9 variable power telescopic sight" (TC 23-14 2-3a)
CLICK_MOA = 0.5              # "These dials are graduated in .5 MOA increments" (TC 23-14 2-3b(3))
RANGE_CAM = (300.0, 900.0)   # "automatically adjust for the needed elevation at ranges of 300 to 900 meters" (2-3d)
ZERO = 300.0                 # "The ART scope should be zeroed at 300 meters" (2-3e)
RETICLE_ART2_POST = 1.0      # "posts represent 1 meter at the target's distance" (FM 23-10 B-8a(4))
RETICLE_ART2_DOT = 30 * IN   # "two dots ... 30 inches to the left and 30 inches to the right of the vertical line"
RETICLE_ART1_STADIA = (15 * IN, 30 * IN)   # ART I: 15 in above / below, 30 in left / right (B-8a(4))
OBJECTIVE = 0.040            # est.: 40 mm clear aperture (the period's commercial 3-9x40)
TUBE_DIA = 1.0 * IN          # the commercial one-inch tube (est.: the rings in TC 23-14 fig. 2-15 / 2-19)
EYE_RELIEF = 0.084           # est.: 3.3 in, typical of the period's 3-9x40 (no manual figure found)
FOV_FT_100YD = (34.0, 13.0)  # est.: 3x and 9x, typical of the period's 3-9x40 (no manual figure found)
SCOPE_LEN = 0.312            # trace of the M21 side photograph (US Army, 1980s, public domain), est. +- 10 mm


def fov_rad(ft_at_100yd):
    """True field of view (full angle, rad) from feet at 100 yards."""
    return 2.0 * math.atan(ft_at_100yd * 0.5 / 300.0)


def bl(X, Y, Z):
    """The weapon's glTF frame -> Blender (x, y, z)."""
    return (X, -Z, Y)


def save_json(path, obj):
    with open(path, "w") as f:
        json.dump(obj, f, indent=1)


def load_json(path):
    with open(path) as f:
        return json.load(f)
