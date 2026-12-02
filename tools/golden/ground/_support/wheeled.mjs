// Shared by the wheeled-vehicle exporters (tools/golden/ground/vehiclefm.mjs, driver.mjs, damage.mjs):
//   - the instrumentation of vehiclefm.js (the closure's clutch impulse, substep, probe count, steering and throttle
//     commands and the persistent ground-query objects are read and written through S.__hidden; nothing in the
//     arithmetic changes);
//   - grounds described as data (`desc`) that the Rust tests rebuild exactly (native/crates/ngc-ground/tests/common);
//   - the recorded dice (Math.random replaced by a mulberry32 whose draws are logged in order);
//   - state snapshots: `inputs` (what a step reads), `full` (everything it writes), the damage model's state.
import { game, mulberry32 } from '../../lib.mjs';
import { instrument } from '../../air/_support/instrument.mjs';

instrument({
  'units/wheeled/vehiclefm.js': [['  S.reset([0, 0, 0], 0);\n  return S;\n}', `  S.__hidden = {
    get lamClutch() { return lamClutch; }, set lamClutch(v) { lamClutch = v; },
    get SUB() { return SUB; }, get PROBES() { return PROBES; },
    get steerC() { return steerC; }, get throttleCmd() { return throttleCmd; },
    gout, gout2, cout,
  };
  S.reset([0, 0, 0], 0);
  return S;
}`]],
});

export const FM = await game('units/wheeled/vehiclefm.js');
export const TY = await game('units/wheeled/tyre.js');
export const DR = await game('units/wheeled/driver.js');
export const DM = await game('units/wheeled/vehicledamage.js');
export const IX = await game('units/wheeled/index.js');
export const { M151 } = await game('units/wheeled/m151.js');
export const { M35 } = await game('units/wheeled/m35.js');
export const CIV = await game('units/wheeled/civilian.js');
export const SPECS = { m151: M151, m35: M35, landrover: CIV.LANDROVER, hilux: CIV.HILUX, beetle: CIV.BEETLE, lada: CIV.LADA };
const DEV = await import('../../../../game/dev/vehicle-ground.js');
const { SURF } = TY;

// ------------------------------------------------------------------------------------------------ dice
/** Math.random replaced for the whole export: a mulberry32 whose every draw is logged. take() returns the draws since the last take(). */
export function recordDice(seed) {
  const g = mulberry32(seed); let log = [];
  Math.random = () => { const v = g(); log.push(v); return v; };
  return { take() { const l = log; log = []; return l; } };
}

