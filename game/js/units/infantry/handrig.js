// Articulated first-person hands. One skinned draw per hand; each finger has two joints.
// Rest pose wraps the established 32 mm grip, preserving body/throw overlay wrist and item anchors.
import * as THREE from 'three';
import { Kit, CAMO, COL } from './meshkit.js';

// The fitted LP/SDF hand keeps its welded surface, material and authored grip/open/rail targets. This adapter
// supplies the same independent open/index pose contract as the standalone joint rig below. The third morph is
// an index-only opening from the fitted grip, built from its SDF primitive weights rather than a vertex mask.
// Its negative correction when index < open is intentional: subtract the index portion of the all-open target.
// No per-frame geometry work or additional draw is needed. Call apply() after changing activeProfile.
export function attachFittedHandPose(hand) {
  const d = hand.userData;
  if (d.poseRig) return d.poseRig;
  const unit = value => Number.isFinite(value) ? Math.max(0, Math.min(1, value)) : 0;
  d.open = unit(d.open ?? d.openAmount ?? 0); d.index = unit(d.index ?? d.open);
  d.openAmount = d.open; d.railAmount = unit(d.railAmount ?? 0);
  d.wrist ||= new THREE.Vector3();
  const apply = () => {
    const profile = d.activeProfile;
    if (!profile) return;
    const mesh = profile.shapes.grip, weights = mesh.morphTargetInfluences;
    if (!weights || weights.length < 3) throw new Error('Fitted hand pose requires open, rail and index-only morph targets');
    const r = d.railAmount, free = 1 - r;
    weights[0] = free * d.open; weights[1] = r; weights[2] = free * (d.index - d.open);
    mesh.visible = true; if (profile.shapes.open) profile.shapes.open.visible = false;
    d.wrist.copy(profile.wrist);
    if (d.rail) d.wrist.lerp(d.rail.wrist, r);
  };
  const setPose = (open, index = open) => {
    d.open = unit(open); d.index = unit(index); d.openAmount = d.open; apply();
  };
  const setRail = amount => { d.railAmount = unit(amount); apply(); };
  d.poseRig = { setPose, setRail, apply }; d.pose = setPose;
  apply();
  return d.poseRig;
}

export function buildHand(side) {
  const s = side === 'L' ? -1 : 1, skin = CAMO.vary(COL.skin, 0.025, 0.035);
  const g = new THREE.Group(), rootBone = new THREE.Bone(), bones = [rootBone], pieces = [], fingers = [];
  const piece = (k, bone) => pieces.push({ geometry: k.geometry(), bone: bones.indexOf(bone) });
  const boneAt = (parent, pos) => { const b = new THREE.Bone(); b.position.fromArray(pos); parent.add(b); bones.push(b); return b; };
  const k = new Kit();
  k.sphere(1, skin, [s * 0.033, -0.002, 0.029], 16, [0.019, 0.046, 0.049]);
  k.sphere(1, skin, [s * 0.029, 0.027, 0.039], 12, [0.022, 0.022, 0.031]);
  k.sphere(1, skin, [s * 0.035, -0.003, 0.073], 12, [0.018, 0.031, 0.031]);
  for (let i = 0; i < 3; i++) k.rod([s * 0.050, 0.021 - i * 0.019, 0.006], [s * 0.048, 0.015 - i * 0.016, 0.058], 0.0015, 0xc49a79, true, 6);
  piece(k, rootBone);
  for (let i = 0; i < 4; i++) {
    const y = 0.030 - i * 0.021, length = [0.94, 1, 0.96, 0.80][i];
    const a = [s * 0.041, y, -0.010], b = [-s * 0.010 * length, y, -0.026], c = [-s * 0.024 * length, y, 0.001];
    const base = boneAt(rootBone, a), tip = boneAt(base, b.map((v, j) => v - a[j]));
    const pk = new Kit(); pk.rod(a, b, 0.0087, skin, true, 10); pk.sphere(0.0095, skin, a, 10, [1.05, 0.9, 1]); pk.sphere(0.0089, skin, b, 10);
    piece(pk, base);
    const dk = new Kit(); dk.rod(b, c, 0.0078, skin, true, 10); dk.sphere(0.0078, skin, c, 10);
    dk.sphere(1, 0xd4b29a, [-s * (0.029 * length), y + 0.001, -0.001], 10, [0.0015, 0.0058, 0.009]);
    dk.rod([-s * 0.020 * length, y - 0.006, -0.016], [-s * 0.020 * length, y + 0.006, -0.016], 0.0008, 0xaf8262, true, 5);
    piece(dk, tip); fingers.push({ base, tip });
  }
  const thumb = boneAt(rootBone, [s * 0.027, 0.039, 0.035]);
  const tk = new Kit(); tk.sphere(1, skin, [s * 0.024, 0.046, 0.018], 12, [0.014, 0.016, 0.025]);
  tk.rod([s * 0.024, 0.051, 0.011], [-s * 0.010, 0.054, -0.010], 0.010, skin, true, 10);
  tk.sphere(0.010, skin, [-s * 0.010, 0.054, -0.010], 10, [1, 0.8, 1]);
  tk.sphere(1, 0xd4b29a, [-s * 0.012, 0.062, -0.010], 10, [0.008, 0.0015, 0.010]); piece(tk, thumb);
  const count = pieces.reduce((n, p) => n + p.geometry.attributes.position.count, 0);
  const geometry = new THREE.BufferGeometry(), positions = new Float32Array(count * 3), colors = new Float32Array(count * 3), normals = new Float32Array(count * 3);
  const indices = new Uint16Array(count * 4), weights = new Float32Array(count * 4);
  let offset = 0;
  for (const p of pieces) {
    const a = p.geometry.attributes, n = a.position.count;
    positions.set(a.position.array, offset * 3); colors.set(a.color.array, offset * 3); normals.set(a.normal.array, offset * 3);
    for (let i = offset; i < offset + n; i++) { indices[i * 4] = p.bone; weights[i * 4] = 1; }
    offset += n; p.geometry.dispose();
  }
  geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3)); geometry.setAttribute('normal', new THREE.BufferAttribute(normals, 3));
  geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3)); geometry.setAttribute('skinIndex', new THREE.BufferAttribute(indices, 4)); geometry.setAttribute('skinWeight', new THREE.BufferAttribute(weights, 4));
  geometry.computeBoundingSphere();
  const mat = new THREE.MeshPhongMaterial({ vertexColors: true, shininess: 12, specular: 0x241a15, side: THREE.DoubleSide });
  const mesh = new THREE.SkinnedMesh(geometry, mat); mesh.name = 'hand' + side; mesh.add(rootBone); g.add(mesh);
  g.updateMatrixWorld(true); mesh.bind(new THREE.Skeleton(bones)); mesh.frustumCulled = false;
  g.userData.wrist = new THREE.Vector3(s * 0.036, 0, 0.097); g.userData.open = 0; g.userData.index = 0;
  g.userData.pose = (open, index = open) => {
    g.userData.open = Math.max(0, Math.min(1, open)); g.userData.index = Math.max(0, Math.min(1, index));
    for (let i = 0; i < fingers.length; i++) { const f = fingers[i], o = i === 0 ? g.userData.index : g.userData.open;
      f.base.rotation.y = -s * o * (1.08 + i * 0.035); f.base.rotation.z = s * o * (i - 1.5) * 0.025; f.tip.rotation.y = -s * o * 0.72;
    }
    thumb.rotation.y = s * g.userData.open * 0.35; thumb.rotation.z = -s * g.userData.open * 0.22;
  };
  return g;
}
