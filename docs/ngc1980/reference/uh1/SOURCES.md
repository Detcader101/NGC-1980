# UH-1H reference sources

Reference only: we measure from these and build our own geometry. Public-domain / CC files are stored here; for
copyrighted material only the URL and our measurements are kept.

| File | Source URL | Licence | What it shows |
|---|---|---|---|
| `tm55-1520-210-10_3view.png` (also `game/dev/ref/uh1-tm-3view.png` for the overlay check) | https://commons.wikimedia.org/wiki/File:Bell_UH-1H_Iroquois_3-view_line_drawing.png | Public domain (US Army, Headquarters, Department of the Army) | Principal-dimensions figure from the Operator's Manual UH-1H/V Helicopter, TM 55-1520-210-10 (1986), p. 29: dimensioned side, front and top views |

Not stored (URL only, licence unclear or copyrighted; not used for measurements):
- https://the-blueprints.com/blueprints/helicopters/bell/84543/view/bell_205_uh-1h_iroquois_huey (commercial blueprint site)
- https://commons.wikimedia.org/wiki/File:Bell_UH-1H_Iroquois_profile_silhouette.png (public domain, Greg Goebel; low resolution, not needed)

Spec cross-checks (text, no images): Midway Museum UH-1 page (57 ft 1 in with rotors, 8 ft 7 in width, 14 ft 5 in height),
US Army Center of Military History UH-1H fact sheet (57.1 ft, 8.6 ft, 14.5 ft).

## Armament sight (ngc/huey-sight)

| File | Source URL | Licence | What it shows |
|---|---|---|---|
| `tm9-1090-204-12_fig1-4_xm60_reflex_sight.png` | https://archive.org/details/micro_IA41152616_0597 (TM 9-1090-204-12, Operator and organizational maintenance manual, mount, multiarmament, helicopter XM156, HQ DA April 1967), page n25 | Public domain (US Army) | Fig 1-4: reflex sight XM60 and decal bracket assembly on the sight mount, left rear view (housing, elevation drum, beam splitter hoop, aiming data decal) |
| `tm9-1090-204-12_fig1-5_sight_mount.png` | same, page n26 | Public domain | Fig 1-5: infinity reflex sight mount on the cabin top / headguard: hub with STOW and OPERATE indents, locking lever, cable |
| `fm1-40_1973_fig4-1_xm60_reticle.png` | https://archive.org/details/FM_1_40_H_G_1973 (FM 1-40 Helicopter Gunnery, HQ DA 1973), page n27 | Public domain | Fig 4-1: the reticle (pipper, circle, tick ladder, broken horizontal bars) in the combat sight method |
| `fm1-40_1973_fig4-3_reticle_mils.png` | same, page n30 | Public domain | Fig 4-3: reading the sight's mil values (20 mils = two tick steps) |

Text sources (not stored): TM 9-1090-204-12 para 1-3b/d, table 1-2, table 2-2 (lamp switch, rheostat, elevation /
depression knob), para 2-8 (preparation for firing), fig 2-4 (boresighting the launchers to the sight); FM 1-40 (1973)
para 4-5, 4-6 (harmonisation range 1,250 m for UH-1B/C/M, "80 mils for the XM60 sight"), para 11-19c (the XM60/XM60E1
"stowed near the helicopter's ceiling in front of the pilot"), fig 11-27 (XM60: lamp switch, rheostat, elevation
knob, vial, inclinometer). Enthusiast cross-check (URL only): https://centaursinvietnam.org/WarStories/WarDiscussions/D_XM21Conversion.html
("mounted on the windshield frame above the right seat ... stowed by pivoting to the left").

## Cockpit and skin follow-up (ngc/look-huey-2)

| File | Source URL | Licence | What it shows |
|---|---|---|---|
| `tm55-1520-210-10_fig2-5_sheet3_overhead_console.jpg` | https://archive.org/details/tm-55-1520-210-10-operators-manual-uh-1-h-v-february-1988 page n71 (TM 55-1520-210-10, HQ DA, February 1988) | Public domain (US Army) | Fig 2-5 sheet 3: the overhead console's switch panels (DOME LTS, EXT LTS, MISC, CABIN HEATING, NVG POSITION LTS; INST LTG, AC POWER, DC POWER), traced by `tools/hueyoverhead.mjs` into `game/js/uh1overhead.json` |
| `tm55-1520-210-10_fig2-5_sheet1_crew_compartment.jpg` | same item, page n69 | Public domain | Fig 2-5 sheet 1: the crew compartment from the cabin (overhead console with the breakers forward and the switch panels aft, map lights, FAT indicator, wiper motors, standby compass, pedestal, seats) |
| `tm55-1520-210-10_fig2-8_electrical_breakers.jpg` | same item, page n75 | Public domain | Fig 2-8: the electrical system with the DC circuit breaker panel layout (ESSENTIAL BUS three rows, 28 VAC and 115 VAC rows, NON ESSENTIAL BUS) |
| `tm55-1520-210-10_fig2-3_pilot_seat.jpg` | same item, page n65 | Public domain | Fig 2-3: the pilot / copilot armoured seat (shoulder harness lock, armour plate adjustment lock, harness adjuster, seat belt latch, quick release, fore-aft and vertical adjusters) |

Text sources from the same manual (not stored): para 2-10b (armoured seats: back, bottom and sides protected by ceramic and
aluminium armour plate; adjustable fore-aft and vertically; quick release each side for reclining), para 2-11 (personnel
seats: tubular steel and reinforced canvas, lap belts), para 2-29 (the pilot cyclic carries the cargo release switch,
radio ICS switch, armament fire control switch, hoist switch and force trim switch), para 2-30 (grip-type throttle and
switch box at the upper end of the collective: starter switch, governor rpm switch, engine idle stop release switch,
landing light / searchlight switches; the copilot's lever has only the throttle, governor rpm switch and starter),
para 2-60 / 2-64 (DC breaker panel in the overhead console; the AC breaker panel on the right side of the pedestal),
para 2-65 (position lights: STEADY / OFF / FLASH and DIM / BRIGHT on the EXT LTS panel; NVG position lights on the
frontmost panel of the left overhead console).

Maintenance manual TM 55-1520-210-23-1 (https://archive.org/details/micro_IA41152639_0634, public domain, microfilm
scan): fig 2-4 Forward fuselage skin, sheets 1-5 (pages n137-n141: skin panel numbering, cowl louvres and Dzus
fasteners, door skins) and fig 2-5 Tailboom skins (page n142: forward section, top forward / centre / aft, side forward /
centre aft / aft, bottom forward / aft skins, the drive-shaft cover doors) - read for the skin bake's joint stations;
the sheets were not stored (legibility of the microfilm; URLs and page numbers given here instead).

## Scale audit (ngc/native-models-audit, 2026-11-14)

| File | Source URL | Licence | What it shows |
|---|---|---|---|
| `tm55-1520-210-10_fig6-8_cargo_compartment.jpg` | https://archive.org/details/tm-55-1520-210-10-operators-manual-uh-1-h-v-february-1988 page n261 (TM 55-1520-210-10, HQ DA, February 1988, p. 6-15) | Public domain (US Army) | Fig 6-8 Cargo Compartment: floor 92 x 96 in, sliding door 74 in wide, 49 in floor to door header, 3 in header to ceiling, 31 / 43 in forward area (left seat removed); drawn to scale (7.45 px/in on both axes at this scan) |
