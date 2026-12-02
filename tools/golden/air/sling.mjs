#!/usr/bin/env node
// Golden traces for the sling load (game/js/units/air/airlift/sling.js: createSling, hookExt, downwashAt, hookCheck,
// loadOf, coupledPeriod). Rust side: native/crates/ngc-air/src/airlift/sling.rs, test
// native/crates/ngc-air/tests/sling_golden.rs.
//
//   node tools/golden/air/sling.mjs
//
// tools/slingbench.mjs's own scenarios (a hook held still with the load swinging, the period against the pendant
// length, the static tension and the bounce, the coupled pendulum, a snatch that parts the load; the UH-1H hovering and
// cruising at 95 kt with the M151A2 on the hook through hueyfm.js env.ext, the set-down) and corners (wind, a load
// dunked in the sea, a load falling free, a turning helicopter for the load's yaw). S.step is recorded one call at a
// time with the load's whole state before and after, the hook's position / velocity and the env (the ground and water
// as constants); hookExt's callback with the helicopter's state and the force / torque it adds.
import { writeGolden, report, game } from '../lib.mjs';
import { FM, air, pilot, trim, fly, DT, sea } from '../../hueypilot.mjs';

const SL = await game('units/air/airlift/sling.js');
const { createSling, LOADS, HOOKS, hookCheck, coupledPeriod, hookExt, downwashAt, loadOf, G } = SL;
const cases = [], h = 1 / 240;
const KEYS = ['T', 'Tg', 'Tpeak', 'taut', 'ground', 'wet', 'depth', 'gN', 'impact', 'swingDeg', 'yaw', 'oscPh', 'air', 'wash', 'parted', 'over'];
const snap = S => { const o = { p: [...S.p], v: [...S.v], F: [...S.F], swing: [...S.swing] }; for (const k of KEYS) o[k] = S[k]; return o; };
const envDesc = e => { const o = { g: e.__g, free: !!e.free }; if (e.water) o.water = e.__wet ?? false; if (e.wind) o.wind = [...e.wind]; if (e.wash) o.wash = e.wash; if (e.hookYaw !== undefined) o.hookYaw = e.hookYaw; if (e.limit) o.limit = e.limit; if (e.ult) o.ult = e.ult; return o; };
/** wrap S.step: record every `every`-th call (and the first few), up to cap */
function rec(S, name, type, { every = 60, first = 3, cap = 60 } = {}) {
  const c = { name, input: { type, spec: { ...S.spec } }, steps: [] }; cases.push(c);
  const step = S.step; let f = 0;
  S.step = (hh, hp, hv, env) => {
    const before = snap(S), a = [...hp], b = [...hv], e = envDesc(env);
    const F = step(hh, hp, hv, env), flip = ['taut', 'ground', 'wet', 'parted'].some(k => before[k] !== S[k]);
    if ((f < first || f % every === 0 || flip) && c.steps.length < cap) c.steps.push({ h: hh, hp: a, hv: b, env: e, before, after: snap(S), F: [...F] });
    f++; return F;
  };
  return S;
}
const flat = (g = -50) => ({ ground: () => g, water: () => false, __g: g, __wet: false });

// ---- the pendant on a fixed hook
function swingTest(type, name, deg0 = 5, secs = 60, L0 = LOADS[type]) {
  const S = rec(createSling(L0), name, type, { every: 240 }), hp = [0, 100, 0];
  const a = deg0 * Math.PI / 180, Ls = S.L * (1 + 0.08 * L0.strop / S.L);
  S.p[0] = Math.sin(a) * Ls; S.p[1] = 100 - Math.cos(a) * Ls; S.p[2] = 0;
  const env = flat(); for (let t = 0; t < secs; t += h) S.step(h, hp, [0, 0, 0], env);
}
swingTest('m151', 'swing-m151'); swingTest('m35', 'swing-m35'); swingTest('m151', 'swing-m151-9m', 5, 30, { ...LOADS.m151, strop: 9 }); swingTest('m151', 'swing-m151-10deg', 10, 30);
{ // hanging still, then a bounce
  const S = rec(createSling(LOADS.m151), 'static-bounce', 'm151', { every: 120 }), hp = [0, 50, 0]; S.p[1] = 50 - S.L - 0.3; const env = flat();
  for (let t = 0; t < 15; t += h) S.step(h, hp, [0, 0, 0], env);
  S.v[1] = -0.6; for (let t = 0; t < 8; t += h) S.step(h, hp, [0, 0, 0], env);
}
{ // the coupled pendulum (the hook moves with a point-mass helicopter)
  const L = LOADS.m151, S = rec(createSling(L), 'coupled', 'm151', { every: 300 }), M = 3700, hp = [0, 100, 0], hv = [0, 0, 0], a = 4 * Math.PI / 180, Ls = S.L + 0.08 * L.strop;
  S.p[0] = Math.sin(a) * Ls; S.p[1] = 100 - Math.cos(a) * Ls; const env = flat();
  for (let t = 0; t < 30; t += h) { const F = S.step(h, hp, hv, env); hv[0] += F[0] / M * h; hv[1] += (F[1] + S.m * G) / M * h; hv[2] += F[2] / M * h; hp[0] += hv[0] * h; hp[1] += hv[1] * h; hp[2] += hv[2] * h; }
}
for (const v of [1, 8]) { // snatch
  const S = rec(createSling(LOADS.m151), `snatch-${v}`, 'm151', { every: 20, first: 8 }), hp = [0, 0, 0]; S.place(0, 0, 0); hp[1] = S.L + 0.6;
  const env = { ...flat(0), limit: HOOKS.uh1h.limit, ult: 2.5 };
  for (let t = 0; t < 4; t += h) { hp[1] += v * h; S.step(h, hp, [0, v, 0], env); if (S.parted) break; }
}
{ // wind, a dunk in the sea, a fall without the rope, the load's yaw following a turning hook
  const S = rec(createSling(LOADS.landrover), 'wind-sea-free', 'landrover', { every: 60, cap: 120 }), hp = [0, 30, 0];
  S.p = [0, 30 - S.L - 0.2, 0];
  const env = { ground: () => -12, water: () => true, __g: -12, __wet: true, wind: [6, -3], hookYaw: 0 };
  for (let t = 0; t < 10; t += h) { env.hookYaw = t * 0.3; S.step(h, hp, [0, 0, 0], env); }
  for (let t = 0; t < 8; t += h) { hp[1] -= 4 * h; S.step(h, hp, [0, -4, 0], env); }   // lowered into the sea
  env.free = true; for (let t = 0; t < 4; t += h) S.step(h, hp, [0, 0, 0], env);
}

