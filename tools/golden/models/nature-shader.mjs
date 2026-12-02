#!/usr/bin/env node
// Golden for the shaders of game/js/renderkit/nature.js and outcrops.js: A TRANSCRIPTION CHECKED AGAINST ITSELF.
// The GLSL in natureMaterial / depthMaterial / createClutter's grass patch / rockMaterial is not run here (no GPU):
// the functions below are a JS transcription of it written by hand, line for line, with GLSL's built-ins as the GLSL
// spec defines them (mix(x, y, a) = x * (1 - a) + y * a, smoothstep, fract, clamp, length, normalize, column-major
// mat3). They are evaluated on seeded inputs; the Rust test (native/crates/ngc-models-world/tests/natureshader.rs)
// evaluates native/crates/ngc-models-world/src/natureshader.rs on the same inputs at Tol::DEFAULT. What this proves:
// the Rust functions say what the GLSL says (as read twice, once per language); not what a GPU computes (f32).
// Also: NATURE_TERRAIN_GLSL's text (the terrain's shader, carried verbatim) and its SHA-256.
//
//   node tools/golden/models/nature-shader.mjs
import { game, useThree, writeGolden, report, sampler, sha256 } from '../lib.mjs';
useThree();
const N = await game('renderkit/nature.js');

// ---- GLSL built-ins
const fract = x => x - Math.floor(x);
const clamp = (x, a, b) => Math.min(Math.max(x, a), b);
const smoothstep = (e0, e1, x) => { const t = clamp((x - e0) / (e1 - e0), 0, 1); return t * t * (3 - 2 * t); };
const mix = (x, y, a) => x * (1 - a) + y * a;
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const length = a => Math.sqrt(dot(a, a));
const normalize = a => { const l = length(a); return [a[0] / l, a[1] / l, a[2] / l]; };
const mat3 = (...v) => [[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]];   // columns
const mulMV = (M, v) => [0, 1, 2].map(r => M[0][r] * v[0] + M[1][r] * v[1] + M[2][r] * v[2]);
const mulMM = (A, B) => B.map(col => mulMV(A, col));

