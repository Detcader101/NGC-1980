// Shared by the exporters of the player's jets (jetplay.js: the HORNET, tomcatplay.js: the TOMCAT): the world and the
// host (main.js's ctx and war) as plain recorded hooks, the dice, the clock, and the recorder that wraps the layer's
// API so that every call made from the outside is stored with the layer's whole state before and after.
//
// What the Rust test needs to replay one call exactly:
//  - the world it can rebuild from a description (flat ground or sea, a ramp of rising ground, the moving carrier of
//    jetbench / jetfingerprint with its deck velocity as numbers) and the hostile units / missiles / radar-warning
//    threats as snapshots with ids for the JS's object identities;
//  - every host call in order (`hooks`: say, feed, fx, the war's weapons, fuel, the cat, losses...) with its arguments
//    and its answer: the test answers from the record and fails on a call the JS made and the port did not;
//  - every Math.random draw of the call (`draws`): the port must draw exactly as many;
//  - the clock (performance.now, ms), the keys as keyDown(...) answers, CTL.state as hotas.js fills it.
import './dom.mjs';
import { snap, trackedRng } from './airframe.mjs';
import { game } from '../../lib.mjs';

// the countermeasures the dispenser drops go into cm.js's own lists (CM.flares / CM.chaff): read them there
const { CM } = await game('units/defence/cm.js');

// ------------------------------------------------------------------------------------------------ dice and clock
const rng = trackedRng(0x5eed);
export const dice = { draws: [] };
Math.random = () => { const r = rng(); dice.draws.push(r); return r; };
export const clock = { ms: 0 };
performance.now = () => clock.ms;

// ------------------------------------------------------------------------------------------------ hooks
export const hooks = [];
export const v3 = v => [v.x, v.y, v.z];
let nextId = 1;
const ids = new WeakMap();
export const idOf = o => { if (!o) return null; let i = ids.get(o); if (!i) { i = nextId++; ids.set(o, i); } return i; };

// ------------------------------------------------------------------------------------------------ worlds
/** flat ground at height g (dry or water), a ramp (ground rising toward -z from z0 at slope k up to top: the escape
 * check's hills), or jetbench's moving carrier (a 120 x 28 deck at height 8 over water). */
export function world(o) {
  const W = { kind: o.kind };
  if (o.kind === 'flat') {
    W.groundY = () => o.g; W.water = () => o.water; W.surfVel = () => null; W.onCarrier = () => false; W.carrier = null;
    W.desc = () => ({ kind: 'flat', g: o.g, water: o.water });
  } else if (o.kind === 'ramp') {
    W.groundY = (x, z) => (z < o.z0 ? Math.min(o.top, (o.z0 - z) * o.k) : 0); W.water = () => false; W.surfVel = () => null; W.onCarrier = () => false; W.carrier = null;
    W.desc = () => ({ kind: 'ramp', z0: o.z0, k: o.k, top: o.top });
  } else {
    const c = { x: o.x ?? 0, z: o.z ?? 0, yaw: o.yaw ?? 0, speed: o.speed ?? 6, w: o.w ?? 0 };
    const loc = (x, z) => { const dx = x - c.x, dz = z - c.z, co = Math.cos(c.yaw), si = Math.sin(c.yaw); return [dx * co - dz * si, dx * si + dz * co]; };
    const onDeck = (x, z) => { const [lx, lz] = loc(x, z); let hw = 14 * 0.97; if (lz < -44) hw *= Math.max(0, (lz + 66) / 22); return Math.abs(lx) < hw && lz > -66 && lz < 60; };
    W.c = c; W.loc = loc;
    W.groundY = (x, z) => (onDeck(x, z) ? 8 : 0); W.water = (x, z) => !onDeck(x, z);
    W.surfVel = (x, z) => (onDeck(x, z) ? { vx: -Math.sin(c.yaw) * c.speed, vz: -Math.cos(c.yaw) * c.speed, w: c.w, cx: c.x, cz: c.z } : null);
    W.onCarrier = (x, z) => onDeck(x, z);
    // war.carrier as main.js has it: env.carrier() -> { x, z, yaw, deck: CARRIER.DECK + c.p.y, deckAt: null, att }
    W.carrier = { p: { x: c.x, y: 0, z: c.z }, yaw: c.yaw };
    W.tick = dt => { c.x += -Math.sin(c.yaw) * c.speed * dt; c.z += -Math.cos(c.yaw) * c.speed * dt; c.yaw += c.w * dt; W.carrier.p.x = c.x; W.carrier.p.z = c.z; W.carrier.yaw = c.yaw; };
    W.desc = () => ({ kind: 'carrier', x: c.x, z: c.z, yaw: c.yaw, co: Math.cos(c.yaw), si: Math.sin(c.yaw), vx: -Math.sin(c.yaw) * c.speed, vz: -Math.cos(c.yaw) * c.speed, w: c.w });
  }
  W.tick ||= () => {};
  return W;
}

