#!/usr/bin/env node
// Golden traces for what the TOMCAT's HUD and displays are fed: game/js/units/air/tomcatplay.js `hudState(hover)` and
// the helpers it calls, `gunPipper()` and `carrierInfo()` (TACAN and ICLS on the angled deck). Rust side:
// native/crates/ngc-air/src/tomcatplay.rs (`TomcatPlay::hud_state`, `gun_pipper`, `carrier_info`), test
// native/crates/ngc-air/tests/tomcatplay_golden.rs `hud_state`.
//
//   node tools/golden/air/tomcathud.mjs
//
// As jethud.mjs: tomcatplay.mjs's own flights (imported: the same frames, the same dice) through a tap after each
// frame, plus situations they lack: the carrier on the landing line from beyond the ICLS range over the deck, across the
// localizer cone's edge, far out; a target walked along the nose from 300 m to 1.45 km with the Sidewinder's seeker,
// then the gun (the pipper with and without the target's lead: a target without a velocity), A/G, the trigger held in
// CRUISE; the sweep's modes in the HUD (EMER with its handle, STUCK with the CADC failed) and damaged systems. A sampled
// record holds the layer's whole state (tomcatplay.mjs's `pstate`), the world, the units, the selected island and the
// hover id; and hudState's fields with the two helpers called unconditionally.
import { writeGolden, report, game } from '../lib.mjs';
import { unit, unitSnap, v3, idOf } from './_support/play.mjs';

const { landFrame, DECKOPS } = await game('units/air/airframe.js');

// ------------------------------------------------------------------------------------------------ the tap
const cases = [];
let cur = null;
const ISLANDS = [{ name: 'KESTREL ISLAND', pad: { x: 2400, z: -3100 } }, null, { name: 'OSPREY', pad: { x: -800.5, z: 650.25 } }];
const HOVERS = [null, 'gear', null, 'mc', null, 'rio:cmd'];
const vv = v => (v ? v3(v) : null);
const carrierJ = c => (c ? { pos: v3(c.pos), dist: c.dist, brg: c.brg, icls: c.icls ? [c.icls.gs, c.icls.loc] : null } : null);
const trackJ = t => ({ u: idOf(t.u), n: t.n, brg: t.brg, range: t.range, az: t.az, el: t.el, ship: t.ship, vrel: [t.vrel.hdg, t.vrel.spd], alt: t.alt, name: t.name, hooked: t.hooked, locked: t.locked });
function hudJson(st) {
  return {
    seat: st.seat, power: st.power, ess: st.ess, ss: { thrOff: [...st.ss.thrOff], crank: st.ss.crank, gen: [...st.ss.gen] }, sasCh: [...st.sasCh], dump: st.dump,
    flicker: st.flicker, avionics: st.avionics, mode: st.mode, arm: st.arm, wpn: st.wpn, count: st.count, agl: st.agl, bingo: st.bingo,
    tgt: st.tgt ? { u: idOf(st.tgt.u), pos: v3(st.tgt.pos), range: st.tgt.range, lock: st.tgt.lock, shoot: st.tgt.shoot, name: st.tgt.name ?? null } : null,
    seeker: st.seeker ? { dir: v3(st.seeker.dir), locked: st.seeker.locked } : null,
    pipper: vv(st.pipper), carrier: carrierJ(st.carrier), tracks: st.tracks.map(trackJ), lock: st.lock, tidRange: st.tidRange,
    wpt: st.wpt ? { name: st.wpt.name, brg: st.wpt.brg, dist: st.wpt.dist } : null,
    cautions: [...st.cautions], masterCaution: st.masterCaution, fire: [...st.fire], lights: st.lights, pbrake: st.pbrake, hover: st.hover ?? null,
    sweep: { ...st.sweep }, afcs: st.afcs, sas: st.sas, hsdMode: st.hsdMode, gmax: st.gmax, gmin: st.gmin,
    rwr: st.rwr.map(o => ({ brg: o.brg, r: o.r, sym: o.sym, lock: o.lock, launch: o.launch })), rwrLaunch: st.rwrLaunch, cm: [st.cm.flare, st.cm.chaff],
    wheels: st.wheels, altLow: st.altLow, shaker: st.shaker, stalled: [...st.stalled], stallCue: st.stallCue ?? null, stbyOff: st.stbyOff,
  };
}
globalThis.__hudTap = (name, t, P, host, pstate) => {   // pstate: tomcatplay.mjs's snapshot of the layer
  if (!cur || cur.name !== name) {
    cur = { name, input: {}, recs: [], frame: 0, key: '', every: name.startsWith('hud-') ? 8 : 20, cap: name.startsWith('hud-') ? 400 : 90 };
    cases.push(cur);
    const isl = ISLANDS[cases.length % ISLANDS.length];
    host.ctx.selectedIsland = () => isl;   // read by hudState only
  }
  const f = cur.frame++;
  if (!P.active || !P.alive || cur.recs.length >= cur.cap) return;   // P.render draws the cockpit only then
  const H = P.__hud, ci = H.carrierInfo();
  const key = [P.hudMode, P.wpn, !!P.tgt, P.tgt && P.tgt.lock, P.tgt && P.tgt.range < 1200, !!(P.tgt && P.tgt.u.v), !!P.seek, P.seek && P.seek.locked, P.firing, !!ci, !!(ci && ci.icls), !!P.ejected, P.arm, P.seat, P.sweep.mode, P.sweep.frozen !== null].join();
  if (f % cur.every !== 0 && key === cur.key) return;
  cur.key = key;
  const hover = HOVERS[cur.recs.length % HOVERS.length];
  const helpers = { pipper: v3(H.gunPipper()), carrier: carrierJ(ci) };
  const isl = host.ctx.selectedIsland();
  const rec = { t, hover, island: isl ? { name: isl.name, x: isl.pad.x, z: isl.pad.z } : null, state: pstate(P), in: { world: host.W.desc(), units: host.units.map(unitSnap) } };
  rec.hud = hudJson(H.hudState(hover));
  rec.helpers = helpers;
  cur.recs.push(rec);
};

