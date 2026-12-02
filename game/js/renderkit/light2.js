// RENDERKIT light2 (ngc/look-light-2, LOOK-PLAN workstream 2): cloud shadows on everything, sky light that follows the
// atmosphere, interiors lit by their own lights. Gated by RK.on('light2') (needs 'light': the cascade shadow term is
// where the cloud shade goes; 'sky' supplies the cloud field and the zenith; without it the sky light still follows the
// sun and the weather and there is no cloud shade). With ?rk=0 nothing here runs.
//
// 1. Cloud shadows on built-in materials (units, buildings, trees, people, ships, the deck): the atmosphere's cloud
//    coverage is sampled along the sun from the fragment's world position (one texture fetch) inside the two-cascade
//    shadow term of light.js, with the terrain's mapping (1 in sun, 0.12 under a cumulus: main.js RENDERKIT light+sky
//    line), so a Huey under a cloud goes into shadow with the ground. World position is cameraPosition + the view-space
//    position through the transposed view rotation (per eye in XR). The uniforms are shared typed arrays + the cloud
//    texture added to every lit ShaderLib entry (Three's cloneUniforms shares typed arrays by reference, and texture
//    clones share one GL texture through their Source), so one write a frame reaches every material with no registry.
// 2. Sky light: the HemisphereLight's sky colour is the atmosphere's zenith / horizon mix (bluer and dimmer on a clear
//    day, flat grey and brighter under the storm's overcast), its ground colour a one-bounce of the sunlit ground under
//    the camera (grass / soil, rock, snow, or the sea), and the sun dims under the overcast. The terrain shader gets the
//    same balance as two tints on its own ambient and sun terms (rkL2S / rkL2G / rkL2), so ground and objects agree.
// 3. Interiors: oriented boxes (the built rooms of interiors.js, the carrier's hangar deck and island) inside which the
//    sky's ambient and the environment map are cut to a fraction and the room's own lamp light (a flat, top-weighted
//    irradiance) is added. The sun still comes through doors and windows by the shadow maps. At most RK_IN_MAX boxes a
//    frame, the nearest to the camera. Cockpits keep the sun through the glass (not boxed); gauges are Basic materials.
import * as THREE from 'three';
import { BALANCE } from './light.js';
import { HAZE } from './atmosphere.js';

export const RK_IN_MAX = 6;   // interior boxes a frame (GLSL loop bound)

// Shared uniform storage (display / linear as noted). One copy per page; every lit program reads these arrays.
const U = {
  rkCsA: new Float32Array([0.4, 0.8, 0.24, 0]),   // sun direction xyz, cloud coverage
  rkCsB: new Float32Array([0, 0, 1 / 11000, 1837]),   // cloud offset x / z (m), 1 / cloud scale, sample height (base + thickness / 4)
  rkCsC: new Float32Array([0, 0, 0, 0]),   // cloud shade strength (0 = off), -, interior box count, -
  rkIn: new Float32Array(RK_IN_MAX * 12),   // per box: [cx, cy, cz, cos yaw] [hu, hy, hv, sin yaw] [lamp r, g, b, ambient kept]
};
const blank = new THREE.DataTexture(new Uint8Array([0, 0, 0, 255]), 1, 1); blank.needsUpdate = true;

// GLSL added to lights_pars_begin (every lit material), used from the patched lights_fragment_begin / lights_fragment_maps.
export const LIGHT2_GLSL = /* glsl */`
// RENDERKIT light2 (renderkit/light2.js): cloud shade for the sun term, interior volumes for the ambient
uniform sampler2D rkCsT; uniform vec4 rkCsA, rkCsB, rkCsC; uniform vec4 rkIn[ ${RK_IN_MAX * 3} ];
float rkCloudSun( vec3 p ) {   // 1 in sun, .12 under a cumulus (the terrain's mapping of atmosphere.js rkCloudShade)
	if ( rkCsC.x <= 0.0 ) return 1.0;
	vec2 q = p.xz + rkCsA.xz * ( rkCsB.w - p.y ) / max( rkCsA.y, 0.2 );
	float n = texture2D( rkCsT, ( q + rkCsB.xy ) * rkCsB.z ).r;
	float cov = smoothstep( 1.0 - rkCsA.w, 1.3 - rkCsA.w, n );
	return 1.0 - rkCsC.x * smoothstep( 0.05, 0.55, cov );
}
void rkInterior( vec3 p, vec3 n, inout float amb, inout vec3 lamp ) {   // amb: the sky ambient kept (1 outside); lamp: the room's own light
	for ( int i = 0; i < ${RK_IN_MAX}; i ++ ) {
		if ( float( i ) >= rkCsC.z ) break;
		vec4 A = rkIn[ i * 3 ], B = rkIn[ i * 3 + 1 ], L = rkIn[ i * 3 + 2 ];
		vec3 d = p - A.xyz;
		float u = A.w * d.x - B.w * d.z, v = B.w * d.x + A.w * d.z;
		float m = max( abs( u ) - B.x, max( abs( d.y ) - B.y, abs( v ) - B.z ) );   // > 0 outside the box
		float k = 1.0 - smoothstep( -0.6, 0.15, m );
		amb *= mix( 1.0, L.w, k );
		lamp += L.rgb * k * ( 0.55 + 0.45 * n.y );
	}
}`;

