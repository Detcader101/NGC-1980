#!/usr/bin/env node
// Golden traces for the Marines in the back of the player's CH-46: game/js/units/air/rotary/ch46troops.js
// (createCH46Troops: board, dismount, update, lost, reset). Rust side: native/crates/ngc-air/src/rotary/troops.rs;
// test native/crates/ngc-air/tests/ch46troops_golden.rs.
//
//   node tools/golden/air/ch46troops.mjs
//
// The real module on the real CH-46 model and the real squads (squad.js and figures.js: the people's, every call on
// a squad on the TAPE with its answer and the dice drawn inside it, _support/rottape.mjs), the flight host a stand-in
// (`P`: on the wheels or not, the ramp and its command, the count aboard), the aircraft on a deck that heaves and
// turns, the ground a recorded function, the ground war's hand-over (`onDeployed`) answered by the script. Every API
// call is recorded with the module's state before, the tape, the dice, the state after.
//   deck: refusals (no troops, ramp up, not on the wheels), the stick boards (13), refusals while it moves and when
//         aboard, the ramp up early on a second stick (the rest jump in), two cabin hits (11 come off), the ground war
//         takes them, the aircraft lost with a stick aboard, reset.
//   pad: no ground war (the squad stays this module's), lost while deploying.
import { T, tape, id, num, v3 } from './_support/rottape.mjs';
import { register } from 'node:module';
import { writeGolden, report, mulberry32 } from '../lib.mjs';

const PATCHES = [
  ["const newSquad = n => { const Q = createSquad({ parent: o.parent, side: 1, n, kind: 'marine', groundY: o.groundY }); TR.own.push(Q); return Q; };",
    "const newSquad = n => { const Q = __T('squad', [1, n, 'marine'], () => createSquad({ parent: o.parent, side: 1, n, kind: 'marine', groundY: o.groundY }), q => globalThis.__qid(q)); TR.own.push(Q); return Q; };", 1],
  ["let alive = P.marines; for (const F of Q.figs) if (F.st === 'aboard') { if (alive > 0) alive--; else { F.st = 'gone'; F.f.group.visible = false; } }",
    "let alive = P.marines; __T('q.keepAboard', [globalThis.__qid(Q), alive], () => { for (const F of Q.figs) if (F.st === 'aboard') { if (alive > 0) alive--; else { F.st = 'gone'; F.f.group.visible = false; } } });", 1],
  ['padSlots(behind.x, behind.z, Q.figs.length, 5, 8.5, a0)', "padSlots(behind.x, behind.z, __T('q.len', [globalThis.__qid(Q)], () => Q.figs.length), 5, 8.5, a0)", 1],
  ["const n = Q.figs.filter(F => F.st === 'queue').length;", "const n = __T('q.count', [globalThis.__qid(Q), ['queue']], () => Q.figs.filter(F => F.st === 'queue').length);", 1],
  ["P.marines = Q.figs.filter(F => F.st === 'aboard').length;", "P.marines = __T('q.count', [globalThis.__qid(Q), ['aboard']], () => Q.figs.filter(F => F.st === 'aboard').length);", 2],
  // the seats: the figures' poses (figures.js builds a full Marine on first use: dice)
  ['      g.updateMatrixWorld(true); g.getWorldQuaternion(_q); let k = 0;\n', "      __T('q.seat', [globalThis.__qid(Q)], () => { g.updateMatrixWorld(true); g.getWorldQuaternion(_q); let k = 0;\n", 1],
  ['      }\n    }\n  };\n  return TR;', '      } });\n    }\n  };\n  return TR;', 1],
  ["P.marines = Q.figs.filter(F => F.st === 'aboard' || F.st === 'queue').length;", "P.marines = __T('q.count', [globalThis.__qid(Q), ['aboard', 'queue']], () => Q.figs.filter(F => F.st === 'aboard' || F.st === 'queue').length);", 1],
];
register('data:text/javascript,' + encodeURIComponent(`
const P = ${JSON.stringify(PATCHES)};
const HEAD = "const __T = (n, a, f, s) => globalThis.__rotT ? globalThis.__rotT(n, a, f, s) : f();\\n";
export async function load(url, ctx, next) {
  const r = await next(url, ctx);
  if (!url.endsWith('/game/js/units/air/rotary/ch46troops.js')) return r;
  let s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  for (const [find, rep, want] of P) {
    const n = s.split(find).length - 1;
    if (n !== want) throw new Error('ch46troops.mjs: patch found ' + n + ' times (want ' + want + '): ' + JSON.stringify(find));
    s = s.split(find).join(rep);
  }
  return { ...r, source: HEAD + s, shortCircuit: true };
}`));

await import('../../sim/headless.mjs');   // (three mapped to the vendored build, a stub document for the figures' textures)
const THREE = await import('../../../game/vendor/three.module.min.js');
const g0 = mulberry32(31); Math.random = () => { const x = g0(); if (T.rec) T.rec.dice.push(x); return x; };
const { buildCH46Mesh } = await import('../../../game/js/units/air/rotary/ch46model.js');
const { createCH46Troops } = await import('../../../game/js/units/air/rotary/ch46troops.js');

