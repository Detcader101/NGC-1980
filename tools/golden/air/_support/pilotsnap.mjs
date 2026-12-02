// The AI pilot's state as tools/golden/air/pilot.mjs records it (shared with airwar.mjs and wingcraft.mjs): the
// pilot's fields (every one it adds on first use, the terrain look-ahead cache), the flight director's, and the airframe
// with its negative zeros. `idOf` maps the pilot's object references (target, threat, unit) to the exporter's ids.
import { snap } from './airframe.mjs';

export const negz = (o, keys) => { const z = []; for (const k of keys) { const v = o[k]; for (const c of ['x', 'y', 'z', 'w']) if (Object.is(v[c], -0)) z.push(k + '.' + c); } return z; };
export const snapA = A => { const s = snap(A), z = negz(A, ['pos', 'vel', 'w', 'q']); if (z.length) s.negz = z; return s; };
const OPT = ['needsLane', 'laneSaid', 'patFlip'];
const OPTN = ['patSide', 'defT', 'thinkT', 'bugT', 'bugEnd', 'gunAcc', 'runT', 'orbitDir', 'thrI', 'vapp', 'avoidUntil', 'avoidHdg'];
export function plSnapOf(PL, idOf) {
  const s = { state: PL.state, t: PL.t, stateT: PL.stateT, tgt: idOf(PL.tgt), threat: idOf(PL.threat), wp: PL.wp, lastFire: PL.lastFire, gunT: PL.gunT, gunRest: PL.gunRest,
    fired: Object.entries(PL.fired), recovered: PL.recovered, waveoffs: PL.waveoffs, bolters: PL.bolters, kills: PL.kills, why: PL.why, tdT: PL.tdT,
    terrainPull: PL.terrainPull, minAGL: PL.minAGL, unit: idOf(PL.unit), nlog: PL.log.length };
  if (PL.anchor) s.anchor = { ...PL.anchor };
  if (PL.strike) s.strike = { ...PL.strike };
  if (PL.trapped) s.trapped = { ...PL.trapped };
  for (const k of OPT) s[k] = !!PL[k];
  for (const k of OPTN) if (PL[k] !== undefined) { if (typeof PL[k] !== 'number') throw new Error(`PL.${k} = ${PL[k]}`); s[k] = PL[k]; }
  if (PL.mode !== undefined) s.mode = PL.mode;
  if (PL.orbF) s.orbF = { ...PL.orbF };
  if (PL.lso) s.lso = { ...PL.lso };
  if (PL.td) s.td = { ...PL.td };
  if (PL._nc) s.nc = [...PL._nc.entries()].map(([k, v]) => [k, v.t, v.y, v.g]);
  return s;
}
export const fdState = F => ({ gi: F.gi, ti: F.ti, thr: F.thr, bankCmd: F.bankCmd, nzCmd: F.nzCmd, abOk: F.abOk, gmax: F.gmax, gmin: F.gmin, amax: F.amax, thrRate: F.thrRate, ctl: JSON.parse(JSON.stringify(F.ctl)) });
