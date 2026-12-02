// SR-71A component damage model (ngc/look-damage). Pure JS (node: tools/sr71dmgbench.mjs). Like the Huey's damage.js,
// hits break systems instead of the aeroplane: each component has a health 0..1, the effects reach the flight model
// through A.dm (sr71fm.js reads it: thrust, unstart hazard, stuck spikes, surface rates, gear, chute, drag) and the crew
// station through lamps() (the annunciator, the FIRE and DERICH lights, MASTER CAUTION / WARNING).
//
// SOURCES (tags as sr71fm.js: CONFIRMED = in the public SR-71A-1 flight manual figures in docs/ngc1980/reference/sr71,
// INFERRED = derived from them, UNVERIFIED = estimate; the manual's section III text was not reachable for this pass -
// sr-71.org returned 503 - so the procedures below follow the controls the figures show):
//   fig. 1-12 (centre panel): L / R inlet UNSTART lights (9, 26), MASTER CAUTION + MASTER WARNING lights with PUSH TO
//     RESET (21), FIRE WARNING lights (28), FUEL DERICH lights (30), IGV lights (33), oil pressure (35), the L / R and A / B
//     hydraulic pressure gauges (37, 38), inlet RESTART switches (50), KEAS warning light (13). CONFIRMED
//   fig. 1-13 (side panels): EMERGENCY FUEL SHUTOFF switches L / R (17), L and R GENERATOR switches (23), BATTERY and
//     EMER AC BUS switches (18, 19), fuel tank pressure (30), liquid nitrogen quantity (15: the tanks are inerted and
//     pressurised with LN2), GEAR SIGNAL RELEASE (34: the alternate gear extension), ALT STEER & BRAKE switch (31),
//     cabin altitude (40), fuel derichment switch (33). CONFIRMED
//   fig. 1-15 (right console): SAS channel lights A / B / M PITCH, ROLL, YAW SENSOR and SERVO, the A/P OFF light (1).
//     CONFIRMED
//   fig. 4-29 (OBC panel): the OBC POWER lamp's ON / FAIL halves. CONFIRMED
//   No fire extinguisher control appears in figs. 1-12 to 1-15: an engine fire is fought with the throttle and the
//   EMERGENCY FUEL SHUTOFF (here F), and burns out once the fuel is off (INFERRED).
//   Hydraulics: four systems; A and B power the flight controls, L and R the inlets (spike and forward bypass of their
//   side), the gear, nose steering and brakes (R = the alternate steer and brake: fig. 1-13's ALT STEER & BRAKE). The A
//   and L pumps run on the left engine's gearbox, B and R on the right's (INFERRED from the four gauges' L / R and A / B
//   pairing; the pumps keep turning on a windmilling J58 at speed).
//   Fuel derichment: when EGT runs past its limit (an unstart, a damaged engine) the derich trims the engine's fuel
//   and lights FUEL DERICH (fig. 1-12 30; threshold 860 C UNVERIFIED: the top of the 800-860 C trim band).
// GAME-LEVEL (UNVERIFIED): hit amounts, how fast leaks, fires and fluids run down, the thresholds where a part fails.
import { createComponents } from '../../sim/damagecore.js';
import { G as GEO, toY, toZ } from './sr71geo.js';
import { nacY } from './sr71geo.js';

