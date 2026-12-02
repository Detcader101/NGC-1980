#!/usr/bin/env node
// Golden traces for game/js/hueyhifi.js buildHueyHiFi(HUEY) (the UH-1H the game shows with RenderKit surface on):
//   build      every object in traverse order (name, type, parent, visible, renderOrder, frustumCulled, the 16
//              matrixWorld elements; for a mesh its geometry (hashes, counts, groups) and its material(s)), the
//              material table (matDigest; the LOD-dissolve band as the identity of its uniform, the Fresnel sky as
//              its shader text), the textures (sizes), the handles it returns, its per-LOD statistics
//   skin       HUEY_SKIN.surface() at points (the fuselage surface hueycockpit.js fits to)
//   anim-<k>   a sequence of animate(S, dt, time, inside) calls, each after a simulated draw of the LOD probe from a
//              camera distance: per object visible + matrixWorld, per mesh its material, per material colour /
//              opacity, the LOD uniforms
// Geometry digests carry every buffer (base64): a few surface normals differ from the port in near-zero values (sin /
// cos under central differences), and the test compares those value by value at Tol::F32.
// Crew figures (crewfig.js: another agent's) are recorded by name and transform only.
// Rust: native/crates/ngc-models-air/tests/hueyhifi.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { geoDigest, matDigest, patchTokens, dryRun } from './_support/digest.mjs';

useThree();
const THREE = await import('three');
const { HUEY } = await game('hueymodel.js');
const HF = await game('hueyhifi.js');

const CREW = new Set(['pilot', 'gunnerBody', 'crewChiefBody']);
const built = HF.buildHueyHiFi(HUEY);
const g = built.group;

// ---- registries (first-seen order)
const texIds = new Map(), texInfo = [];
const texName = t => { if (!t) return null; if (!texIds.has(t)) { texIds.set(t, 'tex' + texIds.size); texInfo.push({ id: texIds.get(t), w: t.image.width, h: t.image.height, srgb: t.colorSpace === THREE.SRGBColorSpace }); } return texIds.get(t); };
const lodIds = new Map();
const mats = new Map(), matList = [];
function matIndex(m) {
  if (mats.has(m)) return mats.get(m);
  const d = matDigest(m, texName);
  // LOD dissolve band (the identity of its uniform) and Fresnel sky (its shader text), read off a dry run
  if (d.patches.includes('hylod') || d.patches.includes('hyfres')) {
    const sh = dryRun(m);
    d.patches = d.patches.map(p => {
      if (p === 'hylod') { const u = sh.uniforms.hyLod; if (!lodIds.has(u)) lodIds.set(u, lodIds.size); return 'hylod:' + lodIds.get(u); }
      if (p === 'hyfres') { const mm = sh.fragmentShader.match(/mix\(gl_FragColor\.rgb, vec3\(([^)]*)\)/); return 'hyfres:' + mm[1]; }
      return p;
    });
  }
  mats.set(m, matList.length); matList.push(d); return mats.get(m);
}
const geos = new Map(), geoList = [];
const geoIndex = o => { if (!geos.has(o.geometry)) { geos.set(o.geometry, geoList.length); geoList.push(geoDigest(o.geometry, true)); } return geos.get(o.geometry); };

function walk(root, full) {
  const objs = [], idx = new Map();
  root.updateMatrixWorld(true);
  root.traverse(o => { idx.set(o, objs.length); objs.push(o); });
  return objs.map(o => {
    const r = { name: o.name, visible: o.visible, m: o.matrixWorld.elements.slice() };
    if (full) Object.assign(r, { type: o.type, parent: o.parent && idx.has(o.parent) ? idx.get(o.parent) : -1, renderOrder: o.renderOrder, frustumCulled: o.frustumCulled });
    if (o.isMesh) {
      r.mat = Array.isArray(o.material) ? o.material.map(matIndex) : matIndex(o.material);
      if (full) { if (CREW.has(o.name)) r.crew = true; else r.geo = geoIndex(o); }
    }
    return r;
  });
}

