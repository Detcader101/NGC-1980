#!/usr/bin/env node
// wheeleddmgbench.mjs - the wheeled vehicles' component damage (vehicledamage.js) on the vehicle sim: the parts it
// already had (tyres, engine, radiator, fuel, battery, crew) and the ones ngc/look-damage added (steering gear, brake
// lines / master cylinder, the gearbox slipping), each hit by a round through its place and its effect checked.
//   node tools/wheeleddmgbench.mjs
import { createVehicleSim } from '../game/js/units/wheeled/vehiclefm.js';
import { createDriver } from '../game/js/units/wheeled/driver.js';
import { SURF } from '../game/js/units/wheeled/tyre.js';
import { M151 } from '../game/js/units/wheeled/m151.js';
import { M35 } from '../game/js/units/wheeled/m35.js';
import { createDamage } from '../game/js/units/wheeled/vehicledamage.js';
import { seeded } from '../game/js/sim/damagecore.js';
const G = 9.80665, DT = 1 / 120;
let pass = 0, fail = 0;
const check = (name, ok, got = '', want = '') => { ok ? pass++ : fail++; console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}`.padEnd(80) + ` ${got}${want ? '   (want ' + want + ')' : ''}`); };
const flat = () => ({ g: G, ground: (x, z, o) => { o.h = 0; o.nx = 0; o.ny = 1; o.nz = 0; o.surf = SURF.tarmac; o.vx = o.vy = o.vz = 0; return o; } });
function make(spec, seed = 5) {
  const S = createVehicleSim(spec), D = createDriver(spec, 'auto'); S.reset([0, 0, 0], 0, { running: true }); S.dmg = createDamage(spec, S, seeded(seed)); D.reset(S);
  return { S, D, env: flat() };
}
function run(V, t, input, probe) { const { S, D, env } = V; for (let k = 0, n = Math.round(t / DT); k < n; k++) { const inp = typeof input === 'function' ? input(S, k * DT) : input; const c = inp.raw ? inp.raw : D.update(S, inp, DT); S.step(DT, c, env); if (probe && probe(S) === false) break; } }
const box = (spec, D, name) => D.spec && D.spec.components ? null : null;
void box;
// a round straight through a component's box centre from the left (model frame)
const through = (D, b) => { const c = [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2]; return [[-3, c[1], c[2]], [1, 0, 0]]; };
function compsOf(spec) { const E = spec.components.engine; return { steering: [E[0] - 0.12, E[1] - 0.05, E[2], E[0] + 0.2, E[1] + 0.25, E[2] + 0.3], brakes: [E[0] - 0.05, E[1], E[5] - 0.05, E[0] + 0.25, E[1] + 0.3, E[5] + 0.25] }; }

for (const [spec, nm] of [[M151, 'M151A2'], [M35, 'M35A2']]) {
  console.log(`\n--- ${nm} ---`);
  const X = compsOf(spec);
  // steering gear: an HMG round through it
  {
    const V = make(spec); run(V, 1, { brake: 0 });
    let hits = []; for (let i = 0; i < 4 && V.S.dmg.state.steering > 0.6; i++) hits = V.S.dmg.hit(...through(V.S.dmg, X.steering), 'hmg');
    check(`${nm}: a .50 through the steering gear damages it`, V.S.dmg.state.steering < 0.9, `steering ${V.S.dmg.state.steering.toFixed(2)}  (${hits.join(',')})`);
    V.S.dmg.state.steering = 0.2; V.S.dmg.state.pull = 0.12; run(V, 0.2, { brake: 0 });
    check(`${nm}: steering at 20 %: less lock and a pull (mods)`, V.S.mods.steer < 0.6 && Math.abs(V.S.mods.pull) > 0.05, `steer x${V.S.mods.steer.toFixed(2)}, pull ${V.S.mods.pull.toFixed(2)}`);
    // the drift: hands off at ~30 km/h, the pull turns her
    const a = make(spec), b = make(spec); b.S.dmg.state.steering = 0.2; b.S.dmg.state.pull = 0.12;
    for (const v of [a, b]) run(v, 12, S => ({ throttle: S.kmh < 30 ? 0.5 : 0.1, steer: 0 }));
    check(`${nm}: hands off with a damaged steering gear she wanders off line`, Math.abs(b.S.pos[0]) > Math.abs(a.S.pos[0]) + 1, `lateral ${b.S.pos[0].toFixed(1)} m vs ${a.S.pos[0].toFixed(1)} m`);
  }
  // brakes: a holed line bleeds the fluid away, stopping distance grows
  {
    const V = make(spec); run(V, 0.5, { brake: 0 }); V.S.dmg.hit(...through(V.S.dmg, X.brakes), 'cannon');
    check(`${nm}: a 20 mm round through the master cylinder: the brakes leak`, V.S.dmg.state.brakeLeak > 0, `leak ${V.S.dmg.state.brakeLeak.toFixed(3)}/s`);
    run(V, 40, { brake: 0 }); check(`${nm}: 40 s later: NO BRAKES (mods.brake <= 0.45)`, V.S.mods.brake <= 0.45, `brake x${V.S.mods.brake}`);
    const stop = (S0) => { const v = make(spec); if (S0) Object.assign(v.S.dmg.state, S0); run(v, 10, S => ({ throttle: S.kmh < 40 ? 0.8 : 0.2 })); const z0 = v.S.pos[2]; run(v, 20, { raw: { throttle: 0, brake: 1, clutch: 1, gear: 0, steer: 0, ignition: true } }, S => Math.abs(S.speed) > 0.1); return Math.abs(v.S.pos[2] - z0); };
    const d0 = stop(null), d1 = stop({ brakes: 0.3 });
    check(`${nm}: one circuit left: stopping distance from ~40 km/h grows`, d1 > d0 * 1.25, `${d0.toFixed(1)} m -> ${d1.toFixed(1)} m`);
  }
  // gearbox: wrecked = no drive
  {
    const V = make(spec); V.S.dmg.state.gearbox = 0; run(V, 8, S => ({ throttle: 0.8 }));
    check(`${nm}: gearbox wrecked: the engine runs, nothing is driven`, V.S.kmh < 2 && V.S.eng.running, `${V.S.kmh.toFixed(1)} km/h`);
  }
  // the existing parts still work: radiator -> coolant leak, tyre -> flat, repair restores everything
  {
    const V = make(spec); V.S.dmg.hit(...through(V.S.dmg, spec.components.radiator), 'hmg'); V.S.dmg.puncture(0, 1);
    check(`${nm}: radiator holed -> coolant leak; a tyre blown`, V.S.dmg.state.coolLeak > 0 && V.S.dmg.state.tyres[0].blown);
    V.S.dmg.state.steering = 0.1; V.S.dmg.state.brakes = 0.1; V.S.dmg.state.brakeLeak = 0.05; V.S.dmg.repair('all');
    check(`${nm}: motor pool repair: steering, brakes, coolant, tyres back`, V.S.dmg.state.steering === 1 && V.S.dmg.state.brakes === 1 && V.S.dmg.state.brakeLeak === 0 && !V.S.dmg.state.tyres[0].blown && V.S.dmg.state.coolLeak === 0);
  }
}
console.log(`\n${pass} pass, ${fail} fail`);
process.exit(fail ? 1 : 0);
