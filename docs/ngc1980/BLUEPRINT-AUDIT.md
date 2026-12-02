# NGC-1980 blueprint audit: every real-world model in game/js

Branch `ngc/look-units`, 2026-10-29. The user (Jay Jay): "make sure you have an agent blueprint skill every unit". Every
real-world unit gets the milsim-blueprint treatment (`~/.claude/skills/milsim-blueprint/SKILL.md`): one real airframe or
vehicle at one date, open-access dimensioned drawings sorted by licence, a cited dimension table, a three-view trace,
a loft, a fit (IoU >= 0.97, max gap ~1 % per view), a dated-photo side-by-side, then detail by station.

Build method key: **box** = primitives and hand-placed points (BoxGeometry / Cylinder / slab outlines at eyeballed
coordinates); **dims** = overall dimensions from a TM or Jane's but the shape eyeballed inside them; **drawn** = traced
from a drawing and fitted. Nothing below is "drawn" yet except the units other agents own.

Source key: **PD** public domain (US government work), **CC** Creative Commons, **(c)** copyrighted (measure only),
**-** not found yet. "Found" means located and licence-checked; "candidate" means the document is known to contain the
figure but is not downloaded yet (fetched when that unit is rebuilt).

## Owned by other agents (not touched here)

| Unit | File(s) | Owner |
|---|---|---|
| UH-1H Huey | `hueymodel.js`, `hueyhifi.js`, `hueycockpit.js`, `heli.js` | ngc/look-huey (TM 55-1520-210-10, fitted 98 %); ngc/look-huey-2 (cockpit: overhead console traced from -10 fig. 2-5 sheet 3 into `uh1overhead.json`, armoured seats from fig. 2-3, cyclic grip / collective head per para 2-29 / 2-30; skin joints from -23-1 figs 2-4 / 2-5; FM tail rotor at FS 479.4) |
| F-14A Tomcat | `units/air/tomcat*.js`, `ships.js buildTomcat` | ngc/look-tomcat (NASA TP-2769 / TM-83250, NATOPS 1972 fig. 1-3 pilot panel); ngc/look-tomcat-2 (NATOPS 1972 fig. 1-4 RIO panel traced: `tools/blueprint/f14a/panel-rio.json`; RenderKit levels 150 / 700 m + mergeUnit; pilot side consoles per fig. 1-3 items 1-10 / 51-62 still OPEN) |
| SR-71 | (new) | ngc/look-sr71 |
| People, figures, deck crew, pilots in seats | `units/infantry/*fig*`, `soldiermodel.js`, `deckcrew.js`, `marinefigure.js` | ngc/look-people |
| Buildings, bases, landing hard, hangars | `world/*`, `interiors/*`, `units/armor/lcm8.js buildHardMesh` | ngc/look-buildings, ngc/look-airbases |

## Real-world units in scope (rebuild order)

