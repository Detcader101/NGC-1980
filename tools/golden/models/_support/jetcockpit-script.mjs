// The F/A-18A cockpit's update script (game/js/jetcockpit.js update(J, ctl, dt, S)), shared by the update golden
// (models/jetcockpit-update.mjs) and the drawing golden (models/canvas-jetcockpit.mjs).
// Each step: dt, the performance.now() clock (ms), the presses before the update, and the three arguments as plain
// data: J (the jet sim as the cockpit reads it: q, pos, vel and the scalars; heading() / attitude() / forward() are
// computed from q as airframe.js does), ctl (P.ctl) and S (jetplay.js hudState(hover); vectors as [x, y, z]; no
// S.drawMap: the moving map's world drawing is not the cockpit's).

const E = (n, egt, ff, nozzle, oil, thrust) => ({ n, egt, ff, nozzle, oil, thrust });
const ENG = E(0.88, 610, 0.42, 0.35, 45, 38000);
export const J0 = {
  att: [0.04, 0.6, 0], pos: [800, 1800, -2600], vel: [-95, 5, -150], tas: 178, eas: 160, mach: 0.53, nz: 1.0, nzMax: 1.3, alpha: 0.07,
  canopy: 0, canopyCmd: false, gear: 0, gearCmd: false, hookCmd: false, hook: 0, flapSel: 0, cas: true, casActive: true, pa: false,
  limiter: false, onGround: false, wire: null, trapWire: 0, cat: null, surf: { lef: 0.05, flap: 0, ail: 0.02, rud: -0.01, stab: -0.03, brake: 0 },
  eng: [ENG, ENG], fuel: 3600, mass: 15800, stores: { aam: [true, true], bomb: [true, true, false, true] }, gun: 115, launchBar: false,
};
export const C0 = { pitch: 0, roll: 0, yaw: 0, throttle: [0.75, 0.75], brakeL: 0, brakeR: 0 };
const RWR0 = { threats: [], locked: false, launch: false, laser: false };
export const S0 = {
  power: true, battPower: true, batt: true, apu: 'OFF', crank: -1, cautLights: [], ddiCautions: [], ufcOpt: [':T/R', ' RCV', ' A/A', ' X', ' Y'],
  flicker: false, mode: 'NAV', arm: true, agl: 1750, bingo: 3000, dmg: { fcsOk: true }, tgt: null, seeker: null, pipper: null, ccip: null,
  carrier: null, radar: { range: 2000, contacts: [] }, wpt: null, cautions: [], masterCaution: false, fire: [false, false], lights: false,
  pbrake: false, warn: null, hover: null, rwr: null, cm: { flare: 30, chaff: 30, queue: 0 }, ufc: null,
};
const j = o => ({ ...J0, ...o, surf: { ...J0.surf, ...(o.surf || {}) }, stores: { ...J0.stores, ...(o.stores || {}) } });
const c = o => ({ ...C0, ...o });
const s = o => ({ ...S0, ...o });
const K = (az, range, o = {}) => ({ az, range, ship: false, locked: false, alt: '12', ...o });
const CONTACTS = [K(0.1, 1500, { locked: true, alt: '15' }), K(-0.6, 900, { ship: true, alt: '--' }), K(0.9, 2400, { alt: '08' }), K(-0.2, 400)];
const T = (kind, brg, lock, locked, firing) => ({ kind, brg, lock, locked, firing });
const scope = (threats, o = {}) => ({ locked: threats.some(t => t.locked && t.kind !== 'M'), launch: threats.some(t => t.kind === 'M'), laser: threats.some(t => t.kind === 'L' && t.firing), threats, ...o });
const THREATS = [T('T', 0.5, 0.4, true, false), T('M', -1.2, 1, false, true), T('A', 2.5, 0.9, true, false), T('L', -2.9, 0.8, true, true), T('W', 1.4, 0.95, false, false), T('2', -0.3, 0.6, true, false)];
const CARRIER = (o = {}) => ({ pos: [1000, 18, -4800], dist: 2300, brg: 2.9, icls: { gs: -0.4, loc: 0.9 }, ...o });
const WPT = { name: 'ISLA DE PINOS', brg: 1.9, dist: 41000 };

