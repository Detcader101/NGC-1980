// Shared by the geo exporters: what a golden records about a THREE.BufferGeometry, and how a test geometry travels.
//
// digest(g): the type, the index (its array type, count, SHA-256 of its values as Uint32 little-endian bytes and the
// first HEAD values), every attribute in three's order (name, item size, normalized, array type, count, SHA-256 of the
// typed array's bytes, the first HEAD values, and all the bytes in base64 so a test can compare value by value when a
// hash differs), the groups, the draw range, and the bounding box / sphere when computed.
// Rust side: native/crates/ngc-geo/tests/common/mod.rs (check_geometry).
import { sha256, leBytes } from '../../lib.mjs';

export const HEAD = 240;

const b64 = typed => Buffer.from(leBytes(typed)).toString('base64');

export function digestAttr(name, a, head = HEAD) {
  return {
    name, itemSize: a.itemSize, normalized: a.normalized, type: a.array.constructor.name, count: a.count,
    sha: sha256(leBytes(a.array)), head: Array.from(a.array.subarray(0, head)), b64: b64(a.array),
  };
}

export function digest(g, head = HEAD) {
  const out = { type: g.type };
  if (g.index) {
    const u = Uint32Array.from(g.index.array);
    out.index = { type: g.index.array.constructor.name, count: g.index.count, sha: sha256(leBytes(u)), head: Array.from(u.subarray(0, head)), b64: b64(u) };
  } else out.index = null;
  out.attributes = Object.keys(g.attributes).map(k => digestAttr(k, g.attributes[k], head));
  out.groups = g.groups.map(x => [x.start, x.count, x.materialIndex]);
  out.drawRange = [g.drawRange.start, Number.isFinite(g.drawRange.count) ? g.drawRange.count : -1];
  if (g.boundingBox && !g.boundingBox.isEmpty()) out.boundingBox = [...g.boundingBox.min.toArray(), ...g.boundingBox.max.toArray()];
  if (g.boundingSphere && g.boundingSphere.radius >= 0) out.boundingSphere = [...g.boundingSphere.center.toArray(), g.boundingSphere.radius];
  return out;
}

const ARRAYS = { Float32Array, Float64Array, Uint8Array, Int8Array, Uint16Array, Int16Array, Uint32Array, Int32Array };

/** A geometry described in a golden's input: { attributes: [{ name, type, itemSize, normalized, values }], index: { type, values } | null, groups }. */
export function build(T, d) {
  const g = new T.BufferGeometry();
  for (const a of d.attributes) g.setAttribute(a.name, new T.BufferAttribute(new ARRAYS[a.type](a.values), a.itemSize, a.normalized));
  if (d.index) g.setIndex(new T.BufferAttribute(new ARRAYS[d.index.type](d.index.values), 1));
  for (const [s, c, m] of d.groups || []) g.addGroup(s, c, m);
  return g;
}
