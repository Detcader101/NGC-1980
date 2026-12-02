#!/usr/bin/env node
// Golden traces for the HORNET as a craft: game/js/craftjet.js `createJetCraft` (all but camera, render, silence, hud,
// fov / zoomK and the sounds). Rust side: native/crates/ngc-air/src/craftjet.rs, test
// native/crates/ngc-air/tests/jetcraft_golden.rs.
//
//   node tools/golden/air/jetcraft.mjs
//
// The real craft over the real player layer (jetplay.js) on jetplay.mjs's worlds and host (_support/play.mjs: every
// host call recorded into one list, with the craft's own ctx hooks in the same list so their order is kept). main.js's
// ctx for the craft is recorded hooks: the helicopter on deck (heliOnDeck / heliStowed answered from the script,
// stowHeli, unstowHeli, spotHeli), turnIntoClear, catBusy, deckCancel, toHeli, onUnitLost, CTL.toggle; `G` (mode,
// craft, jets, mat, jetDownT, over) is state; the platform layer (GR.settle / GR.carry) is a fake whose effect on the
// park object is recorded (before and after). jetplay's onLost is the craft's D.lost, as main.js wires it. The craft
// host is the real craft.js with a recorded helicopter. Not covered: the wingman (units/commander/wingman.js, ngc-war):
// no flight here hands her to it.
import { writeGolden, report } from '../lib.mjs';
globalThis.__hudTap = () => {};   // jetplay.mjs: fly nothing to a golden, hand over its helpers
const { place, pstate } = await import('./jetplay.mjs');
globalThis.__hudTap = null;
import { hooks, clock, dice, world, makeHost, ctlSnap, unitSnap, projSnap, idOf, jsnap } from './_support/play.mjs';
import { plSnapOf, fdState } from './_support/pilotsnap.mjs';
import { game } from '../lib.mjs';
const THREE = await import('three');
const { createJetPlay } = await game('jetplay.js');
const { createJetCraft } = await game('craftjet.js');
const { createCraftHost } = await game('craft.js');
const { CM } = await game('units/defence/cm.js');
const { createWingman, wingmanEnv } = await game('units/commander/wingman.js');

const DT = 1 / 60;
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));
const v3 = v => [v.x, v.y, v.z];
const rec = (...a) => hooks.push(a);
const parkSnap = p => ({ x: p.x, y: p.y, z: p.z, yaw: p.yaw, plat: p.plat ?? null, loc: p.loc ? { ...p.loc } : null, carried: p.carried ? { ...p.carried } : null, on: p.on, cat: p.cat ?? null, dt: p.dt ?? null });

