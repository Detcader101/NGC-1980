#!/usr/bin/env node
// Golden traces for what the HORNET's HUD and displays are fed: game/js/jetplay.js `hudState(hover)` and the helpers it
// calls, `gunPipper()` (where the rounds fired now will be at the target's range), `ccip()` / `ccipFrom()` (the bomb's
// continuously computed impact point) and `carrierInfo()` (TACAN and ICLS on the angled deck). Rust side:
// native/crates/ngc-air/src/jetplay.rs (`JetPlay::hud_state`, `gun_pipper`, `ccip`, `carrier_info`), test
// native/crates/ngc-air/tests/jetplay_golden.rs `hud_state`.
//
//   node tools/golden/air/jethud.mjs
//
// The flights are jetplay.mjs's own (imported: the same frames, the same dice), plus situations they lack: the carrier
// approached on the landing line from beyond the ICLS range to over the deck, abeam outside the localizer cone and far
// out; a target walked along the nose from 300 m to 1.45 km (inside and outside the gun's 1200 m envelope) in A/A and
// in NAV with the trigger held; bomb runs in A/G over flat land, over rising ground and from too high for the CCIP
// to reach the ground, until the racks are empty. After a sampled frame (every 20th, every 8th in the flights of its own, and every frame where what the
// HUD shows changes kind) the record holds the layer's whole state (jetplay.mjs's `pstate`), the world, the units, the
// selected island and the hover id given to hudState; and what the JS computed: hudState's fields and the three
// helpers called unconditionally (the pipper only where the JS does not throw: jetplay.js reads the target's `u.v`
// without a guard).
import { writeGolden, report, game } from '../lib.mjs';
import { world, unit, unitSnap, v3, idOf } from './_support/play.mjs';

const { landFrame, DECKOPS } = await game('units/air/airframe.js');

// ------------------------------------------------------------------------------------------------ the tap
const cases = [];
let cur = null;
const ISLANDS = [{ name: 'KESTREL ISLAND', pad: { x: 2400, z: -3100 } }, null, { name: 'OSPREY', pad: { x: -800.5, z: 650.25 } }];
const HOVERS = [null, 'gear', null, 'mc', null, 'ddiL'];
const vv = v => (v ? v3(v) : null);
const carrierJ = c => (c ? { pos: v3(c.pos), dist: c.dist, brg: c.brg, icls: c.icls ? [c.icls.gs, c.icls.loc] : null } : null);
function hudJson(st) {
  return {
    power: st.power, battPower: st.battPower, batt: st.batt, apu: st.apu, crank: st.crank, cautLights: [...st.cautLights], ddiCautions: [...st.ddiCautions], ufcOpt: [...st.ufcOpt],
    flicker: st.flicker, mode: st.mode, arm: st.arm, agl: st.agl, bingo: st.bingo, avionics: st.dmg.avionics, fcsOk: st.dmg.fcsOk,
    tgt: st.tgt ? { u: idOf(st.tgt.u), name: st.tgt.name, pos: v3(st.tgt.pos), range: st.tgt.range, lock: st.tgt.lock, shoot: st.tgt.shoot, off: st.tgt.off } : null,
    seeker: st.seeker ? { dir: v3(st.seeker.dir), locked: st.seeker.locked } : null,
    pipper: vv(st.pipper), ccip: vv(st.ccip), carrier: carrierJ(st.carrier),
    radar: { range: st.radar.range, contacts: st.radar.contacts.map(k => ({ u: idOf(k.u), range: k.range, az: k.az, ship: k.ship, alt: k.alt, locked: k.locked })) },
    wpt: st.wpt ? { name: st.wpt.name, brg: st.wpt.brg, dist: st.wpt.dist } : null,
    cautions: [...st.cautions], masterCaution: st.masterCaution, fire: [...st.fire], lights: st.lights, pbrake: st.pbrake, warn: st.warn ?? null, hover: st.hover ?? null,
    cm: [st.cm.flare, st.cm.chaff, st.cm.queue.length], ufc: st.ufc,
  };
}
globalThis.__hudTap = (name, t, P, host, pstate) => {   // pstate: jetplay.mjs's snapshot of the layer
  if (!cur || cur.name !== name) {
    cur = { name, input: {}, recs: [], frame: 0, key: '', every: name.startsWith('hud-') ? 8 : 20, cap: name.startsWith('hud-') ? 400 : 90 };
    cases.push(cur);
    const isl = ISLANDS[cases.length % ISLANDS.length];
    host.ctx.selectedIsland = () => isl;   // read by hudState only
  }
  const f = cur.frame++;
  if (!P.active || !P.alive || cur.recs.length >= cur.cap) return;   // P.render draws the cockpit only then
  const H = P.__hud, ci = H.carrierInfo(), cc = H.ccip();
  const key = [P.mode, !!P.tgt, P.tgt && P.tgt.lock, P.tgt && P.tgt.range < 1200, P.firing, !!ci, !!(ci && ci.icls), !!cc, !!P.ejected, P.arm].join();
  if (f % cur.every !== 0 && key === cur.key) return;
  cur.key = key;
  const hover = HOVERS[cur.recs.length % HOVERS.length];
  const throws = !!(P.tgt && P.tgt.range < 1200 && !P.tgt.u.v);
  const helpers = { pipper: throws ? 'throws' : v3(H.gunPipper()), ccip: vv(cc), carrier: carrierJ(ci) };
  const isl = host.ctx.selectedIsland();
  const rec = { t, hover, island: isl ? { name: isl.name, x: isl.pad.x, z: isl.pad.z } : null, state: pstate(P), in: { world: host.W.desc(), units: host.units.map(unitSnap) } };
  rec.hud = throws ? null : hudJson(H.hudState(hover));   // (hudState calls gunPipper too)
  rec.helpers = helpers;
  cur.recs.push(rec);
};