let patched = false;
/** Patch Three's chunks once, after light.js patchChunks and before the first program compiles. */
export function patchChunks2() {
  if (patched) return; patched = true;
  const C = THREE.ShaderChunk;
  C.lights_pars_begin += '\n' + LIGHT2_GLSL;
  // world position + the interior factors at the top of the light loop
  const top = 'vec3 geometryNormal = normal;';
  const sun = 'directLight.color *= ( directLight.visible && receiveShadow ) ? rkCascadeShadow() : 1.0;';
  const hemi = 'irradiance += getHemisphereLightIrradiance( hemisphereLights[ i ], geometryNormal );';
  const src = C.lights_fragment_begin;
  if (!src.includes(top) || !src.includes(sun) || !src.includes(hemi)) { console.warn('RENDERKIT light2: lights_fragment_begin changed (or the light area is off); no cloud shade / interiors on built-ins'); return; }
  C.lights_fragment_begin = src
    .replace(top, `${top}\nvec3 rkWp = cameraPosition + ( vec4( - vViewPosition, 0.0 ) * viewMatrix ).xyz; float rkInAmb = 1.0; vec3 rkInLamp = vec3( 0.0 ); rkInterior( rkWp, geometryNormal, rkInAmb, rkInLamp );   // RENDERKIT light2`)
    .replace(sun, 'directLight.color *= ( directLight.visible && receiveShadow ) ? rkCascadeShadow() * rkCloudSun( rkWp ) : 1.0;   // RENDERKIT light2: the cloud over this point')
    .replace(hemi, 'irradiance += getHemisphereLightIrradiance( hemisphereLights[ i ], geometryNormal ) * rkInAmb + rkInLamp;   // RENDERKIT light2: interiors keep a fraction of the sky and add their own light');
  const ibl = 'iblIrradiance += getIBLIrradiance( geometryNormal );', rad = 'radiance += getIBLRadiance( geometryViewDir, geometryNormal, material.roughness );';
  C.lights_fragment_maps = C.lights_fragment_maps.replace(ibl, 'iblIrradiance += getIBLIrradiance( geometryNormal ) * rkInAmb;   // RENDERKIT light2').replace(rad, 'radiance += getIBLRadiance( geometryViewDir, geometryNormal, material.roughness ) * rkInAmb;   // RENDERKIT light2');
}

function addUniforms(cloudT) {
  const add = u => { if (!u.directionalLights) return; u.rkCsT = { value: cloudT || blank }; u.rkCsA = { value: U.rkCsA }; u.rkCsB = { value: U.rkCsB }; u.rkCsC = { value: U.rkCsC }; u.rkIn = { value: U.rkIn }; };
  add(THREE.UniformsLib.lights);
  for (const k in THREE.ShaderLib) add(THREE.ShaderLib[k].uniforms);
}

// Ground albedos for the bounce (linear), by the ground under the camera: a grass / soil mix, rock, snow, the sea.
const ALB = { grass: new THREE.Color(0.03, 0.075, 0.018), rock: new THREE.Color(0.11, 0.1, 0.085), snow: new THREE.Color(0.7, 0.72, 0.75), sea: new THREE.Color(0.012, 0.03, 0.045) };
const HOR = new THREE.Color(0xbfd9f2);   // main.js HORIZON (linear): the sky at the horizon

