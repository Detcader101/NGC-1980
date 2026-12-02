#!/usr/bin/env node
// Production viewmodel contracts. No renderer: these checks cannot establish subjective animation quality.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { activeIdle, compileTrack, sampleChannel, stepSpring } from '../game/js/units/infantry/animation.js';
import { createRifleman } from '../game/js/units/infantry/rifleman.js';
register('data:text/javascript,' + encodeURIComponent(`export async function resolve(s,c,n){return s==='three'?{url:${JSON.stringify(new URL('../game/vendor/three.module.min.js', import.meta.url).href)},shortCircuit:true}:n(s,c);}`));
globalThis.location = { search: '?rk=figures' }; // Exercise the production fitted surface; rk=0 parity has a separate rendered check.
const THREE = await import('three');
const { createViewmodel, solveArm } = await import('../game/js/units/infantry/viewmodel.js');
const { createBodyVM } = await import('../game/js/units/infantry/bodyvm.js');
const { createThrowVM } = await import('../game/js/units/infantry/throwvm.js');
const { buildHand } = await import('../game/js/units/infantry/handrig.js');
const { handSocket } = await import('../game/js/units/infantry/handposes.js');
let passed = 0, failed = 0;
function test(name, fn) { try { fn(); passed++; console.log('PASS ' + name); } catch (e) { failed++; console.error('FAIL ' + name + ': ' + e.message); } }
const close = (a, b, eps = 1e-10) => assert.ok(Math.abs(a - b) < eps, `${a} != ${b}`);
const ground = { groundY: () => 0 };
const fixture = () => { const R = createRifleman({ loadout: 'range', seed: 1980, swayScale: 0 }), vm = createViewmodel(); R.step(1 / 120, {}, ground); vm.update(0, R); return { R, vm }; };
const shot = (weapon = 'M16A1') => ({ e: 'wpn', weapon, ev: { e: 'shot', w: weapon } });

for (const damping of [0.65, 0.82, 1]) test(`spring ${damping}: identical fixed-target response at 30/60/120/240 Hz`, () => {
  const expected = { x: -0.2, v: 2 }; stepSpring(expected, 'x', 'v', 0.1, 18, damping, 1);
  for (const hz of [30, 60, 120, 240]) { const s = { x: -0.2, v: 2 }; for (let i = 0; i < hz; i++) stepSpring(s, 'x', 'v', 0.1, 18, damping, 1 / hz); close(s.x, expected.x); close(s.v, expected.v); }
});
test('spring skips paused/invalid time and stays finite after a two-second stall', () => {
  const s = { x: 0.2, v: 2 }; for (const dt of [0, -1, NaN, Infinity]) stepSpring(s, 'x', 'v', 0, 24, 0.78, dt);
  assert.deepEqual(s, { x: 0.2, v: 2 }); stepSpring(s, 'x', 'v', 0, 24, 0.78, 2); assert.ok(Number.isFinite(s.x + s.v)); assert.ok(Math.abs(s.x) < 1e-10);
});
test('unrelated magazine/visibility keys do not restart wrist interpolation', () => {
  const plain = compileTrack([[0, { L: 0 }], [1, { L: 1 }]]), sparse = compileTrack([[0, { L: 0 }], [0.3, { mag: false }], [0.55, { charge: 1 }], [1, { L: 1 }]]);
  for (let i = 0; i <= 1000; i++) { const a = sampleChannel(plain, 'L', i / 1000, 0), b = sampleChannel(sparse, 'L', i / 1000, 0); close(a.a + (a.b - a.a) * a.t, b.a + (b.b - b.a) * b.t); }
});
test('idle has bounded movement, long still intervals and no cycle discontinuity', () => {
  let still = 0, maximum = 0, step = 0, prev = activeIdle(0);
  for (let i = 0; i < 7300; i++) { const v = activeIdle(i / 1000); assert.ok(v >= 0 && v <= 1); if (v === 0) still++; maximum = Math.max(maximum, v); step = Math.max(step, Math.abs(v - prev)); prev = v; }
  assert.ok(still > 6000 && maximum > 0.99 && step < 0.009); close(activeIdle(7.3 - 1e-8), activeIdle(7.3 + 1e-8));
});

