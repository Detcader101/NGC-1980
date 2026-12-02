#!/usr/bin/env node
// Production Marine simulation -> presentation event contracts. No DOM, browser or renderer required.
// The flat floor intentionally makes the soldier's temporary floor diverge from the authoritative walker
// during a deep fall. The presentation must use the world collision event, then consume it exactly once.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { createMarineSim } from '../game/js/marinesim.js';
import { createRifleman } from '../game/js/units/infantry/rifleman.js';
import { SURF } from '../game/js/ground.js';
register('data:text/javascript,' + encodeURIComponent(`export async function resolve(s,c,n){return s==='three'?{url:${JSON.stringify(new URL('../game/vendor/three.module.min.js', import.meta.url).href)},shortCircuit:true}:n(s,c);}`));
const { createViewmodel } = await import('../game/js/units/infantry/viewmodel.js');

let passed = 0, failed = 0;
function test(name, fn) {
  try { const detail = fn(); passed++; console.log(`PASS ${name}${detail ? ': ' + JSON.stringify(detail) : ''}`); }
  catch (e) { failed++; console.error(`FAIL ${name}: ${e.message}`); }
}
const GR = {
  SURF, floor: () => 0,
  sample(x, z, out) { return Object.assign(out, { h: 0, surface: 'grass', water: 0, ny: 1 }); },
  collide: () => 0, ladderAt: () => null, carry() {}, settle() {},
};
const input = (fire = false) => ({ move: [0, 0], look: [0, 0], actions: [], fire });
const countShots = events => events.filter(e => e.e === 'wpn' && e.ev?.e === 'shot').length;
function marine(height = 0) {
  const ms = createMarineSim({ rng: () => 0.5, swayScale: 0 });
  ms.place(0, height, 0);
  if (height) ms.W.onGround = ms.S.onGround = false;
  ms.R.cur.mode = ms.R.cur.def.modes.indexOf('auto');
  const vm = createViewmodel(); vm.landingSource = 'walker'; vm.update(0, ms.R);
  return { ms, vm };
}
function present(vm, R, dt) {
  // Match the host: it presents at <=1/60 s even when the simulation produced several substeps' events.
  let left = dt;
  while (left > 1e-8) { const step = Math.min(left, 1 / 60); vm.update(step, R); left -= step; }
}

for (const height of [2, 5]) test(`${height} m production fall produces one landing response at actual touchdown`, () => {
  const { ms, vm } = marine(height); let body = 0, walker = 0, maxDip = 0;
  for (let frame = 0; frame < 60; frame++) {
    const events = ms.step(1 / 30, input(), GR);
    body += events.filter(e => e.e === 'body' && e.ev?.e === 'land').length;
    walker += events.filter(e => e.e === 'walker' && e.ev?.e === 'land').length;
    vm.enqueueEvents(events); present(vm, ms.R, 1 / 30);
    assert.equal(vm.animation.landings, walker, 'body-floor events must not add a presentation impulse');
    if (!walker) assert.equal(vm.motion.land, 0, 'weapon must not react before the real collision');
    maxDip = Math.max(maxDip, Math.abs(vm.motion.land));
  }
  assert.equal(walker, 1, 'fixture must include one real impact');
  assert.equal(vm.animation.landings, 1);
  assert.ok(maxDip > 0.001 && maxDip < 0.03, 'impact has a bounded visible response');
  assert.equal(vm.animation.dropped, 0);
  return { soldierLandEvents: body, worldLandEvents: walker, presentationLandings: vm.animation.landings, maxDip };
});

test('standalone rifleman still uses soldier landing events by default', () => {
  const R = createRifleman({ rng: () => 0.5, swayScale: 0 }), vm = createViewmodel();
  R.soldier.place(0, 2, 0); R.soldier.onGround = false;
  let landings = 0;
  for (let i = 0; i < 180; i++) {
    const events = R.step(1 / 120, input(), { groundY: () => 0 });
    landings += events.filter(e => e.e === 'body' && e.ev?.e === 'land').length;
    vm.enqueueEvents(events); vm.update(1 / 120, R);
  }
  assert.equal(landings, 1); assert.equal(vm.animation.landings, landings);
});