/**
 * createLight2({ sun, hemi, atmosphere, terrainUniforms, groundY })
 * - sun / hemi: the scene's lights (light.js has set the balance); atmosphere: createAtmosphere's object or null;
 * - terrainUniforms: receives rkL2S / rkL2G / rkL2 (display-space tints for the terrain shader, RK_LIGHT2);
 * - groundY(x, z): the ground under the camera for the bounce colour.
 * update(dt, camera, { xr, boxes }) once a frame before the world renders; boxes: interiorBoxes() output.
 * @param {{ sun: THREE.DirectionalLight, hemi: THREE.HemisphereLight, atmosphere?: any, terrainUniforms?: any, groundY?: (x: number, z: number) => number }} o
 */
export function createLight2({ sun, hemi, atmosphere = null, terrainUniforms = null, groundY = () => 0 }) {
  patchChunks2();
  addUniforms(atmosphere ? atmosphere.uniforms.rkCloudT.value : null);
  const T = { rkL2S: { value: new THREE.Vector3(1, 1, 1) }, rkL2G: { value: new THREE.Vector3(1, 1, 1) }, rkL2: { value: new THREE.Vector4(1, 1, 0, 0) } };
  if (terrainUniforms) Object.assign(terrainUniforms, T);
  // the clear-day reference the terrain's fixed ambient was tuned against: tints are relative to it
  const sky0 = new THREE.Color(), gnd0 = new THREE.Color(), skyT = new THREE.Color(), gndT = new THREE.Color(), zen = new THREE.Color(), sunC = new THREE.Color(), alb = new THREE.Color(), lit = new THREE.Color(), tmp = new THREE.Color();
  const _p = new THREE.Vector3(), _d = new THREE.Vector3();
  const lum = c => 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
  const grey = c => { const l = lum(c); return tmp.setRGB(l, l, l); };
  // the sky's hemisphere irradiance colour (linear) for the weather now: zenith / horizon mix, greyed by the overcast
  function skyColour(out, g) {
    if (atmosphere) atmosphere.zenith(zen); else zen.setHex(0x386bd9);
    out.copy(zen).lerp(HOR, 0.65).multiplyScalar(0.72 * (1 + 0.45 * g));
    return out.lerp(grey(out), 0.2 + 0.5 * g);   // (a fifth towards grey: the shadow side of a white hull reads cool, not cobalt)
  }
  skyColour(sky0, 0);
  const sunInt0 = sun.intensity, dir = new THREE.Vector3();
  gnd0.copy(ALB.grass).lerp(ALB.rock, 0.3);   // (the reference ground: temperate grass over soil, lit as below with g = 0, sun up)
  function bounce(out, g, cloud, gy, sy) {
    // albedo by the ground height: sea, grass / soil, rock above 170 m, snow above 440 m (the far-land palette's bands)
    if (gy < 0.5) alb.copy(ALB.sea); else { alb.copy(ALB.grass).lerp(ALB.rock, 0.3 + 0.7 * Math.min(1, Math.max(0, (gy - 170) / 130))); alb.lerp(ALB.snow, Math.min(1, Math.max(0, (gy - 440) / 80))); }
    // lit by the sun (its colour, elevation, the overcast, the cloud over the camera) and the sky; a third bounces up
    lit.copy(sunC).multiplyScalar(sunInt0 * (1 - 0.65 * g) * Math.max(0, sy) * cloud).add(skyT);
    out.copy(alb).multiply(lit).multiplyScalar(0.45);
    if (gy < 0.5) out.add(tmp.copy(skyT).multiplyScalar(0.12));   // the sea mirrors some sky
    return out;
  }
  const sky0Ref = sky0.clone();
  { sunC.copy(sun.color); dir.copy(sun.position).normalize(); skyT.copy(sky0); bounce(gnd0, 0, 1, 20, dir.y); }
  const gnd0Ref = gnd0.clone();
  const cur = { sky: hemi.color.clone(), gnd: hemi.groundColor.clone(), sunK: 1 };
  hemi.intensity = 1;   // intensities are in the colours now
  const stats = { boxes: 0, cloudAtCam: 1, grey: 0 };
  const api = {
    uniforms: U, terrain: T, stats, hemi, sun,
    shade: true,   // the cloud shade on built-ins (false for an A/B: tools/scenes/looklight2.mjs; the terrain's is rkCloudL.w)
    /** the cloud shade over a world point (JS twin of rkCloudSun, for tests and the bounce): 1 in sun, .12 under cumulus */
    cloudAt(x, y, z) {
      if (!atmosphere) return 1;
      const A = U.rkCsA, B = U.rkCsB, tex = atmosphere.uniforms.rkCloudT.value, img = tex.image, N = img.width, d = img.data;
      const qx = x + A[0] * (B[3] - y) / Math.max(A[1], 0.2), qz = z + A[2] * (B[3] - y) / Math.max(A[1], 0.2);
      let u = ((qx + B[0]) * B[2]) % 1, v = ((qz + B[1]) * B[2]) % 1; if (u < 0) u += 1; if (v < 0) v += 1;
      const i = Math.floor(u * N) % N, j = Math.floor(v * N) % N, n = d[(j * N + i) * 4] / 255;
      const e0 = 1 - A[3], t = Math.min(1, Math.max(0, (n - e0) / 0.3)), cov = t * t * (3 - 2 * t);
      const s = Math.min(1, Math.max(0, (cov - 0.05) / 0.5)), ss = s * s * (3 - 2 * s);
      return 1 - U.rkCsC[0] * ss;
    },
    update(dt, camera, { xr = false, boxes = null } = {}) {
      // cloud field: from the atmosphere's uniforms (HAZE.sun is the light's direction, set by atmosphere.update)
      if (atmosphere) {
        const c = atmosphere.uniforms.rkCloud.value, L = atmosphere.uniforms.rkCloudL.value;
        U.rkCsA[0] = HAZE.sun[0]; U.rkCsA[1] = HAZE.sun[1]; U.rkCsA[2] = HAZE.sun[2]; U.rkCsA[3] = c.x;
        U.rkCsB[0] = c.z; U.rkCsB[1] = c.w; U.rkCsB[2] = 1 / L.z; U.rkCsB[3] = L.x + L.y * 0.25;
        U.rkCsC[0] = api.shade && HAZE.haze[2] > 0.5 ? 0.88 : 0;   // (under water / in the cave the classic fog is on: no cloud field either; api.shade = false: an A/B)
      }
      const g = atmosphere ? atmosphere.grey : 0; stats.grey = g;
      // sky light + sun for the weather, the ground bounce under the camera
      camera.getWorldPosition(_p);
      const gy = groundY(_p.x, _p.z), cloud = api.cloudAt(_p.x, gy, _p.z); stats.cloudAtCam = cloud;
      sunC.copy(sun.color); dir.copy(sun.position).normalize();
      skyColour(skyT, g); bounce(gndT, g, cloud, gy, dir.y);
      const k = Math.min(1, dt * 2.5);
      cur.sky.lerp(skyT, k); cur.gnd.lerp(gndT, k); cur.sunK += ((1 - 0.65 * g) - cur.sunK) * k;
      hemi.color.copy(cur.sky); hemi.groundColor.copy(cur.gnd); sun.intensity = sunInt0 * cur.sunK;
      // the terrain: tints relative to the clear-day reference (display-space ratios of linear colours: the terrain's
      // ambient is a fixed display colour, so the ratio in sRGB keeps the clear day exactly as it was)
      _d.set(cur.sky.r / sky0Ref.r, cur.sky.g / sky0Ref.g, cur.sky.b / sky0Ref.b); T.rkL2S.value.set(Math.pow(_d.x, 1 / 2.2), Math.pow(_d.y, 1 / 2.2), Math.pow(_d.z, 1 / 2.2));
      _d.set(cur.gnd.r / gnd0Ref.r, cur.gnd.g / gnd0Ref.g, cur.gnd.b / gnd0Ref.b); T.rkL2G.value.set(Math.pow(_d.x, 1 / 2.2), Math.pow(_d.y, 1 / 2.2), Math.pow(_d.z, 1 / 2.2));
      T.rkL2.value.set(Math.pow(cur.sunK, 1 / 2.2), 1, 0, 0);
      // interior boxes: the nearest RK_IN_MAX (4 in XR) to the camera
      let n = 0;
      if (boxes && boxes.length) {
        const max = xr ? 4 : RK_IN_MAX;
        if (boxes.length > max) boxes.sort((a, b) => (Math.hypot(a.x - _p.x, a.z - _p.z) - a.hu - a.hv) - (Math.hypot(b.x - _p.x, b.z - _p.z) - b.hu - b.hv));
        for (const b of boxes) {
          if (n >= max) break;
          const o = n * 12, I = U.rkIn, c = Math.cos(b.yaw), s = Math.sin(b.yaw);
          I[o] = b.x; I[o + 1] = b.y; I[o + 2] = b.z; I[o + 3] = c; I[o + 4] = b.hu; I[o + 5] = b.hy; I[o + 6] = b.hv; I[o + 7] = s;
          I[o + 8] = b.lamp[0]; I[o + 9] = b.lamp[1]; I[o + 10] = b.lamp[2]; I[o + 11] = b.keep; n++;
        }
      }
      U.rkCsC[2] = n; stats.boxes = n;
    },
  };
  return api;
}

