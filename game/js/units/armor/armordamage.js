// armordamage.js - the tracked vehicles' component damage, completed (ngc/look-damage). The M60A3 / M113A2 already had
// an armour model (armorballistics.js: plates, components hit behind a perforation, crew wounds, ammunition cook-off,
// fires with Halon, thrown tracks, the M / F / K kill categories; m60a3.js / m113.js turn component health into the
// turret drive, stabiliser, sights, laser, computer, gun, engine and transmission states). This module adds what a
// crew would still lose, in the same data-driven way (boxes in the hull / turret frame, so a perforation's fragments
// find them), and the parts the game did not have:
//   - ROAD WHEELS, each one (M60A3 6, M113A2 5 per side): a destroyed wheel carries no load (trackfm wheel hp); three or
//     more gone on a side and the track runs off (thrown) (INFERRED: a track needs its wheels to stay on the guides);
//   - FINAL DRIVES (the sprocket's reduction gear: M60A3 at the rear, M113A2 at the front): one gone and the cross-drive
//     transmission's differential spins that output freely - neither track is driven (mobility kill; INFERRED from the
//     CD-850 / TX-100 differential steering arrangement);
//   - the M60A3's STABILISER (gyro / amplifier box in the turret): damaged, the gyros will not run up - POWER mode only
//     (TM 9-2350-253-10 lists the stabilisation system as its own switch / indicator group);
//   - FUEL: a holed tank (fuelL / fuelR / fuel) leaks diesel - the tank empties, a wet hull smoulders more easily;
//   - ENGINE OIL: a damaged engine loses oil; below half the engine runs hot and wears to a stop (UNVERIFIED rates);
//   - the field REPAIR at a service point (a friendly pad, the carrier): wheels, final drives, the stabiliser, tracks
//     (re-tracked), engine, transmission, gun, sights, leaks and fuel, gradually, while she stands still; wounded crew
//     are replaced (the game's crew pool), a cooked-off hull is not repairable.
// Visible: a damaged engine smokes from the engine deck, a burning vehicle burns where the fire is (engine deck, fuel,
// fighting compartment), a fuel leak leaves a dark stain trail (fx scorch decals) under the hull.
//
//   extendArmor(def, kind)        -> the armour definition with the extra components (call before makeArmor)
//   const D = createArmorDamage(V, kind, rng)   V: createM60A3 / createM113's vehicle
//   D.update(dt) (after V.step)   -> events [{ type, ... }]
//   D.repair(dt) -> true while there is work;  D.status() -> short words for the HUD
const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
export const ARMOR_EXTRA = {
  m60: { wheels: [-2.0, -1.2, -0.4, 0.4, 1.2, 2.0], wx: 1.46, wy: 0.45, finalZ: 3.0, finalX: 1.25, stab: { c: [-0.15, -0.1, -0.85], h: [0.2, 0.15, 0.15] } },
  m113: { wheels: [-1.22, -0.61, 0, 0.61, 1.22], wx: 1.08, wy: 0.4, finalZ: -2.05, finalX: 0.95, stab: null },
};
export function extendArmor(def, kind) {
  const X = ARMOR_EXTRA[kind], C = def.COMPS.slice();
  X.wheels.forEach((z, i) => { for (const [s, n] of /** @type {[number, string][]} */ ([[-1, 'L'], [1, 'R']])) C.push({ id: `rw${n}${i}`, kind: 'wheel', frame: 'hull', c: [s * X.wx, X.wy, z], h: [0.3, 0.33, 0.3], ext: true }); });
  for (const [s, n] of /** @type {[number, string][]} */ ([[-1, 'L'], [1, 'R']])) C.push({ id: 'final' + n, kind: 'drive', frame: 'hull', c: [s * X.finalX, 0.75, X.finalZ], h: [0.22, 0.25, 0.25] });
  if (X.stab) C.push({ id: 'stab', kind: 'fc', frame: 'turret', c: X.stab.c, h: X.stab.h });
  return { ...def, COMPS: C };
}

