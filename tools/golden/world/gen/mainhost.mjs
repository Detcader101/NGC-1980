// main.js's host code for the naturehost exporters (tools/golden/world/naturehost-*.mjs), WITHOUT loading main.js
// (it is the browser game's entry point: DOM, WebGL, the whole game). The exact source lines between two anchors are
// cut out of game/js/main.js as text and evaluated in a function whose parameters are the bindings those lines read:
// no line is copied by hand, and an edit to those lines in main.js changes the lifted text (its SHA-256 is written in
// each golden's header, so the golden changes with it).
//
// Not an exporter itself (all.mjs runs only the .mjs files directly under tools/golden/<domain>/).
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { ROOT, sha256 } from '../../lib.mjs';

const LINES = fs.readFileSync(path.join(ROOT, 'game', 'js', 'main.js'), 'utf8').split('\n');

/**
 * A range of main.js's lines: from the one line whose text (indentation trimmed) starts with `first` (it must be
 * unique) to the first line at or after it that `last` accepts (a predicate on the raw line, or a prefix of the trimmed
 * line; omitted: the first line alone).
 */
export function range(first, last) {
  const hits = []; LINES.forEach((l, i) => { if (l.trimStart().startsWith(first)) hits.push(i); });
  if (hits.length !== 1) throw new Error(`mainhost: ${hits.length} lines of main.js start with ${JSON.stringify(first)}`);
  const a = hits[0], ok = last === undefined ? (_l, i) => i === a : typeof last === 'function' ? last : l => l.trimStart().startsWith(last);
  let b = -1; for (let i = a; i < LINES.length; i++) if (ok(LINES[i], i)) { b = i; break; }
  if (b < 0) throw new Error(`mainhost: no end for the range at ${JSON.stringify(first)}`);
  return { first, text: LINES.slice(a, b + 1).join('\n'), n: b - a + 1 };
}

/**
 * Evaluate the ranges, in order, as one strict-mode function body with `deps` as its parameters; return the bindings
 * named in `names` (and `lifted`: per range, its first anchor, line count and the SHA-256 of its text).
 */
export function lift(ranges, deps, names) {
  const body = `'use strict';\n${ranges.map(r => r.text).join('\n')}\nreturn { ${names.join(', ')} };`;
  const f = new Function(...Object.keys(deps), body);
  const out = f(...Object.values(deps));
  return { ...out, lifted: ranges.map(r => ({ first: r.first, lines: r.n, sha256: sha256(Buffer.from(r.text, 'utf8')) })) };
}

/** The ground block (main.js: clamp / lerp / smooth, PAD_R ... HOLE_R, BASES, PADS, stripW, terrainH0, HARDS, terrainH, holeOf, inHole). */
export const GROUND_RANGES = () => [
  range('const clamp = (v, a, b)', 'const smooth = (a, b, x)'),
  range('const PAD_R = 8.5, BASE_R = 18'),
  range('const CS = 1.6, CAVE_SINK'),
  range('const BASES = ISLANDS.filter(I => I.cave)', 'const inHole = '),
];
export const GROUND_NAMES = ['clamp', 'lerp', 'smooth', 'PAD_R', 'BASE_R', 'HOLE_R', 'STRIP_X', 'STRIP_Z', 'BASES', 'PADS', 'stripW', 'terrainH0', 'HARDS', 'terrainH', 'holeOf', 'inHole'];

const game = rel => import(pathToFileURL(path.join(ROOT, 'game', 'js', rel)).href);

/**
 * main.js's nature host as the game builds it, in the game's order: (the war, when `war`: a SIM MODE war from
 * tools/sim/headless.mjs at t = 0, its structures on ISLANDS as main.js's war leaves them), the ground, the zone trees,
 * the NAT block's open / inPart / padKit / openGround / buildShrubs / the clutter's sample, life.js's zone
 * (zoneItems(terrainH)), the world solid (createWorldSolid({ hf: islandH, zoneHf: terrainH, zone })), then the
 * OUTCROPS block's sample (on NAT.open). `structs`: per island, the war's structures as [x, z, r] (r null: undefined).
 */
