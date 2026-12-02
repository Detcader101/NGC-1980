// Shared by the naval model exporters (tools/golden/models/naval-*.mjs): the deck-crew stub hook, the canvas stub, and
// a walk of a built model (one row per object in traverse order: name, type, parent, visible, render order, the 16
// matrixWorld elements; a mesh's geometry digest and its material as an index into a table of matDigest()s; an
// InstancedMesh's count and matrices). Rust side: native/crates/ngc-models-naval/tests/common/mod.rs.
import { register } from 'node:module';
import path from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { useThree, sha256, leBytes } from '../../lib.mjs';
import { installCanvasStub } from './canvas-stub.mjs';
import { geoDigest, matDigest } from './digest.mjs';

export function setup() {
  useThree();
  const stub = pathToFileURL(path.join(path.dirname(fileURLToPath(import.meta.url)), 'deckcrew-stub.mjs')).href;
  register('data:text/javascript,' + encodeURIComponent(
    `export async function resolve(s,c,n){return /(^|\\/)deckcrew\\.js$/.test(s)?{url:${JSON.stringify(stub)},shortCircuit:true}:n(s,c);}`));
  installCanvasStub();
  globalThis.location ??= { search: '' };
}

// texture names: the exporter's own (by the canvas size: the port names them, the test pairs them consistently)
export function walker() {
  const mats = new Map(), matList = [];
  const texIds = new Map();
  const texName = t => { if (!t) return null; if (!texIds.has(t)) texIds.set(t, `tex${texIds.size}:${t.image.width}x${t.image.height}`); return texIds.get(t); };
  const matIndex = m => { if (!mats.has(m)) { mats.set(m, matList.length); matList.push(matDigest(m, texName)); } return mats.get(m); };
  function walk(root, { skipGeo = () => false } = {}) {
    root.updateMatrixWorld(true);
    const objs = [], idx = new Map();
    root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
    return objs.map(o => {
      const r = { name: o.name, type: o.type, parent: o.parent && idx.has(o.parent) && o !== root ? idx.get(o.parent) : -1, visible: o.visible, renderOrder: o.renderOrder, world: Array.from(o.matrixWorld.elements) };
      if (o.isMesh) {
        r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
        r.geo = skipGeo(o) ? { skipped: true, digest: geoDigest(o.geometry) } : geoDigest(o.geometry);
        if (o.isInstancedMesh) r.instances = { count: o.count, sha: sha256(leBytes(o.instanceMatrix.array.subarray(0, o.count * 16))) };
      }
      return r;
    });
  }
  return { walk, matList, matIndex };
}
// the pose of a tree: per object visible + matrixWorld
export function pose(root) {
  root.updateMatrixWorld(true);
  const vis = [], world = [];
  root.traverse(o => { vis.push(o.visible); world.push(Array.from(o.matrixWorld.elements)); });
  return { vis, world };
}
