# M60A3 TTS references (ngc/look-armor)

Pinned vehicle: **M60A3 TTS, US Army, USAREUR 1980** (3-64 Armor, 3rd Infantry Division, bumper B-21), MERDC
"Summer Verdant" four-colour pattern, T142 track, AN/VSS-1 searchlight, M239 smoke launchers, M19 cupola with M85.

| File | Source / URL | Licence | Shows |
|---|---|---|---|
| ms52223-sheet1.png | MS52223(AT) "Tank, Combat, Full Tracked: 105 mm Gun, M60A3 Passive", Military Standard, US Army Tank-Automotive Command, engineering drawing 8736945, approved 26 Aug 1985 (revised); procurement spec M60PD-T-62221. PDF mirrored at https://www.military-references.com/wp-content/uploads/books/tanks/usa/m60/M60A3_Original_mil_standard_drawing_blueprint_1985.pdf (from ASSIST, assistdocs.com, downloaded there 2013-06-11). Native 2496 x 3261 raster extracted with PyMuPDF; the PDF stores it flipped top-bottom: flipped back | US government work, **Distribution Statement A** (approved for public release; distribution unlimited): public domain | sheet 1: dimensioned side and front views (inches) |
| ms52223-sheet2.png | same, sheet 2 | PD | vehicle characteristics: weight 114,000 lb, AVDS-1790-2CA 750 bhp, CD-850-6A, armament (M240 coax, M85, M68 105 mm), 63 rounds main gun, 940 x .50, 5950 x 7.62, crew 4, radios AN/VRC-12/46/64 |
| ms52223-sheet1-side.png, -front.png | crops of sheet 1, resampled vertically (scan anisotropy: side 4.192/4.227, front 4.182/4.253) so 1 px is isotropic; dev page overlay (also game/dev/ref/m60a3-ms52223-*.png) | PD | |
| ms52223-sheet1-traceable*.png | the same with non-outline marks whitened (tools/blueprint/m60a3/traceable.py) | PD | tracer input |

Not committed / measure-only:
- TM 9-2350-253-20P-1 (M60A3 hull, unit maintenance repair parts, 1989), https://www.military-references.com/wp-content/uploads/books/tanks/usa/m60/M60A3_Hull_Unit_Maintenance_and_Repair_Parts_and_Tools_TM-9-2350-253-20P-1_1989.pdf (PD; exploded views, not yet used: 4 MB, kept out of the repo).
- TM 9-2350-253-10 (operator's manual): not found online; the crew-station figures (driver's panel, gunner's controls, M21 computer panel, cupola) still need it. DTIC ADA174006 cites it.
- AFVDB (afvdatabase.com/usa/m60.html, follows Hunnicutt "Patton"): copyrighted, numbers only (already cited in m60a3.js).

## Calibration notes
- Side view: 273-1/2 in hull = 1146.5 px (native x 876-2022.5) -> 4.192 px/in = 165.04 px/m; 261-5/8 track and 166-11/16
  first-to-last roadwheel read 0.0 %. Vertical: 82-9/16 in gun axis reads 4.227 px/in (+0.8 %): resampled.
- Front view: 143 in = 598 px -> 4.182 px/in; 129-3/16 and 136-3/8 read 4.257 / 4.249 px/in (+1.7 %): resampled.
- **The gun tube is drawn at half length**: the muzzle extension line is 13 in ahead of the hull front against the 98 in
  label, and the reversed muzzle 21 in past the rear against 51-1/2 in. The labels govern (trunnion to muzzle 168 in);
  the tube is left out of the silhouette fit.
- The turret centre line is drawn 2 in aft of its 113-1/2 in label (x 1360 vs 1351.8): the drawing is kept, both recorded.
- The front view's centre line through the gun is 1.8 in right of the midpoint of the 143 in extension lines.

## Dated photos (side-by-side)

| File | Source | Licence | Shows |
|---|---|---|---|
| photo-reforger82-left.jpg | "Left side view of M60A3 tank during Reforger 82", Bob Simons, 22 Sep 1982 (DoD), https://commons.wikimedia.org/wiki/File:Left_side_view_of_M60A3_tank_during_Reforger_82.jpg (downscaled to 1800 px) | Public domain (US government) | square left side, MERDC, thermal sleeve, mine-plow mounting at the nose, turret stowage, bustle rack |
| photo-df-st-83-05566.jpg | DF-ST-83-05566 "View of an M-60A3 tank from the 3rd Armored Division passing in front of Hofgut Eselsfürth", MSGT Don Sutherland, 26 Apr 1982 (DoD), https://commons.wikimedia.org/wiki/File:DF-ST-83-05566_View_of_an_M-60A3_tank_from_the_3rd_Armored_Division_passing_in_front_of_Hofgut_Eselsf%C3%BCrth_in_Germany.jpeg | Public domain | 3/4 front, USAREUR 1982 |
