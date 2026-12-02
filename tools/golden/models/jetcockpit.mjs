#!/usr/bin/env node
// Golden traces for game/js/jetcockpit.js buildJetCockpit(), the build (the F/A-18A cockpit as geometry and placement;
// the canvases from the stub): every object in traverse order (name, type, parent, visible, renderOrder, the 16
// matrixWorld elements; per mesh / line its geometry digest and material; a hit box's switch id and placard; a lamp's
// two canvases or two colours), the material table, the canvases' sizes, JEYE, PANEL_FO1. Rust: tests/jetcockpit.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
const JC = await game('jetcockpit.js');
const FULL = new Set([89]);   // (by traverse index: the windscreen-bow tube, whose points come through cos / sin)
const C = JC.buildJetCockpit();
const g = C.group;
const texIds = new Map(), texInfo = [];
const texName = t => { if (!t) return null; if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image.width, h: t.image.height }); } return texIds.get(t); };
const mats = new Map(), matList = [];
const matIndex = m => { if (!mats.has(m)) { mats.set(m, matList.length); matList.push(matDigest(m, texName)); } return mats.get(m); };
const objs = [], idx = new Map(), geos = new Map(), geoList = [];
g.updateMatrixWorld(true);
g.traverse(o => { idx.set(o, objs.length); objs.push(o); });
const rows = objs.map((o, i) => {
  const r = { name: o.name, type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, visible: o.visible, renderOrder: o.renderOrder, m: o.matrixWorld.elements.slice() };
  if (o.isMesh || o.isLineSegments) {
    r.mat = matIndex(o.material);
    if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, FULL.has(i))); }
    r.geo = geos.get(o.geometry);
    if (o.userData.sw) Object.assign(r, { sw: o.userData.sw, label: o.userData.label });
    if (o.userData.cap) r.lamp = [texName(o.userData.tOn), texName(o.userData.tOff)];
    else if (o.userData.on && o.userData.on.isColor) r.lampColour = [o.userData.on.getHex(), o.userData.off.getHex()];
  }
  return r;
});
report(writeGolden('models/jetcockpit.json', { module: 'jetcockpit.js buildJetCockpit', cases: [
  { name: 'build', input: {}, output: { objects: rows, geometries: geoList, JEYE: [JC.JEYE.x, JC.JEYE.y, JC.JEYE.z], PANEL_FO1: JC.PANEL_FO1 } },
  { name: 'materials', input: {}, output: { materials: matList, textures: texInfo } },
] }));
