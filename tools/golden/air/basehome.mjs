#!/usr/bin/env node
// Golden traces for the air base's way home: game/js/units/air/basecraft.js `homeEnd`, `departEnd`, `homeAutopilot`
// (the C-130H's HOME mode) and game/js/units/air/basesr71.js `sr71Home` (the SR-71A's). Rust side:
// native/crates/ngc-air/src/base/home.rs, test native/crates/ngc-air/tests/basehome_golden.rs.
//
//   node tools/golden/air/basehome.mjs
//
// One call from each recorded state: the sim's whole state before and after the call (the way home writes flaps, gear,
// the SR-71's own autopilot and fuel, and the C-130 autopilot's integrators), the mode's state before and after, the
// controls it returns (C-130) or writes (SR-71), and what it says. Flights on the real air base (world.js AIRBASE, the
// ground max(rawH, 0)): tools/airbasebench.mjs's sorties (sections 4 and 5: lined up on each end, the take-off, the
// climb-out, then home) and air starts round the field (far out, abeam, past the field, low), the SR-71 heavy (the fuel
// dump) and light. homeEnd / departEnd also over made-up runway ends (the obstacle rules).
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { trackedRng } from './_support/airframe.mjs';
import { snapC130, snapSR71 } from './_support/snaps.mjs';

useThree();
globalThis.location ||= { search: '' };
const W = await game('world.js');
const THREE = await import('three');
const { createC130Sim } = await game('units/air/c130fm.js');
const { createSR71Sim } = await game('units/air/sr71fm.js');
const { homeAutopilot, homeEnd, departEnd } = await game('units/air/basecraft.js');
const { sr71Home } = await game('units/air/basesr71.js');
const A = W.AIRBASE;
const gy = (x, z) => Math.max(W.rawH(x, z), 0);
const layout = { name: A.name, x: A.x, z: A.z, ax: A.ax, az: A.az, nx: A.nx, nz: A.nz, E: A.E, ends: A.ends.map(e => ({ ...e })) };
const cases = [];

// ------------------------------------------------------------------------------------------------ recorders
const hC = H => ({ end: H.end ? A.ends.indexOf(H.end) : -1, final: !!H.final, flare: !!H.flare, rollout: !!H.rollout });
const hS = H => ({ end: H.end ? A.ends.indexOf(H.end) : -1, thr: H.thr === undefined ? null : H.thr, dumping: !!H.dumping, final: !!H.final, flare: !!H.flare, rollout: !!H.rollout });
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
function c130Rec(name, every = 300, cap = 240) {
  const c = { name, input: { kind: 'c130' }, steps: [] }; cases.push(c); let n = 0;
  return (S, H, dt) => {
    const before = snapC130(S), hb = hC(H), says = [];
    const r = homeAutopilot(S, H, A, dt, gy, m => says.push(m));
    const ha = hC(H);
    const k = hb.rollout || hb.flare ? 15 : hb.final ? 150 : every;
    if ((n++ % k === 0 || !same(hb, ha) || says.length) && c.steps.length < cap) c.steps.push({ dt, before, H: hb, result: JSON.parse(JSON.stringify(r)), after: snapC130(S), Hafter: ha, says });
    return r;
  };
}
function sr71Rec(name, every = 300, cap = 240) {
  const c = { name, input: { kind: 'sr71' }, steps: [] }; cases.push(c); let n = 0;
  return (S, H, dt, k) => {
    const before = snapSR71(S), hb = hS(H), cb = JSON.parse(JSON.stringify(k)), says = [];
    const ph = sr71Home(S, H, A, dt, gy, k, m => says.push(m));
    const ha = hS(H);
    const kk = hb.rollout || hb.flare ? 15 : hb.final ? 150 : every;
    if ((n++ % kk === 0 || hb.final !== ha.final || hb.flare !== ha.flare || hb.rollout !== ha.rollout || hb.end !== ha.end || hb.dumping !== ha.dumping || says.length) && c.steps.length < cap)
      c.steps.push({ dt, before, H: hb, ctl: cb, phase: ph, ctlAfter: JSON.parse(JSON.stringify(k)), after: snapSR71(S), Hafter: ha, says });
    return ph;
  };
}

