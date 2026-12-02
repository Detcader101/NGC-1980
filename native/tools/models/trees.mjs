#!/usr/bin/env node
// trees.mjs: trees and bushes of photographed cards (look work, docs/ngc1980/native-briefs/app-flora2.md). For each
// species of SPECIES it renders, with our own rasteriser (raster.mjs), clusters of a CC0 scan's real leaves and twigs
// (Poly Haven, fetched by fetch.mjs into src/) into an atlas of cards with their own cut-out and normals, builds the
// tree the program draws (a trunk and limbs, and a crown of those cards that turn to the eye), and renders the
// whole tree from the side and from above for its far level. Writes into native/app/ngc-app/assets/flora/:
//   tree_<sp>_c.webp   the atlas's colour (1024 x 1024: 4 x 4 tiles of 256), linear, the leaves at a mean luminance of 0.5
//   tree_<sp>_a.webp   its cut-out (grey)
//   tree_<sp>_n.webp   its normals' x | y side by side (grey, 2048 x 1024; z rebuilt), in each tile's own frame
//   tree_<sp>.tree     the levels (format below)
// Grey planes, because the WebP encoder halves the chroma's resolution (as pack.mjs).
//   CHROME_PATH=... node native/tools/models/trees.mjs [species ...] [--preview <dir>]
//
// Tiles: 0..11 foliage clusters, 12 / 13 the whole tree from two sides (at right angles), 14 from above, 15 bark.
//
// .tree (little-endian): "NGCT", u32 version 1, u32 levels; per level u32 vertices n, u32 indices m, f32 position[3n],
// f32 normal[3n], f32 colour[4n], f32 uv[2n], f32 uv_b[2n], u32 index[m]. The attributes are what nature.wgsl reads:
// colour.a the kind of vertex (0 bark, 2 a card that turns to the eye: colour.g / .b its corner's offset from its
// pivot (m), so position - (g, b, 0) is the pivot; 3 a fixed card of the far level), colour.r a shade; uv the atlas
// (bark: metres round and along, the shader wraps them in tile 15); uv_b (height above the root, 1 for foliage).
import fs from 'node:fs';
import path from 'node:path';
import { HERE, primitives, bounds } from './gltf.mjs';
import { openCodec } from './chrome.mjs';
import { render, dilate, frame, sampler, norm, sub, dot, add, mulv, cross } from './raster.mjs';

const OUT = path.resolve(HERE, '..', '..', 'app', 'ngc-app', 'assets', 'flora');
const TILE = 256, GRID = 4, ATLAS = TILE * GRID;
const Q = +(process.env.Q || 0.9);

// ------------------------------------------------------------------------------------------------- the species
// scan: the Poly Haven asset the foliage is rendered from; leaf / twig / bark: its materials by name; R: a cluster's
// radius (m, the scan's own metres); tilt: the cluster views' angles below the horizontal (one per tile, cycled)
export const SPECIES = {
  broad: { scan: 'island_tree_02', leaf: /leaves/, twig: /branches/, bark: /^island_tree_02$/, R: 0.6, tilt: [12, -18, 30, 0] },
  pine: { scan: 'pine_sapling_small', leaf: /twig/, twig: null, bark: /bark/, R: 0.4, layers: 3, tilt: [25, 10, 40, 15] },
  scrub: { scan: 'searsia_lucida', leaf: /leaves/, twig: /twigs/, bark: /^searsia_lucida$/, R: 0.32, tilt: [15, -10, 35, 5] },
  // the grass tufts round the camera (clutter.rs): each of the scan's tufts from two sides
  grass: { scan: 'grass_medium_01', leaf: /grass/, twig: null, bark: /^$/, grass: true },
};

// a deterministic stream (mulberry32)
function rng(seed) {
  let a = seed >>> 0;
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}

// the scan's parts: its primitives by role, each with its sampler
async function loadScan(codec, sp) {
  const S = SPECIES[sp];
  const { g, prims } = primitives(S.scan);
  const cache = new Map();
  const img = async rel => { if (!cache.has(rel)) cache.set(rel, await codec.decode(`${S.scan}/${rel}`)); return cache.get(rel); };
  const parts = { leaf: [], twig: [], bark: [] };
  for (const p of prims) {
    const m = g.materials[p.material], name = m.name || '';
    const role = S.leaf.test(name) ? 'leaf' : S.twig && S.twig.test(name) ? 'twig' : S.bark.test(name) ? 'bark' : null;
    if (!role) continue;
    const bt = m.pbrMetallicRoughness.baseColorTexture, uri = g.images[g.textures[bt.index].source].uri;
    const xf = bt.extensions && bt.extensions.KHR_texture_transform;
    // the cut-out: the part's own alpha map (fetch.mjs), else the asset's, for a material that is cut out or blended
    let alpha = null;
    if (m.alphaMode === 'MASK' || m.alphaMode === 'BLEND') {
      const own = uri.replace(/_diff_1k\.jpg$/, '_alpha_1k.png'), asset = `textures/${S.scan}_alpha_1k.png`;
      for (const rel of [own, asset]) if (fs.existsSync(path.join(HERE, 'src', S.scan, rel))) { alpha = await img(rel); break; }
      if (!alpha) throw new Error(`${S.scan}: ${name} has no alpha map (fetch.mjs)`);
    }
    const tex = await img(uri);
    // the part's colour to a level of its own: leaves 0.5, twigs and bark LEVEL_TWIG (by the texture's mean under its cut-out)
    const k = (role === 'leaf' ? 0.5 : LEVEL_TWIG) / texMean(tex, alpha);
    parts[role].push({ ...p, name, k, sample: sampler(tex, alpha, xf ? { scale: xf.scale || [1, 1], offset: xf.offset || [0, 0] } : null), tex: uri });
  }
  return parts;
}

