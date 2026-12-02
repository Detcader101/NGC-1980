#!/usr/bin/env node
// Golden traces for DECK OPS: game/js/units/naval/deckops.js (createDeckOps: request, spot, quick, bump, cancel,
// update: the move-up, the hangar, the spots, the taxi, the hold-short line, onto the cat, tension, the shot, the JBD,
// the directors; status, place, catFreeNow, crewAvoid, isDirector, deckClear, inLandingArea, reset). Rust side:
// native/crates/ngc-naval/src/deckops.rs, test tests/deckops.rs.
//
//   node tools/golden/naval/deckops.mjs
//
// Random scripts with stand-in aircraft ({ tow, cat, sweepMode }) whose catapult goes from tension to the stroke to
// airborne between frames as a jet's would; callers' callbacks recorded with their answers (attach succeeds or not);
// obstacles on the lane and the spots, recoveries, the deck lost; the queue's whole state after every operation.
import { writeGolden, report, game, sampler } from '../lib.mjs';
const { createDeckOps, DECK_OPS } = await game('units/naval/deckops.js');

const r = sampler(19800107);
const cases = [{ name: 'tune', input: {}, output: DECK_OPS }];
for (let k = 0; k < 16; k++) {
  let now = 0;
  const calls = [];
  const D = createDeckOps({ feed: m => calls.push(['feed', m]), now: () => now });
  const ids = new Map(); let nextId = 1;
  const idOf = e => { if (!ids.has(e)) ids.set(e, nextId++); return ids.get(e); };
  const eSer = e => ({ id: idOf(e), name: e.name, player: !!e.player, kind: e.kind, seq: e.seq, prio: e.prio, state: e.state, t: e.t, s: e.s, spotI: e.spotI, path: e.path.map(p => [p[0], p[1]]), k: e.k, hdgEnd: e.hdgEnd ?? null, asked: e.asked, why: e.why ?? '', skip: !!e.skip,
    A: { tow: e.A.tow ? { ...e.A.tow } : null, cat: e.A.cat ? e.A.cat.state : null, sweepMode: e.A.sweepMode ?? null } });
  const dSer = () => ({ entries: D.entries.map(eSer), log: D.log.map(l => ({ ...l })), jbd: D.jbd, catGap: D.catGap, why: D.why, stats: { ...D.stats }, landing: D.landing, seq: D.seq,
    directors: D.directors.map(P => ({ lx: P.lx, lz: P.lz, yaw: P.yaw, mode: P.mode, on: P.on, walking: P.walking ?? null })), catFreeNow: D.catFreeNow(), deckClear: D.deckClear() });
  const steps = [];
  let names = 0;
  const reqs = [];   // every entry ever requested (to cancel / bump them, gone or not)
  for (let i = 0; i < 260; i++) {
    const p = r(); let op;
    calls.length = 0;
    if (p < 0.07 || (i < 3)) {
      const kind = r() < 0.5 ? 'tomcat' : 'hornet', A = { tow: null, cat: null };
      if (kind === 'tomcat') A.sweepMode = 'auto';
      const okP = r() < 0.15 ? 0 : 1;
      const req = { name: `${kind.toUpperCase()} ${++names}`, A, player: r() < 0.25, kind, attach: e => { const ok = r() < 0.85 * okP + 0.0; calls.push(['attach', idOf(e), ok]); if (ok) e.A.cat = { state: 'tension' }; return ok; },
        onAirborne: e => calls.push(['onAirborne', idOf(e)]), onCancel: (e, why) => calls.push(['onCancel', idOf(e), why]), onSpot: e => calls.push(['onSpot', idOf(e)]), onUnspot: e => calls.push(['onUnspot', idOf(e)]) };
      if (r() < 0.15) req.prio = r.int(1, 3);
      const e = D.request(req); reqs.push(e);
      op = { op: 'request', id: idOf(e), name: req.name, player: req.player, kind, prio: req.prio ?? null, sweep: kind === 'tomcat' };
    } else if (p < 0.09 && reqs.length) { const e = r.pick(reqs); op = { op: 'quick', id: idOf(e), out: D.quick(e) }; }
    else if (p < 0.11 && reqs.length) { const e = r.pick(reqs); op = { op: 'bump', id: idOf(e), out: D.bump(e) }; }
    else if (p < 0.13 && reqs.length) { const e = r.pick(reqs), why = r() < 0.5 ? undefined : 'PILOT OUT'; why === undefined ? D.cancel(e) : D.cancel(e, why); op = { op: 'cancel', id: idOf(e), why: why ?? null }; }
    else if (p < 0.135) { D.reset(); op = { op: 'reset' }; }
    else if (p < 0.2) {
      const q = [];
      for (let j = 0; j < 12; j++) { const lx = r.range(-15, 16), lz = r.range(-60, 64); q.push([lx, lz, D.crewAvoid(lx, lz), D.isDirector(lx, lz), D.inLandingArea(lx, lz, r() < 0.5 ? 0 : 2)]); }
      for (const P of D.directors) q.push([P.lx + 0.1, P.lz, D.crewAvoid(P.lx + 0.1, P.lz), D.isDirector(P.lx + 0.1, P.lz), D.inLandingArea(P.lx, P.lz, 0)]);
      op = { op: 'query', q, status: reqs.map(e => [idOf(e), D.status(e), D.place(e)]) };
    } else {
      // the jets on the cat: tension -> stroke -> airborne (A.cat null), as the aircraft's own sim would
      const cats = [];
      for (const e of D.entries) if (e.A.cat) { const u = r(); if (e.A.cat.state === 'tension' && u < 0.12) { e.A.cat.state = 'stroke'; cats.push([idOf(e), 'stroke']); } else if (e.A.cat.state === 'stroke' && u < 0.15) { e.A.cat = null; cats.push([idOf(e), null]); } else if (u > 0.995) { e.A.cat = null; cats.push([idOf(e), null]); } }
      const dt = r() < 0.05 ? r.range(0.5, 2) : r.range(0.02, 0.4);
      const w = {};
      if (r() < 0.97) w.ship = true; else if (r() < 0.5) w.ship = false;
      if (r() < 0.3) { w.obstacles = []; for (let j = r.int(1, 2); j > 0; j--) { const on = r(); const o = on < 0.4 ? { lx: r.range(2, 9), lz: r.range(8, 30) } : on < 0.6 ? { lx: 10.5 + r.range(-2, 2), lz: r.pick([27, 46]) + r.range(-3, 3) } : { lx: r.range(-14, 14), lz: r.range(-60, 60) }; o.r = r.range(1, 6); if (r() < 0.5) o.why = 'A HELICOPTER IS ON THE LANE'; w.obstacles.push(o); } }
      if (r() < 0.15) w.landing = true;
      now += dt;
      D.update(dt, w);
      op = { op: 'update', dt, now, cats, ship: w.ship ?? null, obstacles: (w.obstacles || []).map(o => ({ lx: o.lx, lz: o.lz, r: o.r, why: o.why ?? null })), landing: !!w.landing };
    }
    op.calls = calls.slice(); op.state = dSer(); steps.push(op);
  }
  cases.push({ name: `deck-${k}`, input: {}, steps });
}
report(writeGolden('naval/deckops.json', { module: 'units/naval/deckops.js', seed: 19800107, cases }));
