#!/usr/bin/env node
// Golden traces for the UH-1H flight model: game/js/hueyfm.js (createHueySim, inflowTarget, vrsLevel).
// Rust side: native/crates/ngc-air/src/huey.rs, test native/crates/ngc-air/tests/huey_golden.rs.
//
//   node tools/golden/air/hueyfm.mjs
//
// The model is stepped, so each record is ONE frame step (H.step(dt, ctl, env), 4 substeps at 1/60 s) from a recorded
// JS state: `before` is the complete state (including the closure's skid slip anchors and touchdown latch, read
// through tools/golden/air/_support/instrument.mjs), `after` what the JS made of it. The flights are the node bench's
// own (tools/hueybench.mjs, flown by tools/hueypilot.mjs's autopilot) plus the corners the bench does not reach:
// every control at its stops, extreme attitudes, damage, hydraulics off, EMER governor, the fuel tank, sloped and
// zone terrain, water, crashes, rotor and tail strikes, other frame times, and the 2D cave's axial() mode.
// Grounds are ones the Rust test rebuilds exactly (env.desc): sea, flat, slope, the bench's moving deck, the zone.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { instrument } from './_support/instrument.mjs';

useThree();
instrument({
  'hueyfm.js': [['  return H;\n}\n', '  H.__hidden = { get slip() { return slip; }, get wasDown() { return wasDown; } };\n  return H;\n}\n']],
});
const HP = await import('../../hueypilot.mjs');
const { FM, THREE, air, pilot, trim, fly, state, ctl0, sea, land, clamp, U, DT, autoLand } = HP;
const T = await game('world/terrain.js');
const { KT } = FM;

sea.desc = { kind: 'sea' };
land.desc = { kind: 'flat', g: 0, water: false };
const NOM = 3629 - U.MASS_OP;
const NOMODS = { engineOk: true, power: 1, xmsnOk: true, lift: 1, tail: 1, hyd: 1, hydOk: true, skidTol: 1, vib: 0 };

// ------------------------------------------------------------------------------------------------ state snapshots
const NUMS = ['omega', 'n1', 'n2', 'egt', 'gasP', 'qEng', 'torque', 'fuelFlow', 'n1i', 'lit', 'li', 'liT', 'tx', 'ty', 'bx', 'by', 'ct', 'thrust',
  'qRotor', 'qTail', 'tailT', 'mu', 'stall', 'vrs', 'ge', 'etl', 'mastBump', 'coll', 'agl', 'contacts', 'vib', 'ias', 'slip', 'nz', 'alt', 'fuelKg', '_t'];
const BOOLS = ['run', 'clutch', 'starter', 'hung', 'landed', 'driven', 'engine', 'lowRpm', 'settle'];
const OPT = ['lc', 'aRet', 'trLi', 'dn2', 'n2p', 'hotGrip', 'hotT', 'qShaft', '_nsum', 'extraMass'];
const v3 = v => [v.x, v.y, v.z];
function snap(H) {
  const s = { pos: v3(H.pos), vel: v3(H.vel), q: [H.q.x, H.q.y, H.q.z, H.q.w], w: v3(H.w), c: { ...H.c } };
  for (const k of NUMS) { if (typeof H[k] !== 'number') throw new Error(`H.${k} is ${H[k]}`); s[k] = H[k]; }
  for (const k of BOOLS) { if (typeof H[k] !== 'boolean') throw new Error(`H.${k} is ${H[k]}`); s[k] = H[k]; }
  for (const k of OPT) if (H[k] !== undefined) { if (typeof H[k] !== 'number') throw new Error(`H.${k} is ${H[k]}`); s[k] = H[k]; }
  if (H.tailHit !== undefined) s.tailHit = !!H.tailHit;
  s.dead = H.dead || '';
  s.hslip = H.__hidden.slip.map(p => [p[0], p[1]]); s.wasDown = H.__hidden.wasDown;
  return s;
}
const descOf = env => { const d = typeof env.desc === 'function' ? env.desc() : env.desc; if (!d) throw new Error('env without desc'); const o = { ...d }; if (env.mods) o.mods = { ...env.mods }; if (env.fuel !== undefined) o.fuel = env.fuel; return o; };

