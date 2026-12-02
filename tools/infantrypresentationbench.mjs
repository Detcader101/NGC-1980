#!/usr/bin/env node
// Geometry/material contracts for infantry close-ups. No browser, GPU or visual-quality claim.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
const legacy = process.argv.includes('--legacy');
globalThis.location = { search: legacy ? '?rk=0' : '?rk=figures' };
register('data:text/javascript,' + encodeURIComponent(`export async function resolve(s,c,n){if(s==='three')return{url:${JSON.stringify(new URL('../game/vendor/three.module.min.js', import.meta.url).href)},shortCircuit:true};return n(s,c);}`));
const THREE = await import('three');
const { Kit, KITMAT } = await import('../game/js/units/infantry/meshkit.js');
const { buildWeaponModel, buildItemModel } = await import('../game/js/units/infantry/weaponmodels.js');
let passed = 0, failed = 0;
function test(name, fn) { try { fn(); passed++; console.log('PASS ' + name); } catch (e) { failed++; console.error('FAIL ' + name + ': ' + e.message); } }
// Captured directly from shader-library 511c05f63ba169578ea06f0536b1b3685ed6a6ed with rk=0.
// Covers every geometry attribute, index, part order, transform, anchor/sight value and visible material property.
// These byte contracts complement, but do not replace, the parent's same-scene pixel comparison.
const LEGACY = {
  M16A1: ['2021f088fc462d89337956e4a9b7b69c1a4eb9ea17f16f34af88265a4a5c63b3', 'b2b867c16d6fc36667d7f73a70009384368fa29266177f0cbb4a34fb29a03318'],
  'M16A1/M203': ['e911f55e0242d07ef930971626ddeb7474417e20e40d05d63abb0fa7d864f990', '4edeed41300c0fcdecda9bed583da02322580f834b3b147269c79bbae38bb49e'],
  M60: ['ddb722100dbc566c1a3f360b7d63aefa1b23f521978789baae3b18e2643dbd50', '70c851fef41140bffe5b1aa70289690078acf5e6fc20338fea90964e6083cc35'],
  M72A2: ['4ba64407b84e6b97557faf94694676e9cb047013801e95b54740fd88cb5c72e3', '947dc26ed292b09bb2da2afa300678ee576849c8589bf79e5c461021fa792eb0'],
  M1911A1: ['4155c1603a4066171ad257eabd5db00c5b330d1e2ac3fd93dbd5420bbf5836fa', '1d2f301634dbfd0be243a04ab59a473d5d0afcbf8d7f2736b31625e43f3206af'],
};
const LEGACY_ITEMS = {
  'M16-20': '6374a7adffc21a79d47054e5b1b6413161e86affb4f2b3cb32dc953acd8a71a5',
  'M1911-7': '8b31a6bbe328dfc3ebdb284cf4ced828d7c7d7b3ab3245d7ea0831b18f1d2904',
  '40mm': 'fe46245f08a3a630bb589c81da383fa4170f8f7ae80fc029c0cbe5cd4fcd1ca4',
  'M60-belt': '2890d2098f0212cf937c62d6d87b39a4808a706dd9f5f8c3b4259cdcfcaca401',
  'M60-barrel': '79a9e0ca57bab9fd6e5000fac48649a5e20e38937eec05709b4f2f384a4972b4',
  case556: '09ad905fdcb8b9913a468930e7deba1e75d711c57ce2b4385c0a29fa01dc00b3',
  case762: '6bea22b44909596a6c756b751470ebb974075c0bbc0087b719682156c1960035',
  case45: '6bc9da523f239eeeba66e88988b3b81e9644f5124778801c521646c0ddb3c69a',
  case40: 'b295348920ee0db876257960343a50dcf55f64cb64685286844a41dea61751e8',
  tube: '2c542600215365e74aa0f1735f705a0963a1a7da5468dfe7d00965e13dbcdb16',
};
function fingerprint(model) {
  const h = createHash('sha256'); model.group.updateMatrixWorld(true);
  h.update(JSON.stringify({ anchors: model.anchors, sight: model.sight, parts: Object.keys(model.parts) }));
  model.group.traverse(o => {
    h.update(JSON.stringify({ name: o.name, position: o.position.toArray(), rotation: o.quaternion.toArray(), visible: !!o.visible }));
    if (!o.isMesh) return;
    for (const [key, a] of Object.entries(o.geometry.attributes)) { h.update(key); h.update(Buffer.from(a.array.buffer, a.array.byteOffset, a.array.byteLength)); }
    if (o.geometry.index) h.update(Buffer.from(o.geometry.index.array.buffer));
    const m = o.material;
    h.update(JSON.stringify({ type: m.type, color: m.color?.getHex(), emissive: m.emissive?.getHex(), flat: m.flatShading, side: m.side, transparent: m.transparent, opacity: m.opacity, depthWrite: m.depthWrite, blending: m.blending }));
  });
  return h.digest('hex');
}
if (legacy) {
  for (const [key, hashes] of Object.entries(LEGACY)) for (const [i, detail] of ['low', 'high'].entries()) test(key + ' ' + detail + ': rk=0 matches shader-library baseline', () => {
    assert.equal(fingerprint(buildWeaponModel(key, { detail })), hashes[i]);
  });
  for (const [fit, hash] of Object.entries(LEGACY_ITEMS)) test(fit + ': rk=0 loose item matches shader-library baseline', () => {
    assert.equal(fingerprint({ group: buildItemModel(fit, { detail: 'high' }), anchors: {}, sight: {}, parts: {} }), hash);
  });
  console.log(passed + ' passed, ' + failed + ' failed (rk=0 baseline contracts)');
  process.exit(failed ? 1 : 0);
}
function volume(g) {
  const p = g.attributes.position; let v = 0;
  for (let i = 0; i < p.count; i += 3) v += p.getX(i) * (p.getY(i + 1) * p.getZ(i + 2) - p.getZ(i + 1) * p.getY(i + 2))
    + p.getY(i) * (p.getZ(i + 1) * p.getX(i + 2) - p.getX(i + 1) * p.getZ(i + 2))
    + p.getZ(i) * (p.getX(i + 1) * p.getY(i + 2) - p.getY(i + 1) * p.getX(i + 2));
  return v / 6;
}
for (const plane of ['xy', 'zy', 'xz']) test(`prism ${plane}: outward normals and positive volume after axis mapping`, () => {
  const g = new Kit().prism([[-1, -1], [1, -1], [1, 1], [-1, 1]], 2, 0xffffff, [0, 0, 0], plane).geometry();
  assert.ok(Math.abs(volume(g) - 8) < 1e-6, 'closed cube has signed volume +8');
  const p = g.attributes.position, n = g.attributes.normal;
  for (let i = 0; i < p.count; i++) assert.ok(p.getX(i) * n.getX(i) + p.getY(i) * n.getY(i) + p.getZ(i) * n.getZ(i) > 0, 'front face points out');
});
// Exercise actual front-face culling on a concave profile, including placement and rotation. A signed volume
// alone can pass even when some triangles have the wrong winding or a concave opening has been filled.
for (const plane of ['xy', 'zy', 'xz']) test(`prism ${plane}: exterior rays hit both caps and preserve the concave opening`, () => {
  const mesh = new Kit().prism([[0, 0], [2, 0], [2, 1], [1, 1], [1, 2], [0, 2]], 0.4, 0xffffff, [0, 0, 0], plane).mesh();
  mesh.position.set(4, -3, 2); mesh.rotation.set(0.3, -0.6, 0.7); mesh.updateMatrixWorld(true);
  const mapped = (a, b, c) => new THREE.Vector3(...(plane === 'zy' ? [c, b, a] : plane === 'xz' ? [a, c, b] : [a, b, c]));
  for (const side of [-1, 1]) {
    const direction = mapped(0, 0, -side).transformDirection(mesh.matrixWorld);
    const ray = new THREE.Raycaster(mapped(0.4, 0.7, 2 * side).applyMatrix4(mesh.matrixWorld), direction);
    const hits = ray.intersectObject(mesh);
    assert.ok(hits.length > 0 && Math.abs(hits[0].distance - 1.8) < 1e-6, 'nearest outward cap survives FrontSide culling');
    ray.ray.origin.copy(mapped(1.5, 1.5, 2 * side).applyMatrix4(mesh.matrixWorld));
    assert.equal(ray.intersectObject(mesh).length, 0, 'concave notch stays empty');
  }
});
test('rounded box preserves dimensions, volume orientation and finite normals', () => {
  const g = new Kit().rbox(0.032, 0.056, 0.26, 0.003, 0xffffff).geometry(); g.computeBoundingBox();
  const size = g.boundingBox.getSize(new THREE.Vector3());
  [size.x, size.y, size.z].forEach((v, i) => assert.ok(Math.abs(v - [0.032, 0.056, 0.26][i]) < 1e-7));
  assert.ok(volume(g) > 0 && volume(g) < 0.032 * 0.056 * 0.26);
  assert.ok([...g.attributes.normal.array].every(Number.isFinite));
});
test('rounded box zero and oversized radii preserve the requested envelope', () => {
  for (const radius of [0, 1]) {
    const g = new Kit().rbox(0.02, 0.05, 0.1, radius, 0xffffff).geometry(); g.computeBoundingBox();
    const size = g.boundingBox.getSize(new THREE.Vector3());
    [size.x, size.y, size.z].forEach((v, i) => assert.ok(Math.abs(v - [0.02, 0.05, 0.1][i]) < 1e-7));
    assert.ok(volume(g) > 0);
    assert.ok([...g.attributes.normal.array].every(Number.isFinite));
  }
});

