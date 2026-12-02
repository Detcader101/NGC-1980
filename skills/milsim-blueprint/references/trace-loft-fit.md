# Trace, loft, measure: building a hull to its drawing

Read this when the subject has a body that can be lofted from a three-view: an aircraft fuselage, a hull, a turret, a helmet shell. The scripts in `scripts/` are the JS versions (Node, headless Chrome); a Rust project keeps the same three steps in its own code (in NGC-1980: `ngc-models-*` `stationtable.rs`, `loftsurf.rs`, `armorloft.rs`, the fit instrument in `tests/common/fit.rs`). Either way: **the trace is data committed beside the model, the model is generated from it, and the fit is a number a test pins.**

## Build to the drawing "to a T"

"Close" is not the bar. The model should sit on the drawing's lines everywhere. Boxy results come from building with
primitives and a few hand-placed sections. The workflow below is proven: NGC-1980's UH-1H went from "looks like a
Huey" to 98% silhouette overlap with the TM drawing in one pass. The tools are in `scripts/`; read their headers
before use.

### 5.1 Calibrate and trace: `scripts/trace3view.mjs`

- **Scale each view by its longest labelled dimension:** px/m = (pixel distance between the label's ends) / (the
  label in metres). Record the datum too (nose tip, ground line, hub station, centre line), and map it to your model
  frame once.
- **Write a config JSON** (format in the script header): per view, the scan window, the scale, the datum, a
  piecewise centre line that lies inside the body, and `exclude` station ranges for protrusions. Then run:
  `CHROME_PATH=<chrome> node scripts/trace3view.mjs config.json --debug sil.png`, from a project that has
  `puppeteer-core`.
- **How it works:**
  - it thresholds the line art (any colour);
  - it erases straight runs of 150 px or more: dimension and extension lines, the ground line, rotor blades lying
    across a view;
  - it closes 2 px gaps and floods the background from the border; the unreached area is the silhouette;
  - per column (or row), it keeps only the run through the body's centre line.
- **Check the debug image.** The silhouette is tinted blue: fix any leak or false fill before going on.
- **Mask protrusions by station range:** mast, wire cutters, antennas, cross-tube struts, exhaust stacks. They come
  out as nulls and get bridged later. Model those parts separately from their own views.
- **Rotor blades in the top view:** if a blade lies over one half, probe several offsets from the centre line
  (`probe`) and take the clean half. Stop the top trace where the blade covers the boom (`zMax`).
- **When a dimension label disagrees with the drawing it annotates** (it happens in TMs): trust the drawing, record
  both values, and cross-check with spec sheets (museum or Center of Military History fact sheets).
- **Commit the trace JSON with its source and calibration** next to the model, and generate the model from it,
  never from hand-copied numbers.

### 5.2 Loft: `scripts/loft.mjs` (engine-agnostic; returns typed arrays)

- **`sampler(trace.side, 'top' | 'bottom')`, `sampler(trace.top, 'hw')`, `frontSampler(trace.front)`:** profile
  functions with a ~0.1-0.15 m running median against pixel noise; masked nulls are bridged linearly.
- **`stationList(ranges, extra)`:**
  - 2-3.5 cm spacing where the curvature changes (nose, windscreen, boom root), 10-15 cm on constant sections;
  - `extra` puts stops exactly on features (door edges, frame lines);
  - expect 80-100 stations for a helicopter fuselage, plus separate tables for the doghouse/hump and fin.
- **Cross-sections are superellipse halves** joined at the widest line `ym`. The upper and lower exponents (nT / nB,
  2 = round, ~9 = boxy) come from the front view, plus two terms read from it:
  - `lean`: tumblehome, the sides leaning in toward the roof;
  - `crown`: the roof shoulders dropping.

  Without those two the cabin reads as a box.
- **Interpolation is a monotone cubic (Fritsch-Carlson):** smooth, with no overshoot, so constant sections stay
  exactly constant.
- **Normals come from the analytic surface**, so shading is smooth at any mesh density.
- **Openings:** drop quads with `keep(i, j)` and use `yToPhi` / `xToPhi` to place sills and door edges on the
  surface. Don't add boxes on top of the skin.
- **Texture coordinates:** `gridArrays(S, zs, phis, { uv: 'arc' })` gives arc-length UVs in metres: constant texel
  density, symmetric on both sides, seams on the top and keel centre lines.
  - The naive default (z / length, phi / 2π) **stretches textures** on the cabin and squashes them on the nose and
    boom; never ship it.
  - **Check with a checker texture first.** Then check every marking from outside on both sides and the top: text
    must never read mirrored (flip `mirrorLeft` if needed).

### 5.3 Measure: `scripts/fit.mjs`

- **Render silhouette masks** of the same parts you traced: flat black on white, from an orthographic camera framed
  to the drawing's calibration, so 1 mask px = 1 drawing px.
- **Run it:** `node scripts/fit.mjs trace.json --side s.png --top t.png --front f.png --length <m> --json fit.json`.
  Skip regions owned by other parts with its flags.
- **Targets per view:** IoU ≥ 0.97 and max edge gap ≤ about 1% of length. Fix the worst station it lists first, and
  repeat.
- **A residual gap that's a real unmodelled part** (a roof vent, a scoop) goes on the configuration table; don't
  fudge the loft to cover it.

### 5.4 The dev preview

Give the model's preview page these switches (NGC-1980's `dev/huey.html` is the example):
- `?ref=side|front|top`: an orthographic camera over the drawing at its calibration, with the drawing in red at
  adjustable opacity;
- `&sil=1`: the model as a flat translucent silhouette over it;
- `&mask=1`: the black-on-white body mask for fit.mjs.

The user can open the same page to watch progress live.

## Overlays and the photo side-by-side

- **Save `ref_side/front/top.png` overlays**, plus a before/after overlay pair whenever the shape changes.
- **Photo side-by-side** (`evidence/<branch>/proportions.png`, photo left, render right, same aspect):
  - First work out which side of the aircraft the photo shows (front-left or front-right), from the doors, the
    exhaust and the tail rotor.
  - Air-to-air photos usually need a **wider** FOV than you'd guess (30-46° vertical, not a telephoto 15°), because
    the perspective (big nose, small tail) is strong.
  - Match the pitch, bank and framing, and keep rotor blades out of frame.
  - Glass needs tint, a sky reflection and fresnel, or the nose reads as empty frames.
- **Compare ratios, not impressions:** nose depth / cabin length, windscreen height / nose depth. Correct anything
  more than 10% off, and recheck fit.mjs afterwards.
- **Settle configuration questions** (which side the tail rotor is on, mods fitted) with **dated** photos from the
  target year (Wikimedia Commons, DoD / DVIDS, museum walkarounds) plus the TM views, and log the evidence.
