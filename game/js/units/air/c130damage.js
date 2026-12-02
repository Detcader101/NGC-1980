// C-130H / KC-130R component damage model (ngc/look-damage). Pure JS (node: tools/c130dmgbench.mjs). Like the Huey's
// damage.js: hits break systems, the effects reach c130fm.js through A.dm and the engine fields it already has (e.hp,
// e.fire), and the crew stations through lamps (the flight engineer's panel, the glare shield's MASTER CAUTION, the
// overhead FIRE lights). Used by every C-130 the game flies: the air base sorties (basecraft.js, the player's) and the
// para-drop repair ship (drop.js, an AI crew on the autopilot) - the AI crew run the same emergency procedures (aiCrew).
//
// SOURCES. T.O. 1C-130H-1 is the authority (not to hand this pass; the baseops.net operating-limits card c130fm.js
// cites is). What the model follows, tagged as c130fm.js: CONFIRMED (published), INFERRED, UNVERIFIED (game):
//   - engine fire: FIRE handle pulled = fuel and bleed shut off, prop feathered, the agent discharged; two extinguisher
//     bottles shared by the four engines, the second for a fire that is still burning (C-130 boldface; CONFIRMED in
//     outline, the bottle success rate is UNVERIFIED 85 %)
//   - prop: the 54H60's governor holds 100 % rpm by blade angle; a failed governor runs the blades toward fine pitch
//     until the mechanical pitch lock catches them (~103.5 % rpm), after which the blade angle is locked (it can only go
//     coarser by feathering) - "propeller overspeed / pitch lock" (INFERRED from the 54H60 description); a shot-up feather
//     pump or valve housing will not feather (prop fails to feather: windmilling drag) (INFERRED)
//   - oil: a holed oil system loses its quantity; low pressure, then the power section / reduction gearbox seizes unless
//     the engine is shut down and the prop feathered (UNVERIFIED rates)
//   - hydraulics: UTILITY (pumps on engines 1 and 2: flaps, gear, nose steering, normal brakes, one half of the boost
//     packs), BOOSTER (pumps on engines 3 and 4: the other half of the boost packs), AUXILIARY (electric pump: the ramp
//     and cargo door, emergency brakes); both utility and booster lost = manual reversion (boost off: heavy, slow
//     controls); gear without utility comes down by the emergency extension (hand crank, slow) (INFERRED: C-130 systems
//     descriptions)
//   - fuel: wing tanks either side (1-2 left, 3-4 right, plus aux); holed = leak; the boost pumps of a shot-up side drop
//     out (FUEL PRESS LOW) and the engines there run on crossfeed (UNVERIFIED rates)
//   - electrics: four engine generators and the ATM; all lost = the battery: no autopilot, no radar (INFERRED)
// Flight engineer's panel lamps here are a game layout of those systems (legends per system, not a traced panel).
import { createComponents } from '../../sim/damagecore.js';