export const steps = [
  { dt: 0.016, now: 1000, J: j({}), ctl: c({}), S: s({}) },
  { dt: 0.016, now: 1016, J: j({ att: [0.1, 0.4, 0.6], nz: 3.1, nzMax: 4.6, alpha: 0.14 }), ctl: c({ pitch: -0.5, roll: 0.7, yaw: 0.3, throttle: [1, 0.9] }),
    S: s({ mode: 'AA', seeker: { dir: [-0.5, 0.1, -0.86], locked: false }, tgt: { name: 'MIG-21', pos: [-200, 1900, -6000], range: 3500, lock: false, shoot: false }, pipper: [700, 1810, -3000],
      radar: { range: 2000, contacts: CONTACTS }, rwr: scope(THREATS.slice(0, 2)), masterCaution: true, cautLights: ['FUEL LO', 'L GEN'], ddiCautions: ['FUEL LO', 'L GEN', 'HYD 1A', 'ENG L OIL', 'FCS'], wpt: WPT }) },
  { dt: 0.033, now: 1049, press: ['ddiR:ENG', 'mc'], J: j({ att: [-0.05, -1.0, -0.3] }), ctl: c({ roll: -0.4 }),
    S: s({ mode: 'AA', seeker: { dir: [0.2, -0.05, -0.97], locked: true }, tgt: { name: 'SU-22 FITTER', pos: [900, 1780, -3800], range: 1100, lock: true, shoot: true }, pipper: [880, 1790, -3700], rwr: scope(THREATS), cm: { flare: 12, chaff: 7, queue: 2 } }) },
  { dt: 0.033, now: 1082, press: ['ampcd:MAP', 'ampcd:MAP+'], J: j({ att: [-0.3, 2.0, 0.2], vel: [60, -80, 120] }), ctl: c({}),
    S: s({ mode: 'AG', ccip: [900, 0, -2200], carrier: CARRIER(), wpt: WPT, rwr: scope(THREATS.slice(2)), cautLights: ['FUEL LO', 'L GEN'], radar: { range: 2000, contacts: CONTACTS }, tgt: { name: 'T-72 COLUMN', pos: [900, 0, -2400], range: 1900, lock: true, shoot: false } }) },
  { dt: 0.05, now: 1132, J: j({ att: [-0.2, 2.0, 0.1], vel: [60, -80, 120] }), ctl: c({}), S: s({ mode: 'AG', ccip: [5000, 0, 9000], warn: 'TERRAIN', rwr: scope(THREATS.slice(2), { }) }) },
  { dt: 0.05, now: 1182, press: ['ddiL:CHK', 'ddiR:FCS'], J: j({ att: [0.06, 2.9, 0.03], pos: [1000, 150, -4200], vel: [-8, -3.6, 65], tas: 66, eas: 65, mach: 0.19, alpha: 0.142, gear: 1, gearCmd: true, hookCmd: true, hook: 0.6, flapSel: 2, pa: true, surf: { flap: 1, lef: 0.6, brake: 0.3 } }),
    ctl: c({ throttle: [0.6, 0.6], yaw: 0.2 }), S: s({ carrier: CARRIER(), agl: 130, warn: 'PULL UP', masterCaution: true, cautLights: ['FCES'] }) },
  { dt: 0.016, now: 1198, J: j({ att: [0.03, 1.5, 0], pos: [1000, 18.6, -4700], vel: [0, 0, 0], tas: 0, eas: 0, mach: 0, alpha: 0.03, gear: 1, gearCmd: true, onGround: true, cat: { state: 'hold' }, launchBar: true, flapSel: 1, pa: true, canopy: 0.4, canopyCmd: true, surf: { flap: 0.5 } }),
    ctl: c({ brakeL: 1, brakeR: 0.6, throttle: [1, 1] }), S: s({ pbrake: true, lights: true, carrier: CARRIER({ icls: null }), agl: 0, ufc: 'CAT 1  HOLD', apu: 'READY', crank: 0, fire: [true, false], cautLights: ['CK SEAT', 'APU ACC'] }) },
  { dt: 0.016, now: 1214, J: j({ att: [-0.06, 1.5, 0], pos: [1000, 18.6, -4650], vel: [0, 0, -38], tas: 38, eas: 38, mach: 0.11, gear: 1, gearCmd: true, hookCmd: true, hook: 1, onGround: true, wire: { i: 1 }, trapWire: 2, alpha: 0.11, flapSel: 2, pa: true }),
    ctl: c({ brakeL: 0.2, brakeR: 0.2 }), S: s({ agl: 0, carrier: CARRIER(), ufc: 'WIRE 2', apu: 'START', crank: 1 }) },
  { dt: 0.016, now: 1230, J: j({ att: [0.2, 0.3, 0.05], alpha: 0.32, nz: 4.4, nzMax: 6.2, eas: 140, limiter: true, gear: 0.5, gearCmd: false, flapSel: 1, pa: true, surf: { flap: 0.2 } }), ctl: c({ pitch: -1 }),
    S: s({ flicker: true, avionics: 0.2, dmg: { fcsOk: false }, tgt: { name: 'BANDIT', pos: [800, 1800, 9000], range: 4100, lock: true, shoot: null }, radar: { range: 2000, contacts: CONTACTS }, hover: 'gear' }) },
  { dt: 0.016, now: 1246, J: j({ gear: 0.5, eas: 280 }), ctl: c({}), S: s({ flicker: true, hover: 'flaps', rwr: scope([], {}) }), press: ['ddiR:CHK', 'ddiL:SMS'] },
  { dt: 0.016, now: 1262, J: j({ gear: 0.5 }), ctl: c({}), S: s({ flicker: true, hover: 'jett', cm: { flare: 0, chaff: 3, queue: 0 }, rwr: scope([T('A', 0.2, 0.9, true, false)]), cautLights: ['FUEL LO', 'BATT SW', 'R GEN', 'GEN TIE', 'FCS HOT'] }) },
  { dt: 0.016, now: 1278, press: ['ddiL:FCS', 'ampcd:MAP-', 'ampcd:MAP-', 'ampcd:MAP-'], J: j({ fuel: 900, cas: false, casActive: false }), ctl: c({ throttle: null }),
    S: s({ flicker: true, hover: 'ampcd:MAP', ufcOpt: [':T/R', '', ' A/A'], cautLights: ['FUEL LO', 'BATT SW', 'R GEN'] }) },
  { dt: 0.016, now: 1400, J: j({ fuel: 900 }), ctl: c({}), S: s({ hover: 'eject', rwr: scope(THREATS), arm: false }) },
  { dt: 0.016, now: 1416, J: j({ fuel: 900 }), ctl: c({}), S: s({ power: false, battPower: false, batt: false, rwr: scope(THREATS) }) },
  { dt: 0.016, now: 1432, J: j({ fuel: 900 }), ctl: c({}), S: s({ power: false, battPower: false, batt: false }) },
  { dt: 0.016, now: 1448, J: j({ fuel: 900 }), ctl: c({}), S: s({ power: false, battPower: false, batt: false, ufc: 'WIRE 3' }) },
  { dt: 2.5, now: 3842, press: ['ddiL:ENG', 'ddiR:SMS'], J: j({ att: [0.5, -2.6, 1.4], eas: 520, mach: 1.6, pos: [-9000, 12000, 6000], vel: [250, 150, 300], tas: 520, nz: 7.3, nzMax: 7.5, alpha: -0.05, eng: [E(1.02, 900, 1.9, 0.9, 60, 70000), E(0.3, 200, 0.05, 0.1, 8, 1000)], stores: { aam: [false, true], bomb: [false, false, false, false] }, gun: 0 }),
    ctl: c({ pitch: 1, roll: -1, yaw: -1, throttle: [1.4, -0.2] }), S: s({ mode: 'AG', arm: false, agl: 12000, ccip: null }) },
  { dt: 0.016, now: 3858, J: j({ fuel: 200 }), ctl: c({}), S: s({ arm: false, mode: 'NAV', ufc: 'HELLO' }) },
  { dt: 0.016, now: 3874, press: ['ddiR:RDR'], J: j({ fuel: 200 }), ctl: c({}), S: s({ tgt: { name: 'TU-95 BEAR', pos: [700, 1800, -2500], range: 120, lock: false, shoot: false }, radar: { range: 2000, contacts: [] }, hover: 'nothing' }) },
  { dt: 0.016, now: 3890, J: j({ fuel: 200 }), ctl: c({}), S: s({}) },
];

