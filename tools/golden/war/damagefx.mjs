#!/usr/bin/env node
// Golden traces for the units' visible damage: game/js/sim/damagefx.js (createDamageFx: emit, stop; the particles'
// DICE: the renderer's pools take the spawns, but the dice behind them are drawn even headless and decide how many
// follow). Rust side: native/crates/ngc-war/src/damagefx.rs.
//
//   node tools/golden/war/damagefx.mjs
//
// Scripts of emit / stop calls on an emitter set (several ids, every kind, k from nothing to past 1, a vehicle's
// velocity or none, jumps that break the streak, a listener near, far, absent, or SIM MODE's proxy that reads as the
// origin) on a root that is moved and turned. Each call: its world point (the root's matrix applied, as the JS does),
// the dice it drew, the count and the emitters' state after. scorch() is the renderer's (materials).
import { writeGolden, report, sampler, mulberry32, useThree } from '../lib.mjs';
useThree();
const THREE = await import('three');
const { createDamageFx } = await import('../../../game/js/sim/damagefx.js');
const MR = mulberry32(19800051);
let draws = null;
Math.random = () => { const v = MR(); if (draws) draws.push(v); return v; };
const r = sampler(19800052);
const KINDS = ['smoke', 'fire', 'fuel', 'hyd', 'oil', 'steam', 'sparks'];
const cases = [];
for (const [name, earMode, scale] of [['near', 'near', 1.6], ['far', 'far', 1.2], ['none', 'none', 2], ['proxy', 'proxy', 1]]) {
  const root = new THREE.Object3D();
  const deep = () => { const f = function () { return P; }; const P = new Proxy(f, { get: (t, k) => k === Symbol.toPrimitive ? () => 0 : P, apply: () => P }); return P; };
  // (seventh pass: the pools' spawns recorded with their arguments; the deep proxy keeps nothing)
  let spawns = null;
  const fx = earMode === 'proxy' ? deep() : { add: { spawn: (...a) => spawns && spawns.push(['add', ...a]) }, mix: { spawn: (...a) => spawns && spawns.push(['mix', ...a]) }, ear: earMode === 'none' ? null : new THREE.Vector3(earMode === 'near' ? 100 : 4000, 50, 0) };
  const V = createDamageFx(fx, root, { scale });
  const ids = ['eng', 'tank', 'hyd1', 'wing', 'gear'];
  const steps = [];
  let p = new THREE.Vector3(r.range(-300, 300), r.range(0, 200), r.range(-300, 300)), yaw = 0;
  for (let i = 0; i < 400; i++) {
    const dt = r() < 0.05 ? 0 : r.range(0.008, 0.05), vel = r() < 0.3 ? null : new THREE.Vector3(r.range(-250, 250), r.range(-20, 20), r.range(-250, 250));
    if (vel) p.addScaledVector(vel, dt); if (r() < 0.02) p.set(r.range(-3000, 3000), r.range(0, 500), r.range(-3000, 3000));   // (a respawn: a jump)
    yaw += r.range(-0.05, 0.05);
    root.position.copy(p); root.rotation.set(r.range(-0.1, 0.1), yaw, r.range(-0.1, 0.1)); root.updateMatrixWorld(true);
    const id = r.pick(ids);
    if (r() < 0.03) { V.stop(id); steps.push({ op: 'stop', id, count: V.count }); continue; }
    const local = [r.range(-6, 6), r.range(-1, 2), r.range(-8, 8)], kind = r.pick(KINDS), k = r() < 0.1 ? r.range(-0.2, 0) : r.range(0, 1.3);
    const w = new THREE.Vector3(...local).applyMatrix4(root.matrixWorld);
    draws = []; spawns = [];
    V.emit(id, local, kind, k, dt, vel);
    steps.push({ op: 'emit', id, at: [w.x, w.y, w.z], kind, k, dt, vel: vel ? [vel.x, vel.y, vel.z] : null, draws, count: V.count, spawns: earMode === 'proxy' ? null : spawns });
    draws = null;
  }
  cases.push({ name, input: { ear: earMode === 'proxy' ? [0, 0, 0] : fx.ear ? [fx.ear.x, fx.ear.y, fx.ear.z] : null, scale }, output: { steps } });
}
report(writeGolden('war/damagefx.json', { module: 'sim/damagefx', cases }));
