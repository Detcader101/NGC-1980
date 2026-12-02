// Shared by the exporters of the AI rotorcraft (rotary/*.js): the rb.js instrumentation (its gear state lives in the
// closure), rotor and body snapshots, a step recorder. (ch46fm.mjs, the first of them, has the same helpers inline.)
import { game } from '../../lib.mjs';
import { instrument } from './instrument.mjs';

instrument({ 'units/air/rotary/rb.js': [['  return B;\n}\n', '  B.__hidden = { slip, get wasDown() { return wasDown; }, get nsumPrev() { return nsumPrev; }, P };\n  return B;\n}\n']] });

const ROT = ['li', 'tx', 'ty', 'T', 'Q', 'ct', 'cq', 'mu', 'lam', 'lc', 'stall', 'vrs', 'ge', 'aRet', 'power', 'vi'];
export const rotorSnap = R => { const o = { F: [...R.F], M: [...R.M] }; for (const k of ROT) o[k] = R[k]; if (R._t !== undefined) o._t = R._t; return o; };
export const bodySnap = B => ({ pos: [...B.pos], vel: [...B.vel], q: [...B.q], w: [...B.w], F: [...B.F], M: [...B.M], contacts: B.contacts, load: B.load, landed: B.landed, agl: B.agl,
  wet: B.wet, gearDown: B.gearDown, maxSink: B.maxSink, obstructed: B.obstructed, touch: B.touch ? { ...B.touch } : null,
  slip: B.__hidden.slip.map(s => [...s]), wasDown: B.__hidden.wasDown, nsumPrev: B.__hidden.nsumPrev, gear: B.__hidden.P.gear.map(g => ({ mu: g.mu, ...(g.muS !== undefined ? { muS: g.muS } : {}) })) });
export const sea = (rho = 1.225) => ({ groundY: () => -800, water: () => false, rho, desc: { kind: 'flat', g: -800, water: false, rho } });
export const land = (rho = 1.225, y = 0) => ({ groundY: () => y, water: () => false, rho, desc: { kind: 'flat', g: y, water: false, rho } });
export const descOf = env => { const d = typeof env.desc === 'function' ? env.desc() : env.desc; if (!d) throw new Error('env without desc'); const o = { ...d }; if (env.mods) o.mods = { ...env.mods }; if (env.floats) o.floats = true; return o; };
/** Record S.step calls into `cases` as case `name` (snap: the sim's snapshot function). */
export function recorder(cases, snap) {
  return (S, name, { every = 20, first = 2, cap = 30 } = {}) => {
    const c = { name, steps: [] }; cases.push(c);
    const step = S.step.bind(S); let f = 0;
    S.__phase = (e, more = 0) => { every = e; f = 0; cap += more; };
    S.step = (dt, ctl, env) => {
      const before = snap(S), k = JSON.parse(JSON.stringify(ctl)), d = descOf(env);
      const r = step(dt, ctl, env);
      if ((f < first || f % every === 0 || S.events.length) && c.steps.length < cap) c.steps.push({ dt, ctl: k, env: d, before, after: snap(S), ret: r || '', events: [...S.events] });
      f++; return r;
    };
    return S;
  };
}
export { game };