// ------------------------------------------------------------------------------------------------ the flights
// (a dynamic import: the tap must exist before jetplay.mjs's top level flies its flights)
const { flight, place, on, at } = await import('./jetplay.mjs');

// a point of the angled deck's landing frame (u across, v along the approach: aft +) in the world, and its heading
function landPoint(W, u, v) {
  const c = landFrame({ x: W.c.x, z: W.c.z, yaw: W.c.yaw, deck: 8 }, {});
  const co = Math.cos(c.yaw), si = Math.sin(c.yaw);
  return { x: c.x + u * co + v * si, z: c.z - u * si + v * co, yaw: c.yaw };
}
// 1. TACAN / ICLS: on the landing line from 3.6 km out over the deck and past it; abeam outside the localizer; far out
for (const [nm, u, v, secs, alt, spd] of [['hud-icls', DECKOPS.LAND_X + 60, 3600, 52, 230, 78], ['hud-abeam', DECKOPS.LAND_X + 1500, 2000, 24, 400, 120], ['hud-far', 40, 9000, 6, 900, 150], ['hud-ahead', -30, -900, 10, 300, 100]]) {
  flight(nm, { secs, w: { kind: 'carrier', yaw: 0.3, speed: 6 },
    setup: (P, host) => { const p = landPoint(host.W, u, v); place(P, { x: p.x, z: p.z, yaw: p.yaw, airborne: true, alt, speed: spd, thr: 0.55 }); P.J.gear = P.J.gearCmd = 1; P.J.flapSel = 2; },
    script: t => ({ keys: on(t, 20, 21) ? ['KeyD'] : on(t, 22, 23) ? ['KeyA'] : [] }) });
}
// ... and across the localizer cone's edge (|lx - LAND_X| = 0.4 R at R = 2250 m)
flight('hud-cone', { secs: 30, w: { kind: 'carrier', yaw: -0.5, speed: 5 },
  setup: (P, host) => { const p = landPoint(host.W, DECKOPS.LAND_X - 900, 3400); place(P, { x: p.x, z: p.z, yaw: p.yaw, airborne: true, alt: 350, speed: 78, thr: 0.55 }); P.J.gear = P.J.gearCmd = 1; P.J.flapSel = 2; },
  script: () => ({}) });
// damaged systems: the DDI's caution wording (L / R EGT HIGH, HYD 1A 2A), FCS, a fire light, failing avionics
flight('hud-damage', { secs: 6, w: { kind: 'flat', g: 0, water: true },
  setup: P => { place(P, { airborne: true, alt: 1500, speed: 170, thr: 0.8 }); Object.assign(P.D.hp, { hyd: 0.2, engL: 0.4, engR: 0.45, fcs: 0.3, avionics: 0.3 }); P.D.fire[1] = true; },
  script: t => ({ cmds: at(t, 2) ? [['key', 'KeyO']] : at(t, 4) ? [['cmd', 'mc']] : [] }) });