// Retain the incoming RenderKit geometry, including its existing furniture meshes and richer belt links.
const BUDGET = {
  M16A1: { lowTriangles: 1956, lowMeshes: 11, highMeshes: 11, highTriangles: 8000 },
  'M16A1/M203': { lowTriangles: 4016, lowMeshes: 16, highMeshes: 16, highTriangles: 11000 },
  M60: { lowTriangles: 5520, lowMeshes: 17, highMeshes: 24, highTriangles: 18000 },
  M72A2: { lowTriangles: 2276, lowMeshes: 9, highMeshes: 9, highTriangles: 6000 },
  M1911A1: { lowTriangles: 1712, lowMeshes: 6, highMeshes: 6, highTriangles: 5800 },
};
function stats(model) {
  let triangles = 0, meshes = 0, physical = 0;
  model.group.traverse(o => { if (o.isMesh) {
    meshes++; const g = o.geometry;
    triangles += (g.index?.count ?? g.attributes.position.count) / 3;
    assert.ok(!o.material.isMeshPhongMaterial, 'old Phong substitution must not replace the physical pipeline');
    if (o.material.isMeshStandardMaterial) {
      physical++;
      assert.equal(g.attributes.figCoord?.count, g.attributes.position.count, 'rest coordinates retained');
      assert.equal(g.attributes.figSurface?.count, g.attributes.position.count, 'per-pixel surface tags retained');
    }
    for (const [name, attribute] of Object.entries(g.attributes)) assert.ok([...attribute.array].every(Number.isFinite), o.name + ' finite ' + name);
  } });
  return { triangles, meshes, physical };
}
for (const [key, budget] of Object.entries(BUDGET)) {
  const low = buildWeaponModel(key, { detail: 'low' }), high = buildWeaponModel(key, { detail: 'high' });
  test(`${key}: RenderKit low-detail polygon/mesh budgets and physical surfaces`, () => {
    const s = stats(low); assert.equal(s.triangles, budget.lowTriangles); assert.equal(s.meshes, budget.lowMeshes); assert.ok(s.physical > 0);
  });
  test(`${key}: close-up geometry stays inside bounded triangle and rigid-part draw budgets`, () => {
    const s = stats(high); assert.ok(s.triangles <= budget.highTriangles); assert.equal(s.meshes, budget.highMeshes); assert.ok(s.physical > 0);
    console.log('  ' + JSON.stringify(s));
  });
  test(`${key}: high/low variants share every grip, muzzle and sight contract`, () => {
    assert.deepEqual(high.anchors, low.anchors); assert.deepEqual(high.sight, low.sight);
    assert.deepEqual(Object.keys(high.parts), Object.keys(low.parts));
  });
  test(`${key}: animated mechanical states remain finite, and reset returns each part home`, () => {
    const original = {};
    high.group.traverse(o => { original[o.uuid] = [...o.position.toArray(), ...o.quaternion.toArray()]; });
    for (let i = 0; i <= 60; i++) {
      const p = i / 60;
      high.setState({ charge: p, bolt: p, cover: p, glOpen: p, slide: p, law: p, lawSights: p, bipod: p, heat: 600, time: p });
      high.group.updateMatrixWorld(true);
      high.group.traverse(o => assert.ok(o.matrixWorld.elements.every(Number.isFinite), o.name + ' finite matrix'));
    }
    high.setState({});
    high.group.traverse(o => assert.deepEqual([...o.position.toArray(), ...o.quaternion.toArray()], original[o.uuid], o.name + ' resets'));
  });
}
for (const [key, fit] of [['M16A1', 'M16-20'], ['M1911A1', 'M1911-7']]) test(`${key}: seated and held magazines share geometry while retaining their item origin`, () => {
  const model = buildWeaponModel(key, { detail: 'high' }), held = buildItemModel(fit, { detail: 'high' });
  const seated = model.parts.mag.children[0];
  const a = held.geometry.attributes.position.array, b = seated.geometry.attributes.position.array;
  assert.equal(a.length, b.length);
  for (let i = 0; i < a.length; i++) assert.ok(Math.abs(a[i] - b[i] - (fit === 'M1911-7' && i % 3 === 2 ? 0.006 : 0)) < 1e-8);
  assert.deepEqual(held.geometry.attributes.color.array, seated.geometry.attributes.color.array);
  assert.equal(held.material, seated.material);
});
test('shared physical materials retain RenderKit figure surface hooks', () => {
  assert.equal(KITMAT.steel(), KITMAT.steel()); assert.equal(KITMAT.plastic(), KITMAT.plastic());
  assert.ok(KITMAT.steel().isMeshStandardMaterial && KITMAT.plastic().isMeshStandardMaterial);
  assert.ok(KITMAT.steel().userData.figureSurface && KITMAT.plastic().userData.figureSurface);
});
test('material substitution preserves sight transparency and independent heat glow', () => {
  for (const key of ['M16A1', 'M60', 'M72A2']) {
    const model = buildWeaponModel(key, { detail: 'high' });
    const sight = key === 'M16A1' ? model.parts.aperture.children[0] : key === 'M60' ? model.parts.leaf.getObjectByName('slide') : model.parts.rearSight.children[0];
    assert.ok(sight.material.isMeshBasicMaterial && sight.material.transparent && !sight.material.depthWrite);
    assert.equal(sight.material.opacity, 0.62);
  }
  const hot = buildWeaponModel('M60', { detail: 'high' }), cold = buildWeaponModel('M60', { detail: 'high' });
  hot.setState({ heat: 600 });
  assert.ok(hot.parts.glow.material.isMeshBasicMaterial && hot.parts.glow.material.opacity > 0);
  assert.equal(cold.parts.glow.material.opacity, 0, 'heat state cannot leak through a shared material');
});
test('rk=0 retains shader-library weapon and loose-item output', () => {
  const child = spawnSync(process.execPath, [new URL(import.meta.url).pathname, '--legacy'], { encoding: 'utf8' });
  if (child.status !== 0) throw new Error(child.stdout + child.stderr);
  console.log('  20 exact rk=0 geometry/material contracts passed');
});
console.log(`${passed} passed, ${failed} failed`);
process.exitCode = failed ? 1 : 0;
