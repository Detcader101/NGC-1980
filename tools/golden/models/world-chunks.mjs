#!/usr/bin/env node
// Golden traces for game/js/world/chunkgen.js buildGeo / buildChunk: one 400 m chunk of the lived-in world as the
// five merged meshes the game draws (near, far, ground near, ground far, detail), the power wires, and the spots the
// ambient life needs (doors, chimneys, moorings, pastures, lights, masts, the buildings' vertex ranges), plus the
// trees (instances with RenderKit nature, cones without). Rust: native/crates/ngc-models-world/src/chunkgen.rs;
// test tests/chunks.rs.
//
//   node tools/golden/models/world-chunks.mjs
//
// A SCRIPT on one fresh generator, replayed by the test in the same order (the lived-in world is generated lazily
// and the query order is part of the result):
//   1. the control zone as life.js builds it at start: zoneItems(islandH), then for each piece buildGeo({ items, every
//      segment of its roads, the discs within its radius + 30 m }, islandH, { lat: 2.5, natTrees, arch })
//      (the game passes main.js's terrainH, islandH plus the landing hards of sim/zone.js; islandH here);
//   2. streamed chunks of the wild lands as the world worker builds them: buildChunk(ci, cj, islandH, { nature,
//      arch }) for a town with its harbour and bridges, a big town, a village with its farm, a farm, a harbour hamlet,
//      a bridge in a wood, a chunk with a radio mast, a chunk inside the zone (woods only), and the village again
//      with the architecture off (?rk=0) and with RenderKit nature off (cone trees).
// Each step records the Geo builds (worldgeo.mjs geoOut), the wires, the dyn lists in full, the tree arrays' hashes
// and the road count after it. NaN in a dyn list is the JS's own (a church has no depth, so its door spot is NaN):
// written as null on purpose.
import { game, writeGolden, report, nanAsNull } from '../lib.mjs';
import { geoOut, arrOut } from './_support/worldgeo.mjs';

const W = await game('world.js');
const N = await game('world/net.js');
const L = await game('world/layout.js');
const C = await game('world/chunkgen.js');
const K = await game('world/kit.js');
const TK = await game('world/townkit.js');
const { rng } = await game('world/rng.js');
const hf = (x, z) => W.islandH(x, z);
const S = N.netState;
if (S.roads.length || S.zone) throw new Error('the net was generated at import');

const out = c => ({
  near: geoOut(c.near), far: geoOut(c.far), gnear: geoOut(c.gnear), gfar: geoOut(c.gfar), detail: geoOut(c.detail),
  wires: arrOut(c.wires), forestTrees: c.forestTrees,
  forest: c.forest ? arrOut(c.forest) : null, kinds: c.kinds ? arrOut(c.kinds) : null, scrub: c.scrub ? arrOut(c.scrub) : null,
  vtrees: c.vtrees ? arrOut(c.vtrees) : null, vkinds: c.vkinds ? arrOut(c.vkinds) : null,
  dyn: { doors: c.dyn.doors.map(nanAsNull), chimneys: c.dyn.chimneys.map(nanAsNull), moorings: c.dyn.moorings.map(nanAsNull), pastures: c.dyn.pastures.map(nanAsNull), lights: c.dyn.lights.map(nanAsNull), masts: c.dyn.masts.map(nanAsNull),
    bld: c.dyn.bld.map(b => ({ k: b.k, t: b.t, p: [b.x, b.y, b.z, b.yaw, b.w, b.d, b.H, b.dz], n: b.n, f: b.f, dd: b.dd })) },
  roads: S.roads.length,
});
const cases = [];

// ---- 1 the control zone at start
const pieces = L.zoneItems(hf);
pieces.forEach((P, k) => {
  const { I, items, roads } = P;
  const rd = new Map(); for (const id of roads) { const R = N.roadById(id); rd.set(R, new Set(Array.from({ length: R.xs.length - 1 }, (_, i) => i))); }
  const discs = []; if (I.id >= 0) for (const [, a] of S.buckets) for (const s of a) if (s.disc && Math.hypot(s.ax - I.x, s.az - I.z) < I.r + 30 && !discs.includes(s)) discs.push(s);
  const c = C.buildGeo({ items, roads: rd, discs, x0: -1e9, z0: -1e9, x1: 1e9, z1: 1e9 }, hf, { lat: 2.5, natTrees: true, arch: true });
  cases.push({ name: `zone/${k}/${I.name || I.id}`, input: { piece: k, id: I.id, items: items.length, roads: roads.length, discs: discs.length }, output: out(c) });
});

