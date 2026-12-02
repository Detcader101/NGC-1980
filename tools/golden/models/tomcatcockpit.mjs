#!/usr/bin/env node
// Golden traces for game/js/units/air/tomcatcockpit.js buildTomcatCockpit(), the build (both cockpits as geometry and
// placement; the canvases from the stub): every object in traverse order (name, type, parent, visible, renderOrder,
// matrixAutoUpdate, the 16 matrixWorld elements; per mesh / line its geometry digest and material; a hit box's switch id,
// placard and seat; a lamp's two canvases), the material table, the canvases' sizes, TEYE, CAUTS, ADVS, MODES.
// The crew figure (crewfig.js: another agent's) by name and transform only. Rust: tests/tomcatcockpit.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
const TC = await game('units/air/tomcatcockpit.js');
const FULL = new Set(['wsBow', 'wsBase', 'midBow', 'aftBow']);   // (Catmull-Rom tubes through canopyHoop: central-difference normals upstream)
const C = TC.buildTomcatCockpit();
const g = C.group, pilotHits = new Set(C.hitBoxes);
const texIds = new Map(), texInfo = [];
const texName = t => { if (!t) return null; if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image.width, h: t.image.height }); } return texIds.get(t); };
const mats = new Map(), matList = [];
const matIndex = m => { if (!mats.has(m)) { mats.set(m, matList.length); matList.push(matDigest(m, texName)); } return mats.get(m); };
const objs = [], idx = new Map(), geos = new Map(), geoList = [];
g.updateMatrixWorld(true);
g.traverse(o => { idx.set(o, objs.length); objs.push(o); });
const rows = objs.map(o => {
  const r = { name: o.name, type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, visible: o.visible, renderOrder: o.renderOrder, matrixAutoUpdate: o.matrixAutoUpdate, m: o.matrixWorld.elements.slice() };
  if (o.name === 'pilotPerson') { r.crew = true; return r; }
  if (o.isMesh || o.isLineSegments) {
    r.mat = matIndex(o.material);
    if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, FULL.has(o.name))); }
    r.geo = geos.get(o.geometry);
    if (o.userData.sw) Object.assign(r, { sw: o.userData.sw, label: o.userData.label, seat: pilotHits.has(o) ? 0 : 1 });
    if (o.userData.tOn) r.lamp = [texName(o.userData.tOn), texName(o.userData.tOff)];
  }
  return r;
});
const V3 = v => [v.x, v.y, v.z];
report(writeGolden('models/tomcatcockpit.json', { module: 'tomcatcockpit.js buildTomcatCockpit', cases: [
  { name: 'build', input: {}, output: { objects: rows, geometries: geoList, TEYE: TC.TEYE.map(V3), CAUTS: TC.CAUTS, ADVS: TC.ADVS, MODES: C.MODES } },
  { name: 'materials', input: {}, output: { materials: matList, textures: texInfo } },
] }));
