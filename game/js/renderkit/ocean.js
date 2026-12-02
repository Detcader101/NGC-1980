// RENDERKIT sea (ngc/look-sea-2, from the ngc/look-sea checkpoint): the ocean's small waves, its sky, sun and foam.
// Compiled only with RK.on('sea') (needs 'world'; the sky reflection with clouds also needs 'sky'). ?rk=0 keeps the
// classic sea; ?rksea=low|high picks the tier (XR presents 'low' automatically, like the atmosphere); ?rksea=off leaves
// the area out for an A/B against the kit water.
//
// Why: the old fragment ripple was three fixed sines (main.js a1/a2/a3), a regular "fish scale" lattice that read from
// the Huey at 100 m+, and the sky the sea reflected was a two-colour gradient with no clouds.
//
// What it does (all in the terrain shader's sea branch, display values like the rest of that shader):
// - Waves: one generated, tileable 256 x 256 RGBA8 wave tile (seaWaveTexture): a sum of ~190 wind-driven waves with
//   integer wave numbers (so it tiles exactly), a k^-1.5 amplitude spectrum and cos^2 spreading round the wind, giving
//   R/G the slope, B the height and A the crest curvature (minus the Laplacian: where foam forms). The shader reads it at
//   four scales (229 / 61 / 16.7 / 4.4 m tiles: incommensurate), each rotated off the wind by a different angle and
//   drifting at its own phase speed, so nothing repeats or slides as one sheet; a 2.4 km gust field varies the chop.
//   The live swell (seasurface.js, per vertex: the waves the ships ride) stays underneath, untouched.
// - Footprint: per octave the shader knows how many texels a pixel covers (fwidth). Mipmaps average the slope away;
//   the slope variance that is lost goes into the roughness of the sun's highlight instead (Cox-Munk / LEAN idea), so far
//   water does not alias: its glints widen into a glitter path and its colour converges to the far sea (rkFarSeaCol).
// - Light: Schlick Fresnel against the depth-sky sky along the reflected ray (rkSkyBase), with the cumulus coverage met
//   at the cloud base along that ray (rkCov: one texture fetch) and hazed by the distance to it; the sun as a Beckmann
//   lobe whose width is the unresolved slope; light through the thin crests (subsurface green-blue on the sun side and
//   when the eye looks towards the sun); foam with structure from the crest channel; wind streaks at sea state 5-7.
// - Slopes per sea state: Cox & Munk (1954) mean-square slope 0.003 + 0.00512 U for the Beaufort wind of the state.
// Cost: high 4 + 1 texture fetches per sea pixel (+1 for the cloud), low 2 + 1 (+1). No extra passes, no vertex work.
import * as THREE from 'three';
import { HAZE } from './atmosphere.js';   // the far sea's colour and slope (rkFarSeaC)

export const SEA_TIERS = Object.freeze({ low: 2, high: 4 });
export function seaQuality() {
  let q = null; try { q = new URLSearchParams(location.search).get('rksea'); } catch (e) {}
  q = (q || '').toLowerCase();
  return q === 'off' || q === '0' ? 'off' : SEA_TIERS[q] ? q : null;   // null: high on the desktop, low in XR
}
// Beaufort wind (m/s) at the middle of each WMO sea state 0..7 (seasurface.js table)
const WIND = [0, 1.5, 3.4, 5.4, 7.0, 9.3, 12.3, 15.5];
// share of the small-wave slope variance per octave (229, 61, 16.7, 4.4 m tiles); what is left is below the finest octave
const SHARE = [0.26, 0.3, 0.24, 0.12], MICRO = 0.08;
// the swell in the vertex shader already carries the long waves; this is the slope of the chop on top
export const OCEAN = Object.freeze({ tiles: [229.0, 61.3, 16.7, 4.37], angles: [0.0, 0.53, -0.41, 0.97], gust: 2400 });

