#!/usr/bin/env node
// Golden traces for the seized MBTs' drive adapter: game/js/units/groundwar/mbttrack.js createTrackDrive (the driver on
// trackfm's controls, sync, setDetail between trackfm and the placeholder, slopeUnder) under runaway/mbt.js (the
// autopilot, turret and gun, fire, hits). Rust side: native/crates/ngc-war/src/groundwar/mbttrack.rs (TrackDrive) and
// runaway/mbt.rs. Every recorded frame is ONE step from the JS's state: the MBT, the adapter's outputs, the placeholder
// it keeps for the lite level, and trackfm's whole state (tools/golden/ground/_support/armor.mjs: inputs(), the
// instrumented closure state), loaded and stepped once.
//
//   node tools/golden/war/mbtdrive.mjs
//
// Both tanks on paved flat ground, on a 25 % dirt ramp and on the armour test ground (terrain, soils, water,
// obstacles): the autopilot to points, faces, turret and gun slews, manual throttle / steer / brake (pivot turns,
// reverse, braking from speed), the level of detail switched off and on while moving, the gun fired, hits (their dice).
import { writeGolden, report, sampler, mulberry32 } from '../lib.mjs';
import { envOf, inputs, TG } from '../ground/_support/armor.mjs';
const { createTrackDrive } = await import('../../../game/js/units/groundwar/mbttrack.js');
const { createMBT, MBT } = await import('../../../game/js/units/runaway/mbt.js');
const HIT = await import('../../../game/js/units/runaway/hit.js');
const MR = mulberry32(19800061);
let draws = null;
Math.random = () => { const v = MR(); if (draws) draws.push(v); return v; };
const r = sampler(19800062);
const nul = v => v === undefined ? null : v;
const snap = o => JSON.parse(JSON.stringify(o, (k, v) => (typeof v === 'number' && !Number.isFinite(v) ? null : v)));

const st = T => {
  const D = T.drive, L = D.lite;
  return snap({ mbt: { turretYaw: T.turretYaw, gunPitch: T.gunPitch, reload: T.reload, hp: { ...T.hp }, alive: T.alive, events: T.events },
    drive: { p: D.p, yaw: D.yaw, pitch: D.pitch, roll: D.roll, speed: D.speed, yawRate: D.yawRate, wheelSpin: D.wheelSpin, engine: D.engine, full: D.full, rpm: D.rpm, gear: D.gear },
    lite: { p: L.p, yaw: L.yaw, pitch: L.pitch, roll: L.roll, speed: L.speed, yawRate: L.yawRate, wheelSpin: L.wheelSpin, engine: L.engine, slip: L.slip },
    sim: inputs(D.sim) });
};
const hitSer = h => ({ calibre: h.calibre, mass: h.mass, velocity: h.velocity, energy: h.energy, direction: [h.direction.x, h.direction.y, h.direction.z], part: h.part,
  point: h.point ? [h.point.x, h.point.y, h.point.z] : null, type: h.type, pen: h.pen, impulse: h.impulse, side: h.side, weapon: h.weapon });

const cases = [];
const DT = 1 / 30;
function run(name, ty, desc, place, secs, plan, every = 9) {
  const env = desc.kind === 'testground' ? { ...TG.ENV, desc } : envOf(desc);
  const T = createMBT(MBT[ty], { id: 7, drive: createTrackDrive }); T.place(place[0], place[1], place[2], env);
  const frames = [];
  for (let i = 0; i < Math.round(secs / DT); i++) {
    const t = i * DT, p = plan(t, T, i), rec = i % every === 0 || p.detail !== undefined || p.hit || p.fire;
    const pre = rec ? st(T) : null;
    draws = [];
    const ops = [];
    if (p.detail !== undefined) { T.drive.setDetail(p.detail, env); ops.push(['detail', p.detail]); }
    if (p.fire) ops.push(['fire', T.fire()]);
    if (p.hit) { const h = HIT.hitFromAmmo(p.hit.ammo, { dir: p.hit.dir, part: p.hit.part, side: 1 }); const res = T.hit(h); ops.push(['hit', hitSer(h), res ? [nul(res.part), res.dmg, nul(res.pen)] : null]); }
    const cmd = { ...p.cmd };
    const ev = T.step(DT, cmd, env);
    if (rec) frames.push({ i, pre, ops, cmd: snap({ throttle: nul(p.cmd.throttle), steer: nul(p.cmd.steer), brake: nul(p.cmd.brake), vx: nul(p.cmd.vx), vz: nul(p.cmd.vz), face: nul(p.cmd.face), turret: nul(p.cmd.turret), gun: nul(p.cmd.gun) }),
      brakeOut: nul(cmd.brake), draws, post: st(T), ev: snap(ev), dev: snap(T.drive.events) });
    draws = null;
  }
  cases.push({ name, input: { ty, env: desc, place }, output: { frames } });
}
const ROAD = { kind: 'flat', surface: 'paved', water: -1000 };
const RAMP = { kind: 'ramp', z0: -30, grade: 0.25, surface: 'dirt', water: -1000 };
for (const ty of ['m1a2', 't90m']) {
  // the autopilot to a run of points, the turret tracking one, the gun fired now and then, a hit or two
  let goal = [0, -120];
  run(`auto.${ty}`, ty, ROAD, [0, 0, 0], 40, (t, T, i) => {
    if (Math.hypot(goal[0] - T.p[0], goal[1] - T.p[2]) < 8) goal = [r.range(-150, 150), r.range(-150, 150)];
    const c = { vx: (goal[0] - T.p[0]) * 0.1, vz: (goal[1] - T.p[2]) * 0.1, turret: Math.atan2(-(40 - T.p[0]), -(-60 - T.p[2])), gun: 0.05 };
    if (t > 30) c.face = 1.2;
    return { cmd: c, fire: i % 200 === 100, hit: i === 450 || i === 700 ? { ammo: r.pick(['hmg', 'law']), dir: [r.range(-1, 1), -0.1, r.range(-1, 1)], part: r.pick([undefined, 'turret', 'tracks', 'engine']) } : null,
      detail: i === 600 ? false : i === 690 ? true : undefined };
  });
  // manual: full throttle, a brake from speed, a pivot, reverse, the ramp
  run(`manual.${ty}`, ty, RAMP, [0, 20, 0], 30, (t) => ({ cmd: t < 8 ? { throttle: 1 } : t < 11 ? { brake: 1 } : t < 15 ? { steer: 1 } : t < 20 ? { throttle: -0.7, steer: -0.3 } : { throttle: 0.8, steer: Math.sin(t) * 0.6 } }), 7);
}
// the test ground's terrain, soils and water, the level of detail flipped while moving
run('ground.m1a2', 'm1a2', { kind: 'testground' }, [0, -40, 0.3], 30, (t, T, i) => ({ cmd: { vx: Math.sin(t * 0.2) * 6, vz: -6 }, detail: i === 300 ? false : i === 420 ? true : undefined }), 8);
report(writeGolden('war/mbtdrive.json', { module: 'units/groundwar/mbttrack (drive) + runaway/mbt', cases }));
