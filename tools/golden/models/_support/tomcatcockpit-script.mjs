// The F-14A cockpit's update script (game/js/units/air/tomcatcockpit.js update(A, ctl, dt, S)), shared by the update
// golden (models/tomcatcockpit-update.mjs: transforms, lamps, the gear handle's light, the hover frame, the RIO's head
// pose) and the drawing golden (models/canvas-tomcatcockpit.mjs: every canvas's tape).
// Each step: dt, the performance.now() clock it runs at (ms), an optional press(id), and the three arguments as plain
// data: A (the airframe as the cockpit reads it: q, pos, vel and the scalars; attitude() / heading() are computed from
// q as airframe.js does), ctl (P.ctl) and S (tomcatplay.js hudState(hover); vectors as [x, y, z]).
// The clocks read the wall clock (new Date()): both exporters fix it at 10:08:30 local time (CLOCK).
export const CLOCK = [10, 8, 30];

const E = (n, egt, ff, ab, nozzle, oil) => ({ n, egt, ff, ab, nozzle, oil });
const ENG = E(0.92, 640, 0.55, 0, 0.42, 48);
// the airframe: q from (pitch, yaw, roll) as the YXZ Euler airframe.js reads back (roll + = right wing down)
export const A0 = {
  att: [0.05, 0.4, 0], pos: [1200, 1500, -3400], vel: [-72, 6, -166], tas: 181, eas: 168, mach: 0.55, nz: 1.0, alpha: 0.09,
  sweep: 32, surf: { flap: 0, lef: 0 }, eng: [ENG, ENG], gear: 0, gearCmd: false, hookCmd: false, hook: 0, flapSel: false,
  canopy: 0, canopyCmd: false, onGround: false, wire: null, trapWire: 0, cat: null, fuel: 5200,
};
export const C0 = { pitch: 0, roll: 0, yaw: 0, throttle: [0.82, 0.82], brakeL: 0, brakeR: 0 };
export const SS0 = { thrOff: [false, false], crank: 'OFF', gen: [true, true], gens: [true, true], cranking: [null, null], bus: true, ess: true };
export const S0 = {
  seat: 0, power: true, ess: true, ss: SS0, sasCh: [true, true, true], sas: true, dump: false, flicker: false, avionics: 1,
  mode: 'CRUISE', arm: false, wpn: 'SW', count: 2, agl: 1480, bingo: 3000, tgt: null, seeker: null, pipper: null,
  carrier: null, tracks: [], lock: false, tidRange: 4000, wpt: null, cautions: [], masterCaution: false, fire: [false, false],
  lights: false, pbrake: false, hover: null, sweep: { mode: 'AUTO', cmd: 32, handle: 20, thumb: 0 }, afcs: 'OFF',
  hsdMode: 'NAV', gmax: 1.4, gmin: 0.6, rwr: [], rwrLaunch: false, cm: { flare: 30, chaff: 30 }, wheels: false,
  altLow: false, shaker: 0, stallCue: null, stbyOff: false,
};
const a = o => ({ ...A0, ...o, surf: { ...A0.surf, ...(o.surf || {}) } });
const c = o => ({ ...C0, ...o });
const s = (o, ss = {}) => ({ ...S0, ...o, ss: { ...SS0, ...ss } });
const trk = (n, brg, range, az, o = {}) => ({ n, brg, range, az, ship: false, vrel: { hdg: brg + 2.6, spd: 210 }, alt: '180', name: 'MIG-23', hooked: false, locked: false, ...o });
const TRACKS = [trk(3, 0.55, 21000, 0.15, { hooked: true, name: 'MIG-23 FLOGGER' }), trk(7, 0.1, 9000, -0.3, { ship: true, alt: '--', name: 'KIROV' }), trk(12, 1.4, 52000, 1.0, { alt: '310' }), trk(41, -0.4, 2600, -0.8, { name: 'SU-22' })];
const RWR = [{ brg: 0.6, r: 0.4, sym: '23', lock: true, launch: false }, { brg: -2.2, r: 0.9, sym: 'S', lock: false, launch: false }, { brg: 2.9, r: 0.1, sym: 'M', lock: false, launch: true }];
const CARRIER = (o = {}) => ({ pos: [1500, 18, -5200], dist: 1840, brg: 2.95, icls: { gs: 0.6, loc: -1.2 }, ...o });
const WPT = { name: 'ISLA DE LA JUVENTUD', brg: -1.1, dist: 38000 };

