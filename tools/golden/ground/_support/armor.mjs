// Shared by the tracked-vehicle exporters (tools/golden/ground/trackfm.mjs, ...):
//   - the instrumentation of trackfm.js: the closure's rate-limited event clock (lastEv), the knocked-down obstacle ids
//     and the last obstacle list are read and written through sim.__hidden (nothing in the arithmetic changes);
//   - grounds described as data (`desc`) that the Rust tests rebuild (native/crates/ngc-ground/tests/common/armor.rs);
//   - state snapshots: what a step reads and everything it writes. The ~100 envelope / hull contacts are written
//     sparsely (only those with a shear displacement, a load, a depth or contact).
import { game } from '../../lib.mjs';
import { instrument } from '../../air/_support/instrument.mjs';

instrument({
  'units/armor/trackfm.js': [['  sim.contactLen = contactLen;\n  return sim;\n}', `  sim.contactLen = contactLen;
  sim.__hidden = { lastEv, knocked, get obsList() { return obsList; }, set obsList(v) { obsList = v; } };
  return sim;
}`]],
});

export const TF = await game('units/armor/trackfm.js');
export const M60 = await game('units/armor/m60a3.js');
export const M113 = await game('units/armor/m113.js');
export const TG = await game('units/armor/testground.js');
export const AB = await game('units/armor/armorballistics.js');

// ------------------------------------------------------------------------------------------------ grounds as data
export function envOf(d) {
  const S = () => d.surface ?? 'dirt';
  const e = { desc: d };
  switch (d.kind) {
    case 'flat': e.height = () => d.h ?? 0; if (d.surface !== null) e.surface = S; break;
    case 'ramp': e.height = (x, z) => z < d.z0 ? (d.z0 - z) * d.grade : 0; e.surface = S; break;
    case 'sideslope': e.height = x => x * d.grade; e.surface = S; break;
    case 'step': e.height = (x, z) => z < d.z0 ? d.h : 0; e.surface = S; break;
    case 'trench': e.height = (x, z) => z < d.z0 && z > d.z0 - d.w ? -d.d : 0; e.surface = S; break;
    case 'ford': e.height = (x, z) => -Math.max(0, Math.min(d.d, (-10 - z) * 0.25, (z + 50) * 0.25)); e.surface = S; break;
    case 'lake': e.height = (x, z) => z > -5 ? 0.6 : Math.max(-4, 0.6 - (-5 - z) * 0.3); e.surface = S; break;
    case 'deep': e.height = (x, z) => z < -8 ? d.d : 0; e.surface = S; break;
    case 'testground': Object.assign(e, TG.ENV); break;
    default: throw new Error('envOf ' + d.kind);
  }
  if (d.water !== undefined) e.water = d.water === 'null' ? () => null : d.water === 'undef' ? () => undefined : () => d.water;
  if (d.tree) e.obstacles = () => [{ ...d.tree }];
  return e;
}

// ------------------------------------------------------------------------------------------------ snapshots
const v = a => [...a];
const nn = x => x === undefined ? null : x;
const contactRow = (c, i) => [i, c.j[0], c.j[1], c.j[2], c.N, c.d, c.on ? 1 : 0];
export function inputs(S) {
  const H = S.__hidden, e = S.eng, W = S.water;
  const mz = S.contacts.find(c => c.name === 'muzzle');
  return {
    pos: v(S.pos), vel: v(S.vel), q: [S.q.x, S.q.y, S.q.z, S.q.w], w: v(S.w), I: v(S.I), mass: S.mass, t: S.t, payload: S.payload || 0,
    ctl: { ...S.ctl },
    eng: { w: e.w, running: e.running, crank: e.crank, fuel: e.fuel, inj: e.inj, temp: e.temp, oilP: e.oilP, flooded: e.flooded, grace: nn(e.grace), torque: e.torque, power: e.power, load: e.load },
    turb: S.turb, spr: v(S.spr), sprAng: v(S.sprAng), trackPos: v(S.trackPos), range: S.range, shiftT: S.shiftT, autoGear: S.autoGear, lockup: !!S.lockup,
    dmg: { engine: S.dmg.engine, trans: S.dmg.trans, finalL: S.dmg.finalL, finalR: S.dmg.finalR, thrown: v(S.dmg.thrown), steer: S.dmg.steer, brakes: S.dmg.brakes },
    water: { depth: W.depth, afloat: W.afloat, inside: W.inside, pumps: !!W.pumps, vane: !!W.vane, ingress: W.ingress, sunk: W.sunk, bilge: W.bilge, intakeT: nn(W.intakeT), crewFlood: !!W.crewFlood, sinkWarn: !!W.sinkWarn, extraLeak: W.extraLeak || 0 },
    sink: v(S.sink), loadF: v(S.loadF), slipF: v(S.slipF), slip: v(S.slip), load: v(S.load), waterTrq: v(S.waterTrq), hullLoad: S.hullLoad,
    wheels: S.wheels.map(side => side.map(w => ({ s: w.s, sPrev: w.sPrev, ds: w.ds, N: w.N, on: w.on, j: v(w.j), a: w.a, hp: w.hp, raw: nn(w.raw), edge: !!w.edge }))),
    contacts: S.contacts.map(contactRow).filter(r => r[1] || r[2] || r[3] || r[4] || r[5] || r[6]),
    muzzle: mz ? { b: v(mz.b), n: v(mz.n) } : null,
    gaps: S.gaps.map(side => side.map(c => ({ j: v(c.j), N: c.N }))),
    state: { rolled: S.state.rolled, bellied: S.state.bellied, rollT: S.state.rollT, belT: S.state.belT, throwT: v(S.state.throwT) },
    lastEv: { ...H.lastEv }, knocked: [...H.knocked], obsList: H.obsList.map(o => ({ ...o })),
    // outputs that persist through a step that does nothing (dt <= 0)
    soil: v(S.soil), out: outOf(S.out),
  };
}
const outOf = O => ({ speed: O.speed, fwd: O.fwd, yawRate: O.yawRate, pitch: O.pitch, roll: O.roll, heading: O.heading, drawbar: O.drawbar, sprTorque: v(O.sprTorque), conv: { sr: O.conv.sr, tr: O.conv.tr }, impact: O.impact });
export function full(S) {
  return inputs(S);
}
export function negz(x, path = '', out = []) {
  if (typeof x === 'number') { if (Object.is(x, -0)) out.push(path); }
  else if (Array.isArray(x)) x.forEach((y, i) => negz(y, path ? `${path}.${i}` : `${i}`, out));
  else if (x && typeof x === 'object') for (const k of Object.keys(x)) negz(x[k], path ? `${path}.${k}` : k, out);
  return out;
}