// a texture's mean linear luminance under its cut-out
const LEVEL_TWIG = 0.3;
function texMean(t, a) {
  const L = v => { v /= 255; return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); };
  let s = 0, w = 0;
  for (let y = 0; y < t.h; y += 2) for (let x = 0; x < t.w; x += 2) {
    const k = (y * t.w + x) * 4;
    if (a && a.d[(Math.min(a.h - 1, Math.floor(y * a.h / t.h)) * a.w + Math.min(a.w - 1, Math.floor(x * a.w / t.w))) * 4] < 128) continue;
    s += lum(L(t.d[k]), L(t.d[k + 1]), L(t.d[k + 2])); w++;
  }
  return s / Math.max(w, 1);
}

// the triangles of a part as groups of connected vertices (a leaf, a sprig): union-find over the index buffer
function components(p) {
  const n = p.pos.length / 3, parent = new Int32Array(n).map((_, i) => i);
  const find = i => { while (parent[i] !== i) { parent[i] = parent[parent[i]]; i = parent[i]; } return i; };
  for (let t = 0; t < p.idx.length; t += 3) {
    const a = find(p.idx[t]), b = find(p.idx[t + 1]), c = find(p.idx[t + 2]);
    parent[b] = a; parent[find(c)] = a;
  }
  const by = new Map();
  for (let t = 0; t < p.idx.length / 3; t++) {
    const r = find(p.idx[t * 3]);
    if (!by.has(r)) by.set(r, { tris: [], c: [0, 0, 0], k: 0 });
    const e = by.get(r); e.tris.push(t);
    for (let j = 0; j < 3; j++) { const i = p.idx[t * 3 + j]; e.c[0] += p.pos[i * 3]; e.c[1] += p.pos[i * 3 + 1]; e.c[2] += p.pos[i * 3 + 2]; e.k++; }
  }
  return [...by.values()].map(e => {
    const c = e.c.map(v => v / e.k);
    // (its reach from its centre: a leaf is taken only when the whole of it is inside the tile)
    let rad = 0;
    for (const t of e.tris) for (let j = 0; j < 3; j++) { const i = p.idx[t * 3 + j]; rad = Math.max(rad, Math.hypot(p.pos[i * 3] - c[0], p.pos[i * 3 + 1] - c[1], p.pos[i * 3 + 2] - c[2])); }
    return { tris: e.tris, c, rad };
  });
}

// the foliage of a scan: every leaf (component) with its centre; the twigs' triangles with theirs
function foliage(parts) {
  const leaves = [];
  for (const p of parts.leaf) for (const c of components(p)) leaves.push({ part: p, ...c });
  const twigs = [];
  for (const p of parts.twig) for (let t = 0; t < p.idx.length / 3; t++) {
    const c = [0, 0, 0];
    for (let j = 0; j < 3; j++) { const i = p.idx[t * 3 + j]; for (let a = 0; a < 3; a++) c[a] += p.pos[i * 3 + a] / 3; }
    twigs.push({ part: p, t, c });
  }
  const all = []; for (const l of leaves) all.push(...l.c);
  const b = bounds(all);
  return { leaves, twigs, lo: b.lo, hi: b.hi, centre: b.lo.map((v, i) => (v + b.hi[i]) / 2) };
}

// one cluster tile: the leaves and twigs within R of `c`, seen along F
function clusterTile(fol, c, F, R, layers = 1) {
  if (layers > 1) {
    // a sparse scan made denser: the same cluster seen from `layers` directions round the upright, each laid under
    // the ones before where they left the tile empty (the pine sapling's sprigs cover a tenth of a tile)
    const out = clusterTile(fol, c, F, R);
    for (let k = 1; k < layers; k++) {
      const a = (k * 2 * PI) / layers + 0.4, ca = Math.cos(a), sa = Math.sin(a);
      const t = clusterTile(fol, c, norm([F[0] * ca - F[2] * sa, F[1], F[0] * sa + F[2] * ca]), R);
      for (let i = 0; i < TILE * TILE; i++) {
        if (out.a[i] >= 0.999 || t.a[i] <= 0) continue;
        const w = Math.min(t.a[i], 1 - out.a[i]), keep = out.a[i];
        for (let ch = 0; ch < 3; ch++) out.rgb[i * 3 + ch] = (out.rgb[i * 3 + ch] * keep + t.rgb[i * 3 + ch] * 0.85 * w) / (keep + w);
        for (let ch = 0; ch < 2; ch++) out.n[i * 2 + ch] = (out.n[i * 2 + ch] * keep + t.n[i * 2 + ch] * w) / (keep + w);
        out.a[i] = keep + w;
      }
    }
    return out;
  }
  const sel = new Map();
  const want = (part, t) => { if (!sel.has(part)) sel.set(part, []); sel.get(part).push(t); };
  // (whole leaves and twigs only, all of each inside 1.25 R: a twig's long triangle cut by the tile's edge showed as a
  // straight edge in a crown)
  for (const l of fol.leaves) {
    const d = Math.hypot(l.c[0] - c[0], l.c[1] - c[1], l.c[2] - c[2]);
    if (d < R && d + l.rad < R * 1.25) for (const t of l.tris) want(l.part, t);
  }
  for (const w of fol.twigs) {
    if (Math.hypot(w.c[0] - c[0], w.c[1] - c[1], w.c[2] - c[2]) > R) continue;
    let inside = true;
    for (let j = 0; j < 3; j++) { const i = w.part.idx[w.t * 3 + j]; if (Math.hypot(w.part.pos[i * 3] - c[0], w.part.pos[i * 3 + 1] - c[1], w.part.pos[i * 3 + 2] - c[2]) > R * 1.25) inside = false; }
    if (inside) want(w.part, w.t);
  }
  const parts = [...sel.entries()].map(([p, tris]) => ({ ...p, tris, shade: shadeBy(p, c, F, R) }));
  // (a leaf is taken whole when its centre is within R: the tile reaches 1.3 R, so that none is cut by the tile's edge,
  // which showed as a straight edge in a crown)
  return render(parts, { c, F, half: R * 1.3 }, TILE, 3);
}
// leaves in front of the cluster's centre lit, those behind it in its shade
function shadeBy(p, c, F, R) {
  return (w0, w1, w2, i0, i1, i2, z) => p.k * (0.5 + 0.5 * Math.max(0, Math.min(1, (R - z) / (2 * R))));
}

