#!/usr/bin/env node
// Golden traces for game/js/units/wheeled/m35model.js buildM35Mesh (RenderKit surface on; canvases from the stub):
// `build` (every object, geometry, material; the handles; M35_DIMS), then `anim-<k>`: setVariant / animate / charModel
// in sequence (one state with the truck placed in the world, where the propeller shafts' lookAt reads the
// differential as a world point), and `materials`. Rust: native/crates/ngc-models-ground/tests/m35model.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/groundwalk.mjs';

useThree();
installCanvasStub();
const M = await game('units/wheeled/m35model.js');
const MK = await game('units/wheeled/modelkit.js');

const cases = [];
const R = recorder();
const api = M.buildM35Mesh();
const g = api.group;
const index = new Map(); { let i = 0; g.traverse(o => index.set(o, i++)); }
const ix = o => index.get(o);
const b = R.walk(g, true);
const P = api.parts;
cases.push({ name: 'build', input: {}, output: {
  objects: b.rows, geometries: b.geoList, dims: M.M35_DIMS,
  handles: { shell: api.shell.map(ix), screen: ix(P.screen), cabTop: ix(P.cabTop), bows: ix(P.bows), cover: ix(P.cover), seats: ix(P.seats), ring: ix(P.ring), m2: ix(P.m2), spare: ix(P.spare),
    wheels: api.wheels.map(w => ({ corner: ix(w.corner), steer: ix(w.steerG), wm: ix(w.wm), tyres: w.tyres.map(ix), side: w.side })) },
} });
const wl = (dy, steer, spin, flat) => ({ dy, steer, spin, flat });
const states = [
  { variant: { cover: 'bows', ring: true, seats: 'up' }, look: { wheels: [wl(0.06, 0.25, 2, 0), wl(0.02, 0.27, 2.1, 0), wl(-0.1, 0, 2.2, 0), wl(0.12, 0, 2.2, 1), wl(0.08, 0, 2.3, 0), wl(-0.05, 0, 2.3, 0)] } },
  { variant: { cover: 'off', screen: 'down', seats: 'down' }, look: { wheels: [wl(-0.03, -0.38, -1, 0), wl(0.04, -0.36, -1, 0.5), wl(0.2, 0, -1.1, 0), wl(-0.2, 0, -1.1, 0), wl(0, 0, -1.2, 0), wl(0.01, 0, -1.2, 0)] } },
  { variant: { cover: 'canvas', ring: false, screen: 'up' }, place: [-340, 12.25, 815, -2.2], look: { wheels: [wl(0.03, 0.05, 9, 0), wl(0.01, 0.05, 9, 0), wl(0.05, 0, 9.1, 0), wl(-0.02, 0, 9.1, 0), wl(0.04, 0, 9.2, 0), wl(0.0, 0, 9.2, 0)] } },
  { look: { wheels: [wl(0.1, 0.1, 0.2, 0)] } },
  { char: true },
  { char: false },
];
for (const [k, s] of states.entries()) {
  if (s.variant) api.setVariant(s.variant);
  if (s.place) { g.position.set(s.place[0], s.place[1], s.place[2]); g.rotation.y = s.place[3]; }
  if (s.look) api.animate(s.look);
  if (s.char !== undefined) MK.charModel(g, s.char);
  cases.push({ name: `anim-${k}`, input: s, output: { objects: R.walk(g, false).rows, materials: R.colours() } });
}
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/ground-m35model.json', { module: 'm35model.js', cases }));
