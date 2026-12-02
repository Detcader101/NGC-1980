# ngc/look-damage - component damage models for every player-operable unit

Branch `ngc/look-damage` (from `ngc/shader-library` 6a213f1). Brief: give every unit a component damage model like the
Huey's `damage.js` (health 0..1 per component, effects on the sim and the crew station, visible damage, repairs, AI on
the same model). Bar: DCS systems damage for aircraft, Arma Reforger for vehicles.

## Shared pieces

- `game/js/sim/damagecore.js` - the data-driven component table every model uses: `{ id, name, w, zones, src }`,
  hit by id, by a model-frame point (nearest capsule zone) or by exposure weight; `burst(dir)` for fragments (parts
  facing the burst are hit more); `seeded()` for benches.
- `game/js/sim/damagefx.js` - visible damage at a part (model-frame point or an Object3D): smoke, fire, fuel vapour,
  hydraulic mist, oil smoke, coolant steam, sparks, emitted into the game's fx.js pools (RenderKit fx keeps its GPU
  emitters). Particles inherit part of the vehicle's velocity (a flame tongue / vapour streak at any frame rate), the
  streak along the path is reset on a jump (respawn / fast-forward), emission stops beyond 2.5 km of the listener.
  `scorch(obj, k)` darkens a named part (materials cloned once).
- Hooks in shared sim / model / cockpit files are marked `(ngc/look-damage)` and kept to one-liners.

## SR-71A (`units/air/sr71damage.js`, `sr71dmgview.js`) - done

17 components with hit zones on the model and a source each: both J58s, both inlets (spike / bypass), the fuel tanks,
A / B / L / R hydraulics, electrics, SAS / autopilot, ANS, the sensor bays (OBC / TEOC), canopies, gear, drag chute,
airframe (= `A.damage`, so overstress / overspeed still count).

Effects (into `sr71fm.js` through `A.dm`): thrust loss and EGT rise per engine, fuel derichment past 860 C (FUEL DERICH
light, -15 % thrust), a damaged inlet unstarts often and its spike sticks (also with no L / R hydraulics), a wrecked
inlet will not restart; A / B hydraulics set the surface rate (one system 55 %, none 4 %: the surfaces trail, FLT CONT
HYD warning); a holed system bleeds its fluid away before the pressure goes; L hydraulics lower the gear (without
them the alternate extension takes ~26 s instead of 12), a shot-up gear jams where it is (it hangs on the model),
steering and brakes need L or R; electrics take the left generator then both (EMER BUS, battery ~30 min, autopilot
off, OBC FAIL); SAS channels drop out by damage (dampers off, autopilot off); the ANS failing drops the autopilot's
heading hold and blanks the nav bearing; sensor damage narrows the camera strip, below 20 % OBC FAIL; a cracked canopy
adds drag and the cabin altitude climbs to the aircraft's (CANOPY UNSAFE, CABIN ALT); a damaged chute compartment fails
to deploy; holed tanks leak JP-7 (and vent the LN2 faster: LN2 QTY LOW; with no nitrogen a tank hit can start a fire).

Fires: a J58 below 35 % may catch fire (as the Huey / Tomcat). The SR-71 has no extinguisher in the cockpit figures:
**F = EMERGENCY FUEL SHUTOFF** for the burning engine (fig. 1-13 item 17); the engine flames out and the fire burns
out in a few seconds; left alone for a minute the wing structure fails. With no fire, F resets MASTER CAUTION /
WARNING; SHIFT+F re-opens a closed valve (no air start: the engine stays down).

SAM hits: the warhead's fragments go into the components on the side facing the burst (`burst`), plus some structure,
instead of the old single 0.6-1.2 damage number. Gunfire (`D.hurt` from war.js) maps the world hit point to a part.

