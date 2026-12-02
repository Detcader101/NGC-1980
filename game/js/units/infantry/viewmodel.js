// NGC-1980 infantry: the first-person viewmodel. Arms (ERDL sleeves, a GI watch on the left wrist, bare hands) and the
// weapon in camera space, rendered in their own pass over the world (depth cleared, near plane 5 mm) so they never
// clip into walls. Procedural animation:
//   - placement: hip / low ready, ADS exactly through the real sight line (the rear sight eyeRelief in front of the
//     eye; the M203 through its quadrant sight, raised by the set elevation), sprint (port arms), prone, weapon swap
//   - the gun follows the soldier's aim (deadzone, sway, recoil) relative to the camera; inertia from turning; bob
//   - action tracks keyed to the same fractions as weapons.js (reloads, charging, SPORTS, remedial, belt, barrel
//     change, LAW extend / arm, checks, inspect); hands parented to anchors on the weapon or free in camera space,
//     arms solved by two-bone IK from fixed shoulders
//   - shots: kick, bolt cycle, muzzle flash, brass out of the port
// API: const vm = createViewmodel(); vm.update(dt, R (rifleman), { camYawRate, camPitchRate });  vm.render(renderer, camera)
//      vm.fov(baseFov) -> the FOV to use (slight zoom on the sights)
import * as THREE from 'three';
import { Kit, KITMAT, CAMO, COL, FIG, figMat } from './meshkit.js';
import { fpHand, sleeveGeo } from './handkit.js';   // RENDERKIT figures
import { handSocket } from './handposes.js';
import { SdfKit } from './sdfmesh.js';   // ngc/look-people: the first-person hands as one blended surface
import { SdfHandRecorder } from './humanfig.js';
import { figMaterial } from './figgeo.js';
const PARTS = (() => { try { return new URLSearchParams(location.search).has('figparts'); } catch (e) { return false; } })();
// One LP SDF surface per side, meshed in a relaxed pose so fingers are not accidentally welded together when a
// fist touches itself. The SDF's own smooth-union weights bind each surface vertex to its anatomical primitives.
// Corresponding primitive frames then produce cached grip/open/rail targets with identical topology. No surface
// remeshing or vertex work happens during animation; the GPU blends the targets on one visible skin mesh.
const handSurfaces = new Map();
function handDescription(o) {
  const S = new SdfKit(), rec = new SdfHandRecorder(S, { k: 0.0026, skin: 'hand' + o.side });
  const indexPrimitives = new Set(); let fingerStart = 0;
  const w = fpHand(rec, { ...o, onFinger(i, phase) {
    if (i !== 0) return;
    if (phase === 'start') fingerStart = S.prims.length;
    else for (let j = fingerStart; j < S.prims.length; j++) indexPrimitives.add(j);
  } });
  // A nail is part of its distal phalanx. Independently rotating the embedded nail ellipsoid twists the welded
  // skin between them (especially the thumb's large roll), folding faces into apparently floating slices.
  const parents = S.prims.map((p, i) => p.mat === rec.nail && S.prims[i - 1]?.t === 0 ? i - 1 : i);
  return { S, w, parents, indexPrimitives };
}
function primitiveFrame(p) {
  const m = new THREE.Matrix4(), q = new THREE.Quaternion(), scale = new THREE.Vector3(), centre = new THREE.Vector3();
  if (p.t === 0) {
    const z = new THREE.Vector3(p.bax, p.bay, p.baz), len = z.length(); z.multiplyScalar(1 / len);
    const x = new THREE.Vector3().crossVectors(new THREE.Vector3(0, 1, 0), z).normalize();
    const y = new THREE.Vector3().crossVectors(z, x);
    q.setFromRotationMatrix(m.makeBasis(x, y, z)); centre.fromArray(p.a);
    scale.set((p.ra + p.rb) / 2, (p.ra + p.rb) / 2, len);
  } else {
    if (p.R) { const r = p.R; q.setFromRotationMatrix(m.set(r[0],r[1],r[2],0,r[3],r[4],r[5],0,r[6],r[7],r[8],0,0,0,0,1)); }
    centre.fromArray(p.c);
    if (p.t === 1) scale.fromArray(p.r);
    else if (p.t === 2) scale.set(p.b[0] + p.rad, p.b[1] + p.rad, p.b[2] + p.rad);
    else throw new Error('Unsupported hand primitive ' + p.t);
  }
  return m.compose(centre, q, scale);
}
export function sdfHandGeo(o) {
  let bind = handSurfaces.get(o.side);
  if (!bind) {
    const { S, parents, indexPrimitives } = handDescription({ side: o.side, gripR: 0.024, trigger: false, open: true });
    for (let i = 0; i < S.prims.length; i++) S.prims[i].skin = String(i);
    const s = S.mesh(0.0031, { iters: 4 }), geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(s.pos, 3)); geo.setAttribute('normal', new THREE.BufferAttribute(s.nor, 3));
    geo.setAttribute('color', new THREE.BufferAttribute(s.col, 3)); geo.setAttribute('aFig', new THREE.BufferAttribute(s.fig, 4)); geo.setAttribute('aRM', new THREE.BufferAttribute(s.rm, 2));
    geo.setIndex(s.verts > 65535 ? new THREE.Uint32BufferAttribute(s.index, 1) : new THREE.Uint16BufferAttribute(s.index, 1));
    const weights = s.skinAcc.map(acc => {
      const list = Object.entries(acc), total = list.reduce((sum, [, w]) => sum + w, 0);
      if (!(total > 0)) throw new Error('Unbound SDF hand vertex');
      return list.map(([i, w]) => [Number(i), w / total]);
    });
    bind = { geo, weights, parents, indexPrimitives, inverse: S.prims.map(p => primitiveFrame(p).invert()), tris: s.tris };
    handSurfaces.set(o.side, bind);
  }
  const { S, w } = handDescription(o);
  if (S.prims.length !== bind.inverse.length) throw new Error('Hand pose changed primitive topology');
  // The index-only target uses the same welded primitive weights and nail-parent frames as the full hand.
  const opened = o.indexOpen ? handDescription({ ...o, open: true, indexOpen: false }).S : null;
  const transforms = bind.parents.map(i => primitiveFrame(opened && bind.indexPrimitives.has(i) ? opened.prims[i] : S.prims[i]).multiply(bind.inverse[i]));
  const g = bind.geo.clone(), p = g.attributes.position, rest = bind.geo.attributes.position;
  const v = new THREE.Vector3(), sum = new THREE.Vector3();
  for (let i = 0; i < p.count; i++) {
    sum.set(0, 0, 0);
    for (const [j, weight] of bind.weights[i]) sum.addScaledVector(v.fromBufferAttribute(rest, i).applyMatrix4(transforms[j]), weight);
    p.setXYZ(i, sum.x, sum.y, sum.z);
  }
  g.computeVertexNormals(); g.computeBoundingSphere();
  g.userData.handSurface = 'LP/SDF';
  return { g, w, tris: bind.tris };
}
import { buildWeaponModel, buildItemModel, setLawReticle } from './weaponmodels.js';
import { attachFittedHandPose } from './handrig.js';
import { WEAPONS } from './weapons.js';
import { activeIdle, compileTrack, easePose, sampleChannel, stepSpring } from './animation.js';

const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), sstep = t => t * t * (3 - 2 * t), lerp = (a, b, t) => a + (b - a) * t;
const V3 = (x = 0, y = 0, z = 0) => new THREE.Vector3(x, y, z), ZERO6 = [0, 0, 0, 0, 0, 0];
const _e = new THREE.Euler(), _q = new THREE.Quaternion(), _q2 = new THREE.Quaternion(), _v = V3(), _w = V3(), _a = V3(), _b = V3(), _m = new THREE.Matrix4();

// ------------------------------------------------------------------------------------------------ placements (camera space)
// [x, y, z, pitch, yaw, roll] of the weapon frame (rear sight) relative to the eye
const HIP = { rifle: [0.115, -0.13, -0.2, 0.02, 0.06, 0.0], gl: [0.09, -0.085, -0.27, 0.04, 0.08, -0.1], mg: [0.14, -0.16, -0.22, 0.05, 0.06, 0.0], pistol: [0.06, -0.15, -0.36, 0.0, 0.035, 0], law: [0.11, -0.03, -0.03, 0.0, 0.03, 0] };
const SPRINT = { rifle: [0.03, -0.24, -0.26, 0.45, 0.95, -0.55], gl: [0.03, -0.24, -0.26, 0.45, 0.95, -0.55], mg: [0.1, -0.32, -0.2, 0.3, 1.0, -0.5], pistol: [0.12, -0.3, -0.22, -1.0, 0.1, 0], law: [0.16, -0.12, 0.02, 0.15, 0.1, 0.05] };
const PRONE = { rifle: [0.07, -0.085, -0.15, 0.0, 0.04, 0], gl: [0.07, -0.085, -0.15, 0, 0.04, 0], mg: [0.08, -0.12, -0.16, 0.0, 0.03, 0], pistol: [0.05, -0.12, -0.36, 0, 0.03, 0], law: [0.1, -0.03, -0.03, 0, 0.03, 0] };
const SHOULDER = { R: V3(0.19, -0.24, 0.16), L: V3(-0.19, -0.25, 0.14) };
const UPPER = 0.31, FORE = 0.28;