// ------------------------------------------------------------------------------------------------ grounds as data
/** Build the env a desc describes (the Rust tests build the same from the same desc). */
export function envOf(d) {
  const e = { g: d.g ?? 9.81, desc: d };
  if (d.wind) e.wind = d.wind;
  if (d.ambient !== undefined) e.ambient = d.ambient;
  const fill = (o, h, nx, ny, nz, surf) => { o.h = h; o.nx = nx; o.ny = ny; o.nz = nz; o.surf = surf; o.vx = d.vx ?? 0; o.vy = 0; o.vz = d.vz ?? 0; if (d.mu !== undefined) o.mu = d.mu; return o; };
  switch (d.kind) {
    case 'flat': e.ground = (x, z, o) => fill(o, d.h ?? 0, 0, 1, 0, d.surf); break;
    case 'grade': { const n = Math.hypot(d.grade, 1); e.ground = (x, z, o) => { const up = z < d.z0; return fill(o, up ? (d.z0 - z) * d.grade : 0, 0, up ? 1 / n : 1, up ? d.grade / n : 0, d.surf); }; break; }
    case 'tilt': e.ground = (x, z, o) => fill(o, -x * Math.tan(d.th), Math.sin(d.th), Math.cos(d.th), 0, d.surf); break;
    case 'pond': {
      const L = d.depth * 6, n = Math.hypot(1, 1 / 6);
      e.ground = (x, z, o) => { const t = d.z0 - z; const s = t > 0 && t < L; return fill(o, t <= 0 ? 0 : -Math.min(d.depth, t / 6), 0, s ? 1 / n : 1, s ? -(1 / 6) / n : 0, d.surf); };
      e.water = (x, z) => z < d.z0 ? 0 : -Infinity; break;
    }
    case 'split': e.ground = (x, z, o) => fill(o, 0, 0, 1, 0, (d.axis === 'x' ? x : z) > d.at ? d.b : d.a); break;
    case 'ledge': e.ground = (x, z, o) => { const s = x > 0 && z < -3 && z > -3.9; return fill(o, s ? 0.2 : 0, 0, 1, 0, SURF.dirt); }; break;
    case 'step': e.ground = (x, z, o) => fill(o, z < -3.0 ? 0.457 : 0, 0, 1, 0, SURF.tarmac); break;
    case 'lumpy': return Object.assign(IX.makeTerrainEnv({ height: (x, z) => 0.3 * Math.sin(x / 9) * Math.cos(z / 11), surface: (x, z) => Math.abs(z) < 25 ? 'tarmac' : 'dirt', g: d.g }), { desc: d });
    case 'devground': return DEV.makeEnv({ g: d.g, desc: d });
    case 'wall': {   // flat ground and a wall: x > d.at is solid (normal -x), mu 0.4 when d.mu2 is unset
      e.ground = (x, z, o) => fill(o, 0, 0, 1, 0, d.surf);
      e.collide = (x, y, z, r, o) => { const depth = x + r - d.at; if (depth <= 0) return null; o.depth = depth; o.nx = -1; o.ny = 0; o.nz = 0; o.vx = o.vy = o.vz = 0; if (d.cmu !== undefined) o.mu = d.cmu; else delete o.mu; o.id = 'wall'; return o; };
      break;
    }
    default: throw new Error('envOf: ' + d.kind);
  }
  return e;
}
export const flat = (surf = SURF.tarmac, o = {}) => envOf({ kind: 'flat', surf, ...o });

// ------------------------------------------------------------------------------------------------ snapshots
const v = a => [a[0], a[1], a[2]];
const nn = x => x === undefined ? null : x;
const evs = list => list.map(e => JSON.parse(JSON.stringify(e)));
/** What a step reads (the rest is recomputed before it is used). */
export function inputs(S) {
  const H = S.__hidden, e = S.eng;
  return {
    pos: v(S.pos), q: [...S.q], vel: v(S.vel), w: v(S.w), L: v(S.L), cgw: v(S.cgw), cgb: v(S.cgb), massNow: S.massNow, I: v(S.I), loadKg: S.loadKg,
    gear: S.gear, range: S.range, shiftT: S.shiftT, speed: S.speed, up: v(S.up), fwdv: v(S.fwdv),
    eng: { running: e.running, crank: e.crank, misfire: e.misfire, wet: e.wet, seized: e.seized, hydrolock: e.hydrolock, boost: e.boost, temp: e.temp, runT: nn(e.runT), rpm: e.rpm },
    fuelL: S.fuelL, airPsi: S.airPsi, battery: S.battery, horn: S.horn, lights: S.lights, odometer: S.odometer, tripFuel: S.tripFuel,
    acc: v(S._acc), t: S._t, evCool: { ...S._evCool }, mods: { power: S.mods.power, brake: S.mods.brake, steer: nn(S.mods.steer), pull: nn(S.mods.pull), drive: nn(S.mods.drive) },
    lastUp: S._lastUp, lastBrake: nn(S._lastBrake), wetBrakes: nn(S._wetBrakes), between: evs(S._between),
    sub: H.SUB, probes: H.PROBES, lamClutch: H.lamClutch, goutMu: nn(H.gout.mu), gout2Mu: nn(H.gout2.mu), sw: [...S.solver.w],
    wheels: S.wheels.map(W => ({ s: W.s, sv: W.sv, penPrev: W.penPrev, contact: W.contact, Fbx: W.Fbx, spin: W.spin, ux: W.ts.ux, uy: W.ts.uy, sink: W.ts.sink, plow: W.ts.plow, flat: W.ts.flat,
      // outputs a wheel in the air keeps from its last contact (not read by the step, compared after it)
      camber: W.camber, toe: nn(W.toe), vx: W.vx, vy: W.vy, bull: W.ts.bull, kappa: W.ts.kappa, alpha: W.ts.alpha, mu: W.ts.mu, crr: W.ts.crr, tslide: W.ts.slide, slipV: W.ts.slipV, pressure: W.ts.pressure })),
    dmg: S.dmg ? dmgState(S.dmg) : null,
  };
}
const TS = ['ux', 'uy', 'sink', 'plow', 'bull', 'kappa', 'alpha', 'Fx', 'Fy', 'slide', 'mu', 'crr', 'slipV', 'pressure', 'flat'];
const WN = ['s', 'sv', 'penPrev', 'N', 'Fz', 'Fs', 'Fd', 'Fbx', 'Fjack', 'steer', 'spin', 'omega', 'surf', 'muScale', 'camber', 'cx', 'cy', 'cz', 'vx', 'vy', 'rEff', 'slide', 'depthW', 'brakeT',
  'Hx', 'Hy', 'Hz', 'Cx', 'Cy', 'Cz', 'nx', 'ny', 'nz', 'gvx', 'gvy', 'gvz', 'toe', 'tq'];
