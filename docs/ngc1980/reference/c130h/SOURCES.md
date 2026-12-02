# C-130H / KC-130R Hercules: reference sources

Subject: Lockheed KC-130R Hercules (USMC, C-130H airframe), as flown by VMGR-352 in 1980. The game's model:
`game/js/units/air/c130model.js` (exterior), `c130cockpit.js` (flight deck), `c130fm.js` (flight model).

## Drawings (licence: public domain)

| File | What | Source | Licence |
|---|---|---|---|
| `usaf-c130a-late-3view.png` | USAF technical-order three-view of the C-130A (late production, radome nose), every main dimension labelled: length 97 ft 9 in, span 132 ft 8 in, height 38 ft 4 in, tailplane 52 ft 8 in, wheelbase 29 ft 4 in, mains 5 ft apart, track 14 ft 3 in, nose wheel 11 ft 8 in behind the nose, dihedral 2 deg 31 min, prop 15 ft 1 in (the A's 3-blade), nose to prop plane 29 ft 11 in | Wikimedia Commons, "File:Lockheed C-130A Hercules (late) 3-view line drawing.png" (U.S. Air Force technical order figure) | Public domain (work of the U.S. military) |
| `usaf-c130a-late-3view-corrected.png` | the same, stretched vertically by 1.029 to undo the scan's squash (see below); side and front views used from it | made by `tools/blueprint/c130h/correct.mjs` | derived, public domain |
| `usaf-c130a-late-3view-corrected-top.png` | its top view rotated 90 deg clockwise (nose left) | `correct.mjs` | derived, public domain |

The C-130H shares the A's airframe outline (length, span, height, tailplane, gear geometry). It differs in engines
(T56-A-15) and props (Hamilton Standard 54H60, four blades, 13 ft 6 in). Those are modelled from the H's figures
(c130fm.js), not from this drawing.

Scan correction: the horizontal labels read exactly (97 ft 9 in gives 39.57 px/m; 132 ft 8 in gives 39.64 px/m). The
vertical ones read short: the 38 ft 4 in height by 3.0 %, the prop circle in the front view by 2.7 % (175 px tall
against 180 px wide), the top view's length by 3.4 %. `correct.mjs` stretches the image by 1.029 vertically, which
leaves a single scale for both axes. The 29 ft 11 in label is 1 % long after the correction. That label is the A's
prop plane.

## Photographs (licence: public domain)

| File | What | Source | Licence |
|---|---|---|---|
| `kc130r-vmgr252-harriers-1978.jpg` | KC-130R BuNo 160625, VMGR-252, refuelling two AV-8As out of MCAS Cherry Point, 1978-12-01 (Sgt. Cordova, USMC) | Wikimedia Commons, "File:KC-130R VMGR-252 refueling Harriers 1978.JPEG" | Public domain (work of the U.S. military) |

## Dimension table (model metres; the frame is c130model.js: x right, y up, nose -z, origin on the wing root's quarter chord, ground y -2.64)

| Item | Value | From |
|---|---|---|
| nose tip | z -12.78 | top view: root LE 11.55 m behind the nose, quarter chord at the root 12.78 |
| tail (cone end) | z 16.9 | side 17.0, top 16.74 |
| length | 29.79 m | label 97 ft 9 in |
| span | 40.44 m | label 132 ft 8 in |
| height | 11.66 m (fin cap y 9.02) | label 38 ft 4 in |
| fuselage roof / belly | y 1.97 / -2.10 | side view (traced) |
| fuselage half width (hold) | 2.22 m | top view (traced) |
| wing root LE / chord | z -1.23 / 4.93 m | top view |
| taper break | 5.75 m out | top view |
| wing tip LE / chord | z -0.89 / 2.13 m | top view |
| wing root upper / lower surface | y 2.13 / 1.30 | front view |
| dihedral (outer panels) | 2 deg 31 min | label |
| nacelles | x 5.08, 10.18 | top view |
| prop hubs | y 1.17 (3.81 m up) | front view |
| prop plane | z -3.55 | top view (side: -3.47) |
| nose wheel | z -9.05 | side view (label 11 ft 8 in to the nose; 3.73 m drawn) |
| main wheels | z -0.16 / 1.38, x +-2.17 | side view (29 ft 4 in, 5 ft); label 14 ft 3 in |
| sponsons | z -3.42 .. 3.8, y -0.05 .. -1.87, 2.68 m half width | side, top views |
| crew door | z -8.09 .. -7.34 | side view |
| para doors | z 4.39 .. 5.35, y -1.79 .. 0.33 | side view |
| ramp hinge / ramp end / upper door hinge | z 5.9 / 9.02 / 11.85 | belly upsweep from 4.9 (side view); ramp 3.12 m (C-130H data); the door hinge under the fin |
| fin | dorsal fillet from z 5.43, LE to the tip at z 13.5 / y 8.52, rudder hinge z 14.9, TE 15.41 (tip) .. 16.68 (root), cap to y 9.02 | side view |
| tailplane | y 1.57; LE 12.15 at 2.07 m out to 13.54 at the 8.03 m tip; TE 15.43 at the tip; elevator hinge z 14.75 | top and side views |
| wing fairing crest | y 2.38 | side view |

## Fit (tools/blueprint/c130h/fitall.mjs, dev/c130-ref.html)

| View | Before (ngc/look-units base) | After |
|---|---|---|
| side | IoU 0.862, max gap 1.34 m (4.5 %) | IoU 0.983, max gap 0.23 m (0.76 %) |
| top (fuselage) | IoU 0.874, max gap 1.14 m (3.8 %) | IoU 0.989, max gap 0.28 m (0.93 %) |

## Flight station (cockpit) sources

The flight manual for the C-130H itself (T.O. 1C-130H-1) is not publicly available. The USAF flight manual for the
C-130B / HC-130B / C-130E is: **T.O. 1C-130B-1, 13 Nov 1970 (change 1)**, downloaded from the USAF Simulation Interest
Group's technical-order library (usaf-sig.org, "T.O. 1C-130B-1 - Flight Manual - C-130B, HC-130B and C-130E"), a scan of
a U.S. Air Force publication: **public domain** (work of the U.S. government). The E's flight station is the 1980
C-130H / KC-130R's arrangement (same panel layout, quadrant, overhead, pedestal and crew stations; the H changed the
engines to T56-A-15 and some avionics). Pages were rendered with PyMuPDF; the full PDF (221 MB) is not committed.