/** The live arguments of update(J, ctl, dt, S) for a step (THREE: the vendored three.js). */
export function live(THREE, st) {
  const V = v => new THREE.Vector3(...v);
  const [pitch, yaw, roll] = st.J.att;
  const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(pitch, yaw, -roll, 'YXZ'));
  const _f = new THREE.Vector3(), _e = new THREE.Euler();
  const J = {
    ...st.J, q, pos: V(st.J.pos), vel: V(st.J.vel), eng: st.J.eng.map(e => ({ ...e })), surf: { ...st.J.surf }, stores: { aam: st.J.stores.aam.slice(), bomb: st.J.stores.bomb.slice() },
    forward(out = new THREE.Vector3()) { return out.set(0, 0, -1).applyQuaternion(J.q); },
    heading() { J.forward(_f); return Math.atan2(_f.x, -_f.z); },
    attitude() { _e.setFromQuaternion(J.q, 'YXZ'); return { pitch: _e.x, roll: -_e.z, yaw: _e.y }; },
  };
  delete J.att;
  const S = { ...st.S };
  if (S.tgt) S.tgt = { ...S.tgt, pos: V(S.tgt.pos) };
  if (S.seeker) S.seeker = { ...S.seeker, dir: V(S.seeker.dir) };
  if (S.pipper) S.pipper = V(S.pipper);
  if (S.ccip) S.ccip = V(S.ccip);
  if (S.carrier) S.carrier = { ...S.carrier, pos: V(S.carrier.pos) };
  if (S.cm) S.cm = { flare: S.cm.flare, chaff: S.cm.chaff, queue: Array(S.cm.queue).fill(1) };
  return { J, ctl: st.ctl, S };
}
/** The plain J of a step with its quaternion (what the Rust side reads). */
export function plainJ(THREE, st) {
  const [pitch, yaw, roll] = st.J.att;
  const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(pitch, yaw, -roll, 'YXZ'));
  const { att, ...rest } = st.J; void att;
  return { ...rest, q: [q.x, q.y, q.z, q.w], wire: !!st.J.wire, cat: st.J.cat ? st.J.cat.state : null };
}