// ------------------------------------------------------------------------------------------------ action tracks
// keyframes [p, { w: weapon offset [dx,dy,dz, rx,ry,rz] (camera space, added to the base placement),
//   L / R: hand target: anchor name on the weapon ('fore', 'magwell', ...), or { c: [x,y,z] } camera space, or 'grip',
//   Lr / Rr: extra hand rotation [rx,ry,rz], mag: 'gun' | 'out' | 'L' | 'none' (where the magazine shows), magOff [x,y,z],
//   part values: charge, fa, cover, glOpen, slide, law, lawSights, barrelOff [x,y,z], barrelVis }]
// p are the fractions of weapons.js WEAPONS[key].actions[name].keys, so the visuals and the state change line up.
const POUCH = [-0.13, -0.5, -0.12], POUCH_R = [0.14, -0.5, -0.12], CHEST = [-0.05, -0.28, -0.25], DROP = [0.0, -0.75, -0.2];
const T = {
  M16A1: {
    speed: [[0, {}], [0.08, { w: [-0.07, 0.07, -0.08, 0.28, 0.38, -0.6], L: 'magBottom' }], [0.12, { mag: 'out', magOff: [0, -0.05, 0] }], [0.2, { mag: 'none', L: { c: [-0.08, -0.32, -0.3] } }],
      [0.35, { L: { c: POUCH } }], [0.55, { mag: 'L', L: { c: POUCH } }], [0.68, { L: { c: [-0.02, -0.35, -0.32] } }], [0.75, { L: 'magwell', mag: 'L' }], [0.77, { mag: 'gun' }],
      [0.86, { L: 'boltCatch', w: [-0.04, 0.05, 0.02, 0.15, 0.25, -0.4] }], [0.92, { L: 'boltCatch' }], [1, { w: [0, 0, 0, 0, 0, 0], L: 'fore' }]],
    tactical: [[0, {}], [0.06, { w: [-0.07, 0.07, -0.08, 0.28, 0.38, -0.6], L: 'magBottom' }], [0.1, { mag: 'out', magOff: [0, -0.04, 0] }], [0.14, { mag: 'L', L: { c: [-0.05, -0.3, -0.3] } }],
      [0.25, { L: { c: [-0.1, -0.42, -0.2] } }], [0.42, { L: { c: POUCH }, mag: 'none' }], [0.6, { L: { c: POUCH }, mag: 'L' }], [0.72, { L: { c: [-0.02, -0.35, -0.32] } }], [0.8, { L: 'magwell' }], [0.82, { mag: 'gun' }],
      [0.88, { L: 'boltCatch' }], [0.94, { L: 'boltCatch' }], [1, { w: [0, 0, 0, 0, 0, 0], L: 'fore' }]],
    charge: [[0, {}], [0.15, { R: 'charging', w: [0, 0.02, 0.02, 0.12, -0.05, -0.1] }], [0.25, { R: 'charging', charge: 0 }], [0.45, { charge: 1 }], [0.6, { charge: 1 }], [0.65, { charge: 0 }], [0.85, { R: 'grip' }], [1, { w: [0, 0, 0, 0, 0, 0] }]],
    boltRelease: [[0, {}], [0.4, { L: 'boltCatch', w: [0, 0.01, 0, 0.05, 0.05, -0.2] }], [0.55, { L: 'boltCatch' }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    fa: [[0, {}], [0.4, { R: 'fa', fa: 0 }], [0.5, { fa: 1 }], [0.6, { fa: 0 }], [1, { R: 'grip' }]],
    ia: [[0, {}], [0.06, { L: 'magBottom', w: [0, 0.02, 0, 0.1, 0.05, -0.3] }], [0.12, { L: 'magBottom', w: [0, 0.03, 0, 0.1, 0.05, -0.3] }], [0.14, { w: [0, 0.01, 0, 0.1, 0.05, -0.3] }],
      [0.28, { R: 'charging', L: 'fore' }], [0.38, { charge: 0 }], [0.48, { charge: 1 }], [0.62, { charge: 1, w: [-0.02, 0.03, 0, 0.1, 0.25, -0.5] }], [0.7, { charge: 0 }], [0.8, { R: 'fa', fa: 0, w: [0, 0, 0, 0.05, 0, -0.1] }], [0.85, { fa: 1 }], [0.9, { fa: 0 }], [1, { R: 'grip', w: [0, 0, 0, 0, 0, 0] }]],
    remedialStuck: [[0, {}], [0.08, { L: 'magBottom', w: [0, 0.05, 0.05, 0.4, 0.2, -0.9] }], [0.1, { mag: 'out' }], [0.12, { mag: 'L', L: { c: [-0.2, -0.4, -0.2] } }], [0.2, { R: 'charging', charge: 1 }], [0.25, { L: { c: [-0.15, -0.45, -0.25] }, mag: 'none' }],
      [0.35, { L: { c: [-0.06, 0.02, -0.75] } }], [0.75, { L: { c: [-0.06, 0.02, -0.75] } }], [0.8, { L: { c: POUCH }, mag: 'L' }], [0.85, { L: 'magwell' }], [0.86, { mag: 'gun' }], [0.95, { charge: 0, R: 'charging' }], [1, { R: 'grip', L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    remedialDouble: [[0, {}], [0.08, { R: 'charging', w: [0, 0.03, 0.02, 0.2, 0.1, -0.5] }], [0.12, { charge: 1 }], [0.2, { R: 'grip', charge: 0 }], [0.25, { L: 'magBottom', mag: 'out', magOff: [0, -0.06, 0] }], [0.3, { mag: 'L', L: { c: [-0.15, -0.4, -0.25] } }],
      [0.4, { R: 'charging', charge: 1 }], [0.47, { charge: 0 }], [0.55, { charge: 1 }], [0.62, { charge: 0, R: 'grip' }], [0.7, { L: 'magwell' }], [0.72, { mag: 'gun' }], [0.85, { R: 'charging', charge: 1 }], [0.92, { charge: 0 }], [1, { R: 'grip', L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    checkMag: [[0, {}], [0.15, { L: 'magBottom', w: [0, 0.02, 0, 0.1, 0.1, -0.4] }], [0.22, { mag: 'L', L: { c: [-0.07, -0.18, -0.32] }, Lr: [0.3, 0.6, 0.4] }], [0.7, { L: { c: [-0.07, -0.18, -0.32] } }], [0.78, { L: 'magwell' }], [0.8, { mag: 'gun' }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    checkChamber: [[0, {}], [0.2, { L: 'charging', w: [-0.02, 0.03, 0.02, 0.15, 0.2, -0.55] }], [0.35, { charge: 0.35 }], [0.7, { charge: 0.35 }], [0.82, { charge: 0 }], [0.88, { R: 'fa', fa: 1 }], [0.94, { fa: 0 }], [1, { L: 'fore', R: 'grip', w: [0, 0, 0, 0, 0, 0] }]],
    inspect: [[0, {}], [0.25, { w: [-0.05, 0.05, -0.08, 0.2, 0.9, -0.5] }], [0.6, { w: [-0.05, 0.03, -0.1, 0.1, 0.5, 0.4] }], [1, { w: [0, 0, 0, 0, 0, 0] }]],
  },
  M203: {
    reload: [[0, {}], [0.1, { L: 'glFore', w: [0, 0.02, 0, 0.1, 0.05, -0.3] }], [0.15, { glOpen: 0 }], [0.3, { glOpen: 1 }], [0.45, { L: { c: [-0.08, -0.3, -0.3] } }], [0.55, { L: { c: POUCH } }], [0.62, { L: { c: POUCH }, round: true }],
      [0.72, { L: 'glBreech' }], [0.76, { L: 'glBreech', round: false }], [0.82, { L: 'glFore' }], [0.9, { glOpen: 0 }], [1, { L: 'magGrip', w: [0, 0, 0, 0, 0, 0] }]],
    open: [[0, {}], [0.4, { L: 'glFore' }], [0.8, { glOpen: 1 }], [1, { glOpen: 1, L: 'magGrip' }]],
    ia: [[0, {}], [0.2, { L: 'glFore' }], [0.3, { glOpen: 0 }], [0.45, { glOpen: 1 }], [0.7, { glOpen: 1 }], [0.85, { glOpen: 0 }], [1, { L: 'magGrip' }]],
    inspect: [[0, {}], [0.3, { w: [-0.05, 0.05, -0.08, 0.2, 0.9, -0.5] }], [1, { w: [0, 0, 0, 0, 0, 0] }]],
  },
  M60: {
    reload: [[0, {}], [0.06, { L: 'cover', w: [0, 0.05, -0.05, 0.25, 0.15, 0.25] }], [0.1, { cover: 0 }], [0.18, { cover: 1 }], [0.25, { L: 'beltEntry', belt: 0 }], [0.32, { L: { c: [-0.25, -0.3, -0.25] } }],
      [0.45, { L: { c: [-0.15, -0.5, -0.1] } }], [0.55, { L: { c: [-0.2, -0.25, -0.35] }, belt: 1 }], [0.6, { L: 'beltEntry' }], [0.68, { L: 'cover' }], [0.75, { cover: 0 }], [0.82, { R: 'charging' }], [0.88, { charge: 1 }], [0.95, { charge: 0 }], [1, { R: 'grip', L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    charge: [[0, {}], [0.25, { R: 'charging', w: [0, 0.02, 0, 0.1, -0.05, -0.15] }], [0.35, { charge: 0 }], [0.55, { charge: 1 }], [0.7, { charge: 0 }], [1, { R: 'grip', w: [0, 0, 0, 0, 0, 0] }]],
    ia: [[0, {}], [0.2, { R: 'charging', w: [0, 0.02, 0, 0.1, -0.05, -0.15] }], [0.3, { charge: 0 }], [0.45, { charge: 1 }], [0.6, { charge: 0 }], [1, { R: 'grip', w: [0, 0, 0, 0, 0, 0] }]],
    remedialStuck: [[0, {}], [0.1, { L: 'cover', cover: 0, w: [0, 0.05, -0.05, 0.25, 0.15, 0.25] }], [0.15, { cover: 1 }], [0.3, { L: 'beltEntry', belt: 0 }], [0.5, { L: { c: [-0.06, 0.0, -0.7] } }], [0.7, { L: { c: [-0.06, 0.0, -0.7] } }], [0.8, { L: 'beltEntry', belt: 1 }], [0.85, { L: 'cover', cover: 0 }], [0.95, { R: 'charging', charge: 1 }], [1, { charge: 0, R: 'grip', L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    barrel: [[0, {}], [0.1, { L: 'barrelLatch', w: [0.05, 0.05, -0.1, 0.1, 0.4, 0.3] }], [0.15, { L: 'barrelLatch' }], [0.22, { L: 'handle' }], [0.3, { barrelOff: [0, 0, 0] }], [0.42, { barrelOff: [-0.05, -0.1, -0.35] }], [0.48, { barrelOff: [-0.3, -0.5, -0.2], barrelVis: false, L: { c: [-0.3, -0.4, -0.3] } }],
      [0.5, { L: { c: [-0.3, -0.45, -0.1] } }], [0.58, { L: { c: [-0.2, -0.3, -0.4] }, barrelOff: [-0.05, -0.1, -0.4], barrelVis: true }], [0.7, { barrelOff: [0, 0, 0], L: 'handle' }], [0.8, { L: 'barrelLatch' }], [0.86, { L: 'barrelLatch' }], [1, { L: 'fore', barrelOff: null, w: [0, 0, 0, 0, 0, 0] }]],
    breakBelt: [[0, {}], [0.3, { L: 'beltEntry' }], [0.6, { L: { c: [-0.3, -0.3, -0.25] }, belt: 0 }], [1, { L: 'fore' }]],
    checkChamber: [[0, {}], [0.15, { L: 'cover', w: [0, 0.04, -0.04, 0.2, 0.1, 0.2] }], [0.22, { cover: 0 }], [0.32, { cover: 1 }], [0.7, { cover: 1 }], [0.85, { cover: 0 }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    inspect: [[0, {}], [0.3, { w: [-0.05, 0.08, -0.1, 0.15, 0.7, 0.4] }], [1, { w: [0, 0, 0, 0, 0, 0] }]],
  },
  M72A2: {
    extend: [[0, { w: [-0.1, -0.15, -0.25, 0, -1.2, 0], law: 0, lawSights: 0 }], [0.15, { L: 'fore', R: 'grip' }], [0.35, { R: 'rearCap' }], [0.6, { law: 1 }], [0.75, { lawSights: 0 }], [0.85, { lawSights: 1 }], [1, { R: 'grip', w: [0, 0, 0, 0, 0, 0] }]],
    arm: [[0, {}], [0.4, { R: 'grip', w: [0, 0.01, 0, 0.05, 0, 0] }], [0.6, { armed: true }], [1, { w: [0, 0, 0, 0, 0, 0] }]],
    collapse: [[0, {}], [0.2, { w: [-0.1, -0.15, -0.25, 0, -1.2, 0] }], [0.3, { lawSights: 0 }], [0.6, { law: 0 }], [1, { law: 0, lawSights: 0 }]],
    ia: [[0, {}], [0.5, { R: 'grip' }], [1, {}]],
    inspect: [[0, {}], [0.4, { w: [-0.05, 0.03, -0.1, 0.1, 0.5, 0.2] }], [1, { w: [0, 0, 0, 0, 0, 0] }]],
  },
  M1911A1: {
    speed: [[0, {}], [0.1, { w: [0, 0.03, 0.05, 0.25, 0.05, 0.2], L: { c: [-0.08, -0.25, -0.35] } }], [0.14, { mag: 'out', magOff: [0, -0.1, 0.02] }], [0.2, { mag: 'none' }], [0.4, { L: { c: POUCH } }], [0.55, { mag: 'L', L: { c: POUCH } }], [0.7, { L: 'magwell' }], [0.75, { mag: 'gun' }], [0.86, { R: 'grip', L: 'slideStop' }], [0.9, { slide: 0 }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    tactical: [[0, {}], [0.1, { w: [0, 0.03, 0.05, 0.25, 0.05, 0.2], L: 'magwell' }], [0.12, { mag: 'L' }], [0.3, { L: { c: [-0.1, -0.4, -0.2] } }], [0.45, { L: { c: POUCH }, mag: 'none' }], [0.6, { L: { c: POUCH }, mag: 'L' }], [0.8, { L: 'magwell' }], [0.82, { mag: 'gun' }], [0.92, { slide: 0 }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    charge: [[0, {}], [0.3, { L: 'slideRear', w: [0, 0.02, 0.05, 0.15, 0, 0.3] }], [0.4, { slide: 0 }], [0.55, { slide: 1 }], [0.7, { slide: 0 }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    ia: [[0, {}], [0.12, { L: 'magwell', w: [0, 0.02, 0.05, 0.15, 0, 0.3] }], [0.2, { L: 'magwell' }], [0.4, { L: 'slideRear' }], [0.5, { slide: 0 }], [0.62, { slide: 1 }], [0.75, { slide: 0 }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    checkMag: [[0, {}], [0.2, { L: 'magwell', w: [0, 0.03, 0.05, 0.25, 0, 0.3] }], [0.27, { mag: 'L', L: { c: [-0.06, -0.15, -0.3] }, Lr: [0.3, 0.6, 0.4] }], [0.68, { L: { c: [-0.06, -0.15, -0.3] } }], [0.75, { L: 'magwell' }], [0.77, { mag: 'gun' }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    checkChamber: [[0, {}], [0.25, { L: 'slideRear', w: [0, 0.02, 0.05, 0.15, 0.2, 0.4] }], [0.35, { slide: 0 }], [0.5, { slide: 0.35 }], [0.68, { slide: 0.35 }], [0.78, { slide: 0 }], [1, { L: 'fore', w: [0, 0, 0, 0, 0, 0] }]],
    inspect: [[0, {}], [0.3, { w: [0.0, 0.05, 0.1, 0.2, 1.1, 0.6] }], [0.65, { w: [0.0, 0.05, 0.1, 0.1, -0.6, -0.5] }], [1, { w: [0, 0, 0, 0, 0, 0] }]],
  },
};
function evalTrack(track, p) {
  const out = {}; let k0 = track[0], k1 = track[track.length - 1];
  for (let i = 0; i < track.length; i++) { if (track[i][0] <= p) { Object.assign(out, track[i][1]); k0 = track[i]; } else { k1 = track[i]; break; } }
  // interpolation targets: the next keyframe's values for the same keys
  const t = k1[0] > k0[0] ? sstep(clamp((p - k0[0]) / (k1[0] - k0[0]), 0, 1)) : 1;
  return { s: out, next: k1[1], t };
}

const CLIPS = Object.fromEntries(Object.entries(T).map(([key, actions]) => [key,
  Object.fromEntries(Object.entries(actions).map(([name, frames]) => [name, compileTrack(frames)]))]));

// ------------------------------------------------------------------------------------------------ arms and hands
function sleeveMat() { return KITMAT.lambert(); }
// RENDERKIT figures: smooth physical hands and sleeves (handkit.js); one material each, made once
let _fpSkin = null, _fpCloth = null;
const fpSkinMat = () => _fpSkin || (_fpSkin = figMaterial({ camo: 'erdl', seed: 1, skin: 0xc69a78 }));
const fpClothMat = () => _fpCloth || (_fpCloth = figMat('fabric', { side: THREE.DoubleSide }));
function buildHand(side) {
  if (FIG) {   // LP welded SDF skin is the only figure hand; every profile carries the same presentation metadata.
    const g = new THREE.Group();
    Object.assign(g.userData, { profiles: new Map(), side, shape: 'grip', openAmount: 0, railAmount: 0, wrist: V3() });
    attachFittedHandPose(g);
    fitHand(g, side === 'L' ? 0.024 : 0.017, side === 'R'); return g;
  }
  const s = side === 'L' ? -1 : 1, k = new Kit(), skin = CAMO.vary(COL.skin, 0.05, 0.02), knuckle = 0xbb8c68, crease = 0x9c6c4c, nail = 0xd8b8a0;
  k.box(0.024, 0.086, 0.07, skin, [s * 0.031, 0, 0.024]);                                                       // palm (on the near side of the grip)
  k.box(0.012, 0.082, 0.06, skin, [s * 0.046, 0, 0.03]);                                                        // back of the hand
  for (let i = 0; i < 4; i++) {
    const y = 0.031 - i * 0.021, l = [0.95, 1, 0.97, 0.82][i];
    k.box(0.016, 0.018, 0.016, knuckle, [s * 0.046, y, -0.012]);                                                // knuckle
    k.box(0.046 * l, 0.017, 0.019, skin, [s * 0.012, y, -0.027]);                                             // proximal phalanx across the front of the grip
    k.box(0.019, 0.016, 0.026 * l, skin, [s * -0.022, y, -0.012]);                                            // middle phalanx round the far side
    k.box(0.006, 0.013, 0.012, nail, [s * -0.032, y, 0.004 * l]);                                             // nail
    if (i < 3) k.box(0.05, 0.003, 0.02, crease, [s * 0.012, y - 0.0105, -0.027]);                             // the gap between fingers
  }
  k.box(0.022, 0.024, 0.04, skin, [s * 0.026, 0.05, 0.018], [0, 0, 0]);                                        // thumb, base
  k.box(0.02, 0.02, 0.034, skin, [s * -0.004, 0.056, -0.004], [0, s * 0.35, 0]);                               // thumb over the top
  k.box(0.008, 0.012, 0.012, nail, [s * -0.018, 0.064, -0.012]);
  k.box(0.032, 0.058, 0.05, skin, [s * 0.036, 0.0, 0.072]);                                                    // heel of the hand / wrist
  const m = k.mesh(new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true, side: THREE.DoubleSide }), 'hand' + side);
  const g = new THREE.Group(); g.add(m); g.userData.wrist = V3(s * 0.036, 0, 0.097); return g;
}
function fitHand(g,gripR,trigger,thumb='wrap') {
  const data=g.userData;if(!data.profiles)return;
  if(data.gripR===gripR&&data.trigger===trigger&&data.thumb===thumb)return;data.gripR=gripR;data.trigger=trigger;data.thumb=thumb;
  const key=gripR+':'+trigger+':'+thumb;if(data.profile===key)return;
  if(data.shapes)for(const mesh of Object.values(data.shapes))mesh.visible=false;
  let profile=data.profiles.get(key);
  if(!profile){
    const side = data.side, a = sdfHandGeo({ side, gripR, trigger, thumb }), b = sdfHandGeo({ side, gripR, trigger, thumb, open: true }), index = sdfHandGeo({ side, gripR, trigger, thumb, indexOpen: true });
    if (!data.rail) { const rail = sdfHandGeo({ side, gripR: 0.017, trigger: false }); data.rail = { geometry: rail.g, wrist: rail.w.wrist }; }
    const grip = new THREE.Mesh(a.g, fpSkinMat()), open = new THREE.Mesh(b.g, fpSkinMat());
    grip.name = 'hand' + side; open.name = 'handOpen' + side;
    // All profiles deform the same welded SDF surface: fingers, webbing and nails have matching vertices.
    grip.geometry.morphAttributes.position = [open.geometry.attributes.position, data.rail.geometry.attributes.position, index.g.attributes.position];
    grip.geometry.morphAttributes.normal = [open.geometry.attributes.normal, data.rail.geometry.attributes.normal, index.g.attributes.normal]; grip.updateMorphTargets();
    g.add(grip); profile = { shapes: { grip, open }, wrist: a.w.wrist, tris: a.tris, indexGeometry: index.g }; data.profiles.set(key, profile);
  }
  data.profile=key;data.activeProfile=profile;data.wrist.copy(profile.wrist);data.tris=profile.tris;data.shapes=profile.shapes;
  profile.shapes.grip.visible=true;profile.shapes.open.visible=false;profile.shapes.grip.morphTargetInfluences[0]=data.openAmount;
  data.poseRig?.apply();
}
function railGrip(g,amount){
  g.userData.poseRig?.setRail(amount);
}

function buildSegment(len, r0, r1, side, watch, fore = false) {   // along -y from the joint; sleeve camo
  if (FIG) {   // RENDERKIT figures: a round sleeve with fabric folds, the cuff standing off the wrist, the GI watch
    const k = new Kit(), cloth = CAMO.erdl(0.06, side === 'L' ? 3 : 5), sd = side === 'L' ? 3 : 7;
    k.add(sleeveGeo(len, r0 * 1.04, r1 * (fore ? 1.1 : 1.0), { seed: sd + (fore ? 1 : 0), folds: 1, cuff: fore, seg: 24, rows: 18 }), cloth, [0, 0, 0], [0, 0, 0], null, 'local');
    if(!fore)k.ellip(r1*1.07,r1*1.07,r1,cloth,[0,-len+0.008,0],[0,0,0],20,'local'); // fabric over the flexing elbow, closes both sleeve ends
    let kSleeve = k.pos.length / 3;   // (ngc/look-people: the cloth vertices so far)
    if (fore) {   // the cuff's hem: a rolled edge round the opening (the sleeve's inside is not a dark hole), the button tab
      const rc = r1 * 1.1 * 1.05 + 0.002;
      k.add(new THREE.TorusGeometry(rc, 0.0035, 6, 24).rotateX(Math.PI / 2), CAMO.erdl(0.06, sd + 2), [0, -len + 0.001, 0], [0, 0, 0], null, 'local');
      kSleeve = k.pos.length / 3;
      k.rbox(0.014, 0.03, 0.006, 0.0025, 0x4c5a35, [0, -len + 0.02, rc + 0.001], [0, 0, 0], 1);
      k.cyl(0.0035, 0.0035, 0.002, 0x2a2a20, [0, -len + 0.012, rc + 0.005], 'z', 8);
    }
    if (watch) {   // GI watch on the left wrist, under the cuff's edge: OD nylon band, black case, crystal
      const y = -len + 0.03;
      k.add(new THREE.TorusGeometry(r1 * 0.98, 0.004, 6, 20).rotateX(Math.PI / 2), CAMO.surface(0x3e4030,'webbing'), [0, y, 0], [0, 0, 0], [1, 2.2, 1]);
      k.cyl(0.017, 0.018, 0.009, CAMO.surface(0x151515,'steel'), [0, y, -(r1 + 0.004)], 'z', 16);
      k.cyl(0.0145, 0.0145, 0.002, CAMO.surface(0xcfcbb8,'plastic'), [0, y, -(r1 + 0.009)], 'z', 16);
      k.box(0.0012, 0.009, 0.0005, 0x101010, [0, y + 0.0035, -(r1 + 0.0102)]); k.box(0.007, 0.0012, 0.0005, 0x101010, [0.003, y, -(r1 + 0.0102)]);
      k.cyl(0.0025, 0.0025, 0.004, 0x2a2a2a, [0.0185, y, -(r1 + 0.004)], 'x', 8);   // crown
    }
    if (!PARTS) {   // ngc/look-people: the coat's ERDL per pixel (figMaterial) instead of per-triangle vertex camo
      const geo = k.geometry(), n = geo.attributes.position.count, F = new Float32Array(n * 4), R = new Float32Array(n * 2), c = geo.attributes.color;
      const base = new THREE.Color(0x4a5733);
      for (let i = 0; i < n; i++) { const camo = i < kSleeve ? 1 : 0; F[i * 4] = camo; F[i * 4 + 3] = camo; R[i * 2] = camo ? 0.93 : 0.6; if (camo) c.setXYZ(i, base.r, base.g, base.b); }
      geo.setAttribute('aFig', new THREE.BufferAttribute(F, 4)); geo.setAttribute('aRM', new THREE.BufferAttribute(R, 2));
      const m = new THREE.Mesh(geo, figMaterial({ camo: 'erdl', seed: side === 'L' ? 3 : 5, side: THREE.DoubleSide })); const g = new THREE.Group(); g.add(m); g.userData.tris = k.tris; return g;
    }
    const g = new THREE.Group(); g.add(k.mesh(fpClothMat())); g.userData.tris = k.tris; return g;
  }
  const k = new Kit(), cloth = CAMO.erdl(0.06, side === 'L' ? 3 : 5);
  k.cyl(r1, r0, len, cloth, [0, -len / 2, 0], 'y', 8, null, false, 'local');
  if (watch) { k.cyl(r1 + 0.004, r1 + 0.004, 0.02, 0x23241c, [0, -len + 0.035, 0], 'y', 8); k.box(0.032, 0.008, 0.036, 0x101010, [0, -len + 0.035, -(r1 + 0.006)], [0, 0, 0]); k.box(0.026, 0.004, 0.03, 0xd8d4c0, [0, -len + 0.035, -(r1 + 0.0105)]); }
  else k.cyl(r1 + 0.003, r1 + 0.003, 0.025, cloth, [0, -len + 0.012, 0], 'y', 8, null, false, 'local');   // cuff
  const g = new THREE.Group(); g.add(k.mesh(new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true, side: THREE.DoubleSide }))); return g;
}
const DOWN = V3(0, -1, 0);
const armWrist = V3(), armShoulder = V3();
const _armS=V3(),_rollX=V3(),_rollY=V3(),_rollZ=V3(),_armBasis=new THREE.Matrix4();
function solveArmClassic(arm, wrist) {   // all in viewmodel (camera) space; arm = { up, fo, sh }  (exported: throwvm.js, ngc/infdepth)
  const d=_v.subVectors(wrist,arm.sh),distance=d.length();
  if(distance>1e-7)d.multiplyScalar(1/distance);else d.set(0,0,-1);
  const L=clamp(distance,Math.abs(UPPER-FORE)+0.005,UPPER+FORE-0.003);
  // A small clavicle/reach translation keeps the sleeve connected when a presentation target is outside the
  // rigid two-bone chain. Clamping only the triangle distance left the old hand floating beyond its cuff.
  const S=_armS.copy(wrist).addScaledVector(d,-L);arm.reachShift=Math.abs(distance-L);
  const x = (UPPER * UPPER - FORE * FORE + L * L) / (2 * L), h = Math.sqrt(Math.max(0, UPPER * UPPER - x * x));
  const pole=_w.copy(arm.pole);pole.addScaledVector(d,-pole.dot(d));
  if(pole.lengthSq()<1e-8){pole.set(0,1,0);pole.addScaledVector(d,-pole.dot(d));if(pole.lengthSq()<1e-8)pole.set(1,0,0);}
  pole.normalize();
  const E = _a.copy(S).addScaledVector(d, x).addScaledVector(pole, h);
  arm.up.position.copy(S); arm.up.quaternion.setFromUnitVectors(DOWN, _b.subVectors(E, S).normalize());
  arm.fo.position.copy(E);_rollY.subVectors(E,wrist).normalize();
  // Roll the oval cuff with the hand's dorsal direction; the watch stays on the back of the left wrist.
  _rollZ.set(arm.side==='L'?1:-1,0,0).applyQuaternion(arm.hand.quaternion);
  _rollZ.addScaledVector(_rollY,-_rollZ.dot(_rollY));
  if(_rollZ.lengthSq()<1e-8){_rollZ.copy(pole);_rollZ.addScaledVector(_rollY,-_rollZ.dot(_rollY));}
  _rollZ.normalize();_rollX.crossVectors(_rollY,_rollZ).normalize();_rollZ.crossVectors(_rollX,_rollY);
  arm.fo.quaternion.setFromRotationMatrix(_armBasis.makeBasis(_rollX,_rollY,_rollZ));
}


export function solveArm(arm, wrist, constrainHand = false) {   // shared by weapon, body/throw overlays and XR
  if (!FIG) return solveArmClassic(arm, wrist);
  // Fixed-length segments must solve the SAME wrist used by the hand. Previously only the solve distance was
  // clamped; the forearm still pointed toward an unreachable hand and stopped short of it.
  const d = _v.subVectors(wrist, arm.sh), distance = d.length();
  if (distance > 1e-8) d.multiplyScalar(1 / distance); else d.copy(DOWN);
  const L = clamp(distance, Math.abs(UPPER - FORE) + 0.003, UPPER + FORE - 0.003);
  armWrist.copy(wrist); armShoulder.copy(arm.sh);
  if (Math.abs(distance - L) > 1e-8) {
    if (constrainHand && arm.hand) {
      armWrist.copy(arm.sh).addScaledVector(d, L);
      arm.hand.position.add(_b.subVectors(armWrist, wrist)); arm.hand.updateMatrix();
    } else {
      // Weapon anchors and tracked wrists stay exact. The viewmodel's virtual shoulder supplies the excess
      // reach; neither sleeve segment scales, and the arm.sh host anchor itself remains unchanged.
      armShoulder.copy(wrist).addScaledVector(d, -L);
    }
  }
  const x = (UPPER * UPPER - FORE * FORE + L * L) / (2 * L), h = Math.sqrt(Math.max(0, UPPER * UPPER - x * x));
  const pole = _w.copy(arm.pole); pole.addScaledVector(d, -pole.dot(d));
  if (pole.lengthSq() < 1e-10) { pole.set(0, Math.abs(d.y) < 0.9 ? 1 : 0, Math.abs(d.y) < 0.9 ? 0 : 1); pole.addScaledVector(d, -pole.dot(d)); }
  pole.normalize();
  const E = _a.copy(armShoulder).addScaledVector(d, x).addScaledVector(pole, h);
  arm.up.position.copy(armShoulder); arm.up.quaternion.setFromUnitVectors(DOWN, _b.subVectors(E, armShoulder).normalize());
  arm.fo.position.copy(E);_rollY.subVectors(E,armWrist).normalize();
  // Roll the oval cuff with the hand's dorsal direction; the watch stays on the back of the left wrist.
  _rollZ.set(arm.side==='L'?1:-1,0,0).applyQuaternion(arm.hand.quaternion);
  _rollZ.addScaledVector(_rollY,-_rollZ.dot(_rollY));
  if(_rollZ.lengthSq()<1e-8){_rollZ.copy(pole);_rollZ.addScaledVector(_rollY,-_rollZ.dot(_rollY));}
  _rollZ.normalize();_rollX.crossVectors(_rollY,_rollZ).normalize();_rollZ.crossVectors(_rollX,_rollY);
  arm.fo.quaternion.setFromRotationMatrix(_armBasis.makeBasis(_rollX,_rollY,_rollZ));
}

// ------------------------------------------------------------------------------------------------ the viewmodel
export function createViewmodel(o = {}) {
  const scene = new THREE.Scene(), cam = new THREE.PerspectiveCamera(60, 1, 0.005, 20);
  scene.add(new THREE.HemisphereLight(0xdfe8f0, 0x4e4b38, 1.05));
  const sun = new THREE.DirectionalLight(0xfff0d8, 1.25); sun.position.set(0.5, 1, 0.4); scene.add(sun);
  const root = new THREE.Group(); scene.add(root);
  const arms = {};
  for (const sd of ['L', 'R']) {
    const up = buildSegment(UPPER, 0.052, 0.045, sd, false), fo = buildSegment(FORE, 0.045, 0.036, sd, sd === 'L', true), hand = buildHand(sd);
    root.add(up, fo, hand);
    arms[sd] = { up, fo, hand, side: sd, fromPos: V3(), fromQ: new THREE.Quaternion(), sh: SHOULDER[sd].clone(), pole: sd === 'R' ? V3(0.7, -1, 0.3) : V3(-0.35, -1, 0.1) };
  }
  const handMag = new THREE.Group(); arms.L.hand.add(handMag);
  const flashMat = new THREE.MeshBasicMaterial({ color: 0xffc070, transparent: true, opacity: 0.9, blending: THREE.AdditiveBlending, depthWrite: false, side: THREE.DoubleSide });
  const flash = new THREE.Group(); { for (let i = 0; i < 3; i++) { const p = new THREE.Mesh(new THREE.PlaneGeometry(0.09, 0.03), flashMat); p.rotation.z = i * Math.PI / 3; p.position.z = -0.03; flash.add(p); } const c = new THREE.Mesh(new THREE.PlaneGeometry(0.05, 0.05).rotateY(Math.PI / 2), flashMat); c.position.z = -0.04; flash.add(c); }
  flash.visible = false; root.add(flash);
  const brass = [], brassPool = new Map();   // { mesh, fit, v, w, t }; at most 24 active cases
  let flashPending = false;
  const vm = {
    scene, camera: cam, root, arms, model: null, key: null, cls: 'rifle', t: 0,
    kick: { z: 0, zv: 0, p: 0, pv: 0 }, lag: { x: 0, y: 0, vx: 0, vy: 0 }, flashT: 0, boltT: 0, swapY: 0, adsE: 0, lastYaw: null, lastPitch: null,
    state: {}, debugHands: false, gaitE: 0, landingSource: o.landingSource || 'body',
    motion: { gait: 0, gaitV: 0, land: 0, landV: 0, side: 0, sideV: 0, forward: 0, forwardV: 0, idle: 0 },
    animation: { action: null, progress: 0, shots: 0, landings: 0, queued: 0, dropped: 0, cachedWeapons: 0, brass: 0, brassAllocated: 0, transitions: 0 },
  };
  const eventQueue = [], seenEvents = new WeakSet(), models = new Map(), magazines = new Map(), rounds = new Map();
  vm.enqueueEvents = (events = []) => {
    if (!FIG) return;
    for (const e of events || []) {
      if (!e || typeof e !== 'object' || seenEvents.has(e)) continue;
      seenEvents.add(e);
      if (!(e.e === 'wpn' && e.ev?.e === 'shot') && !(e.e === vm.landingSource && e.ev?.e === 'land')) continue;
      if (eventQueue.length === 64) { eventQueue.shift(); vm.animation.dropped++; }
      eventQueue.push(e);
    }
    vm.animation.queued = eventQueue.length;
  };
  vm.clearEvents = () => { eventQueue.length = 0; vm.animation.queued = 0; };
  vm.poseHand = (side, open = 0, index = open) => arms[side]?.hand.userData.pose?.(open, index);
  const setWeaponClassic = function (key, gl) {
    const k = key + (gl ? '/M203' : '');
    if (vm.key === k) return;
    if (vm.model) root.remove(vm.model.group);
    vm.model = buildWeaponModel(key === 'M16A1' && gl ? 'M16A1/M203' : key, { detail: 'high' });
    root.add(vm.model.group); vm.key = k;
    if (key === 'M72A2' && vm.lawLines) setLawReticle(vm.model, vm.lawLines);
    handMag.clear(); vm.handRound = null;
    const fit = WEAPONS[key].fit; if (fit && fit !== '40mm' && fit !== 'M60-belt') { const m = buildItemModel(fit); m.position.set(key === 'M1911A1' ? 0.0 : 0.0, 0.03, 0); handMag.add(m); }
    if (gl) { vm.handRound = buildItemModel('40mm'); vm.handRound.rotation.x = Math.PI / 2; handMag.add(vm.handRound); }
    handMag.visible = false;
  };

  vm.setWeapon = function (key, gl) {
    if (!FIG) return setWeaponClassic(key, gl);
    const k = key + (gl ? '/M203' : '');
    if (vm.key === k) return;
    if (vm.model) root.remove(vm.model.group);
    if (!models.has(k)) models.set(k, buildWeaponModel(key === 'M16A1' && gl ? 'M16A1/M203' : key, { detail: 'high' }));
    vm.model = models.get(k); vm.animation.cachedWeapons = models.size;
    root.add(vm.model.group); vm.key = k;
    if (key === 'M72A2' && vm.lawLines) setLawReticle(vm.model, vm.lawLines);
    handMag.clear(); vm.handRound = null; vm.handMagazine = null;
    const fit = WEAPONS[key].fit; if (fit && fit !== '40mm' && fit !== 'M60-belt') {
      if (!magazines.has(fit)) magazines.set(fit, buildItemModel(fit, { detail: 'high' }));
      const m = magazines.get(fit); m.position.set(0, 0.03, 0); handMag.add(m); vm.handMagazine = m;
    }
    if (gl) { if (!rounds.has('40mm')) rounds.set('40mm', buildItemModel('40mm', { detail: 'high' })); vm.handRound = rounds.get('40mm'); vm.handRound.rotation.x = Math.PI / 2; handMag.add(vm.handRound); }
    handMag.visible = false;
  };

  // weapon placement (camera space) for the current state
  const basePos = V3(), baseQ = new THREE.Quaternion();
  // Keep the integration baseline placement for the classic RenderKit-off renderer.
  function placeClassic(R, S, W, cls, dt) {
    const key=W.key,gl=cls==='gl',ads=S.ads,adsE=sstep(ads),st=sstep(clamp(S.stanceT,0,1));
    const prone=S.stanceT<1?lerp(S.stanceFrom==='prone'?1:0,S.stanceTo==='prone'?1:0,st):S.stance==='prone'?1:0;
    const hip=HIP[cls]||HIP.rifle,pr=PRONE[cls]||PRONE.rifle,spr=SPRINT[cls]||SPRINT.rifle,low=sstep(S.lower);
    // ADS: rear sight eyeRelief in front of the eye; M203: through the quadrant sight, raised by its elevation
    const er = vm.model.sight.eyeRelief;
    let ap = [0, 0, -er, 0, 0, 0];
    if (gl && vm.model.sight.quad) { const qd = vm.model.sight.quad, el = W.sightElevation(); ap = [-qd.rear[0], -qd.rear[1], -er - 0.02, el, 0, 0]; }
    if (cls === 'law') ap = [0, 0, -er, 0, 0, 0];
    const P = _P;
    for (let i = 0; i < 6; i++) P[i] = lerp(lerp(lerp(hip[i],pr[i],prone), ap[i], adsE), spr[i], low);
    // the gun follows the aim relative to the camera (deadzone, sway, recoil, free look) - on the sights the camera IS the aim
    const dyaw = wrapA(S.aimYaw - S.camYaw), dp = S.aimPitch - S.camPitch;
    // inertia: turning drags the gun behind (a spring on the camera's angular rate)
    if (vm.lastYaw !== null && dt > 0) {
      const ry = wrapA(S.camYaw - vm.lastYaw) / dt, rp = (S.camPitch - vm.lastPitch) / dt, k = 140, c = 2 * Math.sqrt(k), m = (1 - 0.7 * adsE) * (cls === 'mg' ? 1.6 : cls === 'pistol' ? 0.7 : 1);
      const omega=Math.sqrt(k),decay=Math.exp(-omega*dt),tx=clamp(-ry*0.012,-0.05,0.05)*m,ty=clamp(-rp*0.012,-0.05,0.05)*m;
      const dx=vm.lag.x-tx,dy=vm.lag.y-ty,bx=vm.lag.vx+omega*dx,by=vm.lag.vy+omega*dy;
      vm.lag.x=tx+(dx+bx*dt)*decay;vm.lag.y=ty+(dy+by*dt)*decay;
      vm.lag.vx=(vm.lag.vx-omega*bx*dt)*decay;vm.lag.vy=(vm.lag.vy-omega*by*dt)*decay;
    }
    vm.lastYaw = S.camYaw; vm.lastPitch = S.camPitch;
    // bob (less on the sights), breathing drift at the hip
    const bobK=(1-0.92*adsE)*(1-0.5*prone),ph=S.gaitPhase,targetGait=S.gait==='idle'?0:S.gait==='sprint'?1.8:S.gait==='run'?1.2:0.7;
    vm.gaitE+=(targetGait-vm.gaitE)*(1-Math.exp(-dt*9));const gm=vm.gaitE;
    P[0] += Math.sin(ph) * 0.006 * gm * bobK + vm.lag.x * 0.4; P[1] += -0.5*(1+Math.cos(ph*2)) * 0.008 * gm * bobK + vm.lag.y * 0.4 + Math.sin(S.breathPhase) * 0.0012 * (1 - adsE) * (0.5 + S.breathDepth);
    P[4] += dyaw + vm.lag.x * 1.2 + Math.sin(ph) * 0.01 * gm * bobK; P[3] += dp + vm.lag.y * 1.2;
    P[5] += -vm.lag.x * 0.8 + Math.sin(ph) * 0.015 * gm * bobK;
    // lean: the camera rolls; cant the gun a touch less than the head (shooters keep the sights near level)
    P[5] += S.lean * 0.05 * (1 - adsE);
    // recoil kick (visual): back and up
    P[2] += vm.kick.z; P[3] += vm.kick.p;
    // weapon swap: down and out of view
    P[1] -= vm.swapY * 0.4; P[3] -= vm.swapY * 1.0;
    basePos.set(P[0], P[1], P[2]); baseQ.setFromEuler(_e.set(P[3], P[4], P[5], 'YXZ'));
    return P;
  }
  function place(R, S, W, cls, dt) {
    const gl = cls === 'gl', ads = S.ads, adsE = sstep(ads), prone = lerp(S.stanceFrom === 'prone' ? 1 : 0, S.stanceTo === 'prone' ? 1 : 0, easePose(S.stanceT));
    const hip = HIP[cls] || HIP.rifle, proneHip = PRONE[cls] || PRONE.rifle, spr = SPRINT[cls] || SPRINT.rifle, low = easePose(S.lower);
    // ADS: rear sight eyeRelief in front of the eye; M203: through the quadrant sight, raised by its elevation
    const er = vm.model.sight.eyeRelief;
    let ap = [0, 0, -er, 0, 0, 0];
    if (gl && vm.model.sight.quad) { const qd = vm.model.sight.quad, el = W.sightElevation(); ap = [-qd.rear[0], -qd.rear[1], -er - 0.02, el, 0, 0]; }
    if (cls === 'law') ap = [0, 0, -er, 0, 0, 0];
    const P = _P;
    for (let i = 0; i < 6; i++) P[i] = lerp(lerp(lerp(hip[i], proneHip[i], prone), ap[i], adsE), spr[i], low);
    // the gun follows the aim relative to the camera (deadzone, sway, recoil, free look) - on the sights the camera IS the aim
    const dyaw = wrapA(S.aimYaw - S.camYaw), dp = S.aimPitch - S.camPitch;
    // Head leads the weapon. Exact integration stays stable when the browser misses a frame.
    const m = cls === 'mg' ? 1.45 : cls === 'pistol' ? 0.7 : 1;
    let ry = 0, rp = 0;
    if (vm.lastYaw !== null && dt > 0) { ry = wrapA(S.camYaw - vm.lastYaw) / dt; rp = (S.camPitch - vm.lastPitch) / dt; }
    stepSpring(vm.lag, 'x', 'vx', clamp(-ry * 0.012, -0.05, 0.05) * m, 14 / Math.sqrt(m), 1, dt);
    stepSpring(vm.lag, 'y', 'vy', clamp(-rp * 0.012, -0.05, 0.05) * m, 14 / Math.sqrt(m), 1, dt);
    vm.lastYaw = S.camYaw; vm.lastPitch = S.camPitch;
    const motion = vm.motion, aimFree = 1 - adsE;
    const gait = S.gait === 'idle' ? 0 : S.gait === 'sprint' ? 2.2 : S.gait === 'run' ? 1.4 : 0.8;
    stepSpring(motion, 'gait', 'gaitV', gait, 15, 1, dt);
    const lateral = (S.vel?.x || 0) * Math.cos(S.yaw) - (S.vel?.z || 0) * Math.sin(S.yaw);
    const forward = -(S.vel?.x || 0) * Math.sin(S.yaw) - (S.vel?.z || 0) * Math.cos(S.yaw);
    stepSpring(motion, 'side', 'sideV', clamp(-lateral * 0.003, -0.012, 0.012), 13 / Math.sqrt(m), 0.85, dt);
    stepSpring(motion, 'forward', 'forwardV', clamp(-forward * 0.0018, -0.012, 0.012), 15 / Math.sqrt(m), 0.8, dt);
    const bobK = aimFree * (1 - 0.5 * prone), ph = S.gaitPhase, gm = motion.gait;
    P[0] += (Math.sin(ph) * 0.006 * gm * bobK) + (vm.lag.x * 0.4 + motion.side) * aimFree;
    P[1] += -(0.5 + 0.5 * Math.cos(ph * 2)) * 0.008 * gm * bobK + vm.lag.y * 0.4 * aimFree;
    P[1] += Math.sin(S.breathPhase) * 0.0012 * aimFree * (0.5 + S.breathDepth);
    P[4] += dyaw + (vm.lag.x * 1.2 + motion.side * 1.8) * aimFree + Math.sin(ph) * 0.01 * gm * bobK;
    P[3] += dp + (vm.lag.y * 1.2 + motion.forward * 1.8) * aimFree;
    P[5] += (-vm.lag.x * 0.8 + motion.side * 2.5) * aimFree + Math.sin(ph) * 0.015 * gm * bobK;
    // A short grip/shoulder correction, not constant ship-like swaying. Fatigue remains driven by the soldier.
    vm.idleTime = !W.act && !R.swap && S.speed < 0.15 && !S.sprinting ? (vm.idleTime || 0) + dt : 0;
    motion.idle = activeIdle(vm.idleTime) * aimFree * (1 - low);
    P[0] += motion.idle * -0.0028; P[1] += motion.idle * 0.002; P[3] += motion.idle * 0.006; P[5] -= motion.idle * 0.012;
    P[1] += motion.land * (1 - 0.8 * adsE); P[3] -= motion.land * 0.65 * (1 - 0.8 * adsE);
    // lean: the camera rolls; cant the gun a touch less than the head (shooters keep the sights near level)
    P[5] += S.lean * 0.05 * (1 - adsE);
    // recoil kick (visual): back and up
    P[2] += vm.kick.z; P[3] += vm.kick.p;
    // weapon swap: down and out of view
    P[1] -= vm.swapY * 0.4; P[3] -= vm.swapY * 1.0;
    basePos.set(P[0], P[1], P[2]); baseQ.setFromEuler(_e.set(P[3], P[4], P[5], 'YXZ'));
    return P;
  }
  const wrapA = a => ((a + Math.PI) % (2 * Math.PI) + 2 * Math.PI) % (2 * Math.PI) - Math.PI;

  // hand target: an anchor on the weapon (+ the hand's preset orientation), or a point in camera space
  const HANDROT = {   // hand orientation at each anchor, weapon frame (Euler XYZ): grip axis = hand y
    grip: [-0.3, 0, 0], fore: [Math.PI / 2, 0, 0], magBottom: [0, 0, 0], magwell: [0.1, 0, 0], charging: [0, 0, 0], boltCatch: [0, 0, 0.3], fa: [Math.PI / 2, 0, 0],
    stockTop: [Math.PI / 2, 0, Math.PI], cover: [0, 0, 0], beltEntry: [0, 0, 0.5], barrelLatch: [0, 0, 0.3], handle: [Math.PI / 2, 0, 0], glFore: [Math.PI / 2, 0, Math.PI / 2], glBreech: [Math.PI / 2, 0, Math.PI / 2],
    glTrigger: [-0.2, 0, 0], magGrip: [0, 0, 0], rearCap: [Math.PI / 2, 0, 0], slideRear: [Math.PI / 2, 0, 0], slideStop: [0, 0, 0.3],
  };
  const PISTOL_ROT = { grip: [-0.3, 0, 0], fore: [-0.3, 0, 0.0] };
  const LAW_ROT = { grip: [Math.PI / 2, 0, 0], fore: [Math.PI / 2, 0, 0] };
  function handTarget(side, spec, rotX, outPos, outQ) {
    const M = vm.model, g = M.group;
    if (typeof spec === 'string') {
      const a = M.anchors[spec] || M.anchors.grip;
      const socket=handSocket(M.key,side,spec,!!M.parts.glBarrel);
      outPos.set(a[0],a[1],a[2]);if(socket)outPos.add(_w.fromArray(socket.offset));outPos.applyQuaternion(g.quaternion).add(g.position);
      const r = (vm.cls === 'pistol' && PISTOL_ROT[spec]) || (vm.cls === 'law' && LAW_ROT[spec]) || HANDROT[spec] || [0, 0, 0];
      if(socket)_q.copy(socket.rotation);else _q.setFromEuler(_e.set(r[0], r[1], r[2] * (side === 'L' ? -1 : 1), 'XYZ'));
      outQ.copy(g.quaternion).multiply(_q);
    } else {
      outPos.set(spec.c[0], spec.c[1], spec.c[2]);
      outQ.setFromEuler(_e.set(0.4, 0, side === 'L' ? -0.4 : 0.4, 'XYZ'));
    }
    if (rotX) { _q.setFromEuler(_e.set(rotX[0], rotX[1], rotX[2], 'XYZ')); outQ.multiply(_q); }
  }
  const samples = Object.create(null), actionOffset = [0, 0, 0, 0, 0, 0];
  let lastAction = null, transition = 1;
  const _hp = V3(), _hq = new THREE.Quaternion(), _np = V3(), _nq = new THREE.Quaternion(), _wr = V3(), _P = [0, 0, 0, 0, 0, 0];

  // ---------------------------------------------------------------- per frame
  // Classic presentation is deliberately retained from 511c05f for rk=0 parity.
  const updateClassic = function (dt, R) {
    dt=clamp(dt,0,0.1);
    const S = R.soldier, carrier = R.carrier, W = R.cur; vm.t += dt;
    if (!carrier) { root.visible = false; return; }
    root.visible = true;
    const glMode = R.glMode && !!carrier.gl;
    vm.setWeapon(carrier.key, !!carrier.gl);
    vm.cls = glMode ? 'gl' : carrier.def.cls;
    const M = vm.model, g = M.group;
    // swap animation (holster then draw)
    const sw = R.swap; vm.swapY = sw ? (sw.phase === 'in' ? 1 - clamp((sw.t - sw.outDur) / Math.max(0.01, sw.dur - sw.outDur), 0, 1) : clamp(sw.t / Math.max(0.01, sw.outDur), 0, 1)) : Math.max(0, vm.swapY - dt * 4);
    // shots: kick, flash, bolt cycle, brass
    for (const e of R.events) {
      if (e.e !== 'wpn') continue; const ev = e.ev;
      if (ev.e === 'shot') {
        const k = W.def.cls === 'mg' ? 0.6 : W.def.cls === 'pistol' ? 1.4 : W.def.cls === 'gl' ? 1.6 : W.def.cls === 'law' ? 0.3 : 1;
        vm.kick.zv += 0.9 * k * (1 - 0.4 * (S.bipod ? 1 : 0)); vm.kick.pv += 1.4 * k * (W.def.cls === 'pistol' ? 2 : 1);
        vm.flashT = W.def.cls === 'gl' ? 0.02 : 0.045; vm.boltT = 0.05;
        if (W.def.cls !== 'gl' && W.def.cls !== 'law') spawnBrassClassic(W.def.cls === 'mg' ? 'case762' : W.def.cls === 'pistol' ? 'case45' : 'case556');
      }
    }
    // kick spring
    vm.kick.zv += (-260 * vm.kick.z - 26 * vm.kick.zv) * dt; vm.kick.z += vm.kick.zv * dt * 0.04;
    vm.kick.pv += (-220 * vm.kick.p - 24 * vm.kick.pv) * dt; vm.kick.p += vm.kick.pv * dt * 0.04;
    vm.flashT -= dt; vm.boltT -= dt;
    // base placement + action track
    const P = placeClassic(R, S, W, vm.cls, dt);
    const act = W.act, track = act && (T[W.key] && T[W.key][act.name]);
    let tr = null;
    if (track) { tr = evalTrack(track, clamp(act.t / act.dur, 0, 1)); }
    const st = tr ? tr.s : {}, nx = tr ? tr.next : {}, tt = tr ? tr.t : 0;
    const num = (k, d) => { const a = st[k] ?? d, b = nx[k] ?? a; return typeof a === 'number' && typeof b === 'number' ? lerp(a, b, tt) : a; };
    const w0 = st.w || ZERO6, w1 = nx.w || w0, wOff = w0.map((x, i) => lerp(x, w1[i], tt));
    g.position.copy(basePos).add(_v.set(wOff[0], wOff[1], wOff[2]));
    g.quaternion.copy(baseQ).multiply(_q.setFromEuler(_e.set(wOff[3], wOff[4], wOff[5], 'YXZ')));
    // weapon parts from the weapon state (+ the track's overrides)
    const ws = vm.state; for (const k in ws) delete ws[k];
    const locked = W.bolt === 'locked' || W.bolt === 'back';
    ws.charge = num('charge', 0); ws.bolt = vm.boltT > 0 ? 1 : locked ? 1 : 0; ws.locked = W.bolt === 'locked'; ws.dustCover = W.roundsFired > 0 || ws.charge > 0 || locked;
    ws.fa = num('fa', 0); ws.selector = carrier.mode; ws.trigger = R.soldier && R._trig ? 1 : 0;
    const magWhere = act ? (st.mag ?? (W.mag ? 'gun' : 'none')) : (carrier.mag ? 'gun' : 'none');
    ws.mag = magWhere === 'gun' || magWhere === 'out' ? 'in' : 'none'; ws.magOffset = magWhere === 'out' ? (st.magOff || [0, -0.04, 0]) : null;
    handMag.visible = magWhere === 'L'; if (vm.handRound) vm.handRound.visible = !!st.round;
    if (W.gl === undefined && carrier.gl) {}
    ws.glOpen = carrier.gl ? (act && W === carrier.gl ? num('glOpen', carrier.gl.bolt === 'open' ? 1 : 0) : carrier.gl.bolt === 'open' ? 1 : 0) : 0;
    ws.quad = carrier.gl ? carrier.gl.sightElevation() : 0; ws.quadUp = glMode || S.ads < 0.5;
    ws.cover = num('cover', 0); ws.leaf = carrier.key === 'M60' ? (carrier.sight > 0 ? 1 : 0) : 0; ws.leafSlide = carrier.key === 'M60' ? Math.max(0, carrier.sight - 1) * 0.0035 : 0;
    ws.bipod = S.bipod ? 1 : 0; ws.handle = S.ads > 0.3 ? 0 : 1; ws.heat = carrier.barrel ? carrier.barrel.temp : 20;
    ws.barrelOff = st.barrelOff ? st.barrelOff.map((v, i) => lerp(v, (nx.barrelOff || st.barrelOff)[i], tt)) : null; ws.barrelVisible = st.barrelVis !== false;
    ws.beltRounds = carrier.key === 'M60' ? (act && st.belt !== undefined ? (st.belt ? 12 : 0) : carrier.mag ? Math.min(12, carrier.mag.rounds) : 0) : 0; ws.time = vm.t; ws.beltSwing = 0.3 + S.speed * 0.3;
    if (carrier.key === 'M72A2') { const lw = carrier.law; ws.law = act ? num('law', lw === 'closed' ? 0 : 1) : lw === 'closed' ? 0 : 1; ws.lawSights = act ? num('lawSights', lw === 'closed' ? 0 : 1) : lw === 'closed' ? 0 : 1; ws.armed = lw === 'armed' || !!st.armed; }
    if (carrier.key === 'M1911A1') { ws.slide = act ? num('slide', carrier.bolt === 'locked' ? 1 : 0) : (vm.boltT > 0 ? 1 : carrier.bolt === 'locked' ? 1 : 0); ws.hammer = carrier.chamber ? 1 : 0; }
    M.setState(ws);
    g.updateMatrixWorld(true);
    // hands
    const cls = vm.cls;
    let defL = cls === 'gl' ? 'magGrip' : cls === 'mg' && (S.bipod || S.stance === 'prone') ? 'stockTop' : 'fore', defR = cls === 'gl' ? 'glTrigger' : 'grip';
    if (cls === 'law' && carrier.law === 'closed' && !act) { defL = 'fore'; defR = 'grip'; }
    for (const sd of ['L', 'R']) {
      const a = arms[sd], spec = st[sd] ?? (sd === 'L' ? defL : defR), nspec = nx[sd] ?? spec, rot = st[sd + 'r'];
      const socket=handSocket(M.key,sd,sd==='L'?defL:defR,!!M.parts.glBarrel);
      fitHand(a.hand,socket?.gripR??(sd==='L'?0.024:0.017),socket?.trigger??(sd==='R'),socket?.thumb??'wrap');
      railGrip(a.hand,0); // bodyvm blends its own rail grip after the weapon pose, independent of gun furniture
      handTarget(sd, spec === 'grip' && sd === 'L' ? defL : spec, rot, _hp, _hq);
      if (nspec !== spec && tr) { handTarget(sd, nspec === 'grip' && sd === 'L' ? defL : nspec, nx[sd + 'r'] || rot, _np, _nq); _hp.lerp(_np, tt); _hq.slerp(_nq, tt); }
      a.hand.position.copy(_hp); a.hand.quaternion.copy(_hq);
      a.hand.updateMatrix();
      const wr = _b.copy(a.hand.userData.wrist).applyMatrix4(a.hand.matrix);
      solveArm(a, _wr.copy(wr));
    }
    // muzzle flash
    flash.visible = vm.flashT > 0 && cls !== 'law';
    if (flash.visible) { const mz = M.anchors[cls === 'gl' ? 'glMuzzle' : 'muzzle']; flash.position.set(mz[0], mz[1], mz[2]).applyQuaternion(g.quaternion).add(g.position); flash.quaternion.copy(g.quaternion); flash.rotateZ(Math.random() * 3); const s = cls === 'mg' ? 1.6 : cls === 'pistol' ? 0.8 : 1; flash.scale.set(s, s, s * (0.8 + Math.random() * 0.5)); }
    // brass
    for (let i = brass.length - 1; i >= 0; i--) { const b = brass[i]; b.t += dt; b.v.y -= 9.8 * dt; b.mesh.position.addScaledVector(b.v, dt); b.mesh.rotation.x += b.w * dt; b.mesh.rotation.y += b.w * 0.7 * dt; if (b.t > 0.7) { root.remove(b.mesh); brass.splice(i, 1); } }
  };
  function spawnBrassClassic(fit) {
    if (!vm.model.anchors.ejection) return;
    const g = vm.model.group, a = vm.model.anchors.ejection, m = buildItemModel(fit);
    m.position.set(a[0], a[1], a[2]).applyQuaternion(g.quaternion).add(g.position);
    const v = V3(1.6 + Math.random() * 0.6, 1.0 + Math.random() * 0.5, 0.3 + Math.random() * 0.4).applyQuaternion(g.quaternion);
    root.add(m); brass.push({ mesh: m, v, w: 20 + Math.random() * 20, t: 0 });
  }
  vm.update = function (dt, R) {
    if (!FIG) return updateClassic(dt, R);
    dt = Number.isFinite(dt) ? Math.max(0, dt) : 0;
    const S = R.soldier, carrier = R.carrier, W = R.cur; vm.t += dt;
    if (!carrier) { root.visible = false; vm.clearEvents(); return; }
    root.visible = true;
    const glMode = R.glMode && !!carrier.gl;
    vm.setWeapon(carrier.key, !!carrier.gl);
    vm.cls = glMode ? 'gl' : carrier.def.cls;
    const M = vm.model, g = M.group;
    // swap animation (holster then draw)
    const sw = R.swap; vm.swapY = sw ? (sw.phase === 'in' ? 1 - clamp((sw.t - sw.outDur) / Math.max(0.01, sw.dur - sw.outDur), 0, 1) : clamp(sw.t / Math.max(0.01, sw.outDur), 0, 1)) : Math.max(0, vm.swapY - dt * 4);
    // Queue at simulation frequency, then consume once. Some hosts substep presentation with the SAME event array.
    vm.enqueueEvents(R.events);
    for (const e of eventQueue) {
      const ev = e.ev;
      if (ev.e === 'land') { vm.motion.landV -= clamp(Math.abs(ev.v || 0) * 0.035, 0.03, 0.32); vm.animation.landings++; continue; }
      vm.animation.shots++;
      // An old queued shot (or a holstered cook-off) must not eject brass from the newly drawn weapon.
      const sourceKey = e.weapon || ev.w || W.key;
      if (sourceKey !== W.key) continue;
      const cls = WEAPONS[sourceKey].cls, k = cls === 'mg' ? 0.72 : cls === 'pistol' ? 1.4 : cls === 'gl' ? 1.7 : cls === 'law' ? 0.35 : 1;
      vm.kick.zv += 0.65 * k * (S.bipod ? 0.6 : 1); vm.kick.pv += 0.95 * k * (cls === 'pistol' ? 1.6 : 1);
      vm.flashT = cls === 'gl' ? 0.02 : 0.045; vm.boltT = 0.05; flashPending = cls !== 'law';
      if (cls !== 'gl' && cls !== 'law') spawnBrass(cls === 'mg' ? 'case762' : cls === 'pistol' ? 'case45' : 'case556');
    }
    vm.clearEvents();
    stepSpring(vm.kick, 'z', 'zv', 0, 26, 0.82, dt); stepSpring(vm.kick, 'p', 'pv', 0, 24, 0.78, dt);
    stepSpring(vm.motion, 'land', 'landV', 0, 18, 0.65, dt);
    vm.flashT -= dt; vm.boltT -= dt;
    place(R, S, W, vm.cls, dt);
    const act = W.act, clip = act && CLIPS[W.key]?.[act.name], progress = act ? clamp(act.t / act.dur, 0, 1) : 0;
    vm.animation.action = act?.name || null; vm.animation.progress = progress;
    if (act !== lastAction) {
      for (const side of ['L', 'R']) { arms[side].fromPos.copy(arms[side].hand.position); arms[side].fromQ.copy(arms[side].hand.quaternion); }
      transition = lastAction || act ? 0 : 1; lastAction = act; vm.animation.transitions++;
    }
    transition = Math.min(1, transition + dt / 0.11);
    const channel = (key, initial) => sampleChannel(clip, key, progress, initial, samples[key] ||= {});
    const discrete = (key, initial) => channel(key, initial).a;
    const num = (key, initial) => { const c = channel(key, initial); return lerp(c.a, c.b, c.t); };
    const vector = (key, initial, out) => { const c = channel(key, initial), a = c.a || initial, b = c.b || a; for (let i = 0; i < out.length; i++) out[i] = lerp(a[i], b[i], c.t); return out; };
    if (clip) vector('w', ZERO6, actionOffset);
    else for (let i = 0; i < 6; i++) actionOffset[i] *= Math.exp(-dt * 28);
    // Keeping the action toward the centre while aiming leaves the target visible during an aimed reload.
    const aimedReload = act && /^(speed|tactical|reload)$/.test(act.name) ? 1 - 0.5 * sstep(S.ads) : 1;
    g.position.copy(basePos).add(_v.set(actionOffset[0] * aimedReload, actionOffset[1], actionOffset[2]));
    g.quaternion.copy(baseQ).multiply(_q.setFromEuler(_e.set(actionOffset[3] * aimedReload, actionOffset[4] * aimedReload, actionOffset[5] * aimedReload, 'YXZ')));
    // weapon parts from the weapon state (+ the track's overrides)
    const ws = vm.state; for (const k in ws) delete ws[k];
    const locked = W.bolt === 'locked' || W.bolt === 'back';
    ws.charge = num('charge', 0); ws.bolt = vm.boltT > 0 ? 1 : locked ? 1 : 0; ws.locked = W.bolt === 'locked'; ws.dustCover = W.roundsFired > 0 || ws.charge > 0 || locked;
    ws.fa = num('fa', 0); ws.selector = carrier.mode; ws.trigger = R.soldier && R._trig ? 1 : 0;
    const magWhere = act ? discrete('mag', carrier.mag ? 'gun' : 'none') : carrier.mag ? 'gun' : 'none';
    ws.mag = magWhere === 'gun' || magWhere === 'out' ? 'in' : 'none'; ws.magOffset = magWhere === 'out' ? vector('magOff', [0, -0.04, 0], vm.magOffset ||= [0, 0, 0]) : null;
    const roundInHand = !!discrete('round', false);
    handMag.visible = magWhere === 'L' || roundInHand;
    if (vm.handMagazine) vm.handMagazine.visible = magWhere === 'L';
    if (vm.handRound) vm.handRound.visible = roundInHand;
    ws.glOpen = carrier.gl ? (act && W === carrier.gl ? num('glOpen', carrier.gl.bolt === 'open' ? 1 : 0) : carrier.gl.bolt === 'open' ? 1 : 0) : 0;
    ws.quad = carrier.gl ? carrier.gl.sightElevation() : 0; ws.quadUp = glMode || S.ads < 0.5;
    ws.cover = num('cover', 0); ws.leaf = carrier.key === 'M60' ? (carrier.sight > 0 ? 1 : 0) : 0; ws.leafSlide = carrier.key === 'M60' ? Math.max(0, carrier.sight - 1) * 0.0035 : 0;
    ws.bipod = S.bipod ? 1 : 0; ws.handle = S.ads > 0.3 ? 0 : 1; ws.heat = carrier.barrel ? carrier.barrel.temp : 20;
    ws.barrelOff = discrete('barrelOff', null) ? vector('barrelOff', [0, 0, 0], vm.barrelOffset ||= [0, 0, 0]) : null; ws.barrelVisible = discrete('barrelVis', true) !== false;
    ws.beltRounds = carrier.key === 'M60' ? (act && discrete('belt', undefined) !== undefined ? (discrete('belt', 0) ? 12 : 0) : carrier.mag ? Math.min(12, carrier.mag.rounds) : 0) : 0; ws.time = vm.t; ws.beltSwing = 0.3 + S.speed * 0.3;
    if (carrier.key === 'M72A2') { const lw = carrier.law; ws.law = act ? num('law', lw === 'closed' ? 0 : 1) : lw === 'closed' ? 0 : 1; ws.lawSights = act ? num('lawSights', lw === 'closed' ? 0 : 1) : lw === 'closed' ? 0 : 1; ws.armed = lw === 'armed' || !!discrete('armed', false); }
    if (carrier.key === 'M1911A1') {
      // Reloads hold a locked slide until the simulation's slideRelease key chambers the round. Interpolating
      // toward a lone final slide:0 key would start closing it while the magazine is still out of the pistol.
      const reload = act && /^(speed|tactical)$/.test(act.name);
      ws.slide = reload ? (carrier.bolt === 'locked' ? 1 : 0) : act ? num('slide', carrier.bolt === 'locked' ? 1 : 0) : (vm.boltT > 0 ? 1 : carrier.bolt === 'locked' ? 1 : 0);
      ws.hammer = carrier.chamber ? 1 : 0;
    }
    M.setState(ws);
    g.updateMatrixWorld(true);
    // hands
    const cls = vm.cls;
    let defL = cls === 'gl' ? 'magGrip' : cls === 'mg' && (S.bipod || S.stance === 'prone') ? 'stockTop' : 'fore', defR = cls === 'gl' ? 'glTrigger' : 'grip';
    if (cls === 'law' && carrier.law === 'closed' && !act) { defL = 'fore'; defR = 'grip'; }
    const hasBoltRelease = !!act?.keys?.some(k => k[1] === 'boltRelease' || k[1] === 'slideRelease');
    const reload = act && /^(speed|tactical)$/.test(act.name);
    for (const sd of ['L', 'R']) {
      const a = arms[sd], def = sd === 'L' ? defL : defR, ch = channel(sd, def), rotCh = channel(sd + 'r', [0, 0, 0]);
      const socket=handSocket(M.key,sd,sd==='L'?defL:defR,!!M.parts.glBarrel);
      fitHand(a.hand,socket?.gripR??(sd==='L'?0.024:0.017),socket?.trigger??(sd==='R'),socket?.thumb??'wrap');
      railGrip(a.hand,0);
      let spec = ch.a, nspec = ch.b;
      // A tactical reload with a chambered round does not slap the bolt release after seating the magazine.
      if (reload && !hasBoltRelease) { if (spec === 'boltCatch' || spec === 'slideStop') spec = def; if (nspec === 'boltCatch' || nspec === 'slideStop') nspec = def; }
      handTarget(sd, spec === 'grip' && sd === 'L' ? defL : spec, null, _hp, _hq);
      handTarget(sd, nspec === 'grip' && sd === 'L' ? defL : nspec, null, _np, _nq);
      const travel = _hp.distanceTo(_np); _hp.lerp(_np, ch.t); _hq.slerp(_nq, ch.t);
      // Free travel clears the receiver instead of drawing a straight line through it. Exact endpoints are retained.
      const arc = 4 * ch.t * (1 - ch.t) * Math.min(0.038, travel * 0.14);
      _hp.x += (sd === 'L' ? -1 : 1) * arc; _hp.z += arc * 0.35;
      const ra = rotCh.a, rb = rotCh.b;
      _hq.multiply(_q.setFromEuler(_e.set(lerp(ra[0], rb[0], rotCh.t), lerp(ra[1], rb[1], rotCh.t), lerp(ra[2], rb[2], rotCh.t), 'XYZ')));
      if (transition < 1) { _hp.lerpVectors(a.fromPos, _hp, easePose(transition)); _hq.slerpQuaternions(a.fromQ, _hq, easePose(transition)); }
      a.hand.position.copy(_hp); a.hand.quaternion.copy(_hq);
      const openness = target => typeof target === 'object' ? (magWhere === 'L' && sd === 'L' ? 0.12 : 0.5)
        : ['boltCatch', 'slideStop', 'fa', 'cover'].includes(target) ? 0.5 : ['charging', 'slideRear', 'barrelLatch'].includes(target) ? 0.22 : 0.04;
      let open = lerp(openness(spec), openness(nspec), ch.t);
      if (!act && sd === 'L') open += vm.motion.idle * 0.18;
      const triggerHand = sd === 'R' && (spec === 'grip' || spec === 'glTrigger');
      const index = triggerHand && !act && W.trig && carrier.def.modes[carrier.mode] !== 'safe' ? 0.04 : triggerHand ? 0.82 : open;
      vm.poseHand(sd, open, index);
      a.hand.updateMatrix();
      const wr = _b.copy(a.hand.userData.wrist).applyMatrix4(a.hand.matrix);
      solveArm(a, _wr.copy(wr));
    }
    // muzzle flash
    flash.visible = (vm.flashT > 0 || flashPending) && cls !== 'law';
    if (flash.visible) { const mz = M.anchors[cls === 'gl' ? 'glMuzzle' : 'muzzle']; flash.position.set(mz[0], mz[1], mz[2]).applyQuaternion(g.quaternion).add(g.position); flash.quaternion.copy(g.quaternion); flash.rotateZ(Math.random() * 3); const s = cls === 'mg' ? 1.6 : cls === 'pistol' ? 0.8 : 1; flash.scale.set(s, s, s * (0.8 + Math.random() * 0.5)); }
    // brass
    for (let i = brass.length - 1; i >= 0; i--) { const b = brass[i]; b.t += dt; b.v.y -= 9.8 * dt; b.mesh.position.addScaledVector(b.v, dt); b.mesh.rotation.x += b.w * dt; b.mesh.rotation.y += b.w * 0.7 * dt; if (b.t > 0.7) releaseBrass(i); }
    vm.animation.brass = brass.length;
  };
  function releaseBrass(i) {
    const b = brass.splice(i, 1)[0]; root.remove(b.mesh);
    if (!brassPool.has(b.fit)) brassPool.set(b.fit, []);
    brassPool.get(b.fit).push(b);
  }
  function spawnBrass(fit) {
    if (!vm.model.anchors.ejection) return;
    if (brass.length >= 24) releaseBrass(0);
    let b = brassPool.get(fit)?.pop();
    if (!b) { b = { mesh: buildItemModel(fit), fit, v: V3(), w: 0, t: 0 }; vm.animation.brassAllocated++; }
    const g = vm.model.group, a = vm.model.anchors.ejection, m = b.mesh;
    m.position.set(a[0], a[1], a[2]).applyQuaternion(g.quaternion).add(g.position);
    m.quaternion.copy(g.quaternion);
    b.v.set(1.6 + Math.random() * 0.6, 1.0 + Math.random() * 0.5, 0.3 + Math.random() * 0.4).applyQuaternion(g.quaternion);
    b.w = 20 + Math.random() * 20; b.t = 0; root.add(m); brass.push(b);
  }
  // Spawn/exit resets presentation only. Model/geometry caches and lifetime event counters stay useful.
  vm.resetMotion = () => {
    if (!FIG) return;
    vm.clearEvents();
    for (const obj of [vm.kick, vm.lag, vm.motion]) for (const key in obj) obj[key] = 0;
    vm.lastYaw = vm.lastPitch = null; vm.idleTime = vm.t = vm.flashT = vm.boltT = vm.swapY = 0;
    flashPending = false; flash.visible = handMag.visible = false;
    while (brass.length) releaseBrass(brass.length - 1);
    vm.animation.brass = 0; vm.animation.action = null; vm.animation.progress = 0;
    actionOffset.fill(0); lastAction = null; transition = 1;
  };
  vm.fov = (base, ads) => base / (1 + 0.18 * sstep(ads));
  // RENDERKIT figures: 'grip' (the fist on the weapon, default) | 'open' (relaxed: swimming, pressing on a wound); no-op classic
  vm.handShape = (side, shape, amount=null) => { const d=arms[side].hand.userData;if(!d.poseRig)return;d.shape=shape;d.poseRig.setPose(shape==='open'?clamp(amount??1,0,1):0); };
  vm.railGrip=(side,amount)=>railGrip(arms[side].hand,amount);
  const xrPos = new THREE.Vector3(), xrQ = new THREE.Quaternion(), xrModelQ = new THREE.Quaternion(), xrGrip = new THREE.Vector3(), xrForward = new THREE.Vector3(0,0,-1);
  const xrHead = new THREE.Vector3(), xrHeadQ = new THREE.Quaternion(), xrInverse = new THREE.Quaternion(), xrShoulder = new THREE.Vector3(), xrWrist = new THREE.Vector3();
  vm.render = function (renderer, worldCam, trackedRay = null) {
    if (renderer.xr.isPresenting && renderer.xr.enabled) {
      // The desktop viewmodel's origin camera cannot be used for stereo. Place its scene in world space and
      // render through the same tracked eye cameras as the world; no second updateCamera with an origin camera.
      xrPos.setFromMatrixPosition(worldCam.matrixWorld); xrQ.setFromRotationMatrix(worldCam.matrixWorld);
      xrHead.copy(xrPos);xrHeadQ.copy(xrQ);
      if (trackedRay && vm.model) {
        xrQ.setFromUnitVectors(xrForward,trackedRay.direction);
        xrPos.copy(trackedRay.origin); vm.model.group.updateMatrix();
        xrGrip.fromArray(vm.model.anchors.grip || [0,0,0]).applyMatrix4(vm.model.group.matrix);
        scene.quaternion.copy(xrQ).multiply(xrModelQ.copy(vm.model.group.quaternion).invert());
        scene.position.copy(xrPos).sub(xrGrip.applyQuaternion(scene.quaternion));
      } else { scene.position.copy(xrPos); scene.quaternion.copy(xrQ); }
      // Desktop shoulders are camera-relative. Re-anchor them to the tracked head instead of rotating the
      // entire upper body around the controller when its wrist turns.
      xrInverse.copy(scene.quaternion).invert();
      for(const side of ['L','R']){const arm=arms[side];xrShoulder.copy(arm.sh);
        arm.sh.copy(SHOULDER[side]).applyQuaternion(xrHeadQ).add(xrHead).sub(scene.position).applyQuaternion(xrInverse);
        arm.hand.updateMatrix();xrWrist.copy(arm.hand.userData.wrist).applyMatrix4(arm.hand.matrix);solveArm(arm,xrWrist);arm.sh.copy(xrShoulder);
      }
      const ac=renderer.autoClear; renderer.autoClear=false; renderer.render(scene,worldCam); renderer.autoClear=ac;
      scene.position.set(0,0,0);scene.quaternion.identity();flashPending=false;return;
    }
    cam.fov = worldCam.fov; cam.aspect = worldCam.aspect; cam.updateProjectionMatrix();
    if (vm.inspect) { cam.position.fromArray(vm.inspect.pos); cam.lookAt(vm.inspect.look[0], vm.inspect.look[1], vm.inspect.look[2]); } else { cam.position.set(0, 0, 0); cam.rotation.set(0, 0, 0); }   // debug: orbit the arms
    const ac = renderer.autoClear; renderer.autoClear = false; renderer.clearDepth(); renderer.render(scene, cam); renderer.autoClear = ac; flashPending = false;
  };
  return vm;
}
