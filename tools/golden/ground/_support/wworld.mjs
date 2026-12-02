// The stub WORLD of the wheeled goldens (wheeledenv.mjs, wheeledplay.mjs) on the ground host's stub world 'interior'
// (groundworld.mjs): a straight road along z = 50 (tarmac, a lane stretch, a dirt stretch, a stretch with no surface,
// a bridge 30 m up), a town square disc, buildings and posts, two other vehicles, shipNear. The Rust tests build the
// same (native/crates/ngc-ground/tests/common/wworld.rs).
import { terrainH } from './groundworld.mjs';

export const BRIDGE_Y = 30;
export const roadAt = (x, z) => {
  if (x * x + (z + 100) * (z + 100) < 36) return { surface: 'tarmac', type: 'square', bridge: false, y: terrainH(x, z), road: -1, s: 0, heading: 0, dist: 0, hw: 6 };
  if (Math.abs(z - 50) < 4 && x > -500 && x < 500) {
    const br = x > 200 && x < 260;
    return { surface: x > 300 ? 'dirt' : x < -300 ? undefined : 'tarmac', type: x > 300 ? 'dirt' : x < -100 ? 'lane' : 'tarmac', bridge: br, y: br ? BRIDGE_Y : terrainH(x, z), road: x < -300 ? 5 : 3, s: x + 600, heading: 0, dist: Math.abs(z - 50), hw: 4 };
  }
  return null;
};
export const roadById = id => ({ id });
export const roadPoint = (R, s, lat, out) => { out.x = s - 600; out.z = 50 + lat; out.dx = 1; out.dz = 0; return out; };
const T = terrainH;
export const BOXES = [
  { x: 80, z: 20, yaw: 0.5, hl: 5, hw: 4, y0: T(80, 20) - 0.6, y1: T(80, 20) + 8, id: 'house' },
  { x: -40, z: -60, yaw: 0, hl: 3, hw: 3, y0: T(-40, -60) - 0.6, y1: T(-40, -60) + 4 },
];
export const CIRCLES = [
  { x: 20, z: -20, r: 0.3, y0: T(20, -20) - 0.6, y1: T(20, -20) + 12, id: 'lamp' },
  { x: 22, z: -24, r: 2.25, y0: T(22, -24) - 0.6, y1: T(22, -24) + 12 },
];
export const OTHERS = [{ x: 10, z: 30, yaw: 0.3, hl: 2, hw: 0.9, y0: T(10, 30), y1: T(10, 30) + 2, def: { id: 21 } }, { x: 14, z: 33, yaw: 1.3, hl: 3, hw: 1.2, y0: T(14, 33), y1: T(14, 33) + 3, def: { id: 22 } }];
export const near = (a, x, z, r) => a.filter(b => Math.abs(b.x - x) < r + 16 && Math.abs(b.z - z) < r + 16);
/** The WORLD object wheeledenv.js's createWorldEnv takes (`war`: the stub world's, for shipNear). */
export const worldOf = war => ({
  roadAt, roadById, roadPoint,
  buildingsNear: (x, z, r) => ({ boxes: near(BOXES, x, z, r), circles: near(CIRCLES, x, z, r) }),
  vehiclesNear: (V, x, z, r) => OTHERS.filter(b => b.def.id !== V.self && Math.abs(b.x - x) < r + 8 && Math.abs(b.z - z) < r + 8),
  shipNear: (x, z, r) => war.units.some(u => u.dims && Math.abs(u.p.x - x) < r && Math.abs(u.p.z - z) < r),
});
