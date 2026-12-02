#!/usr/bin/env node
// Golden traces for game/js/units/air/rwmodel.js: buildShrikeModel, buildReaperModel, buildShahedModel (RenderKit
// surface on; canvases from the stub). Per model: `<m>-build` (every object: name, type, parent, visible, matrixWorld;
// per mesh its geometry digest and material(s); the gear tables), `<m>-anim-<k>` (animate in sequence: objects and
// every material's colour / opacity), `<m>-materials`. Rust: native/crates/ngc-models-air/tests/rwmodel.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';

useThree();
installCanvasStub();
const RW = await game('units/air/rwmodel.js');
const FM = await game('units/air/rwfm.js');

const cases = [];
function record(key, built, seq) {
  const texIds = new Map(), texInfo = [];
  const texName = t => { if (!t) return null; if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image.width, h: t.image.height }); } return texIds.get(t); };
  const mats = new Map(), matList = [], matObjs = [];
  const matIndex = m => { if (!mats.has(m)) { mats.set(m, matList.length); matList.push(matDigest(m, texName)); matObjs.push(m); } return mats.get(m); };
  const walk = full => {
    const g = built.group, objs = [], idx = new Map(), geos = new Map(), geoList = [];
    g.updateMatrixWorld(true);
    g.traverse(o => { idx.set(o, objs.length); objs.push(o); });
    const rows = objs.map(o => {
      const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
      if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1 });
      if (o.isMesh) {
        r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
        if (full) { if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, false)); } r.geo = geos.get(o.geometry); }
      }
      return r;
    });
    return { rows, geoList };
  };
  const w = walk(true);
  const V3 = v => [v.x, v.y, v.z];
  cases.push({ name: `${key}-build`, input: {}, output: { objects: w.rows, geometries: w.geoList, nozzles: built.nozzles.map(V3), tips: built.tips ? built.tips.map(V3) : null } });
  for (const [k, s] of seq.entries()) {
    built.animate(s.A, s.dt, s.time);
    cases.push({ name: `${key}-anim-${k}`, input: s, output: { objects: walk(false).rows, materials: matObjs.map(m => ({ color: m.color ? [m.color.r, m.color.g, m.color.b] : null, opacity: m.opacity })) } });
  }
  cases.push({ name: `${key}-materials`, input: {}, output: { materials: matList, textures: texInfo } });
}
const air = [
  { A: {}, dt: 0, time: 0 },
  { A: { surf: { stab: 0.2, ail: -0.3, rud: 0.1, flap: 1 }, eng: [{ n: 0.9 }], gear: 1 }, dt: 0.016, time: 1.37 },
  { A: { surf: { stab: -0.1, ail: 0.5 }, eng: [{ n: 0.2 }], gear: 0.4, prop: 0.1 }, dt: 0.05, time: 2.9 },
  { A: { prop: 0.0, gear: 0.6 }, dt: 0.1, time: 7.25 },
];
record('shrike', RW.buildShrikeModel(), air);
record('reaper', RW.buildReaperModel(), air);
record('shahed', RW.buildShahedModel(), [{ A: {}, dt: 0.016 }, { A: { ctl: { thr: 0.1 } }, dt: 0.05 }, { A: { ctl: { thr: 0.6 } }, dt: 0.1 }, { A: { ctl: { thr: 2 } }, dt: 0.033 }]);
cases.push({ name: 'gear', input: {}, output: { shrike: FM.SHRIKE.GEAR, reaper: FM.REAPER.GEAR, mq9: RW.MQ9_FUS } });
report(writeGolden('models/rwmodel.json', { module: 'rwmodel.js', cases }));