| File | Figure (page) | What |
|---|---|---|
| `to1c130b1-fig1-3-general-arrangement.jpg`, `-sheet2-legend.jpg` | 1-3 (1-6, 1-7) | E general arrangement: crew seats, navigator's seat and stowage cabinet, flight engineer's seat, crew bunks, galley, ladder, forward cargo compartment bulkhead |
| `to1c130b1-fig1-5-flight-station-forward.jpg` | 1-5 (1-8) | photo of the flight station from behind the seats; text: navigator behind the copilot facing outboard, engineer on the centre line behind the pilots |
| `to1c130b1-fig1-6-7-pilot-copilot-station.jpg` | 1-6, 1-7 (1-9) | pilot's and copilot's stations (seats, yokes, side shelves, circuit breaker panels) |
| `to1c130b1-fig1-8-9-side-shelves.jpg` | 1-8, 1-9 (1-10) | pilot's side shelf (lighting, PARATROOP panel, oxygen, PA), copilot's (paratroop, propeller controls, lighting) |
| `to1c130b1-fig1-10-overhead.jpg` | 1-10 (1-11) | overhead control panel, 11 sub-panels; traced in `tools/blueprint/c130h/panel.mjs` |
| `to1c130b1-fig1-11-main-panel.jpg` | 1-11 (1-12) | main instrument panel, B/HC and E; the E panel's outline and engine stack traced |
| `to1c130b1-fig1-15-throttle-quadrant.jpg` | 1-15 (1-19) | throttle quadrant: max reverse 0, ground idle 18, flight idle 34, take-off 90 deg |
| `to1c130b1-fig1-16-pedestal.jpg` | 1-16 (1-20) | flight control pedestal, 30 items: throttles, condition levers, flap lever, trim, autopilot, ADS panel |
| `to1c130b1-fig1-20-engine-panel.jpg` | 1-20 (1-30) | engine instrument panel: torque, tachometer, TIT, fuel flow, oil temp, oil press, oil quantity, oil cooler flap x 4 |
| `to1c130b1-fig1-59-control-wheels.jpg` | 1-59 (1-109) | pilot's and copilot's control wheels |
| `to1c130b1-fig1-76-sheet3-legend.jpg`, `-sheet4-pilot-panel-E.jpg` | 1-76 (1-136, 1-137) | pilot's instrument panel, E AF62-1784 and up, 33 items with legend; traced |
| `to1c130b1-fig1-77-sheet3-legend.jpg`, `-sheet4-copilot-panel-E.jpg` | 1-77 (1-140, 1-141) | copilot's instrument panel, E AF62-1784 and up, 26 items with legend; traced |
| `to1c130b1-fig1-86-crew-seats.jpg` | 1-86 (1-153) | pilot's / copilot's seat; flight engineer's / navigator's seat |

