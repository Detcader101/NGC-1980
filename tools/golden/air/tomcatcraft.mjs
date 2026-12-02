#!/usr/bin/env node
// Golden traces for the TOMCAT as a craft: game/js/crafttomcat.js `createTomcatCraft` (all but camera, render, silence,
// hud, menuNote, fov / zoomK / zoom, cockpitObj, click, gfx, glocNow). Rust side: native/crates/ngc-air/src/crafttomcat.rs,
// test native/crates/ngc-air/tests/tomcatcraft_golden.rs.
//
//   node tools/golden/air/tomcatcraft.mjs
//
// As jetcraft.mjs does it for the HORNET: the real craft over the real player layer (tomcatplay.js, created by the craft
// with its own onLost / onEject / toggleView) on tomcatplay.mjs's worlds and host (_support/play.mjs: every host call
// recorded into one list, with the craft's own ctx hooks in the same list so their order is kept). tomcatplay.mjs is
// imported under its tap (no golden written) for `pstate` and `place`, and for its instrument patch of tomcatplay.js
// (the closure state and the wingtip hook). main.js's ctx for the craft is recorded hooks: the helicopter on deck
// (heliOnDeck / heliStowed answered from the script, stowHeli, unstowHeli, spotHeli), turnIntoClear, catBusy, catFouled,
// deckCancel, toHeli, onUnitLost, CTL.toggle, the view's cockpit flag (its setter recorded as 'toggleView', the craft's
// toggleView being the only writer); `G` (mode, craft, tomcats, mat, tomcatDownT, over) is state; the platform layer
// (GR.settle / GR.carry) is a fake whose effect on the park object is recorded (before and after). The craft host is
// the real craft.js with a recorded helicopter. Not covered: the wingman (units/commander/wingman.js, ngc-war): no
// flight here hands her to it (wingcraft.mjs does).
import { writeGolden, report, game } from '../lib.mjs';
globalThis.__hudTap = () => {};   // tomcatplay.mjs: fly nothing to a golden, hand over its helpers
const { place, pstate } = await import('./tomcatplay.mjs');
globalThis.__hudTap = null;
import { hooks, clock, dice, world, makeHost, ctlSnap, unitSnap, projSnap, idOf, jsnap } from './_support/play.mjs';
import { plSnapOf, fdState } from './_support/pilotsnap.mjs';
import { trackedRng } from './_support/airframe.mjs';
const THREE = await import('three');
const { createTomcatCraft } = await game('crafttomcat.js');
const { createCraftHost } = await game('craft.js');
const { CM, RWR } = await game('units/defence/cm.js');
const { createWingman, wingmanEnv } = await game('units/commander/wingman.js');

const DT = 1 / 60;
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));
const v3 = v => [v.x, v.y, v.z];
const rec = (...a) => hooks.push(a);
const parkSnap = p => ({ x: p.x, y: p.y, z: p.z, yaw: p.yaw, plat: p.plat ?? null, loc: p.loc ? { ...p.loc } : null, carried: p.carried ? { ...p.carried } : null, on: p.on, cat: p.cat ?? null, dt: p.dt ?? null });

