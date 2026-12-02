#!/usr/bin/env node
// Golden traces for game/js/renderkit/nature.js, part 2: where the instances stand.
// - createForest: a SCRIPT on one forest (sources added, felled, removed, re-added; the eye moved, turned, zoomed, its far
//   clip cut, the cone dropped, the tier changed), replayed by the test in the same order. Sources are made from
//   seeded dice (lib.mjs sampler(SEED): the test makes the same Float32Arrays). After each add the source's records
//   (its 8-float trees and colours as base64 Float32 bytes: their yaw, tilt and seed come from Math.sin / cos, which
//   the native libm matches to the last bit only most of the time, so the test compares them at Tol::F32 and then feeds
//   the JS records in), its box; after each update the rebuild count, the stats and, for each
//   of the 16 sets, the instance count, visibility and the hashes of aP / aR / aC.
// - createClutter: a SCRIPT on one clutter ring (the eye walked across cells, climbed, turned, the tier changed and the
//   cells reset). The host's sample(x, z) is a stand-in built on world.js islandH (main.js's rule outside the zone:
//   sand / dune by height, rock by slope or height, grass; a rock colour east of x = 0) and is TAPED: every call in
//   order with its answer, so the Rust test answers from the tape and checks that it asks the same questions. After
//   each update: the cells cached, the instances per type, the hashes of aP and aC and aR in full (base64 Float32: a
//   clutter instance's yaw, tilt and seed come from Math.sin, compared at Tol::F32). Mostly at the med tier (a smaller
//   ring, a smaller tape), one fill and a walk at the high tier.
// The JS refills by the clock (2 ms a frame for the forest, 4 ms of cell generation for the clutter): performance.now
// is stopped here (always 0), so every refill finishes in the update that starts it, as the Rust plain update() does.
// Rust: native/crates/ngc-models-world/src/natureplace.rs; test tests/natureplace.rs.
//
//   node tools/golden/models/nature-place.mjs
import { game, useThree, writeGolden, report, sampler, sha256, leBytes } from '../lib.mjs';
useThree();
globalThis.performance = { now: () => 0 };
const THREE = await import('three');
const N = await game('renderkit/nature.js');
const W = await game('world.js');

const SEED = 1980113;
const hashF = a => sha256(leBytes(a));
const b64 = a => Buffer.from(leBytes(a)).toString('base64');
const eye = ({ p, d = null, tanD = 0, far = 0 }) => ({ position: new THREE.Vector3(...p), dir: d ? new THREE.Vector3(...d).normalize() : null, tanD, far });
const eyeIn = e => ({ p: e.position.toArray(), d: e.dir ? e.dir.toArray() : null, tanD: e.tanD, far: e.far });
const setOut = s => ({ n: s.n, visible: s.mesh.visible, P: hashF(s.P.array.subarray(0, s.n * 4)), R: hashF(s.R.array.subarray(0, s.n * 4)), C: hashF(s.C.array.subarray(0, s.n * 3)) });