export const steps = [
  { dt: 0.016, now: 1000, A: a({}), ctl: c({}), S: s({}) },
  { dt: 0.016, now: 1016, A: a({ att: [0.09, 0.5, 0.52], nz: 2.6, alpha: 0.16 }), ctl: c({ pitch: -0.4, roll: 0.6, yaw: 0.2, throttle: [0.9, 0.95] }),
    S: s({ mode: 'A/A', arm: true, wpn: 'SW', seeker: { dir: [-0.42, 0.05, -0.9], locked: false }, tgt: { pos: [-400, 1650, -6200], range: 3100, lock: false, shoot: null },
      tracks: TRACKS, rwr: RWR, rwrLaunch: true, masterCaution: true, cautions: ['L GEN', 'WING SWEEP', 'START VALVE', 'BINGO'], shaker: 0.4, gmax: 4.2, gmin: -0.6, wpt: WPT }) },
  { dt: 0.033, now: 1049, press: 'mc', A: a({ att: [-0.12, -1.2, -0.7], nz: 5.5, alpha: 0.2, sweep: 55 }), ctl: c({ pitch: -0.9, roll: -0.8, throttle: [1, 1] }),
    S: s({ mode: 'A/A', arm: true, wpn: 'SP', count: 2, tgt: { pos: [-900, 1450, -4000], range: 2400, lock: true, shoot: true }, afcs: 'ATT', tracks: TRACKS, lock: true, carrier: CARRIER({ icls: null }), masterCaution: true, cautions: ['WING SWEEP'], sweep: { mode: 'AUTO', cmd: 58, handle: 20, thumb: 0 } }) },
  { dt: 0.033, now: 1082, A: a({ att: [0.02, 0.8, 0.1], nz: 3.2, eas: 260, mach: 0.82 }), ctl: c({ pitch: -0.2 }),
    S: s({ mode: 'A/A', arm: true, wpn: 'GUN', count: 675, pipper: [1100, 1520, -3600], tgt: { pos: [1050, 1530, -3900], range: 760, lock: true, shoot: true }, wheels: true,
      sweep: { mode: 'EMER', cmd: 45, handle: 45, thumb: 0 }, fire: [true, false], hsdMode: 'TID', tracks: TRACKS, cautions: ['R FUEL PRESS', 'HOOK', 'LADDER'] }) },
  { dt: 0.05, now: 1132, A: a({ att: [-0.2, 2.2, -0.3], vel: [120, -60, 90] }), ctl: c({}),
    S: s({ mode: 'A/G', pipper: [1300, 1100, -3000], flicker: true, avionics: 0.3, afcs: 'ALT', hsdMode: 'TID', tracks: TRACKS, carrier: CARRIER(), wpt: WPT }) },
  { dt: 0.05, now: 1182, A: a({ att: [-0.05, 3.0, 0.02], pos: [1480, 160, -3600], vel: [-10, -3.5, 68], tas: 69, eas: 68, mach: 0.2, alpha: 0.183, gear: 1, gearCmd: true, hookCmd: true, hook: 0.5, flapSel: true, surf: { flap: 1, lef: 1 }, sweep: 20 }),
    ctl: c({ throttle: [0.7, 0.7], yaw: -0.3 }), S: s({ mode: 'LDG', carrier: CARRIER(), agl: 140, wpt: WPT, sweep: { mode: 'AUTO', cmd: 20, handle: 20, thumb: 0 } }) },
  { dt: 0.016, now: 1198, A: a({ att: [0.03, 1.5, 0], pos: [1500, 18.6, -5100], vel: [0, 0, 0], tas: 0, eas: 0, mach: 0, nz: 1, alpha: 0.03, gear: 1, gearCmd: true, onGround: true, cat: { state: 'hold' }, canopy: 0.5, canopyCmd: true, sweep: 20 }),
    ctl: c({ brakeL: 1, brakeR: 0.5, throttle: [1, 1] }), S: s({ mode: 'T.O.', pbrake: true, lights: true, carrier: CARRIER({ icls: null }), agl: 0 }) },
  { dt: 0.016, now: 1214, A: a({ att: [-0.06, 1.5, 0], pos: [1500, 18.6, -5050], vel: [0, 0, -40], tas: 40, eas: 40, mach: 0.12, gear: 1, gearCmd: true, hookCmd: true, hook: 1, onGround: true, wire: { i: 2 }, trapWire: 3, alpha: 0.12, sweep: 20 }),
    ctl: c({ brakeL: 0.3, brakeR: 0.3 }), S: s({ mode: 'T.O.', agl: 0, carrier: CARRIER() }) },
  { dt: 0.016, now: 1230, A: a({ att: [0.35, 0.3, 0.05], alpha: 0.3, nz: 3.6, eas: 120, mach: 0.3, pos: [1200, 60, -3400] }), ctl: c({ pitch: -1 }),
    S: s({ stallCue: 'STALL', agl: 60, altLow: true, shaker: 0.9, afcs: 'ATT', sweep: { mode: 'MAN', cmd: 26, handle: 20, thumb: -1 }, cautions: ['L INLET', 'R INLET', 'PITCH STAB', 'AUTO PILOT'], masterCaution: true }) },
  { dt: 0.016, now: 1246, A: a({}), ctl: c({}), S: s({ power: false, ess: false, masterCaution: true, cautions: ['L GEN', 'R GEN'] }, { bus: false, ess: false }) },
  { dt: 0.016, now: 1262, A: a({ att: [0.1, -0.3, -0.2] }), ctl: c({}), S: s({ flicker: true, avionics: 0.2, mode: 'CRUISE', stbyOff: true }) },
  { dt: 0.016, now: 1278, A: a({ att: [0.0, 0.0, 0.0], sweep: 44 }), ctl: c({ throttle: [0, 0.3] }),
    S: s({ hover: 'gear', afcs: 'ALT', sweep: { mode: 'MAN', cmd: 48, handle: 20, thumb: 1 }, dump: true, sasCh: [true, false, true] }, { crank: 'L', thrOff: [true, false], gen: [false, true] }) },
  { dt: 0.016, now: 1294, A: a({ gear: 0.5, gearCmd: true, hook: 0.3 }), ctl: c({}), S: s({ hover: 'thrL', sweep: { mode: 'OVER', cmd: 75, handle: 75, thumb: -1 } }, { crank: 'R' }) },
  { dt: 0.016, now: 1310, A: a({ gear: 0.01 }), ctl: c({}), S: s({ hover: 'emerAft', sweep: { mode: 'STUCK', cmd: 30, handle: 20, thumb: 0 } }) },
  // the RIO's seat: TID / DDD, his gauges, the hit boxes of his seat
  { dt: 0.016, now: 1326, press: 'rio:rng+', A: a({}), ctl: c({}), S: s({ seat: 1, tracks: TRACKS, lock: false, tidRange: 8000, hover: 'rio:launch', arm: true, wpn: 'PH', cm: { flare: 29, chaff: 30 } }) },
  { dt: 0.016, now: 1342, A: a({ att: [0.1, 0.9, 0.3] }), ctl: c({}), S: s({ seat: 1, tracks: TRACKS.map((t, i) => i === 0 ? { ...t, locked: true } : t), lock: true, tidRange: 8000, rwr: RWR, rwrLaunch: true, cm: { flare: 29, chaff: 28 } }) },
  { dt: 0.016, now: 1358, A: a({}), ctl: c({}), S: s({ seat: 1, tracks: TRACKS, flicker: true, avionics: 0.25, tidRange: 16000, hover: 'mc', sweep: { mode: 'EMER', cmd: 60, handle: 60, thumb: 0 } }) },
  { dt: 0.016, now: 1374, A: a({}), ctl: c({}), S: s({ seat: 1, tracks: TRACKS, flicker: true, avionics: 0.25, tidRange: 16000, carrier: CARRIER() }) },
  { dt: 0.016, now: 1390, A: a({}), ctl: c({}), S: s({ seat: 1, power: false, ess: false, tracks: TRACKS, cautions: ['L GEN', 'R GEN', 'LADDER'] }, { bus: false, ess: false }) },
  { dt: 0.016, now: 1406, press: 'rio:rng-', A: a({}), ctl: c({}), S: s({ seat: 1, tracks: [], tidRange: 0, cm: { flare: 3, chaff: 0 } }) },
  { dt: 0.016, now: 1422, A: a({ eas: 400, mach: 1.4 }), ctl: c({}), S: s({ seat: 1, tracks: TRACKS.map((t, i) => i === 0 ? { ...t, locked: true } : t), lock: true, tidRange: 0, wpn: 'SP' }) },
  { dt: 0.016, now: 1438, A: a({}), ctl: c({}), S: s({ seat: 1, tracks: TRACKS, tidRange: 0, wpn: 'SW', ess: false }, { ess: false }) },
  // back to the front seat: big steps (the RIO's head looks out at t % 14 in 6..8 and 10..12), extremes
  { dt: 5.8, now: 7238, A: a({ att: [0.3, -2.9, 1.2], eas: 460, mach: 1.9, pos: [-8000, 15000, 9000], vel: [300, 120, 380], tas: 500, nz: 7.8, alpha: -0.1, sweep: 68, eng: [E(1.04, 1050, 2.1, 0.9, 0.95, 62), E(1.03, 1030, 2.0, 0.6, 0.9, 61)] }),
    ctl: c({ pitch: 1, roll: -1, yaw: 1, throttle: [1.2, -0.1] }), S: s({ mode: 'A/A', wpn: 'PH', count: 0, tgt: { pos: [-8000, 15100, 8000], range: 1200, lock: false, shoot: false }, gmax: 8, gmin: -2, agl: 15000, cm: { flare: 0, chaff: 0 } }) },
  { dt: 4.0, now: 11238, A: a({ att: [-0.6, 1.0, -2.5], pos: [0, -30, 0], vel: [0, -120, -20], eas: -10, mach: 0.03, nz: -2.5, alpha: 0.6, sweep: 10, eng: [E(0, 0, 0, 0, 0, 0), E(0.2, 200, 0.05, 0, 0.1, 5)] }),
    ctl: c({ throttle: null }), S: s({ cautions: ['L OIL PRESS', 'R OIL PRESS', 'L OIL HOT', 'R OIL HOT', 'HYD PRESS', 'EMERG GEN', 'TRANS/RECT', 'CADC', 'FUEL LEAK', 'FUEL LOW', 'CANOPY', 'SPD BRK', 'LAUNCH BAR'], masterCaution: true, fire: [true, true], agl: 0, flicker: true, avionics: 0.3 }) },
  { dt: 0.016, now: 11254, A: a({ fuel: 600 }), ctl: c({}), S: s({ hover: 'canopy', bingo: 0, lights: true, power: false }, { bus: false }) },
  { dt: 0.016, now: 11270, A: a({ fuel: 600 }), ctl: c({}), S: s({ hover: 'hud:LDG', mode: 'LDG' }) },
  { dt: 0.016, now: 11286, A: a({ fuel: 600, gear: 0.995, gearCmd: true, alpha: 0.2 }), ctl: c({}), S: s({ mode: 'T.O.', cautions: ['L GEN', 'R OIL HOT', 'HYD PRESS', 'WING SWEEP', 'BINGO', 'START VALVE', 'LADDER', 'SPD BRK', 'LAUNCH BAR'] }) },
  { dt: 0.016, now: 12250, A: a({ fuel: 600, gear: 0.995, gearCmd: true, alpha: 0.05 }), ctl: c({}), S: s({ mode: 'T.O.', hover: 'nothing', rwr: RWR, rwrLaunch: true, flicker: true, avionics: 0.3 }) },
];

