// mapworker.js - (ngc/look-terrain) bakes the map's world tiles off the main thread: heights from the same functions the
// ground uses outside the control zone (world.js wildH, with the air base's flattening), and the wild settlements whose
// centres fall in the tile. Inside the zone it returns NaN (the map draws the zone from its own 11 m image and the fog of
// war), so this worker never bakes the zone grid.
//   in:  { key, x0, z0, size (m), n (samples a side), sett (bool) }
//   out: { key, h: Float32Array (n+2)^2 (row-major z, one sample of border all round for seamless shading), S: [[x, z, R, size], ...] }
import { wildH, AIRBASE, BOUND } from '../world.js';
import { settlementOf, CELL } from '../world/net.js';
onmessage = ({ data: q }) => {
  const { key, x0, z0, size, n } = q, c = size / n, m = n + 2, h = new Float32Array(m * m);
  for (let j = 0; j < m; j++) for (let i = 0; i < m; i++) {
    const x = x0 + (i - 0.5) * c, z = z0 + (j - 0.5) * c;
    h[j * m + i] = Math.max(Math.abs(x), Math.abs(z)) < BOUND ? NaN : AIRBASE.H(x, z, wildH(x, z));
  }
  const S = [];
  if (q.sett) {
    for (let cj = Math.floor(z0 / CELL); cj <= Math.floor((z0 + size) / CELL); cj++) for (let ci = Math.floor(x0 / CELL); ci <= Math.floor((x0 + size) / CELL); ci++) {
      const s = settlementOf(ci, cj); if (s && s.x >= x0 && s.x < x0 + size && s.z >= z0 && s.z < z0 + size) S.push([s.x, s.z, s.R, s.size]);
    }
  }
  /** @type {any} */ (self).postMessage({ key, h, S }, [h.buffer]);
};
