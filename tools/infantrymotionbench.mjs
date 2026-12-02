#!/usr/bin/env node
// Contact and continuity contracts for production infantry posing. No renderer or DOM needed.
import { register } from 'node:module';
import { gaitFoot, stepLength } from '../game/js/units/infantry/locomotion.js';
import { createSoldier } from '../game/js/units/infantry/soldier.js';
register('data:text/javascript,' + encodeURIComponent(`export async function resolve(s,c,n){return s==='three'?{url:${JSON.stringify(new URL('../game/vendor/three.module.min.js',import.meta.url).href)},shortCircuit:true}:n(s,c);}`));
const THREE = await import('three');
const { createSkeleton, buildMarine, makePose, poseSkeleton, LEN } = await import('../game/js/units/infantry/soldiermodel.js');
const { createViewmodel } = await import('../game/js/units/infantry/viewmodel.js');
const { createBodyVM } = await import('../game/js/units/infantry/bodyvm.js');
let passed = 0, failed = 0;
function check(name, ok, detail) { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail == null ? '' : ': ' + (typeof detail === 'object' ? JSON.stringify(detail) : detail)}`); ok ? passed++ : failed++; }
const TAU = Math.PI * 2, a = new THREE.Vector3(), b = new THREE.Vector3();
const world = (sk, bone, out = new THREE.Vector3()) => sk.bones[bone].getWorldPosition(out);

for (const speed of [0, 0.1, 1.52, 2.74, 5.8]) {
  let seam = 0, minLift = Infinity, maxLift = 0, opposition = 0;
  for (let n = 0; n < 240; n++) {
    const ph = n / 240 * TAU, L = gaitFoot(ph, speed), R = gaitFoot(ph + Math.PI, speed, 1);
    minLift = Math.min(minLift, L.lift); maxLift = Math.max(maxLift, L.lift); opposition = Math.max(opposition, Math.abs(L.along - R.along), Math.abs(L.lift - R.lift));
  }
  const left = gaitFoot(TAU - 1e-7, speed), right = gaitFoot(1e-7, speed);
  seam = Math.hypot(left.along - right.along, left.lift - right.lift);
  check(`gait ${speed} m/s periodic and alternating`, seam < 1e-5 && opposition < 1e-9 && minLift >= 0 && maxLift < 0.25, { seam, opposition, maxLift });
}

// Constant-speed, constant-heading support should be stationary in world space, including strafing/backpedal.
for (const speed of [1.52, 2.74, 5.8]) for (const [forward, right, label] of [[1, 0, 'forward'], [-1, 0, 'backward'], [0, 1, 'strafe'], [Math.SQRT1_2, Math.SQRT1_2, 'diagonal']]) {
  const sk = createSkeleton(), cycle = 2 * stepLength(speed) / speed, dt = cycle / 240;
  let maxSlide = 0, limbError = 0, floor = Infinity, last = [null, null];
  for (let n = 0; n < 480; n++) {
    const ph = n / 240 * TAU, pose = makePose({ speed, gait: 'walk', gaitPhase: ph, moveF: forward * speed, moveR: right * speed });
    sk.root.position.set(right * speed * n * dt, 0, -forward * speed * n * dt);
    poseSkeleton(sk, pose, dt);
    for (let i = 0; i < 2; i++) {
      const side = i ? 'R' : 'L', foot = gaitFoot(ph, speed, i), ankle = world(sk, 'foot' + side);
      if (foot.support && last[i]) maxSlide = Math.max(maxSlide, ankle.distanceTo(last[i]));
      last[i] = foot.support ? ankle : null;
      limbError = Math.max(limbError, Math.abs(world(sk, 'thigh' + side, a).distanceTo(world(sk, 'shin' + side, b)) - LEN.thigh), Math.abs(world(sk, 'shin' + side, a).distanceTo(ankle) - LEN.shin));
      for (const x of [-0.0525, 0.0525]) for (const z of [-0.19, 0.07]) {
        a.set(x, -0.071, z); sk.bones['foot' + side].localToWorld(a); floor = Math.min(floor, a.y);
      }
    }
  }
  check(`${label} ${speed} m/s: support boot holds ground and limb lengths`, maxSlide < 0.001 && limbError < 1e-6 && floor > -0.002, { maxSlide, limbError, lowestSole: floor });
}

// Every locomotion/special-pose transition is finite; a contact solve must never affect swimming/climbing/down.
const sk = createSkeleton();
let allFinite = true;
for (const stance of ['stand', 'crouch', 'prone']) for (let i = 0; i <= 60; i++) {
  poseSkeleton(sk, makePose({ stance, stanceFrom: 'stand', stanceTo: stance, stanceT: i / 60, gaitPhase: i / 60 * TAU, speed: 2.74, moveF: 2.74, lean: 1, breath: 0.9 }), 1 / 60);
  allFinite &&= Object.values(sk.bones).every(b => b.matrixWorld.elements.every(Number.isFinite));
}
check('stance blends remain finite at lean and breathing extremes', allFinite);
for (const extra of [{ down: true }, { seat: true }, { climb: 0.3 }, { swim: { ph: 0.4, speed: 1 } }]) {
  poseSkeleton(sk, makePose(extra), 0);
  check(`special pose bypasses standing foot solve ${Object.keys(extra)[0]}`, Math.abs(sk.bones.pelvis.position.y - ({ down: 0.13, seat: 0.52, climb: 0.9, swim: 1.2 }[Object.keys(extra)[0]])) < 1e-8);
}

// The merged look-people mode cache must contain the corrected standing pose, not its pre-contact ankles.
// Otherwise the first tiny seat/ladder/swim transition jumps back toward the uncorrected standing gait.
for (const extra of [{ seat: true }, { climb: 0.3 }, { swim: { ph: 0.4, speed: 1 } }]) {
  const transitioning = createSkeleton(), moving = makePose({ speed: 2.74, gait: 'run', gaitPhase: 1.1, moveF: 2.74 });
  poseSkeleton(transitioning, moving, 1 / 60);
  const before = ['pelvis', 'footL', 'footR'].map(bone => world(transitioning, bone));
  poseSkeleton(transitioning, makePose(extra), 1e-7);
  const entryStep = Math.max(...['pelvis', 'footL', 'footR'].map((bone, i) => world(transitioning, bone).distanceTo(before[i])));
  check(`${Object.keys(extra)[0]} mode starts from the grounded standing pose`, entryStep < 1e-5, entryStep);
}

const marine = buildMarine({ weapon: 'M16A1' });
for (const name of ['tactical', 'speed', 'reload', 'charge', 'ia', 'checkMag']) {
  let maxStep = 0, previous;
  for (let i = 0; i <= 200; i++) {
    poseSkeleton(marine, makePose({ action: { name, p: i / 200 } }), 0);
    const wrist = world(marine, 'handL');
    if (previous) maxStep = Math.max(maxStep, wrist.distanceTo(previous)); previous = wrist;
  }
  check(`${name}: no midpoint wrist teleport`, maxStep < 0.045, maxStep);
}

// The same deterministic target phase drives a two-sided lateral bob, including wraps.
const soldier = createSoldier({ rng: () => 0.5, walkMode: true, swayScale: 0 });
let minBob = Infinity, maxBob = -Infinity, maxJump = 0, prev = 0;
for (let i = 0; i < 1200; i++) {
  soldier.step(1 / 120, { move: [0, 1] }, { groundY: () => 0 });
  if (i > 240) { minBob = Math.min(minBob, soldier.bob.x); maxBob = Math.max(maxBob, soldier.bob.x); maxJump = Math.max(maxJump, Math.abs(soldier.bob.x - prev)); }
  prev = soldier.bob.x;
}
check('lateral head bob crosses both sides without phase-wrap kick', minBob < -0.003 && maxBob > 0.003 && maxJump < 0.002, { minBob, maxBob, maxJump });
check('pose uses simulation stride length', Math.abs(soldier.pose().stepLength - stepLength(soldier.speed)) < 1e-10);
soldier.step(1 / 120, { move: [0, 1], stance: 'prone' }, { groundY: () => 0 });
check('stance transition exports the stride actually used by the simulation', soldier.stanceT < 1 && soldier.stanceTo === 'prone' && soldier.pose().stepLength === stepLength(soldier.speed, 'prone'));

// Special-action wrists must remain continuous when an internal cycle wraps or an overlay exits.
const vm = createViewmodel(), body = createBodyVM(vm);
body.update(0.3, { mode: 'swim', speed: 0 });
let maxScullJump = 0, previousScull = vm.arms.L.hand.position.clone();
for (let i = 0; i < 1200; i++) {
  body.update(1 / 240, { mode: 'swim', speed: 0 });
  maxScullJump = Math.max(maxScullJump, previousScull.distanceTo(vm.arms.L.hand.position));
  previousScull.copy(vm.arms.L.hand.position);
}
check('stationary swimming has no wrist jump at cycle wrap', maxScullJump < 0.003, maxScullJump);
for (const target of [{ mode: 'ladder', climbY: 0.53, pitch: 0.7 }, { mode: 'aid', region: 'head', pitch: -0.5, item: 'dress' }]) {
  body.update(0.3, target);
  const before = vm.arms.L.hand.position.clone();
  body.update(1 / 240, null);
  check(`${target.mode}: leaving the overlay preserves its wrist target`, before.distanceTo(vm.arms.L.hand.position) < 0.004, before.distanceTo(vm.arms.L.hand.position));
}
body.update(0.3, { mode: 'aid', region: 'legL', item: 'dress' });
const pad = vm.arms.R.hand.children.find(child => child.geometry?.type === 'BoxGeometry');
const dressingWasVisible = pad?.visible;
body.update(1 / 120, { mode: 'swim', speed: 0 });
check('self-aid dressing is hidden when swimming takes over', dressingWasVisible && !pad.visible);
console.log(`${passed} passed, ${failed} failed`);
process.exitCode = failed ? 1 : 0;
