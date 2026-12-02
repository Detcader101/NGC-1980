// (ngc/look-sams) The TALON's round (the seized Pantsir-S1's 57E6-class missile, bible: "Pantsir-S1 (seized)"): a
// two-stage hit-to-kill dart - a fat solid booster that burns about a second and drops off, then a slim unpowered dart
// with canards and tail fins that coasts on to the target. Public headline figures only (Pantsir-S1 57E6: about 3.2 m
// long, booster 0.17 m, dart 0.09 m; Wikimedia Commons photos of the round, see reference/sams/SOURCES.md). Real metres,
// -z forward, origin at the round's middle. The flight visual (samfx.js 'talon') drops `booster` at staging and keeps a
// faint tracer on the dart (game readability: the real dart is unpowered).
import * as THREE from 'three';
import { paint, box, cyl, prism, group, bake } from './kit.js';

const P = { body: paint(0x6b7258, 0.4, { mud: 0.1 }), boost: paint(0x5d6650, 0.5, { mud: 0.1 }), dark: paint(0x2a2c2a, 0.3, { mud: 0, chip: 0 }), iff: paint(0x7ff6ff, 0.1, { mud: 0, chip: 0 }) };
export const TALON_RND = { L: 3.2, DART_L: 1.85, DART_D: 0.09, BOOST_L: 1.35, BOOST_D: 0.17 };

export function buildTalonRound() {
  const T = TALON_RND, g = new THREE.Group(), dart = group(g), bst = group(g); dart.userData.part = true; bst.userData.part = true;
  const z0 = -T.L / 2, zd = z0 + T.DART_L, r = T.DART_D / 2, rb = T.BOOST_D / 2;
  cyl(dart, P.dark, r, 0.004, 0.32, 0, 0, z0 + 0.16, 'z', 8);                     // nose
  cyl(dart, P.body, r, r, T.DART_L - 0.32, 0, 0, (z0 + 0.32 + zd) / 2, 'z', 8);
  const fins = (p, m, span, root, tip, zLE, rr, roll) => { for (let k = 0; k < 4; k++) { const f = group(p); f.rotation.z = roll + k * Math.PI / 2; prism(f, m, [[zLE, rr], [zLE + root * 0.3, span / 2], [zLE + root * 0.3 + tip, span / 2], [zLE + root, rr]], 0.012); } };
  fins(dart, P.body, 0.2, 0.12, 0.05, z0 + 0.4, r, 0);                              // canards
  fins(dart, P.body, 0.26, 0.22, 0.1, zd - 0.26, r, Math.PI / 4);                   // tail fins
  cyl(bst, P.boost, r, rb, 0.12, 0, 0, zd + 0.06, 'z', 10);                         // the coupling cone
  cyl(bst, P.boost, rb, rb, T.BOOST_L - 0.12, 0, 0, zd + 0.12 + (T.BOOST_L - 0.12) / 2, 'z', 10);
  fins(bst, P.boost, 0.42, 0.34, 0.16, z0 + T.L - 0.38, rb, Math.PI / 4);
  cyl(bst, P.dark, rb * 0.7, rb * 0.85, 0.06, 0, 0, z0 + T.L + 0.02, 'z', 8);
  box(bst, P.iff, 0.01, 0.03, 0.4, rb + 0.004, 0, zd + 0.6);                        // RUNAWAY IFF strip
  bake(g, { seed: 57, mudH: 0.01 });
  return { group: g, booster: bst, dart };
}
