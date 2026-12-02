// Shared by the war's exporters (not an exporter itself), eighth pass: the air war (units/air/airwar.js) inside a whole
// W.update. Its state as tools/golden/air/airwar.mjs records it (the same snapshot shapes: AW's own, each unit's pilot,
// flight director and airframe or drone; native/crates/ngc-air/tests/pilotkit and common load them), the carriers'
// recovery-turn marks, and the TAPE of what an AW.update / AW.frame / AW.think asks of the domains the war port does not
// answer itself (the models' builds: their dice; the sea lanes' lineClear; the deck crew's deckClear / place / cancel)
// and of the war (shoot, damage, blast, feed, orderCarrier, addScore: checked, the port makes them itself).
//
// Import before any game module. Rust side: native/crates/ngc-war/src/awwar.rs, tests/update.rs.
import { instrument } from '../../air/_support/instrument.mjs';
import { trackedRng } from '../../air/_support/airframe.mjs';   // (also instruments airframe.js: the SAS timer)
import { plSnapOf, fdState, snapA } from '../../air/_support/pilotsnap.mjs';

/** The call being recorded: `T.rec = { tape: [] }` (outermost calls only); `T.dice()`: the war's dice count now. */
export const T = { rec: null, depth: 0, dice: () => 0 };
const plain = x => (typeof x === 'number' || typeof x === 'string' || typeof x === 'boolean' || x === null ? x : x === undefined ? null : JSON.parse(JSON.stringify(x)));
/** A call into another domain (or the war, checked): its arguments, its answer, the dice drawn inside it. */
export const tape = (n, a, f, ser) => {
  if (!T.rec || T.depth) return f();
  T.depth++; const d0 = T.dice(); let r;
  try { r = f(); } finally { T.depth--; }
  T.rec.tape.push([n, a.map(plain), ser ? ser(r) : r === undefined ? null : plain(r), T.dice() - d0]);
  return r;
};
globalThis.__AT = tape;
globalThis.__awRng = s => trackedRng(s);
instrument({ 'units/air/airwar.js': [
  ['export function createAirWar(W, ctx, H) {', 'export function createAirWar(W, ctx, H) { H = globalThis.__awH ? globalThis.__awH(H) : H; ctx = globalThis.__awCtx ? globalThis.__awCtx(ctx) : ctx;'],
  ['model = buildTomcatModel(1, { modex });', "model = globalThis.__AT('model', ['tomcat'], () => buildTomcatModel(1, { modex }), () => null);"],
  ["mergeUnit(model.group, [model], { name: 'tomcat' });", "A.rng = globalThis.__awRng(modex); mergeUnit(model.group, [model], { name: 'tomcat' });"],
  ['model = buildShrikeModel()', "model = globalThis.__AT('model', ['shrike'], () => buildShrikeModel(), () => null)"],
  ['model = buildReaperModel()', "model = globalThis.__AT('model', ['reaper'], () => buildReaperModel(), () => null)"],
  ['model = buildShahedModel()', "model = globalThis.__AT('model', ['shahed'], () => buildShahedModel(), () => null)"],
] });

/** The exporter's own: the war, its id of an object. */
export const R = { W: null, id: null, held: new WeakMap() };
globalThis.__awH = H => ({ ...H,
  shoot: (kind, side, x, y, z, vx, vy, vz, life, extra) => tape('shoot', [kind, side, x, y, z, vx, vy, vz, life, extra ? [R.id(extra.tgt), extra.spd] : null], () => H.shoot(kind, side, x, y, z, vx, vy, vz, life, extra), () => null),
  damage: (s, amt, k) => tape('damage', [R.id(s), amt, k], () => H.damage(s, amt, k), () => null),
  blast: (...a) => tape('blast', a, () => H.blast(...a), () => null),
  feed: (m, k) => tape('feed', [m, k ?? ''], () => H.feed(m, k), () => null),
});
globalThis.__awCtx = ctx => ({ ...ctx,
  addScore: n => tape('score', [n], () => ctx.addScore?.(n), () => null),
  nav: ctx.nav ? { lineClear: (...a) => tape('lineClear', a, () => ctx.nav.lineClear(...a)) } : ctx.nav,
});
/** The deck crew's calls the air war makes (W.deck: the naval domain's), on the tape. */
export function wrapDeck(W) {
  const D = W.deck, dc = D.deckClear.bind(D), pl = D.place.bind(D), ca = D.cancel.bind(D);
  D.deckClear = () => tape('deckClear', [], () => dc());
  D.place = e => tape('place', [R.id(e)], () => pl(e));
  D.cancel = (e, why) => tape('cancel', [R.id(e), why ?? ''], () => ca(e, why), () => null);
  // (the launch's `opts.what`: the attach's feed line)
  const dl = W.air.deckLaunch;
  W.air.deckLaunch = (u, opts = {}) => { u.__what = opts.what; const e = dl(u, opts); R.held.set(e, u); return e; };
  const oc = W.orderCarrier;
  if (oc) W.orderCarrier = (x, z) => tape('orderCarrier', [x, z], () => oc(x, z), () => null);
}

