// damagecore.js - the part every component damage model shares (ngc/look-damage). Pure JS, runs in node.
// A unit's model is a data table of components, each with a health 0..1, an exposure weight (how likely a random hit
// lands on it) and hit zones on the model (capsules in the model frame: x right, y up, -z forward, metres):
//   { id, name, w, zones: [{ a: [x, y, z], b: [x, y, z], r }], src: 'where the behaviour comes from' }
// The unit's own module turns health into effects on its sim (mods) and its crew station (cautions / lamps).
//   const C = createComponents(TABLE, rng)
//   C.hp[id]                       health 0..1
//   C.hit(amount, part?)           part: an id, a model-frame point [x, y, z] (nearest zone), or nothing (by weight)
//                                  -> the id hit. Damage = amount x (0.7..1.3).
//   C.burst(dir, power, n)         fragments from an air burst / a near miss: dir = model-frame unit vector from the
//                                  vehicle toward the burst; parts facing it are hit more. -> [ids]
//   C.zoneOf(point)                the component whose zone is nearest a model-frame point
//   C.reset(), C.repair(k, floor)  k: add to every part; floor: raise every part to at least this
//   C.damaged(), C.worst()
export function createComponents(TABLE, rng = Math.random) {
  const W = TABLE.reduce((s, p) => s + p.w, 0);
  const segD = (p, z) => {   // distance from p to the capsule's axis minus its radius
    const [ax, ay, az] = z.a, [bx, by, bz] = z.b || z.a, dx = bx - ax, dy = by - ay, dz = bz - az, L = dx * dx + dy * dy + dz * dz;
    let t = L > 0 ? ((p[0] - ax) * dx + (p[1] - ay) * dy + (p[2] - az) * dz) / L : 0; t = Math.max(0, Math.min(1, t));
    return Math.hypot(p[0] - ax - dx * t, p[1] - ay - dy * t, p[2] - az - dz * t) - (z.r || 0);
  };
  const centre = z => { const b = z.b || z.a; return [(z.a[0] + b[0]) / 2, (z.a[1] + b[1]) / 2, (z.a[2] + b[2]) / 2]; };
  const C = {
    TABLE, hp: /** @type {Record<string, number>} */ ({}), last: null,
    reset() { for (const p of TABLE) C.hp[p.id] = 1; },
    pick() { let r = rng() * W; for (const p of TABLE) { r -= p.w; if (r <= 0) return p.id; } return TABLE[TABLE.length - 1].id; },
    zoneOf(pt) {
      let best = null, bd = Infinity;
      for (const p of TABLE) for (const z of p.zones || []) { const d = segD(pt, z); if (d < bd) { bd = d; best = p.id; } }
      return best || C.pick();
    },
    hit(amount, part) {
      const id = Array.isArray(part) ? C.zoneOf(part) : (part && part in C.hp) ? part : C.pick();
      C.hp[id] = Math.max(0, C.hp[id] - amount * (0.7 + rng() * 0.6)); C.last = id;
      return id;
    },
    burst(dir, power = 1, n = 5) {
      const out = [], ws = TABLE.map(p => {
        const zs = p.zones || []; let f = 0.35;
        for (const z of zs) { const c = centre(z), l = Math.hypot(...c) || 1; f = Math.max(f, 0.35 + Math.max(0, (c[0] * dir[0] + c[1] * dir[1] + c[2] * dir[2]) / l)); }
        return p.w * f;
      }), S = ws.reduce((a, b) => a + b, 0);
      for (let i = 0; i < n; i++) { let r = rng() * S, id = TABLE[0].id; for (let j = 0; j < TABLE.length; j++) { r -= ws[j]; if (r <= 0) { id = TABLE[j].id; break; } } out.push(C.hit(power * (0.5 + rng() * 0.6), id)); }
      return out;
    },
    damaged() { return TABLE.some(p => C.hp[p.id] < 0.98); },
    worst() { let w = null; for (const p of TABLE) if (!w || C.hp[p.id] < C.hp[w]) w = p.id; return w; },
    repair(k = 1, floor = 0) { for (const p of TABLE) C.hp[p.id] = Math.min(1, Math.max(floor, C.hp[p.id] + k)); },
  };
  C.reset();
  return C;
}
// a seeded generator for benches (mulberry32)
export const seeded = (a = 12345) => () => { a |= 0; a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
