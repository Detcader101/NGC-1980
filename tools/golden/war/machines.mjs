#!/usr/bin/env node
// Golden traces for the RUNAWAY's vehicles: game/js/units/runaway/hovertank.js (the RW-7: cushion cells, skirt contact,
// vectoring, trim, recoil, damage) and mbt.js (the seized M1A2 / T-90M on the placeholder drive: force balance, skid
// steer, the autopilot, turret, gun, damage). Rust side: native/crates/ngc-war/src/runaway/hovertank.rs, mbt.rs.
//
//   node tools/golden/war/machines.mjs
//
// Scenarios after runawaybench.mjs parts B and C plus manual and autopilot commands, turret / gun slews, hits (with
// their dice), shots and kills. Every 4th frame (and every frame with an operation) is recorded: the whole state
// before, the operations, the command, the state after and the events.
import { writeGolden, report, sampler, mulberry32 } from '../lib.mjs';

const HT = await import('../../../game/js/units/runaway/hovertank.js');
const MB = await import('../../../game/js/units/runaway/mbt.js');
const ST = await import('../../../game/js/units/runaway/strider.js');
const RW = await import('../../../game/js/units/runaway/rwworld.js');
const HIT = await import('../../../game/js/units/runaway/hit.js');
const { createHoverTank, RW7 } = HT, { createMBT, MBT } = MB, { flatEnv, slopeEnv } = ST;
const r = sampler(19800017);
const R = mulberry32(19800018);
let draws = null;
Math.random = () => { const v = R(); if (draws) draws.push(v); return v; };
const nul = v => v === undefined ? null : v;
const snap = o => JSON.parse(JSON.stringify(o));
const island = RW.sandboxIsland(1980), W = RW.makeWorldQuery(island);
const islandEnv = { height: island.height, normal: (x, z) => W.normal(x, z) };
const envOf = e => e.k === 'flat' ? flatEnv(e.y ?? 0) : e.k === 'slope' ? slopeEnv(e.deg, e.dir) : e.k === 'flatn' ? { height: () => e.y, normal: () => [0, 1, 0] } : islandEnv;
const hitSer = h => ({ calibre: h.calibre, mass: h.mass, velocity: h.velocity, energy: h.energy, direction: [h.direction.x, h.direction.y, h.direction.z], part: h.part, point: h.point ? [h.point.x, h.point.y, h.point.z] : null, type: h.type, pen: h.pen, impulse: h.impulse, side: h.side, weapon: h.weapon });

const htSt = T => snap({ p: T.p, v: T.v, q: T.q, w: T.w, vInt: T.vInt, attI: T.attI, fan: T.fan, fanCmd: T.fanCmd, press: T.press, gap: T.gap, gapRate: T.gapRate, contact: T.contact,
  turretYaw: T.turretYaw, gunPitch: T.gunPitch, turretTgt: T.turretTgt, gunTgt: T.gunTgt, hp: T.hp, fanHp: T.fanHp, alive: T.alive, time: T.time, lift: T.lift, speed: T.speed, drift: T.drift,
  vec: T.vec, recoil: T.recoil, charge: T.charge, pdCool: T.pdCool, stats: T.stats, rideI: nul(T.rideI), yaw: T.yaw, tilt: T.tilt(), muzzle: T.muzzle(), gunDir: T.gunDir() });
const mbSt = T => snap({ p: T.drive.p, yaw: T.drive.yaw, pitch: T.drive.pitch, roll: T.drive.roll, speed: T.drive.speed, yawRate: T.drive.yawRate, wheelSpin: T.drive.wheelSpin, engine: T.drive.engine, slip: T.drive.slip,
  turretYaw: T.turretYaw, gunPitch: T.gunPitch, reload: T.reload, hp: T.hp, alive: T.alive, muzzle: T.muzzle(), gunDir: T.gunDir() });
const htCmd = c => ({ lift: nul(c.lift), fwd: nul(c.fwd), strafe: nul(c.strafe), yaw: nul(c.yaw), vx: nul(c.vx), vz: nul(c.vz), face: nul(c.face), aimAt: nul(c.aimAt), turret: nul(c.turret), gun: nul(c.gun) });
const mbCmd = c => ({ throttle: nul(c.throttle), steer: nul(c.steer), brake: nul(c.brake), vx: nul(c.vx), vz: nul(c.vz), face: nul(c.face), turret: nul(c.turret), gun: nul(c.gun) });