export async function hostSetup({ war = false, seed = 1 } = {}) {
  let W0 = null;
  if (war) {
    const { runWar } = await import(pathToFileURL(path.join(ROOT, 'tools', 'sim', 'headless.mjs')).href);
    await runWar({ seed, exact: true, tmax: 0, blue: 'BALANCED', red: 'DEFAULT', pilot: 'ai', hook({ W }) { W0 = W; } });
  } else {
    const { useThree } = await import('../../lib.mjs'); useThree();
  }
  const THREE = await import('three');
  const W = await game('world.js'), N = await game('world/net.js'), LH = await game('units/armor/landinghard.js'), { hypot2 } = await game('hypot.js');
  const F = await game('world/forest.js'), T = await game('world/terrain.js'), NA = await game('renderkit/nature.js'), TM = await game('renderkit/terrainmat.js');
  const L = await game('world/layout.js'), { createWorldSolid } = await game('world/solid.js');
  const G = lift(GROUND_RANGES(), { ISLANDS: W.ISLANDS, islandH: W.islandH, hypot2, planHards: LH.planHards, hardsH: LH.hardsH, clearedAt: N.clearedAt }, GROUND_NAMES);
  const stub = { adds: [], add(id, d, kinds, o) { this.adds.push({ id, d, kinds, o }); } };
  let worldSolid = null;
  const solidRef = { near: (x, z, r) => worldSolid.near(x, z, r) };
  const NAT = lift([
    range('const DRAW = 250;'),
    range('const TG = 2.5, TN = Math.ceil('),
    range('const siteIdx = (x, z)'),
    range('const TREES = [], ZONE_TREES', l => l === '}'),
    range('const geoAt = (x, z)'),
    range('{ const d = new Float32Array(TREES.length * 4)', "forest.add('zone'"),
    range('const open = (x, z, pad = 0)', '|| (war && ISLANDS.some('),
    range('const inPart = (x, z, p, m)'),
    range('let padKit0 = null;', 'return [[...W(r0 + 9, 4), 3.2]'),
    range('const openGround = (x, z)', '|| worldSolid.near(x, z, 1)'),
    range('let shrubs = false;', l => l === '  }'),
    range('const lat4 = new Map()', l => l === '  };'),
  ], {
    RKN: true, THREE, BOUND: W.BOUND, ISLANDS: W.ISLANDS, AIRBASE: W.AIRBASE, fbm: W.fbm, noise: W.noise, hypot2, terrainH: G.terrainH, clearedAt: N.clearedAt,
    clearingAt: N.clearingAt, natStructAngle: N.structAngle, onHard: LH.onHard, HARDS: G.HARDS, PADS: G.PADS, BASES: G.BASES, stripW: G.stripW, PAD_R: G.PAD_R,
    BASE_R: G.BASE_R, inHole: G.inHole, geologyOf: T.geologyOf, GEOLOGY: T.GEOLOGY, zoneSurf: T.zoneSurf, treeKind: F.treeKind, natureHash: F.natureHash,
    SCRUB: F.SCRUB, CL: NA.CL, forest: stub, war: W0, worldSolid: solidRef,
  }, ['TREES', 'siteIdx', 'open', 'inPart', 'padKit', 'openGround', 'buildShrubs', 'h4', 'lat4', 'latH', 'renderH', 'rockC', 'SURF_CL', 'sample', 'TG']);
  const zone = L.zoneItems(G.terrainH);   // life.js world.zone: { I, items, roads } (buildGeo sets it.y on 'ground' items; the solid computes those itself)
  worldSolid = createWorldSolid({ hf: W.islandH, zoneHf: G.terrainH, zone: () => zone });
  const OC = lift([
    range('const siteIdx = (x, z)'),
    range('const rockC = ISLANDS.map(I => GEOLOGY[geologyOf(I)].rock.map((v, c)', l => l === '  };'),
  ], {
    ISLANDS: W.ISLANDS, GEOLOGY: T.GEOLOGY, geologyOf: T.geologyOf, TER_LAYERS: TM.TER_LAYERS, RTL: TM.TL, terrainH: G.terrainH, inHole: G.inHole, BOUND: W.BOUND,
    NAT: { open: NAT.open }, clearedAt: N.clearedAt, clearingAt: N.clearingAt, PADS: G.PADS, BASES: G.BASES, BASE_R: G.BASE_R, rkN2js: TM.rkN2js, sstep: TM.sstep,
    zoneSurf: T.zoneSurf, hypot2,
  }, ['rockC', 'strata', 'sample']);
  const structs = W.ISLANDS.map(I => (I.structs || []).map(s => [s.x, s.z, s.r ?? null]));
  return { W, N, T, F, TM, NA, G, NAT, OC, stub, zone, worldSolid, war: W0, structs, lifted: [...G.lifted, ...NAT.lifted, ...OC.lifted] };
}