// ---- nature: vertex (VERT_HEAD natRot; patchVertex's begin_vertex)
function natRot(r) {   // float c=cos(r.x), s=sin(r.x); mat3 Y=mat3(c,0.,-s, 0.,1.,0., s,0.,c); ... return (mat3(1.)+sin(a)*K+(1.-cos(a))*(K*K))*Y;
  const c = Math.cos(r[0]), s = Math.sin(r[0]), Y = mat3(c, 0, -s, 0, 1, 0, s, 0, c);
  const t = [r[1], 0, r[2]], a = length(t); if (a < 1e-4) return Y;
  const k = [t[0] / a, t[1] / a, t[2] / a], K = mat3(0, k[2], -k[1], -k[2], 0, k[0], k[1], -k[0], 0), KK = mulMM(K, K);
  const sa = Math.sin(a), ca = 1 - Math.cos(a), I = mat3(1, 0, 0, 0, 1, 0, 0, 0, 1);
  const M = I.map((col, ci) => col.map((v, ri) => v + sa * K[ci][ri] + ca * KK[ci][ri]));
  return mulMM(M, Y);
}
function clutterShrink(aP, seed, uClutR, eye) {   // { float rk=fract(aR.w*7.31), Ri=uClutR*(.38+.62*(1.-rk)); natS*=1.-smoothstep(Ri*.72,Ri,length(aP.xyz-cameraPosition)); }
  const rk = fract(seed * 7.31), Ri = uClutR * (0.38 + 0.62 * (1 - rk));
  return 1 - smoothstep(Ri * 0.72, Ri, length([aP[0] - eye[0], aP[1] - eye[1], aP[2] - eye[2]]));
}
function natWind(position, h, ph, aLeaf, uWind) {
  const sw = Math.sin(uWind * 1.13 + ph) * 0.6 + Math.sin(uWind * 2.31 + ph * 1.7) * 0.25 + Math.sin(uWind * 0.37 + ph * 0.3) * 0.4;
  const k = sw * 0.012 * h * h / (1 + 0.04 * h * h), q = Math.sin(uWind * 0.97 + ph * 1.3);
  // vec2(.8,.6)*(k) + vec2(.6,-.8)*q*.004*h*h/(1.+.04*h*h)
  const wd = [0.8 * k + 0.6 * q * 0.004 * h * h / (1 + 0.04 * h * h), 0.6 * k + -0.8 * q * 0.004 * h * h / (1 + 0.04 * h * h)];
  // wd+=aLeaf*.035*vec2(sin(uWind*5.1+dot(position,vec3(3.1,2.3,1.7))+ph),cos(uWind*4.3+dot(position,vec3(1.9,2.9,3.7))+ph))*min(h,3.);
  const f0 = Math.sin(uWind * 5.1 + dot(position, [3.1, 2.3, 1.7]) + ph), f1 = Math.cos(uWind * 4.3 + dot(position, [1.9, 2.9, 3.7]) + ph), hm = Math.min(h, 3);
  wd[0] += aLeaf * 0.035 * f0 * hm; wd[1] += aLeaf * 0.035 * f1 * hm;
  return wd;
}
function natVertex({ position, aP, aR, aSway, aLeaf }, clutter, uClutR, uWind, eye) {
  const R = natRot(aR); let natS = aP[3];
  if (clutter) natS *= clutterShrink(aP, aR[3], uClutR, eye);
  const p = mulMV(R, [position[0] * natS, position[1] * natS, position[2] * natS]), t = [p[0] + aP[0], p[1] + aP[1], p[2] + aP[2]];
  const h = aSway * natS, ph = aP[0] * 0.131 + aP[2] * 0.173 + aR[3] * 6.283;   // dot(aP.xz,vec2(.131,.173))+aR.w*6.283
  const wd = natWind(position, h, ph, aLeaf, uWind); t[0] += wd[0]; t[2] += wd[1];
  return t;
}
const natColor = (color, aC, gain) => [0, 1, 2].map(i => color[i] * aC[i] * gain);   // vColor.rgb*=aC*uNatGain
// { vec3 g=pow(rtGrassMean(aP.xz,aP.y),vec3(2.2)); vColor.rgb*=g*aC*uNatGain*(.78+.44*fract(aR.w*13.7)); }
const grassColor = (color, gm, aC, gain, seed) => { const b = 0.78 + 0.44 * fract(seed * 13.7); return [0, 1, 2].map(i => color[i] * (Math.pow(gm[i], 2.2) * aC[i] * gain * b)); };

// ---- nature: fragment
const natDoor = f => fract(52.9829189 * fract(Math.floor(f[0]) * 0.06711056 + Math.floor(f[1]) * 0.00583715));
const lodW = (d, L) => [1 - smoothstep(L[0], L[1], d), 1 - smoothstep(L[2], L[3], d)];
function doorKeeps(kind, d, f, L) {
  const [wD, wN] = lodW(d, L), door = natDoor(f);
  return kind === 'detail' ? !(door >= wD) : kind === 'mid' ? !(door < wD || door >= wN) : kind === 'far' ? !(door < wN) : true;
}
function cardAlpha(ltA, ts, fwLa) {   // float la=min(1.,lt.a*(1.+.3*max(0.,log2(max(ts.x,ts.y))))), aw=max(fwidth(la),.03); la=clamp((la-.5)/aw+.5,0.,1.); if(la<.3) discard;
  let la = Math.min(1, ltA * (1 + 0.3 * Math.max(0, Math.log2(ts))));
  const aw = Math.max(fwLa, 0.03); la = clamp((la - 0.5) / aw + 0.5, 0, 1);
  return la < 0.3 ? null : la;
}
function leafMottle(p, card) {   // vec3 q=vNW*1.9; float m=sin(q.x+sin(q.y*1.3+q.z*.7)*1.7)*sin(q.z*1.1+sin(q.x*.9-q.y)*1.5)*.5+.5; *=mix(.8+.4*m,.9+.2*m,vCard)
  const q = [p[0] * 1.9, p[1] * 1.9, p[2] * 1.9];
  const m = Math.sin(q[0] + Math.sin(q[1] * 1.3 + q[2] * 0.7) * 1.7) * Math.sin(q[2] * 1.1 + Math.sin(q[0] * 0.9 - q[1]) * 1.5) * 0.5 + 0.5;
  return mix(0.8 + 0.4 * m, 0.9 + 0.2 * m, card);
}
function leafLight(world, eye, nn, card, sun, sunCol, diffuse) {
  const V = normalize([world[0] - eye[0], world[1] - eye[1], world[2] - eye[2]]);
  const back = Math.pow(Math.max(dot(V, sun), 0), 5), wrap = Math.max(0, -dot(normalize(nn), sun)) * 0.12;
  const sv = Math.max(dot(V, sun), 0), cb = card * (Math.pow(sv, 3) * 0.55 + Math.pow(sv, 12) * 0.5), tint = [1.05, 1.2, 0.55];
  return [0, 1, 2].map(i => diffuse[i] * sunCol[i] * (back * 0.45 * (1 - card) + wrap + cb * tint[i]));
}

