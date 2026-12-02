#!/usr/bin/env node
// Golden traces for game/js/units/air/sr71cockpit.js buildSR71Cockpit(), the build (both SR-71A cockpits as geometry and
// placement; canvases from the stub; the panel-art PNGs never load under Node, as at the build in the browser: their
// TextureLoader gets an image element that never fires): every object (name, type, parent, visible, matrixWorld; per
// mesh its geometry digest and material), the material table, the canvases' sizes, the atlas slots.
// Rust: native/crates/ngc-models-air/tests/sr71cockpit.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
globalThis.document.createElementNS ||= () => ({ addEventListener() {}, removeEventListener() {}, src: '' });   // (TextureLoader's image: never loads)
const SC = await game('units/air/sr71cockpit.js');
const C = SC.buildSR71Cockpit();
const g = C.group;
const texIds = new Map(), texInfo = [];
const texName = t => { if (!t) return null; if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image.width, h: t.image.height }); } return texIds.get(t); };
const mats = new Map(), matList = [];
const matIndex = m => { if (!mats.has(m)) { mats.set(m, matList.length); matList.push(matDigest(m, texName)); } return mats.get(m); };
const objs = [], idx = new Map(), geos = new Map(), geoList = [];
g.updateMatrixWorld(true);
g.traverse(o => { idx.set(o, objs.length); objs.push(o); });
const rows = objs.map(o => {
  const r = { name: o.name, type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, visible: o.visible, renderOrder: o.renderOrder, m: o.matrixWorld.elements.slice() };
  if (o.isMesh) { r.mat = matIndex(o.material); if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, false)); } r.geo = geos.get(o.geometry); }
  return r;
});
report(writeGolden('models/sr71cockpit.json', { module: 'sr71cockpit.js buildSR71Cockpit', cases: [
  { name: 'build', input: {}, output: { objects: rows, geometries: geoList, slots: C.gauges.map(G => [G.S.x, G.S.y, G.S.w]), panelPose: SC.PANEL_POSE } },
  { name: 'materials', input: {}, output: { materials: matList, textures: texInfo } },
] }));
