// Shared by the exporters of the rotary hosts (rotaryhost.mjs, ch46troops.mjs): the TAPE of a recorded call (every
// call into another domain, outermost only, with its arguments, its answer and the dice drawn inside it: `__rotT`,
// reached from the patched game modules as `__T`) and squad.js's squads wrapped so every call on one is on the tape
// (squad.js is the people agent's: the ports reach a squad by handle). Import before any game module.
import { register } from 'node:module';

register('data:text/javascript,' + encodeURIComponent(`
const FIND = 'export function createSquad(o) {', REP = 'export function createSquad(o) { return (globalThis.__rotSquad || (q => q))(createSquad0(o)); }\\nfunction createSquad0(o) {';
export async function load(url, ctx, next) {
  const r = await next(url, ctx);
  if (!url.endsWith('/game/js/units/air/rotary/squad.js')) return r;
  const s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  if (s.split(FIND).length !== 2) throw new Error('rottape.mjs: squad.js patch point not found once');
  return { ...r, source: s.split(FIND).join(REP), shortCircuit: true };
}`));

/** The call being recorded: `T.rec = { tape: [], dice: [] }` while it runs (the exporter pushes its dice into it). */
export const T = { rec: null, depth: 0 };
const ids = new WeakMap(); let nextId = 1;
export const id = o => { if (!o || typeof o !== 'object') return null; if (!ids.has(o)) ids.set(o, nextId++); return ids.get(o); };
export const qids = new WeakMap(); let nq = 0;
export const num = v => (typeof v === 'number' ? v : null);
export const v3 = p => [p.x, p.y, p.z];
globalThis.__id = id; globalThis.__qid = q => qids.get(q) ?? null;
/** A call into another domain: recorded (outermost only) with its arguments, answer and the dice drawn inside. */
globalThis.__rotT = (n, a, f, ser) => {
  if (!T.rec || T.depth) return f();
  T.depth++; const d0 = T.rec.dice.length; let r;
  try { r = f(); } finally { T.depth--; }
  T.rec.tape.push([n, a.map(x => (typeof x === 'number' || typeof x === 'string' || typeof x === 'boolean' || x === null ? x : JSON.parse(JSON.stringify(x)))), ser ? ser(r) : r === undefined ? null : r, T.rec.dice.length - d0]);
  return r;
};
export const tape = globalThis.__rotT;
const SQ_M = new Set(['deploy', 'stick', 'embark', 'boardNow', 'clear', 'center', 'hit', 'killAll', 'garrison', 'update', 'dispose']);
const SQ_G = new Set(['alive', 'holding', 'boarded', 'state']);
const sqArgs = (k, a) => {
  if (k === 'deploy') return [a[0].map(p => [p.x, p.y, p.z]), a[1].map(s => [s.x, s.z, s.yaw]), a[2] ?? null];
  if (k === 'stick') return [a[0].map(s => [s.x, s.y, s.z, s.yaw, !!s.g]), a[1].map(p => [p.x, p.y, p.z, !!p.g])];
  if (k === 'center') return [];
  return a.map(x => (x === undefined ? null : x));
};
globalThis.__rotSquad = Q => {
  const q = ++nq; qids.set(Q, q);
  const P = new Proxy(Q, {
    get(t, k) {
      if (SQ_G.has(k)) return tape('q.' + k, [q], () => t[k]);
      if (SQ_M.has(k)) { const f = t[k]; return (...a) => tape('q.' + k, [q, ...sqArgs(k, a)], () => f.apply(t, a), k === 'center' ? r => [r, a[0].x, a[0].y, a[0].z] : undefined); }
      return t[k];
    },
    set(t, k, v) { if (k === 'state') tape('q.setState', [q, v], () => { t[k] = v; }); else t[k] = v; return true; },
  });
  qids.set(P, q);
  return P;
};
