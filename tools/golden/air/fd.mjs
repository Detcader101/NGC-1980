#!/usr/bin/env node
// Golden traces for the flight director (game/js/units/air/fd.js, createFD): the AI pilot's hands on the airframe.
// Rust side: native/crates/ngc-air/src/fd.rs, test native/crates/ngc-air/tests/fd_golden.rs.
//
//   node tools/golden/air/fd.mjs
//
// AI-style flights on the HORNET (NDI law) and the TOMCAT (SAS law) steer with the FD (steer toward points and
// headings, wings level on the cat, throttle for speed, a stalled engine idled). Every FD method call is wrapped: a
// sampled call is recorded with the FD's state and the airframe's complete state before it, its arguments and result,
// and both states after it (the SAS branch reads the Tomcat's aero cache through aeroAt, which can fill it).
import { writeGolden, report } from '../lib.mjs';
import { snap, sea, carrierWorld, trackedRng, game } from './_support/airframe.mjs';

const { createFD } = await game('units/air/fd.js');
const { createJetSim } = await game('jetfm.js');
const { createTomcatSim, loadout, cadcSweep } = await game('units/air/tomcatfm.js');
const G = 9.0, DT = 1 / 60;
const cases = [];
const fdState = F => ({ gi: F.gi, ti: F.ti, thr: F.thr, bankCmd: F.bankCmd, nzCmd: F.nzCmd, abOk: F.abOk, gmax: F.gmax, gmin: F.gmin, amax: F.amax, thrRate: F.thrRate, ctl: JSON.parse(JSON.stringify(F.ctl)) });
const vec = v => v && typeof v.x === 'number' ? [v.x, v.y, v.z] : v;
/** createFD with every method wrapped: every `every`-th call of each method (up to `cap` per method) is recorded into case `name`. */
function fdRec(A, name, kind, o = {}, every = 11, cap = 24) {
  const F = createFD(A, o), c = { name, input: { kind, o, G }, calls: [] }; cases.push(c);
  const count = {}, taken = {};
  for (const m of ['pitchFor', 'rollFor', 'throttleFor', 'setThrottle', 'steer', 'dirTo', 'dirHdg', 'wingsLevel']) {
    const f = F[m].bind(F);
    F[m] = (...args) => {
      count[m] = (count[m] || 0) + 1;
      const take = count[m] % every === 1 && (taken[m] || 0) < cap && !F.__inside;
      if (!take) { const was = F.__inside; F.__inside = true; try { return f(...args); } finally { F.__inside = was; } }
      taken[m] = (taken[m] || 0) + 1;
      const before = { fd: fdState(F), A: snap(A) };
      F.__inside = true; let r; try { r = f(...args); } finally { F.__inside = false; }
      const a = args.map(x => x && typeof x === 'object' && 'x' in x ? vec(x) : x);
      c.calls.push({ m, args: JSON.parse(JSON.stringify(a)), before, result: vec(r), after: { fd: fdState(F), A: snap(A) } });
      return r;
    };
  }
  return F;
}
function fly(A, secs, c, env = sea) { for (let t = 0; t < secs; t += DT) { A.step(DT, c(A, t), env); env.tick && env.tick(DT); if (A.dead) return; } }
function hornet(eas, alt) { const A = createJetSim(G); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt, speed: 0 }); const rho = 4.9 * Math.exp(-A.pos.y / 6000); A.vel.set(0, 0, -eas * Math.sqrt(1.225 / rho)); for (const e of A.eng) e.n = 0.9; A.fuel = 1800; return A; }
function tomcat(eas, alt, seed = 1980) { const A = createTomcatSim(G, { seed }); A.rng = trackedRng(seed); A.reset(0, 0, 0, 0, { running: true, airborne: true, alt, speed: 0 }); const rho = 4.9 * Math.exp(-A.pos.y / 6000), tas = eas * Math.sqrt(1.225 / rho); A.vel.set(0, 0, -tas); for (const e of A.eng) e.n = 0.9; A.fuel = 4500; A.stores = loadout('cap'); A.sweep = cadcSweep(tas / 170); return A; }

