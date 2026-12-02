// CH-46E component damage (ngc/look-damage): extends the game-level model ch46play.js already had (engines, the two
// transmissions and rotors, hydraulics, fuel, avionics, gear, cabin) into a systems model like the Huey's and the
// fixed-wing ones. Pure JS (node: tools/ch46dmgbench.mjs).
//
// What is added, and where it comes from (tags as the other units: CONFIRMED / INFERRED / UNVERIFIED; the CH-46E NATOPS
// manual was not to hand - the systems description below is the published CH-46 arrangement, the rates are game-level):
//   - hit zones on the airframe for every component (model frame: x right, y up, -z forward, origin the CG; the engine
//     nacelles from ch46model.js, the hubs from ch46fm.js), so a hit point lands on the part it struck;
//   - the drive: both T58s feed the combining transmission at the aft pylon, which drives the aft rotor and, through the
//     SYNC SHAFT along the cabin roof, the forward transmission (CONFIRMED arrangement). A damaged shaft can let go under
//     torque; a failed shaft lets the rotors fall out of synchronisation and their intermeshing blades collide - the
//     aircraft is lost (INFERRED: the reason the tandem has the shaft at all);
//   - engines: power falls with damage (M.engK -> ch46fm.js); below 35 % an engine may catch fire; two fire bottles for
//     the two engines (O: discharge into the burning engine; INFERRED: the CH-46 carries two extinguisher bottles);
//     a fire left burning eats the engine, the aft transmission, then the airframe;
//   - transmissions: below 35 % the oil is going (XMSN OIL HOT): the gearbox wears on and seizes unless she is landed
//     (UNVERIFIED rate: ~1 to 2 min);
//   - hydraulics: No. 1 and No. 2 flight control boost systems (each drives one half of the dual boost actuators: losing
//     one is a caution, losing both = no boost: heavy, half-authority controls, no SAS / AFCS) and the UTILITY system
//     (ramp, brakes, rotor brake, APU start) (CONFIRMED arrangement, ch46play.js handles the effects);
//   - AFCS: the computers / sensors: damaged = AFCS off (it will not re-engage), badly = SAS off too;
//   - fuel: the sponson cells; a hit to a badly holed cell may start a fire.
// The engines, xmsns, rotors etc. keep their ids so ch46play.js / ch46craft.js work as before.
export const CH46_DMG_PARTS = [
  { id: 'eng1', name: 'NO 1 ENGINE', w: 0.9, zones: [{ a: [-0.80, 1.18, 3.2], b: [-0.80, 1.18, 4.8], r: 0.4 }], src: 'T58-GE-16, left of the aft pylon (ch46model.js nacelles)' },
  { id: 'eng2', name: 'NO 2 ENGINE', w: 0.9, zones: [{ a: [0.80, 1.18, 3.2], b: [0.80, 1.18, 4.8], r: 0.4 }], src: 'T58-GE-16, right of the aft pylon' },
  { id: 'fxmsn', name: 'FORWARD TRANSMISSION', w: 0.55, zones: [{ a: [0, 1.5, -5.6], b: [0, 1.5, -4.6], r: 0.5 }], src: 'under the forward hub (ch46fm.js HUB_F)' },
  { id: 'axmsn', name: 'AFT / COMBINING TRANSMISSION', w: 0.6, zones: [{ a: [0, 2.0, 4.5], b: [0, 2.0, 5.6], r: 0.55 }], src: 'under the aft hub (HUB_A); the engines feed it' },
  { id: 'sync', name: 'SYNC SHAFT', w: 0.35, zones: [{ a: [0, 1.55, -4.4], b: [0, 1.75, 4.4], r: 0.2 }], src: 'drive shaft along the cabin roof, aft to forward transmission' },
  { id: 'rotorF', name: 'FORWARD ROTOR', w: 0.65, zones: [{ a: [0, 2.3, -5.08], r: 0.6 }], src: 'head and blades' },
  { id: 'rotorA', name: 'AFT ROTOR', w: 0.65, zones: [{ a: [0, 3.1, 5.08], r: 0.6 }], src: 'head and blades' },
  { id: 'hyd', name: 'NO 1 FLIGHT CONTROL HYDRAULICS', w: 0.45, zones: [{ a: [-0.5, 1.4, -4.8], b: [-0.5, 1.6, 4.6], r: 0.25 }], src: 'No. 1 boost system' },
  { id: 'hyd2', name: 'NO 2 FLIGHT CONTROL HYDRAULICS', w: 0.45, zones: [{ a: [0.5, 1.4, -4.8], b: [0.5, 1.6, 4.6], r: 0.25 }], src: 'No. 2 boost system' },
  { id: 'util', name: 'UTILITY HYDRAULICS', w: 0.35, zones: [{ a: [0, 0.9, 3.6], b: [0, 0.9, 5.2], r: 0.4 }], src: 'ramp, brakes, rotor brake, APU start' },
  { id: 'afcs', name: 'AFCS', w: 0.3, zones: [{ a: [0, -0.3, -5.6], b: [0, -0.3, -4.6], r: 0.4 }], src: 'AFCS computers / sensors under the cockpit floor (INFERRED place)' },
  { id: 'fuel', name: 'FUEL CELLS (SPONSONS)', w: 1.0, zones: [{ a: [-1.45, -0.85, -0.6], b: [-1.45, -0.85, 1.8], r: 0.45 }, { a: [1.45, -0.85, -0.6], b: [1.45, -0.85, 1.8], r: 0.45 }], src: 'sponson fuel cells' },
  { id: 'avionics', name: 'AVIONICS', w: 0.5, zones: [{ a: [0, 0.2, -7.0], b: [0, 0.2, -6.1], r: 0.45 }], src: 'nose / cockpit' },
  { id: 'gear', name: 'LANDING GEAR', w: 0.45, zones: [{ a: [-1.5, -1.3, 0.4], b: [-1.5, -1.3, 1.2], r: 0.4 }, { a: [1.5, -1.3, 0.4], b: [1.5, -1.3, 1.2], r: 0.4 }, { a: [0, -1.4, -4.6], r: 0.35 }], src: 'sponson mains, nose gear' },
  { id: 'cabin', name: 'CABIN', w: 1.6, zones: [{ a: [0, 0.2, -4.0], b: [0, 0.2, 4.0], r: 0.95 }], src: 'troop cabin (a hit can wound a Marine aboard)' },
];