for (const side of ['L', 'R']) {
  const hand = buildHand(side), mesh = hand.children[0], g = mesh.geometry;
  test(`${side} standalone bone hand: one skinned mesh, ten bones, valid weights and <=3200 triangles`, () => {
    assert.equal(hand.children.length, 1); assert.ok(mesh.isSkinnedMesh); assert.equal(mesh.skeleton.bones.length, 10); assert.ok(g.attributes.position.count / 3 <= 3200);
    for (const name of ['position', 'normal', 'color']) assert.ok([...g.attributes[name].array].every(Number.isFinite));
    for (let i = 0; i < g.attributes.position.count; i++) { close(g.attributes.skinWeight.getX(i), 1); assert.ok(g.attributes.skinIndex.getX(i) < 10); }
  });
  test(`${side} standalone bone hand: opening moves finger vertices, preserves wrist and rest pose`, () => {
    const wrist = hand.userData.wrist.clone(), position = new THREE.Vector3(), rest = [];
    hand.updateMatrixWorld(true); mesh.skeleton.update();
    for (let i = 0; i < g.attributes.position.count; i += 37) { position.fromBufferAttribute(g.attributes.position, i); mesh.applyBoneTransform(i, position); rest.push(position.clone()); }
    hand.userData.pose(1); hand.updateMatrixWorld(true); mesh.skeleton.update(); let moved = 0;
    for (let i = 0, j = 0; i < g.attributes.position.count; i += 37, j++) { position.fromBufferAttribute(g.attributes.position, i); mesh.applyBoneTransform(i, position); assert.ok(position.toArray().every(Number.isFinite)); moved = Math.max(moved, position.distanceTo(rest[j])); }
    assert.ok(moved > 0.03 && moved < 0.2); assert.deepEqual(hand.userData.wrist, wrist);
    hand.userData.pose(0); hand.updateMatrixWorld(true); mesh.skeleton.update();
    for (let i = 0, j = 0; i < g.attributes.position.count; i += 37, j++) { position.fromBufferAttribute(g.attributes.position, i); mesh.applyBoneTransform(i, position); assert.ok(position.distanceTo(rest[j]) < 1e-10); }
  });
  test(`${side} standalone bone hand: index extends independently of the gripping fingers`, () => {
    hand.userData.pose(0, 1); assert.ok(Math.abs(mesh.skeleton.bones[1].rotation.y) > 1); close(mesh.skeleton.bones[3].rotation.y, 0);
  });
}