// ------------------------------------------------------------------------------------------------ recorder
const cases = [];
let total = 0;
/** Record H's frame steps as the case `name`: every `every`-th frame, the first `first` frames and every frame with an event. */
function rec(H, name, G, { every = 12, first = 2, cap = 30 } = {}) {
  const c = { name, input: { G }, steps: [] }; cases.push(c);
  const step = H.step.bind(H), axial = H.axial.bind(H); let f = 0;
  H.__phase = (e, more = 0) => { every = e; f = 0; cap += more; };   // a new phase of the flight: sample it every e frames
  H.step = (dt, ctl, env) => {
    const before = snap(H), k = JSON.parse(JSON.stringify(ctl)), d = descOf(env);
    const ret = step(dt, ctl, env);
    if ((f < first || f % every === 0 || H.events.length) && c.steps.length < cap) c.steps.push({ dt, ctl: k, env: d, before, after: snap(H), ret: ret || '', events: H.events.map(e => ({ ...e })) });
    f++; return ret;
  };
  H.axial = (dt, ctl, env, vc, z) => {
    const before = snap(H), k = JSON.parse(JSON.stringify(ctl)), d = descOf(env);
    const tw = axial(dt, ctl, env, vc, z);
    if ((f < first || f % every === 0) && c.steps.length < cap) c.steps.push({ axial: { vc, z: Number.isFinite(z) ? z : null }, dt, ctl: k, env: d, before, after: snap(H), ret: tw, events: H.events.map(e => ({ ...e })) });
    f++; return tw;
  };
  return H;
}
const G = 9.81;
const nominal = (name, o = {}, r = {}) => { const H = rec(air(G, o), name, G, r); H.fuelKg = NOM; return H; };
const fresh = (name, g = G, r = {}) => rec(FM.createHueySim(g), name, g, r);

