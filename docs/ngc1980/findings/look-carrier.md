# ngc/look-carrier: the ALBATROSS to the blueprint (hull, deck, island, bridge, Pri-Fly, hangar)

Branch `ngc/look-carrier` from `ngc/shader-library` 8bb76f6. Brief: "redo the carrier with blueprint skill, especially
on interior and cockpit", keeping the 0.44 hull scale and every gameplay API.

## 1. Pin

**USS ALBATROSS (CV-44): a Midway-class carrier in the configuration of USS Midway (CV-41) in 1980**, i.e. after the
SCB-101.66 rebuild (recommissioned 31 Jan 1970) and before the 1986 hull blisters. CV-44 is the real hull number of
the fourth Midway-class ship, cancelled in 1945, so a fictional "completed" CV-44 is a Midway sister by definition and
the game's existing "44" markings stay.

Why Midway and not Forrestal:
- The game's 126 m deck (z -66..60) is 0.42-0.43 of Midway's 979 ft (298 m); a Forrestal (1,039 ft) would be 0.40.
- Midway in 1980 has **two bow catapults** (C-13), exactly the game's cat 1 (x -2.5, live) and cat 2 (x 4.5, shut).
  Forrestals have four.
- **Three deck-edge elevators** (two starboard, one port), as the game has (Forrestal: four).
- The island amidships to starboard, the angled deck at 13.5 deg, both bridle arresters on the bow, all on the PD
  1970 deck plan.
Sources and licences: `docs/ngc1980/reference/carrier/SOURCES.md`.

## 2. The scale decision (what can and cannot be "to a T")

The 1970 plan traced (`tools/blueprint/cv41/plantrace.mjs`, 1 px = 0.1507 m at the game's scale, i.e. the real ship
x 0.433) gives a deck that is **15.8 m wide at the bow catapults** at this scale. The game needs 28 m there: the parked
Hornets (real size, 12.3 m span) at x 12.6, the vehicle park at x -10.5, the deck-ops taxi lane and the crew all live
on that width, and aircraft are real size on a 0.43 ship. So the deck is **the gameplay core (|x| < 14 from z -40 aft,
the old bow taper) united with the real outline**, which adds the angled-deck sponson to port (to x -22.8) and the
starboard deck-edge features. Per-view IoU against the real plan is reported honestly below; the parts that are
scale-independent (the angled deck's angle and position, the landing area, wires, island position and the bridge and
Pri-Fly interiors at real size) follow the sources.

## 3. Dimension table (game frame: x starboard, z aft, y up from the waterline; real x 0.433 unless noted)