const fitted = fixture();
const vertex = new THREE.Vector3(), expectedVertex = new THREE.Vector3();
function matchesSurface(mesh, attribute, message) {
  for (let i = 0; i < attribute.count; i++) {
    mesh.getVertexPosition(i, vertex); expectedVertex.fromBufferAttribute(attribute, i);
    assert.ok(vertex.distanceTo(expectedVertex) < 1e-8, `${message}, vertex ${i}`);
  }
}
for (const side of ['L', 'R']) {
  test(`${side} production hand: one visible welded surface retains skin material and matching morph topology`, () => {
    const hand = fitted.vm.arms[side].hand, d = hand.userData, mesh = d.activeProfile.shapes.grip, g = mesh.geometry;
    assert.ok(d.poseRig && typeof d.pose === 'function');
    assert.deepEqual(hand.children.filter(c => c.visible && c.isMesh), [mesh]); assert.ok(!mesh.isSkinnedMesh);
    assert.equal(g.userData.handSurface, 'LP/SDF'); assert.ok(g.index && g.index.count > 0);
    assert.ok(mesh.material.isMeshStandardMaterial); assert.equal(mesh.material.name, 'RKfig/person');
    for (const name of ['position', 'normal', 'color', 'aFig', 'aRM']) {
      assert.equal(g.attributes[name].count, g.attributes.position.count);
      assert.ok([...g.attributes[name].array].every(Number.isFinite), name);
    }
    for (const name of ['position', 'normal']) {
      assert.equal(g.morphAttributes[name].length, 3);
      for (const a of g.morphAttributes[name]) { assert.equal(a.count, g.attributes.position.count); assert.ok([...a.array].every(Number.isFinite)); }
    }
    assert.equal(g.morphAttributes.position[0], d.activeProfile.shapes.open.geometry.attributes.position);
    assert.equal(g.morphAttributes.position[1], d.rail.geometry.attributes.position);
    assert.equal(g.morphAttributes.position[2], d.activeProfile.indexGeometry.attributes.position);
  });
  test(`${side} production hand: grip/open/rail vertices and authored wrist endpoints stay exact`, () => {
    const d = fitted.vm.arms[side].hand.userData, p = d.activeProfile, mesh = p.shapes.grip;
    for (const [open, index, rail, target, wrist] of [
      [0, 0, 0, mesh.geometry.attributes.position, p.wrist],
      [1, 1, 0, p.shapes.open.geometry.attributes.position, p.wrist],
      [0, 1, 1, d.rail.geometry.attributes.position, d.rail.wrist],
      [1, 0, 1, d.rail.geometry.attributes.position, d.rail.wrist],
    ]) {
      d.pose(open, index); d.poseRig.setRail(rail); matchesSurface(mesh, target, 'authored endpoint');
      assert.ok(d.wrist.distanceTo(wrist) < 1e-12);
    }
    d.poseRig.setRail(0.5); assert.ok(d.wrist.distanceTo(p.wrist.clone().lerp(d.rail.wrist, 0.5)) < 1e-12);
    d.poseRig.setRail(0); d.pose(0, 0);
  });
  test(`${side} production hand: index and other distal fingers move independently on every weapon fit`, () => {
    const { R, vm } = fitted;
    for (const slot of [0, 1, 2, 3]) {
      R.slot = slot; vm.update(0, R); const d = vm.arms[side].hand.userData, p = d.activeProfile, mesh = p.shapes.grip;
      const base = mesh.geometry.attributes.position, open = p.shapes.open.geometry.attributes.position;
      // Select distal anatomy in the authored open pose: the thumb and webbing are behind z=-0.07 m.
      const indexSites = [], otherSites = [];
      for (let i = 0; i < open.count; i++) if (open.getZ(i) < -0.07) {
        if (open.getY(i) > (d.trigger ? 0.047 : 0.032)) indexSites.push(i);
        if (open.getY(i) < -0.005) otherSites.push(i);
      }
      assert.ok(indexSites.length > 20 && otherSites.length > 20, 'distal anatomical samples exist');
      for (const [amount, index, moving, fixed] of [[0, 1, indexSites, otherSites], [1, 0, otherSites, indexSites]]) {
        d.pose(amount, index); d.poseRig.setRail(0); let movement = 0;
        for (const i of moving) { mesh.getVertexPosition(i, vertex); movement = Math.max(movement, vertex.distanceTo(expectedVertex.fromBufferAttribute(base, i))); }
        assert.ok(movement > 0.02, `slot ${slot}: requested distal fingers move, ${movement} m`);
        for (const i of fixed) { mesh.getVertexPosition(i, vertex); assert.ok(vertex.distanceTo(expectedVertex.fromBufferAttribute(base, i)) < 1e-7, `slot ${slot}: independent distal finger ${i} stays at grip`); }
      }
      d.pose(0, 1); matchesSurface(mesh, p.indexGeometry.attributes.position, 'index-only surface');
    }
    R.slot = 0; vm.update(0, R);
  });
  test(`${side} production hand: cached weapon profiles restore with no per-pose geometry or material mutation`, () => {
    const { R, vm } = fitted, d = vm.arms[side].hand.userData, profiles = new Map();
    for (const slot of [0, 1, 2, 3]) { R.slot = slot; vm.update(0, R); profiles.set(slot, d.activeProfile); }
    const count = d.profiles.size;
    for (const slot of [2, 0, 3, 1, 0]) {
      R.slot = slot; vm.update(0, R); const p = d.activeProfile, mesh = p.shapes.grip, g = mesh.geometry, material = mesh.material;
      assert.equal(p, profiles.get(slot)); assert.deepEqual(vm.arms[side].hand.children.filter(c => c.visible && c.isMesh), [mesh]);
      const original = Object.fromEntries(Object.entries(g.attributes).map(([key, value]) => [key, value.array.slice()]));
      for (let i = 0; i <= 120; i++) { d.pose(i / 120, 1 - i / 120); d.poseRig.setRail(Math.sin(i / 120 * Math.PI) ** 2); }
      assert.equal(mesh.geometry, g); assert.equal(mesh.material, material);
      for (const [key, values] of Object.entries(original)) assert.deepEqual(g.attributes[key].array, values);
      d.poseRig.setRail(0); d.pose(0, 0); matchesSurface(mesh, g.attributes.position, 'restored grip');
    }
    assert.equal(d.profiles.size, count); R.slot = 0; vm.update(0, R);
  });
}

