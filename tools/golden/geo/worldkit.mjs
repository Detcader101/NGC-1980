#!/usr/bin/env node
// Golden traces for game/js/world/kit.js (the lived-in world's geometry builder) and renderkit/surfclass.js.
// Each case is a script of Geo operations run on a fresh Geo; the output is the raw arrays (p, c, sc, ao: SHA-256 of
// their Float64 / Int32 bytes and all bytes in base64) and build()'s typed arrays (pos, nrm, col, srf). Colours travel
// as specs: ['col', hex, k] | ['shade', spec, k] | ['mixc', a, b, t] | ['surf', spec, cls | name].
// `exact: true` scripts use no rotation and no weathering (no transcendental in the positions); colours always come
// through col()'s pow, so the colour arrays are compared at Tol::DEFAULT. Rust side: src/worldkit.rs, tests/worldkit.rs.
//   node tools/golden/geo/worldkit.mjs
import { game, sampler, writeGolden, report, sha256, leBytes } from '../lib.mjs';

const K = await game('world/kit.js');
const SEED = 19800174, r = sampler(SEED);
const PI = Math.PI;

const spec = s => {
  switch (s[0]) {
    case 'col': return K.col(s[1], s[2]);
    case 'shade': return K.shade(spec(s[1]), s[2]);
    case 'mixc': return K.mixc(spec(s[1]), spec(s[2]), s[3]);
    case 'surf': return K.surf(spec(s[1]), s[2]);
    default: throw new Error(`colour spec ${s[0]}`);
  }
};
const opt = s => (s == null ? undefined : spec(s));
function run(ops) {
  const g = new K.Geo();
  for (const [name, ...a] of ops) {
    switch (name) {
      case 'push': g.push(...a); break;
      case 'pop': g.pop(); break;
      case 'box': g.box(a[0], a[1], a[2], a[3], a[4], a[5], spec(a[6]), a[7], opt(a[8])); break;
      case 'tri': g.tri(a[0], a[1], a[2], spec(a[3])); break;
      case 'quad': g.quad(a[0], a[1], a[2], a[3], spec(a[4])); break;
      case 'quadW': g.quadW(a[0], a[1], a[2], a[3], spec(a[4])); break;
      case 'faceW': g.faceW(a[0], a[1], a[2], a[3], spec(a[4]), a[5], a[6], a[7]); break;
      case 'upW': g.upW(a[0], a[1], a[2], a[3], spec(a[4])); break;
      case 'gable': g.gable(a[0], a[1], a[2], a[3], a[4], a[5], spec(a[6]), opt(a[7]), a[8]); break;
      case 'hip': g.hip(a[0], a[1], a[2], a[3], a[4], a[5], spec(a[6]), a[7]); break;
      case 'pyramid': g.pyramid(a[0], a[1], a[2], a[3], a[4], a[5], spec(a[6])); break;
      case 'cyl': g.cyl(a[0], a[1], a[2], a[3], a[4], a[5], spec(a[6]), a[7], a[8], opt(a[9])); break;
      case 'cylX': g.cylX(a[0], a[1], a[2], a[3], a[4], a[5], spec(a[6]), opt(a[7])); break;
      case 'blob': g.blob(a[0], a[1], a[2], a[3], a[4], a[5], spec(a[6]), opt(a[7])); break;
      case 'strut': g.strut(a[0], a[1], a[2], spec(a[3])); break;
      case 'weather': g.weather(...a); break;
      case 'unweather': g.unweather(); break;
      case 'weatherAll': g.weatherAll(...a); break;
      case 'aoOn': g.aoOn(a[0]); break;
      default: throw new Error(`op ${name}`);
    }
  }
  return g;
}
const enc = (T, arr) => { const t = T.from(arr); return { sha: sha256(leBytes(t)), b64: Buffer.from(leBytes(t)).toString('base64'), n: t.length }; };
const encT = t => ({ sha: sha256(leBytes(t)), b64: Buffer.from(leBytes(t)).toString('base64'), n: t.length });