const K_EQ = 2, LB = 2.20462;
const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
// hit zones, model frame (x right, y up, -z forward; stations X in m from the nose: toZ(X))
const bl = GEO.NAC.bl, nY = X => toY(nacY(X)), cap = (x, Y0, X0, x1, Y1, X1, r) => ({ a: [x, Y0, toZ(X0)], b: [x1, Y1, toZ(X1)], r });
const NAC = (s, X0, X1, r = 0.8, dy = 0) => cap(s * bl, nY(X0) + dy, X0, s * bl, nY(X1) + dy, X1, r);
export const SR71_PARTS = [
  { id: 'engL', name: 'LEFT J58', w: 1.0, zones: [NAC(-1, 20.6, 28.2)], src: 'fig. 1-12 tach / EGT / FF / oil, FIRE light 28' },
  { id: 'engR', name: 'RIGHT J58', w: 1.0, zones: [NAC(1, 20.6, 28.2)], src: 'as engL' },
  { id: 'inletL', name: 'LEFT INLET (SPIKE / BYPASS)', w: 0.6, zones: [NAC(-1, 16.97, 20.4, 0.75)], src: 'fig. 1-12 spike / bypass indicators 1, 3, RESTART 50' },
  { id: 'inletR', name: 'RIGHT INLET (SPIKE / BYPASS)', w: 0.6, zones: [NAC(1, 16.97, 20.4, 0.75)], src: 'as inletL' },
  { id: 'fuel', name: 'FUEL TANKS (JP-7)', w: 1.5, zones: [cap(0, toY(2.0), 9.5, 0, toY(2.0), 27.5, 1.2), cap(-3.2, toY(1.6), 17, -3.2, toY(1.6), 25, 0.5), cap(3.2, toY(1.6), 17, 3.2, toY(1.6), 25, 0.5)], src: 'fig. 1-13 fuel quantity 11, tank pressure 30, LN2 15' },
  { id: 'hydA', name: 'A HYDRAULICS (FLIGHT CONTROLS)', w: 0.45, zones: [cap(-6.5, toY(1.55), 24, -6.5, toY(1.55), 29.5, 0.5)], src: 'fig. 1-12 A / B gauge 38' },
  { id: 'hydB', name: 'B HYDRAULICS (FLIGHT CONTROLS)', w: 0.45, zones: [cap(6.5, toY(1.55), 24, 6.5, toY(1.55), 29.5, 0.5)], src: 'as hydA' },
  { id: 'hydL', name: 'L HYDRAULICS (INLET / GEAR / BRAKES)', w: 0.4, zones: [NAC(-1, 21.5, 25, 0.45, -0.6)], src: 'fig. 1-12 L / R gauge 37' },
  { id: 'hydR', name: 'R HYDRAULICS (INLET / ALT BRAKES)', w: 0.4, zones: [NAC(1, 21.5, 25, 0.45, -0.6)], src: 'as hydL' },
  { id: 'elec', name: 'ELECTRICS (GENERATORS / BUSES)', w: 0.4, zones: [cap(-1.4, toY(1.9), 8.5, -1.4, toY(1.9), 11, 0.45), cap(1.4, toY(1.9), 8.5, 1.4, toY(1.9), 11, 0.45)], src: 'fig. 1-13 generator 23, battery / EMER AC BUS 18-19' },
  { id: 'sas', name: 'SAS / AUTOPILOT', w: 0.35, zones: [cap(0, toY(1.9), 11, 0, toY(1.9), 13.5, 0.5)], src: 'fig. 1-15 SAS channel lights 15, A/P OFF 1' },
  { id: 'ans', name: 'ASTRO-INERTIAL NAV (ANS)', w: 0.3, zones: [cap(0, toY(2.6), 9.2, 0, toY(2.6), 10.6, 0.45)], src: 'fig. 1-12 display mode ANS / attitude ref ANS 32, 39' },
  { id: 'recon', name: 'SENSORS (OBC / TEOC BAYS)', w: 0.5, zones: [cap(0, toY(1.95), 0.9, 0, toY(1.95), 4.5, 0.6), cap(-1.6, toY(1.85), 12, -1.6, toY(1.85), 16, 0.4), cap(1.6, toY(1.85), 12, 1.6, toY(1.85), 16, 0.4)], src: 'fig. 4-29 OBC POWER ON / FAIL' },
  { id: 'canopy', name: 'CANOPIES', w: 0.3, zones: [cap(0, toY(2.75), 5.3, 0, toY(2.8), 8.9, 0.45)], src: 'fig. 1-13 cabin altitude 40' },
  { id: 'gear', name: 'LANDING GEAR', w: 0.35, zones: [cap(-2.54, toY(1.3), 21.6, -2.54, toY(1.3), 23.8, 0.5), cap(2.54, toY(1.3), 21.6, 2.54, toY(1.3), 23.8, 0.5), cap(0, toY(1.3), 10.1, 0, toY(1.3), 11.1, 0.35)], src: 'fig. 1-13 gear lights 36, gear signal release 34' },
  { id: 'chute', name: 'DRAG CHUTE', w: 0.2, zones: [cap(0, toY(2.86), GEO.CHUTE_X - 0.8, 0, toY(2.86), GEO.CHUTE_X + 0.8, 0.4)], src: 'fig. 1-12 drag chute handle 8' },
  { id: 'airframe', name: 'AIRFRAME', w: 1.3, zones: [cap(-6, toY(1.58), 19, -6, toY(1.58), 23, 1.2), cap(6, toY(1.58), 19, 6, toY(1.58), 23, 1.2), cap(-3.6, toY(3.4), 27, -3.6, toY(4.5), 30, 0.5), cap(3.6, toY(3.4), 27, 3.6, toY(4.5), 30, 0.5)], src: 'structure: A.damage (overstress, overspeed)' },
];
// the annunciator panel (game layout; the legends are the systems the manual's figures give lights or gauges for):
// [legend, level 1 = caution amber / 2 = warning red]
export const SR71_ANNUNC = /** @type {[string, number][]} */ ([
  ['L GEN OUT', 1], ['R GEN OUT', 1], ['EMER BUS', 1], ['L OIL PRESS', 1], ['R OIL PRESS', 1],
  ['A HYD', 1], ['B HYD', 1], ['L HYD', 1], ['R HYD', 1], ['FLT CONT HYD', 2],
  ['FUEL QTY LOW', 1], ['TANK PRESS', 1], ['LN2 QTY LOW', 1], ['PITCH SAS', 1], ['ROLL SAS', 1],
  ['YAW SAS', 1], ['ANS FAIL', 1], ['OBC FAIL', 1], ['CANOPY UNSAFE', 1], ['CABIN ALT', 1],
  ['GEAR', 1], ['CHUTE', 1], ['L FUEL SHUTOFF', 1], ['R FUEL SHUTOFF', 1], ['STRUCT', 2],
]);