// ---- outcrops
const ocVertex = (position, aP, aR) => { const p = mulMV(natRot(aR), [position[0] * aP[3], position[1] * aP[3], position[2] * aP[3]]); return [p[0] + aP[0], p[1] + aP[1], p[2] + aP[2]]; };
function ocDoorKeeps(near, d, size, f, L) {   // wN=1.-smoothstep(uOcLod.x-uOcLod.y,uOcLod.x+uOcLod.y,d), Rz=min(uOcLod.z,70.+vOS*55.), wR=1.-smoothstep(Rz*.8,Rz,d)
  const wN = 1 - smoothstep(L[0] - L[1], L[0] + L[1], d), Rz = Math.min(L[2], 70 + size * 55), wR = 1 - smoothstep(Rz * 0.8, Rz, d), dr = natDoor(f);
  return near ? !(dr >= wN || dr >= wR) : !(dr < wN || dr >= wR);
}
const ocTexScale = (L, size) => 1 / (L > 6.5 ? 7 : 9) * mix(1.6, 1, clamp(size / 4, 0, 1));
const ocTriWeights = n => { const N2 = normalize(n), b = N2.map(v => Math.pow(Math.abs(v), 4)), s = b[0] + b[1] + b[2]; return b.map(v => v / s); };
function ocColour(a, ao, tint, ayA, ny) {
  const top = smoothstep(0.55, 0.85, ny) * smoothstep(0.4, 0.6, ayA), moss = [0.2, 0.3, 0.12];
  return [0, 1, 2].map(i => { const c = mix(a[i] * tint[i], moss[i] * (0.8 + 0.4 * ayA), top * 0.6); return Math.pow(c * 1.6 * (0.8 + 0.2 * ao) * (0.85 + 0.15 * smoothstep(-0.6, 0.4, ny)), 2.2); });
}
function ocNormal(n, b) { const wn = normalize(n), d = dot(b, wn), t = [b[0] - wn[0] * d, b[1] - wn[1] * d, b[2] - wn[2] * d]; return normalize([wn[0] + t[0] * 1.6, wn[1] + t[1] * 1.6, wn[2] + t[2] * 1.6]); }
// ocBump=vec3(0.,bx.y-.5,bx.x-.5)*bw.x+vec3(by.x-.5,0.,by.y-.5)*bw.y+vec3(bz.x-.5,bz.y-.5,0.)*bw.z
const ocBump = (bx, by, bz, w) => [(by[0] - 0.5) * w[1] + (bz[0] - 0.5) * w[2], (bx[1] - 0.5) * w[0] + (bz[1] - 0.5) * w[2], (bx[0] - 0.5) * w[0] + (by[1] - 0.5) * w[1]];