const cases = [];
function add(name, ops, exact) {
  const g = run(ops), b = g.build();
  cases.push({
    name, input: { ops, exact },
    output: {
      count: g.count, tris: g.tris, stack: g.stack.length, m: g.m,
      p: enc(Float64Array, g.p), c: enc(Float64Array, g.c), sc: enc(Int32Array, g.sc), ao: enc(Float64Array, g.ao),
      pos: encT(b.pos), nrm: encT(b.nrm), col: encT(b.col), srf: encT(b.srf), btris: b.tris,
    },
  });
}

// palette colours (models.js PAL hexes, some with a class, some without), shades and mixes
const PALS = [0xe9e5da, 0x9a523e, 0x4b515b, 0xa3553b, 0x6b5038, 0x7c8186, 0x9a958a, 0x3e3f42, 0x55753a, 0x123456, 0xffffff, 0x000000, 0x2b3846];
const cs = () => { const k = r(); const h = r.pick(PALS); return k < 0.6 ? ['col', h, 1] : k < 0.75 ? ['col', h, r.range(0.5, 1.5)] : k < 0.85 ? ['shade', ['col', h, 1], r.range(0.4, 1.2)]
  : k < 0.95 ? ['mixc', ['col', h, 1], ['col', r.pick(PALS), 1], r()] : ['surf', ['col', h, 1], r() < 0.5 ? 'TILE' : 9]; };
const P3 = (s = 3) => [r.range(-s, s), r.range(-s, s), r.range(-s, s)];

// ---- colours alone: col / shade / mixc / surf through one triangle each
{
  const ops = [];
  for (const h of PALS) for (const k of [1, 0.5, 1.3]) ops.push(['tri', [0, 0, 0], [1, 0, 0], [0, 1, 0], ['col', h, k]]);
  ops.push(['tri', [0, 0, 0], [1, 0, 0], [0, 1, 0], ['surf', ['col', 0x123456, 1], 'GLASS']]);
  for (let i = 0; i < 20; i++) ops.push(['tri', [0, 0, 0], [1, 0, 0], [0, 1, 0], cs()]);
  add('colours', ops, true);
}

// ---- the box family without rotation (exact positions)
{
  const ops = [['aoOn', 0.3]];
  for (let skip = 0; skip < 64; skip += 5) ops.push(['box', r.range(-5, 5), r.range(0, 2), r.range(-5, 5), r.range(0.2, 3), r.pick([0.3, 0.6, 1, 1.6, 3]), r.range(0.2, 3), cs(), skip, r() < 0.3 ? cs() : null]);
  ops.push(['push', 2, 0.5, -1, 0, 0, 0, 1], ['box', 0, 0, 0, 1, 1, 1, cs(), 1, null], ['aoOn', 0], ['box', 1, 0, 1, 2, 0.4, 2, cs(), 0, null], ['aoOn', 0.55], ['box', -1, 0, 0, 0.5, 1.2, 0.5, cs(), 1, null], ['pop']);
  ops.push(['push', 0, 0, 0, 0, 0, 0, 1.75], ['box', 0, 0, 0, 1, 1, 1, cs(), 1, null], ['pop']);
  ops.push(['gable', 0, 3, 0, 6, 4, 2.2, cs(), cs(), 0.35], ['gable', 4, 2, 1, 3, 3, 1.5, cs(), null, 0.2], ['gable', -4, 2, 1, 3, 1, 1.5, cs(), cs(), 0]);
  ops.push(['hip', 0, 3, 0, 6, 4, 2, cs(), 0.35], ['hip', 2, 3, 0, 3, 5, 2, cs(), 0.1]);
  ops.push(['pyramid', 1, 2, 3, 2, 2, 4, cs()]);
  ops.push(['quad', [0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0], cs()], ['quadW', P3(), P3(), P3(), P3(), cs()]);
  for (let i = 0; i < 6; i++) ops.push(['faceW', P3(), P3(), P3(), P3(), cs(), ...[[0, 1, 0], [1, 0, 0], [0, 0, -1]][i % 3]]);
  ops.push(['upW', P3(), P3(), P3(), P3(), cs()]);
  add('boxes-roofs', ops, true);
}