test('render substeps consume each queued shot once despite reused R.events', () => {
  const { R, vm } = fixture(), events = [shot(), shot(), shot()]; vm.enqueueEvents(events); vm.enqueueEvents(events); R.events.push(...events);
  for (let i = 0; i < 12; i++) vm.update(1 / 60, R);
  assert.equal(vm.animation.shots, 3); assert.equal(vm.animation.queued, 0); assert.equal(vm.animation.brassAllocated, 3);
});
test('simulation events survive several fixed steps before the next render', () => {
  const { R, vm } = fixture(); let count = 0; R.cur.mode = 2;
  for (let i = 0; i < 240; i++) {
    R.step(1 / 120, { fire: true }, ground); count += R.events.filter(e => e.e === 'wpn' && e.ev.e === 'shot').length; vm.enqueueEvents(R.events);
    if (i % 5 === 4) for (let j = 0; j < 5; j++) vm.update(1 / 120, R);
  }
  assert.ok(count > 10); assert.equal(vm.animation.shots, count); assert.equal(vm.animation.dropped, 0);
});
for (const source of ['body', 'walker']) test(`${source} landing source accepts authoritative event exactly once`, () => {
  const { R, vm } = fixture(); vm.landingSource = source;
  R.events.push({ e: 'body', ev: { e: 'land', v: 5 } }, { e: 'walker', ev: { e: 'land', v: 5 } }); vm.enqueueEvents(R.events);
  for (let i = 0; i < 5; i++) vm.update(1 / 60, R);
  assert.equal(vm.animation.landings, 1); assert.ok(vm.motion.land < 0); assert.ok(Math.abs(vm.motion.land) < 0.02);
});
test('bounded event queue reports overflow and consumes retained events once', () => {
  const { R, vm } = fixture(); vm.enqueueEvents(Array.from({ length: 80 }, () => shot())); assert.equal(vm.animation.queued, 64); assert.equal(vm.animation.dropped, 16);
  vm.update(0, R); assert.equal(vm.animation.shots, 64); assert.equal(vm.animation.brass, 24); assert.ok(vm.animation.brassAllocated <= 24);
});
test('queued shots from a different weapon do not kick or eject from the current gun', () => {
  const { R, vm } = fixture(); vm.enqueueEvents([shot('M72A2'), shot('M1911A1')]); vm.update(1 / 60, R);
  assert.equal(vm.animation.shots, 2); assert.equal(vm.animation.brass, 0); close(vm.kick.z, 0); close(vm.kick.p, 0);
});
test('brass geometry is reused after expiration and stays bounded during long bursts', () => {
  const { R, vm } = fixture();
  const burst = () => { for (let i = 0; i < 200; i++) { vm.enqueueEvents([shot()]); vm.update(1 / 120, R); } vm.update(1, R); };
  burst(); const allocated = vm.animation.brassAllocated; assert.ok(allocated <= 24); assert.equal(vm.animation.brass, 0);
  burst(); assert.equal(vm.animation.brassAllocated, allocated);
});
test('flash survives all substeps until a rendered frame sees it', () => {
  const { R, vm } = fixture(); vm.enqueueEvents([shot()]); for (let i = 0; i < 6; i++) vm.update(1 / 60, R);
  let seen = false;
  const renderer = { xr: {}, autoClear: true, clearDepth() {}, render(scene) { seen ||= scene.children[2].children.some(o => o.isGroup && o.visible && o.children.some(c => c.material?.blending === THREE.AdditiveBlending)); } };
  vm.render(renderer, new THREE.PerspectiveCamera()); assert.ok(seen);
  seen = false; vm.update(0, R); vm.render(renderer, new THREE.PerspectiveCamera()); assert.equal(seen, false);
});

