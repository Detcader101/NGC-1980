#!/usr/bin/env node
// Golden traces for game/js/units/wheeled/m151model.js buildM151Mesh (RenderKit surface on; canvases from the stub):
// `build` (every object: name, type, parent, visible, matrixWorld; per mesh its geometry digest and material; the
// handles the API returns; M151_DIMS), then `anim-<k>`: setVariant / animate / charModel in sequence (objects and the
// mesh materials after each; one state with the model placed in the world, where animate's lookAt reads the hub
// position as a world point), and `materials` (every material that appeared, with the textures' sizes).
// Rust: native/crates/ngc-models-ground/tests/m151model.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/groundwalk.mjs';

useThree();
installCanvasStub();
const M = await game('units/wheeled/m151model.js');
const MK = await game('units/wheeled/modelkit.js');

const cases = [];
const R = recorder();
const api = M.buildM151Mesh();
const g = api.group;
const index = new Map(); { let i = 0; g.traverse(o => index.set(o, i++)); }
const ix = o => index.get(o);
const b = R.walk(g, true);
cases.push({ name: 'build', input: {}, output: {
  objects: b.rows, geometries: b.geoList, dims: M.M151_DIMS,
  handles: { shell: api.shell.map(ix), screen: ix(api.parts.screen), top: ix(api.parts.top), mount: ix(api.parts.mount), gun: ix(api.parts.gun), star: ix(api.parts.star), spare: ix(api.parts.spare),
    wheels: api.wheels.map(w => ({ corner: ix(w.corner), steer: ix(w.steerG), wm: ix(w.wm), arm: ix(w.arm), spring: ix(w.spring), side: w.side })) },
} });
const wl = (dy, steer, spin, camber, flat) => ({ dy, steer, spin, camber, flat });
const states = [
  { variant: { top: 'canvas' }, look: { wheels: [wl(0.05, 0.3, 1.2, 0.02, 0), wl(-0.04, 0.28, 1.25, -0.01, 0), wl(0.1, 0, 1.3, 0.03, 1), wl(-0.08, 0, 1.1, 0, 0)] } },
  { variant: { screen: 'down' }, look: { wheels: [wl(-0.09, -0.45, 7.5, -0.03, 0), wl(0.07, -0.47, 7.4, 0.02, 0.5), wl(0, 0, 7.7, 0, 0), wl(0.02, 0, 7.6, -0.02, 0)] } },
  { variant: { screen: 'up', mount: 'none' }, place: [120, 4.5, -60, 0.7], look: { wheels: [wl(0.02, 0.1, -3, 0.01, 0), wl(0.01, 0.1, -3, 0, 0), wl(-0.03, 0, -3.1, 0, 0), wl(0.04, 0, -2.9, 0.01, 0)] } },
  { look: { wheels: [wl(0.06, 0.2, 0.4, 0, 0), wl(0.05, 0.2, 0.4, 0, 0)] } },
  { char: true },
  { char: false, variant: { top: 'off', mount: 'm60' } },
];
for (const [k, s] of states.entries()) {
  if (s.variant) api.setVariant(s.variant);
  if (s.place) { g.position.set(s.place[0], s.place[1], s.place[2]); g.rotation.y = s.place[3]; }
  if (s.look) api.animate(s.look);
  if (s.char !== undefined) MK.charModel(g, s.char);
  cases.push({ name: `anim-${k}`, input: s, output: { objects: R.walk(g, false).rows, materials: R.colours() } });
}
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/ground-m151model.json', { module: 'm151model.js', cases }));