// life.js applyRuins / collapse (they live inside createWorldLife), copied line for line: a third of the town's
// buildings destroyed, a third damaged (by key, the first building with a key decides), applied twice (the second time
// nothing collapses again: b.gone)
function collapse(A, a, b) { if (b <= a) return; const x = A[a * 3], y = A[a * 3 + 1], z = A[a * 3 + 2]; for (let i = a; i < b; i++) { A[i * 3] = x; A[i * 3 + 1] = y; A[i * 3 + 2] = z; } }
function applyRuins(e, cond) {
  const g = new K.Geo(); let any = false;
  for (const b of e.dyn.bld) {
    const cd = cond(b.k); if (cd === 'intact') continue; any = true;
    const r = rng((b.it.seed | 0) ^ 0x5eed);
    g.weather(b.y, 1.0, 0.3, 0.08); g.push(b.x, b.y, b.z, b.yaw);
    if (cd === 'destroyed') { if (!b.gone) { collapse(e.near.pos, b.n[0], b.n[1]); collapse(e.far.pos, b.f[0], b.f[1]); if (b.dd) collapse(e.detail.pos, b.dd[0], b.dd[1]); b.gone = true; } TK.ruin(g, r, b.it); }
    else TK.damageOverlay(g, r, b.it);
    g.pop(); g.unweather();
  }
  return any ? g.build() : null;
}
function ruins(c, name) {
  const conds = new Map(); c.dyn.bld.forEach((b, k) => { if (!conds.has(b.k)) conds.set(b.k, ['destroyed', 'damaged', 'intact'][k % 3]); });
  const cond = k => conds.get(k);
  const first = applyRuins(c, cond), second = applyRuins(c, cond);
  return { name, input: { rule: 'k % 3: destroyed, damaged, intact' }, output: { ruins: geoOut(first), again: geoOut(second), near: arrOut(c.near.pos), far: arrOut(c.far.pos), detail: arrOut(c.detail.pos) } };
}

// ---- 2 streamed chunks
const CHUNKS = [
  [9, -11, { nature: true, arch: true }, 'town, harbour, bridges'],
  [-13, 5, { nature: true, arch: true }, 'big town'],
  [-7, 13, { nature: true, arch: true }, 'village and farm'],
  [-10, -13, { nature: true, arch: true }, 'farm'],
  [10, -6, { nature: true, arch: true }, 'harbour hamlet'],
  [10, -11, { nature: true, arch: true }, 'bridge in a wood'],
  [0, 0, { nature: true, arch: true }, 'inside the zone'],
  [-7, 13, { nature: true, arch: false }, 'village, classic'],
  [-7, 13, { nature: false, arch: true }, 'village, cone trees'],
  [10, -11, { nature: false, arch: true }, 'a wood, cone trees'],
];
// a chunk with a radio mast (the first mast cell round the zone, in scan order)
scan: for (let j = -6; j <= 6; j++) for (let i = -6; i <= 6; i++) { const m = L.mastOf(i, j); if (m) { CHUNKS.splice(6, 0, [Math.floor(m.x / C.CHUNK), Math.floor(m.z / C.CHUNK), { nature: true, arch: true }, 'radio mast']); break scan; } }
for (const [ci, cj, opts, what] of CHUNKS) {
  const content = C.chunkContent(ci, cj, hf);
  const c = C.buildGeo(content, hf, opts);
  cases.push({ name: `chunk/${ci},${cj}/${opts.arch ? 'arch' : 'classic'}${opts.nature ? '' : '/cones'}`, input: { ci, cj, ...opts, what, items: content.items.length, roads: content.roads.size, discs: content.discs.length, forest: content.forest.length / 4 }, output: out(c) });
  if (ci === 9 && cj === -11) cases.push(ruins(c, `ruins/${ci},${cj}`));
}

report(writeGolden('models/world-chunks.json', { module: 'world/chunkgen.js buildGeo', cases }));
