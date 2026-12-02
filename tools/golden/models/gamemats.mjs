#!/usr/bin/env node
// Golden traces for game/js/renderkit/gamemats.js (RenderKit surface on, the game's default; detail tier 2): the
// parameters of the materials pbr / wrapFactory / glass / decal / worldSurface build over the option combinations the
// game's call sites use (every role named and auto-picked from the legacy shininess, detail true / presets / spread
// presets on every role, maps, alpha test, emissive, transparency, sides, polygon offset, rk: false).
// Rust: native/crates/ngc-models-air/tests/gamemats.rs against ngc_geo::gamemats.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { matDigest } from './_support/digest.mjs';

useThree();
const THREE = await import('three');
const G = await game('renderkit/gamemats.js');
if (!G.RKS) throw new Error('RenderKit surface is off under Node: the exporter needs the default (on)');

const tex = new Map();
const T = name => { if (!tex.has(name)) { const t = new THREE.Texture(); t.name = name; tex.set(name, t); } return tex.get(name); };
const SIDE = { front: THREE.FrontSide, back: THREE.BackSide, double: THREE.DoubleSide };
// input options (JSON) -> the JS options object: textures by name, sides by name, detail presets by name or object
function jsOpts(o = {}) {
  const r = {};
  for (const [k, v] of Object.entries(o)) {
    if (k === 'side') r.side = SIDE[v];
    else if (/map$|Map$/.test(k)) r[k] = T(v);
    else if (k === 'rk' && v && typeof v === 'object') r.rk = { ...v, ...(v.detail && typeof v.detail === 'object' ? { detail: v.detail.preset ? { ...G.DETAIL[v.detail.preset], ...v.detail.with } : v.detail } : {}) };
    else r[k] = v;
  }
  return r;
}
const preset = name => (name ? G.DETAIL[name] : null);

const cases = [];
const add = (name, input, mat) => cases.push({ name, input, output: matDigest(mat) });

