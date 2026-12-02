// Shared by the exporters of the parametric airframe (game/js/units/air/airframe.js): its instrumentation, a complete
// state snapshot, the worlds the Rust test can rebuild exactly, and a step recorder.
import { useThree, game } from '../../lib.mjs';
import { instrument } from './instrument.mjs';

useThree();
// airframe.js keeps the SAS flyaway timer `flyT` in its closure (it changes the stabilator after a cat shot)
instrument({ 'units/air/airframe.js': [['  return A;\n}\n', '  A.__hidden = { get flyT() { return flyT; } };\n  return A;\n}\n']] });

/** mulberry32 with a readable state: the same generator as tomcatfm.js's, so a sim can be given one in its place. */
export function trackedRng(seed) {
  let a = seed;
  const f = () => { a |= 0; a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
  f.state = () => a >>> 0;
  return f;
}

const v3 = v => [v.x, v.y, v.z];
const NUMS = ['fuel', 'gun', 'gear', 'gearCmd', 'hook', 'hookCmd', 'flapSel', 'canopy', 'canopyCmd', 'steer', 'alpha', 'beta', 'tas', 'eas', 'mach', 'qbar',
  'nz', 'ny', 'nzMax', 'nzMin', 'sep', 'rho', 'trapWire', 'catX', 'landX'];
const BOOLS = ['cas', 'onGround', 'launchBar', 'pa', 'limiter'];
const OPTN = ['nInt', 'aRef', 'launchT', 'hardT', 'nx', 'trim', 'stallP', 'stallRisk'];
const OPTB = ['casActive', 'overT', 'catClear'];
const ENG_OPT = ['abT', 'thrF', 'stallT', 'clearT', 'power'];
export const TAB_KEYS = ['CLA', 'CLMAX', 'SEP0', 'SEP1', 'KIND', 'CD0', 'WAVE', 'MW0', 'MW1', 'CMA', 'CLB', 'CLP', 'CLR', 'CLDA'];
const num = (A, k) => { const v = A[k]; if (typeof v !== 'number') throw new Error(`A.${k} is ${v}`); return v; };

export function snap(A) {
  const s = { pos: v3(A.pos), vel: v3(A.vel), q: [A.q.x, A.q.y, A.q.z, A.q.w], w: v3(A.w), surf: { ...A.surf }, wow: [...A.wow], slip: [...A.slip], I: [...A.I] };
  for (const k of NUMS) s[k] = num(A, k);
  s.brakeCmd = +A.brakeCmd;
  for (const k of BOOLS) { if (typeof A[k] !== 'boolean') throw new Error(`A.${k} is ${A[k]}`); s[k] = A[k]; }
  for (const k of OPTN) if (A[k] !== undefined) s[k] = num(A, k);
  for (const k of OPTB) if (A[k] !== undefined) s[k] = !!A[k];
  s.dead = A.dead || '';
  s.eng = A.eng.map(e => { const o = { n: e.n, ab: e.ab, egt: e.egt, run: e.run, start: e.start, thrust: e.thrust, ff: e.ff, nozzle: e.nozzle, oil: e.oil }; for (const k of ENG_OPT) if (e[k] !== undefined) o[k] = e[k]; if (e.stalled !== undefined) o.stalled = !!e.stalled; return o; });
  s.stores = JSON.parse(JSON.stringify(A.stores));
  if (A.cat) s.cat = { ...A.cat };
  if (A.wire) s.wire = { ...A.wire };
  if (A.tow) s.tow = { ...A.tow };
  s.flyT = A.__hidden.flyT;
  if (A.P.FUEL_X !== undefined) s.fuelX = A.P.FUEL_X;   // a parameter, not state: the AI sorties' fuel factor
  if (A.sweep !== undefined) {   // the TOMCAT's own state
    s.tc = { sweep: A.sweep, sweepMode: A.sweepMode, sweepCmd: A.sweepCmd, vane: A.vane, rng: A.rng.state() };
    if (A._Ksw !== undefined) { s.tc.Ksw = A._Ksw; s.tc.K = Object.fromEntries(TAB_KEYS.map(k => [k, A._K[k]])); }
  }
  return s;
}

// ------------------------------------------------------------------------------------------------ worlds
export const sea = { groundY: () => 0, water: () => true, desc: { kind: 'flat', g: 0, water: true } };
export const land = { groundY: () => 0, water: () => false, desc: { kind: 'flat', g: 0, water: false } };
/** jetbench / jetfingerprint carrierWorld: a 120 x 28 deck at height 8 over water, moving. The desc carries the cos / sin
 * and the deck velocity as numbers so the Rust side rebuilds the very same world. */
export function carrierWorld(c) {
  const loc = (x, z) => { const dx = x - c.x, dz = z - c.z, co = Math.cos(c.yaw), si = Math.sin(c.yaw); return [dx * co - dz * si, dx * si + dz * co]; };
  const onDeck = (x, z) => { const [lx, lz] = loc(x, z); let hw = 14 * 0.97; if (lz < -44) hw *= Math.max(0, (lz + 66) / 22); return Math.abs(lx) < hw && lz > -66 && lz < 60; };
  const W = {
    c, groundY: (x, z) => onDeck(x, z) ? 8 : 0, water: (x, z) => !onDeck(x, z),
    surfVel: (x, z) => onDeck(x, z) ? { vx: -Math.sin(c.yaw) * c.speed, vz: -Math.cos(c.yaw) * c.speed, w: c.w || 0, cx: c.x, cz: c.z } : null,
    carrier: () => { const o = { x: c.x, z: c.z, yaw: c.yaw, deck: 8 }; if (c.att) o.att = { ...c.att }; if (c.landAng !== undefined) o.landAng = c.landAng; return o; },
    tick(dt) { c.x += -Math.sin(c.yaw) * c.speed * dt; c.z += -Math.cos(c.yaw) * c.speed * dt; c.yaw += (c.w || 0) * dt; }, loc,
    desc: () => { const o = { kind: 'carrier', x: c.x, z: c.z, yaw: c.yaw, co: Math.cos(c.yaw), si: Math.sin(c.yaw), vx: -Math.sin(c.yaw) * c.speed, vz: -Math.cos(c.yaw) * c.speed, w: c.w || 0 };
      if (c.att) o.att = { ...c.att }; if (c.landAng !== undefined) o.landAng = c.landAng; return o; },
  };
  return W;
}
export const descOf = env => { const d = typeof env.desc === 'function' ? env.desc() : env.desc; if (!d) throw new Error('env without desc'); const o = { ...d }; if (env.mods) o.mods = JSON.parse(JSON.stringify(env.mods)); return o; };

// ------------------------------------------------------------------------------------------------ recorder
/** Record A's frame steps into `cases` as case `name`: the first `first` frames of each phase, every `every`-th frame and
 * every frame with an event (up to `cap`). A.__phase(every, more) starts a new phase. */
export function recorder(cases, G) {
  return (A, name, { every = 20, first = 2, cap = 40, evCap = 12 } = {}) => {
    const c = { name, input: { G }, steps: [] }; cases.push(c);
    const step = A.step.bind(A); let f = 0, nev = 0;
    A.__phase = (e, more = 0) => { every = e; f = 0; cap += more; };
    A.step = (dt, ctl, env) => {
      const before = snap(A), k = JSON.parse(JSON.stringify(ctl)), d = descOf(env);
      const evs = step(dt, ctl, env);
      const hasEv = evs.length > 0 && nev < evCap;
      if ((f < first || f % every === 0 || hasEv) && c.steps.length < cap) { if (hasEv) nev++; c.steps.push({ dt, ctl: k, env: d, before, after: snap(A), events: evs.map(e => ({ ...e })) }); }
      f++; return evs;
    };
    return A;
  };
}
export { game };