const cases = [];
const objects = walk(g, true);
const P = built.parts;
const handles = {
  mast: P.mast.name, spin: P.spin.name, teeter: P.teeter.name, stab: P.stab.name, disc: P.disc.name, swash: P.swash.name, tailRotor: P.tailRotor.name,
  elevator: P.elevator.name, gun: P.gun.name, gunner: P.gunner.name, beam: P.beam.name, lod: [P.lod.near.name, P.lod.mid.name, P.lod.far.name],
  blades: P.blades.map(b => [b.flap.name, b.pitch.name, b.body.name, b.tip.name]), doors: P.doors.map(d => d.name), pods: P.pods.map(p => p.length), shell: built.shell.map(o => o.name),
};
const st = g.userData.hyStats; let crewTris = 0, crewMeshes = 0; g.traverse(o => { if (o.isMesh && CREW.has(o.name)) { crewMeshes++; crewTris += (o.geometry.index ? o.geometry.index.count : o.geometry.attributes.position.count) / 3; } });
cases.push({ name: 'build', input: { xr: false }, output: { objects, geometries: geoList, handles, stats: { n: st.n, m: st.m, f: st.f }, crewTris, crewMeshes } });

// ---- the skin surface other modules fit to
{
  const S = HF.HUEY_SKIN.surface(), pts = [];
  for (let i = 0; i <= 60; i++) for (const ph of [0, 0.7, 1.6, 2.5, 3.14159, 4.0, 5.5]) pts.push([+(S.z0 + (S.z1 - S.z0) * i / 60).toFixed(5) + 0, ph]);
  cases.push({ name: 'skin', input: { pts }, output: { z0: S.z0, z1: S.z1, at: pts.map(([z, p]) => { const o = S.at(z, p, {}); return [o.x, o.y, o.z]; }), params: pts.filter((_, i) => i % 7 === 0).map(([z]) => S.params(z)) } });
}

// ---- animation: a fixed sequence of calls, each after a draw of the LOD probe from a camera `cam` metres out
const probe = g.getObjectByName('lodProbe');
const draw = d => probe.onBeforeRender(null, null, { matrixWorld: new THREE.Matrix4().makeTranslation(0, 0, d) });
const V = (x, y, z) => new THREE.Vector3(x, y, z);
const seq = [
  { S: { nr: 1, tx: 0.1, ty: -0.05, coll: 0.5, run: true, n1: 0.9 }, dt: 0.016, time: 0.37, inside: false, cam: 30 },
  { S: { nr: 1, tx: -0.08, ty: 0.12, coll: 0.7, run: true, n1: 1.0, firing: true, aim: [-1, -0.3, -0.2] }, dt: 0.05, time: 1.02, inside: false, cam: 60 },
  { S: { nr: 0.6, ped: 0.5, cone: 0.08, rockets: 9, light: true, cargoDoor: 0, aim: [-0.6, 0.5, 0.6] }, dt: 0.1, time: 1.55, inside: true, cam: 150 },
  { S: { nr: 0.9, rotorHp: 0, tailLost: true, n1: 0.5, rockets: 3 }, dt: 0.033, time: 2.04, inside: false, cam: 220 },
  { S: { nr: 0.2, cargoDoor: 0.3, aim: [1, 0, 0], light: true }, dt: 0, time: 2.5, inside: false, cam: 300 },
  { S: { nr: 0.3, firing: true, tx: 0.2, ty: 0.2, coll: 1, tailLost: true, rockets: 0 }, dt: 0.5, time: 2.5123, inside: false, cam: 10 },
  { S: { nr: 1, tx: 0.01, run: true, firing: true, aim: [-0.2, -0.9, -0.5] }, dt: 0.016, time: 7.064, inside: false, cam: 70 },
  { S: {}, dt: 0.016, time: 8.0, inside: false, cam: 400 },
];
for (const [k, s] of seq.entries()) {
  const S = { ...s.S }; if (S.aim) S.aim = V(...S.aim);
  draw(s.cam);
  built.animate(S, s.dt, s.time, s.inside);
  const objs = walk(g, false);
  const dyn = matList.map((_, i) => i);   // every material's colour and opacity
  const byIdx = [...mats.entries()].sort((a, b) => a[1] - b[1]).map(e => e[0]);
  cases.push({ name: `anim-${k}`, input: s, output: {
    objects: objs, materials: dyn.map(i => ({ color: byIdx[i].color ? [byIdx[i].color.r, byIdx[i].color.g, byIdx[i].color.b] : null, opacity: byIdx[i].opacity })),
    lodU: [...lodIds.entries()].sort((a, b) => a[1] - b[1]).map(([u]) => [u.value.x, u.value.y]),
  } });
}
// materials and textures last: the animation can bring in materials the build did not draw with (beacons, lights)
cases.push({ name: 'materials', input: {}, output: { materials: matList, textures: texInfo } });

report(writeGolden('models/hueyhifi.json', { module: 'hueyhifi.js buildHueyHiFi', cases }));