// the tiles' centres: leaves on the outside of the crown, spread by farthest-point sampling
function clusterCentres(fol, n, R, seed) {
  const r = rng(seed), C = fol.centre, H = fol.hi.map((v, i) => (v - fol.lo[i]) / 2);
  const outer = fol.leaves.filter(l => Math.hypot((l.c[0] - C[0]) / H[0], (l.c[1] - C[1]) / H[1], (l.c[2] - C[2]) / H[2]) > 0.55);
  let pool = outer.length > n * 4 ? outer : fol.leaves;
  // the densest places: of 600 leaves at random, the 40 % with the most leaves within R
  const cand = Array.from({ length: Math.min(600, pool.length) }, () => pool[Math.floor(r() * pool.length)]);
  for (const c of cand) { c.dens = 0; for (const l of fol.leaves) if (Math.abs(l.c[0] - c.c[0]) < R && Math.abs(l.c[1] - c.c[1]) < R && Math.abs(l.c[2] - c.c[2]) < R) c.dens++; }
  cand.sort((a, b) => b.dens - a.dens);
  pool = cand.slice(0, Math.max(n * 3, Math.floor(cand.length * 0.4)));
  const out = [pool[Math.floor(r() * pool.length)].c];
  const step = 1;
  while (out.length < n) {
    let best = null, bd = -1;
    for (let i = Math.floor(r() * step); i < pool.length; i += step) {
      const d = Math.min(...out.map(o => Math.hypot(o[0] - pool[i].c[0], o[1] - pool[i].c[1], o[2] - pool[i].c[2])));
      if (d > bd) { bd = d; best = pool[i].c; }
    }
    out.push(best);
  }
  return out;
}

// ------------------------------------------------------------------------------------------------- the atlas
function blit(atlas, tile, slot) {
  const tx = (slot % GRID) * TILE, ty = Math.floor(slot / GRID) * TILE;
  for (let y = 0; y < TILE; y++) for (let x = 0; x < TILE; x++) {
    const s = y * TILE + x, d = (ty + y) * ATLAS + tx + x;
    atlas.rgb.set(tile.rgb.subarray(s * 3, s * 3 + 3), d * 3); atlas.a[d] = tile.a[s];
    atlas.n[d * 2] = tile.n[s * 2]; atlas.n[d * 2 + 1] = tile.n[s * 2 + 1];
  }
}
const lum = (r, g, b) => 0.2126 * r + 0.7152 * g + 0.0722 * b;

// ------------------------------------------------------------------------------------------------- the tree
// A tree is built in the JS's unit (natureplace scales it: an oak ~5 m tall, a pine ~5.6 m, the scrub ~1 m at scale 1)
// as limbs (tapered cylinders of bark) and cards (a pivot, a half-size, a tile, a roll, a shade, the crown's normal).
const PI = Math.PI;
const lerp = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
// a point of the crown's shell: azimuth, elevation, reach (1 = on the ellipsoid)
const shell = (C, A, az, el, k) => [C[0] + Math.cos(az) * Math.cos(el) * A[0] * k, C[1] + Math.sin(el) * A[1] * k, C[2] + Math.sin(az) * Math.cos(el) * A[2] * k];
// a random point in the unit ball
const inBall = r => { for (;;) { const p = [r() * 2 - 1, r() * 2 - 1, r() * 2 - 1]; if (dot(p, p) <= 1) return p; } };

// the cards round a branch's end: n of them within `spread` of it
function tuft(T, r, e, n, spread, h) {
  for (let i = 0; i < n; i++) {
    const q = inBall(r);
    T.cards.push({ p: add(e, mulv(q, spread)), h: h * (0.85 + r() * 0.3) });
  }
}

// a limb from a to b bowed by `lift` metres upwards at its middle, as two pieces
function bowed(T, a, b, r0, r1, lift, lv) {
  const m = add(lerp(a, b, 0.5), [0, lift, 0]), rm = (r0 + r1) / 2;
  T.limbs.push({ a, b: m, r0, r1: rm, lv }, { a: m, b, r0: rm, r1, lv });
  return m;
}

// The oak (the zone's BROAD): a short trunk forking at 1.6 m into six limbs that rise and spread to the crown's
// shell, each with two branches, some hanging; foliage at every branch end and over the top. The crown a little
// broader and lower than the JS's (centre 3.4 m, radii 2.05 / 1.7 / 1.95: on a long bare trunk that read as a
// lollipop in the first render): centre 3.25 m, radii 2.35 / 1.75 / 2.25.
function broadTree(r) {
  const C = [0, 3.25, 0], A = [2.35, 1.75, 2.25], T = { C, A, limbs: [], cards: [] };
  const fork = [0.04, 1.6, -0.02];
  T.limbs.push({ a: [0, -0.4, 0], b: [0.03, 0.7, 0.01], r0: 0.28, r1: 0.23, lv: 2 }, { a: [0.03, 0.7, 0.01], b: fork, r0: 0.23, r1: 0.19, lv: 2 });
  const nL = 6, ends = [];
  for (let i = 0; i < nL; i++) {
    const az = (i / nL) * 2 * PI + (r() - 0.5) * 0.6, el = (-2 + r() * 38) * PI / 180;
    const E = shell(C, A, az, el, 0.8 + r() * 0.14);
    const S = add(fork, [(r() - 0.5) * 0.12, -r() * 0.35, (r() - 0.5) * 0.12]);
    const M = bowed(T, S, E, 0.13, 0.05, 0.2 + r() * 0.2, 1);
    ends.push(E);
    for (const side of [-1, 1]) {
      const E2 = shell(C, A, az + side * (0.3 + r() * 0.4), el + (r() - 0.6) * 0.9, 0.86 + r() * 0.14);
      const S2 = lerp(M, E, 0.1 + r() * 0.5);
      T.limbs.push({ a: S2, b: E2, r0: 0.05, r1: 0.022, lv: 0 });
      ends.push(E2);
    }
  }
  for (let i = 0; i < 4; i++) ends.push(shell(C, A, r() * 2 * PI, (55 + r() * 30) * PI / 180, 0.8 + r() * 0.1));
  for (const e of ends) tuft(T, r, e, 2 + (r() < 0.5 ? 1 : 0), 0.38, 0.8);
  for (let i = 0; i < 6; i++) T.cards.push({ p: add(C, [A[0] * 0.45 * (r() * 2 - 1), A[1] * 0.35 * (r() * 2 - 1), A[2] * 0.45 * (r() * 2 - 1)]), h: 0.8 });
  return T;
}