// ---- pbr: the hi-fi Huey's role() helper: pbr(() => null, color, { ...o, rk: { role, detail } }, role)
const army = { preset: 'army', with: { dust: 0.08, streak: 0.08 } };
const hifi = [
  [0xffffff, 'flat', { map: 'skin.map', bumpMap: 'skin.aux', bumpScale: 1.2, roughnessMap: 'skin.aux', alphaTest: 0.5 }, army],
  [0xffffff, 'flat', { map: 'dog.map', bumpMap: 'dog.aux', bumpScale: 1.2, roughnessMap: 'dog.aux' }, army],
  [0x4d5230, 'flat', {}, army], [0x25271f, 'dark', {}, null], [0x1a1a18, 'rubber', {}, null], [0x6c7072, 'metal', {}, null],
  [0x3c3f41, 'grimy', {}, null], [0x9a9c98, 'grimy', {}, null],
  [0x2c2e2b, 'paint', {}, { preset: 'air', with: { panel: 0, dust: 0.05, wear: 0.05, streak: 0 } }], [0xd8b21c, 'paint', {}, null],
  [0xffffff, 'flat', { map: 'door.map', bumpMap: 'door.aux', bumpScale: 1.2, roughnessMap: 'door.aux', alphaTest: 0.5, side: 'double' }, army],
  [0x5a5e50, 'flat', { map: 'skin.map', alphaTest: 0.5, side: 'back' }, { preset: 'army', with: { dust: 0.1, wear: 0, streak: 0 } }],
  [0x3a3d33, 'rubber', {}, { preset: 'army', with: { dust: 0.3, wear: 0 } }],
  [0x7a2a1c, 'fabric', { side: 'double' }, null], [0x3d3833, 'grimy', { side: 'double' }, null], [0x515a3c, 'armor', {}, army],
  [0xb8b8a8, 'lamp', {}, null], [0x6a140e, 'lamp', { transparent: true, opacity: 0.9 }, null], [0x8b8e88, 'metal', {}, null],
];
for (const [i, [c, r, o, d]] of hifi.entries()) {
  const rk = { role: r, detail: d };
  add(`hifi-${i}-${r}`, { fn: 'pbr', color: c, o: { ...o, rk }, base: r, baseDetail: null }, G.pbr(() => null, c, jsOpts({ ...o, rk }), r));
}
// ---- every role by name, with and without a detail preset (wear / panel masks by role), and the base preset
for (const r of Object.keys(G.ROLES)) {
  add(`role-${r}`, { fn: 'pbr', color: 0x6a7058, o: { rk: r }, base: 'paint', baseDetail: null }, G.pbr(() => null, 0x6a7058, jsOpts({ rk: r }), 'paint'));
  add(`role-${r}-air`, { fn: 'pbr', color: 0x6a7058, o: { rk: { role: r, detail: { preset: 'air', with: {} } } }, base: 'paint', baseDetail: null },
    G.pbr(() => null, 0x6a7058, jsOpts({ rk: { role: r, detail: { preset: 'air', with: {} } } }), 'paint'));
}
for (const p of Object.keys(G.DETAIL)) {
  add(`base-detail-${p}`, { fn: 'pbr', color: 0x4b5320, o: { rk: { detail: true } }, base: 'flat', baseDetail: p }, G.pbr(() => null, 0x4b5320, jsOpts({ rk: { detail: true } }), 'flat', preset(p)));
  add(`base-detail-${p}-metal`, { fn: 'pbr', color: 0x4b5320, o: { rk: { role: 'metal', detail: true } }, base: 'flat', baseDetail: p }, G.pbr(() => null, 0x4b5320, jsOpts({ rk: { role: 'metal', detail: true } }), 'flat', preset(p)));
}
// ---- wrapFactory: the classic Huey's M (Phong legacy, base 'flat', DETAIL.army); auto roles from the shininess
const legacy = (c, o = {}) => new THREE.MeshPhongMaterial({ color: c, flatShading: true, shininess: 14, ...o });
const M = G.wrapFactory(legacy, 'flat', G.DETAIL.army);
const classic = [
  [0x4b5320, { rk: { detail: true } }], [0x30351c, {}], [0x141512, { shininess: 6, rk: 'dark' }], [0x45484a, { shininess: 50 }],
  [0xd0d0d0, { shininess: 60 }], [0x101010, { shininess: 4 }], [0x101010, { shininess: 7 }], [0x272927, { shininess: 25, rk: 'paint' }],
  [0x353b2c, { side: 'back' }], [0x2a2d25, { rk: 'rubber' }], [0x1c2a22, { shininess: 90, specular: 0x9fb8aa, rk: 'lamp' }],
  [0x5a120e, {}], [0x333333, {}], [0xc19a77, { rk: 'skin' }], [0x3a3632, { shininess: 40, side: 'double' }],
  [0x887766, { emissive: 0x221100, emissiveIntensity: 0.6 }], [0xffffff, { vertexColors: true, rk: 'fabric' }],
  [0x556644, { transparent: true, opacity: 0.5, depthWrite: false }], [0x556644, { polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -4 }],
  [0x556644, { roughness: 0.33, metalness: 0.1 }], [0x556644, { rk: { role: 'hull', detail: { preset: 'ship', with: { dust: 0.3 } } } }],
  [0x6b6b6b, { rk: { detail: { preset: 'armor', with: { camouflage: 0.6, camoColor: 0x404830, wetness: 0.2 } } } }],
];
for (const [i, [c, o]] of classic.entries()) add(`classic-${i}`, { fn: 'wrap', legacy: 'phong14', color: c, o, base: 'flat', baseDetail: 'army' }, M(c, jsOpts(o)));
// rk: false keeps the legacy material
add('classic-rk-false', { fn: 'wrap', legacy: 'phong14', color: 0x4b5320, o: { rk: false, side: 'double' }, base: 'flat', baseDetail: 'army' }, M(0x4b5320, jsOpts({ rk: false, side: 'double' })));
// base 'paint' with DETAIL.air, as the jet / rotary kits (jetmodel.js, meshkit.js)
const MP = G.wrapFactory((c, o = {}) => new THREE.MeshPhongMaterial({ color: c, shininess: 22, ...o }), 'paint', G.DETAIL.air);
for (const [i, [c, o]] of [[0x8a9298, {}], [0x8a9298, { rk: { detail: true } }], [0x222222, { shininess: 3 }], [0xeeeeee, { shininess: 80 }]].entries())
  add(`paint-${i}`, { fn: 'wrap', legacy: 'phong22', color: c, o, base: 'paint', baseDetail: 'air' }, MP(c, jsOpts(o)));

// ---- glass
const glasses = [
  {}, { color: 0x7a968c, opacity: 0.38, alphaMap: 'glassMask.aux', alphaTest: 0.5, side: 'double' }, { color: 0x2f7a46, opacity: 0.66, alphaMap: 'glassMask.aux', alphaTest: 0.5, side: 'double' },
  { color: 0x7a968c, opacity: 0.38 }, { color: 0x8fb5a2, opacity: 0.28 }, { color: 0x2f7a46, opacity: 0.6 }, { side: 'front', roughness: 0.2 }, { opacity: 0.5, depthWrite: true },
];
for (const [i, o] of glasses.entries()) add(`glass-${i}`, { fn: 'glass', o }, G.glass(() => null, jsOpts(o)));
// ---- decal
for (const [i, o] of [{ map: 'army' }, { map: 'serial', opacity: 0.8 }, { map: 'star', color: 0xdddddd, polygonOffsetFactor: -4 }].entries())
  add(`decal-${i}`, { fn: 'decal', o }, G.decal(() => null, jsOpts(o)));
// ---- worldSurface
for (const [i, o] of [{}, { side: 'double' }, { role: 'wood', detail: false }, { role: 'metal' }, { role: 'fabric', side: 'back' }].entries())
  add(`world-${i}`, { fn: 'world', o }, G.worldSurface(() => null, jsOpts(o)));

report(writeGolden('models/gamemats.json', { module: 'renderkit/gamemats.js', cases }));