// ---------------------------------------------------------------------------------------------- the forest
// sources: n trees in a box (x, z), y and scale ranges, kinds from a list; the dice in this order per tree: x z y s k
function makeTrees(r, n, [x0, x1], [z0, z1], [y0, y1], [s0, s1], kinds) {
  const d = new Float32Array(n * 4), k = new Uint8Array(n);
  for (let i = 0; i < n; i++) { d[i * 4] = r.range(x0, x1); d[i * 4 + 2] = r.range(z0, z1); d[i * 4 + 1] = r.range(y0, y1); d[i * 4 + 3] = r.range(s0, s1); k[i] = kinds[Math.floor(r() * kinds.length)]; }
  return { d, k };
}
const forestSteps = [];
{
  const shared = N.createNatureShared('high');
  const F = N.createForest({ scene: new THREE.Scene(), shared });
  const r = sampler(SEED);
  const srcOut = id => { const s = F.sources.get(id); return { id, n: s.n, D: hashF(s.d), C: hashF(s.c), Db64: b64(s.d), Cb64: b64(s.c), box: [s.x0, s.z0, s.x1, s.z1], far: s.far }; };
  const add = (id, spec, far) => {
    const { d, k } = makeTrees(r, spec.n, spec.x, spec.z, spec.y, spec.s, spec.kinds);
    F.add(id, d, k, { far });
    forestSteps.push({ op: 'add', id, spec, far, out: srcOut(id) });
  };
  const upd = e => {
    F.update(e);
    const sets = {}; for (const lvl of ['detail', 'mid', 'lite', 'far']) sets[lvl] = [0, 1, 2, 3].map(k => setOut(F.sets[lvl][k]));
    const st = F.stats;
    forestSteps.push({ op: 'update', eye: eyeIn(e), out: { rebuilds: st.rebuilds, stats: { trees: st.trees, detail: st.detail, mid: st.mid, far: st.far, tris: st.tris, frames: st.frames, farOn: st.farOn }, sets } });
  };
  const ZONE = { n: 2500, x: [-1100, 1100], z: [-1100, 1100], y: [3, 160], s: [0.7, 1.8], kinds: [0, 1, 2] };
  add('zone', ZONE, true);
  add('zone-scrub', { n: 800, x: [-900, 900], z: [-900, 900], y: [3, 120], s: [0.8, 2.1], kinds: [3] }, false);
  add('c3,1', { n: 900, x: [1150, 1550], z: [350, 750], y: [10, 200], s: [0.7, 1.9], kinds: [0, 1, 2] }, false);
  add('c3,1s', { n: 300, x: [1150, 1550], z: [350, 750], y: [10, 200], s: [0.8, 2.1], kinds: [3] }, false);
  add('c3,1v', { n: 40, x: [1300, 1400], z: [500, 600], y: [10, 40], s: [0.9, 1.6], kinds: [1, 2] }, false);
  const fwd = [0, -0.1, -1];
  upd(eye({ p: [0, 30, 0], d: fwd, tanD: 1.2, far: 2000 }));     // first fill
  upd(eye({ p: [0, 30, 0], d: fwd, tanD: 1.2, far: 2000 }));     // nothing changed: no refill
  upd(eye({ p: [5, 30, 0], d: fwd, tanD: 1.2, far: 2000 }));     // 5 m: no refill
  upd(eye({ p: [7, 30, 0], d: fwd, tanD: 1.2, far: 2000 }));     // past 6 m: refill
  upd(eye({ p: [7, 30, 0], d: [Math.sin(0.1), -0.1, -Math.cos(0.1)], tanD: 1.2, far: 2000 }));   // a small turn: none
  upd(eye({ p: [7, 30, 0], d: [Math.sin(0.5), -0.1, -Math.cos(0.5)], tanD: 1.2, far: 2000 }));   // a turn: refill
  upd(eye({ p: [7, 30, 0], d: [Math.sin(0.5), -0.1, -Math.cos(0.5)], tanD: 0.6, far: 2000 }));   // a zoom: refill
  F.fell('zone', 5, 1, 0.5); F.fell('zone', 17, -2, 3); F.fell('zone', 3000, 1, 1); F.fell('nope', 1, 1, 1);
  forestSteps.push({ op: 'fell', calls: [['zone', 5, 1, 0.5], ['zone', 17, -2, 3], ['zone', 3000, 1, 1], ['nope', 1, 1, 1]], out: srcOut('zone') });
  upd(eye({ p: [7, 30, 0], d: [Math.sin(0.5), -0.1, -Math.cos(0.5)], tanD: 0.6, far: 2000 }));
  F.remove('c3,1s'); F.remove('nope'); forestSteps.push({ op: 'remove', ids: ['c3,1s', 'nope'] });
  upd(eye({ p: [900, 60, 400], d: [1, -0.2, 0.3], tanD: 1.0, far: 2600 }));
  add('zone-scrub', { n: 500, x: [-600, 600], z: [-600, 600], y: [3, 100], s: [0.8, 2.1], kinds: [3] }, false);   // (re-added: keeps its place)
  upd(eye({ p: [900, 60, 400], d: [1, -0.2, 0.3], tanD: 1.0, far: 2600 }));
  upd(eye({ p: [-300, 15, 200], d: [0, 0, 1], tanD: 0, far: 2600 }));     // no cone: the whole ring
  upd(eye({ p: [-300, 15, 260], d: null, tanD: 1.2, far: 300 }));          // no direction; far clip 300: the far set off
  shared.setTier('low'); F.markDirty(); forestSteps.push({ op: 'tier', name: 'low' });
  upd(eye({ p: [-300, 15, 260], d: [0.3, -0.05, 1], tanD: 1.3, far: 600 }));
  shared.setTier('med'); F.markDirty(); forestSteps.push({ op: 'tier', name: 'med' });
  upd(eye({ p: [200, 600, -100], d: [0, -1, 0.2], tanD: 0.9, far: 8000 }));   // a jet's view from 600 m
  upd(eye({ p: [-1000, 400, -1000], d: [1, -0.4, 1], tanD: 0.5, far: 0 }));   // far 0: 1e4
}