const cases = [];
const DT = 1 / 60;
// kind 'ht' | 'mbt'; ops(t, T, i) -> [['hit', h, fan?] | ['fire'] | ['kill'] | ['set', fn]]
function scenario(kind, name, envd, place, secs, dt, cmd, ops = () => [], every = 4, mbtType = 'm1a2') {
  const env = envOf(envd), T = kind === 'ht' ? createHoverTank({ id: 5 }) : createMBT(MBT[mbtType], { id: 6 });
  T.place(place[0], place[1], place[2], env);
  const st = kind === 'ht' ? htSt : mbSt, cs = kind === 'ht' ? htCmd : mbCmd, frames = [];
  let i = 0;
  for (let t = 0; t < secs; t += dt, i++) {
    const oo = ops(t, T, i), rec = [];
    for (const o of oo) if (o[0] === 'set') o[1](T);
    const c = cmd(t, T), pre = st(T), cin = cs(c);   // (a command function may write the state: ht.fan)
    for (const o of oo) {
      if (o[0] === 'hit') { draws = []; const res = T.hit(o[1]); rec.push({ k: 'hit', h: hitSer(o[1]), fan: nul(o[1].fan), res: res.part === undefined ? null : [res.part, res.dmg, res.pen], draws }); draws = null; }
      else if (o[0] === 'fire') rec.push({ k: 'fire', res: T.fire() });
      else if (o[0] === 'kill') { T.kill(); rec.push({ k: 'kill' }); }
    }
    const ev = T.step(dt, c, env);
    if (i % every === 0 || rec.length) frames.push({ i, pre, ops: rec, cmd: cin, cmdAfter: cs(c), dt, post: st(T), ev });
  }
  cases.push({ name, input: { kind, env: envd, place, mbt: kind === 'mbt' ? mbtType : null }, output: { frames } });
}
// ---- the hover tank (runawaybench B)
scenario('ht', 'ht.hover', { k: 'flat' }, [0, 0, 0], 8, DT, () => ({ vx: 0, vz: 0 }));
scenario('ht', 'ht.heave', { k: 'flat' }, [0, 0, 0], 6, DT, () => ({ vx: 0, vz: 0 }), (t, T, i) => i === 1 ? [['set', T => { T.p[1] = RW7.GAP_T - RW7.SKIRT_Y + 0.3; T.v[1] = 0; }]] : []);
scenario('ht', 'ht.top', { k: 'flat' }, [0, 0, 0], 30, DT, () => ({ vx: 0, vz: -30 }), () => [], 8);
scenario('ht', 'ht.climb20', { k: 'slope', deg: 20, dir: 0 }, [0, 0, 0], 15, DT, () => ({ vx: 0, vz: -8 }));
scenario('ht', 'ht.across20', { k: 'slope', deg: 20, dir: Math.PI / 2 }, [0, 0, 0], 12, DT, () => ({ vx: 0, vz: 0 }));
scenario('ht', 'ht.turn', { k: 'flat' }, [0, 0, 0], 9, DT, t => t < 5 ? { vx: 0, vz: -16 } : { vx: -16, vz: 0 });
scenario('ht', 'ht.weight', { k: 'flat' }, [0, 0, 0], 14, DT, t => ({ vx: 0, vz: 0, turret: t > 1 ? Math.PI : 0 }), () => [], 6);
scenario('ht', 'ht.recoil', { k: 'flat' }, [0, 0, 0], 7, DT, () => ({ vx: 0, vz: 0, aimAt: [30, 4, -200] }), (t, T, i) => i === 360 || i === 390 ? [['set', T => { T.charge = 1; }], ['fire']] : i === 200 ? [['fire']] : []);
scenario('ht', 'ht.fan', { k: 'flat' }, [0, 0, 0], 12, DT, (t, T) => { if (t > 2) T.fanHp[2] = 0; return { vx: 0, vz: t > 5 ? -6 : 0 }; });
{
  const RR = mulberry32(9); let goal = null;
  scenario('ht', 'ht.island', { k: 'island' }, [-40, 60, 0], 60, 1 / 30, (t, T) => {
    if (!goal || Math.hypot(goal[0] - T.p[0], goal[1] - T.p[2]) < 15) do { goal = [-140 + RR() * 280, -140 + RR() * 280]; } while (W.isWater(goal[0], goal[1]));
    const [ux, uz] = W.steer(T.p[0], T.p[2], goal[0] - T.p[0], goal[1] - T.p[2], 2.5, 12, 0.32);
    return { vx: ux * 12, vz: uz * 12 };
  });
}
// manual flying, the lift cut, hits and the dice, a kill
{
  let c = {}, next = 0;
  scenario('ht', 'ht.manual', { k: 'flatn', y: 1 }, [0, 0, 0.5], 20, DT, (t, T) => {
    if (t >= next) { next = t + r.range(0.4, 2); c = { fwd: r.range(-1, 1), strafe: r.range(-1, 1), yaw: r.range(-1, 1) }; if (r() < 0.3) c.lift = r.range(0.2, 1); if (r() < 0.4) c.gun = r.range(-0.3, 0.5); if (r() < 0.4) c.turret = r.range(-4, 4); if (Math.hypot(T.p[0], T.p[2]) > 80) c.fwd = -c.fwd; }
    return c;
  }, (t, T, i) => {
    if (i % 23 !== 7) return [];
    const parts = [undefined, undefined, 'turret', 'fan', 'top', 'front', 'skirt'], part = r.pick(parts);
    const big = r() < 0.04, h = HIT.normalizeHit({ calibre: big ? 30 : 12.7, mass: big ? 0.4 : r.pick([0.045, 0.02]), velocity: r.range(800, 1100), type: r.pick(['ap', 'heat', 'coil', 'ball']), dir: [r.range(-1, 1), r.range(-1, 0.2), r.range(-1, 1)], point: r() < 0.5 ? [T.p[0], T.p[1] + r.range(0, 2), T.p[2]] : undefined, part, side: 1 });
    if (part === 'fan') h.fan = r.int(0, 3);
    return [['hit', h]];
  }, 3);
}
scenario('ht', 'ht.dead', { k: 'island' }, [20, 40, 1], 6, DT, () => ({ vx: 4, vz: -3, aimAt: [0, 10, 0] }), (t, T, i) => i === 60 ? [['kill']] : i === 100 ? [['hit', HIT.hitFromAmmo('law', { dir: [0, 0, 1], side: 1 })], ['fire']] : []);
// ---- the MBTs (runawaybench C) on the placeholder drive
for (const id of ['m1a2', 't90m']) {
  scenario('mbt', `${id}.road`, { k: 'flat' }, [0, 0, 0], 40, DT, () => ({ throttle: 1 }), () => [], 8, id);
  scenario('mbt', `${id}.grade20`, { k: 'slope', deg: 20, dir: 0 }, [0, 0, 0], 30, DT, () => ({ throttle: 1 }), () => [], 8, id);
  // the autopilot to random points (reversing for short moves behind it), the turret and gun on a target
  {
    let c = {}, next = 0;
    scenario('mbt', `${id}.auto`, { k: 'island' }, [10, 30, 2], 40, DT, (t, T) => {
      if (t >= next) { next = t + r.range(1, 5); const p = T.drive.p; c = r() < 0.15 ? { vx: 0, vz: 0, face: r.range(-3, 3) } : { vx: r.range(-8, 8), vz: r.range(-8, 8) }; if (r() < 0.2) { c.vx *= 0.3; c.vz *= 0.3; } if (Math.hypot(p[0], p[2]) > 120) { c.vx = -p[0] * 0.05; c.vz = -p[2] * 0.05; } c.turret = r.range(-4, 4); c.gun = r.range(-0.3, 0.4); }
      return c;
    }, (t, T, i) => i % 97 === 50 ? [['fire']] : [], 4, id);
  }
  {
    let c = {}, next = 0;
    scenario('mbt', `${id}.manual`, { k: 'slope', deg: 8, dir: 1 }, [0, 0, 0.3], 30, DT, (t) => {
      if (t >= next) { next = t + r.range(0.5, 3); c = { throttle: r.range(-1, 1), steer: r.range(-1, 1) }; if (r() < 0.3) c.brake = r.range(0, 1); if (r() < 0.2) c.throttle = 0; }
      return c;
    }, (t, T, i) => {
      if (i % 31 !== 11) return [];
      const part = r.pick([undefined, undefined, undefined, 'turret', 'side', 'rear', 'top']);
      const big = r() < 0.1; return [['hit', HIT.normalizeHit({ calibre: big ? 125 : r.pick([12.7, 30]), mass: big ? 5 : r.pick([0.045, 0.4]), velocity: r.range(800, big ? 1800 : 1100), type: r.pick(['ap', 'heat', 'coil']), pen: big ? r.range(100, 700) : r.range(20, 140), dir: [r.range(-1, 1), r.range(-0.9, 0.2), r.range(-1, 1)], point: r() < 0.5 ? [T.drive.p[0], T.drive.p[1] + r.range(0, 2.5), T.drive.p[2]] : undefined, part, side: 1 })]];
    }, 3, id);
  }
}
report(writeGolden('war/machines.json', { module: 'units/runaway/hovertank+mbt', cases }));