// Room light presets (linear irradiance added inside; keep = the fraction of the sky ambient / environment that stays)
export const ROOM_LIGHT = Object.freeze({
  house: { lamp: [0.30, 0.235, 0.145], keep: 0.26 },        // incandescent, 1980 domestic
  shop: { lamp: [0.30, 0.29, 0.24], keep: 0.28 },
  church: { lamp: [0.12, 0.10, 0.07], keep: 0.3 },
  barn: { lamp: [0.08, 0.075, 0.06], keep: 0.35 },
  barracks: { lamp: [0.34, 0.36, 0.33], keep: 0.3 },       // fluorescent tubes in the quonset
  hangar: { lamp: [0.24, 0.26, 0.25], keep: 0.18 },         // the hangar deck: deckhead fluorescents
  island: { lamp: [0.17, 0.18, 0.17], keep: 0.3 },          // island rooms: portholes and the bridge's windows keep more sky
});
const KIND = t => t === 'barracks' ? 'barracks' : t === 'church' ? 'church' : t === 'barn' || t === 'boatshed' || t === 'garage' ? 'barn' : t === 'petrol' || t === 'hall' ? 'shop' : 'house';
const _c = new THREE.Vector3();
/**
 * The interior volumes this frame: the rooms interiors.js has built (its oriented box per building) and the carrier's
 * hangar deck and island (ship frame, shipint.js HANGAR / the island frame of interiors.js insideIsland). Reused array.
 * @param {any} IN createInteriors' object (built: Map of { R, box }); @param {any} carrier war.carrier (mesh, yaw, interior)
 * @param {any[]} out
 */