// ------------------------------------------------------------------------------------------------ the flights
// (a dynamic import: the tap must exist before tomcatplay.mjs's top level flies its flights)
const { flight, place, on, at } = await import('./tomcatplay.mjs');

// a point of the angled deck's landing frame (u across, v along the approach: aft +) in the world, and its heading
function landPoint(W, u, v) {
  const c = landFrame({ x: W.c.x, z: W.c.z, yaw: W.c.yaw, deck: 8 }, {});
  const co = Math.cos(c.yaw), si = Math.sin(c.yaw);
  return { x: c.x + u * co + v * si, z: c.z - u * si + v * co, yaw: c.yaw };
}
const approach = (P, host, u, v, alt, speed) => {
  const p = landPoint(host.W, u, v);
  place(P, { x: p.x, z: p.z, yaw: p.yaw, airborne: true, alt, speed, thr: 0.6 });
  P.A.gear = P.A.gearCmd = 1; P.A.flapSel = 2; P.hudMode = 'LDG'; P.hudAuto = false;
};
// 1. TACAN / ICLS: on the landing line from 3.6 km out over the deck and past it; across the cone's edge; far out
flight('hud-icls', { secs: 52, w: { kind: 'carrier', yaw: 0.3, speed: 6 }, setup: (P, host) => approach(P, host, DECKOPS.LAND_X + 60, 3600, 230, 80), script: () => ({}) });
flight('hud-cone', { secs: 30, w: { kind: 'carrier', yaw: -0.5, speed: 5 }, setup: (P, host) => approach(P, host, DECKOPS.LAND_X - 900, 3400, 350, 80), script: () => ({}) });
flight('hud-far', { secs: 6, w: { kind: 'carrier', yaw: 2.2, speed: 6 }, setup: (P, host) => approach(P, host, 40, 9000, 900, 150), script: () => ({}) });
// the same unit objects frame after frame (the AWG-9's tracks and the seeker's lock need the same unit), moved in place
const kept = [];
function keep(i, o) { const u = (kept[i] ||= unit({ ...o, p: o.p.clone() })); u.p.copy(o.p); u.v = o.v ?? null; u.type = o.type; u.name = o.name; return u; }
// 2. the gun's envelope and the seeker: a target walked along the nose from 300 m to 1.45 km; A/A with the Sidewinder
//    (its seeker), the weapon stepped to the GUN (the pipper, the lead), a target with no velocity (no lead); A/G (the
//    pipper); CRUISE with the trigger held; master arm off
flight('hud-gun', { secs: 40, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 1500, speed: 180, thr: 0.8 }),
  units: (t, P) => {
    const d = 300 + ((t % 12) / 12) * 1150, f = P.A.forward(P.A.vel.clone()), r = P.A.vel.clone().cross({ x: 0, y: 1, z: 0 }).normalize();
    const moving = t < 16 || t > 22;
    return [keep(0, { p: P.A.pos.clone().addScaledVector(f, d).addScaledVector(r, 25).add({ x: 0, y: 12, z: 0 }), v: moving ? P.A.vel.clone().multiplyScalar(0.8).add({ x: 6, y: 1, z: -2 }) : null, type: moving ? 'drone' : 'gunship', name: moving ? 'Shahed' : undefined }),
      keep(1, { p: P.A.pos.clone().addScaledVector(f, 2400).addScaledVector(r, -300), v: P.A.vel.clone(), type: 'shrike' })];
  },
  script: t => ({ cmds: at(t, 0.2) ? [['cmd', 'missile']] : at(t, 8) ? [['key', 'KeyC'], ['key', 'KeyC'], ['key', 'KeyC']] : at(t, 26) ? [['cmd', 'hud:A/G']] : at(t, 31) ? [['cmd', 'hud:CRUISE']] : at(t, 37) ? [['cmd', 'arm']] : [],
    fire: on(t, 33, 34.5), keys: on(t, 5, 6) ? ['KeyE'] : [] }) });
// 3. the sweep in the HUD: the emergency handle (guard up, aft, oversweep is for the deck), the CADC failed (STUCK);
//    damaged systems (cautions, failing avionics, a fire light), AFCS modes
flight('hud-sweep', { secs: 14, w: { kind: 'flat', g: 0, water: true },
  setup: P => place(P, { airborne: true, alt: 2500, speed: 170, thr: 0.8 }),
  script: (t, P) => {
    if (at(t, 8)) Object.assign(P.D.hp, { cadc: 0, avionics: 0.3, hyd: 0.2 });
    if (at(t, 8)) P.D.fire[0] = true;
    return { cmds: at(t, 1) ? [['key', 'Digit9']] : at(t, 2) || at(t, 2.5) ? [['cmd', 'emerAft']] : at(t, 4) ? [['key', 'Digit9'], ['key', 'Digit0']] : at(t, 5) ? [['key', 'Backquote']] : at(t, 6) ? [['key', 'Backquote']] : at(t, 10) ? [['cmd', 'hsdmode']] : [] };
  } });

let n = 0;
const out = [];
for (const c of cases) if (c.recs.length) { n += c.recs.length; out.push({ name: c.name, input: c.input, recs: c.recs }); }
console.error(`tomcathud: ${out.length} flights, ${n} HUD records`);
report(writeGolden('air/tomcathud.json', { module: 'tomcathud', seed: 0x5eed, cases: out }));