| # | Unit (pin) | File(s) | Current build | Sources | Licence | Priority |
|---|---|---|---|---|---|---|
| 1 | **F/A-18A Hornet**, FSD #3 BuNo 160777 (NATC Patuxent River, USS America trials Oct-Nov 1979), gull grey over white | `jetmodel.js` (exterior), `jetcockpit.js` (cockpit) | box: 17 hand-typed rings; nose-to-main-gear 9.2 m against the real 11.1 m; cockpit a box grid | **found**: NASA DFRC three-view (Commons, 2865 px, clean line art); NASA F-18 HARV three-view (3030 px); NATOPS A1-F18AC-NFM-000 (2008) para 1.1.2 dimensions and fig. FO-1 front cockpit F/A-18A ("aircraft thru 161528" panels); USN 1977 drawing; dated photos (YF-18A 160777 on USS America 1979, YTF-18A at Pax 1981) | PD (NASA, USN) | **1 (player jet)** |
| 2 | **CH-46E Sea Knight**, a 1980 HMM squadron airframe | `units/air/rotary/ch46model.js`, `ch46cockpit.js` | box: rounded-rect rings at eyeballed stations | Commons 3-view line drawing (574 px, PD, low-res); candidate: NATOPS NAVAIR 01-250HDC-1 dimensions figure, TM 55-1520-? (H-46 is Navy-only: NAVAIR) ; NASA Ames tandem-rotor reports | PD / candidate | 2 (player-flyable transport) |
| 3 | **KC-130R / C-130H Hercules**, VMGR-152 1980 | `units/air/c130model.js`, `c130cockpit.js` (public API C130M, createC130Sim, buildC130Deck must stay) | **drawn**: exterior fitted side 0.983 / top 0.989 (c7b96e5); flight station traced from T.O. 1C-130B-1 (1970) figs. 1-10, 1-11, 1-16, 1-20, 1-76, 1-77 (look-units-2) | **found**: USAF T.O. three-view of the C-130A (Commons, PD); T.O. 1C-130B-1 flight manual C-130B/E 1970 (usaf-sig.org, PD); dated photos (KC-130R 1978, USMC KC-130F cockpit 1966, RNZAF C-130H cockpit 1998) | PD / CC | 3 (done) |
| 4 | **M60A3 TTS**, 1980 US Army (USAREUR, MERDC) | `units/armor/tankmodel.js`, `tankinterior.js` | dims (TM 9-2350-253-10 overall) + boxes | candidate: TM 9-2350-253-10 fig. 1-x (not online yet found); DTIC reports with M60 drawings; Commons dated photos (Reforger 82 left side, 3AD 1980s) | PD (TM) | 4 |
| 5 | **M113A2**, 1980 US Army / USMC | `units/armor/m113model.js`; also the hull of `defence/models.js buildVADS` (M163) | dims + boxes | candidate: TM 9-2300-257-10 (M113A2 family) general data figure; FM 23-? ; Commons photos | PD | 5 (also fixes the M163 VADS hull) |
| 6 | **M151A2 MUTT** | `units/wheeled/m151model.js`, `cabin.js`, `interior.js` | **drawn** (ngc/look-wheels-naval 5fa7b82): side traced from a PD square-on photo (near-side panels, hub-registered), plan from the TACOM underside drawing, front from the PD head-on photo; side IoU 0.315 -> 0.892, top 0.927 -> 0.959, front 0.908 -> 0.974; dash laid out from a 1971 M151A2 photo | Commons PD photos (JeepRightTopDownM151, JeepFrontM151), TACOM "drawing under clean" (PD), CC BY-SA interior photos; no orthographic side elevation is public | PD / CC | done |
| 7 | **M35A2** 2 1/2-ton 6x6 | `units/wheeled/m35model.js` | **drawn from a photo** (e56a6c2): CC0 three-quarter photo traced by camera pose (EXIF focal length, tyre points); side IoU 0.568 -> 0.824; cab 0.3 m forward, stack / tank / air cleaner per TM 9-2320-209-10-1 figs. 2-5, 2-10 | CC0 photo (Kaiser M35A2 1969), TM 9-2320-209-10-1 tables 2-2 / 2-3 (PD); no orthographic drawing or square-on open photo found | PD / CC0 | done (an orthographic elevation would lift the fit) |
| 8 | **LCM-8 Mod 1** (steel) | `units/armor/lcm8.js` (armour delivery) and `units/wheeled/lcm8model.js` (truck delivery): **two models of one craft**, unify | dims (Jane's 1980-81) + boxes | candidate: NAVSEA / Army TM 55-1905-220-14 (LCM-8) general arrangement; FM 55-50 | PD | 8 |
| 9 | **ALBATROSS** CV-44 = Midway (CV-41) as of 1980, at the game's 0.43 hull scale | `units/naval/albatross.js`, `cv41plan.js`, `interiors/shipint.js`, `shipgeo.js`, `bridgegear.js` | **drawn (plan)**: angled deck traced from the PD 1970 deck plan (ngc/look-carrier); core deck kept for gameplay (plan IoU 0.83 by design); island, bridge, Pri-Fly from dated photos | **found**: USN 1970 deck plan (Commons, PD), 1979-81 USN photos (PD), museum bridge / Pri-Fly photos (PD, CC BY-SA); no PD side elevation | PD / CC | 9 (ships), done by ngc/look-carrier |
| 10 | Phalanx Mk 15 CIWS (Block 0, 1980) | `defence/models.js buildCIWS`, wrapped by `naval/mounts.js buildPhalanx` (**one model**, 067d12f) | **from a dated photo**: 1986 DoD photo of a Block 0 on USS Saratoga, scaled on the published 4.7 m; M61A1 barrels 1.52 m | reference/ciws-sparrow (PD) | PD | done |
| 11 | NATO Sea Sparrow Mk 29 launcher | `defence/models.js buildSparrow`, wrapped by `mounts.js buildSeaSparrow` (**one model**, 067d12f) | **from the drawing**: US Navy 1975 GMLS Mk 29 Mod 0 drawing (two 2 x 2 pods on a yoke; the old models were the Mk 25 box), sizes INFERRED on the 0.38 m cell | reference/ciws-sparrow (PD) | PD | done |
| 12 | M163 VADS (Vulcan on M113) | `defence/models.js buildVADS` | box on M113 dims | TM 9-2350-300-10 (Texas Tech Vietnam archive has a copy), shares #5's hull | PD | 11 |
| 13 | ZSU-23-4 Shilka | `defence/models.js buildShilka` | box | US Army FM 100-2-3 / TC recognition drawings (PD) | PD | 12 |
| 14 | M16A1, M16A1+M203, M60 MG, M72A2 LAW, M1911A1 | `units/infantry/weaponmodels.js` (viewmodel + third person) | dims + extrusions | candidate: TM 9-1005-249-10 (M16A1), TM 9-1005-224-10 (M60), FM 23-25 (LAW), TM 9-1005-211-12 (M1911A1): all have dimensioned side views | PD | 13 (first-person: high visibility) |
| 15 | M67 / M18 grenades | `units/infantry/grenademodel.js` | lathe | FM 3-23.30 / TM 9-1330-200-12 figures | PD | 14 |
| 16 | M2HB, M85, M240 / M73 vehicle guns | in `tankmodel.js`, `m113model.js`, `vehicleguns.js`, `m35model.js` | boxes | TM 9-1005-213-10 (M2HB) | PD | with each vehicle |
| 17 | Heavy-drop rigging (Type V platform, G-11A) | `units/air/airlift/heavydropmodel.js` | **dims**: Type V platform to TM 10-1670-268-20&P (look-units-2) | TM 10-1670-268-20&P dimensional data; FM 4-20.102 honeycomb | PD | done |
| 18 | Mk-82, AIM-9L/H, (on the Hornet) | `units/air/storesgeo.js` | **drawn**: lathes from fact sheets, traced Mk 82 profile, AIM-9L planform from the 1975 USN photo (look-units-2) | USAF/NAVAIR fact sheets, Commons PD photos | PD | done |
| 19 | 1980 civilian cars: Land Rover Series III 109, Toyota Hilux RN37, VW Beetle 1200, Lada 2101 | `units/wheeled/civmodel.js` | **drawn** (a6d7de6): Land Rover from Mick Bell's 1/76 three-view (side 0.54 -> 0.94, front 0.93 -> 0.98, top 0.94 -> 0.93); Lada and Beetle from PD side elevations (0.58 -> 0.90, 0.73 -> 0.88); **Hilux not done** (no usable open reference; a PD photo was traced and rejected) | Mick Bell CC BY 4.0; Commons PD (Marseille77) | CC BY / PD | Hilux open |

## Real types in a fictional role (RUNAWAY side): lower priority

The machines' side uses modern hardware brought back through the jump (BIBLE). They are real types, so the same
method applies when they come up, but they are not 1980 equipment and the player mostly sees them at a distance.

| Unit | File | Current | Note |
|---|---|---|---|
| MV-22B Osprey (seized) | `units/air/rotary/mv22model.js` | **fitted** (look-units-2, 2026-10-30): stations, tail, wing height, nacelles, gear track to the 1990 NPS thesis three-view (Program Office / Bell-Boeing diagrams, measured only; ~36 px/m, overlays only, no IoU); `dev/mv22-ref.html` | a larger PD drawing (NAVAIR NATOPS / NASA) would allow a traced fit; RUNAWAY refit on top |
| LCAC (seized) | `units/groundwar/lcacmodel.js` | box | NAVSEA LCAC drawings (PD) |
| M1A2 SEPv3 and T-90M (seized) | `units/runaway/mbtmodel.js` | box | TM / recognition drawings (PD for the M1) |
| MQ-9 "REAPER", Shahed-136 | `units/air/rwmodel.js` | box | USAF fact sheets (PD); Shahed from open photos |
| Yara Birkeland class feeder | `units/naval/containership.js` | loft | builder's GA is (c) |
| Ford-class style KRAKEN | `units/naval/kraken.js` | rings | game-scale fictional |

## Fictional, out of scope

RW-4 SHRIKE (`rwmodel.js`), RW-3 WASP (`waspmodel.js`), RUNAWAY walker / STRIDER (`units/runaway/stridermodel.js`),
the hover tank (`hovertankmodel.js`), the sky carrier, RW-9 LEVIATHAN (`leviathan.js`), TALON and LANCE
(`defence/models.js`), the RUNAWAY point-defence laser (`mounts.js`), the FOUNDATION placeholder box car
(`units/placeholder/boxcarmodel.js`, superseded by the M151A2).

## Findings from the audit

- **The Hornet's proportions are the worst of the player aircraft:** nose tip to main wheels 9.2 m against the real
  11.1 m, wheelbase 5.2 m (real 5.51 m on the NASA drawing, 5.42 m Jane's), and the cockpit 0.9 m too far aft relative
  to the gear. Fixing the airframe moves the cockpit in the jet frame, so the cockpit is shifted as a block (see
  findings/look-units.md).
- **Duplicated models of one real item:** LCM-8 (two files), Phalanx (two), Sea Sparrow (two), M113 hull (M113A2 and the
  M163). Each pair should become one blueprint-built model with two call sites.
- **The ALBATROSS is deliberately 0.44 scale;** the blueprint method can still make its island, mounts, catapults and
  deck edge authentic at full size; the hull scale is a design decision for the user, not a modelling error.
- Order kept as briefed (Hornet, CH-46, C-130, M60A3, M113A2, M151A2, M35A2, LCM-8, then ships and weapons). One change
  worth considering: the M16A1 / M60 viewmodels are seen closer and longer than any vehicle; they could move up after
  the M60A3.