export function interiorBoxes(IN, carrier, out = []) {
  out.length = 0;
  if (IN && IN.built) for (const B of IN.built.values()) {
    const it = B.R.it, b = B.box, L = ROOM_LIGHT[KIND(it.t)], c = Math.cos(it.yaw || 0), s = Math.sin(it.yaw || 0);
    const cu = (b[0] + b[1]) / 2, cv = (b[2] + b[3]) / 2, H = b[4];
    out.push({ x: it.x + c * cu + s * cv, y: it.y + H / 2, z: it.z - s * cu + c * cv, yaw: it.yaw || 0, hu: (b[1] - b[0]) / 2 - 0.15, hy: H / 2 + 0.3, hv: (b[3] - b[2]) / 2 - 0.15, lamp: L.lamp, keep: L.keep });
  }
  if (carrier && carrier.mesh && carrier.interior) {
    const m = carrier.mesh, yaw = carrier.yaw || 0;
    const ship = (lx, ly, lz, hu, hy, hv, L) => { _c.set(lx, ly, lz); m.localToWorld(_c); out.push({ x: _c.x, y: _c.y, z: _c.z, yaw, hu, hy, hv, lamp: L.lamp, keep: L.keep }); };
    ship(0, 5.85, 7.5, 11.9, 1.6, 42.5, ROOM_LIGHT.hangar);          // the hangar deck: x +-11.9, z -35..50, y 4.25..7.45 (shipint.js HANGAR)
    ship(10.65, 14.55, 6.15, 2.45, 6.55, 8.65, ROOM_LIGHT.island);   // the island's levels (tower frame 10.5, 8, 6: tx -2.3..2.6, tz -8.5..8.8, y 8..21.1)
  }
  return out;
}

export { BALANCE };