const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
const EX = [-9.70, -4.84, 4.84, 9.70], EY = 1.30;
const cap = (a, b, r) => ({ a, b, r });
const eng = k => cap([EX[k], EY, -3.4], [EX[k], EY, 2.2], 0.75), prop = k => cap([EX[k] - 1.6, EY, -4.6], [EX[k] + 1.6, EY, -4.6], 0.4);
export const C130_PARTS = [
  ...[0, 1, 2, 3].map(k => ({ id: 'eng' + (k + 1), name: `NO. ${k + 1} ENGINE (T56)`, w: 0.75, zones: [eng(k)], src: 'T56 power section, oil, RGB; FIRE handle' })),
  ...[0, 1, 2, 3].map(k => ({ id: 'prop' + (k + 1), name: `NO. ${k + 1} PROPELLER (54H60)`, w: 0.35, zones: [prop(k)], src: '54H60 governor / pitch lock / feather' })),
  { id: 'fuelL', name: 'LEFT WING TANKS', w: 0.9, zones: [cap([-2.4, 1.9, 0.2], [-15, 2.1, 0.8], 0.6)], src: 'main 1-2 + aux' },
  { id: 'fuelR', name: 'RIGHT WING TANKS', w: 0.9, zones: [cap([2.4, 1.9, 0.2], [15, 2.1, 0.8], 0.6)], src: 'main 3-4 + aux' },
  { id: 'hydUtil', name: 'UTILITY HYDRAULICS', w: 0.45, zones: [cap([-2.2, -1.8, -1], [-2.2, -1.8, 2], 0.6)], src: 'pumps on 1 and 2' },
  { id: 'hydBoost', name: 'BOOSTER HYDRAULICS', w: 0.4, zones: [cap([2.2, -1.8, -1], [2.2, -1.8, 2], 0.6)], src: 'pumps on 3 and 4' },
  { id: 'hydAux', name: 'AUXILIARY HYDRAULICS', w: 0.25, zones: [cap([1.6, -1.6, -6], [1.6, -1.6, -4], 0.5)], src: 'electric pump: ramp, emergency brakes' },
  { id: 'flaps', name: 'FLAPS', w: 0.45, zones: [cap([-12, 1.8, 3.0], [-2.5, 1.8, 3.0], 0.4), cap([2.5, 1.8, 3.0], [12, 1.8, 3.0], 0.4)], src: 'Fowler flaps, utility motor' },
  { id: 'gear', name: 'LANDING GEAR', w: 0.35, zones: [cap([-2.18, -2.2, -0.6], [-2.18, -2.2, 1.6], 0.55), cap([2.18, -2.2, -0.6], [2.18, -2.2, 1.6], 0.55), cap([0, -2.2, -9.6], [0, -2.2, -8.9], 0.4)], src: 'utility; emergency extension' },
  { id: 'ramp', name: 'RAMP / CARGO DOOR', w: 0.4, zones: [cap([0, -1.2, 8.4], [0, 0.6, 12.5], 1.2)], src: 'aux hydraulics' },
  { id: 'elec', name: 'ELECTRICS (GENERATORS)', w: 0.35, zones: [cap([0, -1.2, -9.5], [0, -1.2, -8], 0.6)], src: 'four AC generators + ATM' },
  { id: 'avionics', name: 'AUTOPILOT / NAV RADAR', w: 0.3, zones: [cap([0, -0.4, -13.5], [0, -0.4, -11.5], 0.7)], src: 'APN-59 radar, autopilot' },
  { id: 'airframe', name: 'AIRFRAME', w: 1.3, zones: [cap([0, 0.4, -7], [0, 0.4, 7], 1.9), cap([0, 3.5, 12], [0, 8.5, 14.5], 0.9), cap([-19, 2.1, 1], [-12, 2.1, 1], 0.5), cap([12, 2.1, 1], [19, 2.1, 1], 0.5)], src: 'fuselage, empennage, outer wings' },
];
// the flight engineer's caution panel (game layout): per-engine rows and the systems
export const C130_FE = [
  ['OIL PRESS', 4], ['FUEL PRESS', 4], ['GEN OUT', 4], ['PROP', 4],
  ['UTIL HYD'], ['BOOST HYD'], ['AUX HYD'], ['MAN REVERSION'], ['FUEL LEAK L'], ['FUEL LEAK R'], ['FLAP JAM'], ['GEAR EMER'], ['RAMP JAM'], ['BATTERY ONLY'], ['BOTTLES ' /* + n */], ['STRUCT'],
];