// ------------------------------------------------------------------------------------------------ the host
/** main.js's ctx and war for a player layer, every call recorded into `hooks`. `host.W` is the world, `host.units`
 * the hostile units (war.units), `host.proj` war.proj, `host.keys` the held key codes, `host.fleet` the fleet's fuel. */
export function makeHost(o = {}) {
  const host = { W: null, keys: new Set(), units: [], proj: [], fleet: o.fleet ?? 1e9, catClear: true, deckSpot: null, model: null };
  const rec = (name, ...a) => hooks.push([name, ...a]);
  const fxPool = name => ({ spawn: (...a) => rec('fx', name, a) });
  const fx = { add: fxPool('add.spawn'), mix: fxPool('mix.spawn'),
    explode: (x, y, z, s, q) => rec('fx', 'explode', [x, y, z, s, q.fire, q.debris, q.color, q.crater]),
    flash: (x, y, z, s) => rec('fx', 'flash', [x, y, z, s]), trail: (x, y, z, s) => rec('fx', 'trail', [x, y, z, s]) };
  const noop = () => {};
  const sfx = new Proxy({}, { get: (t, k) => (k === 'ctx' ? null : noop) });
  let bombN = 0;
  const war = {
    get carrier() { return host.W.carrier; },
    surfVel: (x, z) => host.W.surfVel(x, z),
    get units() { return host.units; }, get proj() { return host.proj; },
    fireMissile: (p, v, u) => rec('fireMissile', v3(p), v3(v), idOf(u)),
    fireJetGun: (p, v) => rec('fireJetGun', v3(p), v3(v)),
    dropBomb: (p, v) => { const id = 1000 + ++bombN; rec('dropBomb', v3(p), v3(v), id); return id; },
  };
  host.CTL = { state: { actions: {}, pressed: {} } };
  host.ctx = {
    scene: { add: noop }, war, fx, sfx, CTL: host.CTL, GRAV: 9.0, CARRIER: { DECK: 8 },
    say: (t, s) => rec('say', t, s), feed: (t, k) => rec('feed', t, k ?? ''),
    groundY: (x, z) => host.W.groundY(x, z), waterAt: (x, z) => host.W.water(x, z), onCarrier: (x, z) => host.W.onCarrier(x, z),
    keyDown: (...c) => c.some(k => host.keys.has(k)),
    takeFuel: n => { const a = Math.min(n, host.fleet); host.fleet -= a; rec('takeFuel', n, a); return a; },
    catClear: () => { rec('catClear', host.catClear); return host.catClear; },
    addScore: n => rec('addScore', n), onLost: (why, ej) => rec('onLost', why, !!ej), onEject: () => rec('onEject'), toggleView: () => rec('toggleView'),
    selectedIsland: () => null,
  };
  if (o.deckOps) {   // DECK OPS (naval/deckops.js) answered from host.deckSpot: 'cat' attaches like the deck crew does
    host.ctx.deckSpot = (A, env, who) => { const how = host.deckSpot ?? (A.attachCat(env) ? 'cat' : ''); rec('deckSpot', who, how); return how; };
    host.ctx.deckStatus = A => { const s = `ON THE DECK  ·  ${A.tow ? 'UNDER TOW' : 'SPOTTED'}`; rec('deckStatus', s); return s; };
  }
  return host;
}