// the same unit objects frame after frame (the radar's lock needs the same target), moved and retyped in place
const kept = [];
function keep(i, o) { const u = (kept[i] ||= unit({ ...o, p: o.p.clone() })); u.p.copy(o.p); u.v = o.v ?? null; u.type = o.type; u.name = o.name; return u; }
// 2. the gun's envelope: a target walked along the nose from 300 m to 1.45 km, in A/A (pipper always, the seeker's
//    lock), then in NAV (pipper only with a target inside 1200 m or the trigger held), then A/G (no pipper)
flight('hud-gun', { secs: 36, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 1500, speed: 180, thr: 0.8 }),
  units: (t, P) => {
    const d = 300 + ((t % 12) / 12) * 1150, f = P.J.forward(P.J.vel.clone()), r = P.J.vel.clone().cross({ x: 0, y: 1, z: 0 }).normalize();
    return [keep(0, { p: P.J.pos.clone().addScaledVector(f, d).addScaledVector(r, 25).add({ x: 0, y: 12, z: 0 }), v: P.J.vel.clone().multiplyScalar(0.8).add({ x: 6, y: 1, z: -2 }), type: t < 18 ? 'gunship' : 'transport' }),
      keep(1, { p: P.J.pos.clone().addScaledVector(f, 1800), v: P.J.vel.clone(), type: 'drone' })];
  },
  script: t => ({ cmds: at(t, 0.2) ? [['cmd', 'missile']] : at(t, 12) ? [['cmd', 'missile'], ['cmd', 'bomb'], ['cmd', 'bomb']] : at(t, 13) ? [['key', 'KeyB']] : at(t, 24) ? [['cmd', 'missile']] : at(t, 30) ? [['cmd', 'arm']] : [],
    fire: on(t, 16, 17.5), keys: on(t, 5, 6) ? ['KeyE'] : [] }) });
// NAV with a target: missile -> AA, then 'bomb' twice -> AG -> drops one; a third press of 'missile' -> AA
flight('hud-nav', { secs: 14, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 1200, speed: 170, thr: 0.8 }),
  units: (t, P) => { const f = P.J.forward(P.J.vel.clone()); return [keep(2, { p: P.J.pos.clone().addScaledVector(f, 400 + 80 * t), v: P.J.vel.clone().multiplyScalar(0.9), type: 'drone' })]; },
  script: t => ({ fire: on(t, 10, 11) }) });
// 3. bomb runs: A/G over flat land in a shallow dive, releases until the racks are empty; over rising ground; too high
flight('hud-bomb', { secs: 30, w: { kind: 'flat', g: 12, water: false },
  setup: P => place(P, { gy: 12, airborne: true, alt: 900, speed: 160, thr: 0.7 }),
  script: t => ({ cmds: at(t, 0.5) ? [['cmd', 'bomb']] : at(t, 8) || at(t, 12) || at(t, 16) || at(t, 20) || at(t, 24) ? [['cmd', 'pickle']] : [], keys: on(t, 2, 3.5) ? ['KeyW'] : on(t, 14, 15) ? ['KeyS'] : [] }) });
flight('hud-ramp', { secs: 16, w: { kind: 'ramp', z0: -900, k: 0.35, top: 900 },
  setup: P => place(P, { airborne: true, alt: 1300, speed: 160, thr: 0.7 }),
  script: t => ({ cmds: at(t, 0.3) ? [['key', 'KeyB']] : at(t, 9) ? [['key', 'Enter']] : [], keys: on(t, 1, 2.5) ? ['KeyW'] : [] }) });
flight('hud-high', { secs: 8, w: { kind: 'flat', g: 0, water: false },
  setup: P => place(P, { airborne: true, alt: 4200, speed: 200, thr: 0.8 }),
  script: t => ({ cmds: at(t, 0.3) ? [['key', 'KeyB']] : at(t, 4) ? [['cmd', 'jett']] : [] }) });

let n = 0;
const out = [];
for (const c of cases) if (c.recs.length) { n += c.recs.length; out.push({ name: c.name, input: c.input, recs: c.recs }); }
console.error(`jethud: ${out.length} flights, ${n} HUD records`);
report(writeGolden('air/jethud.json', { module: 'jethud', seed: 0x5eed, cases: out }));