for (const hz of [120, 60, 30, 10]) test(`${hz} Hz host preserves all substep shots and repeated presentation does not replay them`, () => {
  const { ms, vm } = marine(); let shots = 0, maxBatch = 0;
  for (let frame = 0; frame < hz; frame++) {
    const events = ms.step(1 / hz, input(true), GR), count = countShots(events);
    shots += count; maxBatch = Math.max(maxBatch, count);
    vm.enqueueEvents(events); present(vm, ms.R, 1 / hz);
    // Host presentation can run again without a simulation tick, including a still frame in the review UI.
    vm.update(0, ms.R); vm.update(0, ms.R);
    assert.equal(vm.animation.shots, shots, 'lost or duplicate visual shot');
  }
  assert.ok(shots >= 10, 'fixture fired a sustained automatic burst');
  if (hz === 10) assert.ok(maxBatch > 1, 'slow host must aggregate more than one shot');
  assert.equal(vm.animation.queued, 0); assert.equal(vm.animation.dropped, 0);
  return { simulationShots: shots, presentationShots: vm.animation.shots, maxBatch };
});

test('queued shots survive reused simulation arrays and a delayed render', () => {
  const { ms, vm } = marine(); let shots = 0;
  for (let batch = 0; batch < 4; batch++) {
    const events = ms.step(0.1, input(true), GR); shots += countShots(events);
    vm.enqueueEvents(events); vm.enqueueEvents(events);
  }
  assert.ok(shots > 4); assert.equal(vm.animation.queued, shots);
  vm.update(1 / 60, ms.R);
  assert.equal(vm.animation.shots, shots); assert.equal(vm.animation.queued, 0);
  return { simulationShots: shots, presentationShots: vm.animation.shots };
});

test('exit/spawn reset clears pending effects while preserving simulation, caches and lifetime counters', () => {
  const { ms, vm } = marine();
  vm.enqueueEvents(ms.step(0.1, input(true), GR)); vm.update(1 / 60, ms.R);
  assert.ok(vm.animation.shots > 0 && vm.animation.brass > 0 && vm.kick.z !== 0);
  vm.enqueueEvents(ms.step(0.1, input(true), GR));
  assert.ok(vm.animation.queued > 0);
  const model = vm.model, shots = vm.animation.shots, cached = vm.animation.cachedWeapons;
  const state = () => JSON.stringify({ rounds: ms.R.cur.rounds, position: ms.S.pos, alive: !ms.dead });
  const before = state(); vm.resetMotion();
  assert.equal(state(), before, 'reset must never mutate gameplay');
  for (const channel of [vm.kick, vm.lag, vm.motion]) assert.ok(Object.values(channel).every(v => v === 0));
  assert.equal(vm.animation.queued, 0); assert.equal(vm.animation.brass, 0);
  assert.equal(vm.animation.shots, shots); assert.equal(vm.animation.cachedWeapons, cached); assert.equal(vm.model, model);
  vm.update(0, ms.R);
  assert.equal(vm.animation.shots, shots, 'discarded queued events cannot replay through R.events');
  assert.equal(vm.animation.brass, 0); assert.equal(vm.kick.z, 0);
  const respawn = createMarineSim({ rng: () => 0.5, swayScale: 0 }); respawn.place(0, 0, 0);
  vm.update(1 / 60, respawn.R);
  assert.equal(vm.animation.shots, shots); assert.equal(vm.animation.brass, 0);
  assert.equal(vm.model, model, 'same weapon geometry remains cached across respawn');
});

console.log(`${passed} passed, ${failed} failed`);
process.exitCode = failed ? 1 : 0;