// The maritime pine (PINE): a tall, slightly leaning trunk, limbs from its upper third to an umbrella crown (the
// JS's: centre 4.6 m, radii 1.55 / 1.0 / 1.45, flat-topped), foliage at the branch ends and over the dome.
function pineTree(r) {
  // (the JS's crown, 1.55 / 1.0 / 1.45, broadened: in the first render it was a small tuft on a long pole)
  const C = [0.18, 4.65, 0.04], A = [2.2, 1.05, 2.1], T = { C, A, limbs: [], cards: [] };
  const P = [[0, -0.4, 0], [0.06, 1.3, 0], [0.12, 2.5, 0.02], [0.18, 3.6, 0.04], [0.21, 4.3, 0.05]], Rr = [0.2, 0.17, 0.14, 0.11, 0.08];
  for (let i = 0; i < P.length - 1; i++) T.limbs.push({ a: P[i], b: P[i + 1], r0: Rr[i], r1: Rr[i + 1], lv: 2 });
  const ends = [];
  for (let i = 0; i < 5; i++) {
    const az = (i / 5) * 2 * PI + (r() - 0.5) * 0.8, y = 3.1 + r() * 1.1;
    const S = lerp(P[2], P[4], (y - 2.5) / 1.8);
    const E = shell(C, A, az, (-15 + r() * 30) * PI / 180, 0.62 + r() * 0.15);
    const M = bowed(T, S, E, 0.075, 0.035, 0.12, 1);
    ends.push(E);
    for (const side of [-1, 1]) {
      const E2 = shell(C, A, az + side * (0.4 + r() * 0.4), (-5 + r() * 35) * PI / 180, 0.8 + r() * 0.12);
      T.limbs.push({ a: lerp(M, E, 0.2 + r() * 0.5), b: E2, r0: 0.035, r1: 0.016, lv: 0 });
      ends.push(E2);
    }
  }
  for (let i = 0; i < 9; i++) ends.push(shell(C, A, r() * 2 * PI, (25 + r() * 55) * PI / 180, 0.72 + r() * 0.12));
  for (const e of ends) tuft(T, r, e, 3, 0.36, 0.74);
  for (let i = 0; i < 4; i++) T.cards.push({ p: add(C, [A[0] * 0.4 * (r() * 2 - 1), A[1] * 0.25 * (r() * 2 - 1), A[2] * 0.4 * (r() * 2 - 1)]), h: 0.62 });
  return T;
}

// The scrub (SCRUB, the maquis): a few short stems under a dome of foliage (the JS's crown: centre 0.42 m, radii
// 0.95 / 0.55 / 0.9).
function scrubTree(r) {
  const C = [0, 0.42, 0], A = [0.95, 0.55, 0.9], T = { C, A, limbs: [], cards: [] };
  for (let i = 0; i < 3; i++) {
    const az = (i / 3) * 2 * PI + r();
    T.limbs.push({ a: [0, -0.1, 0], b: [Math.cos(az) * 0.35, 0.45, Math.sin(az) * 0.35], r0: 0.035, r1: 0.015, lv: 1 });
  }
  const n = 16, ga = PI * (3 - Math.sqrt(5));
  for (let i = 0; i < n; i++) {
    const y = 1 - (i + 0.5) / n * 1.5, el = Math.asin(Math.max(-1, Math.min(1, y)));
    T.cards.push({ p: shell(C, A, i * ga + r() * 0.5, el, 0.62 + r() * 0.15), h: 0.44 * (0.9 + r() * 0.2) });
  }
  for (let i = 0; i < 3; i++) T.cards.push({ p: add(C, [A[0] * 0.3 * (r() * 2 - 1), A[1] * 0.2 * r(), A[2] * 0.3 * (r() * 2 - 1)]), h: 0.42 });
  return T;
}

const BUILD = { broad: broadTree, pine: pineTree, scrub: scrubTree };

// each card's tile, roll, shade and the crown's normal at it
function dress(T, r) {
  for (const c of T.cards) {
    const q = [(c.p[0] - T.C[0]) / T.A[0], (c.p[1] - T.C[1]) / T.A[1], (c.p[2] - T.C[2]) / T.A[2]], d = Math.min(1.1, Math.hypot(...q));
    // (a tile shows its cluster within 1.3 R: the card is that much larger than the cluster)
    c.h *= 1.3 / 1.08;
    c.tile = Math.floor(r() * 12);
    c.roll = (r() - 0.5) * 0.7;
    // inside the crown darker, its underside darker
    c.shade = (0.5 + 0.5 * Math.min(1, d)) * (0.82 + 0.18 * Math.max(0, Math.min(1, 0.5 + q[1])));
    c.cn = norm(add(norm(q), [0, 0.25, 0]));
  }
  return T;
}