for (const [kind, make] of [['hornet', hornet], ['tomcat', tomcat]]) {
  { // a waypoint circuit: steer to points (climb / dive limits), then to headings, with speed
    const A = make(150, 500), F = fdRec(A, `${kind}-waypoints`, kind, { gmax: 6 });
    const pts = [[2000, 900, -3000], [-1500, 300, -2500], [0, 1200, 1500], [800, 150, 200]]; let i = 0;
    fly(A, 60, (A, t) => { const p = pts[i]; if (Math.hypot(A.pos.x - p[0], A.pos.z - p[2]) < 300) i = (i + 1) % pts.length;
      F.steer(F.dirTo(p[0], p[1], p[2], undefined, t > 30 ? 0.3 : 0.5), DT, { eas: 120 + 60 * Math.sin(t * 0.1), ab: t < 40 }); return F.ctl; });
    fly(A, 25, (A, t) => { F.steer(F.dirHdg(t * 0.25, 0.1 * Math.sin(t)), DT, { eas: 170, gmax: 4, k: 2.2 }); return F.ctl; });
  }
  { // a reversal: steer behind (push rather than roll inverted, roll first then pull), no throttle
    const A = make(180, 1500), F = fdRec(A, `${kind}-reversal`, kind, { gmax: 7.5, gmin: -2, amax: 0.4, thrRate: 1.2 });
    fly(A, 20, (A, t) => { F.steer(F.dirHdg(Math.PI * (t > 10 ? 0.5 : 1), t > 10 ? -0.3 : 0.25), DT, { push: t < 15 }); F.setThrottle(0.9); return F.ctl; });
  }
  { // inner loops directly: g / bank / speed holds, wings level, the PA configuration
    const A = make(110, 400), F = fdRec(A, `${kind}-inner`, kind, { grav: 9.81 }, 5);
    A.gearCmd = 1; A.flapSel = 2;
    fly(A, 15, (A, t) => { const c = F.ctl; c.pitch = F.pitchFor(1 + 2 * Math.sin(t), DT); c.roll = F.rollFor(0.8 * Math.sin(t * 0.5)); F.setThrottle(F.throttleFor(95, DT, t < 8)); return c; });
    fly(A, 5, (A, t) => { F.wingsLevel(1.2, DT); F.setThrottle(F.throttleFor(100, DT)); return F.ctl; });
  }
}
{ // the cat stroke with wings level (the AI's take-off), then a climb-out
  const W = carrierWorld({ x: 0, z: 0, yaw: 0.1, speed: 6 });
  for (const [kind, A] of [['hornet', createJetSim(G)], ['tomcat', (() => { const T = createTomcatSim(G); T.rng = trackedRng(1980); return T; })()]]) {
    A.reset(0, 8, 0, 0.1, { running: true }); A.attachCat(W); const F = fdRec(A, `${kind}-catshot`, kind, {}, 5);
    fly(A, 12, (A, t) => { F.wingsLevel(1.1, DT); F.setThrottle(1); if (!A.cat && !A.onGround) F.steer(F.dirHdg(0.1, 0.15), DT, { eas: 130 }); return F.ctl; }, W);
  }
}
{ // a stalled TF30 is idled by setThrottle
  const A = tomcat(150, 900, 3), F = fdRec(A, 'tomcat-stalled-engine', 'tomcat', {}, 3);
  A.eng[1].stalled = true; A.eng[1].stallT = 0; A.eng[1].clearT = 0;
  fly(A, 4, (A, t) => { F.steer(F.dirHdg(0.4, 0), DT, { eas: 150 }); return F.ctl; });
}
let n = 0; for (const c of cases) n += c.calls.length;
console.error(`fd: ${cases.length} cases, ${n} recorded calls`);
report(writeGolden('air/fd.json', { module: 'fd', seed: 0, cases }));