const cases = [];
const BORING = new Set(['fx', 'takeFuel', 'catClear', 'fireJetGun', 'advise', 'carry', 'settle', 'wingTip']);
function rig(name, { w = { kind: 'carrier', yaw: 0.3, speed: 6 }, every = 30, cap = 400, G0 = {} } = {}) {
  const host = makeHost(); host.W = world(w);
  const G = { mode: 'zarch', craft: 'heli', tomcats: 1, mat: 0, tomcatDownT: 0, over: false, ...G0 };
  const Z = { pos: new THREE.Vector3(), vel: new THREE.Vector3(), facing: new THREE.Vector2(), landed: false };
  const S = { onDeck: true, stowed: false, busy: null, fouled: false, carrierGone: false, sinking: false };
  const crafts = createCraftHost({ G, Z });
  crafts.register({ id: 'heli', present: () => true, enter: () => true, exit: n => rec('heliExit', n && n.id) });
  host.CTL.toggle = () => rec('ctlToggle');
  const war = { get carrier() { return S.carrierGone ? null : S.sinking ? { sinking: 1 } : host.W.carrier; } };
  const GR = {   // the platform layer: a fake that links her to the deck while she stands on it and moves her a little
    settle: (o, on) => { const b = parkSnap(o); o.plat = host.W.onCarrier(o.x, o.z) ? 7 : null; o.loc = o.plat ? { x: 1, y: 2, z: 3, wx: o.x, wy: o.y, wz: o.z, syaw: 0.3, ly: null } : null; rec('settle', b, !!on, parkSnap(o)); },
    carry: o => { const b = parkSnap(o); o.carried = null; if (!o.plat) { o.loc = null; } else { const c = { dx: 0.001, dy: 0, dz: -0.0005, dyaw: 0.00001 }; o.x += c.dx; o.z += c.dz; o.y += c.dy; o.yaw += c.dyaw; o.carried = c; } rec('carry', b, parkSnap(o)); },
  };
  let cockpit = true;
  const view = { get cockpit() { return cockpit; }, set cockpit(v) { rec('toggleView'); cockpit = v; }, freeLook: false, locked: () => false };
  const ctx = { playCtx: host.ctx, war, G, Z, CTL: host.CTL, say: host.ctx.say, feed: host.ctx.feed, sfx: host.ctx.sfx, crafts, GR, head: { yaw: 0, pitch: 0 },
    view, ckFov: () => 70, hover: () => null,
    heliOnDeck: () => { rec('heliOnDeck', S.onDeck); return S.onDeck; }, heliStowed: () => { rec('heliStowed', S.stowed); return S.stowed; },
    stowHeli: () => { rec('stowHeli'); S.stowed = true; }, unstowHeli: () => { rec('unstowHeli'); S.stowed = false; }, spotHeli: () => { rec('spotHeli'); S.stowed = false; },
    turnIntoClear: () => rec('turnIntoClear'), catBusy: () => { rec('catBusy', S.busy); return S.busy; }, catFouled: () => { rec('catFouled', S.fouled); return S.fouled; }, deckCancel: () => rec('deckCancel'),
    advise: dt => rec('advise', dt), toHeli: m => rec('toHeli', m), onUnitLost: (id, why, mine) => rec('onUnitLost', id, why, !!mine), gameOver: () => false };
  // the wingman (units/commander/wingman.js: ngc-war's): the pilot it makes is taped (its state and the jet's after it)
  ctx.createWingman = (A, kind, name) => { const PL = createWingman(A, kind, name); rec('createWingman', kind, name, { pl: plSnapOf(PL, idOf), fd: fdState(PL.FD), A: jsnap(A) }); return PL; };
  const wship = () => { const c = host.W.c; return c ? { p: { x: c.x, y: 0, z: c.z }, yaw: c.yaw, v: { x: -Math.sin(c.yaw) * c.speed, z: -Math.cos(c.yaw) * c.speed }, speed: c.speed, w: c.w } : null; };
  ctx.aiEnv = wingmanEnv({ terrain: () => 0, carrier: wship, deckAt: null, DECK: 8 });
  const D = createTomcatCraft(ctx); crafts.register(D);
  const P = D.TP; P.A.rng = trackedRng(1981);   // the sim's own mulberry32(1981) with a readable state (the same draws)
  P.A.reset(0, 0, 0, 0, { running: false });   // (a fresh sim lacks fields the snapshot reads until its first reset; launch resets it anyway)
  const c = { name, input: { w }, calls: [] }; cases.push(c);
  const state = () => ({ P: pstate(P), park: parkSnap(D.park), wing: D.wing ? { pl: plSnapOf(D.wing, idOf), fd: fdState(D.wing.FD) } : false, G: { tomcats: G.tomcats, mat: G.mat, tomcatDownT: G.tomcatDownT } });
  let depth = 0, n = 0;
  const wrap = (obj, fn, label) => {
    const f = obj[fn];
    obj[fn] = (...args) => {
      if (depth > 0) return f(...args);
      hooks.length = 0; dice.draws.length = 0;
      const before = state(), mine = crafts.active === D;
      const inp = { keys: [...host.keys].sort(), ctl: ctlSnap(host.CTL.state), now: clock.ms, world: host.W.desc(), units: host.units.map(unitSnap), proj: host.proj.map(projSnap),
        rwr: { t: RWR.t, threats: RWR.threats.map(o => ({ brg: o.brg, d: o.d, kind: o.kind, locked: !!o.locked })) }, cockpit,
        wenv: host.W.c ? { x: host.W.c.x, z: host.W.c.z, yaw: host.W.c.yaw, speed: host.W.c.speed, w: host.W.c.w } : null,
        active: crafts.active ? crafts.active.id : null, seat: crafts.seat, zarch: G.mode === 'zarch', carrier: !!(war.carrier && war.carrier.sinking === undefined), over: G.over,
        z: { pos: v3(Z.pos), vel: v3(Z.vel), facing: [Z.facing.x, Z.facing.y], landed: !!Z.landed } };
      const nf = CM.flares.length, nc = CM.chaff.length;
      depth++; let ret; try { ret = f(...args); } finally { depth--; }
      const drops = [...CM.flares.slice(nf).map(d => ['flare', d.x, d.y, d.z, d.vx, d.vy, d.vz]), ...CM.chaff.slice(nc).map(d => ['chaff', d.x, d.y, d.z, d.vx, d.vy, d.vz])];
      const after = state();
      const keep = !['update', 'idle', 'afterWar'].includes(label) || hooks.some(h => !BORING.has(h[0])) || dice.draws.length || JSON.stringify([before.park.on, before.P.alive, before.P.active, before.G.tomcats, before.G.mat, before.G.tomcatDownT > 0, !!before.P.ejected, before.wing && before.wing.pl.state, !!before.wing]) !== JSON.stringify([after.park.on, after.P.alive, after.P.active, after.G.tomcats, after.G.mat, after.G.tomcatDownT > 0, !!after.P.ejected, after.wing && after.wing.pl.state, !!after.wing]) || n++ % every === 0;
      if (keep && c.calls.length < cap) {
        c.calls.push({ fn: label, args: js(args.map(a => (a && a.id === 'heli' ? 'heli' : a === D ? 'self' : a))), mine, in: inp, before, after, hooks: js(hooks), draws: [...dice.draws], drops,
          activeAfter: crafts.active ? crafts.active.id : null, cockpitAfter: cockpit, z: { pos: v3(Z.pos), vel: v3(Z.vel), facing: [Z.facing.x, Z.facing.y], landed: !!Z.landed },
          ret: js(ret === undefined ? null : ret && ret.def === D ? { ...ret, def: undefined } : ret) });
      }
      return ret;
    };
  };
  for (const fn of ['launch', 'enter', 'setSeat', 'exit', 'canExit', 'exitSpots', 'flying', 'status', 'idle', 'afterWar', 'update', 'key', 'writeOff', 'hurt', 'bounds', 'frame', 'recall']) wrap(D, fn, fn);
  for (const fn of ['alive', 'sources']) wrap(D.pl, fn, 'pl.' + fn);
  const frame = (secs, script = () => {}) => {
    for (let t = 0; t < secs; t += DT) {
      if (script(t) === false) break;
      clock.ms += DT * 1000;
      crafts.update(DT, { fire: false });   // the active craft's update, the others' idle
      crafts.afterWar();
      host.W.tick(DT);
      // what P.render does to the model each frame (the layer's effects read the model's last pose)
      if (P.active && P.alive) { P.A.lights = P.lights; P.model.group.position.copy(P.A.pos); P.model.group.quaternion.copy(P.A.q); P.model.animate(P.A, DT, t, false); }
    }
  };
  return { D, P, A: P.A, G, S, host, crafts, frame };
}