export function createSR71Damage(rng = Math.random) {
  const C = createComponents(SR71_PARTS, rng), h = C.hp;
  const D = {
    C, hp: h, fire: [0, 0], fireT: [0, 0], shutoff: [false, false], hydQ: { A: 1, B: 1, L: 1, R: 1 }, hydP: { A: 0, B: 0, L: 0, R: 0 },
    ln2: 1, tankP: 1, gen: [true, true], batt: 1, cabinAlt: 26000, oil: [1, 1], derich: [false, false], events: [], mods: null,
    caution: false, warning: false, cautionAck: false, warningAck: false, lit: new Set(),
    reset() { C.reset(); D.fire = [0, 0]; D.fireT = [0, 0]; D.shutoff = [false, false]; D.hydQ = { A: 1, B: 1, L: 1, R: 1 }; D.ln2 = 1; D.batt = 1; D.lit.clear(); D.cautionAck = D.warningAck = false; },
    // amount ~0.2 for a 23 mm-class hit; part: an id, a model-frame point, or nothing. An engine below 35 % may catch
    // fire; a holed tank with the nitrogen gone may too (the ullage is no longer inert).
    hit(amount, part, A) {
      const id = C.hit(amount, part);
      const k = id === 'engL' ? 0 : id === 'engR' ? 1 : -1;
      if (k >= 0 && h[id] < 0.35 && h[id] > 0 && !D.fire[k] && rng() < 0.5) D.ignite(k);
      if (id === 'fuel' && D.ln2 <= 0.02 && rng() < 0.3) D.ignite(rng() < 0.5 ? 0 : 1);
      if (id === 'airframe' && A) A.damage = Math.min(1.2, (A.damage || 0) + amount * 0.6);
      D.events.push({ e: 'hit', part: id });
      return id;
    },
    // an SA-2 class warhead's fragments: dir = model-frame unit vector toward the burst; power ~1 at the kill radius
    burst(dir, power, A) {
      const n = 3 + Math.round(rng() * 4), ids = C.burst(dir, 0.32 * power, n);
      for (const id of ids) { const k = id === 'engL' ? 0 : id === 'engR' ? 1 : -1; if (k >= 0 && h[id] < 0.35 && !D.fire[k] && rng() < 0.5) D.ignite(k); }
      if (A) A.damage = Math.min(1.2, (A.damage || 0) + 0.12 * power * (0.6 + rng() * 0.8));
      return ids;
    },
    ignite(k) { if (D.fire[k]) return; D.fire[k] = 1; D.fireT[k] = 0; D.events.push({ e: 'fire', k }); },
    // F: the EMERGENCY FUEL SHUTOFF for the burning engine (or, with no FIRE light, the left then the right): the
    // engine flames out; its fire, starved, goes out in a few seconds. Pressing it again re-opens that valve.
    shutoffToggle(k) { D.shutoff[k] = !D.shutoff[k]; D.events.push({ e: D.shutoff[k] ? 'shutoff' : 'shutoffOpen', k }); return D.shutoff[k]; },
    damaged() { return C.damaged() || D.fire[0] > 0 || D.fire[1] > 0; },
    repair(k = 1) { C.repair(k); if (k >= 1) { D.fire = [0, 0]; D.shutoff = [false, false]; D.hydQ = { A: 1, B: 1, L: 1, R: 1 }; D.ln2 = 1; D.batt = 1; D.cabinAlt = 0; } },
    // per frame (world dt): fires, leaks, nitrogen, hydraulic fluid, generators, and the effects into A.dm; returns events
    update(dt, A) {
      const ev = D.events; const out = ev.slice(); ev.length = 0;
      const e = A.eng, wind = A.mach > 0.5;
      h.airframe = clamp(1 - (A.damage || 0), 0, 1);
      // engine fires: eat the engine, the hydraulics in that nacelle, slowly the wing; out once the fuel is shut off
      for (let k = 0; k < 2; k++) {
        if (!D.fire[k]) continue;
        D.fireT[k] += dt; const eid = k ? 'engR' : 'engL', hid = k ? 'hydR' : 'hydL';
        h[eid] = Math.max(0, h[eid] - 0.03 * dt); h[hid] = Math.max(0, h[hid] - 0.012 * dt); h[k ? 'hydB' : 'hydA'] = Math.max(0, h[k ? 'hydB' : 'hydA'] - 0.004 * dt);
        A.damage = (A.damage || 0) + (D.fireT[k] > 60 ? 0.012 : 0.002) * dt;   // left burning a minute, the wing structure goes
        if ((D.shutoff[k] && rng() < dt / 4) || (h[eid] <= 0 && D.fireT[k] > 20 && !e[k].run && rng() < dt / 10)) { D.fire[k] = 0; out.push({ e: 'fireOut', k }); }
      }
      // engines: dead = flameout; shut off = no fuel
      for (let k = 0; k < 2; k++) {
        const eid = k ? 'engR' : 'engL';
        if (e[k].run && (h[eid] <= 0.04 || D.shutoff[k])) { e[k].run = false; out.push({ e: 'flameout', k, why: D.shutoff[k] ? 'shutoff' : 'damage' }); }
        if (e[k].start > 0 && (h[eid] <= 0.04 || D.shutoff[k])) e[k].start = 0;
        D.oil[k] = e[k].n > 0.3 ? clamp(h[eid] < 0.5 ? h[eid] * 1.6 : 1, 0, 1) : 0;
        D.derich[k] = e[k].run && e[k].egt > 860;
      }
      // fuel: holed tanks leak (kg/s of the world clock: the tanks drain at 1 / K_EQ of the real flow, as sr71fm does)
      const leak = h.fuel < 0.85 ? (0.85 - h.fuel) * 26 / K_EQ : 0;
      if (leak > 0 && A.fuel > 0) A.fuel = Math.max(0, A.fuel - leak * dt);
      D.leak = leak;
      // liquid nitrogen: pressurises and inerts the tanks as they empty; a holed tank vents it. ~3 h normally (INFERRED)
      D.ln2 = Math.max(0, D.ln2 - dt / (3 * 3600) * (1 + 10 * Math.max(0, 0.85 - h.fuel)));
      D.tankP = D.ln2 > 0.02 ? clamp(1.2 - (0.85 - Math.min(0.85, h.fuel)) * 1.4, 0.2, 1) : 0.1;
      // hydraulics: the pump runs on its engine (or the windmill at speed); a damaged system leaks its fluid away
      const turn = [e[0].n > 0.3 || (wind && h.engL > 0.05), e[1].n > 0.3 || (wind && h.engR > 0.05)];
      for (const [s, id, k] of /** @type {[string, string, number][]} */ ([['A', 'hydA', 0], ['B', 'hydB', 1], ['L', 'hydL', 0], ['R', 'hydR', 1]])) {
        if (h[id] < 0.6) D.hydQ[s] = Math.max(0, D.hydQ[s] - (0.6 - h[id]) * 0.08 * dt);
        D.hydP[s] = turn[k] && D.hydQ[s] > 0.05 && h[id] > 0.1 ? 3100 * (h[id] < 0.4 ? 0.75 : 1) : 0;
      }
      const ab = (D.hydP.A > 1500 ? 1 : 0) + (D.hydP.B > 1500 ? 1 : 0);
      // electrics: one generator on each engine; damage takes the left, then both
      D.gen = [h.elec > 0.5 && e[0].n > 0.5, h.elec > 0.25 && e[1].n > 0.5];
      const bus = D.gen[0] || D.gen[1];
      if (!bus) D.batt = Math.max(0, D.batt - dt / 1800);   // the battery and the emergency AC bus: ~30 min (UNVERIFIED)
      const power = bus || D.batt > 0;
      // SAS channels: the sensors and servos in the bay; the autopilot rides on them
      const sasPitch = h.sas > 0.3 && power, sasRoll = h.sas > 0.15 && power, sasYaw = h.sas > 0.6 && power;
      A.sas.pitch = sasPitch; A.sas.roll = sasRoll; A.sas.yaw = sasYaw;
      const apOk = h.sas > 0.4 && bus;
      if (A.ap.on && !apOk) { A.ap.on = false; out.push({ e: 'apOff' }); }
      const ansOk = h.ans > 0.15 && bus;
      if (A.ap.on && !ansOk && A.ap.roll === 'hdg') { A.ap.roll = 'att'; A.ap.bank = 0; out.push({ e: 'ansFail' }); }
      // canopy: cracked = drag and a cabin that will not hold pressure (the suits do); gone = a lot of drag
      const cabT = h.canopy < 0.5 ? A.altFt : 26000 * clamp(A.altFt / 80000, 0.1, 1);   // the cockpit holds ~26,000 ft at cruise (INFERRED)
      D.cabinAlt += (cabT - D.cabinAlt) * Math.min(1, dt * (h.canopy < 0.5 ? 0.5 : 0.05));
      // gear: L hydraulics lower it (the gear signal release / free fall is the alternate: slower); damaged = jammed
      const gearHyd = D.hydP.L > 1500;
      const brakes = gearHyd || D.hydP.R > 1500;
      D.mods = A.dm = {
        thrust: [0, 1].map(k => { const v = h[k ? 'engR' : 'engL']; return (v > 0.04 ? 0.35 + 0.65 * v : 0) * (D.derich[k] ? 0.85 : 1); }),
        egt: [0, 1].map(k => (1 - h[k ? 'engR' : 'engL']) * 140 + (D.fire[k] ? 120 : 0)),
        unstartHz: [0, 1].map(k => { const v = h[k ? 'inletR' : 'inletL']; return v < 0.8 ? (0.8 - v) * 0.04 : 0; }),
        spikeStuck: [0, 1].map(k => h[k ? 'inletR' : 'inletL'] < 0.4 || D.hydP[k ? 'R' : 'L'] < 1500),
        noRestart: [0, 1].map(k => h[k ? 'inletR' : 'inletL'] < 0.15),
        rate: ab === 2 ? 1 : ab === 1 ? 0.55 : 0.04,             // surface rate: both flight systems / one / none (they trail)
        gearRate: h.gear < 0.2 ? 0 : gearHyd ? 1 : 0.45,          // jammed / normal / alternate free fall
        gearTol: 0.55 + 0.45 * h.gear,                             // how hard a landing the gear takes
        chuteBad: h.chute < 0.4, brakes: brakes ? 1 : 0, steer: gearHyd || D.hydP.R > 1500,
        drag: (h.canopy < 0.15 ? 0.03 : h.canopy < 0.5 ? 0.004 : 0) + (1 - h.airframe) * 0.004 + (1 - Math.min(h.inletL, h.inletR)) * 0.002,
        reconK: h.recon < 0.2 || !bus ? 0 : 0.4 + 0.6 * h.recon,  // the cameras: strip width factor; 0 = OBC FAIL
        navErr: ansOk ? (1 - h.ans) * 0.25 : null,                // ANS bearing error (rad, game); null = no nav solution
        bus, power, apOk, ansOk, oil: D.oil, hydP: D.hydP,
      };
      // the lamps
      const L = D.lit; L.clear();
      if (!D.gen[0]) L.add('L GEN OUT'); if (!D.gen[1]) L.add('R GEN OUT'); if (!bus) L.add('EMER BUS');
      if (e[0].run && D.oil[0] < 0.5) L.add('L OIL PRESS'); if (e[1].run && D.oil[1] < 0.5) L.add('R OIL PRESS');
      for (const s of ['A', 'B', 'L', 'R']) if (D.hydP[s] < 1500 && (e[0].n > 0.3 || e[1].n > 0.3 || wind)) L.add(s + ' HYD');
      if (ab === 0 && !A.onGround) L.add('FLT CONT HYD');
      if (A.fuel * LB < 18000) L.add('FUEL QTY LOW'); if (D.tankP < 0.6) L.add('TANK PRESS'); if (D.ln2 < 0.15) L.add('LN2 QTY LOW');
      if (!sasPitch) L.add('PITCH SAS'); if (!sasRoll) L.add('ROLL SAS'); if (!sasYaw) L.add('YAW SAS');
      if (!ansOk) L.add('ANS FAIL'); if (A.dm.reconK === 0) L.add('OBC FAIL');
      if (h.canopy < 0.5 || A.canopy > 0.05 && !A.onGround) L.add('CANOPY UNSAFE'); if (D.cabinAlt > 30000) L.add('CABIN ALT');
      if (h.gear < 0.5 || (A.gearCmd !== Math.round(A.gear) && A.dm.gearRate === 0)) L.add('GEAR'); if (h.chute < 0.4) L.add('CHUTE');
      if (D.shutoff[0]) L.add('L FUEL SHUTOFF'); if (D.shutoff[1]) L.add('R FUEL SHUTOFF');
      if (h.airframe < 0.35) L.add('STRUCT');
      // master lights: a new caution / warning lights them until pushed (P.ack)
      const warn = D.fire[0] || D.fire[1] || L.has('FLT CONT HYD') || L.has('STRUCT'), caut = L.size > 0 || D.derich[0] || D.derich[1];
      const key = [...L].join('|') + (D.derich[0] ? 'D0' : '') + (D.derich[1] ? 'D1' : '');
      if (key !== D._key) { if (key.length > (D._key || '').length) { D.cautionAck = false; } D._key = key; }
      if (warn && !D._warn) D.warningAck = false; D._warn = !!warn;
      D.caution = caut && !D.cautionAck; D.warning = !!warn && !D.warningAck;
      return out;
    },
    ack() { D.cautionAck = true; D.warningAck = true; },
    // lamp states for the cockpit: legend -> 0 / 1 / 2
    lamp(legend) { const r = SR71_ANNUNC.find(a => a[0] === legend); return D.lit.has(legend) ? (r ? r[1] : 1) : 0; },
    // the HUD's caution line
    cautions() { const c = []; if (D.fire[0]) c.push('L FIRE'); if (D.fire[1]) c.push('R FIRE'); if (D.derich[0]) c.push('L DERICH'); if (D.derich[1]) c.push('R DERICH'); for (const l of D.lit) c.push(l); return c; },
  };
  return D;
}