export function createArmorDamage(V, kind, rng = Math.random) {
  const X = ARMOR_EXTRA[kind], fm = V.fm, comp = id => V.armor.COMPS.find(c => c.id === id), hp = id => { const c = comp(id); return c ? c.hp : 1; };
  const fuels = V.armor.COMPS.filter(c => c.kind === 'fuel');
  const D = {
    oil: 1, leak: 0, events: [], repairing: false,
    update(dt) {
      const out = [];
      // road wheels -> the track sim's wheels; three or more gone on a side and the track comes off
      for (let s = 0; s < 2; s++) {
        let gone = 0;
        X.wheels.forEach((z, i) => { const h = hp(`rw${s ? 'R' : 'L'}${i}`), w = fm.wheels[s] && fm.wheels[s][i]; if (w) w.hp = h; if (h <= 0) gone++; });
        if (gone >= 3 && !fm.dmg.thrown[s]) { fm.dmg.thrown[s] = true; const t = comp(s ? 'trackR' : 'trackL'); if (t) t.hp = 0; out.push({ type: 'thrown', side: s, why: 'wheels' }); }
      }
      // final drives: one gone = the differential spins it, nothing is driven
      const fd = Math.min(hp('finalL'), hp('finalR'));
      fm.dmg.finalL = hp('finalL'); fm.dmg.finalR = hp('finalR');
      V.driveK = fd <= 0 ? 0 : fd < 0.5 ? 0.3 + fd : 1;   // (m60a3.js / m113.js multiply the transmission's health by it)
      // the M60A3's stabiliser: damaged, the gyros do not run up (POWER mode, the TM's fallback)
      if (X.stab && hp('stab') < 0.4 && V.gyro !== undefined) V.gyro = Math.min(V.gyro, 0.5);
      // fuel leaks (litres / s in the sim's tank units: fm.eng.fuel)
      D.leak = fuels.reduce((a, c) => a + (c.hp < 0.6 ? (0.6 - c.hp) * 0.35 : 0), 0);
      if (D.leak > 0 && fm.eng.fuel > 0) fm.eng.fuel = Math.max(0, fm.eng.fuel - D.leak * dt);
      // engine oil: a badly damaged engine loses it; low oil = heat and wear while it runs
      const ce = comp('engine');
      if (ce && ce.hp < 0.5 && ce.hp > 0) D.oil = Math.max(0, D.oil - (0.5 - ce.hp) * 0.02 * dt);
      if (ce && D.oil < 0.3 && fm.eng.running) { ce.hp = Math.max(0, ce.hp - 0.006 * dt); if (ce.hp === 0) out.push({ type: 'component', id: 'engine', hp: 0, destroyed: true, cause: 'no oil' }); }
      return out;
    },
    // a crew at a service point, standing still: everything back bit by bit (cook-off excepted); true while working
    repair(dt) {
      if (V.armor.cookoff) return false;
      let any = false;
      for (const c of V.armor.COMPS) if (c.hp < 1) { c.hp = Math.min(1, c.hp + (c.kind === 'crew' ? 0.5 : c.kind === 'track' ? 0.08 : 0.15) * dt); any = true; }
      if (fm.dmg.thrown[0] && hp('trackL') >= 1) { fm.dmg.thrown[0] = false; any = true; }
      if (fm.dmg.thrown[1] && hp('trackR') >= 1) { fm.dmg.thrown[1] = false; any = true; }
      if (D.oil < 1) { D.oil = Math.min(1, D.oil + 0.2 * dt); any = true; }
      if (V.fire && V.fire.where) { V.fire.where = null; any = true; }
      if (V.fire && V.fire.halon !== undefined && V.fire.halon < 2) V.fire.halon = 2;
      if (V.bailed) V.bailed = false;
      D.repairing = any; return any;
    },
    // words for the HUD / the commander's damage report
    status() {
      const w = [];
      for (const [n, s] of /** @type {[string, number][]} */ ([['L', 0], ['R', 1]])) { const g = X.wheels.filter((z, i) => hp(`rw${n}${i}`) <= 0).length; if (g) w.push(`${g} ${n === 'L' ? 'LEFT' : 'RIGHT'} WHEEL${g > 1 ? 'S' : ''} OFF`); }
      if (hp('finalL') <= 0 || hp('finalR') <= 0) w.push('FINAL DRIVE');
      if (X.stab && hp('stab') < 0.4) w.push('STAB OUT');
      if (D.leak > 0) w.push('FUEL LEAK');
      if (D.oil < 0.3) w.push('ENGINE OIL LOW');
      return w;
    },
  };
  return D;
}
