#!/usr/bin/env node
// Golden traces for game/js/hueycockpit.js buildHueyCockpit() (the hi-fi cockpit: RenderKit surface on, the game's
// default) with its update(H, dt, S), press(id) and labelOf(id):
//   build      every object in traverse order (name, type, parent, visible, renderOrder, matrixAutoUpdate, the 16
//              matrixWorld elements; per mesh its geometry digest and material(s); per InstancedMesh its instance
//              matrices), the material table (matDigest + emissiveMap), the canvas textures (first-appearance ids,
//              canvas sizes), the hit boxes (id, label, size), the labels
//   step-<k>   a sequence of update(H, dt, S) calls with the panel snapshot S (main.js heliPanel()), press(id) and the
//              cockpit's world frame: per object visible + matrixWorld, per lamp its material's map, then what the
//              instrument canvases were told during the update (the recording canvas below): per canvas the rotate()
//              angles (needles, the attitude ball, the compass card, failure flags), the fillRect / arc calls (as
//              { f, a }: the attitude ball's pitch offset, the slip ball) and the fillStyle sequence (the caution
//              panel: which captions are lit); the sight's reticle uniforms; and labelOf for every switch
// The figure parts (the flight-suit sleeves from units/infantry/handkit.js sleeveGeo, the gloves from sdfmesh.js /
// humanfig.js / figgeo.js) are another agent's: recorded as objects with their transforms (fig: true), no geometry.
// performance.now() (failing-avionics flicker, the threat lamps' flash) runs on a clock this exporter sets per step;
// new Date() (the panel clocks) reads 10:08:30.
// Rust: native/crates/ngc-models-air/tests/hueycockpit.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';
import { CLOCK, steps as scriptSteps } from './_support/hueycockpit-script.mjs';

// ---- a recording 2D canvas (the canvas stub of _support/canvas-stub.mjs, plus a log per canvas while `rec` is on)
let rec = false;
const noop = () => {};
const special = {
  getImageData: (x, y, w, h) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
  createImageData: (w, h) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
  measureText: t => ({ width: String(t).length * 10 }),
  createLinearGradient: () => ({ addColorStop: noop }), createRadialGradient: () => ({ addColorStop: noop }),
  createPattern: () => ({}), getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }), isPointInPath: () => false,
};
globalThis.document = {
  createElement: () => {
    const c = { width: 300, height: 150, style: {}, log: [] };
    const ctx = new Proxy({ canvas: c }, {
      get: (t, k) => {
        if (k in t) return t[k];
        if (k in special) return special[k];
        if (k === 'rotate') return a => { if (rec) c.log.push(a); };
        if (k === 'fillRect' || k === 'arc') return (...a) => { if (rec) c.log.push({ f: k, a }); };
        return typeof k === 'string' ? noop : undefined;
      },
      set: (t, k, v) => { if (rec && k === 'fillStyle') c.log.push(v); t[k] = v; return true; },
    });
    c.getContext = () => ctx;
    return c;
  },
};
let clock = 0;
performance.now = () => clock;
// the panel clocks read the wall clock (new Date()): a fixed 10:08:30 local time
const RealDate = Date;
globalThis.Date = class extends RealDate { constructor(...a) { super(...(a.length ? a : [2026, 10, 10, ...CLOCK])); } };

useThree();
const THREE = await import('three');
await game('heli.js');   // hueycockpit.js and heli.js import each other; heli.js first (it reads HUEY_EYE_PITCH at load)
const CP = await game('hueycockpit.js');
const { CAPTIONS } = await game('heli.js');

const ck = CP.buildHueyCockpit();
const g = ck.group;

// ---- registries (first-seen order)
const texIds = new Map(), texInfo = [], canvasTex = new Map();
const texName = t => {
  if (!t) return null;
  if (!texIds.has(t)) { const id = 'tex' + texIds.size; texIds.set(t, id); texInfo.push({ id, w: t.image.width, h: t.image.height, type: t.type === THREE.UnsignedByteType ? 'u8' : String(t.type), srgb: t.colorSpace === THREE.SRGBColorSpace, anisotropy: t.anisotropy, canvas: !!t.isCanvasTexture }); canvasTex.set(t.image, id); }
  return texIds.get(t);
};
const mats = new Map(), matList = [];
const matIndex = m => { if (!mats.has(m)) { const d = matDigest(m, texName); d.emissiveMap = texName(m.emissiveMap); mats.set(m, matList.length); matList.push(d); } return mats.get(m); };
const geos = new Map(), geoList = [];
const geoIndex = o => { if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, process.env.FULL === '1')); } return geos.get(o.geometry); };
const isFig = o => o.isMesh && (o.userData.r !== undefined || (o.material && o.material.isMeshStandardMaterial));

function walk(full) {
  const objs = [], idx = new Map();
  g.updateMatrixWorld(true);
  g.traverse(o => { idx.set(o, objs.length); objs.push(o); });
  return objs.map(o => {
    const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
    if (full) Object.assign(r, { type: o.isInstancedMesh ? 'InstancedMesh' : o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, renderOrder: o.renderOrder, matrixAutoUpdate: o.matrixAutoUpdate });
    if (o.isMesh || o.isLineSegments) {
      if (isFig(o)) { r.fig = o.userData.r !== undefined ? 'sleeve' : 'glove'; if (o.userData.r === undefined) return r; }
      r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
      if (full && !r.fig) r.geo = geoIndex(o);
      if (full && o.isInstancedMesh) { r.count = o.count; r.instances = Array.from(o.instanceMatrix.array.subarray(0, o.count * 16)); }
      if (!full && o.userData.tOn) r.map = texName(o.material.map);
    }
    return r;
  });
}

const cases = [];
const objects = walk(true);
const hits = ck.hitBoxes.map(h => ({ id: h.userData.sw, label: h.userData.label, size: h.userData.size || null }));
const ids = [...new Set(hits.map(h => h.id))];
cases.push({ name: 'build', input: {}, output: { objects, geometries: geoList, materials: matList, textures: texInfo.slice(), hits, labels: ids.map(id => [id, ck.labelOf(id)]), captions: CAPTIONS, panel: ck.panel.name } });

// ---- the update sequence
const SU = ck.sight.glass.material.uniforms;
const sightU = () => ({ toLocal: SU.uToLocal.value.elements.slice(), lamp: SU.uLamp.value });
const frameOf = f => f && { p: f.slice(0, 3), r: f.slice(3, 6) };
const steps = scriptSteps(CAPTIONS);
for (const [k, s] of steps.entries()) {
  if (s.press) ck.press(s.press);
  if (s.frame) { g.position.set(...s.frame.slice(0, 3)); g.rotation.set(...s.frame.slice(3, 6)); } else { g.position.set(0, 0, 0); g.rotation.set(0, 0, 0); }
  clock = s.now;
  for (const c of canvasTex.keys()) c.log.length = 0;
  rec = true; ck.update(null, s.dt, s.S); rec = false;
  const draws = [];
  for (const [c, id] of canvasTex) if (c.log.length) draws.push([id, c.log.slice()]);
  cases.push({ name: `step-${k}`, input: { dt: s.dt, now: s.now, press: s.press || null, frame: s.frame || null, S: s.S }, output: { objects: walk(false), draws, sight: sightU(), labels: ids.map(id => [id, ck.labelOf(id)]) } });
}

cases.push({ name: 'textures', input: {}, output: { textures: texInfo } });   // every canvas texture seen, the lamps' lit faces included
report(writeGolden('models/hueycockpit.json', { module: 'game/js/hueycockpit.js buildHueyCockpit (hi-fi) + update / press / labelOf', cases }));
