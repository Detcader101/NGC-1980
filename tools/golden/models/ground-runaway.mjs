#!/usr/bin/env node
// Golden traces for the RUNAWAY's ground machines: game/js/units/runaway/stridermodel.js buildStrider (the xm7 with a
// stencil tag, the coil carbine without), hovertankmodel.js buildHoverTank, mbtmodel.js buildMBT ('m1a2', 't90m'),
// RenderKit surface on, canvases from the stub. Per model:
//   <m>-build      every object (name, type, parent, visible, renderOrder, matrixWorld; per mesh its geometry digest and
//                  material), the hover tank's shadow group apart, the constants the model reads
//   <m>-update-<k> update(...) in sequence: its input (the STRIDER: S.pose() of a strider walked by strider.js, and the
//                  flags update reads; the hover tank and the MBT: their sim state as update reads it), the objects,
//                  every material's colour / opacity
//   <m>-materials  the material table after the sequence
// Rust: native/crates/ngc-models-ground/tests/runaway.rs.
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from './_support/canvas-stub.mjs';
import { recorder } from './_support/warwalk.mjs';

useThree();
installCanvasStub();
const SM = await game('units/runaway/stridermodel.js');
const HM = await game('units/runaway/hovertankmodel.js');
const MM = await game('units/runaway/mbtmodel.js');
const ST = await game('units/runaway/strider.js');
const { RW7 } = await game('units/runaway/hovertank.js');
const { MBT } = await game('units/runaway/mbt.js');

const cases = [];
const J = o => JSON.parse(JSON.stringify(o));
function record(key, built, updates, extra = {}) {
  const R = recorder();
  const b = R.walk(built.group, true);
  const out = { objects: b.rows, geometries: b.geoList, ...extra };
  if (built.shadow && !built.shadow.parent) { const s = R.walk(built.shadow, true); out.shadow = { objects: s.rows, geometries: s.geoList }; }
  cases.push({ name: `${key}-build`, input: {}, output: out });
  for (const [k, u] of updates.entries()) {
    const input = u();
    const o = { objects: R.walk(built.group, false).rows, materials: R.colours() };
    if (built.shadow && !built.shadow.parent) o.shadow = R.walk(built.shadow, false).rows;
    cases.push({ name: `${key}-update-${k}`, input, output: o });
  }
  cases.push({ name: `${key}-materials`, input: {}, output: R.materials() });
}

// ---- the STRIDER: a real strider.js machine walked between the updates; update reads S.pose() and these flags
function striderUpdates(V, id) {
  const env = ST.flatEnv(), S = ST.createStrider({ id }); S.place(0, 0, 0.3, env);
  const flags = () => ({ up: S.up, headYaw: S.headYaw, headPitch: S.headPitch, armed: S.armed, hpWeapon: S.hp.weapon, c: S.c.slice(), alive: S.alive, dmgTaken: S.dmgTaken, glitch: { ...S.glitch }, id: S.id });
  const run = (n, cmd) => { for (let i = 0; i < n; i++) S.step(1 / 30, cmd, env); };
  const at = (dt, time) => { const pose = J(S.pose()); V.update(S, dt, time); return { pose, ...flags(), dt, time }; };
  return [
    () => at(0.016, 0.4),
    () => { run(30, { vx: 0, vz: -1.2 }); S.headYaw = 0.4; S.headPitch = -0.1; return at(0.033, 1.5); },
    () => { run(20, { vx: 0.8, vz: -0.6 }); S.glitch.gyro = 0.5; return at(0.05, 2.03); },
    () => { run(10, {}); S.dmgTaken = 30; S.glitch.gyro = 0; return at(0.05, 3.71); },
    () => { S.armed = false; S.hp.weapon = 0; S.dmgTaken = 0; return at(0.1, 4.2); },
    () => { S.kill(); run(40, {}); return at(0.033, 6.6); },
  ];
}
{
  const V = SM.buildStrider({ weapon: 'xm7', tag: 'RW1-07' });
  record('strider', V, striderUpdates(V, 7), { STRIDER: { THIGH: ST.STRIDER.THIGH, SHIN: ST.STRIDER.SHIN, HOCK_UP: ST.STRIDER.HOCK_UP, HOCK_BACK: ST.STRIDER.HOCK_BACK } });
}
{
  const V = SM.buildStrider({ weapon: 'coil' });
  record('strider-coil', V, striderUpdates(V, 12));
}