const cases = [];
const BORING = new Set(['fx', 'takeFuel', 'catClear', 'fireJetGun', 'advise', 'carry', 'settle']);
function rig(name, { w = { kind: 'carrier', yaw: 0.3, speed: 6 }, every = 30, cap = 400, G0 = {} } = {}) {
  const host = makeHost(); host.W = world(w);
  const P = createJetPlay(host.ctx);
  P.J.reset(0, 0, 0, 0, { running: false });   // (a fresh sim lacks fields the snapshot reads until its first reset; launch resets it anyway)
  const G = { mode: 'zarch', craft: 'heli', jets: 1, mat: 0, jetDownT: 0, over: false, ...G0 };
  const Z = { pos: new THREE.Vector3(), vel: new THREE.Vector3(), facing: new THREE.Vector2(), landed: false };
  const S = { onDeck: true, stowed: false, busy: null, carrierGone: false, sinking: false };
  const crafts = createCraftHost({ G, Z });
  crafts.register({ id: 'heli', present: () => true, enter: () => true, exit: n => rec('heliExit', n && n.id) });
  host.CTL.toggle = () => rec('ctlToggle');
  const war = { get carrier() { return S.carrierGone ? null : S.sinking ? { sinking: 1 } : host.W.carrier; } };
  const GR = {   // the platform layer: a fake that links her to the deck while she stands on it and moves her a little
    settle: (o, on) => { const b = parkSnap(o); o.plat = host.W.onCarrier(o.x, o.z) ? 7 : null; o.loc = o.plat ? { x: 1, y: 2, z: 3, wx: o.x, wy: o.y, wz: o.z, syaw: 0.3, ly: null } : null; rec('settle', b, !!on, parkSnap(o)); },
    carry: o => { const b = parkSnap(o); o.carried = null; if (!o.plat) { o.loc = null; } else { const c = { dx: 0.001, dy: 0, dz: -0.0005, dyaw: 0.00001 }; o.x += c.dx; o.z += c.dz; o.y += c.dy; o.yaw += c.dyaw; o.carried = c; } rec('carry', b, parkSnap(o)); },
  };
  const ctx = { JP: P, war, G, Z, CTL: host.CTL, say: host.ctx.say, feed: host.ctx.feed, sfx: host.ctx.sfx, crafts, GR, head: { yaw: 0, pitch: 0 },
    view: { cockpit: false, freeLook: false, locked: () => false }, ckFov: () => 70, hover: () => null,
    heliOnDeck: () => { rec('heliOnDeck', S.onDeck); return S.onDeck; }, heliStowed: () => { rec('heliStowed', S.stowed); return S.stowed; },
    stowHeli: () => { rec('stowHeli'); S.stowed = true; }, unstowHeli: () => { rec('unstowHeli'); S.stowed = false; }, spotHeli: () => { rec('spotHeli'); S.stowed = false; },
    turnIntoClear: () => rec('turnIntoClear'), catBusy: () => { rec('catBusy', S.busy); return S.busy; }, deckCancel: () => rec('deckCancel'),
    advise: dt => rec('advise', dt), toHeli: m => rec('toHeli', m), onUnitLost: (id, why, mine) => rec('onUnitLost', id, why, !!mine), gameOver: () => false };
  // the wingman (units/commander/wingman.js: ngc-war's): the pilot it makes is taped (its state and the jet's after it)
  ctx.createWingman = (A, kind, name) => { const PL = createWingman(A, kind, name); rec('createWingman', kind, name, { pl: plSnapOf(PL, idOf), fd: fdState(PL.FD), A: jsnap(A) }); return PL; };
  const wship = () => { const c = host.W.c; return c ? { p: { x: c.x, y: 0, z: c.z }, yaw: c.yaw, v: { x: -Math.sin(c.yaw) * c.speed, z: -Math.cos(c.yaw) * c.speed }, speed: c.speed, w: c.w } : null; };
  ctx.aiEnv = wingmanEnv({ terrain: () => 0, carrier: wship, deckAt: null, DECK: 8 });
  const D = createJetCraft(ctx); crafts.register(D);
  host.ctx.onLost = (why, ej) => D.lost(why, ej);   // main.js: the layer's loss is the craft's
  const c = { name, input: { w }, calls: [] }; cases.push(c);
  const state = () => ({ P: pstate(P), park: parkSnap(D.park), wing: D.wing ? { pl: plSnapOf(D.wing, idOf), fd: fdState(D.wing.FD) } : false, G: { jets: G.jets, mat: G.mat, jetDownT: G.jetDownT } });
  let depth = 0, n = 0;
  const wrap = (obj, fn, label) => {
    const f = obj[fn];
    obj[fn] = (...args) => {
      if (depth > 0) return f(...args);
      hooks.length = 0; dice.draws.length = 0;
      const before = state(), mine = crafts.active === D;
      const inp = { keys: [...host.keys].sort(), ctl: ctlSnap(host.CTL.state), now: clock.ms, world: host.W.desc(), units: host.units.map(unitSnap), proj: host.proj.map(projSnap),
        wenv: host.W.c ? { x: host.W.c.x, z: host.W.c.z, yaw: host.W.c.yaw, speed: host.W.c.speed, w: host.W.c.w } : null,
        active: crafts.active ? crafts.active.id : null, zarch: G.mode === 'zarch', carrier: !!(war.carrier && war.carrier.sinking === undefined), over: G.over, z: { pos: v3(Z.pos), vel: v3(Z.vel), facing: [Z.facing.x, Z.facing.y], landed: !!Z.landed } };
      const nf = CM.flares.length, nc = CM.chaff.length;
      depth++; let ret; try { ret = f(...args); } finally { depth--; }
      const drops = [...CM.flares.slice(nf).map(d => ['flare', d.x, d.y, d.z, d.vx, d.vy, d.vz]), ...CM.chaff.slice(nc).map(d => ['chaff', d.x, d.y, d.z, d.vx, d.vy, d.vz])];
      const after = state();
      const keep = !['update', 'idle', 'afterWar'].includes(label) || hooks.some(h => !BORING.has(h[0])) || dice.draws.length || JSON.stringify([before.park.on, before.P.alive, before.P.active, before.G.jets, before.G.mat, before.G.jetDownT > 0, before.wing && before.wing.pl.state, !!before.wing]) !== JSON.stringify([after.park.on, after.P.alive, after.P.active, after.G.jets, after.G.mat, after.G.jetDownT > 0, after.wing && after.wing.pl.state, !!after.wing]) || n++ % every === 0;
      if (keep && c.calls.length < cap) {
        c.calls.push({ fn: label, args: js(args.map(a => (a && a.id === 'heli' ? 'heli' : a === D ? 'self' : a))), mine, in: inp, before, after, hooks: js(hooks), draws: [...dice.draws], drops,
          activeAfter: crafts.active ? crafts.active.id : null, z: { pos: v3(Z.pos), vel: v3(Z.vel), facing: [Z.facing.x, Z.facing.y], landed: !!Z.landed },
          ret: js(ret === undefined ? null : ret && ret.def === D ? { ...ret, def: undefined } : ret) });
      }
      return ret;
    };
  };
  for (const fn of ['launch', 'enter', 'exit', 'canExit', 'exitSpots', 'flying', 'status', 'idle', 'afterWar', 'update', 'key', 'writeOff', 'hurt', 'bounds', 'frame', 'recall']) wrap(D, fn, fn);
  for (const fn of ['alive', 'sources']) wrap(D.pl, fn, 'pl.' + fn);
  const frame = (secs, script = () => {}) => {
    for (let t = 0; t < secs; t += DT) {
      if (script(t) === false) break;
      clock.ms += DT * 1000;
      crafts.update(DT, { fire: false });   // the active craft's update, the others' idle
      crafts.afterWar();
      host.W.tick(DT);
    }
  };
  return { D, P, J: P.J, G, S, host, crafts, frame };
}