Cockpit photographs (period fit: analogue panel):

| File | What | Source | Licence |
|---|---|---|---|
| `photo-usmc-kc130f-cockpit-1966-a/b/c.jpg` | USMC KC-130F flight deck in flight, 1966 (pilot's radar indicator on the glare shield, window frames, overhead) | Commons "C-130 Cockpit, 1966 (49715656453/398/368).jpg", USMC Archives (John T. Dyer Collection, COLL/3503) via Flickr | CC BY 2.0 (USMC History Division) |
| `photo-rnzaf-c130h-nz7005-cockpit-1998.jpg` | RNZAF C-130H NZ7005 in flight to McMurdo, 1998-10-05: the original analogue H panel, paint, frames, overhead, pedestal | Commons "C-130 Hercules cockpit hg.jpg", Hannes Grobe (AWI) | CC BY-SA 2.5 |
| `photo-uscg-hc130h-1704-cockpit-2/3-2008.jpg` | USCG HC-130H 1704, pilot's station and centre controls, 2008 (analogue panel, some later avionics) | Commons "USCG Lockheed HC-130H 1704 cockpit 2/3.JPG", BrokenSphere | CC BY-SA 3.0 |
| `photo-rnoaf-c130h-flight-deck-museum-2018.jpg` | RNoAF C-130H (museum, Norwegian Armed Forces Aircraft Collection), 2018 | Commons "Lockheed C-130 Hercules flight deck.jpg", Gulosten | CC BY-SA 4.0 |

The CC BY-SA photos are kept as reference only (not used in the game's textures).

## Flight deck glazing (look-units-2, 2026-10-30)

The pane layout (`c130model.js` C130_GLAZING) comes from the T.O. three-view above (side view: the upper row of four
small windows, the divider bar, the lower row with the corner pane and two side windows, two lower side windows, the chin
windows; front view: the centre windscreen panes either side of the centre post and the corner panes), checked against:

| File | What | Source | Licence |
|---|---|---|---|
| `photo-mc130h-cockpit-pilots-view-2014.jpg` | MC-130H flight deck from the engineer's place, wide lens: the whole glazing and its frames, the overhead panel reaching the windscreen's top frame (2014-11-20, 15th SOS), reduced to 1600 px | Commons "Pilot's view (15223719674).jpg" (USAF) | Public domain |
| `photo-lc130-cockpit-antarctica-1996.jpg` | LC-130 flight deck from behind the seats: centre post, centre and corner panes, the fire panel at the windscreen's top (1996-01-22) | Commons "Defense.gov News Photo 960122-N-1259S-010.jpg" (US Navy) | Public domain |
| `photo-c130-headon-autobahn-1984.jpg` | C-130 head-on on the A29 autobahn, NATO exercise Highway 84 (1984-03-28): four windscreen panes across, the side rows, the chin windows | Commons "C130 Hercules taxidriving on Autobahn DoD DF-ST-84-09439.jpg" (DoD) | Public domain |
| `photo-c130h-amp-nose-dyess-2007.jpg` | C-130H nose, left side, close (2007; small) | Commons "C-130 at Dyess AFB.jpg" (USAF) | Public domain |
| `photo-rocaf-c130h-1304-side-2015.jpg` | ROCAF C-130H 1304, right side: the upper and lower rows, the lower side windows, the chin window (2015-12-22), reduced to 2000 px | Commons "ROCAF C-130H 1304 Taxiing into Songshan Air Force Base Runway 20151222a.jpg" | CC BY-SA 3.0 (reference only) |

## Paint check: the anti-glare band (2026-10-30)

| File | What | Source | Licence |
|---|---|---|---|
| `photo-kc130r-vmgr352-qb020-f18-1986.jpg` | KC-130R QB 020 (VMGR-352, the game's squadron) refuelling VMFA-323 F/A-18As, 1986-07-10: white top down to a pinstripe under the windscreen, white nose ahead of the windscreen, no black anti-glare panel | Commons "KC-130R VMGR-352 refueling VMFA-323 F-18As 1986.JPEG" (USN) | Public domain |
| `photo-kc130f-pensacola-1986.jpg` | KC-130F QH 8895 from above, NAS Pensacola 1986-05-10: white top to the radome (black), no anti-glare panel | Commons "P-3s and KC-130F on display at NAS Pensacola 1986.JPEG" (USN) | Public domain |

Also consistent: the KC-130F VMGR-152 photos of 1968 and c1973 (Commons). The model's black band between the radome
and the windscreen (z -11.98 .. -11.53) is now the white top.
