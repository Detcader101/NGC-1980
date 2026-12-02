// C-130H component damage in the game (ngc/look-damage): c130damage.js on the air base's C-130 (the player's) - a fire
// in no. 2 (overhead FIRE light, MASTER CAUTION, flame and smoke from the nacelle), the flight engineer pulling the
// handle when the pilot does not, holed left wing tanks venting fuel, a utility hydraulics leak (mist from the wheel
// well, FLAP JAM), the engineer's caution panel, a prop overspeed; then back on the ramp: the maintenance crew's repair.
//   CHROME_PATH=... node snap.mjs scenes/c130dmg.mjs
const C = '__AIRBASE.c130C';
export default {
  name: 'c130dmg',
  query: '?debug&auto&kb&peace&res=0.5',
  run: async (h) => {
    await h.waitFor("window.__G && __G.G.state === 'play' && window.__AIRBASE", 40000); await h.wait(800);
    await h.eval('(__G.commander.open(), 1)'); await h.wait(400);
    const idx = await h.eval(`__G.roster.findIndex(r => r.id === 'c130')`);
    for (let i = 0; i < idx; i++) { await h.key('tap', 'ArrowDown'); await h.wait(100); }
    await h.key('tap', 'Enter'); await h.wait(1200);
    await h.expect(`__G.G.craft === 'c130' && ${C}.present()`, 'in the C-130 on the ramp');
    // in the air over the base, 200 KIAS, the autopilot holding track and height
    await h.eval(`(() => { const D = ${C}, S = D.S, p = S.pos.clone(); p.y += 900; S.reset(p, S.heading, 60, { flap: 0, gear: 0, lever: 60 }); S.fuel = 8000; D.ap = { track: S.track(), alt: p.y, kias: 200 }; window.DM = D.damage(); return { y: Math.round(p.y), lit: [...DM.lit] }; })()`);
    await h.wait(3000);
    await h.expect(`!${C}.S.onGround && DM.lit.size === 0 && !DM.critical()`, 'clean: no engineer cautions');
    // ---- hits: a fire in no. 2, holed left tanks, the utility system leaking
    // the flight deck first: the overhead FIRE light lit the moment no. 2 catches (before the engineer pulls the handle)
    await h.eval(`(${C}.view = 'cockpit', ${C}.lookAt(0.0, 0.85), DM.hp.eng4 = 0.3, DM.ignite(3), 1)`); await h.wait(1200); await h.shot('deck-overhead-fire-light-no4');
    await h.expect(`DM.fire[3] === 1`, 'no. 4 burning, its FIRE light on');
    await h.eval(`(DM.hp.eng2 = 0.3, DM.ignite(1), DM.hp.fuelL = 0.3, DM.hp.hydUtil = 0.35, ${C}.view = 'chase', ${C}.orbitTo(2.2, 0.12, 55), 1)`);
    await h.wait(2500);
    await h.expect(`DM.fire[1] === 1 && ${C}.S.eng[1].fire === true && DM.lit.has('FUEL LEAK L')`, 'no. 2 burning, left tanks leaking');
    await h.shot('fire-no2-fuel-leak-chase');
    await h.eval(`(${C}.orbitTo(-2.6, 0.25, 50), 1)`); await h.wait(2000); await h.shot('fire-no2-from-above-left');
    await h.eval(`(${C}.view = 'cockpit', ${C}.lookAt(0.0, -0.1), 1)`); await h.wait(1200); await h.shot('deck-master-caution');
    await h.eval(`(${C}.lookAt(-0.1, 1.0), 1)`); await h.wait(1200); await h.shot('deck-engineer-caution-panel');
    // the flight engineer: the pilot did nothing for 6 s -> the handle pulled, a bottle gone
    await h.eval('1'); await h.wait(6000);
    await h.expect(`DM.bottles < 2 && ${C}.S.eng[1].cond === 'feather'`, 'the engineer pulled no. 2 fire handle');
    await h.eval(`({ fire: DM.fire, bottles: DM.bottles, lit: [...DM.lit] })`);
    // utility fluid gone: the flaps will not move
    await h.eval(`(DM.hydQ.util = 0, ${C}.S.flapSel = 0.5, 1)`); await h.wait(3000);
    await h.expect(`DM.lit.has('UTIL HYD') && ${C}.S.flap < 0.02 && DM.lit.has('FLAP JAM')`, 'no utility: flaps jammed');
    await h.eval(`(${C}.lookAt(-0.1, 1.0), 1)`); await h.wait(1500); await h.shot('deck-engineer-panel-after');
    // a prop governor failure on no. 3: overspeed, then the pitch lock
    await h.eval(`(DM.hp.prop3 = 0.3, 1)`); await h.wait(6000);
    await h.eval(`({ n3: ${C}.S.eng[2].N, lit: [...DM.lit] })`);
    await h.expect(`${C}.S.eng[2].N > 1.02 || ${C}.S.eng[2].cond === "feather"`, 'no. 3 prop overspeed (or the engineer feathered it)');
    await h.eval(`(${C}.view = 'chase', ${C}.orbitTo(0.9, 0.05, 60), 1)`); await h.wait(2500); await h.shot('after-drill-smoke-vapour');
    // ---- the maintenance crew: back on the ramp (a fresh sortie) she is whole
    await h.eval(`(${C}.spawnAt(__AIRBASE.AIRBASE.spot('c130', 'ramp'), 'hot'), { dmg: DM.damaged(), bottles: DM.bottles })`);
    await h.expect(`!DM.damaged() && DM.bottles === 2 && ${C}.S.eng.every(e => e.fire !== true)`, 'repaired on the ramp');
  },
};