// ------------------------------------------------------------------------------------------------ the flights
{ // A: from the helicopter on the deck: 5, the cat shot, the climb-out; back aboard, out on deck, parked and carried, in
  //    again on foot, 5 respots her
  const { D, P, J, G, S, host, crafts, frame } = rig('from the helicopter, out on deck, in again', { w: { kind: 'carrier', yaw: 0.3, speed: 0 } });
  crafts.setActive('heli'); D.present(); D.status();
  D.launch(); D.status(); D.flying(); D.canExit(); D.bounds(); D.frame({}); D.key('KeyJ'); D.key('KeyH'); D.key('KeyX'); D.key('KeyQ');
  frame(8, t => { host.keys = new Set(t > 0.5 ? ['ShiftLeft'] : []); });
  host.keys = new Set(); D.flying(); D.status(); D.canExit(); D.launch(); D.pl.alive(); D.pl.sources(); D.hurt(0.3, 'FLAK');
  const [x, z] = [host.W.c.x, host.W.c.z]; place(P, { x, gy: 8, z: z + 20, yaw: host.W.c.yaw, running: true }); P.pbrake = true;
  frame(2); D.canExit(); D.exitSpots(); D.bounds(); D.flying();
  D.exit(crafts.get('heli')); crafts.setActive('heli'); D.status();
  frame(3); D.enter(0, 'foot'); crafts.setActive('jet'); frame(1); D.launch(); frame(1);
  D.exit(crafts.get('heli')); crafts.setActive('heli'); S.onDeck = true; S.stowed = false; D.launch(); frame(1);
}
{ // B: the ways 5 says no, and a new jet bought with materiel
  const { D, G, S, crafts, frame } = rig('5 refused, and bought', { G0: { jets: 0, mat: 50 } });
  crafts.setActive('heli');
  G.mode = 'cave'; D.launch(); G.mode = 'zarch';
  S.carrierGone = true; D.launch(); S.carrierGone = false; S.sinking = true; D.launch(); S.sinking = false;
  S.onDeck = false; D.launch(); S.onDeck = true;
  D.launch(); G.mat = 100; G.craft = 'foot'; crafts.setActive('foot'); D.launch(); crafts.setActive('heli');
  D.launch(); frame(1); D.status();
}
{ // C: the commander's order: from the helicopter (control, the helicopter's exit), present already, the cat busy
  const { D, S, crafts, frame } = rig('the commander takes a Hornet out');
  crafts.setActive('heli'); S.busy = 'CAT 1 BUSY  -  WAIT'; D.launch({ command: true }); S.busy = null;
  D.launch({ command: true }); frame(2); D.launch({ command: true }); D.status();
}
{ // D: lost: a crash (mine: back to the helicopter after 3 s), and a write-off
  const { D, P, J, G, crafts, frame } = rig('lost, written off', { w: { kind: 'flat', g: 0, water: false } });
  place(P, { airborne: true, alt: 60, speed: 120, thr: 0.4 }); crafts.setActive('jet');
  frame(12, () => { J.vel.y = -40; }); D.status(); D.pl.alive();
  place(P, { airborne: true, alt: 900, speed: 150, thr: 0.6 }); D.writeOff(); D.present();
}
{ // E: the wingman (COMMANDER): off the cat, the player goes back to the helicopter while she climbs out: the wingman
  //    flies her (climb, CAP), recalled, the pattern, the trap; recovered she parks
  const { D, J, host, crafts, frame } = rig('the wingman flies her home', { w: { kind: 'carrier', yaw: 0.3, speed: 6 }, every: 120, cap: 600 });
  crafts.setActive('heli'); D.launch();
  frame(14, t => { host.keys = new Set(t > 0.3 && t < 3 ? ['ShiftLeft'] : []); if (!J.onGround && J.pos.y > 30) return false; });
  host.keys = new Set(); D.flying(); D.exit(crafts.get('heli')); crafts.setActive('heli'); D.status();
  frame(30, () => { if (D.wing && D.wing.state === 'cap') return false; }); D.status(); D.recall(); D.status();
  let told = false;
  frame(300, () => { if (D.wing && D.wing.state === 'trapped' && !told) { told = true; D.status(); } if (!D.wing) return false; });
  D.status(); frame(1); D.status();
}
{ // F: the deck crew has her (out during the cat stroke), then back from the wingman in the air (the throttle where he
  //    had it)
  const { D, J, host, crafts, frame } = rig('back from the wingman', { w: { kind: 'carrier', yaw: -0.4, speed: 5 }, every: 60 });
  crafts.setActive('heli'); D.launch();
  frame(14, t => { host.keys = new Set(t > 0.3 && t < 3 ? ['ShiftLeft'] : []); if (J.cat && J.cat.state === 'stroke' && J.cat.t > 0.3) return false; });
  host.keys = new Set(); D.flying(); D.exit(crafts.get('heli')); crafts.setActive('heli'); D.status();
  frame(12); D.status(); D.recall(); D.status(); D.enter(0, 'command'); crafts.setActive('jet'); D.status(); frame(1);
}
{ // G: her nose near vertical, frame by frame: the avatar's facing follows the nose only while its level part is over
  //    0.15 (pitches either side of acos 0.15)
  const { P, J, crafts, frame } = rig('nose near vertical', { w: { kind: 'flat', g: 0, water: true }, every: 1, cap: 60 });
  place(P, { airborne: true, alt: 1200, speed: 160, thr: 0.9 }); crafts.setActive('jet');
  const att = [[1.4303, 0.4], [1.4101, -0.7], [1.4303, 1.1], [1.4101, 0.2], [1.45, -1.3], [1.42, 2.0], [1.44, 0.9], [1.415, -0.3]];
  let k = 0;
  frame(att.length * DT - DT / 2, () => { const [p, y] = att[k++]; J.q.setFromEuler(new THREE.Euler(p, y, 0, 'YXZ')); J.w.set(0, 0, 0); });
}
for (const c of cases) console.error(`  ${c.name}: ${c.calls.length} calls`);
report([writeGolden('air/jetcraft.json', { module: 'craftjet.js createJetCraft', cases })]);
