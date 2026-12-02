// deckfit.mjs (ngc/look-carrier): how the ALBATROSS's flight-deck outline (albatross.js deckEdge, mirrored here: the
// gameplay core |x| < 14 from z -40 aft with the old bow taper, plus the angled deck's sponson) sits on the real 1970
// CV-41 plan at the game's scale (cv41plan.js). Plan-view IoU over the deck, per region, and the worst stations.
//   node blueprint/cv41/deckfit.mjs
import { CV41_PLAN, cv41Edge } from '../../../game/js/units/naval/cv41plan.js';
const A = 13.5 * Math.PI / 180, T = Math.tan(A);
const half = z => (z > 60 || z < -66) ? 0 : z >= -40 ? 14 : 4 + 10 * Math.sqrt(Math.max(0, (z + 66) / 26));
const game = z => { const h = half(z); if (!h) return null; let xp = -h; if (z >= -25 && z <= 22) xp = Math.min(xp, cv41Edge(z)[0]); return [xp, h]; };   // as albatross.js deckEdge
const ov = (a, b) => Math.max(0, Math.min(a[1], b[1]) - Math.max(a[0], b[0]));
const regions = { all: [-66, 59.5], bow: [-66, -25], waist: [-25, 15], aft: [15, 59.5] };
const out = {};
for (const [k, [z0, z1]] of Object.entries(regions)) {
  let I = 0, U = 0; const worst = [];
  for (let z = z0; z < z1; z += 0.5) { const g = game(z), r = cv41Edge(z); if (!g) continue; const i = ov(g, r), u = (g[1] - g[0]) + (r[1] - r[0]) - i; I += i; U += u; worst.push([Math.max(Math.abs(g[0] - r[0]), Math.abs(g[1] - r[1])), z, g.map(v => +v.toFixed(1)), r.map(v => +v.toFixed(1))]); }
  worst.sort((a, b) => b[0] - a[0]); out[k] = { iou: +(I / U).toFixed(3), worst: worst.slice(0, 3) };
}
// the port edge alone where the angled deck is (the part the blueprint drives): mean and max gap
{ let s = 0, m = 0, n = 0; for (let z = -19; z <= 12; z += 0.5) { const d = Math.abs(game(z)[0] - cv41Edge(z)[0]); s += d; m = Math.max(m, d); n++; } out.angledPortEdge = { meanGap: +(s / n).toFixed(2), maxGap: +m.toFixed(2), pctOfLength: +(100 * m / 126).toFixed(1) }; }
console.log(JSON.stringify(out, null, 1)); void CV41_PLAN;
