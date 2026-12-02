#!/usr/bin/env node
// Golden traces for game/js/units/armor/tankmodel.js buildM60A3Mesh (RenderKit surface on; canvases from the stub) and
// through it armorloft.js and mggeo.js's M85 / coax port: `build` (every object: name, type, parent, visible,
// matrixWorld; per mesh its geometry digest and material; the instanced track links' matrices; the handles; the
// tables the model reads), `anim-<k>` (animate in sequence: suspension travel, track positions, turret, gun, recoil,
// cupola, hatches, TTS doors, searchlight, inside view, a thrown track; one state with the tank placed in the world),
// `belt` (beltPath / beltAt on the last state's circles), `materials`. Rust: native/crates/ngc-models-ground/tests/tankmodel.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/groundwalk.mjs';

useThree();
installCanvasStub();
const TM = await game('units/armor/tankmodel.js');
const { M60A3 } = await game('units/armor/m60a3.js');

const cases = [];
// the lofted shells carry every buffer (their normals are central differences over sin / cos: compared value by value)
const R = recorder({ fullGeo: o => process.env.FULL === '1' || o.name === 'hullShell' || o.name === 'turretShell' });
const api = TM.buildM60A3Mesh();
const g = api.group;
const index = new Map(); { let i = 0; g.traverse(o => index.set(o, i++)); }
const ix = o => index.get(o);
const b = R.walk(g, true);
const heat = []; g.traverse(o => { if (o.userData && o.userData.heat !== undefined) heat.push([ix(o), o.userData.heat]); });
cases.push({ name: 'build', input: {}, output: {
  objects: b.rows, geometries: b.geoList, heat,
  handles: { hull: ix(api.hull), turret: ix(api.turret), gun: ix(api.gun), recoil: ix(api.recoil), cupola: ix(api.cupola), mg50: ix(api.mg50), shell: api.shell.map(ix), glassIn: api.glassIn.map(ix),
    hatches: [ix(api.hatches.driver), ix(api.hatches.loader), ix(api.hatches.cupola)], tts: api.tts.map(ix), searchlight: [ix(api.searchlight.group), ix(api.searchlight.lens), ix(api.searchlight.door)],
    gear: api.gear.map(rg => ({ group: ix(rg.group), wheels: rg.wheels.map(w => [ix(w.piv), ix(w.spin)]), sphere: [rg.group.children.find(c => c.isInstancedMesh).boundingSphere.center.toArray(), rg.group.children.find(c => c.isInstancedMesh).boundingSphere.radius] })) },
  tables: { DWG: TM.DWG, TANK: TM.TANK, RETURN: M60A3.TRACK.RETURN, TEETH: M60A3.TRACK.REAR.teeth },
} });
const six = (a, k) => Array.from({ length: 6 }, (_, i) => a + k * Math.sin(i * 1.7 + a * 3));
const states = [
  { travel: [six(0.02, 0.06), six(-0.01, 0.08)], trackPos: [0.37, -1.2], az: 0.6, el: 0.1, recoil: -0.3, cupAz: -0.4, mgEl: 0.2, hatches: { driver: 1, loader: 0.5, cupola: 1 }, tts: 0, light: 1, inside: true },
  { thrown: [true, false], trackPos: [12.5, 3.3], az: -2.5, el: -0.05, tts: 0.5, light: 0 },
  { place: [210, 6.5, -95, -0.8], travel: [six(0.05, 0.1), six(0.0, 0.12)], trackPos: [-7.25, -6.9], az: 3.0, el: 0.15, cupAz: 1.2, hatches: { cupola: 0.3 } },
  {},
];
for (const [k, s] of states.entries()) {
  if (s.place) { g.position.set(s.place[0], s.place[1], s.place[2]); g.rotation.y = s.place[3]; }
  const { place, ...st } = s; api.animate(st);
  cases.push({ name: `anim-${k}`, input: s, output: { objects: R.walk(g, false).rows, materials: R.colours(), belts: api.gear.map(rg => ({ len: rg.path.len, n: rg.path.pts.length, pts: rg.path.pts.flat() })) } });
}
// beltAt on the last belt at awkward arc lengths (negative, past the end, on a point)
{ const P = api.gear[0].path, out = [];
  for (const s of [-0.7, 0, 0.01, 3.3, P.len, P.len * 2 + 0.05, -P.len * 3.5, P.pts[7][2]]) out.push(TM.beltAt(P, s, [0, 0, 0, 0]));
  cases.push({ name: 'beltAt', input: { len: P.len }, output: { at: out.flat() } }); }
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/ground-tankmodel.json', { module: 'tankmodel.js', cases }));