Cockpit: FIRE warning lights L / R under the tachometers (fig. 1-12 item 28), FUEL DERICH (30), MASTER CAUTION /
MASTER WARNING (21), a 25-caption annunciator on the right instrument side panel (placement UNVERIFIED - the figures
this pass had do not show the SR-71's annunciator panel), the oil pressure and both hydraulic gauges read the model.
Repairs: a sortie from the shelter (`spawnAt` / `parkAt`, `placeInAir`) is a maintained aircraft; the tow to the
runway (`lineUp`) keeps the damage (`keepDamage`).

Fixed on the way: the SR-71 centre panel's caption lamps (L / R UNSTART, MASTER CAUTION, KEAS) were drawn on a
transparent canvas, so the lit colour multiplied black and they never showed lit; they get a white plate under the
legend now.

Sources: SR-71A-1 figs. 1-12, 1-13, 1-14, 1-15, 4-29 (docs/ngc1980/reference/sr71). sr-71.org (section III text)
returned HTTP 503 during this pass, so procedures follow the controls the figures show; tags in the module.

Bench: `node tools/sr71dmgbench.mjs` 42/42 (every component hit, the sim and lamp effect checked, a clean cruise
lights nothing). `node tools/sr71bench.mjs` 24/24 unchanged. Scene: `tools/scenes/sr71dmg.mjs`.

## C-130H / KC-130R (`units/air/c130damage.js`, `c130dmgview.js`)

19 components: four T56s, four 54H60 props, left / right wing tanks, utility / booster / auxiliary hydraulics, flaps,
gear, ramp / cargo door, electrics, autopilot / nav radar, airframe. Used by both C-130 hosts: the air base sorties
(`basecraft.js`, the player's) and the para-drop ship (`drop.js`, an AI crew).

Effects: engine damage cuts shaft power (`e.hp`); an engine hit may start an oil leak - OIL PRESS, then the engine
seizes if it is not shut down; a failed prop governor runs the blades fine to an overspeed until the pitch lock holds
them (~103-110 %), a shot-up feather pump will not feather (windmilling drag); fires burn the engine, then the wing
(structural failure after ~90 s); the FIRE handle feathers and discharges one of two shared bottles (85 %), the second
pull for a fire still burning. Utility (pumps on 1-2) moves flaps, gear, steering, normal brakes; booster (3-4) the
other half of the boost packs; both lost = manual reversion (rate 35 %, authority 55 %); gear without utility comes
down on the emergency extension (slow); the ramp needs aux or utility and jams when shot up; wing tank holes leak
(FUEL LEAK L / R) and below 20 % the boost pumps drop out (FUEL PRESS 1-2 / 3-4); generators drop out from no. 4 down,
none = BATTERY ONLY and no autopilot.

Crew: the AI crew run the drill (`aiCrew`): fire handle after 3 s (the second bottle 4 s later if still burning),
feather a failed engine or a runaway prop, shut down an engine running dry. On the player's aircraft the flight
engineer does it after 6 s if the pilot has not.

Bench: `node tools/c130dmgbench.mjs` 35/35; `node tools/c130bench.mjs` 46/46 unchanged.

Cockpit: the engineer's caution panel (OIL PRESS / FUEL PRESS / GEN OUT / PROP per engine, UTIL / BOOST / AUX HYD, MAN
REVERSION, FUEL LEAK L / R, FLAP JAM, GEAR EMER, RAMP JAM, BATTERY ONLY, STRUCT, FIRE, AGENT bottles, oil quantities,
hydraulic pressures, fuel and leak rate) - a game panel, its legends per modelled system, not a traced T.O. panel; the
overhead FIRE lights and T-handles are the existing ones (the handle now discharges a bottle); any engineer caution
trips the glare shield's MASTER CAUTION. The oil pressure / temperature gauges are not yet fed from the model (the
c130cockpit.js flight deck is being rebuilt by ngc/look-units: hook them after that lands).

Visible: a burning nacelle trails flame and black smoke, a damaged T56 smoke, an oil leak thin smoke, holed wing tanks a
fuel mist off the trailing edge, leaking utility / booster hydraulics a mist from the wheel wells; jammed flaps / gear /
ramp stay where they stopped.