// ------------------------------------------------------------------------------------------------ the bench's flights
{ // control signs from a trimmed hover, and every control at its stops
  const H = nominal('hover-trim', {}, { every: 75, cap: 24 }); const P = pilot(); trim(H, P, 25, 2);
  for (const [nm, mod] of [['cy-0.4', c => c.cy -= 0.4], ['cx+0.4', c => c.cx += 0.4], ['pedal+0.4', c => c.pedal += 0.4], ['coll+0.1', c => c.coll += 0.1],
    ['cy-stop', c => c.cy = -1], ['cy+stop', c => c.cy = 1], ['cx-stop', c => c.cx = -1], ['cx+stop', c => c.cx = 1], ['pedal-stop', c => c.pedal = -1], ['pedal+stop', c => c.pedal = 1],
    ['coll-stop0', c => c.coll = 0], ['coll-stop1', c => c.coll = 1], ['over-range', c => { c.cy = 3; c.cx = -2.5; c.pedal = 7; c.coll = 1.6; }]]) {
    const B = nominal(`hover-${nm}`, {}, { every: Infinity, first: 1 }); const Q = pilot(); trim(B, Q, 25, 2); const c = { ...Q.ctl }; mod(c);
    const secs = nm.includes('stop') ? 2.5 : 0.6; B.__phase(Math.ceil(secs * 60 / 16), 18); fly(B, secs, c);
  }
}
{ // level-flight trims across the speed range (Heffley's points) and up to retreating blade stall
  for (const V of [10.29, 30.87, 51.44, 61.73]) { const H = nominal(`level-${V}`, { speed: V }, { every: 240 }); trim(H, pilot({ V }), 40, 6); }
  for (const kt of [124, 136, 145]) { const V = kt / KT, H = nominal(`fast-${kt}kt`, { speed: V }, { every: 180 }); trim(H, pilot({ V }), 30, 5); }
}
{ // ground effect, climbs at 50 psi
  const H = nominal('ige-hover', { alt: 2.84 }, { every: 90 }); trim(H, pilot(), 25, 5, { groundY: () => 0, water: () => false, desc: { kind: 'flat', g: 0, water: false } });
  for (const V of [0, 30.9]) { const C = nominal(`climb-50psi-${V}`, { speed: V }, { every: 240 }), P = pilot({ V }); let c = 0.45; trim(C, { step: (H, dt) => { const k = P.step(H, dt); c = clamp(c + (50 - H.torque) * 0.004 * dt, 0, 1); k.coll = c; return k; } }, 40, 8); }
}
{ // vortex ring state and the recovery
  const H = nominal('vrs', {}, { every: Infinity, first: 1 }), P = pilot(); trim(H, P, 20, 2);
  const c = { ...P.ctl }; c.coll -= 0.1; H.__phase(30, 24);
  fly(H, 12, (H) => { const k = P.step(H, DT); k.coll = c.coll; return k; }, sea);
  const P2 = pilot({ V: 15 }); P2.i.c = c.coll; fly(H, 12, () => P2.step(H, DT), sea);
}
{ // autorotation: engine out at 70 kt with NR held, full-down collective, an engine failure in cruise, the flared landing
  const H = nominal('autorotation', { speed: 36 }, { every: Infinity, first: 1 }), P = pilot({ V: 36 }); trim(H, P, 25, 2);
  const A = pilot({ V: 36, rpmHold: true, c0: 0.1 }); Object.assign(A.i, { lon: P.i.lon, lat: P.i.lat, ped: P.i.ped, th: P.i.th, ph: P.i.ph }); A.ctl.fuel = false; H.__phase(100, 6); trim(H, A, 45, 10);
  const D = nominal('auto-full-down', { speed: 36 }, { every: Infinity, first: 1 }), Q = pilot({ V: 36, coll: 0 }); trim(D, pilot({ V: 36 }), 20, 2); Q.ctl.fuel = false; Object.assign(Q.i, { th: 0.03 }); D.__phase(120, 0); trim(D, Q, 40, 8);
  const E = nominal('engine-fail-90kt', { speed: 46 }, { every: Infinity, first: 1 }), PE = pilot({ V: 46 }); trim(E, PE, 25, 2);
  E.__phase(5); fly(E, 2, (H) => { const k = PE.step(H, DT); k.fuel = false; return k; }, sea);
  const L = nominal('autoland', { alt: 152, speed: 36 }, { every: 45, cap: 60 }); autoLand(L, 25, 0.016, 8, false); fly(L, 3, { ...ctl0(), coll: 0, fuel: false }, land);
}
{ // yaw: pedal steps, tail rotor loss in the hover and at 100 kt
  for (const dp of [0.1, -0.1]) { const H = nominal(`pedal-step${dp}`, {}, { every: Infinity, first: 1 }), P = pilot(); trim(H, P, 25, 2); const c = { ...P.ctl }; c.pedal += dp; H.__phase(16); fly(H, 4.01, (H) => { const k = P.step(H, DT); k.pedal = c.pedal; return k; }, sea); }
  const tailEnv = { ...sea, mods: { ...NOMODS, tail: 0 } };
  const H = nominal('tail-loss-hover', {}, { every: Infinity, first: 1 }), P = pilot(); trim(H, P, 20, 2); H.__phase(10); fly(H, 2.5, (H) => P.step(H, DT), tailEnv);
  const A = pilot({ rpmHold: true, c0: 0.2 }); Object.assign(A.i, P.i); A.rpmHold = true; A.ctl.fuel = false; H.__phase(16, 16); fly(H, 4, (H) => { const k = A.step(H, DT); k.pedal = 0; return k; }, tailEnv);
  const F = nominal('tail-loss-100kt', { speed: 51 }, { every: Infinity, first: 1 }), PF = pilot({ V: 51 }), tr = trim(F, PF, 20, 3); F.__phase(30);
  fly(F, 12, (H) => { const s = state(H), c = PF.ctl; c.coll = tr.coll - 0.08; c.cy = clamp(tr.lon + (tr.pitch - s.pitch) * 3 - s.q * 1.2, -1, 1); c.cx = clamp(tr.lat - s.roll * 3 - s.p * 0.8, -1, 1); return c; }, tailEnv);
}
{ // rotor speed and the engine: governor droop, cold start, hung start, roll-on from flight idle
  const H = nominal('gov-droop', {}, { every: Infinity, first: 1 }), P = pilot(); trim(H, P, 20, 2); H.__phase(15); fly(H, 6, (H) => { const k = P.step(H, DT); k.coll = P.i.c + 0.12; return k; }, sea);
  const S = fresh('cold-start', G, { every: 120, cap: 50 }); S.reset(new THREE.Vector3(0, 1.84, 0), 0, true, -1); const c = { ...ctl0(), coll: 0, pedal: 0, throttle: 0.15, starter: false };
  let idle = -1;
  for (let t = 0; t < 90; t += DT) { c.starter = S.n1 < 0.4 && t > 1; if (idle > 0 && t > idle + 3) c.throttle = 1; S.step(DT, c, land); if (idle < 0 && S.n1 > 0.68) idle = t; }
  const Hs = fresh('hung-start', G, { every: 90 }); Hs.reset(new THREE.Vector3(0, 1.84, 0), 0, true, -1);
  for (let t = 0; t < 40; t += DT) Hs.step(DT, { ...ctl0(), coll: 0, pedal: 0, throttle: 0.15, starter: t < 6 }, land);
  const Ro = fresh('roll-on', G, { every: 30 }); Ro.reset(new THREE.Vector3(0, 0, 0), 0, true, 0); let grip = 0.18;
  for (let t = 0; t < 15; t += DT) { grip = Math.min(1, grip + 0.4 * DT); Ro.step(DT, { ...ctl0(), coll: 0, pedal: 0, throttle: grip }, land); }
}
{ // skids: parked at flight rpm, a moving turning deck, lift-off
  const H = fresh('parked', G, { every: 45 }); H.reset(new THREE.Vector3(3, 0, 4), 0.5, true, 0); H.step(DT, { ...ctl0(), coll: 0, pedal: 0 }, land);
  fly(H, 15, { ...ctl0(), coll: 0, pedal: 0, throttle: 1 }, land);
  const deck = { x: 0, z: 0, yaw: 0, sp: 9, w: 0.02 };
  const env = { groundY: (x, z) => Math.hypot(x - deck.x, z - deck.z) < 40 ? 8 : -500, water: () => false,
    surfVel: () => ({ vx: -Math.sin(deck.yaw) * deck.sp, vz: -Math.cos(deck.yaw) * deck.sp, w: deck.w, cx: deck.x, cz: deck.z }),
    desc: () => ({ kind: 'deck', x: deck.x, z: deck.z, r: 40, h: 8, vx: -Math.sin(deck.yaw) * deck.sp, vz: -Math.cos(deck.yaw) * deck.sp, w: deck.w }) };
  const D = fresh('moving-deck', G, { every: 25 }); D.reset(new THREE.Vector3(5, 8 + 1.84, 6), 0, true, 1);
  for (let t = 0; t < 20; t += DT) { D.step(DT, { ...ctl0(), coll: 0, pedal: 0 }, env); deck.x += -Math.sin(deck.yaw) * deck.sp * DT; deck.z += -Math.cos(deck.yaw) * deck.sp * DT; deck.yaw += deck.w * DT; }
  // lift off the moving deck and hover over it, then off the edge (deck -> sea floor far below)
  fly(D, 6, (H, t) => ({ ...ctl0(), coll: Math.min(0.5, 0.2 + t * 0.1), pedal: -0.22, cy: -0.15 }), env);
  const L = fresh('lift-off', G, { every: 10 }); L.reset(new THREE.Vector3(0, 0, 0), 0, true, 1);
  fly(L, 8, (H, t) => ({ ...ctl0(), coll: Math.min(0.48, t * 0.12), pedal: -0.22 }), land);
}