// ------------------------------------------------------------------------------------------------ snapshots
// (airwar.mjs's, the war's objects named by the exporter's id)
const opt = v => (v === undefined ? null : v);
const v3 = v => [v.x, v.y, v.z];
const droneSnap = D => ({ pos: v3(D.pos), V: D.V, gam: D.gam, hdg: D.hdg, bank: D.bank, n: D.n, eas: D.eas, t: D.t, dead: D.dead, thrust: D.thrust, vel: v3(D.vel), ctl: { ...D.ctl }, diving: opt(D.diving) });
function anchorOf(P) {
  const W = R.W;
  if (!P.anchor) return null;
  for (const c of [W.carrier, W.enemyCarrier]) if (c && P.anchor === c.p) return { ship: R.id(c) };
  return { x: P.anchor.x, y: opt(P.anchor.y), z: P.anchor.z };
}
export function unitSnap(u) {
  const o = { id: R.id(u), type: u.type, side: u.side, yaw: u.yaw, hp: u.hp, hpMax: u.hpMax, r: u.r, cd: opt(u.cd), ph: Number.isNaN(u.ph) ? 'NaN' : opt(u.ph), name: u.name,   // (a SHAHED's: war.js adds dt to undefined)
   
    cap: u.cap ? { name: u.cap.name, pad: { x: u.cap.pad.x, h: u.cap.pad.h, z: u.cap.pad.z } } : null, decoys: opt(u.decoys),
    home: u.home ? { x: u.home.x, y: u.home.y, z: u.home.z, yaw: u.home.yaw, ship: u.home.ship ? R.id(u.home.ship) : null } : null,
    tgt: u.tgt ? { ship: u.tgt.ship ? R.id(u.tgt.ship) : null, x: u.tgt.x, y: u.tgt.y, z: u.tgt.z, island: u.tgt.I ? u.tgt.I.name : null } : null,
    delay: opt(u.delay), deckE: u.deckE ? R.id(u.deckE) : null, deckWhat: opt(u.__what), catT: opt(u.catT), turnT: opt(u.turnT), recT: opt(u.recT),
    goingHome: !!u.goingHome, ejected: !!u.ejected, dying: !!u.dying, dead: !!u.dead, gone: !!u.gone, stowed: !!u.stowed, toldDown: !!u.toldDown };
  if (u.ai) o.ai = { pl: plSnapOf(u.ai, R.id), fd: fdState(u.ai.FD), A: snapA(u.sim), anchor: anchorOf(u.ai), radar: u.ai.T.radar, log: u.ai.log.slice(-4).map(l => l.msg) };
  if (u.drone) o.drone = droneSnap(u.drone);
  return o;
}
const plView = pl => ({ alive: !!pl.alive, inCave: !!pl.inCave, pos: v3(pl.pos), vel: v3(pl.vel) });
/** The air war's whole state: AW's own (with the units waiting outside the war), every unit of W.units it flies (and the
 *  war's strike jets, flown by AW.update too), the carriers' recovery-turn marks. */
export function airOf(W) {
  const AW = W.air;
  return {
    aw: { pending: AW.pending.map(unitSnap), queue: AW.queue, lastCat: AW.lastCat, modex: AW.modex, spot: AW.spot ? { t: AW.spot.t, ship: R.id(AW.spot.ship) } : null,
      shrikeT: AW.shrikeT, reaperT: AW.reaperT, shahedT: AW.shahedT, laneCheck: opt(AW.laneCheck), pl: AW.pl ? plView(AW.pl) : null },
    units: [...W.units.filter(u => u.sim || u.drone),
      // (a jet the deck crew holds that neither W.units nor AW.pending does: its callbacks still fly it)
      ...W.deck.entries.map(e => R.held.get(e)).filter(u => u && !W.units.includes(u) && !AW.pending.includes(u))].map(unitSnap),
    aamIds: W.proj.map((b, i) => (b.kind === 'aam' ? [i, R.id(b)] : null)).filter(Boolean),
    rt: [W.carrier, W.enemyCarrier].filter(c => c && c.recoveryTurn !== undefined).map(c => [R.id(c), c.recoveryTurn]),
  };
}