Scene `tools/scenes/c130dmg.mjs` (the air base C-130, in the air over WESTGATE): 7/7 at 2026-10-30 07:05 (evidence in
`evidence/look-damage/c130`). Seen in the shots: the smoke trail from no. 2, the engineer's "NUMBER 4 - FEATHERED"
call, the HUD's 2/4 ENG. Not yet seen: the engineer's panel (first placement was behind the pilots' eye line; moved to
the ceiling aft of the overhead, facing down-forward - rerun owed), the overhead FIRE light lit (the engineer had
already pulled the handle at the low headless frame rate; the scene now shoots it right after ignition - rerun owed).
The para-drop ship (`drop.js`) path is covered by the bench's AI crew checks only; `scenes/airdrop.mjs` rerun owed.

### C-130 on the traced flight deck (after merging shader-library df7d488, look-units' T.O. 1C-130B-1 deck)

- The overhead fire emergency panel's FIRE lights, the nacelle overheat lights and the master FIRE light are the deck's
  own (traced positions) and already read e.fire, which c130damage.js writes; the T-handles discharge the model's bottles.
- New lamps on traced panels: LOW PRESS by each main tank's boost pump switch on the fuel control panel, GEN 1-4 OUT on
  the overhead electrical panel (both places INFERRED within the traced panels).
- Hooked to the model (one-liners in c130cockpit.js): the engine stack's oil temperature (+ the damage's heat), oil
  pressure (x oilK) and oil quantity (was a fixed 10 gal) gauges, the copilot's seven hydraulic pressure gauges
  (S.hydGauge: utility, booster, aux, brakes, emergency brakes, rudder), the main panel's ENG OIL LOW and PROP OIL LOW
  warning lights.
- What has no traced home (hydraulic system states, manual reversion, jams, leaks, structure, agent left, fire list)
  is on an "ENGINEER'S STATUS (GAME PANEL)" board at the aft end of the overhead, labelled as a game panel. The earlier
  free-floating engineer's caution panel is gone.
- Types baseline after the merge: 567, unchanged by this work.

## CH-46E (`units/air/rotary/ch46damage.js`, `ch46dmgview.js`; extends ch46play.js's model)

The existing game-level table (engines, transmissions, rotors, hydraulics, fuel, avionics, gear, cabin; ids unchanged,
so ch46play.js / ch46craft.js / benches work as before) gets hit zones on the airframe and a source per part, plus:
the SYNC SHAFT (aft combining transmission to the forward transmission along the cabin roof: a damaged shaft can let
go under torque, a failed one with the rotors turning loses the aircraft - the intermeshing blades meet), the No. 2
flight control boost system (one system lost = NO 1 / NO 2 HYD PRESS caution, both = no boost: half authority, no
SAS / AFCS), the UTILITY system (ramp, brakes, rotor brake: UTIL HYD PRESS), the AFCS (damaged: off and will not
re-engage; badly: SAS off too).

Effects: a damaged T58 gives less power (`M.engK` hook in ch46fm.js); below 35 % it may catch fire; two bottles
(**O** = the fire handle and a bottle into the burning engine: its ECL goes to STOP, 85 %); a fire left burning eats the
engine, the aft transmission, then the cabin; a transmission below 35 % runs hot (XMSN OIL HOT, chip light) and wears
on to a seizure in ~1-2 min unless she is landed; a holed sponson may start a fire. The crew (when they fly her, or
when you are not at the controls) pull the handle after 4 s. Hit points from war.js map to the part they struck. The
pad / deck ground crew's repair also puts out fires and refills the bottles.

Cockpit: FIRE 1 / FIRE 2 lamps beside each MASTER CAUTION on the glare shield (INFERRED place: ch46cockpit.js is a
layout from photos, not a traced panel); the existing 20-caption panel shows NO 1 / NO 2 HYD PRESS separately now.
Visible: flame and black smoke at a burning nacelle, smoke from a damaged engine's exhaust, oil smoke at a dry
transmission's pylon, fuel mist at the sponsons, hydraulic mist along the roof.

