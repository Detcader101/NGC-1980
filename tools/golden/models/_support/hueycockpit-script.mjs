// The UH-1H cockpit's update script (game/js/hueycockpit.js update(H, dt, S)), shared by the cockpit golden
// (models/hueycockpit.mjs: transforms, lamps, what the gauges were told) and the drawing golden
// (models/canvas-hueycockpit.mjs: every canvas's tape). Each step: dt, the performance.now() clock it runs at (ms),
// an optional press(id), the cockpit's world frame, and the panel snapshot S (main.js heliPanel()).
// The panel clocks read the wall clock (new Date()): both exporters fix it at 10:08:30 local time (CLOCK).
export const CLOCK = [10, 8, 30];

export const sw0 = { bat: true, gen: true, inv: true, engine: true, gov: 'AUTO', hyd: true, trim: true, light: false, sas: true, lowrpm: true, starter: false };
export const S0 = {
  ias: 0, alt: 30, vsi: 0, pitch: 0.02, roll: 0, hdg: 0.3, slip: 0, turn: 0, agl: 1.5, landed: true,
  nr: 1, n2: 1, n1: 0.7, torque: 12, egt: 480, engOilP: 85, engOilT: 60, xmsnOilP: 55, xmsnOilT: 50,
  fuelLb: 1100, fuelPct: 80, volts: 27.5, amps: 40, ac: true, hydPsi: 1000, throttle: 1, cautions: [], masterCaution: false, rpmWarn: false, fire: false,
  hover: null, avionics: 1, vrs: 0, stall: 0, rwr: null, cm: null, sw: { ...sw0 }, ctl: { cx: 0, cy: 0, pedal: 0, coll: 0.1 },
};
export const st = (o, sw = {}, ctl = {}) => ({ ...S0, ...o, sw: { ...sw0, ...sw }, ctl: { ...S0.ctl, ...ctl } });
export const rwr = (locked, launch, laser) => ({ locked, launch, laser, threats: [] });

/** The steps, given heli.js CAPTIONS (step 6 lights the first six). */
export const steps = CAPTIONS => [
  { dt: 0.016, now: 1000, S: st({}) },
  { dt: 0.016, now: 1016, S: st({ ias: 45, alt: 320, vsi: 650, pitch: -0.08, roll: 0.25, hdg: 1.2, slip: 0.3, turn: 0.05, agl: 90, torque: 38, egt: 590, n1: 0.9 }, {}, { cx: 0.3, cy: -0.4, pedal: 0.5, coll: 0.55 }) },
  { dt: 0.05, now: 1066, press: 'mc', S: st({ ias: 80, alt: 1250, vsi: -1800, pitch: 0.1, roll: -0.4, hdg: -2.5, slip: -0.8, turn: -0.09, agl: 400, cautions: ['GOV EMER', 'XMSN OIL HOT'], masterCaution: true }, { gov: 'EMER', light: true }, { cx: -0.6, cy: 0.7, pedal: -1, coll: 0.9 }) },
  { dt: 0.033, now: 1099, S: st({ ias: 125, alt: 4200, vsi: 3500, agl: 1600, rpmWarn: true, fire: true, rwr: rwr(true, false, false), cautions: ['ENGINE OIL PRESS'] }, { bat: false, hyd: false }, { coll: 0.2 }), frame: [10, 20, -30, 0.1, 0.7, -0.05] },
  { dt: 0.1, now: 1250, press: 'starter', S: st({ volts: 15, ac: false, rwr: rwr(false, true, true), avionics: 0.3, nr: 0.4, n2: 0.35, n1: 0.15, throttle: 0.2, agl: 0.5 }, { inv: false, engine: false, starter: true, trim: false, sas: false, lowrpm: false }, { cx: 0.1, cy: 0.1 }), frame: [10, 20, -30, 0.1, 0.7, -0.05] },
  { dt: 0.1, now: 1450, press: 'fire', S: st({ volts: 11, ac: false, rwr: rwr(false, true, false), avionics: 0.35, fire: true, hover: 'bat' }, { gen: false }), frame: [-5, 2, 8, -0.2, 2.1, 0.3] },
  { dt: 0.25, now: 1700, S: st({ volts: 24, ac: true, hover: 'mc', masterCaution: true, cautions: CAPTIONS.slice(0, 6) }, { light: true }, { pedal: 0.25 }) },
  { dt: 0.016, now: 1716, S: st({ hover: 'sight', avionics: 0.39, alt: -20, ias: -5, vsi: -5000 }) },
  { dt: 0.0, now: 1716, S: st({ hover: 'nothing' }) },
  { dt: 1.5, now: 3216, S: st({ ias: 200, alt: 15000, vsi: 9000, egt: 1200, torque: 70, n1: 1.1, agl: 140 }, {}, { cx: 1, cy: 1, pedal: 1, coll: 1 }) },
  { dt: 0.016, now: 3232, S: st({}) },
  { dt: 0.016, now: 3248, S: st({ hover: 'starter' }, { starter: false }) },
];
