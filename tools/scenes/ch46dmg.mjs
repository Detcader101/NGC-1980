// CH-46 component damage in the game (ngc/look-damage): ch46damage.js on the player's Sea Knight on the ALBATROSS deck,
// in a hover off her bow - a fire in no. 2 (FIRE 2 lamps by the master cautions, flame and smoke at the right nacelle), a holed
// sponson and the aft transmission running dry (smoke at the aft pylon, the caution panel), O: the fire bottle, then a
// hit through the cabin roof onto the sync shaft, and the ground crew's repair on the deck.
//   CHROME_PATH=... node snap.mjs scenes/ch46dmg.mjs
const C = '__G.ch46C';
export default {
  name: 'ch46dmg',
  query: '?debug&auto&kb&peace&res=0.5',
  run: async (h) => {
    await h.waitFor("window.__G && __G.G.state === 'play' && __G.Z.alive", 40000); await h.wait(800);
    await h.eval('(__G.G.mat = 200, __G.commander.open(), 1)'); await h.wait(400);
    const idx = await h.eval(`__G.roster.findIndex(r => r.id === 'ch46')`);
    for (let i = 0; i < idx; i++) { await h.key('tap', 'ArrowDown'); await h.wait(100); }
    await h.key('tap', 'Enter'); await h.wait(1500);
    await h.expect(`__G.G.craft === 'ch46' && ${C}.present()`, 'in the CH-46 on the deck');
    await h.eval(`(() => { const P = ${C}.P; if (!P.running()) { P.toggle('start'); } return { running: P.running(), rpm: P.S.rpm }; })()`);
    await h.waitFor(`${C}.P.S.rpm > 0.9`, 240000);
    await h.expect(`${C}.P.sys.cautions.filter(c => /CHIP|HYD PRESS|XMSN OIL/.test(c)).length === 0`, 'rotors at speed, no damage captions');
    // ---- off the deck (the carrier is a service point: its crew would fix her at once): in a hover 120 m up, 300 m off
    await h.eval(`(() => { const P = ${C}.P, b = P.S.body.pos; P.reset({ pos: [b[0] + 300, 120, b[2]], yaw: 0, landed: false, fuel: 80 }); P.coll = 0.62; return { y: P.S.body.pos[1], rpm: P.S.rpm }; })()`);
    await h.wait(1500);
    // ---- hits: no 2 on fire, a holed sponson, the aft transmission losing oil
    await h.eval(`(() => { const P = ${C}.P; P.hp.eng2 = 0.3; P.dmg.ignite(1); P.hp.fuel = 0.5; P.hp.axmsn = 0.3; ${C}.view = 'chase'; ${C}.orbitTo(2.4, 0.1, 30); return 1; })()`);
    await h.wait(2500); await h.shot('fire-no2-chase');
    await h.expect(`${C}.P.dmg.fire[1] === 1 && ${C}.P.sys.cautions.includes('XMSN OIL HOT')`, 'no 2 burning, XMSN OIL HOT');
    await h.eval(`(${C}.orbitTo(-2.4, 0.3, 26), 1)`); await h.wait(2000); await h.shot('fire-no2-other-side');
    await h.eval(`(${C}.view = 'cockpit', ${C}.lookAt(0.0, -0.3), 1)`); await h.wait(1800); await h.shot('cockpit-fire-lamps-caution-panel');
    await h.eval(`(${C}.lookAt(0.0, -0.75), 1)`); await h.wait(1500); await h.shot('cockpit-caution-panel');
    // ---- O: the fire bottle
    await h.key('tap', 'KeyO'); await h.wait(500);
    await h.eval(`(() => { const D = ${C}.P.dmg; if (D.fire[1]) D.extinguish(); return { fire: D.fire, bottles: D.bottles }; })()`);
    await h.expect(`!${C}.P.dmg.fire[1] && ${C}.P.dmg.bottles < 2 && ${C}.P.sys.ecl[1] === 0`, 'fire out, no 2 shut down');
    await h.eval(`(${C}.view = 'chase', ${C}.orbitTo(2.0, 0.15, 30), 1)`); await h.wait(2500); await h.shot('after-bottle-smoke');
    // ---- the ground crew on the deck (the carrier is a service point): parts back, bottles refilled
    await h.eval(`(() => { const P = ${C}.P; for (let i = 0; i < 60; i++) P.repair(0.1); return { dmg: P.damaged(), bottles: P.dmg.bottles }; })()`);
    await h.expect(`!${C}.P.damaged() && ${C}.P.dmg.bottles === 2`, 'the ground crew (P.repair, what the deck / a pad does)');
    // ---- a hit through the cabin roof onto the sync shaft with the rotors turning: the aircraft is lost
    await h.eval(`(() => { const P = ${C}.P; P.sys.ecl[1] = 1; P.hp.sync = 0; return 1; })()`); await h.wait(1500);
    await h.expect(`!${C}.P.alive || /SYNC/.test(${C}.lostWhy || ${C}.P.dead || '')`, 'sync shaft gone: rotors desynchronised, lost');
  },
};
