# ngc/catfix: "jets crash on the cat shot, some obstacle at the end of the carrier" (2026-10-30)

Jay Jay, playing ngc/shader-library 072ea55 on :8814: the jet crashes on the shot at the bow ("the upgraded jet").

**Status: cause found. The look-carrier agent's node-only bench confirmed it, and the code review here agrees.
No game code changed on this branch: the fix belongs in albatross.js, which ngc/look-carrier owns and is rebuilding.**
Stopped at Jay Jay's closeout.

## Cause
The forward PARKED Hornet on the starboard bow, `albatross.js`: `const hornets = [[12.6, -47, 0.62], [13.0, -33.2, 0.62]]`.
Parked aircraft are solid. `hornetGeo()` = `bake(buildJetMesh(1).group)` -> `heightField()` -> the deck's
`parts.localDeck` (`deckWith`) -> `war.deckY` -> `main.js jetGroundY` / `groundY`, which the airframe's gear and HULL
checks use (`units/air/airframe.js hull()`: a HULL point below "ground" at more than 9 m/s relative = `die('crash')`).
The look-units Hornet rebuild (merge **ef22aba**, `jetmodel.js` from the NASA three-view: nose now at z -10.47, nose
to main gear 9.2 -> 11.1 m) made that baked mesh longer, but the parked jets stayed where they were. Turned 0.62 rad,
the parked jet's nose now sits at ship-frame x ~6.25, z ~-55.25, ~1.9 m above the deck. My own estimate from the HULL
nose point was x 6.5, z -55.5. A jet on cat 1 runs down x = -2.5. At the end of the stroke (lz -50) and just after it,
the jet passes lz -55. With 20 deg sweep, the Tomcat's starboard wingtip is at x ~7.27, about 2.4 m up. It meets the
parked Hornet's nose cells, `hull()` sees "ground" above the wingtip at 40+ m/s relative, and the Tomcat crashes.
tools/catdeckbench.mjs (look-carrier agent, load-independent) on 072ea55: Tomcat launches crash in 2-4 of 6 runs in
every sea state, because the deck's roll and heave decide whether the tip clips. Hornet launches pass.

## Does anything also hit the Hornet's own launch?
Not found.
- On cat 1 the Hornet's starboard wingtip is at x -2.5 + 5.8 = 3.3, about 3 m clear of the parked nose.
- The other Hornet contact changes in jetfm.js (ef22aba) stay clear at release:
  - GEAR nose z -4.6 -> -4.913, track 3.088 m.
  - HOOK_TIP z 5.89.
  - HULL rebuilt. The CG is 1.92 m over the deck and the nose HULL point 1.56 m up. The nozzle points
    [+-0.38,-0.55,6.0] are 1.37 m up and still ~0.3 m clear at 10 deg nose-up. The old [+-0.62,-0.72,7.6] touched
    at ~9 deg, so this is better than before.
- airframe.js (the cat: CAT_X -2.5, stroke -6 -> -50) and the ALBATROSS deck and hull code are unchanged since f8abdbb.
- My headless Hornet probe (tools/scenes/catprobe.mjs) reached the stroke and left the shuttle. Under load ~70,
  Chrome then closed the target before the log was read (run 2026-10-30_16-18-18-catprobe, no data).

"The upgraded jet" is most likely the Tomcat: look-tomcat (35608e6) rebuilt it too, so both jets are "upgraded" in
this build. A Hornet run of catprobe on a quiet PC would still be worth doing to close this out.

## Fix (for ngc/look-carrier, in albatross.js; not edited here)
1. Move the forward parked Hornet aft or outboard, or turn it, so its whole height field stays clear of:
   - the cat 1 and cat 2 lanes, plus a Tomcat half-span at 20 deg sweep (~9.8 m) and a margin;
   - from the end of the stroke through the flyaway to the bow (lz -66).

   chocks() follow the same list.
2. Add a guard: a node check that samples war.deckY along each cat lane, +- the widest launcher's half-span, from lz
   CAT_Z0 to the bow, and fails on anything above the deck. That stops a future model rebuild growing into the lane.
3. Run catdeckbench, catshot, jettrap, deckseq, smoke, jetbench, tomcatbench and airbench, one at a time.
4. Take screenshots of clean Hornet and Tomcat launches (deck and chase views).

## Other leads checked (not the cause)
- look-damage (navaldamage.js): war.js sets `u.p.y = -NS.settle` only for a ship that has a damage model, which
  happens after a hit.
- look-terrain: jetGroundY = max(terrainH, 0, deckY). The cat only fires when ctx.catClear() reports open water ahead.
