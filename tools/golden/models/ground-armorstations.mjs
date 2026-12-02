#!/usr/bin/env node
// Golden traces for game/js/units/armor/armorstations.js buildStations on the M60A3 and the M113A2 interiors
// (tankinterior.js) and exterior models: the interiors' roots with every object the stations add (geometry,
// materials), the hit boxes (id, roles, size, label), the hover marker on the exterior root, then update scripts
// (switch bats, the ready rack, the crew inside) without a hover. Rust: native/crates/ngc-models-ground/tests/armorstations.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/groundwalk.mjs';
import { geoDigest, matDigest } from './_support/digest.mjs';

useThree();
installCanvasStub();
const TI = await game('units/armor/tankinterior.js');
const AS = await game('units/armor/armorstations.js');
const TM = await game('units/armor/tankmodel.js');
const M113 = await game('units/armor/m113model.js');

const cases = [];
for (const type of ['m60', 'm113']) {
  const R = recorder();
  const model = type === 'm60' ? TM.buildM60A3Mesh() : M113.buildM113Mesh();
  const I = type === 'm60' ? TI.buildTankInterior() : TI.buildM113Interior();
  const S = AS.buildStations(I, model, type);
  const roots = type === 'm60' ? { group: I.group, gunner: I.gunner, commander: I.commander } : { group: I.group };
  const walk = full => Object.fromEntries(Object.entries(roots).map(([k, r]) => [k, R.walk(r, full)]));
  const w = walk(true);
  const idx = new Map(); for (const [k, r] of Object.entries(roots)) { let i = 0; r.traverse(o => idx.set(o, [k, i++])); }
  const roles = ['driver', 'gunner', 'loader', 'commander', 'troop'];
  const hits = Object.fromEntries(roles.map(r => [r, S.hitsFor(r).map(h => ({ id: h.userData.sw, at: idx.get(h), size: h.userData.size }))]));
  const ids = [...new Set(roles.flatMap(r => S.hitsFor(r).map(h => h.userData.sw)))];
  const hov = model.group.children[model.group.children.length - 1];
  cases.push({ name: `${type}-build`, input: { type }, output: {
    ...Object.fromEntries(Object.entries(w).map(([k, v]) => [k, { objects: v.rows, geometries: v.geoList }])),
    hits, labels: Object.fromEntries([...ids, 'nothing'].map(id => [id, S.labelOf(id)])),
    hover: { type: hov.type, renderOrder: hov.renderOrder, visible: hov.visible, matrixAutoUpdate: hov.matrixAutoUpdate, geo: geoDigest(hov.geometry), material: matDigest(hov.material), lastChild: model.group.children.length },
  } });
  const steps = type === 'm60'
    ? [{ IN: { master: true, power: true, stab: false }, V: { racks: { readyAmmo: { M735: 5, M456: 2 } } }, crewIn: { gunner: true, commander: 'up' } },
      { IN: { master: false, power: false, stab: true }, V: { racks: { readyAmmo: { M735: 0, M456: 5, M393: 2 } } }, crewIn: { loader: 'up', gunner: true, commander: true } },
      { IN: {}, V: { racks: { readyAmmo: {} } }, crewIn: {} }]
    : [{ IN: { master: true, pumps: true, ramp: false, vane: true } }, { IN: { master: false, pumps: false, ramp: true, vane: false } }];
  for (const [k, s] of steps.entries()) {
    S.update({ hover: null, V: s.V, IN: s.IN, crewIn: s.crewIn });
    const ws = walk(false);
    cases.push({ name: `${type}-step-${k}`, input: s, output: { ...Object.fromEntries(Object.entries(ws).map(([kk, vv]) => [kk, vv.rows])), materials: R.colours() } });
  }
  cases.push({ name: `${type}-materials`, input: {}, output: R.materials() });
}
report(writeGolden('models/ground-armorstations.json', { module: 'armorstations.js', cases }));
