// The SR-71A cockpit's update script (game/js/units/air/sr71cockpit.js update(A, inp, dt, extra)), shared by the
// update golden (models/sr71cockpit-update.mjs) and the drawing golden (models/canvas-sr71cockpit.mjs). Each step: dt
// and the three arguments as plain data: A (the sim as the cockpit reads it: q and the scalars; attitude() and the
// heading getter computed from q as sr71fm.js does), inp (P.ctl) and extra (sr71play.js: the waypoint, the mission
// clock, the spike schedule, the cameras, the master caution, the Nav Map's picture). The dials redraw at 12 Hz (the
// update that brings the accumulated dt to 1/12 s), so the steps' dt cross that line on purpose.

const E = (n, egt, nozzle, ff, spike, bypass, unstart, thr) => ({ n, egt, nozzle, ff, spike, bypass, unstart, thr });
const ENG = E(0.97, 790, 0.62, 21000, 0.55, 0.3, 0, 0.9);
export const A0 = {
  att: [0.02, 0.9, 0.03], vel: [-800, 4, -600], keas: 380, mach: 3.05, altFt: 78000, alpha: 0.05, cit: 415, sigma: 0.035, skinT: 290, nz: 1.0, nzMax: 1.4, trim: 0.12,
  eng: [ENG, ENG], dm: null,
};
export const C0 = { throttle: [0.9, 0.92], pitch: 0, roll: 0, yaw: 0 };
const MAP = { x: 4000, z: -9000, bound: 2560, range: 24000, trail: [{ x: 3000, z: -5000, on: false }, { x: 3500, z: -7000, on: true }, { x: 4000, z: -9000, on: true }],
  strips: [{ x0: 2000, z0: -4000, x1: 6000, z1: -14000, w: 900 }, { x0: -3000, z0: 0, x1: -3000, z1: 0, w: 500 }], marks: [{ x: 3800, z: -8000 }, { x: 9000, z: -20000 }], swath: 1800, ok: true };
export const X0 = { brg: 0.4, wptNm: 312, wptRel: [6000, -30000], time: 4210.5, sched: 0.6, recon: true, reconOk: true, film: 418, filmRemain: 1881, caution: false, map: MAP };
const a = o => ({ ...A0, ...o });
const c = o => ({ ...C0, ...o });
const x = o => ({ ...X0, ...o });

export const steps = [
  { dt: 0.05, A: a({}), inp: c({}), extra: x({}) },
  { dt: 0.04, A: a({ att: [0.06, 1.1, 0.4], keas: 450, nz: 1.6 }), inp: c({ pitch: 0.4, roll: 0.5, yaw: -0.3 }), extra: x({ caution: true }) },
  { dt: 0.02, A: a({ eng: [E(0.98, 820, 0.7, 23000, 0.6, 0.4, 3.2, 1), ENG] }), inp: c({}), extra: x({}) },
  { dt: 0.09, A: a({ att: [-0.2, -2.0, -0.9], keas: 470, nz: 2.4, nzMax: 2.9, alpha: 0.12, eng: [E(0.98, 820, 0.7, 23000, 0.6, 0.4, 3.2, 1), E(0.4, 300, 0.2, 2000, 0, 1, 0, 0.1)], dm: { oil: [0.6, 1], hydP: { L: 3100, R: 2500, A: 0, B: 3000 } } }),
    inp: c({ throttle: null, pitch: -1, roll: -1, yaw: 1 }), extra: x({ recon: true, reconOk: false, wptRel: null, caution: true, film: 0 }) },
  { dt: 0.1, A: a({ att: [0.3, 3.0, 0.0], keas: 210, mach: 0.4, altFt: 1200, sigma: 0.96, cit: 30, skinT: 20, alpha: 0.18, vel: [0, -12, -110] }), inp: c({}), extra: x({ recon: false, reconOk: false, map: null, brg: undefined, time: 3599 }) },
  { dt: 0.2, A: a({ att: [0, 0, 0], keas: 0, mach: 0, altFt: -50, vel: [0, 0, 0], eng: [E(0, 20, 0.8, 0, 0, 1, 0, 0), E(0, 20, 0.8, 0, 0, 1, 0, 0)], nz: 1, nzMax: 1, trim: -0.6 }), inp: c({ throttle: [0, 0] }),
    extra: x({ map: { ...MAP, ok: false, trail: [], strips: [], marks: [] }, filmRemain: undefined, film: undefined, time: undefined, wptNm: undefined }) },
  { dt: 0.1, A: a({ keas: 520, mach: 3.3 }), inp: c({}), extra: x({}) },
];

/** The live arguments of update(A, inp, dt, extra) for a step (THREE: the vendored three.js). */
export function live(THREE, st) {
  const [pitch, yaw, roll] = st.A.att;
  const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(pitch, yaw, -roll, 'YXZ'));
  const _f = new THREE.Vector3(), _e = new THREE.Euler();
  const A = {
    ...st.A, q, vel: new THREE.Vector3(...st.A.vel), eng: st.A.eng.map(e => ({ ...e })),
    forward(out = new THREE.Vector3()) { return out.set(0, 0, -1).applyQuaternion(A.q); },
    attitude() { _e.setFromQuaternion(A.q, 'YXZ'); return { pitch: _e.x, roll: -_e.z, yaw: _e.y }; },
    get heading() { A.forward(_f); return Math.atan2(-_f.x, -_f.z); },
  };
  delete A.att;
  return { A, inp: st.inp, extra: { ...st.extra } };
}
/** The plain A of a step with its quaternion. */
export function plainA(THREE, st) {
  const [pitch, yaw, roll] = st.A.att;
  const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(pitch, yaw, -roll, 'YXZ'));
  const { att, ...rest } = st.A; void att;
  return { ...rest, q: [q.x, q.y, q.z, q.w] };
}