/** The live arguments of update(A, ctl, dt, S) for a step (THREE: the vendored three.js). */
export function live(THREE, st) {
  const V = v => new THREE.Vector3(...v);
  const [pitch, yaw, roll] = st.A.att;
  const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(pitch, yaw, -roll, 'YXZ'));
  const _f = new THREE.Vector3(), _e = new THREE.Euler();
  const A = {
    ...st.A, q, pos: V(st.A.pos), vel: V(st.A.vel), eng: st.A.eng.map(e => ({ ...e })), surf: { ...st.A.surf },
    forward(out = new THREE.Vector3()) { return out.set(0, 0, -1).applyQuaternion(A.q); },
    heading() { A.forward(_f); return Math.atan2(_f.x, -_f.z); },
    attitude() { _e.setFromQuaternion(A.q, 'YXZ'); return { pitch: _e.x, roll: -_e.z, yaw: _e.y }; },
  };
  delete A.att;
  const S = { ...st.S };
  if (S.tgt) S.tgt = { ...S.tgt, pos: V(S.tgt.pos) };
  if (S.seeker) S.seeker = { ...S.seeker, dir: V(S.seeker.dir) };
  if (S.pipper) S.pipper = V(S.pipper);
  if (S.carrier) S.carrier = { ...S.carrier, pos: V(S.carrier.pos) };
  return { A, ctl: st.ctl, S };
}
/** The plain A of a step with its quaternion (what the Rust side reads). */
export function plainA(THREE, st) {
  const [pitch, yaw, roll] = st.A.att;
  const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(pitch, yaw, -roll, 'YXZ'));
  const { att, ...rest } = st.A; void att;
  return { ...rest, q: [q.x, q.y, q.z, q.w], wire: !!st.A.wire, cat: st.A.cat ? st.A.cat.state : null };
}