// the mid level: the cards merged into k groups (k-means on their pivots), each a larger card
function merged(T, k, r) {
  let cs = T.cards.slice(0, k).map(c => c.p.slice());
  const pick = [...T.cards].sort(() => r() - 0.5);
  cs = pick.slice(0, k).map(c => c.p.slice());
  let groups;
  for (let it = 0; it < 12; it++) {
    groups = cs.map(() => []);
    for (const c of T.cards) {
      let b = 0, bd = Infinity;
      cs.forEach((m, i) => { const d = Math.hypot(...sub(c.p, m)); if (d < bd) { bd = d; b = i; } });
      groups[b].push(c);
    }
    cs = groups.map((g, i) => (g.length ? mulv(g.reduce((s, c) => add(s, c.p), [0, 0, 0]), 1 / g.length) : cs[i]));
  }
  const cards = groups.filter(g => g.length).map(g => {
    const p = mulv(g.reduce((s, c) => add(s, c.p), [0, 0, 0]), 1 / g.length);
    const spread = Math.sqrt(g.reduce((s, c) => s + dot(sub(c.p, p), sub(c.p, p)), 0) / g.length);
    const h = Math.max(...g.map(c => c.h)) * 0.75 + spread * 0.9;
    return { p, h, tile: g[0].tile, roll: g[0].roll, shade: g.reduce((s, c) => s + c.shade, 0) / g.length, cn: norm(g.reduce((s, c) => add(s, c.cn), [0, 0, 0])) };
  });
  return { ...T, cards, limbs: T.limbs.filter(l => l.lv >= 1) };
}

// ------------------------------------------------------------------------------------------------- the meshes
const BARK_TILE = 15;
// tile k's texture coordinates (the atlas texture is 2048 x 1024: the colour half is u 0 .. 0.5); sx, sy in -1 .. 1,
// sy up; half a texel in from the tile's edge
function tileUv(k, sx, sy) {
  const tx = k % GRID, ty = Math.floor(k / GRID), e = 0.5 / TILE;
  const fx = ((sx + 1) / 2) * (1 - 2 * e) + e, fy = ((1 - sy) / 2) * (1 - 2 * e) + e;
  return [((tx + fx) * TILE) / (2 * ATLAS), ((ty + fy) * TILE) / ATLAS];
}