// ---- rotated frames, cylinders, blobs, struts (sines and cosines)
{
  const ops = [];
  ops.push(['push', 3, 0, -2, 0.7, 0, 0, 1], ['box', 0, 0, 0, 2, 1, 1, cs(), 1, null], ['gable', 0, 1, 0, 2, 1, 0.8, cs(), cs(), 0.35]);
  ops.push(['push', 0.5, 1, 0, -0.3, 0.2, 0.1, 0.8], ['box', 0, 0, 0, 1, 1, 1, cs(), 0, null], ['pop'], ['pop']);
  ops.push(['cyl', 0, 0, 0, 1, 3, 8, cs(), 2, 1, null], ['cyl', 3, 0, 0, 0.5, 2, 12, cs(), 3, 0.2, cs()], ['cyl', -3, 0, 0, 0.5, 2, 5, cs(), 1, 0, null], ['cyl', 0, 0, 3, 0.4, 1, 6, cs(), 0, 0.4, null]);
  ops.push(['cylX', 0, 1, 0, 0.6, 3, 10, cs(), cs()], ['cylX', 2, 1, 2, 0.3, 1, 6, cs(), null]);
  ops.push(['blob', 0, 4, 0, 1.5, 1.2, 1.4, cs(), cs()], ['blob', 3.3, 2, -1, 0.8, 0.6, 0.9, cs(), null]);
  ops.push(['strut', [0, 0, 0], [1, 3, 0.5], 0.1, cs()], ['strut', [1, 0, 1], [1, 0, 1.00001], 0.1, cs()], ['strut', [0, 0, 0], [0, 4, 0], 0.08, cs()], ['strut', [-1, 2, 0], [2, 0, -3], 0.12, cs()]);
  ops.push(['push', 10, 0, 10, PI / 2, 0, 0, 1], ['strut', [0, 0, 0], [3, 1, 0], 0.05, cs()], ['blob', 0, 2, 0, 1, 1, 1, cs(), null], ['pop']);
  add('rotated', ops, false);
}

// ---- weathering: weather() on for some parts, weatherAll over everything
{
  const ops = [['weather', 0, 1.0, 0.32, 0.07]];
  for (let i = 0; i < 8; i++) ops.push(['box', r.range(-5, 5), r.range(-0.5, 2), r.range(-5, 5), r.range(0.2, 3), r.range(0.3, 3), r.range(0.2, 3), cs(), 1, null]);
  ops.push(['weather', 1, 0.5, 0.5, 0], ['box', 0, -7, 0, 1, 10, 1, cs(), 0, null], ['unweather'], ['box', 0, 0, 3, 1, 1, 1, cs(), 1, null]);
  ops.push(['weather', 0, 2, 0.3, 0.1], ['gable', 0, 3, 0, 6, 4, 2.2, cs(), cs(), 0.35], ['unweather']);
  add('weather', ops, false);
  const ops2 = [];
  for (let i = 0; i < 10; i++) ops2.push(['box', r.range(-5, 5), r.range(-0.5, 2), r.range(-5, 5), r.range(0.2, 3), r.range(0.3, 3), r.range(0.2, 3), cs(), 1, null]);
  ops2.push(['weatherAll', 0, 1.0, 0.3, 0.06], ['weatherAll', 0.5, 2, 0.2, 0]);
  add('weatherAll', ops2, false);
}

report(writeGolden('geo/worldkit.json', { module: 'game/js/world/kit.js', seed: SEED, cases }));