// ---- cases on seeded inputs
const r = sampler(4711), R = (a, b) => r.range(a, b), v3 = (a, b) => [R(a, b), R(a, b), R(a, b)];
const LOD = N.createNatureShared('high').uniforms.uNatLod.value.toArray();
const cases = [];
const rot = [], vert = [], col = [], frag = [], oc = [];
for (let i = 0; i < 200; i++) {
  const aR = [R(0, 6.283), i % 7 === 0 ? 0 : R(-0.5, 0.5), i % 7 === 0 ? 0 : R(-0.5, 0.5), R(0, 1)];
  rot.push({ aR, m: natRot(aR) });
  const vin = { position: v3(-2, 5), aP: [R(-500, 500), R(0, 100), R(-500, 500), R(0.3, 2)], aR, aSway: R(0, 5), aLeaf: i % 3 ? 1 : 0 };
  const clutter = i % 4 === 0, uClutR = [38, 70, 105][i % 3], uWind = R(0, 3000), eye = [vin.aP[0] + R(-120, 120), vin.aP[1] + R(-5, 40), vin.aP[2] + R(-120, 120)];
  const ph = R(0, 10);
  vert.push({ vin, clutter, uClutR, uWind, eye, ph, out: natVertex(vin, clutter, uClutR, uWind, eye), shrink: clutterShrink(vin.aP, aR[3], uClutR, eye), wind: natWind(vin.position, vin.aSway, ph, vin.aLeaf, uWind) });
  const color = v3(0, 1.5), aC = v3(0.5, 1.5), gm = v3(0.2, 0.8), gain = [1.4, 1.5, 1.9][i % 3], seed = R(0, 1);
  col.push({ color, aC, gm, gain, seed, nat: natColor(color, aC, gain), grass: grassColor(color, gm, aC, gain, seed) });
  const f = [R(0, 3840), R(0, 2160)], d = R(0, 800), kind = ['detail', 'mid', 'far', 'clutter'][i % 4], ltA = R(0, 1), ts = R(0.2, 64), fw = R(0, 0.3), card = i % 2;
  const world = v3(-300, 300), sun = normalize(v3(-1, 1)), nn = v3(-1, 1), diffuse = v3(0, 1), sunCol = [1, 0.94, 0.82];
  frag.push({ f, d, kind, ltA, ts, fw, card, world, eye, sun, nn, diffuse, sunCol, door: natDoor(f), w: lodW(d, LOD), keeps: doorKeeps(kind, d, f, LOD), alpha: cardAlpha(ltA, ts, fw), mottle: leafMottle(world, card), light: leafLight(world, eye, nn, card, sun, sunCol, diffuse) });
  const near = i % 2 === 0, L = [[50, 15, 170, 0], [90, 15, 320, 0], [130, 15, 460, 0]][i % 3], size = R(0.5, 6), n = v3(-1, 1), a = v3(0, 1), tint = v3(0.7, 1.1), ao = R(0, 1), ayA = R(0, 1), layer = i % 2 ? 6 : 7;
  const bx = [R(0, 1), R(0, 1)], by = [R(0, 1), R(0, 1)], bz = [R(0, 1), R(0, 1)], w = ocTriWeights(n);
  oc.push({ near, L, size, n, a, tint, ao, ayA, layer, bx, by, bz, d: R(0, 500), f, position: vin.position, aP: vin.aP, aR,
    vertex: ocVertex(vin.position, vin.aP, aR), w, scale: ocTexScale(layer, size), colour: ocColour(a, ao, tint, ayA, n[1]), bump: ocBump(bx, by, bz, w), normal: ocNormal(n, ocBump(bx, by, bz, w)) });
  oc[oc.length - 1].keeps = ocDoorKeeps(near, oc[oc.length - 1].d, size, f, L);
}
cases.push({ name: 'natRot', input: {}, output: rot });
cases.push({ name: 'vertex', input: {}, output: vert });
cases.push({ name: 'color', input: {}, output: col });
cases.push({ name: 'fragment', input: { lod: LOD }, output: frag });
cases.push({ name: 'outcrop', input: {}, output: oc });
cases.push({ name: 'terrainGlsl', input: {}, output: { sha: sha256(Buffer.from(N.NATURE_TERRAIN_GLSL, 'utf8')), length: N.NATURE_TERRAIN_GLSL.length } });
report(writeGolden('models/nature-shader.json', { module: 'renderkit/nature.js', cases }));
