// Shared by the ground-vehicle model exporters (tools/golden/models/ground-*.mjs): a recorder that walks a built model
// (traverse after updateMatrixWorld(true)) into one row per object, numbers its materials and textures by first
// appearance, and digests the materials at the end (after the animation has mutated them). Rust side:
// native/crates/ngc-models-ground/tests/common/mod.rs.
//
//   const R = recorder();
//   R.walk(root, true)  -> { rows: [{ name, visible, m, type?, parent?, mat?, geo?, instances? }], geoList }
//   R.materials()       -> { materials: [matDigest...], textures: [{ id, w, h }] }
import { geoDigest, matDigest } from './digest.mjs';

export function recorder({ fullGeo = () => false } = {}) {
  const texIds = new Map(), texInfo = [];
  const texName = t => {
    if (!t) return null;
    if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image ? t.image.width : 0, h: t.image ? t.image.height : 0 }); }
    return texIds.get(t);
  };
  const mats = new Map(), matObjs = [];
  const matIndex = m => { if (!mats.has(m)) { mats.set(m, matObjs.length); matObjs.push(m); } return mats.get(m); };
  function walk(root, full) {
    const objs = [], idx = new Map(), geos = new Map(), geoList = [];
    root.updateMatrixWorld(true);
    root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
    const rows = objs.map(o => {
      const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
      if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1 });
      if (o.isMesh || o.isSprite || o.isLine) {
        r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
        if (full && o.geometry && !o.isSprite) {
          if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, fullGeo(o))); }
          r.geo = geos.get(o.geometry);
        }
        if (o.isInstancedMesh) r.instances = { count: o.count, matrices: Array.from(o.instanceMatrix.array) };
      }
      return r;
    });
    return { rows, geoList };
  }
  // the materials as they are now. A clone of a RenderKit-patched material (charModel) carries a JSON copy of the
  // detail uniforms in userData but none of the shader: its `detail` is dropped (the Rust copy has none)
  function materials() {
    const list = matObjs.map(m => {
      const d = matDigest(m, texName);
      const u = m.userData && m.userData.renderkit && m.userData.renderkit.uniforms;
      if (u && !(u.rkDustColor && u.rkDustColor.value && u.rkDustColor.value.isColor)) delete d.detail;
      return d;
    });
    return { materials: list, textures: texInfo };
  }
  const colours = () => matObjs.map(m => ({ color: m.color ? [m.color.r, m.color.g, m.color.b] : null, opacity: m.opacity, emissive: m.emissive ? [m.emissive.r, m.emissive.g, m.emissive.b] : null }));
  return { walk, matIndex, materials, colours, texName };
}