// ---- under the UH-1H: hookExt in hueyfm.js's substep
const ext0 = { name: 'hookExt', calls: [] }; cases.push(ext0);
function hueyWith(name, type, { speed = 0, fuel = 50, alt = 300 } = {}) {
  const H = air(9.81, { alt, speed, fuel }), S = rec(createSling(LOADS[type]), name, type, { every: 480, cap: 40 });
  const sl = { ground: () => -500, water: () => false, __g: -500, __wet: false, wind: null, wash: 0, limit: HOOKS.uh1h.limit, ult: 2.5 };
  const ext = hookExt(() => S, HOOKS.uh1h.at, (H, S) => (sl.wash = downwashAt(H, FM.UH1H.R, S.p[0], S.p[2]), sl.hookYaw = 0, sl));
  let n = 0;
  const wrapped = (hh, H, Fw, Tw) => {
    const take = n++ % 600 === 0 && ext0.calls.length < 120;
    const b = take ? { q: [H.q.x, H.q.y, H.q.z, H.q.w], w: [H.w.x, H.w.y, H.w.z], pos: [H.pos.x, H.pos.y, H.pos.z], vel: [H.vel.x, H.vel.y, H.vel.z], li: H.li, omega: H.omega, Fw: [Fw.x, Fw.y, Fw.z], Tw: [Tw.x, Tw.y, Tw.z], S: snap(S), spec: { ...S.spec } } : null;
    ext(hh, H, Fw, Tw);
    if (take) ext0.calls.push({ h: hh, name, before: b, env: envDesc(sl), after: { Fw: [Fw.x, Fw.y, Fw.z], Tw: [Tw.x, Tw.y, Tw.z], S: snap(S), hp: [...ext.hp], hv: [...ext.hv] } });
  };
  const env = { ...sea, ext: wrapped };
  const hk = ext.hookWorld(H); S.p[0] = hk[0]; S.p[1] = hk[1] - S.L - 0.08 * S.strop; S.p[2] = hk[2]; S.v[0] = H.vel.x; S.v[2] = H.vel.z;
  return { H, S, env, sl, ext };
}
{ const { H, env } = hueyWith('huey-hover', 'm151'); const P = pilot({ V: 0 }); trim(H, P, 25, 6, env); }
{ const v = 95 / 1.94384, { H, S, env } = hueyWith('huey-95kt', 'm151', { speed: v }); S.v[2] = -v; const P = pilot({ V: v }); trim(H, P, 30, 8, env); fly(H, 10, (H) => P.step(H, DT), env); }
{ const { H, S, env, sl } = hueyWith('huey-setdown', 'm151', { alt: 20 }); env.groundY = () => 0; env.water = () => false; sl.ground = () => 0; sl.__g = 0;
  const P = pilot({ V: 0, vz: 0 }); trim(H, P, 15, 2, env); P.vz = -0.5; fly(H, 25, (H) => { if (S.ground && S.Tg < 0.2) P.vz = 0; return P.step(H, DT); }, env); }

// ---- pure functions
const pure = { name: 'pure', output: {
  hookCheck: Object.keys(HOOKS).flatMap(hk => Object.keys(LOADS).map(l => [hk, l, hookCheck(HOOKS[hk], LOADS[l])])),
  loadOf: [['m35', 0], ['m113', 9000], ['nope', 0], ['beetle', 1200]].map(([t, m]) => [t, m, loadOf(t, m || undefined).mass]),
  coupled: [[3700, 1100, 6.0], [4500, 4000, 9.3], [12000, 5900, 7.1]].map(a => [...a, coupledPeriod(...a)]),
  period: Object.keys(LOADS).map(l => [l, createSling(LOADS[l]).pendulumPeriod()]),
} };
cases.push(pure);
let n = 0; for (const c of cases) n += (c.steps || c.calls || []).length;
console.error(`sling: ${cases.length} cases, ${n} records`);
report(writeGolden('air/sling.json', { module: 'sling', seed: 0, cases }));
