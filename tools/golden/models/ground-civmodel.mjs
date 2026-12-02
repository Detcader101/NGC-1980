#!/usr/bin/env node
// Golden traces for game/js/units/wheeled/civmodel.js buildCivMesh (RenderKit surface on; canvases from the stub): the
// Land Rover 109, the Hilux, the Beetle and the Lada, built in that order in one process (modelkit's wheel cache is
// shared): `<id>-build` (every object, geometry, material, the handles), `<id>-anim-<k>` (animate, a paint colour change
// with its re-baked wear colours: the painted meshes' geometry digests, the tilt off, placed in the world, charModel),
// `<id>-materials`. Rust: native/crates/ngc-models-ground/tests/civmodel.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/groundwalk.mjs';
import { geoDigest } from './_support/digest.mjs';

useThree();
installCanvasStub();
const CM = await game('units/wheeled/civmodel.js');
const MK = await game('units/wheeled/modelkit.js');
const { WHEELED } = await game('units/wheeled/index.js');

const cases = [];
const wl = (dy, steer, spin, camber, flat) => ({ dy, steer, spin, camber, flat });
for (const id of ['landrover', 'hilux', 'beetle', 'lada']) {
  const spec = WHEELED[id].spec;
  const R = recorder();
  const api = CM.buildCivMesh({ spec });
  const g = api.group;
  const index = new Map(); { let i = 0; g.traverse(o => index.set(o, i++)); }
  const ix = o => (o ? index.get(o) : null);
  const b = R.walk(g, true);
  // (the body statics in the paint: setVariant re-bakes their wear; the wells' painted boxes keep theirs)
  const paintMeshes = []; g.traverse(o => { if (o.isMesh && o.material === api.parts.paint && o.name === id + 'Body') paintMeshes.push(o); });
  cases.push({ name: `${id}-build`, input: { id }, output: {
    objects: b.rows, geometries: b.geoList, colours: spec.colours, roof: spec.roof ?? null,
    handles: { wheels: api.wheels.map(w => ({ corner: ix(w.corner), steer: ix(w.steerG), wm: ix(w.wm), side: w.side, r: w.r })), tilt: ix(api.parts.tilt), spare: ix(api.parts.spare), seats: ix(api.parts.seats), paint: paintMeshes.map(ix) },
  } });
  const states = [
    { look: { wheels: [wl(0.04, 0.3, 1.1, 0.02, 0), wl(-0.03, 0.28, 1.2, -0.01, 0), wl(0.08, 0, 1.3, 0.01, 1), wl(-0.06, 0, 1.0, 0, 0)] } },
    { variant: { colour: 3 }, look: { wheels: [wl(0, -0.4, 5, 0, 0), wl(0.02, -0.42, 5, 0, 0.5), wl(-0.1, 0, 5.1, 0, 0), wl(0.1, 0, 5.1, 0, 0)] } },
    { variant: { tilt: false, colour: -2 }, place: [64, 3.5, -210, 1.9], look: { wheels: [wl(0.01, 0.1, -2, 0, 0)] } },
    { variant: { colour: 7.6, tilt: true } },
    { char: true },
    { char: false },
  ];
  for (const [k, s] of states.entries()) {
    if (s.variant) api.setVariant(s.variant);
    if (s.place) { g.position.set(s.place[0], s.place[1], s.place[2]); g.rotation.y = s.place[3]; }
    if (s.look) api.animate(s.look);
    if (s.char !== undefined) MK.charModel(g, s.char);
    const out = { objects: R.walk(g, false).rows, materials: R.colours() };
    if (s.variant) out.paintGeo = paintMeshes.map(m => geoDigest(m.geometry));
    cases.push({ name: `${id}-anim-${k}`, input: s, output: out });
  }
  cases.push({ name: `${id}-materials`, input: {}, output: R.materials() });
}
report(writeGolden('models/ground-civmodel.json', { module: 'civmodel.js', cases }));
