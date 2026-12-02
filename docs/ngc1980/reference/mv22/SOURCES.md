# MV-22B Osprey (RUNAWAY seized unit): reference sources

Model: `game/js/units/air/rotary/mv22model.js`.

| File | What | Source | Licence |
|---|---|---|---|
| `nps-1990-v22-three-view-p97.png` | V-22 three-view (top, front, side) with the aircraft characteristics: spread length 57 ft 4 in, width 84 ft 7 in (rotors turning), height 22 ft 7 in; folded length 62 ft 7 in, width 18 ft 5 in, height 18 ft 1 in. Rendered at 400 dpi from p. 97 (PDF page 111) | Naval Postgraduate School thesis "The V-22 tilt rotor, a comparison with existing Coast Guard aircraft" (Mahan, 1990), Appendix A: "diagrams extracted from V-22 Program Office and Bell-Boeing tilt rotor publications"; Commons file "The V-22 tilt rotor, a comparison with existing Coast Guard aircraft. (IA v22tiltrotorcomp00maha).pdf" | Commons: public domain (US Navy NPS thesis). The figure reproduces Program Office / Bell-Boeing diagrams: used to measure only |
| (not saved) | "Planning flight training for the transition to the V-22 Osprey" (NPS thesis): no dimensioned drawing (fig. 2 is a photograph), specification table only | Commons, PD | - |

## Dimension table (measured 2026-10-30, ngc/look-units)

The figure's views are on slightly different scales (each calibrated on its own): side 35.7 px/m (57 ft 4 in nose to
tail = 624 px), top 36.5 px/m and front 35.9 px/m (the rotor shaft spacing 84 ft 7 in - 38 ft = 14.2 m = 518 / 510 px).
At ~36 px/m one pixel is ~3 cm and the line weight is 3-5 px: readings are good to ~0.1-0.15 m. Model frame: z from the
rotor shafts (nacelle pivots) aft, y up from the CG, ground y = -2.22.

| Item | Drawing | Model before | Model after |
|---|---|---|---|
| Nose tip ahead of the shafts | 6.55 m (side 6.6, top 6.45) | 8.70 | 6.53 |
| Refuelling probe tip ahead of the shafts, side | 8.15 m (side 8.37, top 7.94), low right (y -1.24, x +0.47) | 10.3, high right | 8.1, low right |
| Windscreen | z -5.57 (base, y -0.18) .. -4.59 (top, y 0.81) | z -8.3 .. -7.1 | z -5.6 .. -4.6 |
| Cabin roof | y 1.03 (3.25 m over the ground) | 1.30 | 1.05 |
| Belly | y -1.72 (0.5 m over the ground) | -1.60 | -1.72 |
| Aft upsweep starts | z 3.9 | z 4.0 | z 3.9 |
| Tail cone end | z 8.4-8.7, y 0.24 .. 0.89 | z 8.9, y 0.92 .. 1.42 | z 8.55, y 0.30 .. 0.90 |
| Fins | z 8.44 (foot LE) .. 10.6 (TE), y -0.26 .. 3.33 (top 5.55 m over the ground; folded height 18 ft 1 in = 5.51 m) | z 6.6 .. 8.9, y 1.6 .. 4.8 (7.0 m over the ground) | z 8.44 .. 10.58, y -0.35 .. 3.3 |
| Horizontal tail | z 8.47 .. 10.94 (elevator hinge 9.65), y 0.9; span 5.6 m front view (and 18 ft 5 in folded width), 5.0 m top view | z 6.9 .. 9.0, y 1.55, span 5.8, skewed planform | z 8.47 .. 10.9, y 0.9, span 5.6 |
| Fuselage half width | 1.14-1.2 (top and front views) | 1.32 | 1.2 (aft 1.04-1.1: the top view's 2.1 m tail) |
| Wing top / bottom at x = ±1.67 | 1.58 / 1.0 (front view) | 2.2 / 1.6 | 1.6 / 1.04 |
| Wing top / bottom at x = ±6.13 | 1.85 / 1.29 (3.5 deg dihedral) | 2.3 / 1.8 | 1.8 / 1.3 |
| Nacelle (hover) lowest point | 1.3 m over the ground | 2.2 m | 1.43 m |
| Main gear track | 4.65 m (front view; nose gear 5.5 m ahead, mains 0.9 m behind the shafts: both views) | 3.9 m (5.6 / 1.0) | 4.64 m (5.6 / 1.0) |
| Rotor hub over the ground (hover) | 6.67 m by the side scale; 22 ft 7 in (6.88 m) overall height in the table | 6.02 m | 6.02 m (kept: mv22fm.js PIVOT / MAST) |