const paths = [[0, false, 'tactical'], [0, false, 'speed'], [0, false, 'charge'], [0, false, 'inspect'], [0, true, 'reload'], [1, false, 'reload'], [1, false, 'barrel'], [2, false, 'extend'], [3, false, 'tactical'], [3, false, 'speed'], [3, false, 'inspect']];
for (const [slot, gl, action] of paths) test(`${slot}/${gl ? 'GL/' : ''}${action}: hands and weapon remain continuous through sparse keys`, () => {
  const { R, vm } = fixture(); R.slot = slot; R.glMode = gl; const W = R.cur; W.act = { name: action, t: 0, dur: 5, keys: [] }; vm.update(0.2, R);
  let previous, max = 0;
  for (let i = 0; i <= 1000; i++) {
    W.act.t = i / 1000 * 5; vm.update(0, R); const points = [vm.arms.L.hand.position.clone(), vm.arms.R.hand.position.clone(), vm.model.group.position.clone()];
    assert.ok(points.every(p => p.toArray().every(Number.isFinite)));
    if (previous) for (let j = 0; j < points.length; j++) max = Math.max(max, points[j].distanceTo(previous[j])); previous = points;
  }
  assert.ok(max < 0.025, `largest 0.1%-duration step ${max} m`);
});
test('M203 reload presents only the held round and preserves the carrier rifle magazine', () => {
  const { R, vm } = fixture(); R.glMode = true; R.cur.act = { name: 'reload', t: 0.68, dur: 1, keys: [] }; vm.update(0.2, R);
  assert.ok(vm.handRound.visible && vm.handRound.parent.visible); assert.equal(vm.handMagazine.visible, false); assert.equal(vm.state.mag, 'in');
});
test('cycling weapons reuses models and resets mechanical pose from current simulation state', () => {
  const { R, vm } = fixture(), rifle = vm.model, mag = vm.handMagazine; R.cur.act = { name: 'checkMag', t: 0.5, dur: 1, keys: [] }; vm.update(0.2, R); assert.ok(mag.visible);
  R.cur.act = null; for (const slot of [1, 2, 3, 0]) { R.slot = slot; vm.update(0.2, R); }
  assert.equal(vm.model, rifle); assert.equal(vm.handMagazine, mag); assert.equal(mag.visible, false); assert.equal(vm.state.mag, 'in'); assert.equal(vm.animation.cachedWeapons, 4);
});
test('resetMotion clears transient effects while preserving caches, gameplay and lifetime counters', () => {
  const { R, vm } = fixture(), W = R.cur, mag = W.mag, model = vm.model; vm.enqueueEvents([shot(), { e: 'body', ev: { e: 'land', v: 5 } }]); vm.update(1 / 60, R); vm.enqueueEvents([shot()]);
  vm.resetMotion(); assert.equal(vm.animation.queued, 0); assert.equal(vm.animation.brass, 0); assert.equal(vm.animation.shots, 1); assert.equal(vm.lastYaw, null); assert.equal(vm.lastPitch, null);
  for (const obj of [vm.kick, vm.lag, vm.motion]) for (const value of Object.values(obj)) close(value, 0);
  assert.equal(vm.model, model); assert.equal(R.cur, W); assert.equal(W.mag, mag); vm.update(0, R); assert.ok(vm.model.group.position.toArray().every(Number.isFinite));
});
test('full ADS suppresses decorative gait, velocity and idle offsets at the sight line', () => {
  const { R, vm } = fixture(), S = R.soldier; S.ads = 1; S.aimYaw = S.camYaw = S.aimPitch = S.camPitch = 0; vm.update(0, R);
  const p = vm.model.group.position.clone(), q = vm.model.group.quaternion.clone();
  for (let i = 0; i < 240; i++) {
    S.gaitPhase = i * 0.1; S.gait = i % 3 ? 'run' : 'walk'; S.speed = 4; S.vel.x = Math.sin(i * 0.1) * 4; S.vel.z = -4; S.breathPhase = i * 0.1; vm.update(1 / 60, R);
    assert.ok(vm.model.group.position.distanceTo(p) < 1e-10); assert.ok(vm.model.group.quaternion.angleTo(q) < 1e-7);
  }
});
test('cancelled action preserves instantaneous hand/weapon pose then returns to ready', () => {
  const { R, vm } = fixture(); R.cur.act = { name: 'inspect', t: 0.4, dur: 1, keys: [] }; vm.update(0.2, R);
  const p = vm.model.group.position.clone(), hand = vm.arms.L.hand.position.clone(); R.cur.act = null; vm.update(0, R);
  assert.ok(vm.model.group.position.distanceTo(p) < 1e-10); assert.ok(vm.arms.L.hand.position.distanceTo(hand) < 1e-10);
  for (let i = 0; i < 180; i++) vm.update(1 / 120, R);
  assert.equal(vm.animation.action, null); assert.ok(vm.model.group.position.toArray().every(Number.isFinite));
});
test('presentation leaves actual weapon actions, ammunition, movement and aim unchanged', () => {
  const { R, vm } = fixture(), control = createRifleman({ loadout: 'range', seed: 1980, swayScale: 0 }); control.step(1 / 120, {}, ground);
  for (let i = 0; i < 960; i++) {
    const input = { move: [0, i > 700 ? 1 : 0], ads: i > 600, fire: i > 600 && i < 700, actions: i === 0 ? ['reload'] : i === 560 ? ['inspect'] : [] };
    R.step(1 / 120, input, ground); control.step(1 / 120, input, ground); vm.enqueueEvents(R.events); vm.update(1 / 120, R);
  }
  for (let i = 0; i < R.slots.length; i++) {
    const a = R.slots[i], b = control.slots[i];
    for (const key of ['bolt', 'roundsFired', 'mode']) assert.equal(a[key], b[key]); assert.deepEqual(a.chamber, b.chamber);
    // Independent fixtures allocate distinct item IDs from the module-wide sequence.
    const contents = item => item && Object.fromEntries(Object.entries(item).filter(([key]) => key !== 'id'));
    assert.deepEqual(contents(a.mag), contents(b.mag)); assert.equal(a.act?.name, b.act?.name);
  }
  for (const key of ['ads', 'aimYaw', 'aimPitch', 'camYaw', 'camPitch', 'speed', 'gaitPhase']) close(R.soldier[key], control.soldier[key]);
  assert.deepEqual(R.soldier.pos, control.soldier.pos); assert.deepEqual(R.soldier.vel, control.soldier.vel);
});
function connectedArm(arm) {
  const elbow = new THREE.Vector3(0, -0.31, 0).applyQuaternion(arm.up.quaternion).add(arm.up.position);
  const cuff = new THREE.Vector3(0, -0.28, 0).applyQuaternion(arm.fo.quaternion).add(arm.fo.position);
  arm.hand.updateMatrix(); const wrist = arm.hand.userData.wrist.clone().applyMatrix4(arm.hand.matrix);
  assert.ok(elbow.distanceTo(arm.fo.position) < 1e-8, 'upper sleeve connects to elbow');
  assert.ok(cuff.distanceTo(wrist) < 1e-8, `forearm connects to wrist; gap ${cuff.distanceTo(wrist)} m`);
  close(arm.up.position.distanceTo(elbow), 0.31); close(arm.fo.position.distanceTo(cuff), 0.28);
  assert.deepEqual(arm.up.scale.toArray(), [1, 1, 1]); assert.deepEqual(arm.fo.scale.toArray(), [1, 1, 1]);
  return wrist;
}
for (const constrained of [false, true]) test(`${constrained ? 'free-hand' : 'anchored'} reach solve connects fixed-length sleeves across reachable/unreachable targets`, () => {
  const { vm } = fixture(), arm = vm.arms.R, shoulder = arm.sh.clone();
  for (const distance of [0, 0.02, 0.033, 0.1, 0.4, 0.587, 0.8, 2]) for (const direction of [new THREE.Vector3(0, -1, 0), new THREE.Vector3(0, 0, -1), arm.pole.clone().normalize()]) {
    const target = shoulder.clone().addScaledVector(direction, distance); arm.hand.quaternion.setFromEuler(new THREE.Euler(0.3, -0.2, 0.1));
    arm.hand.position.copy(target).sub(arm.hand.userData.wrist.clone().applyQuaternion(arm.hand.quaternion)); const q = arm.hand.quaternion.clone();
    solveArm(arm, target, constrained); const actual = connectedArm(arm);
    assert.deepEqual(arm.sh, shoulder); assert.ok(arm.hand.quaternion.angleTo(q) < 1e-7);
    if (!constrained || (distance >= 0.033 && distance <= 0.587)) assert.ok(actual.distanceTo(target) < 1e-8, 'reachable/anchored wrist stays exact');
    if (constrained) { assert.deepEqual(arm.up.position, shoulder); assert.ok(actual.distanceTo(shoulder) <= 0.587 + 1e-8); }
  }
});
test('production rifle and machine-gun hand anchors retain contact with connected forearms', () => {
  const { R, vm } = fixture();
  for (const slot of [0, 1]) for (const ads of [0, 1]) {
    R.slot = slot; R.soldier.ads = ads; vm.update(0, R);
    for (const side of ['L', 'R']) connectedArm(vm.arms[side]);
    const socket = handSocket(vm.model.key, 'L', 'fore', !!vm.model.parts.glBarrel); assert.ok(socket);
    const expected = new THREE.Vector3().fromArray(vm.model.anchors.fore).add(new THREE.Vector3().fromArray(socket.offset)).applyQuaternion(vm.model.group.quaternion).add(vm.model.group.position);
    const rotation = vm.model.group.quaternion.clone().multiply(socket.rotation);
    assert.ok(vm.arms.L.hand.position.distanceTo(expected) < 1e-8, 'authored fitted support socket is not moved to shorten reach');
    assert.ok(vm.arms.L.hand.quaternion.angleTo(rotation) < 1e-7, 'support socket orientation is retained');
  }
});
test('body aid/swim/ladder poses connect wrists throughout pitched overlay blends', () => {
  const { R, vm } = fixture(), body = createBodyVM(vm);
  for (const mode of ['aid', 'swim', 'ladder']) for (const pitch of [-1.2, -0.6, 0, 0.7]) for (let i = 0; i < 45; i++) {
    vm.update(1 / 60, R); body.update(1 / 60, { mode, pitch, region: 'legL', item: 'dress', speed: 0.8, climbY: i / 60 });
    for (const side of ['L', 'R']) connectedArm(vm.arms[side]);
  }
});
test('overhand/underhand throw phases retain connected wrists and the held release point', () => {
  const { R, vm } = fixture(), throwing = createThrowVM(vm);
  for (const under of [false, true]) for (const phase of ['draw', 'pin', 'ready', 'cook', 'throw', 'recover']) for (let i = 0; i <= 40; i++) {
    vm.update(1 / 120, R); throwing.update(1 / 120, { kind: 'frag', phase, p: i / 40, under });
    for (const side of ['L', 'R']) connectedArm(vm.arms[side]);
    const actual = throwing.held.getWorldPosition(new THREE.Vector3()); assert.ok(actual.distanceTo(throwing.rel) < 1e-8);
  }
});
for (const slot of [0, 1]) test(`${slot === 0 ? 'M16' : 'M60'} body overlay entry/exit retains continuous connected wrists at zero weight`, () => {
  const { R, vm } = fixture(); R.slot = slot;
  for (const mode of ['aid', 'swim', 'ladder']) {
    const body = createBodyVM(vm), state = { mode, pitch: -0.8, region: 'legL', item: 'dress', speed: 0, climbY: 1 };
    vm.update(0, R); let previous = ['L', 'R'].map(s => vm.arms[s].hand.position.clone());
    const sample = (dt, st, limit) => {
      vm.update(0, R); body.update(dt, st);
      for (let i = 0; i < 2; i++) { const arm = vm.arms[i ? 'R' : 'L']; connectedArm(arm); const step = arm.hand.position.distanceTo(previous[i]); assert.ok(step < limit, `${mode} wrist step ${step} m at weight ${body.k}`); previous[i].copy(arm.hand.position); }
    };
    sample(1e-6, state, 1e-6); // The first nonzero weight must not instantly lose the gun's virtual shoulder.
    for (let i = 0; i < 60; i++) sample(1 / 240, state, 0.04);
    while (body.k > 1 / 240 / 0.3 + 1e-6) sample(1 / 240, null, 0.04);
    sample((body.k - 1e-6) * 0.3, null, 0.04); // Stop just above the final zero-weight return.
    sample(1e-6, null, 1e-6); assert.equal(body.k, 0);
  }
});
for (const action of ['speed', 'tactical']) test(`M1911 ${action}: locked slide waits through insertion for the simulation release`, () => {
  const { R, vm } = fixture(); R.slot = 3; const W = R.cur; W.bolt = 'locked'; W.chamber = null; W.mag.rounds = 0;
  assert.ok(W.start(action, { inv: R.inv })); const release = W.act.keys.find(k => k[1] === 'slideRelease')[0]; let heldAfterInsertion = 0, closedAtRelease = false;
  for (let i = 0; i < 1200 && W.act; i++) {
    R.step(1 / 240, {}, ground); vm.update(0, R);
    if (W.act && W.act.t / W.act.dur < release) { close(vm.state.slide, 1); if (W.mag?.rounds > 0) heldAfterInsertion++; }
    if (W.bolt === 'fwd') { close(vm.state.slide, 0); assert.ok(W.chamber); closedAtRelease = true; }
  }
  assert.ok(heldAfterInsertion > 10 && closedAtRelease); assert.equal(W.act, null);
});
test('M1911 loaded speed reload never opens a slide that does not need releasing', () => {
  const { R, vm } = fixture(); R.slot = 3; const W = R.cur; assert.ok(W.chamber); assert.ok(W.start('speed', { inv: R.inv }));
  assert.equal(W.act.keys.some(k => k[1] === 'slideRelease'), false);
  for (let i = 0; i < 600 && W.act; i++) { R.step(1 / 240, {}, ground); vm.update(0, R); close(vm.state.slide, 0); }
  assert.equal(W.act, null);
});
console.log(`${passed} passed, ${failed} failed`);
process.exitCode = failed ? 1 : 0;
