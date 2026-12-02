// Shared by the built-world exporters (tools/golden/models/world-*.mjs): what a golden records about kit.js Geo output
// and about the world items a recipe is built from. Rust side: native/crates/ngc-models-world/tests/common/mod.rs.
//
// geoOut(b): a Geo build() ({ pos, nrm, col, srf, tris }) as vertex count, triangle count and the SHA-256 of each typed
// array; the positions also as SHA-256 per block of 3,072 floats (1,024 vertices), so a test can say where two builds
// part. FULL=1 in the environment adds every array in base64 (for local debugging only, never committed).
// itemIn(it): an item's own properties (numbers, strings, booleans), in its key order.
import { sha256, leBytes } from '../../lib.mjs';

const FULL = process.env.FULL === '1';
const BLOCK = 3072;
const b64 = t => Buffer.from(leBytes(t)).toString('base64');

export function arrOut(t) {
  const o = { n: t.length, sha: sha256(leBytes(t)) };
  if (FULL) o.b64 = b64(t);
  return o;
}
export function geoOut(b) {
  if (!b) return null;
  const blocks = [];
  for (let i = 0; i < b.pos.length; i += BLOCK) blocks.push(sha256(leBytes(b.pos.subarray(i, i + BLOCK))).slice(0, 16));
  return { verts: b.pos.length / 3, tris: b.tris, pos: arrOut(b.pos), nrm: arrOut(b.nrm), col: arrOut(b.col), srf: b.srf ? arrOut(b.srf) : null, blocks };
}
export function itemIn(it) {
  const props = [];
  for (const k of Object.keys(it)) {
    if (k === 't' || k === 'x' || k === 'z') continue;
    const v = it[k];
    if (typeof v === 'number' || typeof v === 'string' || typeof v === 'boolean') props.push([k, v]);
    else if (v !== undefined && v !== null) throw new Error(`item ${it.t}: property ${k} is a ${typeof v}`);
  }
  return { t: it.t, x: it.x, z: it.z, props };
}
