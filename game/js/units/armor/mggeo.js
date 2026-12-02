// mggeo.js - the vehicle machine guns as geometry, one builder per gun, shared by every vehicle that carries it
// (ngc/look-armor, blueprint pass): the M2HB .50 (M113A2 cupola, M35A2 M36 ring mount), the M85 .50 (M60A3 M19 cupola)
// and the M240 7.62 coax (its muzzle and port: the gun itself is inside the M60A3 turret).
//
// Frame: the gun points along -z, x right, y up; the origin is the mount's pivot (the M2's trunnion block at the front
// of the receiver, the M85's cradle pivot). Metres.
// Sources (public domain):
//   M2HB: FM 23-65 (1991) table 1-1: length 65.13 in (1.654 m), barrel 45 in (1.143 m), 84 lb; TM 9-1005-213-10 (1968)
//         fig. 1-1 view B for the split: receiver with backplate and grips ~0.50 m, perforated barrel support ~0.24 m,
//         exposed barrel ~0.91 m (36 in of the 45 in barrel; the rest inside the receiver), the carrying handle just ahead
//         of the support.
//   M85:  TM 9-1005-231-10 (1984): length 54-1/2 in (1.384 m). MS52223(AT) sheet 1: the barrel reaches 1.16 m ahead of the
//         M19 cupola front (the receiver sits inside the cupola).
import * as THREE from 'three';

const cylZ = (r, len, z, r2 = r, x = 0, y = 0, seg = 10) => new THREE.CylinderGeometry(r2, r, len, seg).rotateX(Math.PI / 2).translate(x, y, z);   // r at -z
const box = (w, h, d, x = 0, y = 0, z = 0) => new THREE.BoxGeometry(w, h, d).translate(x, y, z);
const mesh = (geo, m, name) => { const o = new THREE.Mesh(geo, m); if (name) o.name = name; return o; };

export const M2HB = { LEN: 1.654, BARREL: 1.143, RECV_REAR: 0.31, MUZZLE: -1.344 };   // 0.31 + 1.344 = 1.654 m
// the M2HB: { group, muzzle: [x, y, z] }. mats: { metal, dark?, can? } (can: an ammunition box on the left, optional)
export function buildM2HB(mats, o = {}) {
  const g = new THREE.Group(); g.name = 'm2hb';
  const m = mats.metal, d = mats.dark || mats.metal;
  // receiver (backplate at +0.31), feed cover, rear sight leaf, charging handle (right), spade grips and butterfly trigger
  g.add(mesh(box(0.112, 0.17, 0.48, 0, 0.0, 0.05), m, 'receiver'));
  g.add(mesh(box(0.124, 0.03, 0.30, 0, 0.1, 0.1), d));
  g.add(mesh(box(0.03, 0.06, 0.03, 0, 0.13, 0.18), d));
  g.add(mesh(box(0.025, 0.05, 0.13, 0.07, 0.02, 0.17), d));
  g.add(mesh(box(0.13, 0.12, 0.03, 0, -0.01, 0.29), m));
  for (const s of [-1, 1]) g.add(mesh(box(0.028, 0.1, 0.05, s * 0.055, -0.01, 0.31), d));
  // trunnion block and the perforated barrel support (jacket), the heavy barrel with its carrying handle, the muzzle
  g.add(mesh(box(0.118, 0.16, 0.06, 0, -0.005, -0.2), m));
  g.add(mesh(cylZ(0.034, 0.24, -0.35, 0.034), m, 'barrelSupport'));
  for (let k = 0; k < 4; k++) g.add(mesh(cylZ(0.037, 0.018, -0.27 - k * 0.055), d));   // the jacket's cooling-hole rows read as bands
  g.add(mesh(cylZ(0.019, 0.88, -0.47 - 0.44, 0.0165), m, 'barrel'));
  g.add(mesh(box(0.03, 0.05, 0.02, 0, 0.045, -0.5), d)); g.add(mesh(box(0.016, 0.02, 0.1, 0, 0.075, -0.5), d));   // carrying handle
  g.add(mesh(cylZ(0.021, 0.04, M2HB.MUZZLE + 0.02), d));
  g.add(mesh(box(0.008, 0.03, 0.01, 0, 0.05, -0.46), d));   // front sight on the support
  if (mats.can) g.add(mesh(box(0.11, 0.19, 0.3, -0.13, -0.03, 0.02), mats.can, 'ammoCan'));   // the 100-round M2A1 can on its tray
  return { group: g, muzzle: [0, 0, M2HB.MUZZLE] };
}

export const M85 = { LEN: 1.384, MUZZLE: -1.25 };
// the M85 as seen from outside the M19 cupola: the front of the receiver in its armoured mantlet, the barrel and its
// flash suppressor (the rest of the gun is inside; the interior station draws the receiver). Origin: the cradle pivot,
// which sits at the cupola's front wall.
export function buildM85(mats) {
  const g = new THREE.Group(); g.name = 'm85';
  const m = mats.metal, d = mats.dark || mats.metal;
  g.add(mesh(box(0.15, 0.17, 0.5, 0, 0, 0.1), m, 'receiver'));                    // (inside the cupola: from +0.134 rear)
  g.add(mesh(cylZ(0.032, 0.2, -0.22), d));                                      // barrel trunnion / quick-change collar
  g.add(mesh(cylZ(0.02, M85.LEN - 0.48, -0.32 - (M85.LEN - 0.48) / 2, 0.018), m, 'barrel'));
  g.add(mesh(cylZ(0.026, 0.1, M85.MUZZLE + 0.05, 0.03), d));                    // flash suppressor
  return { group: g, muzzle: [0, 0, M85.MUZZLE] };
}

// the M240 coax's muzzle in its port on the M60A3 gun shield (the gun is inside)
export function buildCoaxPort(mats) {
  const g = new THREE.Group(); g.name = 'coaxPort';
  g.add(mesh(cylZ(0.03, 0.12, 0), mats.dark || mats.metal));
  g.add(mesh(cylZ(0.0125, 0.08, -0.08), mats.metal, 'barrel'));   // M240: 7.62 mm, the barrel's end just out of the port
  return { group: g, muzzle: [0, 0, -0.12] };
}