/** The wave tile. Exact tiling: every wave has whole numbers of cycles across the tile. */
export function seaWaveTexture(N = 256) {
  let s = 1980; const rnd = () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
  const gauss = () => Math.sqrt(-2 * Math.log(1 - rnd())) * Math.cos(6.283185 * rnd());
  const K = 48, tc = [], ts = [];
  for (let k = -K; k <= K; k++) { const c = new Float32Array(N), sn = new Float32Array(N); for (let i = 0; i < N; i++) { c[i] = Math.cos(2 * Math.PI * k * i / N); sn[i] = Math.sin(2 * Math.PI * k * i / N); } tc.push(c); ts.push(sn); }
  const waves = [], seen = new Set();
  for (let n = 0; waves.length < 190 && n < 5000; n++) {
    const k = 2.5 * Math.pow(46 / 2.5, rnd());                               // log-uniform 2.5..46 cycles per tile
    let th = gauss() * 0.55; if (rnd() < 0.18) th = (rnd() - 0.5) * Math.PI * 1.6;   // cos^2-ish round the wind (+x), a few cross seas
    const kx = Math.round(k * Math.cos(th)), ky = Math.round(k * Math.sin(th)), km = Math.hypot(kx, ky);
    if (km < 2 || Math.abs(kx) > K || Math.abs(ky) > K || seen.has(kx + ',' + ky) || seen.has(-kx + ',' + -ky)) continue;
    seen.add(kx + ',' + ky);
    waves.push({ kx, ky, a: Math.pow(km, -1.5) * (0.6 + 0.8 * rnd()), ph: rnd() * 6.283185 });
  }
  const H = new Float32Array(N * N), SX = new Float32Array(N * N), SY = new Float32Array(N * N), LP = new Float32Array(N * N);
  const rowC = new Float32Array(N), rowS = new Float32Array(N);
  for (const w of waves) {
    const cx = tc[w.kx + K], sx = ts[w.kx + K], tw = 2 * Math.PI, k2 = (w.kx * w.kx + w.ky * w.ky) * tw * tw;
    for (let j = 0; j < N; j++) { const p = 2 * Math.PI * w.ky * j / N + w.ph; rowC[j] = Math.cos(p); rowS[j] = Math.sin(p); }
    for (let j = 0; j < N; j++) {
      const cy = rowC[j], sy = rowS[j], o = j * N;
      for (let i = 0; i < N; i++) {
        const c = cx[i] * cy - sx[i] * sy, sn = sx[i] * cy + cx[i] * sy;   // cos / sin of the phase
        H[o + i] += w.a * c; SX[o + i] -= w.a * tw * w.kx * sn; SY[o + i] -= w.a * tw * w.ky * sn; LP[o + i] -= w.a * k2 * c;
      }
    }
  }
  const rms = a => { let q = 0; for (let i = 0; i < a.length; i++) q += a[i] * a[i]; return Math.sqrt(q / a.length); };
  const sS = Math.sqrt((rms(SX) ** 2 + rms(SY) ** 2) / 2), sH = rms(H), sL = rms(LP);
  const d = new Uint8Array(N * N * 4), q = (v, sd) => Math.max(0, Math.min(255, Math.round((v / (3 * sd) * 0.5 + 0.5) * 255)));
  for (let i = 0; i < N * N; i++) { d[i * 4] = q(SX[i], sS); d[i * 4 + 1] = q(SY[i], sS); d[i * 4 + 2] = q(H[i], sH); d[i * 4 + 3] = q(-LP[i], sL); }
  const t = new THREE.DataTexture(d, N, N, THREE.RGBAFormat);
  t.wrapS = t.wrapT = THREE.RepeatWrapping; t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.generateMipmaps = true;
  t.anisotropy = 8; t.colorSpace = THREE.NoColorSpace; t.name = 'RenderKit/sea-waves'; t.needsUpdate = true;
  return t;
}

