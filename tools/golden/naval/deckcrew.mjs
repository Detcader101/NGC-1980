#!/usr/bin/env node
// Golden traces for the flight-deck crew's behaviour: game/js/units/naval/deckcrew.js (createCrew's draws, the
// crewUpdater: idle / walk / march / signal / kneel / lso / seated / talk, clearing out from under an aircraft and
// drifting back, stepping aside round someone on foot) on the ALBATROSS's own crew, driven through its tick (the tug
// the seated driver rides). Rust side: native/crates/ngc-naval/src/deckcrew.rs, test tests/deckcrew.rs.
//
//   node tools/golden/naval/deckcrew.mjs
//
// Loader patches (the oracle files are not changed): deckcrew.js's crewUpdater hands every pose() call to the
// exporter; albatross.js exposes its tug (`parts.__tug`).
import { register } from 'node:module';
import { writeGolden, report, useThree, game, sampler } from '../lib.mjs';
import './_support/canvas.mjs';
register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b) => { if (!src.includes(a)) throw new Error('deckcrew.mjs exporter: patch point not found: ' + a); return src.split(a).join(b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  let src = () => typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  if (u.endsWith('/game/js/units/naval/albatross.js')) return { ...r, source: patch(src(), 'lifts, parked, liftAt,', 'lifts, parked, liftAt, __tug: tug,'), shortCircuit: true };
  if (u.endsWith('/game/js/units/naval/deckcrew.js')) return { ...r, source: patch(src(), 'function crewUpdater(members, pose, done) {', 'function crewUpdater(members, pose0, done) { const pose = (...a) => { if (globalThis.__crewPose) globalThis.__crewPose(a); return pose0(...a); };'), shortCircuit: true };
  return r;
}`));
useThree();
const { hypot2 } = await game('hypot.js');
let poses = [];
globalThis.__crewPose = a => poses.push(a);
const A = await game('units/naval/albatross.js');

const r = sampler(19800106);
const cases = [];
const mSer = p => ({ x: p.x ?? null, z: p.z ?? null, y: p.y, yaw: p.yaw, mode: p.mode ?? null, ph: p.ph, look: p.look, lookT: p.lookT, seg: p.seg, s: p.s, speed: p.speed, x0: p.x0 ?? null, z0: p.z0 ?? null, yaw0: p.yaw0, fled: p.fled ?? null, yawS: p.yawS ?? null, ySeat: p.ySeat ?? null, director: p.director ?? null, hands: !!p.hands, jersey: p.jersey });
for (let k = 0; k < 4; k++) {
  poses = [];
  const parts = A.buildAlbatross(1, {}), crew = parts.crew, tug = parts.__tug, M = crew.members;
  const created = { members: M.map(mSer), poses: poses.slice() };
  const steps = [];
  let t = 0, av = null, avoid = null;
  for (let i = 0; i < 110; i++) {
    const p = r();
    if (p < 0.15) {   // a new danger: an aircraft coming down, someone on foot, a vehicle, or none
      const q = r(), hx = r.range(-14, 14), hz = r.range(-60, 60);
      if (q < 0.4) { av = { kind: 'hard', hx, hz }; avoid = (x, z) => { const dx = x - hx, dz = z - hz, rr = hypot2(dx, dz); return rr < 9 ? [dx || 0.1, dz] : null; }; }
      else if (q < 0.75) { const R = r() < 0.6 ? 1.05 : 3.2; av = { kind: 'soft', hx, hz, R }; avoid = (x, z) => { const dx = x - hx, dz = z - hz, rr = hypot2(dx, dz); return rr < R ? [dx || 0.01, dz] : null; }; avoid.soft = R; }
      else { av = null; avoid = null; }
    }
    if (p > 0.92) {   // deck ops place the directors (war.js, from W.deck.directors)
      for (const m of M) if (m.director !== undefined) { m.x = m.x0 = r.range(-10, 10); m.z = m.z0 = r.range(-10, 20); m.yaw = r.range(-3, 3); m.mode = r.pick(['march', 'signal', 'idle']); }
    }
    const dirs = M.filter(m => m.director !== undefined).map(m => ({ x: m.x, z: m.z, yaw: m.yaw, mode: m.mode }));
    const dt = r() < 0.05 ? r.range(0.3, 1.2) : r.range(0.005, 0.06), dist = r() < 0.1 ? 600 : r.range(0, 300);
    t += dt; poses = [];
    parts.tick(dt, t, dist, avoid);
    steps.push({ dt, t, dist, avoid: av, dirs, poses: poses.slice(), members: M.map(mSer), tug: { s: tug.s, yaw: tug.yaw, seat: tug.seat.slice() } });
  }
  cases.push({ name: `crew-${k}`, input: { created }, steps });
}
report(writeGolden('naval/deckcrew.json', { module: 'units/naval/deckcrew.js', seed: 19800106, cases }));
