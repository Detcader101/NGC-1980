// navaldamage.js - a game-level component damage model for boats and ships (ngc/look-damage): the LCM-8 landing craft
// and the war's ships (the player's carrier ALBATROSS, the enemy KRAKEN / LEVIATHAN / container ships). Pure JS
// (node: tools/navaldmgbench.mjs). Real damage control is far deeper than this; the model keeps the four things a
// captain feels (the brief's list), each from where it is on the hull:
//   - PROPULSION: one plant / shaft per engine room (the LCM-8's two Detroit 12V71s on two shafts; a ship's engine
//     rooms amidships-aft): speed falls with the plants lost (twin screws: one gone = ~60 % speed, INFERRED);
//   - STEERING: the steering gear / rudder aft: damaged = slow helm; wrecked = the rudder jams where it was (the ship
//     circles) - twin-screw boats can still steer on the engines, slowly (the LCM);
//   - FLOODING: hull compartments (forward, amidships, aft) holed below the waterline take water; the pumps (damage
//     control) fight it; water settles the hull (draft), lists it toward the holed side and trims it by the bow or
//     stern; more water than the reserve buoyancy and she sinks;
//   - FIRES: hits start them (fuel, ammunition, stores); they burn and spread damage until damage control puts them
//     out (each fire has a chance per second to be got under control, better with fewer fires; UNVERIFIED rates).
// Frame (ship convention, war.js / lcm8.js): x starboard, y up from the waterline, z aft (bow at -z).
//   const N = createShipDamage(spec, rng)    spec: { L, B, plants: [[x, z], ...], reserve (water fraction that sinks her),
//                                              pump (fraction / s), fireK, steerZ }
//   N.hit(amount, local[x, y, z] | null) -> the part      amount ~0.1 = a 20-40 mm hit on a small boat, scaled by size
//   N.update(dt) -> { speedK, steerK, jam, list, trim, settle, sunk, fires } (also on N.state)
const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
export const SHIP_SPECS = {
  lcm8: { L: 22.4, B: 6.4, plants: [[-1.2, 8.5], [1.2, 8.5]], reserve: 0.55, pump: 0.004, fireK: 0.5, steerZ: 10.8, draft: 1.5 },
  carrier: { L: 260, B: 38, plants: [[-6, 30], [6, 30], [-6, 60], [6, 60]], reserve: 0.6, pump: 0.003, fireK: 0.35, steerZ: 125, draft: 11 },
  ship: { L: 180, B: 25, plants: [[-4, 25], [4, 25]], reserve: 0.5, pump: 0.003, fireK: 0.3, steerZ: 85, draft: 8 },
};
export function createShipDamage(spec, rng = Math.random) {
  const S = spec, n = S.plants.length;
  const st = {
    plants: S.plants.map(() => 1), steering: 1, jamDir: 0,
    comp: [{ id: 'fwd', z0: -S.L / 2, z1: -S.L / 6, water: 0, hole: 0, side: 0 }, { id: 'mid', z0: -S.L / 6, z1: S.L / 6, water: 0, hole: 0, side: 0 }, { id: 'aft', z0: S.L / 6, z1: S.L / 2, water: 0, hole: 0, side: 0 }],
    fires: [], sunk: false, speedK: 1, steerK: 1, jam: 0, list: 0, trim: 0, settle: 0, events: [],
  };
  const N = {
    state: st, spec: S,
    hit(amount, at) {
      const p = at || [(rng() - 0.5) * S.B, rng() * 2 - 0.5, (rng() - 0.5) * S.L];
      const ev = st.events;
      // propulsion: the nearest plant within reach
      let bi = -1, bd = 1e9; S.plants.forEach(([x, z], i) => { const d = Math.hypot(p[0] - x, p[2] - z); if (d < bd) { bd = d; bi = i; } });
      const reach = Math.max(2.5, S.L * 0.06);
      let part = 'hull';
      if (bi >= 0 && bd < reach) { st.plants[bi] = Math.max(0, st.plants[bi] - amount * (1.2 + rng())); part = 'plant' + bi; if (st.plants[bi] <= 0) ev.push({ e: 'plantOut', i: bi }); }
      else if (Math.abs(p[2] - S.steerZ) < reach) { st.steering = Math.max(0, st.steering - amount * (1.2 + rng())); part = 'steering'; if (st.steering <= 0 && !st.jamDir) { st.jamDir = rng() < 0.5 ? -1 : 1; ev.push({ e: 'rudderJam', dir: st.jamDir }); } }
      // below the waterline (a heavy hit), or a heavy hit near it: a hole in that compartment
      if ((p[1] < 0.6 && amount >= 0.06) || rng() < amount * 0.5) {   // (small-calibre hits do not hole a hull: heavy ones do)
        const c = st.comp.find(c => p[2] >= c.z0 && p[2] <= c.z1) || st.comp[1];
        c.hole = Math.min(1, c.hole + amount * (0.6 + rng())); c.side += Math.sign(p[0] || 1) * amount; if (part === 'hull') part = 'hull-' + c.id;
        ev.push({ e: 'holed', comp: c.id });
      }
      // fire
      if (rng() < amount * 2.5 * S.fireK && st.fires.length < 6) { st.fires.push({ x: p[0], z: p[2], k: 0.3, t: 0 }); ev.push({ e: 'fire', at: [p[0], p[2]] }); }
      return part;
    },
    update(dt) {
      const out = st.events.slice(); st.events.length = 0;
      if (st.sunk) return out;
      // flooding: water in through the holes, the pumps out; the total against the reserve buoyancy
      let water = 0, wSide = 0, wTrim = 0;
      const pumps = S.pump * Math.max(0.3, st.plants.reduce((a, b) => a + b, 0) / n);   // the pumps on the ship's power
      for (const c of st.comp) {
        c.water = clamp(c.water + (c.hole * 0.02 - pumps) * dt, 0, 1);
        water += c.water / 3; wSide += c.water * Math.sign(c.side || 0) / 3; wTrim += c.water * (c.id === 'fwd' ? -1 : c.id === 'aft' ? 1 : 0) / 3;
      }
      st.settle = water / S.reserve * S.draft * 0.6;           // m deeper
      st.list = clamp(wSide / S.reserve * 0.25, -0.35, 0.35);  // rad, toward the holed side
      st.trim = clamp(wTrim / S.reserve * 0.12, -0.15, 0.15);  // rad, by the bow (-) or stern (+)
      if (water >= S.reserve && !st.sunk) { st.sunk = true; out.push({ e: 'sinking' }); }
      // fires: grow, burn the plants near them, and damage control (each fire: better odds with fewer burning)
      for (let i = st.fires.length - 1; i >= 0; i--) {
        const f = st.fires[i]; f.t += dt; f.k = Math.min(1, f.k + 0.01 * dt);
        S.plants.forEach(([x, z], j) => { if (Math.hypot(f.x - x, f.z - z) < S.L * 0.08) st.plants[j] = Math.max(0, st.plants[j] - 0.004 * f.k * dt); });
        if (rng() < dt * 0.05 / st.fires.length) { st.fires.splice(i, 1); out.push({ e: 'fireOut' }); }
      }
      const live = st.plants.reduce((a, b) => a + (b > 0.05 ? (b > 0.5 ? 1 : 0.6) : 0), 0) / n;
      st.speedK = n === 1 ? live : live >= 1 ? 1 : live > 0 ? 0.35 + 0.5 * live : 0;   // twin screws: one gone ~60 %
      st.speedK *= 1 - clamp(water / S.reserve, 0, 1) * 0.5;                          // a heavy, flooded hull is slow
      st.steerK = st.steering > 0.5 ? 1 : st.steering > 0 ? 0.4 : n > 1 && live > 0.5 ? 0.25 : 0;   // twin screws steer on the engines
      st.jam = st.steering <= 0 ? st.jamDir : 0;
      return out;
    },
    damaged() { return st.plants.some(p => p < 1) || st.steering < 1 || st.comp.some(c => c.hole > 0 || c.water > 0) || st.fires.length > 0; },
    repair() { st.plants = st.plants.map(() => 1); st.steering = 1; st.jamDir = 0; for (const c of st.comp) { c.hole = 0; c.water = 0; c.side = 0; } st.fires = []; st.sunk = false; },
  };
  return N;
}
