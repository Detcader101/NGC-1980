// LCM-8 ("Mike 8") landing craft for the truck delivery (ngc/wheeledgame: it brings an M35A2 ashore when the motor pool
// is asked for one). ngc/look-armor: ONE model of the craft for both delivery systems: this is now an adapter over the
// armour delivery's LCM-8 (units/armor/lcm8.js: LCM-8 Mod 1, its constants, deck and ramp), keeping this file's API.
// Local frame (both): x right, y up (0 = waterline), -z forward (the ramp), metres.
// API: buildLCM8Mesh() -> { group, ramp (pivot: rotation.x 0 = up, -1.32 = down), WELL: { y, z } (well deck), BOW_Z, L, W,
//      mike (the armour model's api: animate({ ramp }), coxswain, flag ...) }
import { buildLCM8Mesh as buildMike, LCM8 } from '../armor/lcm8.js';

export function buildLCM8Mesh(opts = {}) {
  const M = buildMike(opts), W = LCM8.WELL, R = LCM8.RAMP;
  // the truck delivery lowers the ramp with ramp.rotation.x = -1.32 * k (k: 0 up .. 1 down); map k onto the armour
  // model's ramp angle (from horizontal: R.up raised .. R.down resting on the beach)
  let k = 0;
  const rotation = {};
  Object.defineProperty(rotation, 'x', { get: () => -1.32 * k, set: v => { k = Math.min(1, Math.max(0, -v / 1.32)); M.animate({ ramp: R.up + (R.down - R.up) * k }); } });
  return { group: M.group, ramp: { rotation }, WELL: { y: W.y, z: (W.z0 + W.z1) / 2 }, BOW_Z: LCM8.BOW, L: LCM8.L, W: LCM8.B, mike: M };
}
