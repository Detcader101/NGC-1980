# PBR Mk II references (ngc/native-roster-ground)

Pinned boat: **PBR Mk II (PBR 31 Mk 2), US Navy**, as built by United Boatbuilders (Uniflite) from 1967 and as the
Navy still operated it in 1980 (the Naval Reserve's river/special boat units after Vietnam): twin Detroit Diesel 6V-53N,
twin Jacuzzi 14YJ water jets, the twin .50 forward in its tub, an M60 aft, the canvas canopy and the radome mast.

| File | Source / URL | Licence | Shows |
|---|---|---|---|
| navships-0905-074-9010-fig2-1-sheet2-profile.jpg | NAVSHIPS 0905-074-9010 "Operation and Service Instructions for River Patrol Boat PBR31 MK2", Department of the Navy, publication 1 Dec. 1967, change 1 15 Mar. 1968 (contract N00024-68-C-0253, United Boatbuilders), fig. 2-1 "River Patrol Boat, Exterior Outline (Sheet 2 of 2)", manual p. 2-3. From the archive.org item "USN PBR Drawings, Documentation, And Photos" (https://archive.org/details/usnpbrdrawingsdocumentationandphotos, uploaded by Joel Leavitt, marked Public Domain Mark 1.0), the PDF rendered with pdf.js at 4x and cropped | US government work, no distribution statement printed: public domain | profile: tracer input |
| navships-0905-074-9010-fig2-1-sheet1-plan.jpg | same manual, fig. 2-1 sheet 1 of 2 (p. 2-2) | PD | plan: tracer input |

Measured, not stored (same manual, PD): Table 1-1 (length 31 ft 11 in, beam 11 ft 7 in, heights from the baseline:
bridge 7 ft 10 in, canopy 9 ft 9 in, 4 ft 6 in to the decking), 1-2 (hard chine, shallow V aft to a pronounced V
forward, fiberglass), 1-3 (16,400 lb hoisting weight fully loaded without crew; 2 ft static draft fully loaded),
Table 1-2 (2,800 rpm; 220 hp engine, 205 hp pump), 1-5 (the propulsion: 2 x Detroit Diesel 6V-53N, 2 x Jacuzzi 14YJ
water jets; steering and reversing by the jets' nozzles and reverse gates).

**Not used** (the same archive.org item): the Mk 2 engineering drawings (outboard profile 2490810, lines and offsets
2490808, curves of form 2490809, structural arrangement 2490812 ...) carry JEDMICS markings of 2 June 2011:
"DISTRIBUTION STATEMENT D: Distribution authorized to DoD and DoD contractors only; Critical Technology" and an
export-control warning. The uploader states they were released to him; the documents themselves say otherwise, so
they are neither stored nor measured here. The hull's sections (the lines plan) are therefore estimated (pbrmodel.rs
`chine_hw`).

## Calibration notes (tools/blueprint/pbr/pbr.config.json)
- Profile: 254.0 px/m from Table 1-1's 31 ft 11 in over the drawn hull (stern px 375 to stem px 2846 at 4x); the
  baseline (the keel's lowest point) at py 1711. Check: the canopy's top reads 2.966 m against Table 1-1's 9 ft 9 in
  (2.972 m): -0.2 %.
- Plan: its tip and stern put at the same 9.728 m: 251.85 px/m (the plan page reads 0.9 % smaller). The plan's
  outline is then 3.69 m wide over the rub rails; Table 1-1 gives 11 ft 7 in (3.531 m) beam, Navypedia 3.60 m. The
  drawing is kept (recorded: +4.5 % on the table's beam).
