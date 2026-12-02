#!/usr/bin/env node
// Golden traces for game/js/units/armor/m113model.js buildM113Mesh (RenderKit surface on; canvases from the stub) on
// tankmodel.js's running gear and mggeo.js's M2HB: the M113A2 and the M741A1 variant (`build`: every object, geometry,
// material, the instanced links, the handles; APC), then `anim-<k>` for the M113A2 (travel, track positions, the .50,
// ramp, vane, hatches, inside, a thrown track; one state placed in the world), `materials`.
// Rust: native/crates/ngc-models-ground/tests/m113model.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/groundwalk.mjs';

useThree();
installCanvasStub();
const M = await game('units/armor/m113model.js');
const { M113A2 } = await game('units/armor/m113.js');

const cases = [];
for (const variant of ['m113', 'm741']) {
  // the lofted hull carries every buffer (its normals are central differences over sin / cos: compared value by value)
  const R = recorder({ fullGeo: o => process.env.FULL === '1' || o.name === 'hullShell' });
  const api = M.buildM113Mesh(variant === 'm741' ? { variant: 'm741' } : {});
  const g = api.group;
  const index = new Map(); { let i = 0; g.traverse(o => index.set(o, i++)); }
  const ix = o => (index.has(o) ? index.get(o) : -1);
  const b = R.walk(g, true);
  const heat = []; g.traverse(o => { if (o.userData && o.userData.heat !== undefined) heat.push([ix(o), o.userData.heat]); });
  cases.push({ name: `${variant}-build`, input: { variant }, output: {
    objects: b.rows, geometries: b.geoList, heat, apc: M.APC, teeth: M113A2.TRACK.FRONT.teeth, pivot: M113A2.MG.PIVOT,
    handles: { hull: ix(api.hull), shell: api.shell.map(ix), glassIn: api.glassIn.map(ix), cupola: ix(api.cupola), mg: ix(api.mg), mgEl: ix(api.mgEl), ramp: ix(api.ramp), vane: ix(api.vane),
      hatches: [ix(api.hatches.driver), ix(api.hatches.cupola), ix(api.hatches.cargo)], gear: api.gear.map(rg => ({ group: ix(rg.group), wheels: rg.wheels.map(w => [ix(w.piv), ix(w.spin)]) })) },
  } });
  if (variant === 'm113') {
    const five = (a, k) => Array.from({ length: 5 }, (_, i) => a + k * Math.cos(i * 2.1 + a * 5));
    const states = [
      { travel: [five(0.03, 0.07), five(-0.02, 0.09)], trackPos: [1.1, -0.4], mgAz: 1.3, mgEl: 0.3, ramp: 1, vane: 1, hatches: { driver: 1, cupola: 0.5, cargo: 1 }, inside: true },
      { thrown: [false, true], trackPos: [-9.75, 4.2], mgAz: -2.8, ramp: 0.4, vane: 0.25 },
      { place: [-55, 2.25, 330, 2.6], travel: [five(0.0, 0.1), five(0.06, 0.05)], trackPos: [20.3, 19.9], hatches: { cargo: 0.2 } },
      {},
    ];
    for (const [k, s] of states.entries()) {
      if (s.place) { g.position.set(s.place[0], s.place[1], s.place[2]); g.rotation.y = s.place[3]; }
      const { place, ...st } = s; api.animate(st);
      cases.push({ name: `${variant}-anim-${k}`, input: s, output: { objects: R.walk(g, false).rows, materials: R.colours(), belts: api.gear.map(rg => ({ len: rg.path.len, n: rg.path.pts.length, pts: rg.path.pts.flat() })) } });
    }
  }
  cases.push({ name: `${variant}-materials`, input: {}, output: R.materials() });
}
report(writeGolden('models/ground-m113model.json', { module: 'm113model.js', cases }));