const cases = [];
function scenario(name, ground, fn) {
  const scene = new THREE.Scene(), model = buildCH46Mesh({ modex: 7 }), g = model.group; scene.add(g);
  const S = { landed: true, body: { contacts: 3, pos: [0, 0, 0] } }, P = { S, ramp: 1, rampCmd: 1, marines: 0 };
  let t = 0;
  // the deck: heaves and turns slowly; the aircraft sits on it (CG 1.8 m over it)
  const deckY = (x, z) => 8 + 0.02 * x - 0.015 * z + 0.3 * Math.sin(t * 0.7);
  const groundY = (x, z) => tape('g', [x, z], () => deckY(x, z));
  const islands = ['DEMO A', 'DEMO B'];
  let extQ = null;   // the squad the ground war took: updated by it between frames (outside the recorded calls)
  const onDeployed = (Q, n, I) => tape('deployed', [globalThis.__qid(Q), n, I ? islands.indexOf(I.name) : null], () => { const r = !!(ground && I); if (r) extQ = Q; return r; });
  const TR = createCH46Troops({ parent: scene, P, model, groundY, onDeployed });
  const c = { name, calls: [] }; cases.push(c);
  const pose = () => {
    const yaw = 0.4 + 0.02 * t, x = 10 + 6 * t, z = -40 - 2 * t;
    g.position.set(x, deckY(x, z) + 1.8, z); g.quaternion.setFromEuler(new THREE.Euler(0.03 * Math.sin(t), yaw, -0.02, 'YXZ'));
    S.body.pos = [g.position.x, g.position.y, g.position.z];
  };
  const snap = () => ({ state: TR.state, Q: TR.Q ? globalThis.__qid(TR.Q) : null, lastSquad: TR.lastSquad ? globalThis.__qid(TR.lastSquad) : null,
    own: TR.own.map(q => globalThis.__qid(q)), n: TR.n, callT: num(TR.callT), island: TR.island ? islands.indexOf(TR.island.name) : null, external: TR.external ?? null });
  const pv = () => ({ landed: S.landed, contacts: S.body.contacts, ramp: P.ramp, rampCmd: P.rampCmd, pos: [...S.body.pos], marines: P.marines,
    pose: { p: v3(g.position), q: [g.quaternion.x, g.quaternion.y, g.quaternion.z, g.quaternion.w] } });
  const call = (op, args, f, keep = true) => {
    pose(); g.updateMatrixWorld(true);
    const before = { TR: snap(), P: pv() };
    T.rec = { tape: [], dice: [] };
    const r = f();
    const rec = T.rec; T.rec = null;
    if (keep || rec.tape.some(e => e[0] !== 'q.update' && e[0] !== 'q.count' && e[0] !== 'q.boarded' && e[0] !== 'q.seat')) c.calls.push({ op, args, before, tape: rec.tape, dice: rec.dice, ret: r ?? null, after: { TR: snap(), marines: P.marines } });
  };
  const api = {
    board: n => call('board', [n], () => TR.board(n)),
    dismount: I => call('dismount', [I === undefined ? null : I], () => TR.dismount(I === null || I === undefined ? undefined : { name: islands[I], pad: { x: 0, z: 0 } })),
    lost: () => call('lost', [], () => TR.lost()),
    reset: () => call('reset', [], () => TR.reset()),
    run: (secs, every = 6) => { for (let k = 0; t < 1e9 && k < secs * 30; k++) { const dt = 1 / 30; if (extQ) extQ.update(dt, t); call('update', [dt, t], () => TR.update(dt, t), k % every === 0); t += dt; } },
    until: (st, max = 90) => { for (let k = 0; TR.state !== st && k < max * 30; k++) { const dt = 1 / 30; if (extQ) extQ.update(dt, t); call('update', [dt, t], () => TR.update(dt, t), k % 6 === 0); t += dt; } },
    P, S, TR,
  };
  fn(api);
  console.error(`  ${name}: ${c.calls.length} calls`);
}

scenario('deck', true, a => {
  a.dismount(0);                                     // no troops
  a.P.ramp = 0.5; a.board(13); a.P.ramp = 1;         // ramp up
  a.S.landed = false; a.board(13); a.S.landed = true; // not on the wheels
  a.S.body.contacts = 2; a.board(13); a.S.body.contacts = 3;
  a.board(13);
  a.board(13);                                       // still moving
  a.run(30);
  a.board(13);                                       // already aboard
  a.P.ramp = 0.6; a.dismount(0); a.P.ramp = 1;       // ramp up
  a.P.marines -= 2;                                  // two cabin hits
  a.dismount(0);
  a.until('empty');
  a.board(13); a.run(6); a.P.rampCmd = 0; a.run(1); a.P.rampCmd = 1;   // ramp up mid-load: the rest jump in
  a.run(2);
  a.lost();                                          // the aircraft lost with them aboard
  a.run(1);
  a.board(9); a.run(4);
  a.reset();
});
scenario('pad', false, a => {
  a.board(13); a.run(30);
  a.dismount(1); a.run(3);
  a.lost();                                          // lost while they file out: the squad lives on
  a.run(4);
  a.board(13); a.until('aboard'); a.dismount(1); a.until('empty');
  a.board(13); a.run(4);
  a.reset();
});
console.error(`ch46troops: ${cases.reduce((n, c) => n + c.calls.length, 0)} calls`);
report(writeGolden('air/ch46troops.json', { module: 'ch46troops', seed: 31, cases }));
