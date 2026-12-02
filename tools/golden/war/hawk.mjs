#!/usr/bin/env node
// Golden traces for WESTGATE AFB's HAWK platoon's fire control: game/js/units/defence/sam_hawk.js createHawkBattery
// (lines 107-172: engage, update: the PAR / CWAR turning, the HPIR laid on the first job's target or searching its
// sector, each job's launcher laid and fired, the rounds' pure pursuit, hits, timeouts and ground strikes, the timed
// reloads, the rails back to ready; fire: the round off its slot). Rust side: native/crates/ngc-war/src/defence/hawk.rs.
//
//   node tools/golden/war/hawk.mjs
//
// The battery is built by the JS (buildHawkBattery: its handles' transforms are what the fire control reads) and
// driven by a host with targets that fly paths (fast and high, slow and low, turning, behind a hill, gone); the host
// engages them on a schedule. Every frame is recorded: the battery's state before (its clocks, the handles' angles,
// the rounds on the rails, the jobs and rounds in flight with their visuals, samfx.js's state), the host's calls, the
// targets' places, the dice (samfx.js's effects), what the battery reported (kills, flak), the state after. The Rust
// test makes ONE step from each recorded state.
import { register } from 'node:module';
import { writeGolden, report, mulberry32, useThree } from '../lib.mjs';
useThree();
register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b, who) => { if (!src.includes(a)) throw new Error('hawk.mjs exporter: patch point not found in ' + who + ': ' + a); return src.replace(a, b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  const hawk = u.endsWith('/units/defence/sam_hawk.js'), samfx = u.endsWith('/units/defence/samfx.js'), three = u.endsWith('/game/vendor/three.module.min.js');
  if (!hawk && !samfx && !three) return r;
  let src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  if (three) src = patch(src, '4294967295*Math.random()', '4294967295*(globalThis.__uuidRandom||Math.random)()', 'three.js').split('4294967295*Math.random()').join('4294967295*(globalThis.__uuidRandom||Math.random)()');
  if (hawk) src = patch(src, '  return B;\\n}', '  B.__st = () => ({ t, hp, jobs, flights, fading });\\n  return B;\\n}', 'sam_hawk.js');
  // (eighth pass: the probes' search reads the kill check's distance and the height a round ends at; the identity when unset)
  if (hawk) src = patch(src, 'const hit = p && F.p.distanceTo(p) < Math.max(', 'const hit = p && (globalThis.__hawkD ? globalThis.__hawkD(F.p.distanceTo(p)) : F.p.distanceTo(p)) < Math.max(', 'sam_hawk.js');
  if (hawk) src = patch(src, "F.vis.end(hit ? 'hit' :", "(globalThis.__hawkEnd && globalThis.__hawkEnd(F.p.y - host.ground(F.p.x, F.p.z))), F.vis.end(hit ? 'hit' :", 'sam_hawk.js');
  if (samfx) src = patch(src, '  return V;\\n}', '  V.__st = () => ({ staged, smokeAcc, lastP: [lastP.x, lastP.y, lastP.z], drop: drop ? { p: [drop.b.position.x, drop.b.position.y, drop.b.position.z], v: [drop.v.x, drop.v.y, drop.v.z], t: drop.t } : null });\\n  return V;\\n}', 'samfx.js');
  return { ...r, source: src, shortCircuit: true };
}`));

const THREE = await import('three');
globalThis.__uuidRandom = mulberry32(19800071);
const { createHawkBattery, HAWK } = await import('../../../game/js/units/defence/sam_hawk.js');

const v3 = p => [p.x, p.y, p.z];
const visSer = v => { if (!v) return null; const s = v.__st(); return { kind: v.kind, age: v.age, lastSet: v.lastSet, done: !!v.done, dead: !!v.dead, ...s }; };

let R = mulberry32(19800072), draws = null;
Math.random = () => { const v = R(); if (draws) draws.push(v); return v; };

// the ground: flat, or a hill between the battery and the low approach
const GROUNDS = {
  flat: () => 12,
  hill: (x, z) => 12 + 140 * Math.exp(-((x - 900) ** 2 + (z + 1400) ** 2) / (2 * 260 ** 2)) + 6 * Math.sin(x * 0.004) * Math.cos(z * 0.003),
};
// targets: a path in time (null outside its life)
const PATHS = {
  fast: t => t < 2 || t > 34 ? null : new THREE.Vector3(-9000 + 600 * t, 6000 + 40 * Math.sin(t * 0.2), -6000 + 120 * t),
  low: t => t < 20 || t > 120 ? null : new THREE.Vector3(2500 - 70 * t, 60 + 5 * Math.sin(t), -3000 + 40 * t),
  turn: t => t < 60 ? null : new THREE.Vector3(-1500 + 900 * Math.cos(t * 0.15), 900, -1800 + 900 * Math.sin(t * 0.15)),
  behind: t => t < 100 || t > 190 ? null : new THREE.Vector3(900, 40, -1600 - 2 * (t - 100)),
  far: t => t < 130 ? null : new THREE.Vector3(-30000 + 60 * t, 8000, 14000),
  gone: t => t < 150 || t > 156 ? null : new THREE.Vector3(1200, 700, -900),
  // (the lay's 65 deg limit: right overhead; the 40 m kill radius while the round is still slow: close in)
  over: t => t < 170 || t > 200 ? null : new THREE.Vector3(70, 4000 + 10 * (t - 170), -60),
  close: t => t < 205 || t > 228 ? null : new THREE.Vector3(250 + 2 * (t - 205), 150, -200),
};
const SCENARIOS = [
  { name: 'westgate', ground: 'hill', fx: true, at: [40, 15, -20, 0.4], tmax: 230, plan: [[3, 'fast'], [4, 'fast'], [22, 'low'], [23, 'low'], [61, 'turn'], [70, 'turn'], [101, 'behind'], [131, 'far'], [151, 'gone'], [152, 'low'], [160, 'turn'], [171, 'over'], [200, 'turn'], [206, 'close']] },
  { name: 'quiet', ground: 'flat', fx: false, at: [-300, 12, 500, -2.2], tmax: 120, plan: [[1, 'fast'], [21, 'low'], [25, 'fast'], [62, 'turn'], [63, 'turn'], [64, 'low']] },
];
const fxp = new Proxy(function () {}, { get: () => fxp, apply: () => fxp });

// (eighth pass) probes at the end (the scenarios above keep their dice): the 40 m kill radius while the round is still slow
// (a target held where the kill check's distance is just under 40 m at one frame, and just over at another), and the 2 m
// that labels a round's end 'ground' (a target under the ground the round dives at, gone at the frame the round is just
// under / just over 2 m up; with effects: the label is what the end looks like). The places are found by search on fresh batteries, off the record (their own dice).
let frameNo = 0;
const PROBE_AT = [0, 12, 0, 0], PG = GROUNDS.flat;
const tgtA = R => new THREE.Vector3(60, 160, -R), tgtG = R => new THREE.Vector3(40, 7, -R);
function trial(T, vanish) {
  const r0 = Math.random; Math.random = mulberry32(7);
  const ds = [], ends = [], fr = [];
  globalThis.__hawkD = d => (ds.push(d), fr.push(frameNo), d); globalThis.__hawkEnd = h => ends.push(h);
  try {
    const B = createHawkBattery({ scene: new THREE.Scene(), fx: null, ground: PG }, ...PROBE_AT);
    const get = () => (vanish !== undefined && frameNo >= vanish ? null : T);
    B.engage(get, () => {});
    for (frameNo = 0; frameNo < 400 && B.busy(); frameNo++) B.update(1 / 30);
  } finally { globalThis.__hawkD = null; globalThis.__hawkEnd = null; Math.random = r0; }
  return { ds, end: ends[0], first: fr[0] };
}
function findRadius(lo, hi, pick) {   // the first range on a 5 cm grid whose kill-check distances satisfy pick
  for (let R = lo; R <= hi; R += 0.05) { const { ds } = trial(tgtA(R)); const k = ds.findIndex(d => d < 40); if (k > 0 && pick(ds[k], ds[k - 1])) return R; }
  throw new Error('hawk.mjs: no range for the 40 m probe');
}
const R_IN = findRadius(280, 330, d => d > 39.3 && d < 39.7), R_OUT = findRadius(280, 330, (d, d0) => d0 > 40.3 && d0 < 40.7);
// the ground label: the frame the round passes 2 m on its way down at range R, then a range where it ends at h
function groundProbe(lo, hi, h) {
  for (let R = lo; R <= hi; R += 0.1) {
    // (the target gone at frame k: the round ends there, at the height it has come down to)
    const first = trial(tgtG(R)).first;
    for (let k = first + 1; k < first + 200; k++) {
      const { end } = trial(tgtG(R), k);
      if (end === undefined) break;
      if (end > h - 0.04 && end < h + 0.04) return [R, k];
      if (end < h - 0.5) break;
    }
  }
  throw new Error('hawk.mjs: no range for the 2 m probe');
}
const [RG_LO, KG_LO] = groundProbe(420, 470, 1.96), [RG_HI, KG_HI] = groundProbe(420, 470, 2.04);
const PROBES = [
  { name: 'radius-in', paths: { probe: () => tgtA(R_IN) }, R: R_IN },
  { name: 'radius-out', paths: { probe: () => tgtA(R_OUT) }, R: R_OUT },
  { name: 'ground-under', fx: true, paths: { probe: () => (frameNo >= KG_LO ? null : tgtG(RG_LO)) }, R: RG_LO, k: KG_LO },
  { name: 'ground-over', fx: true, paths: { probe: () => (frameNo >= KG_HI ? null : tgtG(RG_HI)) }, R: RG_HI, k: KG_HI },
].map(P => ({ ground: 'flat', fx: false, at: PROBE_AT, tmax: 3, plan: [[0, 'probe']], ...P }));

const cases = [];
for (const S of [...SCENARIOS, ...PROBES]) {
  const PATHS_S = S.paths || PATHS;
  R = mulberry32(19800073 + cases.length);
  const ground = GROUNDS[S.ground];
  let t = 0;
  const posOf = {}, tids = new Map(), events = [];
  for (const k of Object.keys(PATHS_S)) { posOf[k] = () => PATHS_S[k](t); tids.set(posOf[k], k); }
  const host = { scene: new THREE.Scene(), fx: S.fx ? new Proxy(fxp, { get: (o, k) => k === 'flak' ? (x, y, z) => events.push(['flak', x, y, z]) : fxp }) : null, ground };
  const B = createHawkBattery(host, ...S.at), U = B.group.userData;
  const st = () => { const s = B.__st(); return {
    t: s.t, hp: { az: s.hp.az, el: s.hp.el }, par: U.par.rot.rotation.y, cwar: U.cwar.rot.rotation.y, hpir: [U.hpir.az.rotation.y, U.hpir.el.rotation.x],
    lnch: U.lnch.map(L => ({ azA: L.azA, elA: L.elA, reloadT: L.reloadT, msl: L.msl.map(Boolean), az: L.az.rotation.y, el: L.el.rotation.x })),
    jobs: s.jobs.map(j => ({ target: tids.get(j.getPos), L: U.lnch.indexOf(j.L), t: j.t })),
    flights: s.flights.map(F => ({ p: v3(F.p), dir: v3(F.dir), spd: F.spd, age: F.age, vis: visSer(F.vis), job: { target: tids.get(F.job.getPos), L: U.lnch.indexOf(F.job.L), t: F.job.t } })),
    fading: s.fading.map(visSer) }; };
  const dt = 1 / 30, n = Math.round(S.tmax / dt), frames = [];
  let plan = 0;
  for (let i = 0; i < n; i++) {
    frameNo = i;
    const pre = st(), ops = [];
    events.length = 0; draws = [];
    while (plan < S.plan.length && S.plan[plan][0] <= t) { const k = S.plan[plan++][1]; ops.push([k, B.engage(posOf[k], p => events.push(['kill', k, ...v3(p)]))]); }
    t += dt;
    const targets = Object.fromEntries(Object.keys(PATHS_S).map(k => [k, (p => p ? v3(p) : null)(PATHS_S[k](t))]));
    B.update(dt);
    frames.push({ i, dt, pre, ops, targets, draws, events: events.slice(), post: st(), busy: B.busy(), rounds: B.rounds() });
    draws = null;
  }
  const kills = frames.flatMap(f => f.events.filter(e => e[0] === 'kill')).length, fired = frames.filter(f => f.post.flights.length > f.pre.flights.length).length;
  console.error(`${S.name}: ${frames.length} frames, ${fired} rounds fired, ${kills} kills, ${frames.reduce((s, f) => s + f.draws.length, 0)} dice`);
  cases.push({ name: S.name, input: { ground: S.ground, fx: S.fx, at: S.at, ...(S.R ? { probe: { R: S.R, k: S.k ?? null } } : {}) }, output: { frames } });
}
report(writeGolden('war/hawk.json', { module: 'units/defence/sam_hawk (createHawkBattery)', consts: HAWK, cases }));