export function createCH46Damage(P, rng = Math.random) {
  const h = P.hp;
  const D = {
    fire: [0, 0], fireT: [0, 0], bottles: 2, events: [], syncGone: false, rng,   // (rng: benches seed it)
    reset() { D.fire = [0, 0]; D.fireT = [0, 0]; D.bottles = 2; D.syncGone = false; D.events.length = 0; },
    // after ch46play's P.hurt(amount, part) took its share: the follow-ups (fire)
    after(part) {
      const k = part === 'eng1' ? 0 : part === 'eng2' ? 1 : -1;
      if (k >= 0 && h[part] < 0.35 && h[part] > 0 && !D.fire[k] && D.rng() < 0.5) D.ignite(k);
      if (part === 'fuel' && h.fuel < 0.3 && D.rng() < 0.12) D.ignite(D.rng() < 0.5 ? 0 : 1);
    },
    ignite(k) { if (D.fire[k]) return; D.fire[k] = 1; D.fireT[k] = 0; D.events.push({ e: 'fire', k }); },
    // O: a bottle into the burning engine (the left first); 85 % puts it out (UNVERIFIED); the engine is shut down
    extinguish() {
      const k = D.fire[0] ? 0 : D.fire[1] ? 1 : -1;
      if (k < 0) return D.bottles > 0 ? 'NO FIRE' : 'BOTTLES EMPTY';
      if (D.bottles <= 0) return 'BOTTLES EMPTY';
      D.bottles--; P.sys.ecl[k] = 0;   // the fire handle: fuel off to that engine
      if (D.rng() < 0.85) { D.fire[k] = 0; return `NO ${k + 1} FIRE OUT  -  ENGINE SHUT DOWN`; }
      return `NO ${k + 1} STILL BURNING  -  ${D.bottles ? 'SECOND BOTTLE: O' : 'NO AGENT LEFT: LAND NOW'}`;
    },
    // per step, before the flight model: fires, oil, the sync shaft, AFCS; writes S.mods (engK) and returns events
    update(dt, S) {
      const out = D.events.slice(), m = S.mods || (S.mods = {}); D.events.length = 0;
      for (let k = 0; k < 2; k++) {
        if (!D.fire[k]) continue;
        const id = k ? 'eng2' : 'eng1'; D.fireT[k] += dt;
        h[id] = Math.max(0, h[id] - 0.03 * dt); h.axmsn = Math.max(0, h.axmsn - 0.004 * dt);
        if (D.fireT[k] > 60) h.cabin = Math.max(0, h.cabin - 0.01 * dt);
        if (h[id] <= 0 && P.sys.ecl[k] === 0 && D.rng() < dt / 15) { D.fire[k] = 0; out.push({ e: 'fireOut', k }); }   // burnt out, fuel off
      }
      // engine power with damage (a damaged T58 gives less; dead = out)
      m.engK0 = h.eng1 > 0.05 ? 0.4 + 0.6 * h.eng1 : 0; m.engK1 = h.eng2 > 0.05 ? 0.4 + 0.6 * h.eng2 : 0;
      // transmission oil: below 35 % the gearbox runs hot and wears on to a seizure while the rotor turns
      for (const id of ['fxmsn', 'axmsn']) if (h[id] < 0.35 && h[id] > 0 && S.rpm > 0.3) { h[id] = Math.max(0, h[id] - 0.004 * dt); if (h[id] === 0) out.push({ e: 'seized', id }); }
      // the sync shaft: damaged, it can fail under torque; failed with the rotors turning = the blades meet
      if (!D.syncGone && h.sync < 0.3 && S.rpm > 0.3 && D.rng() < (0.3 - h.sync) * 0.08 * Math.max(0.3, S.torque || 0.5) * dt) h.sync = 0;
      if (!D.syncGone && h.sync <= 0 && S.rpm > 0.3) { D.syncGone = true; out.push({ e: 'syncFail' }); }
      m.vib = (m.vib || 0) + (1 - h.sync) * 0.3;
      // AFCS: damaged = off (no re-engage); badly = SAS off as well
      if (h.afcs < 0.4 && P.sys.afcs) { P.sys.afcs = false; out.push({ e: 'afcsFail' }); }
      if (h.afcs < 0.15) P.sys.sas = false;
      return out;
    },
    // boost: the better of the two flight control systems (ch46play.js reads it)
    boost() { return Math.max(h.hyd ?? 1, h.hyd2 ?? 1); },
    damaged() { return D.fire[0] || D.fire[1] || D.bottles < 2; },
    repair() { D.fire = [0, 0]; D.fireT = [0, 0]; D.bottles = 2; },   // the ground crew on the pad / deck: fires out, bottles refilled
  };
  return D;
}