The AI CH-46s (rotary.js) now run the same model: each hit point the war takes off goes into a part by exposure
(war.js gives no hit point for them), damaged engines / rotors / transmissions feed the flight model, the crew fight a
fire with the bottles, a lost sync shaft or a seized transmission brings her down; the existing tactical rule (below
half an engine quits and she turns for home) stays. `tools/transportbench.mjs` fails its first assertion ("boarding
spans a carrier turn") on the base branch too - not from this work.

Bench: `node tools/ch46dmgbench.mjs` 26/26; `ch46playbench` 32/32 and `ch46bench` 21/21 unchanged. Scene
`tools/scenes/ch46dmg.mjs` written, run owed (no browser runs before 08:15 UTC on 2026-10-30).

## M60A3 and M113A2 (`units/armor/armordamage.js`; completes armorballistics.js's model)

What was already there (ngc/tank-polish and earlier, kept): armour plates with real-ish thicknesses, a perforation's
fragments hitting the component boxes behind it, crew wounds and deaths (each station's work slows or stops), ammo
cook-off (K kill, bail-out), fires with Halon (automatic in the crew compartment, manual for the engine: X), thrown
tracks, engine / transmission health into the track sim, turret drive / stabiliser run-up / TTS / laser / computer /
gun / breech states, the M / F / K kill categories.

Added: every ROAD WHEEL as its own component (M60A3 6, M113A2 5 a side; trackfm's wheel hp: a destroyed wheel
carries nothing; three gone on a side throws the track), the two FINAL DRIVES (one gone: the cross-drive's
differential spins it, neither track is driven - a mobility kill; `driveK` hook in m60a3.js / m113.js), the M60A3's
STABILISER box (hit: the gyros will not run up, POWER mode only), FUEL leaks from holed tanks, ENGINE OIL loss (a
badly damaged engine runs dry and stops), and the FIELD REPAIR at a service point (friendly pad / carrier, standing
still: parts, re-tracking, oil, fuel, fires out, Halon refilled, wounded crew replaced; a cooked-off hull is not
repairable). The real hits find the new parts: a sabot through the M60's running gear took a road wheel in 8 of 30
shots in the bench.

Visible: a damaged engine smokes from the engine deck (oil smoke when stopped), a fire burns at its compartment
(engine deck, fuel, fighting compartment / turret), a fuel leak leaves dark stains on the ground under the tank.
The thrown track was already drawn (tankmodel / m113model `thrown`). Wheel models are not removed (look-armor owns the
models; a hit wheel only stops carrying load).

Bench: `node tools/armordmgbench.mjs` 18/18; `tankbench` 73/73, `armorgamebench` 20/20 unchanged. Scene owed.

## M151A2 and M35A2 (`units/wheeled/vehicledamage.js`, completed)

Already there (ngc/wheeledgame): rounds traced through component boxes, tyres (puncture, leak down, flat, blown),
engine, oil, radiator / coolant (overheat, head gasket, seize), fuel tank (leak, fire: diesel is hard to light), battery,
the gearbox's health (unused), crew seats (wounds from rounds, fragments, crashes, rollovers, fire), wrecks, fire with a
hand extinguisher, the motor pool's repair, smoke / steam / fire at the parts.

Added: the STEERING GEAR (box placed low at the engine's front left: less lock and a pull, hands off she wanders off
line), the BRAKES (master cylinder / lines on the firewall's left: a holed line bleeds away - one circuit then the
handbrake only; stopping distance from ~40 km/h 11 -> 15 m on the M151A2, 5.5 -> 7.7 m on the M35A2 with one circuit),
the GEARBOX now matters (below 30 % it slips, wrecked it drives nothing while the engine runs: `S.mods.drive` on the
clutch). HUD warnings STEERING / BRAKES / NO BRAKES / GEARBOX. The motor pool's repair restores them. Places from
TM 9-2320-218-10 / TM 9-2320-209-10 layouts (left-hand drive), derived from each spec's engine box (no spec edits).

Bench: `node tools/wheeleddmgbench.mjs` 18/18; `wheeledbench` 65/65 unchanged.

## LCM-8 and the ships (`units/naval/navaldamage.js`; game level as the brief allows)

One model for boats and ships, by place on the hull (x starboard, y up from the waterline, z aft): PROPULSION per
engine room / shaft (the LCM-8's two 12V71s on two shafts: one gone ~60 % speed; the carrier's four engine rooms),
STEERING (the gear aft: slow helm; wrecked = the rudder jams and she circles; twin screws steer on the engines),
FLOODING (forward / amidships / aft compartments: holes below the waterline take water, the pumps fight it on the
ship's power; the water settles her, lists her toward the holed side and trims her by the bow or stern; past the
reserve buoyancy she sinks), FIRES (started by hits, burn the engine rooms near them, damage control gets them out).

- The war's ships (war.js `damage()` on a ship, a one-line hook): every hit goes into the model as well as the
  existing hp; per frame the model sets the speed, the helm (a jammed rudder circles her), the list / trim / settle on
  the seaway attitude, fires burn on deck at their places, and flooding past the reserve sinks her through the
  existing `checkShip`. The player's carrier reports to the feed (FIRE ON BOARD, HOLED FORWARD - TAKING WATER, ENGINE
  ROOM n OUT, STEERING GEAR WRECKED, FIRE OUT).
- The LCM-8 is now a war target (side 1, like the para-drop ship: `war.addExternal`): its hits go into the model; an
  engine out slows the run in, a wrecked steering gear slows the turn off the beach, water settles and lists her, fire
  and engine smoke show at their places, and sunk she goes down with what is aboard (the M60 / M113 in the well ends up
  in the water and its own sim floods it) - radio calls in the feed. Before this the boat could not be hit at all.

Not done: a damage-control screen for the carrier, per-mount flooding of the enemy ships beyond the shared model,
repairs at sea (a sunk LCM is replaced by the next delivery as before).

Bench: `node tools/navaldmgbench.mjs` 11/11; `navalbench` 22/22, `navalunitsbench` 16/16, `armorgamebench` 20/20,
`warsimbench` 20/20 unchanged. Scene owed.

## Scene runs on the merged head (shader-library f641aa9 merged, 2026-10-30 14:30-15:30 UTC, load 30-100)

| Scene | Result | Notes |
|---|---|---|
| `c130dmg` | 8/8 | traced deck: the no. 4 FIRE light lit on the overhead fire panel; the engineer pulled no. 2's handle after 6 s; flaps jammed with no utility; prop 3 overspeed; repaired on the ramp. Evidence `evidence/look-damage/c130`. |
| `ch46dmg` | 6/6 | in a hover off the ALBATROSS (on the deck the carrier's crew repaired her at once: the first run's two failures); flame / smoke at the right nacelle, FIRE 2 lamp, the bottle, the ground crew, the sync shaft loss. Evidence `evidence/look-damage/ch46`. |
| `sr71dmg` | 7/7 | (and 7/7 on the pre-merge head) |
| `armordmg` | 3/3 | thrown track, engine fire, the engine-deck smoke (thinner since a7510d0), field repair. Evidence `evidence/look-damage/armor`. |
| `airdrop` | 12/12 | the para-drop ship (drop.js) on the C-130 damage model |
| `smoke.json` | 5/5 | |
| `navaldmg` | 3/3 (third run) | first run: the waits on game time were not evidence under load ~100 (now fast-forwarded in the page); second: the feed's messages age out before a 1 fps frame reads them (now the war tick's events are captured) |

Seen in the shots and fixed: a burning carrier deck was one black cloud (fire smoke density and the ship scale cut), the
SR-71 annunciator was below the side panel (moved onto it), the SR-71's existing caption lamps never lit (white
plate). Flames themselves are small in headless shots at 0-2 fps (their life is under a second); the smoke trails
carry the picture there. Jay Jay should eye the flames at full frame rate.
