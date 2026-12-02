#!/usr/bin/env node
// Golden traces for the RW-1 STRIDER: game/js/units/runaway/strider.js (the balancing biped: LIPM over the CoP, DCM
// stepping with timing adaptation, falls, get-ups, hits through hit.js, the pose). Rust side:
// native/crates/ngc-war/src/runaway/strider.rs.
//
//   node tools/golden/war/strider.mjs
//
// Scenarios after runawaybench.mjs part A (walking and running on the flat, 20 and 26 degree slopes at several
// headings, roaming the sandbox island with the world query's steering, push recovery and knock-downs with the get-up,
// rifle / MG / HMG / LAW hits, hits by point on a machine that is down: the one die) and a wandering command (aim
// points, aim yaws, look, face, crouch, run). Every 5th frame (and every frame with a hit or a push) is recorded: the
// machine's whole state before, the operations before the step (hits with their dice, pushes), the command, dt, the
// state after, the events, and the pose after.
import { writeGolden, report, sampler, mulberry32 } from '../lib.mjs';

const ST = await import('../../../game/js/units/runaway/strider.js');
const RW = await import('../../../game/js/units/runaway/rwworld.js');
const HIT = await import('../../../game/js/units/runaway/hit.js');
const { createStrider, flatEnv, slopeEnv, STRIDER } = ST;
const r = sampler(19800015);
const R = mulberry32(19800016);
let draws = null;
Math.random = () => { const v = R(); if (draws) draws.push(v); return v; };

const nul = v => v === undefined ? null : v;
const snap = o => JSON.parse(JSON.stringify(o));   // (the state holds live arrays: copy them now)
const st = S => snap({
  id: S.id, c: S.c, v: S.v, yaw: S.yaw, aimYaw: S.aimYaw, aimPitch: S.aimPitch, headYaw: S.headYaw, headPitch: S.headPitch, lean: S.lean, leanV: S.leanV,
  feet: S.feet.map(f => ({ i: f.i, x: f.x, y: f.y, z: f.z, yaw: f.yaw, n: f.n, stance: f.stance, lift: f.lift, glitch: f.glitch, sw: f.sw ? { ...f.sw } : null })),
  stance: S.stance, vI: S.vI, t: S.t, T: S.T, vRef: S.vRef, cop: S.cop, xi: S.xi, omega: S.omega, mode: S.mode, stumble: S.stumble,
  fall: S.fall ? { px: S.fall.px, py: S.fall.py, pz: S.fall.pz, dir: S.fall.dir, L: S.fall.L, L0: S.fall.L0, th: S.fall.th, thd: S.fall.thd, why: S.fall.why, yaw: S.fall.yaw, settle: S.fall.settle, impact: S.fall.impact, fwdDot: S.fall.fwdDot, th0: nul(S.fall.th0), Lg: nul(S.fall.Lg) } : null,
  getup: S.getup, downT: S.downT, hp: S.hp, dmgTaken: S.dmgTaken, glitch: S.glitch, blind: S.blind, armed: S.armed, alive: S.alive, crouch: S.crouch, run: S.run, speed: S.speed, servo: S.servo,
  time: S.time, stepCount: S.stepCount, falls: S.falls, bodyH: S.bodyH,
  stats: { maxStretch: S.stats.maxStretch, minFootClear: S.stats.minFootClear, legStop: nul(S.stats.legStop) },
  prep: S.prep ? { st: S.prep.st, t: S.prep.t, dx: nul(S.prep.dx), dz: nul(S.prep.dz) } : null,
  plan: nul(S.plan), dev: nul(S.dev), slope: nul(S.slope), stepT0: nul(S.stepT0), stepC: nul(S.stepC), vRefStep: nul(S.vRefStep),
});
const poseOf = S => { const P = S.pose(); return snap({ ground: P.ground, pelvis: P.pelvis, chest: P.chest, head: P.head, muzzle: P.muzzle, f: P.basis.f, u: P.basis.u, tf: P.torso.f,
  legs: P.legs.map(L => [...L.hip, ...L.knee, ...L.hock, ...L.toe, ...L.n, L.stretch, ...L.footF]), arms: P.arms.map(A => [...A.sh, ...A.elbow, ...A.hand]), gun: [...P.gun.pos, ...P.gun.f, ...P.gun.u] }); };
const hitSer = h => ({ calibre: h.calibre, mass: h.mass, velocity: h.velocity, energy: h.energy, direction: [h.direction.x, h.direction.y, h.direction.z], part: h.part, point: h.point ? [h.point.x, h.point.y, h.point.z] : null, type: h.type, pen: h.pen, impulse: h.impulse, side: h.side, weapon: h.weapon });
const cmdSer = c => ({ vx: nul(c.vx), vz: nul(c.vz), crouch: nul(c.crouch), aim: nul(c.aim), aimYaw: nul(c.aimYaw), aimPitch: nul(c.aimPitch), look: nul(c.look), face: nul(c.face), run: !!c.run });