/** A hostile unit (war.units) as the radar and the RWR read it. */
export function unit(o) {
  const THREEp = o.p; return { side: o.side ?? 2, p: THREEp, v: o.v ?? null, dims: o.dims ?? null, type: o.type ?? 'drone', name: o.name, ai: o.lock ? { tgt: { player: true } } : null, dead: false };
}
export const unitSnap = u => ({ id: idOf(u), side: u.side, dead: !!u.dead, dying: !!u.dying, gone: !!u.gone, sinking: u.sinking !== undefined, p: v3(u.p), v: u.v ? v3(u.v) : null, dims: !!u.dims,
  type: u.type ?? '', name: u.name ?? null, aiTgtPlayer: !!(u.ai && u.ai.tgt && u.ai.tgt.player) });
export const projSnap = b => ({ aam: b.kind === 'aam', side: b.side, p: v3(b.p), v: v3(b.v) });

/** The airframe's negative zeros by path (JSON drops the sign; atan2 and the headings read it). */
export function negz(A) {
  const out = [];
  for (const [k, v] of [['pos', A.pos], ['vel', A.vel], ['w', A.w]]) for (const c of ['x', 'y', 'z']) if (Object.is(v[c], -0)) out.push(`${k}.${c}`);
  for (const c of ['x', 'y', 'z', 'w']) if (Object.is(A.q[c], -0)) out.push(`q.${c}`);
  return out;
}
export const jsnap = A => ({ ...snap(A), negz: negz(A) });

/** CTL.state as the Rust side reads it. */
export function ctlSnap(s) {
  const o = {};
  for (const k of ['throttle', 'rudder', 'brakeL', 'brakeR', 'hatY', 'hatX', 'source', 'hasPedals']) if (s[k] !== undefined) o[k] = s[k];
  if (s.stick !== undefined) o.stick = s.stick === null ? null : { x: s.stick.x ?? null, y: s.stick.y ?? null };
  if (s.actions) o.actions = { ...s.actions };
  if (s.pressed) o.pressed = { ...s.pressed };
  return o;
}

/** Wrap the layer's API: a call from outside (depth 0) of a recorded function stores { fn, args, in, before, after,
 * hooks, draws, ret }. `state(P)` is the layer's snapshot, `inputs()` what the call reads from the host this frame. */
export function recorder(P, fns, state, inputs) {
  const R = { calls: [], depth: 0, take: () => true };
  for (const name of fns) {
    const f = P[name];
    P[name] = (...args) => {
      if (R.depth > 0) return f(...args);
      R.depth++;
      hooks.length = 0; dice.draws.length = 0;
      const before = state(P), inp = inputs(), nf = CM.flares.length, nc = CM.chaff.length;
      let ret;
      try { ret = f(...args); } finally { R.depth--; }
      const call = { fn: name, args: JSON.parse(JSON.stringify(args.map(a => (a === undefined ? null : a)))), in: inp, before, after: state(P), hooks: JSON.parse(JSON.stringify(hooks)), draws: [...dice.draws],
        drops: [...CM.flares.slice(nf).map(d => ['flare', d.x, d.y, d.z, d.vx, d.vy, d.vz]), ...CM.chaff.slice(nc).map(d => ['chaff', d.x, d.y, d.z, d.vx, d.vy, d.vz])], ret: ret === undefined ? null : ret };
      if (R.take(call)) R.calls.push(call);
      return ret;
    };
  }
  return R;
}
