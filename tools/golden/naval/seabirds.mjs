#!/usr/bin/env node
// Golden traces for the seabirds: game/js/units/naval/seabirds.js (BIRD_SPECIES, BIRDS, createSeaBirds: wants, spawn,
// steer, update: recruit, leave, fly / circle / feed, plunge, under, sit, takeoff, hover, dive, pick, flush, keep apart;
// hash). Rust side: native/crates/ngc-naval/src/seabirds.rs, test tests/seabirds.rs.
//
//   node tools/golden/naval/seabirds.mjs
//
// Scripts over the live sea (seamotion.js's surface: the birds ride it) with foci of every kind coming and going and
// moving (a bait ball, pilchard at the top, dead fish, a boat, a wake), aircraft flushing them, night and storm; every
// 23rd update recorded with the whole state before it (the generator's state exposed by a loader patch) and after.
import { register } from 'node:module';
import { writeGolden, report, game, sampler } from '../lib.mjs';
register('data:text/javascript,' + encodeURIComponent(`
const patch = (src, a, b) => { if (!src.includes(a)) throw new Error('seabirds.mjs exporter: patch point not found: ' + a); return src.split(a).join(b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  if (!u.endsWith('/game/js/units/naval/seabirds.js')) return r;
  let src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  src = patch(src, 'function rng(seed) { let s = (seed >>> 0) || 1; return () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296; }',
    'function rng(seed) { let s = (seed >>> 0) || 1; const f = () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296; f.get = () => s; return f; }');
  src = patch(src, 'const r = rng(seed), _so = { e: 0, sx: 0, sz: 0 };', 'const r = rng(seed), _so = { e: 0, sx: 0, sz: 0 }; globalThis.__birdR = r;');
  return { ...r, source: src, shortCircuit: true };
}`));
const { createSeaBirds, BIRD_SPECIES, BIRDS, BIRD_STATE } = await game('units/naval/seabirds.js');
const SM = await game('units/naval/seamotion.js');
const r = sampler(19800110);
const cases = [{ name: 'tables', input: {}, output: { BIRD_SPECIES, BIRDS, BIRD_STATE } }];
const birdS = b => ({ ...b, st: b.st });
for (let k = 0; k < 5; k++) {
  const sea = SM.makeSea(r.range(1, 6), r.range(-3, 3), r.int(1, 999));
  const surf = k === 4 ? null : (x, z, out) => SM.seaElevation(sea, x, z, out);
  const B = createSeaBirds(k === 0 ? { surf } : { seed: r.int(1, 99999), surf }), R = globalThis.__birdR;
  B.max = 18;
  const steps = [];
  const foci = [{ id: 1, kind: 'ball', x: 0, z: 0, k: 0.8, r: 6 }, { id: 2, kind: 'boat', x: 120, z: -40, vx: 3, vz: -1, k: 1 }];
  let cam = { x: -60, z: 50 };
  const threats = [];
  for (let i = 0; i < 1100; i++) {
    const p = r();
    if (p < 0.02) foci.push({ id: 3 + i, kind: r.pick(['ball', 'top', 'dead', 'boat', 'wake']), x: r.range(-150, 150), z: r.range(-150, 150), k: r.range(0, 1.2), r: r() < 0.5 ? r.range(1, 8) : undefined, vx: r() < 0.5 ? r.range(-5, 5) : undefined, vz: r() < 0.5 ? r.range(-5, 5) : undefined });
    else if (p < 0.03 && foci.length > 1) foci.splice(r.int(0, foci.length - 1), 1);
    else if (p < 0.05) { threats.length = 0; if (r() < 0.6) threats.push({ x: r.range(-60, 60), y: r.range(0, 30), z: r.range(-60, 60), r: r.range(10, 60) }); }
    else if (p < 0.055) B.light = r() < 0.3 ? 0.1 : 1;
    else if (p < 0.06) B.sea = r.range(0, 1);
    for (const f of foci) if (f.vx) { f.x += f.vx * 0.1; f.z += (f.vz || 0) * 0.1; }
    if (f0(foci)) foci[0].k = Math.max(0, Math.min(1, foci[0].k + r.range(-0.05, 0.05)));
    cam = { x: cam.x + r.range(-2, 2), z: cam.z + r.range(-2, 2) };
    const dt = r() < 0.04 ? r.range(0.3, 0.6) : r.range(0.02, 0.2);
    SM.advanceSea(sea, dt);
    const take = i % 23 === 0;
    const before = take ? { birds: B.birds.map(birdS), t: B.t, spawnT: B.spawnT ?? null, r: R.get(), stats: { ...B.stats }, light: B.light, sea: B.sea, seaPh: sea.comps.map(c => c.ph) } : null;
    const fo = foci.map(f => ({ id: f.id, kind: f.kind, x: f.x, z: f.z, k: f.k, r: f.r ?? null, vx: f.vx ?? null, vz: f.vz ?? null }));
    B.update(dt, cam, { foci, threats });
    if (take) steps.push({ dt, cam, foci: fo, threats: threats.map(t => ({ ...t })), before, after: { birds: B.birds.map(birdS), t: B.t, spawnT: B.spawnT, r: R.get(), stats: { ...B.stats }, events: B.events.slice(0, B.nEv).map(e => ({ ...e })), hash: B.hash() } });
  }
  cases.push({ name: `birds-${k}`, input: { sea: { ss: sea.ss, hs: sea.hs, tp: sea.tp, name: sea.name, dir: sea.dir, n: sea.n, t: sea.t, live: sea.comps.length, all: (sea._all || sea.comps).map(c => ({ i: c.i, u: c.u, th: c.th, ph0: c.ph0, ph: c.ph, w: c.w, k: c.k, kg: c.kg, a: c.a, dir: c.dir, dx: c.dx, dz: c.dz })) }, surf: !!surf }, steps });
}
function f0(f) { return f.length && f[0].kind === 'ball'; }
report(writeGolden('naval/seabirds.json', { module: 'units/naval/seabirds.js', seed: 19800110, cases }));