// ---------------------------------------------------------------------------------------------- the clutter
const CLUT_ROCK = [[0.31, 0.29, 0.26], [0.42, 0.38, 0.3]];
const tape = [];
function hostSample(x, z) {   // (main.js's rule for the wild lands, on islandH)
  const y = W.islandH(x, z); if (y < 0.35) return null;
  const sy = 2 / Math.hypot(2, W.islandH(x + 2, z) - y, W.islandH(x, z + 2) - y);
  const s = y < 2.5 ? (y > 1.4 ? N.CL.DUNE : N.CL.SAND) : sy < 0.78 || y > 300 ? (y > 470 ? -1 : N.CL.ROCK) : (Math.floor(x / 37) + Math.floor(z / 53)) % 7 === 0 ? N.CL.DIRT : (Math.floor(x / 61) - Math.floor(z / 29)) % 11 === 0 ? N.CL.MUD : N.CL.GRASS;
  if (s < 0) return null;
  return { y, s, rock: x > 0 ? CLUT_ROCK[(Math.floor(z / 40) & 1)] : null };
}
const sample = (x, z) => { const q = hostSample(x, z); tape.push(q ? [x, z, q.y, q.s, q.rock ? CLUT_ROCK.indexOf(q.rock) : -1] : [x, z]); return q; };
const clutterSteps = [];
{
  const shared = N.createNatureShared('med');
  const C = N.createClutter({ scene: new THREE.Scene(), shared, sample });
  const upd = e => {
    const t0 = tape.length;
    C.update(e);
    const sets = {}; for (const t of ['tuft', 'bush', 'rock', 'stone']) { const s = C.sets[t]; sets[t] = { ...setOut(s), Rb64: b64(s.R.array.subarray(0, s.n * 4)) }; }
    clutterSteps.push({ op: 'update', eye: eyeIn(e), out: { tape: [t0, tape.length], cells: C.stats.cells, tris: C.stats.tris, sets } });
  };
  const fwd = [0.2, -0.15, -1];
  upd(eye({ p: [100, 22, 100], d: fwd, tanD: 1.2, far: 2000 }));   // first fill
  upd(eye({ p: [101, 22, 101], d: fwd, tanD: 1.2, far: 2000 }));   // the same cell: nothing
  upd(eye({ p: [106, 22, 101], d: fwd, tanD: 1.2, far: 2000 }));   // the next cell east
  upd(eye({ p: [106, 22, 140], d: fwd, tanD: 1.2, far: 2000 }));   // a few cells south
  upd(eye({ p: [106, 22, 140], d: [-1, -0.1, 0.2], tanD: 1.2, far: 2000 }));   // a turn
  upd(eye({ p: [106, 31, 140], d: [-1, -0.1, 0.2], tanD: 1.2, far: 2000 }));   // climbed past a 4 m step
  upd(eye({ p: [106, 70, 140], d: [-1, -0.6, 0.2], tanD: 1.2, far: 2000 }));   // high: a smaller ring
  upd(eye({ p: [106, 400, 140], d: [-1, -0.6, 0.2], tanD: 1.2, far: 2000 }));  // nothing in reach
  upd(eye({ p: [-80, 18, -60], d: null, tanD: 0, far: 2000 }));                 // no cone: the whole ring
  shared.setTier('low'); C.reset(); clutterSteps.push({ op: 'tier', name: 'low', reset: true });
  upd(eye({ p: [-80, 18, -60], d: [0, -0.2, 1], tanD: 0.8, far: 2000 }));
  shared.setTier('high'); C.markDirty(); clutterSteps.push({ op: 'tier', name: 'high', reset: false });
  upd(eye({ p: [-80, 18, -60], d: [0, -0.2, 1], tanD: 0.8, far: 2000 }));
  for (let k = 1; k <= 2; k++) upd(eye({ p: [-80 + k * 60, 20, -60 + k * 45], d: [1, -0.2, 0.75], tanD: 1.0, far: 2000 }));   // a walk: cells forgotten behind
}

report(writeGolden('models/nature-place.json', { module: 'renderkit/nature.js', seed: SEED, cases: [
  { name: 'forest', input: { seed: SEED, tier: 'high' }, steps: forestSteps, output: null },
  { name: 'clutter', input: { tier: 'med', rocks: CLUT_ROCK }, steps: clutterSteps, output: { tape } },
] }));
