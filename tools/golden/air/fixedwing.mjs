#!/usr/bin/env node
// Golden traces for the dropship's fixed-wing model (game/js/fixedwing.js: createPlaneSim, its autopilot). Rust side:
// native/crates/ngc-air/src/fixedwing.rs, test native/crates/ngc-air/tests/fixedwing_golden.rs.
//
//   node tools/golden/air/fixedwing.mjs
//
// Flights on the autopilot round waypoints (climbs, descents, speed changes, an engine out), by hand (full stick into
// a stall, rolls, pedal, a wobble), at several frame times; every sampled step (and autopilot call) recorded with the
// whole state before and after.
import { writeGolden, report, useThree, game, sampler } from '../lib.mjs';

useThree();
const THREE = await import('three');
const { createPlaneSim } = await game('fixedwing.js');
const cases = [];
const snap = s => ({ p: [s.p.x, s.p.y, s.p.z], v: [s.v.x, s.v.y, s.v.z], q: [s.q.x, s.q.y, s.q.z, s.q.w], w: [s.w.x, s.w.y, s.w.z], thr: s.thr, engines: s.engines, V: s.V, alpha: s.alpha, beta: s.beta, stall: s.stall, ap: { ...s.ap } });
function flight(name, dt, secs, ctlOf, every = 40) {
  const s = createPlaneSim(), c = { name, input: { dt }, steps: [], ap: [] }; cases.push(c);
  s.reset(new THREE.Vector3(0, 400, 0), 0.4, 60);
  let f = 0;
  for (let t = 0; t < secs; t += dt, f++) {
    const take = f % every === 0;
    const b0 = take ? snap(s) : null;
    const k = ctlOf(s, t, dt, take ? (args, out) => c.ap.push({ before: b0, args, out: { ...out }, ap: { ...s.ap } }) : null);
    const before = snap(s);
    s.step(dt, k);
    if (take) c.steps.push({ ctl: { ...k }, before, after: snap(s) });
  }
}
const ap = (s, dt, tx, tz, alt, spd, rec) => { const a = [dt, tx, tz, alt, spd], o = s.autopilot(...a); if (rec) rec(a, o); return o; };
flight('autopilot', 1 / 60, 120, (s, t, dt, rec) => { const i = Math.floor(t / 30) % 4, wp = [[2000, -2000, 500, 70], [-1500, -2500, 250, 55], [0, 1500, 700, 85], [800, 200, 300, 60]][i]; if (t > 80) s.engines = 0.5; return ap(s, dt, wp[0], wp[1], wp[2], wp[3], rec); });
flight('hand', 1 / 60, 60, (s, t) => ({ roll: t < 10 ? 0 : t < 15 ? 1 : t < 20 ? -0.6 : 0.1 * Math.sin(t), pitch: t < 5 ? 0.2 : t < 30 ? 1 : t < 40 ? -0.5 : 0.3, yaw: t > 45 ? 0.8 : 0, thr: t < 25 ? 1 : 0.2, wobble: t > 50 ? 0.4 * Math.sin(t * 3) : undefined }));
for (const dt of [1 / 30, 1 / 144, 0.1]) { const S = sampler(Math.round(1 / dt)); flight(`random-${dt.toFixed(4)}`, dt, 40, () => ({ roll: S.range(-1, 1), pitch: S.range(-1, 1), yaw: S.range(-1, 1), thr: S.range(-0.2, 1.2) }), 12); }
let n = 0; for (const c of cases) n += c.steps.length + c.ap.length;
console.error(`fixedwing: ${cases.length} flights, ${n} records`);
report(writeGolden('air/fixedwing.json', { module: 'fixedwing', seed: 0, cases }));
