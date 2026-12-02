// storesgeo.js - the Hornet's 1980 stores, drawn from public-domain references (docs/ngc1980/reference/stores/SOURCES.md):
// - AIM-9L Sidewinder: USAF / NAVAIR fact sheets (length 9 ft 5 in = 2.87 m, diameter 5 in = 0.127 m, wing span 2 ft 3/4 in
//   = 0.63 m); planform stations (canard and wing chords, the canard's span, the rollerons) measured on the US Navy's
//   1975 side photograph of the AIM-9L ("Cutaway of the AIM-9L", Commons, PD) at 3.28 mm/px on the missile's length.
// - Mk 82 500 lb low-drag general purpose bomb: the body's profile traced column by column from the USAF fact-sheet
//   side view ("Mk-82 profile view picture", Commons, PD), scaled on the 10.75 in body diameter (3.17 mm/px; the traced
//   body comes out 1.68 m = the fact sheet's 5 ft 6.2 in); the conical fin assembly (to the 87.4 in overall length,
//   15 in fin span) is INFERRED: the picture shows a later, shorter fin.
// Frames: x right, y up, the store's axis along z, nose toward -z. The AIM-9's origin is its mid-length (the tip rail
// station), the Mk 82's the mid-point of its two suspension lugs (14 in apart; the pylon's station).
// Each builder returns [[geometry, key]...]; key names the paint: 'body', 'gcs', 'dome', 'yellow', 'brown', 'fin', 'metal'.
import * as THREE from 'three';

const lathe = (prof, z0, seg = 16) => new THREE.LatheGeometry(prof.map(([z, r]) => new THREE.Vector2(Math.max(r, 1e-4), z - z0)), seg).rotateX(Math.PI / 2);
// a thin fin from a planform [[z, r]...] (z along the axis, r out from it), t thick, at angle phi round the axis (0 = up)
function fin(plan, t, phi, z0) {
  const sh = new THREE.Shape(plan.map(([z, r]) => new THREE.Vector2(z - z0, r)));
  return new THREE.ExtrudeGeometry(sh, { depth: t, bevelEnabled: false }).translate(0, 0, -t / 2).rotateY(-Math.PI / 2).rotateZ(phi);
}
const X4 = [1, 3, 5, 7].map(k => k * Math.PI / 4);   // cruciform in X, as hung

export const AIM9L = { L: 2.87, R: 0.0635, SPAN: 0.63, CANARD_SPAN: 0.53 };
export function aim9lParts() {
  const z0 = AIM9L.L / 2, R = AIM9L.R, out = [];
  const band = (a, b, key) => out.push([lathe([[a, R + 0.0008], [b, R + 0.0008]], z0, 16), key]);
  out.push([lathe([[0, 0], [0.012, 0.03], [0.03, 0.047], [0.055, 0.057], [0.08, 0.061]], z0, 16), 'dome']);       // IR dome
  out.push([lathe([[0.08, 0.061], [0.1, R], [0.72, R]], z0, 16), 'gcs']);                                          // guidance and control section
  out.push([lathe([[0.72, R], [2.84, R], [2.87, 0.05], [2.87, 0.0]], z0, 16), 'body']);                              // warhead, fuze, motor
  band(0.76, 0.81, 'yellow'); band(1.07, 1.12, 'brown');                                                             // live warhead / rocket motor bands
  const tipC = AIM9L.CANARD_SPAN / 2;
  for (const phi of X4) {
    out.push([fin([[0.262, R - 0.005], [0.33, 0.095], [0.49, tipC], [0.495, tipC - 0.01], [0.495, R - 0.005]], 0.006, phi, z0), 'gcs']);   // double-delta canard
    out.push([fin([[2.23, R - 0.005], [2.41, 0.315], [2.70, 0.315], [2.77, 0.30], [2.80, R - 0.005]], 0.007, phi, z0), 'fin']);           // wing
    const rol = new THREE.CylinderGeometry(0.042, 0.042, 0.012, 14).rotateZ(Math.PI / 2).translate(0, 0.29, 2.74 - z0).rotateZ(phi);       // rolleron
    out.push([rol, 'metal']);
  }
  out.push([new THREE.BoxGeometry(0.03, 0.03, 0.9).translate(0, R + 0.012, 1.4 - z0), 'metal']);   // launcher hangers and the umbilical fairing on the back
  return out;
}

// Mk 82 body profile: [fact-sheet image column px, half-height px] from nose fuze to the fin's base (traced)
const MK82_TRACE = [[8, 0], [12, 4.5], [18, 9], [24, 16.5], [36, 22], [48, 24.5], [60, 27], [72, 29], [84, 31], [96, 33], [108, 34.5], [120, 36], [132, 37.5], [144, 38.5],
  [156, 39.5], [168, 40.5], [180, 41.5], [192, 42], [216, 43], [252, 43], [288, 42.5], [312, 42.5], [336, 42], [348, 41.5], [372, 41], [384, 40], [396, 39.5], [408, 38.5],
  [420, 37.5], [432, 37], [444, 35.5], [456, 34.5], [468, 33], [480, 32], [492, 30.5], [504, 28], [516, 27], [528, 25.5], [540, 23.5]];
const MKS = 0.273 / 86;   // m per px: the 10.75 in body over its 86 px
export const MK82 = { L: 2.21, R: 0.1365, LUGS: [0.64, 0.996], FIN_SPAN: 0.38 };
export function mk82Parts() {
  const prof = MK82_TRACE.map(([x, h]) => [(x - 8) * MKS, h * MKS]), zEnd = prof[prof.length - 1][0], rEnd = prof[prof.length - 1][1];
  const z0 = (MK82.LUGS[0] + MK82.LUGS[1]) / 2, out = [];
  out.push([lathe(prof.slice(0, 3), z0, 12), 'metal']);                         // nose fuze
  out.push([lathe(prof.slice(2), z0, 18), 'body']);
  out.push([lathe([[zEnd, rEnd], [MK82.L - 0.01, 0.048], [MK82.L, 0.0]], z0, 14), 'fin']);   // conical fin body (INFERRED length)
  for (const phi of X4) out.push([fin([[1.8, 0.06], [1.95, MK82.FIN_SPAN / 2], [2.2, MK82.FIN_SPAN / 2], [2.2, 0.045]], 0.006, phi, z0), 'fin']);
  const R = MK82.R;
  const rAt = z => { for (let i = 1; i < prof.length; i++) if (prof[i][0] >= z) { const [za, ra] = prof[i - 1], [zb, rb] = prof[i]; return ra + (rb - ra) * (z - za) / (zb - za); } return rEnd; };
  for (const [a, b] of [[0.3, 0.36], [1.42, 1.48]]) out.push([lathe([a, a + 0.015, a + 0.03, a + 0.045, b].map(z => [z, rAt(z) + 0.0015]), z0, 18), 'yellow']);   // 1980 USN: yellow bands fore and aft (live HE)
  for (const z of MK82.LUGS) out.push([new THREE.BoxGeometry(0.03, 0.05, 0.05).translate(0, R + 0.02, z - z0), 'metal']);   // suspension lugs
  return out;
}
