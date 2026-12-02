#!/usr/bin/env node
// Golden traces for the landing craft: game/js/units/armor/lcm8.js buildLCM8Mesh (with units/wheeled/lcm8model.js,
// the truck delivery's adapter over it) and lcmDeck; game/js/units/groundwar/lcacmodel.js buildLCAC (on
// units/runaway/rwkit.js). RenderKit surface on. Rust: native/crates/ngc-models-naval/src/lcm8.rs, lcac.rs, rwkit.rs;
// test tests/landingcraft.rs.
//
//   node tools/golden/models/naval-landingcraft.mjs
//
//   lcm8/<num>    every object in traverse order (navalgeo.mjs walk), the handles
//   lcm8/anim     animate({ ramp, anchorOut }) steps, then the adapter's ramp.rotation.x writes: the pose of the tree
//   lcm8/deck     lcmDeck on a grid at four ramp angles
//   lcac/<tag>    the LCAC with groundwar.js's stencil tag and without
//   lcac/anim     animate(s, dt) steps
import { game, writeGolden, report } from '../lib.mjs';
import { setup, walker, pose } from './_support/navalgeo.mjs';
setup();
const L8 = await game('units/armor/lcm8.js');
const L8M = await game('units/wheeled/lcm8model.js');
const LC = await game('units/groundwar/lcacmodel.js');

const W = walker();
const cases = [];
const idx = g => { const list = []; g.traverse(o => list.push(o)); return o => (o ? list.indexOf(o) : -1); };
for (const num of [undefined, '8-12']) {
  const M = L8.buildLCM8Mesh(num ? { num } : {}), at = idx(M.group);
  cases.push({ name: `lcm8/${num ?? 'default'}`, input: { num: num ?? null }, output: { objects: W.walk(M.group),
    handles: { ramp: at(M.ramp), flag: at(M.flag), coxswain: at(M.coxswain), kedge: at(M.kedge), hands: M.hands.map(at) } } });
}
{
  const A = L8M.buildLCM8Mesh(), M = A.mike, steps = [];
  const STEPS = [['animate', { ramp: 0.5 }], ['animate', { ramp: -0.42, anchorOut: true }], ['animate', {}], ['set', -0.66], ['set', -1.32], ['set', 0.3], ['set', -2]];
  for (const [fn, a] of STEPS) { if (fn === 'animate') M.animate(a); else A.ramp.rotation.x = a; steps.push({ ...pose(A.group), rx: A.ramp.rotation.x }); }
  cases.push({ name: 'lcm8/anim', input: { steps: STEPS, WELL: A.WELL, BOW_Z: A.BOW_Z, L: A.L, W: A.W }, output: { steps } });
}
{
  const grid = []; for (let x = -3.6; x <= 3.6; x += 0.3) for (let z = -15; z <= 12; z += 0.25) grid.push([+x.toFixed(4) + 0, +z.toFixed(4) + 0]);
  const ramps = [1.42, 0.6, 0, -0.42];
  cases.push({ name: 'lcm8/deck', input: { grid, ramps }, output: { deck: ramps.map(r => grid.map(([x, z]) => L8.lcmDeck(x, z, r))) } });
}
for (const tag of [null, 'ᚱ⟟⋔ 04']) {
  const C = LC.buildLCAC(tag ? { tag } : {}), at = idx(C.group);
  cases.push({ name: `lcac/${tag ? 'tagged' : 'plain'}`, input: { tag }, output: { objects: W.walk(C.group), handles: { ramp: at(C.ramp), props: C.props.map(at), shadow: at(C.shadow) } } });
}
{
  const C = LC.buildLCAC({}), steps = [];
  const STEPS = [[{ ramp: 0, prop: 0, lift: 0 }, 0.016], [{ ramp: 0.3, prop: 0.5, lift: 1 }, 0.1], [{ ramp: 1, prop: -1, lift: 0.04 }, 0.5], [{ ramp: 0.75, prop: 0.2, lift: 0.9 }, 2]];
  for (const [s, dt] of STEPS) { C.animate(s, dt); steps.push(pose(C.group)); }
  cases.push({ name: 'lcac/anim', input: { steps: STEPS }, output: { steps } });
}
cases.push({ name: 'materials', input: {}, output: { materials: W.matList } });
report(writeGolden('models/naval-landingcraft.json', { module: 'units/armor/lcm8.js, units/wheeled/lcm8model.js, units/groundwar/lcacmodel.js', cases }));
