# LVTP-7 references (ngc/native-roster-ground)

Pinned vehicle: **LVTP-7, US Marine Corps, 1980** (the original LVT7 family as fielded in 1972, before the LVT7A1
service-life extension of 1982-86: no smoke grenade launchers, no Mk 19 / up-gunned weapon station, the M85 .50 in the
cupola-turret, recessed headlights in the bow plate). The report below describes exactly that vehicle in 1978.

| File | Source / URL | Licence | Shows |
|---|---|---|---|
| brl-tr02083-fig2-coordinates.jpg | Murray A. Schmoke, Carl Crisco, "A Combinatorial Geometry Computer Description of the US Marine Corps Landing Vehicle, Tracked, Personnel, LVTP-7", Technical Report ARBRL-TR-02083, US Army Ballistic Research Laboratory, Aberdeen Proving Ground, June 1978, 320 pp.; DTIC ADA057756. Scan: https://archive.org/details/DTIC_ADA057756 (page images n12). Fig. 2 | US government work, "Approved for public release; distribution unlimited": public domain | the three views with the BRL frame (x forward from the sprocket centre, y left, z up from the ground) |
| brl-tr02083-fig6-side-deskewed.jpg | same, fig. 6 "Computer Drawing of the Left Side View of the LVTP-7" (page 18, scan n17), page rotated 90 deg, deskewed -0.443 deg (the six road-wheel hubs level), cropped | PD | left side: tracer input |
| brl-tr02083-fig7-top-deskewed.jpg | same, fig. 7 top view (page 19, n18), rotated 90 deg, deskewed +0.245 deg (the hull sides level) | PD | top: tracer input |
| brl-tr02083-fig8-front.jpg, -rear.jpg | same, fig. 8 front and rear views (page 20, n19) | PD | front: tracer input; rear: ramp, troop door, water-jet outlets |
| brl-tr02083-fig11-interior-top.jpg, fig12-interior-side.jpg | same, figs. 11, 12 (pages 23, 24) | PD | the 25 seated troops, the fuel cell, the water propulsion units |

Measured, not stored (also PD, same report): **Appendix B, Table B-I, the solid table** (coordinates in mm, read from
the page images; the solid numbers are cited in `native/crates/ngc-models-ground/src/lvtp7model.rs` `lv`): road
wheels 802-857 (left) and 750-776 (right, 107.78 mm aft of the left), sprocket 784-791, idler 792-798, benches and
seats 222-253, the 25 troops 254-503 (10 solids each: head ELL1, torso, hips REC, arms, legs), turret ring and cupola
504-508, the .50's stock and barrel 510-511, the hatches 518-528. **Table II** (moments): CG x -2367.23, y 23.54,
z 1224.61 mm; mass 22,874 kg estimated, 23,654 kg (52,148 lb) actual; inertias about the CG 121,069 / 401,793 /
441,336 kg m2 (x / y / z).

Also read (DTIC via archive.org, PD): **ADA111447**, Davidson Laboratory R-2167, "The Water Performance of Single and
Coupled LVTP-7's with and without Bow Plane Extension" (Nov. 1980): water speed 7.0 mph at 2700 rpm (torque limited,
full rack), bow swamping from about 6 mph, freeboard (coupled pair, static) bow 25-37 in, stern 26-38 in.
**ADA148116 / ADA159442** (Required Operational Capability, LVT7A1 product improvement, 1984-85): the LVT7 family was
fielded in 1972 for a 10-year life; LVT7A1 requirements (land 25 mph average on hard level terrain, 8 mph water,
36 in wall, 8 ft trench, 16 in ground clearance, length not over 26 ft 9 in).

Searched without a usable result (2026-11-17): the operator's manual TM 09674A-10 (USMC, not on archive.org;
the Marine Corps publications site is closed to the public); a Wikimedia Commons LVTP-7 three-view (none);
the-blueprints.com LVTP-7 drawings (copyrighted, low resolution free: not used).

## Calibration notes (tools/blueprint/lvtp7/*.config.json)
- Side (fig. 6): the six left road-wheel hub centres (circle fits) against their solid-table x by least squares:
  265.21 px/m, residuals <= 1.5 px (5.6 mm); sprocket x 0 at px 542.19; ground at px 925.65 (the hub row 819.5 plus
  400.26 mm). The wheel spacing of the drawing confirms the solid table's stagger: left wheel 6 at -4647.38 mm.
- Top (fig. 7): across at the side view's 265.21 px/m: the driver's and the troop commander's hatch centres then read
  0.9313 and 1.136 m off the centre line (solid table: 0.9303, 1.1351); along 266.08 px/m so that bow and stern fall on
  the side view's (the page scanned 0.33 % long), anchored on the bow-section bulkhead line (top px 1128.5 = side
  z -0.461).
- Front (fig. 8): the figure has no scale and its front and rear plots disagree by 4 % in width (a perspective plot
  or separate scaling); 262.0 px/m = the mean of the hull width against the top view and the height over the turret
  against the side view. The front plot's right track edge reads 8 cm in from the left one (the rear plot's are
  symmetric): kept as drawn.
- Widths: the drawing gives 3.326 m over the hull (median, after half), 3.36 m over the rub strips forward and 3.42 m
  over the turret ring's overhang; a published 128.72 in (3.27 m, afvdatabase.com, source not given) is 1.7 % less.
  The drawing is kept (the blueprint rule: trust the drawing, record both).