// ---- the RW-7 hover tank: update(T, dt, time, groundY) reads T.p, T.q, T.turretYaw, T.gunPitch, T.fan, T.alive, T.yaw
{
  const V = HM.buildHoverTank({ tag: 'RW7-03' });
  const q = (y, p) => { const a = [Math.sin(p / 2) * Math.cos(y / 2), Math.cos(p / 2) * Math.sin(y / 2), -Math.sin(p / 2) * Math.sin(y / 2), Math.cos(p / 2) * Math.cos(y / 2)]; return a; };
  const states = [
    { T: { p: [0, 1.0, 0], q: [0, 0, 0, 1], turretYaw: 0, gunPitch: 0, fan: [1, 1, 1, 1], alive: true, yaw: 0 }, dt: 0.016, time: 0.5 },
    { T: { p: [12, 1.3, -40], q: q(0.7, 0.05), turretYaw: -0.6, gunPitch: 0.12, fan: [0.9, 1, 0.8, 0.95], alive: true, yaw: 0.7 }, dt: 0.033, time: 1.2, groundY: 0.4 },
    { T: { p: [14, 1.1, -42], q: q(0.9, -0.03), turretYaw: 1.4, gunPitch: -0.05, fan: [0.2, 0.1, 0.3, 0.0], alive: true, yaw: 0.9 }, dt: 0.1, time: 2.4, groundY: 0.5 },
    { T: { p: [14, 0.6, -42], q: q(0.9, 0.0), turretYaw: 1.4, gunPitch: -0.05, fan: [0, 0, 0, 0], alive: false, yaw: 0.9 }, dt: 0.05, time: 3.0 },
  ];
  record('hovertank', V, states.map(s => () => { V.update(s.T, s.dt, s.time, s.groundY); return s; }), { RW7: { L: RW7.L, W: RW7.W, SKIRT_Y: RW7.SKIRT_Y, CELLS: RW7.CELLS } });
}

// ---- the seized MBTs: update(T, dt, time) reads T.drive (p, yaw, pitch, roll, wheelSpin), T.turretYaw, T.gunPitch, T.alive
for (const type of ['m1a2', 't90m']) {
  const V = MM.buildMBT(type, { tag: type === 'm1a2' ? 'RW-A1 4' : 'RW-T9 5' });
  const states = [
    { T: { drive: { p: [0, 0, 0], yaw: 0, pitch: 0, roll: 0, wheelSpin: [0, 0] }, turretYaw: 0, gunPitch: 0, alive: true }, dt: 0.016, time: 0.5 },
    { T: { drive: { p: [30, 2.1, -12], yaw: 2.2, pitch: 0.04, roll: -0.02, wheelSpin: [3.1, 2.7] }, turretYaw: -0.8, gunPitch: 0.15, alive: true }, dt: 0.033, time: 1.1 },
    { T: { drive: { p: [33, 2.4, -15], yaw: 2.5, pitch: -0.06, roll: 0.03, wheelSpin: [-7.5, 12.25] }, turretYaw: 2.9, gunPitch: -0.1, alive: false }, dt: 0.1, time: 2.0 },
  ];
  const P = MBT[type];
  record(type, V, states.map(s => () => { V.update(s.T, s.dt, s.time); return s; }), { MBT: { hullL: P.hullL, W: P.W, clearance: P.clearance, trackW: P.trackW, gauge: P.gauge, contactL: P.contactL, wheels: P.wheels, wheelR: P.wheelR, turretRing: P.turretRing, gunL: P.gunL, gunY: P.gunY, gunZ: P.gunZ } });
}
report(writeGolden('models/ground-runaway.json', { module: 'stridermodel.js, hovertankmodel.js, mbtmodel.js', cases }));