// ------------------------------------------------------------------------------------------------ the flights
{ // A: from the helicopter on the deck: 8, the cat shot, the climb-out; back aboard, out on deck (the RIO's ladder),
  //    parked and carried, in again on foot in the RIO's seat, the seats, 8 respots her, 8 from the helicopter takes the
  //    parked one
  const { D, P, A, host, crafts, S, frame } = rig('from the helicopter, out on deck, in again', { w: { kind: 'carrier', yaw: 0.3, speed: 0 }, cap: 800 });
  crafts.setActive('heli'); D.present(); D.status();
  D.launch(); D.status(); D.flying(); D.canExit(); D.bounds(); D.frame({}); D.key('KeyJ'); D.key('KeyH'); D.key('KeyB'); D.key('KeyX'); D.key('KeyV');
  frame(15, t => { host.keys = new Set(t > 0.5 && t < 4 ? ['ShiftLeft'] : []); });
  host.keys = new Set(); D.flying(); D.status(); D.canExit(); D.launch(); D.pl.alive(); D.pl.sources(); D.hurt(0.3, 'FLAK');
  const [x, z] = [host.W.c.x, host.W.c.z]; place(P, { x, gy: 8, z: z + 20, yaw: host.W.c.yaw, running: true }); P.pbrake = true;
  frame(2); D.canExit(); crafts.seat = 1; D.exitSpots(); crafts.seat = 0; D.exitSpots(); D.bounds(); D.flying();
  D.exit(crafts.get('heli')); crafts.setActive('heli'); D.status();
  frame(3); D.enter(1, 'foot'); crafts.setActive('tomcat', 1); D.setSeat(0); D.setSeat(1); frame(1); D.launch(); frame(1);
  D.exit(crafts.get('heli')); crafts.setActive('heli'); S.onDeck = true; S.stowed = false; D.launch(); frame(1);
}
{ // B: the ways 8 says no (the cat fouled among them), and a new Tomcat bought with materiel
  const { D, G, S, crafts, frame } = rig('8 refused, and bought', { G0: { tomcats: 0, mat: 50 } });
  crafts.setActive('heli');
  G.mode = 'cave'; D.launch(); G.mode = 'zarch';
  S.carrierGone = true; D.launch(); S.carrierGone = false; S.sinking = true; D.launch(); S.sinking = false;
  S.onDeck = false; D.launch(); S.onDeck = true;
  S.fouled = true; D.launch(); S.fouled = false;
  D.launch(); G.mat = 120; G.craft = 'foot'; crafts.setActive('foot'); D.launch(); crafts.setActive('heli');
  D.launch(); frame(1); D.status();
}
{ // C: the commander's order: from the helicopter (control, the helicopter's exit), present already, the cat busy;
  //    parked, then the commander's enter (the deck crew has her turning again)
  const { D, P, S, host, crafts, frame } = rig('the commander takes a Tomcat out', { w: { kind: 'carrier', yaw: 0.3, speed: 0 } });
  crafts.setActive('heli'); S.busy = 'CAT 1 BUSY  -  WAIT'; D.launch({ command: true }); S.busy = null;
  D.launch({ command: true }); frame(2); D.launch({ command: true }); D.status();
  const [x, z] = [host.W.c.x, host.W.c.z]; place(P, { x, gy: 8, z: z + 25, yaw: host.W.c.yaw, running: true }); P.pbrake = true;
  frame(1); D.exit(crafts.get('heli')); crafts.setActive('heli'); frame(4);
  D.enter(0, 'command'); crafts.setActive('tomcat'); frame(2); D.status();
}
{ // D: lost: a crash (mine: back to the helicopter after 3 s), and a write-off
  const { D, P, A, crafts, frame } = rig('lost, written off', { w: { kind: 'flat', g: 0, water: false } });
  place(P, { airborne: true, alt: 60, speed: 120, thr: 0.4 }); crafts.setActive('tomcat');
  frame(12, () => { A.vel.y = -40; }); D.status(); D.pl.alive();
  place(P, { airborne: true, alt: 900, speed: 150, thr: 0.6 }); D.writeOff(); D.present();
}
{ // E: both seats out over the sea from the RIO's seat (the avatar on the player's seat, crew recovered: 0.5 s), the
  //    view toggled from the HOTAS; a climb with her nose near vertical (the avatar keeps its facing)
  const { D, P, A, host, crafts, frame } = rig('ejected, the view, nose up', { w: { kind: 'flat', g: 0, water: true }, every: 40 });
  place(P, { airborne: true, alt: 900, speed: 160, thr: 0.9 }); crafts.setActive('tomcat');
  frame(0.5); A.q.setFromEuler(new THREE.Euler(1.5, 0.4, 0, 'YXZ')); A.vel.set(0, 150, -4); frame(0.3);
  A.q.setFromEuler(new THREE.Euler(1.35, -0.7, 0, 'YXZ')); frame(0.2);
  host.CTL.state = { actions: {}, pressed: { view: true }, stick: null, throttle: null, rudder: 0, brakeL: 0, brakeR: 0, hatX: 0, hatY: 0, source: 'T.FLIGHT HOTAS 4', hasPedals: false };
  frame(DT); host.CTL.state = { actions: {}, pressed: {} };
  place(P, { airborne: true, alt: 160, speed: 140, thr: 0.8 }); D.setSeat(1); crafts.seat = 1;
  frame(75, t => { host.keys = new Set(t > 0.5 && t < 2.5 ? ['Backspace'] : []); if (!P.active) return false; });
  D.status(); D.pl.alive(); D.pl.sources();
}
{ // F: her nose near vertical, frame by frame: the avatar's facing follows the nose only while its level part is over
  //    0.15 (pitches either side of acos 0.15)
  const { P, A, crafts, frame } = rig('nose near vertical', { w: { kind: 'flat', g: 0, water: true }, every: 1, cap: 60 });
  place(P, { airborne: true, alt: 1200, speed: 160, thr: 0.9 }); crafts.setActive('tomcat');
  const att = [[1.4303, 0.4], [1.4101, -0.7], [1.4303, 1.1], [1.4101, 0.2], [1.45, -1.3], [1.42, 2.0], [1.44, 0.9], [1.415, -0.3]];
  let k = 0;
  frame(att.length * DT - DT / 2, () => { const [p, y] = att[k++]; A.q.setFromEuler(new THREE.Euler(p, y, 0, 'YXZ')); A.w.set(0, 0, 0); });
}
{ // G: the wingman (COMMANDER): off the cat, the crew goes back to the helicopter while she climbs out: the wingman
  //    flies her (climb, CAP, the wings swept by the CADC), recalled, the pattern, the trap; recovered she parks
  const { D, A, host, crafts, frame } = rig('the wingman flies her home', { w: { kind: 'carrier', yaw: 0.3, speed: 6 }, every: 120, cap: 600 });
  crafts.setActive('heli'); D.launch();
  frame(20, t => { host.keys = new Set(t > 0.3 && t < 4 ? ['ShiftLeft'] : []); if (!A.onGround && A.pos.y > 30) return false; });
  host.keys = new Set(); D.flying(); D.exit(crafts.get('heli')); crafts.setActive('heli'); D.status();
  frame(40, () => { if (D.wing && D.wing.state === 'cap') return false; }); D.status(); D.recall(); D.status();
  let told = false;
  frame(300, () => { if (D.wing && D.wing.state === 'trapped' && !told) { told = true; D.status(); } if (!D.wing) return false; });
  D.status(); frame(1); D.status();
}
{ // H: the deck crew has her (out during the cat stroke, in the RIO's seat), then back from the wingman in the air
  const { D, A, host, crafts, frame } = rig('back from the wingman', { w: { kind: 'carrier', yaw: -0.4, speed: 5 }, every: 60 });
  crafts.setActive('heli'); D.launch(); crafts.seat = 1;
  frame(20, t => { host.keys = new Set(t > 0.3 && t < 4 ? ['ShiftLeft'] : []); if (A.cat && A.cat.state === 'stroke' && A.cat.t > 0.3) return false; });
  host.keys = new Set(); D.flying(); D.exit(crafts.get('heli')); crafts.setActive('heli'); crafts.seat = 0; D.status();
  frame(12); D.status(); D.recall(); D.status(); D.enter(1, 'command'); crafts.setActive('tomcat', 1); D.status(); frame(1);
}
for (const c of cases) console.error(`  ${c.name}: ${c.calls.length} calls`);
report([writeGolden('air/tomcatcraft.json', { module: 'crafttomcat.js createTomcatCraft', cases })]);