// ------------------------------------------------------------------------------------------------ corners the bench does not reach
{ // extreme attitudes and rates at speed (a hard yank, inverted, knife edge, a tumble)
  const at = (name, pitch, roll, yaw, speed, w, ctl) => {
    const H = nominal(name, { speed, alt: 400 }, { every: 9 }); H.q.setFromEuler(new THREE.Euler(pitch, yaw, roll, 'YXZ')); H.w.set(...w);
    fly(H, 3, { ...ctl0(), ...ctl });
  };
  at('inverted', 0.2, Math.PI, 0.3, 40, [0, 0, 0], { cy: 0.5 });
  at('knife-edge', 0, 1.55, -0.7, 50, [0.1, -0.2, 0.3], { cx: 1, pedal: -1 });
  at('nose-down-60', -1.05, 0.2, 2, 30, [0.5, 0, -0.4], { cy: 1, coll: 0.2 });
  at('tumble', 0.7, -2.2, 1, 20, [2.5, -1.8, 3], { cx: -1, cy: 1, pedal: 1, coll: 0.9 });
  at('backwards', 0.1, 0, Math.PI, 0, [0, 0, 0], { cy: 0.6 });   // flying tail first
  { const H = nominal('sideways', { alt: 400 }, { every: 9 }); H.vel.set(25, -3, 0); fly(H, 3, { ...ctl0(), cx: -0.5 }); }
  { const H = nominal('vertical-descent-fast', { alt: 600 }, { every: 9 }); H.vel.set(0, -30, 0); fly(H, 3, { ...ctl0(), coll: 0.1 }); }
  { const H = nominal('vertical-climb-fast', { alt: 300 }, { every: 9 }); H.vel.set(0, 25, 0); fly(H, 3, { ...ctl0(), coll: 1 }); }
}
{ // damage, hydraulics off, EMER governor, a tank that runs dry, an underslung extra mass, the game's gravity
  const dmg = (name, mods, ctl = {}, speed = 30, secs = 4) => { const H = nominal(name, { speed }, { every: Infinity, first: 1 }), P = pilot({ V: speed }); trim(H, P, 6, 1); H.__phase(12, 2); fly(H, secs, (H) => ({ ...P.step(H, DT), ...ctl }), { ...sea, mods: { ...NOMODS, ...mods } }); };
  dmg('hyd-off', { hyd: 0, hydOk: false });
  dmg('engine-damaged', { power: 0.5, vib: 0.3 });
  dmg('engine-dead', { engineOk: false });
  dmg('xmsn-failed', { xmsnOk: false });
  dmg('rotor-damaged', { lift: 0.7 });
  dmg('tail-damaged', { tail: 0.4 }, {}, 10);
  dmg('emer-gov', {}, { gov: 'EMER', throttle: 0.8 });
  dmg('emer-gov-open', {}, { gov: 'EMER', throttle: 1, coll: 0.7 });
  dmg('beep', {}, { beep: 0.04 });
  dmg('quick-start-flags', {}, { quick: true, starter: true, starterV: 0.5 });
  { const H = nominal('fuel-tank', { speed: 20 }, { every: 10 }), P = pilot({ V: 20 }); trim(H, P, 4, 1); let f = 3; fly(H, 6, (H) => { f = Math.max(0, f - 0.6 * DT); return P.step(H, DT); }, { ...sea, get fuel() { return f; }, desc: () => ({ kind: 'sea' }) }); }
  { const H = rec(air(9.0), 'game-gravity', 9.0, { every: 20 }); H.extraMass = 400; trim(H, pilot(), 10, 2); }
  { const H = nominal('frame-times', { speed: 20 }, { every: 1 }), P = pilot({ V: 20 }); for (const dt of [1 / 30, 1 / 144, 0.1, 1 / 240, 0.004, 1 / 60]) for (let i = 0; i < 3; i++) H.step(dt, P.step(H, dt), sea); }
}
{ // the ground: sloped landing, a hard landing, a crash, ditching, rotor strike, tail strike, nose-in, the zone
  const slope = { groundY: (x, z) => 2 + 0.08 * x - 0.05 * z, water: () => false, desc: { kind: 'slope', g0: 2, sx: 0.08, sz: 0.05, water: false } };
  const S = fresh('slope-landing', G, { every: 6 }); S.reset(new THREE.Vector3(0, 2 + 6, 0), 0.4, false, 1); S.vel.set(0, -1.2, 0);
  fly(S, 6, (H, t) => ({ ...ctl0(), coll: t < 3 ? 0.36 : 0.2 }), slope);
  const R = fresh('slope-reset', G, { every: 4 }); R.reset(new THREE.Vector3(10, 0, -5), 1.1, true, 1); fly(R, 3, { ...ctl0(), coll: 0, pedal: 0 }, slope);
  const drop = (name, vy, hs, env = land, att = [0, 0]) => { const H = fresh(name, G, { every: 2 }); H.reset(new THREE.Vector3(0, 1.84 + 1.2, 0), 0, false, 1); H.vel.set(hs, vy, 0); H.q.setFromEuler(new THREE.Euler(att[0], 0, att[1], 'YXZ')); fly(H, 1.5, { ...ctl0(), coll: 0.3 }, env); };
  drop('hard-landing', -5.5, 0); drop('crash-sink', -9, 0); drop('run-on', -1, 11); drop('crash-slide', -1, 16);
  drop('ditch', -2, 0, { groundY: () => 0, water: () => true, desc: { kind: 'flat', g: 0, water: true } });
  drop('ditch-bool', -2, 0, { groundY: () => 0, water: true, desc: { kind: 'flat', g: 0, water: true } });
  drop('tilted-touchdown', -1.5, 0, land, [0, 0.55]); drop('rolled-over', -1, 0, land, [0, 0.8]);
  drop('tail-strike', -1, -3, land, [0.35, 0]); drop('nose-in', -2, 6, land, [-0.45, 0]);
  { const H = fresh('rotor-strike', G, { every: 2 }); H.reset(new THREE.Vector3(0, 6, 0), 0, false, 1); H.q.setFromEuler(new THREE.Euler(0, 0, 0.75, 'YXZ')); fly(H, 1.5, { ...ctl0(), cx: -1 }, land); }
  { const H = fresh('skid-tol', G, { every: 2 }); H.reset(new THREE.Vector3(0, 3, 0), 0, false, 1); H.vel.set(0, -4, 0); fly(H, 1.5, { ...ctl0(), coll: 0.3 }, { ...land, mods: { ...NOMODS, skidTol: 0.5 } }); }
  // the zone: hover-taxi low over the island, land on its slope
  const zone = { groundY: (x, z) => T.zoneH(x, z), water: (x, z) => T.zoneH(x, z) < 0, desc: { kind: 'zone' } };
  const x0 = 120, z0 = -340, Z = fresh('zone-terrain', G, { every: 15, cap: 60 }); Z.reset(new THREE.Vector3(x0, T.zoneH(x0, z0) + 1.84, z0), 0.8, true, 1);
  const P = pilot({ V: 8 }); P.i.c = 0.3;
  fly(Z, 30, (H, t) => { const k = P.step(H, DT); if (t < 4) k.coll = Math.min(0.5, t * 0.15); if (t > 20) { P.V = 0; P.vz = -1.5; } return k; }, zone);
}
{ // the 2D cave: axial flight, with the rock below and none
  const H = fresh('axial', G, { every: 5 }); H.reset(new THREE.Vector3(0, 50, 0), 0, false, 1);
  for (let i = 0; i < 300; i++) { const t = i * DT, vc = 4 * Math.sin(t * 0.7) - 1.5, z = i < 150 ? 3 + 20 * (i / 150) : Infinity; H.axial(DT, { ...ctl0(), coll: 0.4 + 0.3 * Math.sin(t * 1.3) }, sea, vc, z); }
  for (let i = 0; i < 60; i++) H.axial(DT, { ...ctl0(), coll: 0.1, fuel: false }, sea, -12, Infinity);
}

// ------------------------------------------------------------------------------------------------ pure helpers
const pts = [];
for (const ct of [-0.006, -0.002, 0, 0.001, 0.0035, 0.0055, 0.008, 0.012]) for (const lc of [-0.12, -0.06, -0.03, -0.012, 0, 0.01, 0.04, 0.1]) for (const mu of [0, 0.02, 0.06, 0.15, 0.3]) pts.push([ct, lc, mu]);
cases.unshift({ name: 'inflow', input: { ctlcmu: pts }, output: { inflow: pts.map(p => FM.inflowTarget(...p)), vrs: pts.map(p => FM.vrsLevel(...p)) } });
for (const c of cases) total += c.steps ? c.steps.length : 0;
console.error(`hueyfm: ${cases.length} cases, ${total} recorded steps`);
report(writeGolden('air/hueyfm.json', { module: 'hueyfm', seed: 0, uh1h: FM.UH1H, cases }));