/** Uniforms for the terrain material (shared objects; update() writes them once a frame). */
export function createOceanUniforms() {
  return {
    rkSeaT: { value: seaWaveTexture() },
    rkSeaS: { value: new THREE.Vector4(0.07, 0.08, 0.07, 0.05) },   // world slope sd per octave (per axis)
    rkSeaQ: { value: new THREE.Vector4(4, 1, 0.003, 0) },             // x: octaves, y: cloud reflection on, z: micro slope variance, w: -
  };
}
/** Once a frame: the sea state (0..7, fractional while it changes) and the tier. */
export function updateOcean(U, ss, xr, forced) {
  const i = Math.max(0, Math.min(6, Math.floor(ss))), f = Math.max(0, Math.min(1, ss - i)), w = WIND[i] + (WIND[i + 1] - WIND[i]) * f;
  const ms = (0.003 + 0.00512 * w) / 2;   // Cox-Munk mean-square slope, per axis
  const S = U.rkSeaS.value; S.set(...SHARE.map(k => Math.sqrt(ms * k)));
  const tier = forced || (xr ? 'low' : 'high');
  U.rkSeaQ.value.set(SEA_TIERS[tier], 1, ms * MICRO, 0);
  // the far sea (atmosphere.js rkFarSeaC) gets the same model: the deep water's colour as the near shader computes it for
  // this sea state (SEA_FS_WATER's deep body greyed by the state), and the whole slope variance (nothing resolved)
  const k = Math.min(1, ss / 7) * 0.4;
  HAZE.sea[0] = 0.02 + (0.1 - 0.02) * k; HAZE.sea[1] = 0.13 + (0.2 - 0.13) * k; HAZE.sea[2] = 0.36 + (0.27 - 0.36) * k;
  HAZE.sea[3] = ms * (2 + MICRO);
  return tier;
}

// ------------------------------------------------------------------------------------------------------------- GLSL
// Needs (terrain shader): uTime, uSeaD (wind / wave direction), and for the clouds RK_SKY's rkSkyBase / rkCov / rkOD.
export const RK_OCEAN_GLSL = /* glsl */`
uniform sampler2D rkSeaT; uniform vec4 rkSeaS, rkSeaQ;
#define RS_SUN 12.   // the sun's irradiance against the sky's, display (the post's shoulder and bloom take the peaks)
// out: s (world slope x / z of the small waves), var (slope variance the pixel cannot show: roughness), h (height,
// sd units), cr (crest curvature, sd units: > 0 on crests)
void rkOcean(vec2 p, float t, vec2 wd, float fp, out vec2 s, out float var, out float h, out float cr){
  s=vec2(0.); var=rkSeaQ.z; h=0.; cr=0.;
  float gust=.7+.6*texture2D(rkSeaT,p/${OCEAN.gust.toFixed(1)}+vec2(t*.0021,t*.0013)).b;   // cat's paws: rougher and calmer patches
  vec2 sw=vec2(-wd.y,wd.x);
  ${OCEAN.tiles.map((L, i) => `
  if(rkSeaQ.x>${i}.5){
    float ca=${Math.cos(OCEAN.angles[i]).toFixed(5)}, sa=${Math.sin(OCEAN.angles[i]).toFixed(5)};
    vec2 d=wd*ca+sw*sa, e=vec2(-d.y,d.x);
    vec2 u=vec2(dot(p,d),dot(p,e))/${L.toFixed(2)}-vec2(t*${(1.25 * Math.sqrt(L / 9) / L).toFixed(5)},0.)+vec2(${(0.137 * i).toFixed(3)},${(0.311 * i).toFixed(3)});
    vec4 n=texture2D(rkSeaT,u);
    float sd=rkSeaS[${i}]*gust, lost=smoothstep(.6,5.,fp*${(256 / L).toFixed(4)});
    vec2 sl=(n.rg*2.-1.)*3.*sd;
    s+=d*sl.x+e*sl.y; var+=sd*sd*lost*2.;
    h+=(n.b*2.-1.)*3.*${[0.55, 0.3, 0.12, 0.03][i]}*(1.-lost); cr+=(n.a*2.-1.)*3.*${[0.15, 0.35, 0.35, 0.15][i]}*(1.-lost);
  } else var+=rkSeaS[${i}]*rkSeaS[${i}]*2.;`).join('')}
}
// the sky along a reflected ray from p: the clear sky, the clouds where the ray meets the cloud base (hazed), display
vec3 rkSeaSky(vec3 R, vec3 p, vec3 hor){
  vec3 r=vec3(R.x,max(R.y,.002),R.z);
  #ifdef RK_SKY
  vec3 sky=rkSkyBase(r,hor);
  return rkSeaQ.y>.5?rkCloudRefl(sky,r,p):sky;   // (atmosphere.js: the cloud base met along r, hazed)
  #else
  return rkSkyRay(r);
  #endif
}
`;
