// Shared by the war models' exporters (tools/golden/models/air-ch46model.mjs, air-mv22model.mjs, air-waspmodel.mjs,
// ground-runaway.mjs, naval-ships.mjs): a recorder that walks a built model (traverse after updateMatrixWorld(true))
// into one row per object (name, visible, matrixWorld; on a full walk also type, parent, renderOrder, the geometry),
// numbers the materials by first appearance (a RenderKit range view is its own material: its base's patches plus
// 'rklod:<near>:<far>'), the textures by first appearance, and the LOD registry's entries by object index.
// Rust side: the crates' tests/common/mod.rs (check_tree, check_geometries, check_paired_materials, check_lods).
import { geoDigest, matDigest, patchTokens } from './digest.mjs';

export function recorder() {
  const texIds = new Map(), texInfo = [];
  const texName = t => {
    if (!t) return null;
    if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image ? t.image.width : 0, h: t.image ? t.image.height : 0 }); }
    return texIds.get(t);
  };
  const mats = new Map(), matObjs = [];
  const matIndex = m => { if (!mats.has(m)) { mats.set(m, matObjs.length); matObjs.push(m); } return mats.get(m); };
  let lastIdx = null;
  function walk(root, full) {
    const objs = [], idx = new Map(), geos = new Map(), geoList = [];
    root.updateMatrixWorld(true);
    root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
    const rows = objs.map(o => {
      const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
      if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, renderOrder: o.renderOrder });
      if (o.isMesh) {
        r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
        if (full) { if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry)); } r.geo = geos.get(o.geometry); }
      }
      return r;
    });
    lastIdx = idx;
    return { rows, geoList, idx };
  }
  // the materials as they are now (after the animation): a range view digested with its base's patches + its range
  function materials() {
    const list = matObjs.map(m => {
      const d = matDigest(m, texName), base = m.userData && m.userData.rkRangeOf;
      if (base) { const mm = m.customProgramCacheKey().match(/\|rklod:([^|]*)$/); d.patches = [...patchTokens(base), 'rklod:' + mm[1]]; }
      return d;
    });
    return { materials: list, textures: texInfo };
  }
  const colours = () => matObjs.map(m => ({ color: m.color ? [m.color.r, m.color.g, m.color.b] : null, opacity: m.opacity }));
  const V3 = v => [v.x, v.y, v.z];
  const lods = (entries, idx = lastIdx) => [...entries].filter(e => idx.has(e.root)).map(e => ({ root: idx.get(e.root), kind: e.kind, r: e.r, c: e.c ? V3(e.c) : null,
    levels: e.levels.map(l => ({ object: idx.get(l.object), near: l.near, far: Number.isFinite(l.far) ? l.far : -1 })) }));
  return { walk, matIndex, materials, colours, texName, lods };
}

// Math.random seeded for the game code only: three's own draws (generateUUID: every Object3D, material, geometry
// and texture draws four values for its uuid) are served from a stream of their own, so the game code's draws are
// exactly mulberry32(seed) in order, whatever three allocates in between (the Rust port takes them from the same
// generator). three is minified: a draw is three's when the frame that called Math.random is in three.module.
// Returns { restore, values } (values: what the game code drew, in order).
export function gameRandom(seed, mulberry32) {
  const native = Math.random, g = mulberry32(seed), u = mulberry32(seed ^ 0x5bd1e995), R = { values: [], restore: () => { Math.random = native; } };
  Math.random = () => {
    const caller = new Error().stack.split('\n')[2] || ''; if (caller.includes('/three.module')) return u();
    const v = g(); R.values.push(v); return v;
  };
  return R;
}