const island = RW.sandboxIsland(1980), W = RW.makeWorldQuery(island);
const islandEnv = { height: island.height, normal: (x, z) => W.normal(x, z) };
const envs = { flat: flatEnv(), island: islandEnv };
const envOf = e => e.k === 'flat' ? flatEnv(e.y ?? 0) : e.k === 'slope' ? slopeEnv(e.deg, e.dir) : islandEnv;

const cases = [];
// run one scenario: secs at dt; cmd(t, S) -> cmd; ops(t, S, i) -> [ ['hit', h] | ['push', [jx, jy, jz]] ]
function scenario(name, envd, place, secs, dt, cmd, ops = () => [], every = 5) {
  const env = envOf(envd), S = createStrider({ id: 3 }); S.place(place[0], place[1], place[2], env);
  const frames = [];
  let i = 0;
  for (let t = 0; t < secs; t += dt, i++) {
    const pre = st(S), c = cmd(t, S), oo = ops(t, S, i), rec = [];
    for (const [k, a] of oo) {
      if (k === 'hit') { draws = []; const res = S.hit(a); rec.push({ k, h: hitSer(a), res: [res.part, res.dmg, res.pen], draws }); draws = null; }
      else { S.push(a[0], a[1], a[2]); rec.push({ k, j: a }); }
    }
    const ev = S.step(dt, c, env);
    if (i % every === 0 || oo.length) frames.push({ i, pre, ops: rec, cmd: cmdSer(c), dt, post: st(S), ev, pose: poseOf(S) });
  }
  cases.push({ name, input: { env: envd, place }, output: { frames, end: st(S) } });
}
const DT = 1 / 60;
scenario('walk', { k: 'flat' }, [0, 0, 0], 6, DT, () => ({ vx: 0, vz: -STRIDER.WALK }));
scenario('run', { k: 'flat' }, [0, 0, 0], 6, DT, () => ({ vx: 0, vz: -STRIDER.RUN, run: true }));
for (const [deg, k, run] of [[20, 0, false], [20, 3, false], [20, 6, true], [20, 1, true], [26, 2, false]]) {
  const h = k * Math.PI / 4, sp = run ? STRIDER.RUN : (deg > 20 ? 1.6 : STRIDER.WALK);
  scenario(`slope${deg}.${k}.${run ? 'run' : 'walk'}`, { k: 'slope', deg, dir: 0 }, [0, 0, 0], 8, DT, () => ({ vx: -Math.sin(h) * sp, vz: -Math.cos(h) * sp, run }));
}
// the island, roaming between random points (the bench's loop at 30 Hz)
for (const run of [false, true]) {
  let goal = null; const RR = mulberry32(run ? 3 : 4);
  scenario(`island.${run ? 'run' : 'walk'}`, { k: 'island' }, [-30 + RR() * 60, -30 + RR() * 60, RR() * 6], 25, 1 / 30, (t, S) => {
    if (!goal || Math.hypot(goal[0] - S.c[0], goal[1] - S.c[2]) < 3) do { goal = [-150 + RR() * 300, -150 + RR() * 300]; } while (W.isWater(goal[0], goal[1]));
    const [ux, uz] = W.steer(S.c[0], S.c[2], goal[0] - S.c[0], goal[1] - S.c[2], 0.6, 5), sp = run ? 4.2 : 1.6;
    return { vx: ux * sp, vz: uz * sp, run };
  });
}
// pushes (the bench's) and knock-downs
for (const [J, dirDeg, walking] of [[400, 0, false], [400, 180, false], [240, 90, false], [300, 270, true], [900, 90, false], [1400, 200, true]]) {
  scenario(`push.${J}.${dirDeg}${walking ? '.walk' : ''}`, { k: 'flat' }, [0, 0, 0], 9, DT, () => (walking ? { vx: 0, vz: -1.6 } : {}),
    (t) => Math.abs(t - 2) < DT / 2 ? [['push', [Math.sin(dirDeg * Math.PI / 180) * J, 0, -Math.cos(dirDeg * Math.PI / 180) * J]]] : []);
}
// hits
scenario('hits.rifle', { k: 'flat' }, [0, 0, 0], 8, DT, () => ({ vx: 0, vz: -1.6 }), (t, S, i) => t > 3 && t < 6 && i % 6 === 0 ? [['hit', HIT.hitFromAmmo('rifle', { dir: [1, 0, 0], part: 'thorax', side: 1 })]] : []);
scenario('hits.mg', { k: 'flat' }, [0, 0, 0], 7, DT, () => ({ vx: 0, vz: -4.2, run: true }), (t, S, i) => t > 3 && t < 3.5 && i % 4 === 0 ? [['hit', HIT.hitFromAmmo('mg', { dir: [1, 0, 0], part: S.stance === 0 ? 'legL' : 'legR', side: 1 })]] : []);
scenario('hits.head', { k: 'flat' }, [0, 0, 0], 3, DT, () => ({ vx: 0.5, vz: -1 }), (t, S, i) => i > 30 && i < 54 && i % 2 === 0 ? [['hit', HIT.hitFromAmmo('rifle', { dir: [0, 0, 1], part: 'head', side: 1 })]] : []);
scenario('hits.law', { k: 'flat' }, [0, 0, 0], 4, DT, () => ({}), (t, S, i) => i === 20 ? [['hit', HIT.hitFromAmmo('law', { dir: [0, 0, 1], part: 'thorax', side: 1 })]] : [], 3);
scenario('hits.hmg', { k: 'flat' }, [0, 0, 0], 7, DT, () => ({}), (t, S, i) => i >= 10 && i < 16 ? [['hit', HIT.hitFromAmmo('hmg', { dir: [1, 0, 0], part: 'legR', side: 1 })]] : [], 3);
// a hit by point on an upright machine (the part from the pose) and on one that is down (the die), a stomach shot
// out (the gyro), blasts
scenario('hits.points', { k: 'slope', deg: 10, dir: 1 }, [0, 0, 0.4], 12, DT, (t) => ({ vx: Math.sin(t * 0.7) * 2, vz: -1.5, run: true }), (t, S, i) => {
  const out = [];
  if (i % 9 === 0 && i < 600) { const p = S.pose(), y = p.ground + r.range(-0.1, 2.3), lat = r.range(-0.5, 0.5), [lx, lz] = [-Math.cos(S.yaw), Math.sin(S.yaw)];
    out.push(['hit', HIT.normalizeHit({ calibre: 7.62, mass: 0.0095, velocity: 830, type: r.pick(['ball', 'ap']), point: [S.c[0] + lx * lat, y, S.c[2] + lz * lat], dir: [r.range(-1, 1), r.range(-0.2, 0.2), r.range(-1, 1)], side: 1 })]); }
  if (i === 200) out.push(['hit', HIT.hitFromAmmo('hmg', { dir: [1, 0, 0], part: 'stomach', side: 1 })], ['hit', HIT.hitFromAmmo('hmg', { dir: [1, 0, 0], part: 'stomach', side: 1 })], ['hit', HIT.hitFromAmmo('hmg', { dir: [1, 0, 0], part: 'stomach', side: 1 })]);
  if (i === 300 || i === 420) out.push(['hit', HIT.normalizeHit({ type: 'blast', energy: 30000, impulse: 700, dir: [0.6, 0.3, -0.7], side: 1 })]);
  return out;
}, 4);
scenario('hits.down', { k: 'flat', y: 1.5 }, [5, -3, 1], 10, DT, () => ({}), (t, S, i) => {
  if (i === 30) return [['push', [900, 0, 0]]];
  if (i > 60 && i % 7 === 0 && i < 400) return [['hit', HIT.normalizeHit({ calibre: 5.56, mass: 0.004, velocity: 900, point: [S.c[0] + r.range(-0.4, 0.4), S.c[1] + r.range(-0.5, 0.5), S.c[2]], dir: [0, -0.3, 1], side: 1 })]];
  if (i === 450) return [['hit', HIT.hitFromAmmo('law', { dir: [0, 0, 1], part: 'thorax', side: 1 })]];
  return [];
}, 4);
// a wandering command: aim points, aim yaws, look, face, crouch, run
{
  let c = {}, next = 0;
  scenario('wander', { k: 'island' }, [10, 20, 0], 30, DT, (t, S) => {
    if (t >= next) {
      next = t + r.range(0.3, 2.5);
      c = { vx: r() < 0.2 ? 0 : r.range(-4, 4), vz: r() < 0.2 ? 0 : r.range(-4, 4), run: r() < 0.5 };
      if (r() < 0.3) c.crouch = r.range(0, 1);
      const u = r();
      if (u < 0.35) c.aim = [S.c[0] + r.range(-60, 60), S.c[1] + r.range(-5, 8), S.c[2] + r.range(-60, 60)];
      else if (u < 0.6) { c.aimYaw = r.range(-4, 4); if (r() < 0.5) c.aimPitch = r.range(-0.6, 0.6); }
      if (r() < 0.25) c.look = r.range(-3, 3);
      if (r() < 0.2) c.face = r.range(-3, 3);
      if (Math.hypot(S.c[0], S.c[2]) > 120) { c.vx = -S.c[0] * 0.03; c.vz = -S.c[2] * 0.03; }
    }
    return c;
  });
}
report(writeGolden('war/strider.json', { module: 'units/runaway/strider', cases }));