const WB = ['contact', 'wasContact', 'air', 'pt'];
/** Everything a step writes. */
export function full(S) {
  const H = S.__hidden, e = S.eng, o = inputs(S);
  Object.assign(o.eng, { thr: e.thr, tq: e.tq, tqInd: e.tqInd, power: e.power, fuelFlow: e.fuelFlow, oilP: e.oilP, starter: e.starter, smoke: e.smoke, load: e.load, governed: e.governed, fric: nn(e.fric) });
  Object.assign(o, {
    fwd: S.fwd, lock: S.lock, kit: S.kit, clutchEng: S.clutchEng, genOn: S.genOn, amps: S.amps, kmh: S.kmh, slipMax: S.slipMax, yawRate: S.yawRate, latG: S.latG, lonG: S.lonG,
    roll: S.roll, pitch: S.pitch, heading: S.heading, inWater: S.inWater, depth: S.depth, hullContact: S.hullContact, onGround: S.onGround, upsideDown: S.upsideDown, contactForce: S.contactForce,
    clutchTq: nn(S.clutchTq), spragTq: nn(S.spragTq), steerC: H.steerC, throttleCmd: H.throttleCmd,
  });
  o.wheels = S.wheels.map(W => { const r = {}; for (const k of WN) r[k] = nn(W[k]); for (const k of WB) r[k] = !!W[k]; r.ts = {}; for (const k of TS) r.ts[k] = W.ts[k]; return r; });
  return o;
}
export function dmgState(D) {
  const s = D.state;
  return {
    engine: s.engine, oil: s.oil, coolant: s.coolant, fuelTank: s.fuelTank, battery: s.battery, radiator: s.radiator, gearbox: s.gearbox, steering: s.steering, brakes: s.brakes, brakeLeak: s.brakeLeak, pull: s.pull,
    oilLeak: s.oilLeak, coolLeak: s.coolLeak, fuelLeak: s.fuelLeak, fire: s.fire, fireT: s.fireT, wrecked: s.wrecked, cause: s.cause, overheatT: s.overheatT,
    tyres: s.tyres.map(t => ({ ...t })), seats: s.seats.map(x => ({ ...x })),
  };
}
/** Paths of the negative zeros in a value (JSON drops the sign; the Rust test puts it back). */
export function negz(x, path = '', out = []) {
  if (typeof x === 'number') { if (Object.is(x, -0)) out.push(path); }
  else if (Array.isArray(x)) x.forEach((y, i) => negz(y, path ? `${path}.${i}` : `${i}`, out));
  else if (x && typeof x === 'object') for (const k of Object.keys(x)) negz(x[k], path ? `${path}.${k}` : k, out);
  return out;
}
export const ctlOf = c => JSON.parse(JSON.stringify(c));
