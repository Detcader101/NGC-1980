// Shared by the model exporters (tools/golden/models/*.mjs): what a golden records about a material, a geometry and a
// whole built model (a THREE.Object3D tree). Rust side: native/crates/ngc-models-air/tests/common/mod.rs.
//
// matDigest(m, texName): the parameters a material ended up with (three class, name, colours in the working space,
// PBR values, flags, the textures by name, MeshPhysicalMaterial's extras, RenderKit's unit-detail uniforms) and the
// shader patches chained onto it (read off customProgramCacheKey and, for the Huey's LOD dissolve / Fresnel, off a
// dry run of onBeforeCompile on a stub shader).
// geoDigest(g): like tools/golden/geo/_support/digest.mjs, but hashes only (plus the first few values) to keep a
// whole model's golden small; FULL=1 in the environment adds every buffer in base64 (for local debugging only).
// modelDigest(root): one row per object in traverse order.
import { sha256, leBytes } from '../../lib.mjs';

const FULL_ENV = process.env.FULL === '1';
const HEAD = 12;
const b64 = typed => Buffer.from(leBytes(typed)).toString('base64');

export function geoDigest(g, full = FULL_ENV) {
  const FULL = full;
  const out = { type: g.type };
  if (g.index) {
    const u = Uint32Array.from(g.index.array);
    out.index = { type: g.index.array.constructor.name, count: g.index.count, sha: sha256(leBytes(u)), head: Array.from(u.subarray(0, HEAD)) };
    if (FULL) out.index.b64 = b64(u);
  } else out.index = null;
  out.attributes = Object.keys(g.attributes).map(k => {
    const a = g.attributes[k];
    const d = { name: k, itemSize: a.itemSize, normalized: a.normalized, type: a.array.constructor.name, count: a.count, sha: sha256(leBytes(a.array)), head: Array.from(a.array.subarray(0, HEAD)) };
    if (FULL) d.b64 = b64(a.array);
    return d;
  });
  out.groups = g.groups.map(x => [x.start, x.count, x.materialIndex]);
  out.drawRange = [g.drawRange.start, Number.isFinite(g.drawRange.count) ? g.drawRange.count : -1];
  return out;
}

const SIDES = ['front', 'back', 'double'];
const BLENDS = ['none', 'normal', 'additive', 'subtractive', 'multiply', 'custom'];
const rgb = c => [c.r, c.g, c.b];

// the shader patches: the tail of customProgramCacheKey ('|rkud2', '|hylod', '|hyfres'), or a world material's own key
export function patchTokens(m) {
  let key = '';
  try { key = m.customProgramCacheKey(); } catch (e) { key = ''; }
  if (/^rkworldD?$/.test(key)) return [key];
  const toks = [], re = /\|(rkud\d|hylod|hyfres|rkwd\d:\d+)$/;
  for (let mm; (mm = key.match(re));) { toks.unshift(mm[1]); key = key.slice(0, -mm[0].length); }
  return toks;
}

// a dry run of onBeforeCompile on a stub shader with every chunk the game's patches look for: what the patches put
// into the uniforms and the fragment shader (the Huey reads its LOD band and its Fresnel sky colour off this)
export function dryRun(m) {
  const sh = {
    uniforms: {},
    vertexShader: '#include <begin_vertex>\n#include <color_vertex>',
    fragmentShader: ['clipping_planes_fragment', 'color_fragment', 'roughnessmap_fragment', 'metalnessmap_fragment', 'normal_fragment_maps', 'opaque_fragment', 'dithering_fragment'].map(c => `#include <${c}>`).join('\n'),
  };
  m.onBeforeCompile(sh, null);
  return sh;
}

export function matDigest(m, texName = t => (t ? t.name || '?' : null)) {
  const o = {
    type: m.type, name: m.name, color: m.color ? rgb(m.color) : null,
    opacity: m.opacity, transparent: m.transparent, side: SIDES[m.side], vertexColors: m.vertexColors,
    depthWrite: m.depthWrite, depthTest: m.depthTest, colorWrite: m.colorWrite, blending: BLENDS[m.blending],
    visible: m.visible, fog: m.fog, toneMapped: m.toneMapped, alphaTest: m.alphaTest,
    polygonOffset: m.polygonOffset ? [m.polygonOffsetFactor, m.polygonOffsetUnits] : null,
    map: texName(m.map), alphaMap: texName(m.alphaMap),
  };
  if ('wireframe' in m) o.wireframe = m.wireframe;
  if ('flatShading' in m) o.flatShading = m.flatShading;
  if ('emissive' in m) { o.emissive = rgb(m.emissive); o.emissiveIntensity = m.emissiveIntensity; }
  if ('roughness' in m) {
    Object.assign(o, { roughness: m.roughness, metalness: m.metalness, envMapIntensity: m.envMapIntensity, envMap: m.envMap ? 'rk-fallback-env' : null,
      bumpMap: texName(m.bumpMap), bumpScale: m.bumpScale, roughnessMap: texName(m.roughnessMap) });
  }
  if ('shininess' in m) { o.shininess = m.shininess; o.specular = rgb(m.specular); }
  if (m.isMeshPhysicalMaterial) o.physical = { ior: m.ior, transmission: m.transmission, thickness: m.thickness, attenuationColor: rgb(m.attenuationColor), attenuationDistance: Number.isFinite(m.attenuationDistance) ? m.attenuationDistance : -1 };
  const rk = m.userData && m.userData.renderkit;
  if (rk && rk.key === 'unitdetail') {
    const u = rk.uniforms;
    o.detail = { scale: u.rkScale.value, dust: u.rkDust.value, wear: u.rkWear.value, wetness: u.rkWet.value, camouflage: u.rkCamo.value, panel: u.rkPanel.value, streak: u.rkStreak.value,
      dustColor: rgb(u.rkDustColor.value), bareColor: rgb(u.rkBareColor.value), camoColor: rgb(u.rkCamoColor.value), streakColor: rgb(u.rkStreakColor.value) };
  }
  o.patches = patchTokens(m);
  return o;
}
