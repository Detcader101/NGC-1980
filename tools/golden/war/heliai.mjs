#!/usr/bin/env node
// Golden traces for the Huey's AI pilot: game/js/units/commander/heliai.js. Rust side:
// native/crates/ngc-war/src/heliai.rs.
//
//   node tools/golden/war/heliai.mjs
//
// The commanderbench's flights (tools/commanderbench.mjs: to a pad over a hill, onto a deck under way, out of a fast
// low descent, left on the ground, a loaded departure by rising ground, and an airlift hover over a spot) on the real
// flight model (hueyfm.js). Every 6th frame: the AI's state, what it reads of the Huey (forward, attitude, heading,
// position, velocity, rates, landed, the applied controls, torque), the target, every ground query and its answer;
// then the controls it returns and its state after: the Rust test steps the AI once from each.
import { writeGolden, report } from '../lib.mjs';
const { FM, THREE } = await import('../../hueypilot.mjs');
const { createHeliAI } = await import('../../../game/js/units/commander/heliai.js');

const DT = 1 / 60, V = (x, y, z) => new THREE.Vector3(x, y, z);
const v3 = v => [v.x, v.y, v.z];
function huey(pos, vel, yaw = 0, coll = 0.42) {
  const H = FM.createHueySim(9.81); H.reset(pos, yaw, false, 1); H.vel.copy(vel); H.fuelKg = FM.UH1H.FUEL_KG * 0.7; H.c.coll = coll; return H;
}
const aiSer = AI => ({ phase: AI.phase, engaged: !!AI.target, t: AI.t, i: { ...AI.i }, ctl: { ...AI.ctl }, hdg: AI.hdg, err: AI.err });
const view = H => { const f = new THREE.Vector3(); H.forward(f); const a = H.attitude(); return { forward: v3(f), pitch: a.pitch, roll: a.roll, heading: H.heading(), pos: v3(H.pos), vel: v3(H.vel), w: v3(H.w), landed: !!H.landed, c: [H.c.coll, H.c.lon, H.c.lat, H.c.ped], torque: H.torque }; };
const tSer = T => T ? { x: T.x, y: T.y, z: T.z, vx: T.vx ?? 0, vz: T.vz ?? 0, hdg: T.hdg ?? null, gentle: !!T.gentle, hover: T.hover ?? null, cruise: T.cruise ?? null } : null;

const cases = [];
function fly(name, H, AI, env, secs, target, phase0) {
  AI.engage(H, target); if (phase0) AI.phase = phase0;
  const frames = [];
  let landedT = -1;
  for (let t = 0, i = 0; t < secs; t += DT, i++) {
    const rec = i % 6 === 0;
    const before = rec ? aiSer(AI) : null, hv = rec ? view(H) : null, ground = [];
    const T = rec ? tSer(AI.target && AI.target()) : null;
    const g = rec ? (x, z) => { const r = env.ground(x, z); ground.push([x, z, r]); return r; } : env.ground;
    const c = AI.step(H, DT, { ground: g });
    if (rec) frames.push({ before, h: hv, target: T, ground, ctl: c ? { ...c } : null, after: aiSer(AI) });
    const e = H.step(DT, { throttle: 1, gov: 'AUTO', fuel: true, ...c }, env);
    if (env.tick) env.tick(DT);
    if (H.dead) break;
    if (AI.phase === 'landed' && landedT < 0) landedT = t;
    if (landedT >= 0 && t - landedT > 3) break;
    void e;
  }
  cases.push({ name, input: {}, output: { frames } });
}
{   // to a pad 420 m away over a hill
  const pad = { x: 300, y: 6, z: -290 };
  const ground = (x, z) => 6 + 40 * Math.exp(-((x - 150) ** 2 + (z + 145) ** 2) / (2 * 40 * 40));
  fly('pad', huey(V(0, 60, 0), V(0, 0, -22)), createHeliAI(), { groundY: ground, water: false, ground }, 120, () => ({ x: pad.x, y: pad.y, z: pad.z, vx: 0, vz: 0, hdg: null }));
}
{   // onto a deck under way
  const ship = { x: 200, z: 0, yaw: Math.PI / 2, v: 7, DECK: 18 };
  const fw = () => [-Math.sin(ship.yaw), -Math.cos(ship.yaw)];
  const local = (x, z) => { const dx = x - ship.x, dz = z - ship.z, c = Math.cos(ship.yaw), s = Math.sin(ship.yaw); return [dx * c - dz * s, dx * s + dz * c]; };
  const onDeck = (x, z) => { const [lx, lz] = local(x, z); return Math.abs(lx) < 18 && Math.abs(lz) < 130; };
  const ground = (x, z) => onDeck(x, z) ? ship.DECK : 0;
  const env = { groundY: (x, z) => onDeck(x, z) ? ship.DECK : -20, water: (x, z) => !onDeck(x, z), ground,
    surfVel: (x, z) => onDeck(x, z) ? { vx: fw()[0] * ship.v, vy: 0, vz: fw()[1] * ship.v, w: 0, cx: ship.x, cz: ship.z } : null,
    tick: dt => { const [fx, fz] = fw(); ship.x += fx * ship.v * dt; ship.z += fz * ship.v * dt; } };
  const spot = () => { const lx = -2, lz = 32, c = Math.cos(ship.yaw), s = Math.sin(ship.yaw), [fx, fz] = fw(); return { x: ship.x + lx * c + lz * s, y: ship.DECK, z: ship.z - lx * s + lz * c, vx: fx * ship.v, vz: fz * ship.v, hdg: -ship.yaw }; };
  fly('deck', huey(V(-150, 45, 120), V(15, 0, 0), -Math.PI / 2), createHeliAI(), env, 150, spot);
}
{   // a fast, low, descending run
  const ground = () => 0;
  fly('fastlow', huey(V(0, 25, 0), V(0, -4, -45), 0, 0.3), createHeliAI(), { groundY: ground, water: false, ground }, 150, () => ({ x: 0, y: 0, z: -900, vx: 0, vz: 0, hdg: null }));
}
{   // left on the ground
  const ground = () => 0, H = FM.createHueySim(9.81); H.reset(V(0, 1.9, 0), 0, true, 1);
  fly('landed', H, createHeliAI(), { groundY: ground, water: false, ground }, 5, () => ({ x: 50, y: 0, z: 0 }));
}
{   // a loaded departure beside rising ground
  const ground = (x, z) => 12 + 10 * Math.exp(-((x - 35) ** 2 + z * z) / 300);
  const H = FM.createHueySim(9.81); H.reset(V(0, ground(0, 0) + 1.9, 0), 0.3, true, 1); H.extraMass = 630;
  fly('loaded', H, createHeliAI(), { groundY: ground, water: false, ground }, 160, () => ({ x: 230, y: 12, z: 0 }), 'transit');
}
{   // AIRLIFT: a load on the hook (gentle), a hover held over the spot, a cruise speed
  const ground = (x, z) => 3 + 0.02 * x;
  fly('airlift', huey(V(-200, 70, 50), V(10, 0, 0), 1.2), createHeliAI(), { groundY: ground, water: false, ground }, 120, () => ({ x: 150, y: 3 + 0.02 * 150, z: -80, vx: 0, vz: 0, hdg: 0.4, gentle: true, hover: 6, cruise: 18 }));
}
report(writeGolden('war/heliai.json', { module: 'units/commander/heliai', cases }));