// ------------------------------------------------------------------------------------------------ the C-130 (airbasebench section 4)
const cEnv = { groundY: gy, water: () => false, wind: { x: 0, z: 0 } };
function c130Sortie(endIdx, label) {
  const home = c130Rec(`c130 sortie from ${label}`);
  const S = createC130Sim();
  const e0 = A.ends[endIdx], [tx, tz] = A.toW(e0.u + e0.dir * 60, 0), rwyYaw = A.yawOf(e0.dir, 0);
  S.resetGround(tx, A.E, tz, rwyYaw); S.fuel = 9000; S.payload = 2500; S.flapSel = S.flap = 0.5; S.trim = 0.08;
  let t = 0, phase = 'roll', hold = null; const dt = 1 / 60, H = {};
  for (; t < 1200 && !S.dead; t += dt) {
    let c;
    if (phase === 'roll') { c = { pitch: S.kias > 105 ? 0.6 : 0, roll: 0, yaw: 0, lever: [90, 90, 90, 90], brakeL: 0, brakeR: 0 }; if (!S.onGround) phase = 'climb'; }
    else if (phase === 'climb') { if (!hold) hold = { track: S.track(), alt: Math.max(S.pos.y, gy(S.pos.x, S.pos.z) + 300) }; const a = S.autopilot(dt, { track: hold.track, alt: hold.alt, kias: S.kias }); c = { ...a, lever: [90, 90, 90, 90], brakeL: 0, brakeR: 0 }; if (t > 20 && S.pos.y - A.E > 25) phase = 'home'; }
    else { c = home(S, H, dt); if (H.rollout && Math.hypot(S.vel.x, S.vel.z) < 0.5) break; }
    S.step(dt, c, cEnv);
  }
  return { t, H, S };
}
function c130Air(label, u, v, alt, yaw, kias, secs = 900) {
  const home = c130Rec(`c130 home from ${label}`);
  const S = createC130Sim(); const [x, z] = A.toW(u, v);
  S.reset(new THREE.Vector3(x, alt, z), yaw, kias / 1.944 * 1.05, { flap: 0, gear: 0, lever: 60 }); S.fuel = 7000; S.payload = 2000;
  const dt = 1 / 60, H = {};
  for (let t = 0; t < secs && !S.dead; t += dt) { const c = home(S, H, dt); if (H.rollout && Math.hypot(S.vel.x, S.vel.z) < 0.5) break; S.step(dt, c, cEnv); }
}
const s0 = c130Sortie(0, `${A.ends[0].num}`), s1 = c130Sortie(1, `${A.ends[1].num}`);
const yawAlong = A.yawOf(1, 0);
c130Air('far out east', 9000, 2500, A.E + 900, yawAlong, 200);
c130Air('far out west, low', -8000, -1500, A.E + 260, yawAlong + Math.PI, 170);
c130Air('abeam the field', 0, 2200, A.E + 450, yawAlong + Math.PI / 2, 160);
c130Air('over the field', 200, 50, A.E + 380, yawAlong, 165, 700);
c130Air('on a long final', -7000, 0, A.E + 400, yawAlong, 165);