| Item | Real (1980) | Game | Source |
|---|---|---|---|
| Length of flight deck | 979 ft overall (298 m); plan px 18..854 | z -66..60 (126 m) | 1970 deck plan, Wikipedia |
| Angled deck angle | 13.5 deg | 13.5 deg (`DECKOPS.LAND_ANG`) | Wikipedia / USNI 1971; 1985 cruise book says 13 |
| Angled deck forward port corner | plan (330, 261) | x -22.8, z -19 | 1970 plan trace |
| Angled deck port edge, z -19..12 | traced | the trace itself (cv41plan.js) | 1970 plan |
| Landing area width | ~100 ft (from the 1981 photo's edge lines vs the 41 on the bow) | 12.6 m (real-size jets land on it) | PD 1981 photo; gameplay |
| Catapults | 2 x C-13 on the bow, tracks at plan rows 79 / 140 (x +4.6 / -4.6) | cat 1 x -2.5 (live), cat 2 x 4.5 (drawn, shut) | 1970 plan; game DECKOPS kept |
| Wires | 4 pendants on the angled deck | 4, square to the landing axis, landing frame v 44 / 39.5 / 35 / 30.5 | game DECKOPS kept |
| Elevators | 2 starboard (fwd and aft of the island), 1 port **aft** | 2 starboard, 1 port **forward** (game lifts kept: the port lift sits at the angled deck's forward edge, Forrestal-style) | 1970 plan / 1981 photo; gameplay |
| Island | plan cols 330..465 (z -17..+2.5), x 6.6..10.8 | tower frame (10.5, 6), z -3..15 | 1970 plan; **kept for the interiors, deck ops and spots: 13 m aft of the real position** |
| Main mast | lattice tower to the radar platform, pole above, two yardarms, TACAN | lattice tower 13.3..21.3 over the island top, pole to 28.6 | PD 1979-81 photos |
| Long-range air search | SPS-43A bedspring | SPS-43A (was SPS-49, a mid-1980s set) | PD 1980 photos |
| Bridge window band | sill ~1.1 m, windows ~1.25 m tall, 5 forward panes | sill 1.15, glass 10.15..11.4 (1.25 m), 5 forward panes 1.0 m | museum photos |
| Bridge deckhead | ~2.6 m with cableways | false deckhead at 2.65 m | museum photos |
| Standing eye | ANSUR 1988 male standing eye ~1.63 m (with boots ~1.66) | helm.js EYE_IN 1.68 over the deck | ANSUR (look-faces) |

## 4. Gameplay changes (all marked `(ngc/look-carrier)`)

- **The landing frame.** `airframe.js` `DECKOPS` gains `LAND_ANG` (13.5 deg) and `LAND_PIVOT` (x -2.5, z 35: the old
  straight deck's landing line at wire 3), plus `landFrame(c)` (a carrier as a landing aircraft sees it: origin and
  yaw moved onto the angled deck) and `landToShip(u, v)`. `LAND_X` and `WIRES` are now landing-frame values; the
  catapult (`CAT_*`) stays in the ship frame. Users: `airframe.js checkWire` (wires square to the angled axis),
  `pilot.js recover / waveoff` (the AI's pattern, final and wave-off fly the angled deck), `jetplay.js` and
  `tomcatplay.js carrierInfo` (TACAN / ICLS on the angled centreline). `airwar.js` gives the enemy carrier
  `landAng: 0` (the KRAKEN keeps its straight frame; its own angled paint is cosmetic, as before).
- **The deck.** `albatross.js deckEdge(z)` (new, `parts.deckEdge`) is the deck's port / starboard edge: the old core
  plus the angled deck's sponson from the 1970 plan trace (z -25..22, out to x -22.8). `localDeck` (war.js deckY),
  the deck mesh, the edge lights, catwalks and nets all follow it. `deckHalf` (symmetric core) is unchanged for the
  KRAKEN, which shares `buildHull`.
- `parts.halfW` 23.2 -> 27.4 (war.js shipAt reaches the sponson and the port Sea Sparrow, moved outboard to x -25.3).
- `DECK_OPS` (deckops.js) is unchanged: its `LAND_AREA` box still covers the taxi lane, hold-short line and runout
  start; jets taxiing never enter the sponson, so the foul-deck logic is as before.
- Pri-Fly is a room (shipint `PRIFLY`, door `ALBATROSS#prifly`); `ISLAND_BOXES` keeps its solid box for the
  no-interior fallback, the interior skips it (slice(5)).
- Hangar: two divisional doors (`HANGAR_DIV` z -8 / 16) with solid side pockets (1.25 m each side).

## 5. Cockpit accuracy: the navigation bridge and Pri-Fly

**a. Research.** No pilothouse arrangement drawing of a Midway-class carrier is public (the Booklet of General Plans
for CV-41 is in NARA RG 19, not online; not found on Commons, DTIC or NHHC). The bridge and Pri-Fly are built from
three dated photos (SOURCES.md): the bridge from the conning position (CC BY-SA, 2013, fisheye), the bridge on the
CPO tour (PD, 2012), Pri-Fly on the CPO tour (PD, 2012). Those show the museum fit (decommissioned 1992); the
1980 differences kept in mind: no GPS / SINS repeaters, no colour CRT plots, the 1970s analogue instruments.

**b. Configuration table** (status: done / partial / todo). Positions in the tower frame (x starboard, z aft; bridge
deck y 9.1, Pri-Fly deck y 13.3).

| # | Item | Where | Source | Status |
|---|---|---|---|---|
| B1 | Forward windows, 5 panes ~1 m, sill 1.15 m, top 2.4 m, heavy black frames | z -5.9 | both bridge photos | done |
| B2 | Side and after windows (the bridge is glazed all round on Midway's island) | walls | photos (side panes) | done |
| B3 | Sill console with canted instrument face under the forward windows | z -5.55 | CC photo (console under the windows) | done |
| B4 | Relative wind indicator (0-180 both sides, speed) | sill, x -2.0 | standard carrier bridge fit | done (live: ship speed + 12 kt) |
| B5 | Ship's speed (pit log), 0-40 kt | sill, x -1.45 | | done (live) |
| B6 | Shaft RPM indicators x 4 (four shafts) | sill, x -0.95..0.13 | Midway: 4 shafts | done (live from the telegraph) |
| B7 | Rudder angle indicator, 40-0-40, red port / green starboard | sill, x 0.75 | | done (live, sky carrier wheel) |
| B8 | Gyro compass repeater | sill, x 1.45 | CC photo (bowl and card) | done (live heading) |
| B9 | Ship's clock | sill, x 1.95 | | done |
| B10 | Steering / alarm lamps | sill, x 2.2 | | partial (lamps, no labels on the lamps) |
| B11 | Steering stand: pedestal, canted head with gyro repeater and rudder angle dial, wheel ~0.5 m (black rim, brass spokes) | -0.2, -3.75 | Navy steering stands of the period; the big wooden ship's wheel was a look-alike | done; wheel turns with the sky carrier's helm (helm.js) |
| B12 | Lee helm: engine order telegraph console, four handles (one per shaft), four order indicators (FLANK..EMERG) | 0.85, -3.7 | Midway 4 shafts | done; handles move with the telegraph |
| B13 | Captain's chair, port forward (looking at the flight deck) | -1.85, -4.9 | carrier practice | done (existing chair) |
| B14 | SPA-25 radar repeaters with hoods, port and starboard | +-1.5, -1.5 | PD/CC photos (repeater hood) | done; live sweep |
| B15 | Chart table, aft | -0.5, 3.1 | CC photo (chart table) | done (existing) |
| B16 | Gyro repeaters with alidades (pelorus) on both wings | wings | standard | done |
| B17 | False deckhead at 2.65 m: beams every 0.9 m, cableways in hangers, fluorescent light boxes | | both photos | done |
| B18 | Red fire main along the port side, valve, hose rack | | both photos (red pipe) | done |
| B19 | Bulkhead fans at the forward windows | | CC photo | done |
| B20 | Speakers (1MC / 21MC), sound-powered phone boxes | | PD photo | partial (boxes, no grilles) |
| B21 | Pale blue bulkhead paint | | both photos | done |
| B22 | Ladder trunk to the roof hatch | aft stbd | existing | done |
| B23 | Magnetic compass binnacle, signal light controls, the OOD's log desk | | photos | todo |
| P1 | Pri-Fly room on the island top, aft, overhanging to port | -3.4..1.0, 0.3..4.9 | photos 1980 (the aft port overhang) | done |
| P2 | Window band canted out, port / forward / aft | | PD 120827-N-KD852-179 | partial (band at the right height; not canted) |
| P3 | Air boss and mini boss high chairs at the port windows | -2.55, 1.55 / 3.55 | PD photo, practice | done |
| P4 | Sill console: deck status lights (red / amber / green), wind over deck, BRC gyro, ship speed, 5MC | -3.0, 2.6 | standard Pri-Fly fit | done |
| P5 | Status board (grease pencil: side number, type, pilot, fuel, times) | inboard bulkhead | standard | done (CVW-5 1980 types) |
| P6 | PLAT monitor over the forward windows | -1.7, 0.7 | PLAT fitted from the 1960s | done |
| P7 | Pale green bulkheads, sound-powered phones, binoculars | | PD photo | done |
| P8 | Watertight door from the island top | starboard face | | done |

## 6. Fit against the blueprint (plan view; `node tools/blueprint/cv41/deckfit.mjs`)

Overlay: `docs/ngc1980/evidence/look-carrier/deck-plan-overlay.png` (the PD 1970 plan in black, the game's flight deck
in blue, the angled deck's centreline and landing-area edges in red, the wires orange, cat 1 green;
`tools/blueprint/cv41/overlay.mjs`).

| Region | IoU vs the real plan at x 0.433 | Worst station | Why |
|---|---|---|---|
| Angled deck's port edge, z -19..12 | gap 0.00 m (it is the trace) | - | built from the trace (cv41plan.js) |
| Waist (z -25..15) | 0.946 | z -2: starboard edge 14 vs real 11.4 | the gameplay core (parked jets, deck ops lane) |
| Bow (z -66..-25) | 0.739 | z -25.5: real 16.4 starboard (elevator 1) vs 14 | the real bow is 15.8 m wide at this scale; real-size Hornets park there |
| Aft (z 15..60) | 0.785 | z 59: real stern 10 m wide vs 28 | the real stern narrows; the game's stern carries the landing area's ramp for real-size jets |
| Whole deck | 0.831 | | **below the 0.97 target by design**: the 0.43 scale with real-size aircraft (the audit's "scale decision for the user") |

What matches the plan to within the trace: the angled deck's angle (13.5 deg), the sponson's outline (corner at
x -22.8, z -19), the landing axis lying along it, both bow catapults' bridle arresters. What is deliberately off:
the bow and stern width (gameplay core), the island 13 m aft of the real one (interiors, deck ops spots and crews are
built round it), cat 1 at x -2.5 (real port bow cat x -4.6), the port elevator forward instead of aft.
**No PD side or front elevation of a Midway-class carrier was found** (Commons, NHHC, DTIC searched 2026-10-29/30;
the Booklet of General Plans is in NARA RG 19, not online): the side and front views were checked against the dated
1979-81 photos only (section 8), not fitted.

## 7. Proof: player views (evidence in docs/ngc1980/evidence/look-carrier/)

- **Deck on foot:** `01-deck-angled-from-the-stern` (the angled landing area, its wires square to it and numbered,
  the lens and LSO platform to port, the Huey on its spot), `02-deck-from-the-bow`, `03-deck-sponson-edge` (on the
  angled deck's sponson: the catwalk and net following the traced edge).
- **Bridge:** `04-bridge-at-the-helm` (helm.js's eye: steering stand and wheel, the sill console, the lee helm),
  `05-bridge-lee-helm`, `06-bridge-port-captains-chair`, `07-bridge-from-aft`, `08-bridge-deckhead`,
  `09-bridge-sill-console` (the instrument faces readable).
- **Sky carrier helm (cockpit camera and control signs):** `sky-01-sky-helm-forward` (Tab on the deck puts you at the
  wheel, design eye, looking forward), `sky-02-sky-helm-controls-moved` (after W 3 s and D 1.8 s: telegraph 68 %,
  wheel 0.82 starboard; the wheel turned clockwise as the helmsman sees it, rotation.z -2.07; the four handles tipped
  toward the bow, rotation.x -0.41; the order pointers on STD; the rudder needle on the green side),
  `sky-03-sky-helm-sill-console`, `sky-04-sky-helm-outside` (V). Scene `tools/scenes/lookcarriersky.mjs` 4/4.
- **Pri-Fly** and the **hangar**: `10..14-prifly-*`, `15-hangar-forward` (the divisional door: header, hazard edges,
  pockets).
- **Plan overlay:** `deck-plan-overlay.png`. **Before:** `before/` (the straight-deck ALBATROSS on ngc/shader-library).

Observed and fixed on the way (each from a screenshot):
- the funnel raked forward, so its face stood 2 m inside the new Pri-Fly room; it now rakes aft, and the collision box,
  roof and smoke point follow it;
- Pri-Fly's status board stood in the doorway; it moved to the after bulkhead;
- Pri-Fly's sill and console were too high to see the deck from the windows; they are lower now;
- the lee helm's dial board sat 9 m low (frame bug, inside the O-3 level);
- the fire-hose rack was in front of a window;
- the first deck shot stood inside a tractor; it now uses a clear spot.

## 8. Test results (close-out 2026-10-30, branch head after the merge of shader-library ba38a14)

| Check | Result | Note |
|---|---|---|
| `node tools/check.mjs syntax` / `types` | ok / 556 (= baseline 556) | |
| airbench (node) | 28/28 | its fake carrier now has the angled deck's sponson (a bolter off the angled deck ran off a straight deck) |
| jetbench (node) | 24/24 | |
| tomcatbench / commanderbench (node) | 1 fail each | **the same fails on base** (Hornet fingerprint; "wingman over the islands: no crash") |
| jettrap.mjs | 7/7 | the only page error was "source changed during run" |
| lookcarrier.mjs | 3/3 | deck, bridge, Pri-Fly door and room, hangar (shots reviewed) |
| lookcarriersky.mjs | 4/4 | sky carrier helm: W telegraph ahead (handles toward the bow), D wheel to starboard (clockwise from aft), Tab leaves |
| smoke.json | 5/5 | |
| interiors.mjs | ship part all PASS (door, O-3, trunk, hangar deck, O-5, O-7, **bridge**, hatch, roof) | its later Huey-seat exit and village house door steps failed at load 45-90 (not carrier code; not compared with base yet); first try failed at the bridge stair: the port radar repeater stood over the stairwell, fixed |
| escorts.mjs | not evidence | run at load 70-80: timed out at the first CAP wait |
| **Bow / launch path (catdeckbench.mjs, node)** | before: Hornet 9/9, **Tomcat 0/9** (crash at the end of the stroke); **after 6c13f15: 18/18** | **identical on ngc/shader-library 072ea55, so not caused by this branch.** Cause found: the forward parked Hornet `[12.6, -47, 0.62]` (solid height field) now reaches x 6.25 at z -55.25, 1.9 m up (the look-units Hornet's longer nose), into a Tomcat's starboard wingtip (x 7.27 on cat 1). Fixed in its own commit **6c13f15** (cherry-pickable): no Hornets parked on the bow (a spread-wing Hornet cannot sit outboard of x 7.8 with its wheels on a 28 m deck; the model has no wing fold), two of their crew moved to the starboard edge |

**Not run (owed):** deckseq, catshot (browser), foot, xrgameplay, escorts on a quiet PC; a Pri-Fly re-shoot after the
funnel rake and the low sill (the room and door pass, the view down on the deck is not re-checked); the seat-view
side-by-side with the CC "USS Midway Bridge" photo (`tools/sidebyside.mjs`); a VR look at the bridge.

**Left to do:** Pri-Fly's windows are not canted; B10, B20, B23 in the configuration table; side and front views have
no PD elevation to fit; the island position, cat 1 x and the port lift stay as the game needs them (section 2/6).
