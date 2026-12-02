# look-sams: SAMs you can watch, and flares for the aircraft that had them (branch ngc/look-sams, off ngc/shader-library 6a213f1)

Jay Jay: "make SAMs have an animation and model so you can see what's going on with them" and "do we have functional
flares for the different aircraft?". Bar: DCS for air defence and countermeasures. Rules stay at game level (bible
section 3: no seeker or guidance laws); the visuals follow the simulated missile.

## 1. What was there

| System | Before | Where |
|---|---|---|
| SA-2 (the RUNAWAY's long-range SAM) | no model, no site: `sr71play.js` launched an invisible point from an island's centre at the SR-71 | `units/air/sr71play.js`, `craftsr71.js` |
| WESTGATE HAWK battery | a rule only: any SAM near the base "ENGAGED AND DESTROYED", nothing to see | `units/air/basesr71.js` |
| TALON (seized Pantsir-S1) | truck model with tubes; its missiles a generic white cylinder with a cone flame and a puff trail | `defence/models.js`, `brain.js` |
| LANCE | laser turret, beam, charge line (optical, not a missile) | unchanged |
| Sea Sparrow / Phalanx / ZSU / M163 | other agents' (look-wheels-naval, look-armor) | untouched |
| Flares | Huey M130 (main.js), Hornet ALE-39 (jetplay.js), AI WASPs | unchanged |
| Tomcat | no dispenser; its ALR-45 scope ignored the ground air defence (only aircraft and air-to-air missiles) | `tomcatplay.js` |

## 2. What is new

### SA-2 battery (`game/js/units/defence/sam_sa2.js`, type `sa2`)
- One defence unit (brain.js contract: yaw = FAN SONG azimuth, pitch = its antenna elevation, radar = SPOON REST) that
  is a whole battery: SNR-75 **FAN SONG E** antenna post (trailer, lattice platform, horizontal and vertical Lewis
  troughs, two LORO dishes, the P-16 command dish on its arm), **P-12 SPOON REST A** on a ZiL-157 (slatted body, arched
  roof, lattice mast, 2 x 6 yagis with corner reflectors), two UV cabins (command, power), **six SM-63 launchers** in
  the FM 100-2-3 star (30 m ring; real 60-100 m: compressed like every game range) behind two courses of sandbags, each
  with a **V-750** round, and the **PR-11 transporter-loader** (ZiL-157V + semitrailer) with a reload round.
- Placed by `war.js addSam` on IRONHOLD and every radar island the RUNAWAY holds (taken later: a battery is brought in),
  on the flattest dry ground 45-130 m from the pad, every vehicle seated on the ground under it, launchers over water or
  cliffs not set up. It is an 'aa' struct for capture/damage (hp 14, hit on the FAN SONG; capturing the island kills
  it) but not one of the island's "AA guns" (`aliveAA` skips it, so the enemy economy and the raid logic are unchanged).
- Behaviour (brain.js + tune.js `DEF.sa2`, game numbers): the SPOON REST turns all the time and paints anything airborne
  within 3.6 km (RWR search strobe `S`); the FAN SONG slews onto a target that is at least **55 m above the ground**
  (the SA-2's weakness: go low, the track breaks below 70 % of that), builds a lock in 3 s (+1 s for the missile), the
  ready rails slew to the lead point with a loft while the lock builds, and a **two-round salvo** leaves the rails that
  are on the intercept (a rail that is not laid yet holds the launch). Range 300-2400 m, 560 m/s after a 3 s boost,
  turn 0.6 rad/s, proximity fuse 40 m (the real warhead's lethal radius is 65-250 m), 0.6 player damage.
  **Radio command guided**: guided only while the FAN SONG sees the target; **flares do not decoy it**
  (`msl.radar`), chaff gets a 42 % roll and jams the site's lock out to 2.6 km.
- Reload: an empty rail turns inward and lowers; the PR-11 drives round the ring road (r 14.5 m, never through the
  FAN SONG), stops facing the centre, backs its trailer to the beam's front and the round slides off booster first onto
  the rail (5 s); it drives home and fetches the next round (14 s). One loader per battery: the rails come back one by
  one. (Real: ~12 min a rail; the direction of loading is INFERRED.)
- Knocked out (war.js `killStruct` -> `setState('destroyed')`): the battery stays as a scorched wreck (antennas down,
  rounds gone) instead of vanishing; a new battery brought in later clears the wreck first.
- Shape from the photographs: the SM-63 was rebuilt after comparing with the St Petersburg photos (the beam runs
  UNDER the round from a trunnion at the rear of a chamfered body, the booster overhangs, an angled blast deflector
  behind); the FAN SONG after the 1981 / 1985 DoD photos (a separate antenna post on a trailer with a lattice
  platform, not a cabin with antennas on its roof); evidence `sandbox-05-sa2-launcher_side.png` next to
  `ref-photo-sm63-2016-pd.jpg`.
- Cost: one battery = 53 meshes (draw calls) / 23.8 k triangles at LOD0 (every vehicle has moving parts); the HAWK
  platoon 26 / 5.8 k. Inside the PERF-BUDGETS vehicle class (a truck: 110 / 60 k). No LOD yet (open item).

### The missile in flight (`game/js/units/defence/samfx.js`)
Drawn from the simulated missile each frame (brain.js `updateMissiles`, `sr71play.js`, the HAWK battery):
launch flash, dust and booster smoke blown across the ground round the rail; long booster flame and the thick white
booster trail; **staging**: the spent booster leaves as a free body, tumbling, trailing smoke, falls and kicks up dust
where it lands; sustainer flame and a thinner grey trail (guidance course changes show as bends); motor out = coast;
the end: a grey-black airburst with fragments (proximity fuse or command self-destruct) or a ground burst. Puffs go
through the game's pooled GPU point sprites (`fx.add` / `fx.mix`, fixed pools; no allocation per puff), spacing set
per phase so a trail stays a line at any frame rate; at most 30 puffs a frame per missile.

### TALON round (`sam_talon.js`)
The seized Pantsir's 57E6-class round: booster + dart; the booster burns 1.1 s and drops off, the dart flies on with a
faint tracer trail (the real dart is unpowered; the tracer is for readability). Flares still decoy it (game rule kept)
and the decoyed round visibly turns to the flare.

### WESTGATE HAWK platoon (`sam_hawk.js`)
Improved HAWK assault fire platoon east of the fuel farm (base frame u 900, v 600): three **M192** launchers with three
**MIM-23B** each hung under the launch beams, the **AN/MPQ-50 PAR** and **AN/MPQ-48 CWAR** turning (20 rpm), the
**AN/MPQ-46 HPIR** with its two dish drums sector-searching and then laying on a target, the command post van. The old
rule (an SA-2 round inside 15 km of the field below 20,000 ft is destroyed) now **launches a HAWK** at each round
(the HPIR and a launcher lay on it, the HAWK flies a pursuit, game speed 1500 m/s) and the round is removed when the
HAWK reaches it ("HAWK: SAM INTERCEPTED"); with no HAWKs left on the rails the old instant rule still applies. Reload is
timed (45 s a round); the M501 loader is not modelled.

### Flares, every dispenser (`cm.js`)
The flare candle is brighter and bigger for everyone (Huey M130, Hornet and Tomcat ALE-39, the WASPs): an HDR
white-hot core (colour > 1, so the tone mapping keeps it white against a bright sky), a warm halo, a thicker white
smoke trail. The one-frame sprites (flare core / halo, the SAM nozzle glow) now live `max(base, 1.5 dt)`, so they
do not vanish at low frame rates (they did at the headless 1-5 fps, and would under a heavy frame).

### SR-71
- **No flares or chaff** (confirmed: SR-71A-1 flight manual 1986/89, section IV "Defensive (DEF) systems": DEF A2, C2,
  H, M, "defend the aircraft by electronic means", RSO-controlled; the words chaff / flare do not occur in the three
  volumes). Nothing added.
- **DEF ECM at game level** (`sr71play.js` `SR71CFG.DEF`, **SHIFT+K** toggles DEF power, on by default "as briefed"):
  with DEF on, an SA-2 battery cannot get a firing solution beyond **30 km** (burn-through; 45 km with DEF off) and a
  burst near her is defeated with probability 0.35 (the old ECM roll, now only with DEF on).
- The long-range SAMs now come **from the batteries** (`craftsr71.js samSites`): a dead battery fires no more; every
  round is laid on a real rail (`brain.js remoteLaunch`), drawn by samfx (booster 12 s here, the SR-71 sim's own boost)
  and needs a loaded rail.

### Flares for the aircraft
| Aircraft (1980) | Dispenser? | Done |
|---|---|---|
| UH-1H | M130 (existing) | unchanged |
| F/A-18A | ALE-39 (existing) | the SAM lamp also lights for an SA-2 lock |
| **F-14A** | **yes**: NATOPS 01-F14A-1 (1972) fig. 1-2 shows the "CHAFF & FLARE DISPENSER" (ALE-29A) in the aft fuselage, fig. 1-4 item 36 CHAFF/FLARE DISPENSE panel and 38 the programmer on the RIO's right console, fig. 1-53 the pilot's DLC/CHAFF switch; by 1980 the fleet fit was the 60-cartridge ALE-39 (the date of the change-over was not found in a public source: flagged) | **ALE-39**: two boxes under the beavertail between the nozzles just aft of the hook pivot (INFERRED from photos), 30 flares + 30 chaff, a press = a pair; **Insert / Delete** and the HOTAS flare / chaff buttons (the Hornet's keys; Semicolon / Quote are the Tomcat's trim, so not those); the RIO's right console CHAFF / FLARE panel shows the counters (replaces the NAV MODE placard); rearmed on deck with the stores; FLR / CHF in the weapons line |
| C-130H / KC-130R | **no** standard dispenser fit in 1980 found (ALE-40 / AAR-47 fits came later; no dated source either way) | not added (open item if a 1980 source turns up) |
| CH-46E | **no** dispenser found for 1980 (ALE-39 on CH-46E and later ALE-47 are 1980s-2000s survivability upgrades) | not added |
| SR-71A | **no** (manual, above) | DEF ECM instead |

### RWR
- brain.js adds the SPOON REST search strobe (`S`, lock 0, dim on the APR-39), the FAN SONG as `2` while it tracks
  (lock building on the strobe, locked once the lock is full; firing while a salvo is under way), and every guided
  round as `M` (existing). The Hornet's SAM lamp lights for `2` too. The Tomcat's ALR-45 scope now shows the defence
  picture (`S`, `2`, `8` = TALON, `A`, `L`, `M`) and its LAUNCH light comes on for a SAM in the air.
- States match the models: search = SPOON REST turning (and FAN SONG sector search); tracking = FAN SONG on you and
  rails slewing; locked = rails laid; launch = the round in the air.

## 3. Dimension table (model metres; `SA2` / `HAWK` / `TALON_RND` constants)

| Item | Value | Source |
|---|---|---|
| V-750 length | 10.60 m | FM 100-2-3 (1991) SAM table |
| V-750 diameter | booster 0.65 m, sustainer 0.50 m (FM: 0.70 m overall) | Wikipedia cross-check, FM |
| booster length / fin span | 2.75 m / 2.56 m | photos (St Petersburg 2007/2016), INFERRED |
| wing span / canards / tail controls | 1.70 / 0.86 / 1.22 m | photos, INFERRED |
| SM-63 beam (forward of trunnion) / trunnion height | 6.0 m / 2.05 m | photos, scaled on the round's 10.6 m |
| SM-63 base | 6.6 m outriggers, body 4.6 x 2.3 x 1.3 m | photos |
| FAN SONG E troughs | horizontal 4.4 x 1.5 m, vertical 1.6 x 4.4 m, LORO 1.9 m, command dish 1.8 m | DoD photos 1981/1985 scaled on the 2.4 m trailer cabin, INFERRED +-10 % |
| SPOON REST array | 8.6 m, 2 x 6 yagis 2.6 m | photo (CC BY), measured |
| ZiL-157 | 6.92 x 2.32 m, wheels 1.08 m, wheelbase 3.665 + 1.12 m | headline data |
| MIM-23B | 5.03 m, 0.36 m, span 1.19 m | FAS / Army headline figures |
| 57E6-class round | 3.2 m, booster 0.17 m, dart 0.09 m | public headline figures |

**Blueprint process status: partial.** No open-access dimensioned three-view of the V-750, SM-63, SNR-75 or P-12 was
found (FM 100-2-3 has halftone photos only; the US Army recognition manuals with line drawings were not found as public
scans). The models are built from a dimension table + dated public-domain photographs; **no three-view IoU fit was
possible** (the skill's >= 0.97 bar is not met / not measurable). Open item: find a public drawing (e.g. a DIA / Army
recognition guide with SA-2 line art) and fit the round and the launcher.

## 4. Tests (headless, one at a time)

| Run | Result | Notes |
|---|---|---|
| syntax | 708/708 | |
| types | 556 = baseline after merging ngc/shader-library ba38a14 | |
| node: defenceunitsbench | 9/9 (new SA-2 battery check: search radar, low floor, lock, laid rail fires, PR-11 reload) | |
| node: sr71bench 24/24, airbasebench ALL PASS, jetbench 24/24, warsimbench 20/20 | pass | tomcatbench / tomcatsysbench: the jetfingerprint item fails on ngc/shader-library too (Hornet hash; jetfm.js untouched here) |
| sams.mjs (sandbox: models, the engagement stage by stage, HAWK) | 5/5 (merged head) | |
| samgame.mjs (Hornet vs IRONHOLD SA-2, Tomcat ALE-39, SR-71 long-range shot) | 7/7 (merged head) | headless ground camera shots in the cockpit view are unreliable (the override only applies to the chase camera) |
| countermeasures.mjs | 13/13 (merged head) | TALON darts decoyed by the brighter flares |
| defence.mjs | 11/11 | before the merge |
| smoke.json 5/5, tomcatdev 1/1 | pass (merged head) | |
| sr71.mjs | 9/9 after the fixes | first run 8/9: the battery had no loaded rail left (peace, ff() does not tick the war); fixed (idle batteries reload when the war ticks; refill() fixture before the slow pass) |
| defencewar.mjs | first run 3/5: (a) the expectation listed only talon / lance for enemy aa (now accepts sa2), (b) "MISSILE LAUNCH" missing from the feed (the SA-2 feed said SAM LAUNCH and shared the throttle; now MISSILE LAUNCH) | **rerun stopped at close-out: UNTESTED after the fix** |
| airbasesr71.mjs | first run 24/26: the SR-71 was **shot down by an SA-2 near WESTGATE** (the HAWK took too long to reach the round; the old rule removed it at once) | fixed (an engaged round is doomed and cannot hurt her; 14 s fallback); **rerun not done: UNTESTED after the fix** |

## 5. Open items
- **Untested after the last fixes:** defencewar.mjs and airbasesr71.mjs (see section 4); rerun both on a quiet PC.
- SA-2 / HAWK: no three-view fit (no public drawing found); the M501 HAWK loader; PR-11 drives as one rigid body
  (no articulation); the loader path is a ring road (it can clip a tree or a village house on some islands).
- Sound: uses the existing `snd.launch` and `sfx.boom`; missing for Codex: a booster roar that follows the round, the
  staging pop, the SPOON REST / FAN SONG hum near the site, the PR-11 engine, the HAWK launch.
- The SR-71 SAM's flight is still the sr71play model (booster 12 s); DEF has no cockpit switch (SHIFT+K, the RSO's DEF
  panel figure is in the manual, fig. 4-37: open item for the RSO cockpit).
- Batteries cost (meshes / triangles) - see section 4; LOD / mergeUnit for the static vehicles is an open item.