export function createC130Damage(rng = Math.random) {
  const C = createComponents(C130_PARTS, rng), h = C.hp;
  const D = {
    C, hp: h, fire: [0, 0, 0, 0], fireT: [0, 0, 0, 0], bottles: 2, oilQ: [1, 1, 1, 1], oilLeak: [0, 0, 0, 0], hydP: { util: 0, boost: 0, aux: 0 }, hydQ: { util: 1, boost: 1, aux: 1 },
    gen: [true, true, true, true], leak: 0, crew: [0, 0, 0, 0], events: [], lit: new Set(), mods: null, apOk: true,
    reset() { C.reset(); D.repair(1); },
    // amount ~0.2 = a 23 mm-class hit; part: id, model-frame point, or nothing. Engines: fire below 40 %, oil leaks.
    hit(amount, part) {
      const id = C.hit(amount, part); D.events.push({ e: 'hit', part: id });
      const k = id.startsWith('eng') ? +id[3] - 1 : -1;
      if (k >= 0) {
        if (rng() < 0.45) D.oilLeak[k] = Math.max(D.oilLeak[k], 0.004 + rng() * 0.012);   // per s of the quantity
        if (h[id] < 0.4 && h[id] > 0 && !D.fire[k] && rng() < 0.5) D.ignite(k);
      }
      if ((id === 'fuelL' || id === 'fuelR') && h[id] < 0.3 && rng() < 0.15) D.ignite(id === 'fuelL' ? (rng() < 0.5 ? 0 : 1) : (rng() < 0.5 ? 2 : 3));
      return id;
    },
    ignite(k) { if (D.fire[k]) return; D.fire[k] = 1; D.fireT[k] = 0; D.crew[k] = 0; D.events.push({ e: 'fire', k }); },
    // the FIRE handle (S = the sim): fuel off, feather, one bottle; returns what happened
    pullFire(k, S) {
      const e = S.eng[k]; e.firePulled = true; S.setCond(k, 'feather');
      if (!D.fire[k]) return D.bottles > 0 ? 'HANDLE PULLED' : 'HANDLE PULLED  -  NO AGENT LEFT';
      if (D.bottles <= 0) return 'NO AGENT LEFT';
      D.bottles--;
      if (rng() < 0.85) { D.fire[k] = 0; e.fire = 'out'; D.events.push({ e: 'fireOut', k }); return 'AGENT DISCHARGED  -  FIRE OUT'; }
      return 'AGENT DISCHARGED  -  STILL BURNING';
    },
    damaged() { return C.damaged() || D.fire.some(f => f) || D.oilLeak.some(x => x > 0); },
    repair(k = 1) {
      C.repair(k);
      if (k >= 1) { D.fire = [0, 0, 0, 0]; D.fireT = [0, 0, 0, 0]; D.bottles = 2; D.oilQ = [1, 1, 1, 1]; D.oilLeak = [0, 0, 0, 0]; D.hydQ = { util: 1, boost: 1, aux: 1 }; D.crew = [0, 0, 0, 0]; }
    },
    // after a repair the sim's engines need their own flags cleared (a host calls it with the sim)
    clearSim(S) { for (const e of S.eng) { e.hp = 1; if (e.fire) e.fire = false; e.firePulled = false; } },
    // per frame: fires, oil, leaks, hydraulics, generators -> the sim (e.hp, e.fire, A.dm) and the lamps
    update(dt, S) {
      const out = D.events.slice(); D.events.length = 0;
      h.airframe = Math.max(0, h.airframe);
      for (let k = 0; k < 4; k++) {
        const e = S.eng[k], id = 'eng' + (k + 1);
        if (D.fire[k]) {
          D.fireT[k] += dt; h[id] = Math.max(0, h[id] - 0.03 * dt);
          const side = k < 2 ? 'fuelL' : 'fuelR'; h[side] = Math.max(0, h[side] - 0.003 * dt);
          if (D.fireT[k] > 90) h.airframe = Math.max(0, h.airframe - 0.012 * dt);   // a nacelle fire left a minute and a half: the wing goes
          if (e.fire === 'out') D.fire[k] = 0;
          else e.fire = true;
          if (D.fire[k] && h[id] <= 0 && D.fireT[k] > 40 && e.cond === 'feather' && rng() < dt / 8) { D.fire[k] = 0; e.fire = 'out'; out.push({ e: 'fireOut', k }); }
        }
        // oil: the leak empties the tank; low quantity = low pressure; empty with the engine turning = seized
        if (D.oilLeak[k] > 0) D.oilQ[k] = Math.max(0, D.oilQ[k] - D.oilLeak[k] * dt * (e.N > 0.1 ? 1 : 0.2));
        if (D.oilQ[k] <= 0 && e.N > 0.3 && h[id] > 0) { h[id] = Math.max(0, h[id] - 0.08 * dt); if (h[id] <= 0.05) out.push({ e: 'seized', k }); }
        e.hp = h[id];
        e.oilK = e.N > 0.05 ? clamp(D.oilQ[k] < 0.25 ? D.oilQ[k] * 4 : 1, 0, 1) * (h[id] < 0.4 ? 0.7 : 1) : 1;   // read by the oil gauge
        e.oilHot = (1 - D.oilQ[k]) * 30 + (D.fire[k] ? 40 : 0); e.oilQf = D.oilQ[k];   // the oil temperature / quantity gauges
      }
      // fuel: holed wing tanks (kg / s in the world clock: c130fm burns at the real rate per world second)
      const lk = s => h[s] < 0.85 ? (0.85 - h[s]) * 3.2 : 0;
      D.leakL = lk('fuelL'); D.leakR = lk('fuelR'); D.leak = D.leakL + D.leakR;
      if (D.leak > 0 && S.fuel > 0) S.fuel = Math.max(0, S.fuel - D.leak * dt);
      // hydraulics: engine-driven pumps (1-2 utility, 3-4 booster), the aux on the electric pump; holed = the fluid goes
      const turning = k => S.eng[k].N > 0.5;
      const sys = [['util', 'hydUtil', turning(0) || turning(1)], ['boost', 'hydBoost', turning(2) || turning(3)], ['aux', 'hydAux', true]];
      for (const [s, id, pump] of /** @type {[string, string, boolean][]} */ (sys)) {
        if (h[id] < 0.6) D.hydQ[s] = Math.max(0, D.hydQ[s] - (0.6 - h[id]) * 0.08 * dt);
        D.hydP[s] = pump && D.hydQ[s] > 0.05 && h[id] > 0.1 ? 3000 : 0;
      }
      // generators: one per engine; electrics damage takes them out from no. 1 up
      D.gen = [0, 1, 2, 3].map(k => turning(k) && h.elec > 0.2 * (k + 1) - 0.1);
      const bus = D.gen.some(Boolean);
      D.apOk = bus && h.avionics > 0.35;
      const util = D.hydP.util > 1500, boost = D.hydP.boost > 1500, aux = D.hydP.aux > 1500;
      // the copilot's hydraulic panel gauges (psi x 1000; c130cockpit.js hydDraw reads S.hydGauge by legend)
      S.hydGauge = { UTILITY: util ? 3.05 : 0.2, BOOSTER: boost ? 3.05 : 0.2, AUX: aux ? 3.0 : 0.2, BRAKES: util ? 3.0 : aux ? 2.9 : 0.2, 'EMER BRK': aux ? 3.0 : 0.2, RUDDER: util || boost ? 1.3 : 0.1 };
      const nb = (util ? 1 : 0) + (boost ? 1 : 0);
      D.mods = S.dm = {
        prop: [h.prop1, h.prop2, h.prop3, h.prop4],
        rate: nb === 2 ? 1 : nb === 1 ? 0.75 : 0.35, auth: nb ? 1 : 0.55,   // manual reversion: heavy and slow
        flapRate: h.flaps < 0.3 ? 0 : util ? 1 : 0, gearRate: h.gear < 0.2 ? 0 : util ? 1 : 0.12,
        rampRate: h.ramp < 0.3 ? 0 : aux || util ? 1 : 0, brakes: util || aux ? 1 : 0, steer: util,
        drag: (1 - h.airframe) * 0.006 + (h.ramp < 0.3 && S.ramp > 0.1 ? 0.004 : 0),   // battle damage; a ramp jammed open
      };
      // the lamps (FE panel and glare shield)
      const L = D.lit; L.clear();
      for (let k = 0; k < 4; k++) {
        const e = S.eng[k];
        if (e.run && e.oilK < 0.5) L.add('OIL PRESS ' + (k + 1));
        if (e.run && h[k < 2 ? 'fuelL' : 'fuelR'] < 0.2) L.add('FUEL PRESS ' + (k + 1));
        if (e.N > 0.5 && !D.gen[k]) L.add('GEN OUT ' + (k + 1));
        if (h['prop' + (k + 1)] < 0.45 && e.N > 0.3) L.add('PROP ' + (k + 1));
      }
      if (!util && (turning(0) || turning(1) || turning(2) || turning(3))) L.add('UTIL HYD'); if (!boost && (turning(2) || turning(3) || turning(0))) L.add('BOOST HYD'); if (!aux) L.add('AUX HYD');
      if (!util && !boost && !S.onGround) L.add('MAN REVERSION');
      if (D.leakL > 0) L.add('FUEL LEAK L'); if (D.leakR > 0) L.add('FUEL LEAK R');
      if (S.dm.flapRate === 0 && Math.abs(S.flapSel - S.flap) > 0.02) L.add('FLAP JAM');
      if (S.dm.gearRate < 1 && S.gearCmd !== Math.round(S.gear)) L.add('GEAR EMER');
      if (S.dm.rampRate === 0 && Math.abs(S.rampCmd - S.ramp) > 0.02) L.add('RAMP JAM');
      if (!bus && S.eng.some(e => e.N > 0.5)) L.add('BATTERY ONLY');
      if (h.airframe < 0.35) L.add('STRUCT');
      return out;
    },
    // the crew's emergency procedure (the AI ship always; the player's flight engineer after a few seconds): a fire -
    // pull the handle (and the second bottle); a failed engine or a runaway prop - feather it. -> [{ k, what }]
    aiCrew(dt, S, delay = 3) {
      const did = [];
      for (let k = 0; k < 4; k++) {
        const e = S.eng[k], bad = D.fire[k] || (h['eng' + (k + 1)] < 0.1 && e.cond !== 'feather') || (h['prop' + (k + 1)] < 0.45 && e.N > 1.03 && e.cond !== 'feather') || (D.oilQ[k] < 0.1 && e.run);
        if (!bad) { D.crew[k] = 0; continue; }
        D.crew[k] += dt; if (D.crew[k] < delay) continue;
        D.crew[k] = -4;   // the next look in 4 s (a second bottle if it is still burning)
        if (D.fire[k]) did.push({ k, what: D.pullFire(k, S) });
        else { S.setCond(k, 'feather'); did.push({ k, what: 'FEATHERED' }); }
      }
      return did;
    },
    critical() { return D.fire.some(f => f) || h.airframe < 0.35 || D.lit.has('MAN REVERSION'); },
  };
  return D;
}