// ------------------------------------------------------------------------------------------------ the SR-71 (airbasebench section 5)
function sr71Sortie(e0, label, fuelLb) {
  const home = sr71Rec(`sr71 sortie from the ${label}`);
  const S = createSR71Sim(); S.rand = trackedRng(71);
  const env = { groundY: gy, water: () => false };
  const [tx, tz] = A.toW(e0.u + e0.dir * 80, 0);
  S.resetGround(tx, A.E, tz, A.yawOf(e0.dir, 0)); S.fuel = fuelLb / 2.20462;
  const dt = 1 / 60, H = {}, c = { pitch: 0, roll: 0, yaw: 0, throttle: [1, 1], brakeL: 0, brakeR: 0, trimRate: 0 };
  let t = 0, phase = 'roll';
  for (; t < 1500 && !S.dead; t += dt) {
    c.pitch = c.roll = c.yaw = 0; c.brakeL = c.brakeR = 0;
    if (phase === 'roll') { c.throttle = [1, 1]; const att = S.attitude().pitch; if (S.kias > 188) c.pitch = Math.max(-1, Math.min(1, (0.165 - att) * 8 - S.w.y * 2)); if (!S.onGround) phase = 'climb'; }
    else if (phase === 'climb') { c.throttle = S.keas < 280 ? [0.85, 0.85] : [0.6, 0.6]; S.ap.on = true; S.ap.pitch = 'alt'; S.ap.alt = A.E + 800; S.ap.roll = 'hdg'; S.ap.hdg = A.yawOf(e0.dir, 0); if (S.pos.y - A.E > 60) S.gearCmd = 0; if (S.pos.y - A.E > 500) phase = 'home'; }
    else { const ph = home(S, H, dt, c); if (ph === 'rollout' && Math.hypot(S.vel.x, S.vel.z) < 0.5) break; }
    S.step(dt, c, env);
  }
  return { t, H, S };
}
function sr71Air(label, u, v, alt, yaw, fuelLb, secs = 1100) {
  const home = sr71Rec(`sr71 home from ${label}`);
  const S = createSR71Sim(); S.rand = trackedRng(72);
  const env = { groundY: gy, water: () => false };
  const [x, z] = A.toW(u, v);
  const sig = Math.exp(-alt / 6000), V = 300 / 1.94384 * Math.sqrt(1.225 / (4.9 * sig));   // ~300 KEAS, as sr71play.js placeInAir
  S.reset(new THREE.Vector3(x, alt, z), yaw, V, { fuel: fuelLb / 2.20462, gear: 0, thr: 0.6, pitch: 0.05, skinT: 15 });
  const dt = 1 / 60, H = {}, c = { pitch: 0, roll: 0, yaw: 0, throttle: [0.6, 0.6], brakeL: 0, brakeR: 0, trimRate: 0 };
  for (let t = 0; t < secs && !S.dead; t += dt) { c.pitch = c.roll = c.yaw = 0; const ph = home(S, H, dt, c); if (ph === 'rollout' && Math.hypot(S.vel.x, S.vel.z) < 0.5) break; S.step(dt, c, env); }
}
const d0 = departEnd(A, 0);
sr71Sortie(d0, 'departure end', 64000);
sr71Sortie(A.ends[0] === d0 ? A.ends[1] : A.ends[0], 'other end', 45000);
sr71Air('far out east, heavy', 12000, 3000, A.E + 1500, yawAlong, 40000);
sr71Air('abeam the field', 0, 2600, A.E + 600, yawAlong + Math.PI / 2, 15000);

// ------------------------------------------------------------------------------------------------ the runway end rules
{
  const pairs = [[-200, -100], [-50, -100], [-50, 10], [-61, -100], [-60, -100], [120, -5], [50, 40], [0, 0], [-60, -200], [150, 30], [101, 0], [100, 0], [0.5, -99.5], [20, -90]];
  const us = [-2000, -10, 0, 10, 2000];
  const out = [];
  for (const [a, b] of pairs) {
    const L = { ends: [{ dir: 1, u: -1500, num: 9, obst: a }, { dir: -1, u: 1500, num: 27, obst: b }] };
    for (const u of us) out.push({ obst: [a, b], u, home: L.ends.indexOf(homeEnd(L, u)), depart: L.ends.indexOf(departEnd(L, u)) });
  }
  cases.push({ name: 'ends', input: { layout }, output: { calls: out, real: [-2500, 0, 2500].map(u => ({ u, home: A.ends.indexOf(homeEnd(A, u)), depart: A.ends.indexOf(departEnd(A, u)) })) } });
}
console.error(`c-130 sorties ended at ${s0.t.toFixed(0)} s / ${s1.t.toFixed(0)} s (rollout ${!!s0.H.rollout} / ${!!s1.H.rollout})`);
for (const c of cases) if (c.steps) console.error(`  ${c.name}: ${c.steps.length} calls, last ${JSON.stringify(c.steps.at(-1)?.Hafter)}`);

report([writeGolden('air/basehome.json', { module: 'units/air/basecraft.js homeEnd departEnd homeAutopilot + units/air/basesr71.js sr71Home', seed: 71, cases })]);