class Mesh {
  constructor() { this.pos = []; this.nor = []; this.col = []; this.uv = []; this.uvb = []; this.idx = []; }
  get n() { return this.pos.length / 3; }
  vert(p, nn, c, uv, uvb) { this.pos.push(...p); this.nor.push(...nn); this.col.push(...c); this.uv.push(...uv); this.uvb.push(...uvb); return this.n - 1; }
  // a tapered cylinder of bark (seg sides, open ends): uv in metres round and along it
  limb(l, seg) {
    const d = norm(sub(l.b, l.a)), len = Math.hypot(...sub(l.b, l.a));
    const up = Math.abs(d[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0];
    const u = norm(cross(d, up)), w = cross(d, u), circ = PI * (l.r0 + l.r1), base = this.n;
    for (let ring = 0; ring < 2; ring++) {
      const o = ring ? l.b : l.a, rad = ring ? l.r1 : l.r0;
      for (let i = 0; i <= seg; i++) {
        const t = (i / seg) * 2 * PI, nn = add(mulv(u, Math.cos(t)), mulv(w, Math.sin(t))), p = add(o, mulv(nn, rad));
        // (one shade along a limb: a darker ring at each piece's foot showed as a band round the trunk at 15 m)
        this.vert(p, nn, [1, 0, 0, 0], [(i / seg) * circ, ring * len + (l.v0 || 0)], [Math.max(0, p[1]), 0]);
      }
    }
    for (let i = 0; i < seg; i++) {
      const a0 = base + i, a1 = a0 + 1, b0 = base + seg + 1 + i, b1 = b0 + 1;
      this.idx.push(a0, a1, b0, a1, b1, b0);
    }
  }
  // a card that turns to the eye: its corners at rest in the x-y plane round the pivot
  card(c) {
    const base = this.n, cr = Math.cos(c.roll), sr = Math.sin(c.roll);
    for (const [sx, sy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
      const ox = c.h * (sx * cr - sy * sr), oy = c.h * (sx * sr + sy * cr);
      this.vert([c.p[0] + ox, c.p[1] + oy, c.p[2]], c.cn, [c.shade, ox, oy, 2], tileUv(c.tile, sx, sy), [Math.max(0, c.p[1]), 1]);
    }
    this.idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
  }
  // a fixed card of the far level: the view (c, R, U, half) its tile was rendered from; N towards that view's eye
  // the far level's upright card: the whole tree from the side (tile 12; the shader takes 13, the other side, for half
  // the trees), turning about the upright to the eye; at rest in the x-y plane, colour.g / .b its corner's offset
  // from its centre (kind 3)
  farSide(v, tile) {
    const base = this.n;
    for (const [sx, sy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
      const ox = sx * v.half, oy = sy * v.half;
      this.vert([v.c[0] + ox, v.c[1] + oy, v.c[2]], [0, 0, 1], [1, ox, oy, 3], tileUv(tile, sx, sy), [Math.max(0, v.c[1] + oy), 1]);
    }
    this.idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
    // (the box the turning card reaches, for the engine's bounding box)
    for (const k of [-1, 1]) this.vert([v.c[0] + k * v.half, v.c[1] + k * v.half, v.c[2] + k * v.half], [0, 1, 0], [0, 0, 0, 0], [0, 0], [0, 0]);
  }
  // the far level's flat card: the tree from above (kind 4), seen as the eye rises above the tree
  farTop(v, tile) {
    const base = this.n;
    for (const [sx, sy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
      const p = add(v.c, add(mulv(v.R, sx * v.half), mulv(v.U, sy * v.half)));
      this.vert(p, [0, 1, 0], [1, 0, 0, 4], tileUv(tile, sx, sy), [Math.max(0, p[1]), 1]);
    }
    this.idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
  }
}

function meshOf(T, seg) {
  const m = new Mesh();
  for (const l of T.limbs) m.limb(l, l.lv >= 2 ? seg : Math.max(3, seg - 2));
  for (const c of T.cards) m.card(c);
  // two vertices no triangle uses, at the corners of the box the turning cards can reach: the engine takes its
  // bounding box (frustum culling) from every vertex
  const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < m.n; i++) for (let a = 0; a < 3; a++) { lo[a] = Math.min(lo[a], m.pos[i * 3 + a]); hi[a] = Math.max(hi[a], m.pos[i * 3 + a]); }
  const hmax = Math.max(0, ...T.cards.map(c => c.h * 1.42));
  for (const p of [lo.map(v => v - hmax), hi.map(v => v + hmax)]) m.vert(p, [0, 1, 0], [0, 0, 0, 0], [0, 0], [0, 0]);
  return m;
}

// the far level's views: the whole tree from the front (looking down -z), from the side (-x) and from above
function farViews(T) {
  const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
  for (const c of T.cards) for (let a = 0; a < 3; a++) { lo[a] = Math.min(lo[a], c.p[a] - c.h); hi[a] = Math.max(hi[a], c.p[a] + c.h); }
  for (const l of T.limbs) for (const p of [l.a, l.b]) for (let a = 0; a < 3; a++) { lo[a] = Math.min(lo[a], p[a] - 0.3); hi[a] = Math.max(hi[a], p[a] + 0.3); }
  const c = lerp(lo, hi, 0.5), ext = sub(hi, lo);
  const side = Math.max(ext[0], ext[1], ext[2]) / 2 * 1.02;
  const v = (F, half, cc) => ({ F, c: cc, half, ...frame(F) });
  return [
    v([0, 0, -1], side, c),
    v([-1, 0, 0], side, c),
    // from above, the card at the crown's middle height
    v([0, -1, 0], Math.max(ext[0], ext[2]) / 2 * 1.02, [c[0], T.C[1], c[2]]),
  ];
}

// renders the detail level as the far level's tiles: its cards turned to each view, sampling the atlas
function farTiles(T, atlas, barkTex, views) {
  const sampleAtlas = (u, v, out) => {
    const x = Math.min(2 * ATLAS - 1, Math.floor(u * 2 * ATLAS)), y = Math.min(ATLAS - 1, Math.floor(v * ATLAS)), p = y * ATLAS + x;
    out[0] = atlas.rgb[p * 3]; out[1] = atlas.rgb[p * 3 + 1]; out[2] = atlas.rgb[p * 3 + 2]; out[3] = atlas.a[p];
  };
  return views.map(view => {
    const m = new Mesh();
    for (const l of T.limbs) m.limb(l, 8);
    const nb = m.idx.length / 3;
    for (const c of T.cards) {
      const base = m.n, cr = Math.cos(c.roll), sr = Math.sin(c.roll);
      for (const [sx, sy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
        const ox = c.h * (sx * cr - sy * sr), oy = c.h * (sx * sr + sy * cr);
        m.vert(add(c.p, add(mulv(view.R, ox), mulv(view.U, oy))), c.cn, [c.shade, 0, 0, 2], tileUv(c.tile, sx, sy), [0, 1]);
      }
      m.idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
    }
    const all = Array.from({ length: m.idx.length / 3 }, (_, i) => i);
    const geo = { pos: m.pos, nor: m.nor, idx: m.idx };
    const bark = { ...geo, uv: m.uv.map(v => v / BARK_M), tris: all.slice(0, nb), sample: barkTex, shade: (w0, w1, w2, i0) => m.col[i0 * 4] };
    const cards = { ...geo, uv: m.uv, tris: all.slice(nb), sample: sampleAtlas, shade: (w0, w1, w2, i0) => m.col[i0 * 4] };
    return dilate(render([bark, cards], view, TILE, 4));
  });
}

// ------------------------------------------------------------------------------------------------- the files
const BARK_M = 0.5;   // the bark tile's side in metres (nature.wgsl BARK_M)
// the bark: a tileable bark photograph of the scan at the tile's size, to a mean luminance of 0.5
function barkTile(tex) {
  const t = { T: TILE, rgb: new Float32Array(TILE * TILE * 3), a: new Float32Array(TILE * TILE).fill(1), n: new Float32Array(TILE * TILE * 2) };
  const L = v => { v /= 255; return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); };
  let sl = 0;
  for (let y = 0; y < TILE; y++) for (let x = 0; x < TILE; x++) {
    const s = [0, 0, 0], k = Math.floor(tex.w / TILE);
    for (let j = 0; j < k; j++) for (let i = 0; i < k; i++) { const q = ((y * k + j) * tex.w + x * k + i) * 4; for (let c = 0; c < 3; c++) s[c] += L(tex.d[q + c]); }
    const p = y * TILE + x;
    for (let c = 0; c < 3; c++) t.rgb[p * 3 + c] = s[c] / (k * k);
    sl += lum(t.rgb[p * 3], t.rgb[p * 3 + 1], t.rgb[p * 3 + 2]);
  }
  const g = 0.5 / (sl / (TILE * TILE));
  for (let i = 0; i < t.rgb.length; i++) t.rgb[i] *= g;
  return t;
}

function writeTree(file, levels) {
  const parts = [Buffer.from('NGCT'), u32(1), u32(levels.length)];
  for (const m of levels) {
    parts.push(u32(m.n), u32(m.idx.length));
    for (const a of [m.pos, m.nor, m.col, m.uv, m.uvb]) parts.push(Buffer.from(Float32Array.from(a).buffer));
    parts.push(Buffer.from(Uint32Array.from(m.idx).buffer));
  }
  const buf = Buffer.concat(parts); fs.writeFileSync(file, buf); return buf.length;
}
function u32(v) { const b = Buffer.alloc(4); b.writeUInt32LE(v); return b; }

async function writeAtlas(codec, sp, atlas) {
  const N = ATLAS * ATLAS, c = new Uint8Array(N * 4), a = new Uint8Array(N * 4), n = new Uint8Array(N * 2 * 4);
  const q = v => Math.max(0, Math.min(255, Math.round(v * 255)));
  for (let y = 0; y < ATLAS; y++) for (let x = 0; x < ATLAS; x++) {
    const p = y * ATLAS + x;
    for (let k = 0; k < 3; k++) c[p * 4 + k] = q(atlas.rgb[p * 3 + k]);
    c[p * 4 + 3] = 255;
    a[p * 4] = a[p * 4 + 1] = a[p * 4 + 2] = q(atlas.a[p]); a[p * 4 + 3] = 255;
    for (const [k, off] of [[0, 0], [1, ATLAS]]) { const o = (y * 2 * ATLAS + off + x) * 4; n[o] = n[o + 1] = n[o + 2] = q(0.5 + 0.5 * atlas.n[p * 2 + k]); n[o + 3] = 255; }
  }
  let bytes = 0;
  for (const [suf, data, w] of [['c', c, ATLAS], ['a', a, ATLAS], ['n', n, 2 * ATLAS]]) {
    const b = await codec.encode(data, w, ATLAS, Q);
    fs.writeFileSync(path.join(OUT, `tree_${sp}_${suf}.webp`), b); bytes += b.length;
  }
  return bytes;
}

// ------------------------------------------------------------------------------------------------- a species
// (the pine takes the island tree's fissured bark too, in its own red-brown: the sapling's smooth bark read as a pole)
const BARK_SRC = { broad: 'island_tree_02/textures/island_tree_02_branches_diff_1k.jpg', pine: 'island_tree_02/textures/island_tree_02_branches_diff_1k.jpg', scrub: null };

// The grass (the clutter's tufts and the near grass, clutter.rs): twelve tiles of the scan's own tufts seen from the
// side (six tufts, two sides each), their colour to a mean luminance of 0.5 with half the scan's own hue (the ground's
// grass colour tints them in the program), darker at the root; and four tufts of three crossed cards each (kind 1, the
// JS's cards: cut out by the atlas, tinted like the JS's tuft), in the JS tuft's unit size (0.5 m tall at scale 1).
async function grassSpecies(codec, preview) {
  const t0 = Date.now(), parts = await loadScan(codec, 'grass');
  const tufts = parts.leaf.filter(p => /_LOD0$/.test(p.node)).sort((a, b) => a.node.localeCompare(b.node)).slice(0, 6);
  const atlas = { rgb: new Float32Array(ATLAS * ATLAS * 3), a: new Float32Array(ATLAS * ATLAS), n: new Float32Array(ATLAS * ATLAS * 2) };
  const tiles = [];
  for (const p of tufts) {
    const b = bounds(p.pos), ext = sub(b.hi, b.lo), half = (Math.max(ext[0], ext[1], ext[2]) / 2) * 1.04;
    const c = [(b.lo[0] + b.hi[0]) / 2, b.lo[1] + half * 0.99, (b.lo[2] + b.hi[2]) / 2];
    const shadeV = Float32Array.from({ length: p.pos.length / 3 }, (_, i) => p.k * (0.8 + 0.2 * Math.min(1, (p.pos[i * 3 + 1] - b.lo[1]) / Math.max(ext[1], 1e-3))));
    const tris = Array.from({ length: p.idx.length / 3 }, (_, i) => i);
    for (const F of [[0, 0, -1], [-1, 0, 0]]) {
      tiles.push(render([{ ...p, tris, shade: (w0, w1, w2, i0, i1, i2) => w0 * shadeV[i0] + w1 * shadeV[i1] + w2 * shadeV[i2] }], { c, F, half }, TILE, 4));
    }
  }
  let sw = 0, sl = 0;
  for (const t of tiles) for (let i = 0; i < TILE * TILE; i++) if (t.a[i] > 0.5) { sw++; sl += lum(t.rgb[i * 3], t.rgb[i * 3 + 1], t.rgb[i * 3 + 2]); }
  const gain = 0.5 / (sl / Math.max(sw, 1));
  tiles.forEach((t, k) => {
    for (let i = 0; i < TILE * TILE; i++) {
      const l = lum(t.rgb[i * 3], t.rgb[i * 3 + 1], t.rgb[i * 3 + 2]);
      for (let c = 0; c < 3; c++) t.rgb[i * 3 + c] = (l + (t.rgb[i * 3 + c] - l) * 0.2) * gain;
    }
    blit(atlas, dilate(t), k);
  });
  const r = rng(4242), levels = [];
  for (let v = 0; v < 4; v++) {
    const m = new Mesh(), S = 0.85, th0 = r() * PI;
    for (let k = 0; k < 3; k++) {
      const th = th0 + (k * PI) / 3 + (r() - 0.5) * 0.3, R = [Math.cos(th), 0, Math.sin(th)], tile = Math.floor(r() * tiles.length);
      const off = mulv([-R[2], 0, R[0]], (r() - 0.5) * 0.08), base = m.n;
      for (const [sx, sy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
        const p = add(off, [R[0] * sx * S * 0.5, ((sy + 1) / 2) * S - 0.03, R[2] * sx * S * 0.5]);
        // (a darker foot read as a dark smudge per tuft from the village camera, 13 m up)
        const sh = sy < 0 ? 0.9 : 1.3;
        m.vert(p, [0, 1, 0], [sh, sh, sh, 1], tileUv(tile, sx, sy), [Math.max(0, p[1]), 1]);
      }
      m.idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
    }
    levels.push(m);
  }
  const meshBytes = writeTree(path.join(OUT, 'tree_grass.tree'), levels);
  const texBytes = await writeAtlas(codec, 'grass', atlas);
  const info = { tufts: tufts.map(p => p.node), gain: +gain.toFixed(2), mesh_kb: Math.round(meshBytes / 1024), tex_kb: Math.round(texBytes / 1024), secs: +((Date.now() - t0) / 1000).toFixed(1) };
  console.log('grass', JSON.stringify(info));
  if (preview) await writePreview(codec, atlas, path.join(preview, 'atlas-grass.png'));
  return info;
}

async function species(codec, sp, preview) {
  if (SPECIES[sp].grass) return grassSpecies(codec, preview);
  const S = SPECIES[sp], t0 = Date.now();
  const parts = await loadScan(codec, sp);
  const fol = foliage(parts);
  console.log(sp, `${fol.leaves.length} leaves, ${fol.twigs.length} twig triangles; crown ${fol.lo.map(v => v.toFixed(2))} .. ${fol.hi.map(v => v.toFixed(2))}`);
  const atlas = { rgb: new Float32Array(ATLAS * ATLAS * 3), a: new Float32Array(ATLAS * ATLAS), n: new Float32Array(ATLAS * ATLAS * 2) };
  const centres = clusterCentres(fol, 12, S.R, 1980 + sp.length);
  const tiles = [];
  for (let k = 0; k < 12; k++) {
    const c = centres[k], out = norm([c[0] - fol.centre[0], 0, c[2] - fol.centre[2]]);
    const tl = (S.tilt[k % S.tilt.length] * PI) / 180;
    const F = norm([-out[0] * Math.cos(tl), -Math.sin(tl), -out[2] * Math.cos(tl)]);
    tiles.push(clusterTile(fol, c, F, S.R, S.layers || 1));
  }
  // the covered texels to a mean luminance of 0.5 (the program sets the level), the hue kept
  let sw = 0, sl = 0;
  for (const t of tiles) for (let i = 0; i < TILE * TILE; i++) if (t.a[i] > 0.5) { sw++; sl += lum(t.rgb[i * 3], t.rgb[i * 3 + 1], t.rgb[i * 3 + 2]); }
  const gain = 0.5 / (sl / Math.max(sw, 1));
  const mean = [0, 0, 0];
  for (const t of tiles) for (let i = 0; i < TILE * TILE; i++) if (t.a[i] > 0.5) for (let c = 0; c < 3; c++) mean[c] += (t.rgb[i * 3 + c] * gain) / sw;
  tiles.forEach((t, k) => { for (let i = 0; i < t.rgb.length; i++) t.rgb[i] *= gain; blit(atlas, dilate(t), k); });
  const cover = tiles.map(t => +(t.a.reduce((s, v) => s + v, 0) / (TILE * TILE)).toFixed(2));
  // the bark
  const barkImg = BARK_SRC[sp] ? await codec.decode(BARK_SRC[sp]) : null;
  const bt = barkImg ? barkTile(barkImg) : { T: TILE, rgb: new Float32Array(TILE * TILE * 3).fill(0.5), a: new Float32Array(TILE * TILE).fill(1), n: new Float32Array(TILE * TILE * 2) };
  blit(atlas, bt, BARK_TILE);
  const barkSample = (u, v, out) => {
    const x = Math.floor((u - Math.floor(u)) * TILE), y = Math.floor((v - Math.floor(v)) * TILE), p = Math.min(TILE * TILE - 1, y * TILE + x);
    out[0] = bt.rgb[p * 3] * LEVEL_TWIG / 0.5; out[1] = bt.rgb[p * 3 + 1] * LEVEL_TWIG / 0.5; out[2] = bt.rgb[p * 3 + 2] * LEVEL_TWIG / 0.5; out[3] = 1;
  };
  // the tree and its levels
  const r = rng(77 + sp.length * 13);
  const T = dress(BUILD[sp](r), r);
  const mid = merged(T, sp === 'scrub' ? 7 : 22, r);
  const views = farViews(T);
  farTiles(T, atlas, barkSample, views).forEach((t, i) => blit(atlas, t, 12 + i));
  const far = new Mesh();
  far.farSide(views[0], 12);
  far.farTop(views[2], 14);
  const levels = [meshOf(T, 8), meshOf(mid, 5), far];
  const meshBytes = writeTree(path.join(OUT, `tree_${sp}.tree`), levels);
  const texBytes = await writeAtlas(codec, sp, atlas);
  const info = { tiles_cover: cover, leaf_gain: +gain.toFixed(2), leaf_mean: mean.map(v => +v.toFixed(3)), bark_mean: [0, 1, 2].map(c => +(bt.rgb.filter((_, i) => i % 3 === c).reduce((a, b) => a + b, 0) / (TILE * TILE)).toFixed(3)), cards: [T.cards.length, mid.cards.length, 3], limbs: [T.limbs.length, mid.limbs.length, 0],
    tris: levels.map(m => m.idx.length / 3), mesh_kb: Math.round(meshBytes / 1024), tex_kb: Math.round(texBytes / 1024), secs: +((Date.now() - t0) / 1000).toFixed(1) };
  console.log(sp, JSON.stringify(info));
  if (preview) await writePreview(codec, atlas, path.join(preview, `atlas-${sp}.png`));
  return info;
}

// a picture of the atlas for a person: the colour over grey where cut out, the normals beside it
async function writePreview(codec, atlas, file) {
  const W = ATLAS * 2, o = new Uint8Array(W * ATLAS * 4);
  const srgb = v => Math.round(255 * Math.min(1, v <= 0.0031308 ? v * 12.92 : 1.055 * Math.pow(v, 1 / 2.4) - 0.055));
  for (let y = 0; y < ATLAS; y++) for (let x = 0; x < ATLAS; x++) {
    const p = y * ATLAS + x, a = atlas.a[p] > 0.5 ? 1 : 0.0, k = (y * W + x) * 4, kn = (y * W + ATLAS + x) * 4;
    for (let c = 0; c < 3; c++) o[k + c] = a ? srgb(atlas.rgb[p * 3 + c]) : 128;
    o[k + 3] = 255;
    o[kn] = Math.round(127.5 + 127.5 * atlas.n[p * 2]); o[kn + 1] = Math.round(127.5 + 127.5 * atlas.n[p * 2 + 1]); o[kn + 2] = a ? 255 : 0; o[kn + 3] = 255;
  }
  fs.writeFileSync(file, await codec.encode(o, W, ATLAS, null));
  console.log('preview', file);
}

// ------------------------------------------------------------------------------------------------- main
const args = process.argv.slice(2);
const pi = args.indexOf('--preview');
const preview = pi >= 0 ? args.splice(pi, 2)[1] : null;
if (preview) fs.mkdirSync(preview, { recursive: true });
const want = args.length ? args : Object.keys(SPECIES);
fs.mkdirSync(OUT, { recursive: true });
const codec = await openCodec();
const report = {};
try {
  for (const sp of want) report[sp] = await species(codec, sp, preview);
} finally { await codec.close(); }
const repFile = path.join(HERE, 'trees-report.json');
const prev = fs.existsSync(repFile) ? JSON.parse(fs.readFileSync(repFile, 'utf8')) : {};
fs.writeFileSync(repFile, JSON.stringify({ ...prev, ...report }, null, 1) + '\n');
