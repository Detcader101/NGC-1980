// The scripts the fx exporters run: every call on createFx's object, the pools' and rings' caps, the emitters'
// lives, debris from flight to rest (land and sea), the RenderKit's fire / burst slots and the rotor wash.
// Positions are chosen with lib.mjs sampler (its own generator: Math.random is the game's dice only).
import { sampler, writeGolden, report } from '../../lib.mjs';
import { createHarness, groundY, SEA_X } from './run.mjs';

const DT = 1 / 60;
const gy = (x, z) => groundY(x, z);

export const SCENARIOS = [
  {
    name: 'recipes', seed: 101,
    build(H, r, look) {
      H.run({ f: 'view', cam: [0, 20, 0], fog: [125, 250] });
      H.run({ f: 'ear', a: [0, 2, 0] });
      H.run({ f: 'flash', a: [3, 2, 4, 0.08] });
      H.run({ f: 'flash', a: [4, 3, 5, 1] });
      H.run({ f: 'update', dt: DT });
      H.run({ f: 'impact', a: [10, gy(10, 5) + 0.05, 5], kind: 'ground' });
      H.run({ f: 'impact', a: [12, 2, -4], kind: 'metal' });
      H.run({ f: 'impact', a: [SEA_X - 10, 0, 3], kind: 'water' });
      for (let i = 0; i < 6; i++) H.run({ f: 'impact', a: [r.range(0, 30), r.range(0.6, 3), r.range(-10, 10)], kind: i % 2 ? 'ground' : 'metal' });
      H.run({ f: 'update', dt: DT });
      H.run({ f: 'flak', a: [20, 60, 10] });
      H.run({ f: 'trail', a: [5, 3, 5] });
      H.run({ f: 'trail', a: [6, 3.5, 5, 2] });
      H.run({ f: 'wake', a: [SEA_X - 20, 10] });
      H.run({ f: 'wake', a: [SEA_X - 22, 12, 1.5] });
      H.run({ f: 'splash', a: [SEA_X - 15, 5] });
      H.run({ f: 'splash', a: [SEA_X - 16, 6, 0.4] });
      H.run({ f: 'update', dt: DT });
      if (look) {
        H.run({ f: 'muzzleLook', a: [1, 2, 1, 0, 0, 1] });
        H.run({ f: 'muzzleLook', a: [2, 2.5, 1, 0.6, 0.08, 0.795, 2.5] });
        H.run({ f: 'muzzle', a: [1, 2, 2, 1, 0, 0, 0.5] });
      }
      H.run({ f: 'tracer', side: 1, a: [10, 5, 10, 8, 5, 9] });
      H.run({ f: 'tracer', side: 2, a: [10, 5, 10, 9.5, 5.1, 9.8] });
      H.run({ f: 'tracer', side: 1, col: [1, 0.3, 0.2], a: [30, 15, 10, 10, 5, 9] });
      H.run({ f: 'tracer', side: 1, a: [10, 5, 10, 10, 5, 10] });
      H.run({ f: 'casing', a: [1, 1.5, 1, 1.2, 1.5, 0.3] });
      for (let i = 0; i < 3; i++) H.run({ f: 'update', dt: DT });
      H.run({ f: 'explode', a: [15, gy(15, 8) + 0.5, 8] });
      H.run({ f: 'explode', a: [25, gy(25, -8) + 1, -8, 0.6], o: { crater: 2, debris: 2, shake: 0.5 } });
      if (look) H.run({ f: 'explodeLook', a: [-5, 30, 4, 1.4], o: { air: true, heat: 0.6 } });
      for (let i = 0; i < 6; i++) H.run({ f: 'update', dt: DT });
      H.run({ f: 'update', dt: 0 });
      for (let i = 0; i < 4; i++) H.run({ f: 'update', dt: 0.1 });
      H.run({ f: 'decal', layer: 'scorch', d: { x: 4, y: gy(4, 4) + 0.1, z: 4, size: 5, a: 0.8, tile: 0, n: [0, 1, 0] } });
      H.run({ f: 'decal', layer: 'water', d: { x: -60, y: 0.1, z: 4, size: 2, grow: 1, life: 3, tile: 2, yaw: 1.2, fadeIn: 0.5, pow: 1.5 } });
      H.run({ f: 'follow', i: 0, set: { vx: 3, vz: -2 } });
      H.run({ f: 'decal', layer: 'water', d: { x: -62, y: 0.1, z: 5, size: 3, grow: 0.5, a: 0.6, life: 20, tile: 2, follow: 0 } });
      for (let i = 0; i < 4; i++) H.run({ f: 'update', dt: 0.25 });
      H.run({ f: 'clear' });
      H.run({ f: 'update', dt: DT });
      H.run({ f: 'flash', a: [1, 1, 1, 0.5] });
      H.run({ f: 'update', dt: DT });
    },
  },
  {
    name: 'weapons', seed: 202,
    build(H, r, look) {
      H.run({ f: 'view', cam: [0, 15, -10], fog: [125, 250] });
      H.run({ f: 'ear', a: [0, 2, -10] });
      const at = (x, z, up = 0.4) => [x, gy(x, z) + up, z];
      const shots = [
        ['m16', at(8, 4)], ['m16', [SEA_X - 12, 0.3, 4]], ['cannon20', at(12, 0)], ['sam', [10, 90, 30]], ['shell105', at(30, 10)],
        ['nosuch', at(15, 15)], ['shell105', at(320, 0)], ['wreck', at(20, 30, 1)], ['mk82', [SEA_X - 30, 0.5, 0]], ['fuel', at(60, 5)], ['mk82', at(40, -20)],
      ];
      for (const [kind, a] of shots) {
        H.run({ f: 'hit', kind, a });
        H.run({ f: 'update', dt: 0.05 });
      }
      H.run({ f: 'hit', kind: 'cannon20', a: at(5, -5), o: { debris: 3, color: 0x445566, shake: 2 } });
      H.run({ f: 'explode', a: [SEA_X - 20, 0.5, -10, 1.5], o: { oil: true, fire: 5 } });
      H.run({ f: 'explode', a: [35, gy(35, 5) + 0.4, 5, 2], o: { fire: 8, dust: 0.5, soot: 1.3, slow: true } });
      for (let i = 0; i < 2; i++) H.run({ f: 'update', dt: 0.1 });
    },
  },
  {
    name: 'fires', seed: 303, reducedMotion: true,
    build(H, r, look) {
      H.run({ f: 'view', cam: [0, 10, 0], fog: [125, 250] });
      for (let i = 0; i < 12; i++) H.run({ f: 'burn', a: [r.range(-200, 200) * (i % 3 ? 0.2 : 1), r.range(0, 4), r.range(-200, 200) * (i % 3 ? 0.2 : 1), r.range(0.4, 3), r.range(0.5, 2)] });
      H.run({ f: 'burn', a: [3, 1, 3, 0.3] });
      H.run({ f: 'burn', a: [6, 1, 3, 2, 1], set: { smoulder: 1.2 } });
      H.run({ f: 'chimney', a: [-20, 30, 10] });
      H.run({ f: 'chimney', a: [-25, 30, 12, 0.32], set: { off: true } });
      H.run({ f: 'follow', i: 0, set: { x: 10, y: 2, z: -5 } });
      H.run({ f: 'burn', a: [0, 0, 0, 2, 1.3], follow: 0, set: { ox: 1, oy: 0.5 } });
      for (let i = 0; i < 14; i++) {
        H.run({ f: 'seq', ops: [{ f: 'update', dt: 0.25 }, { f: 'follow', i: 0, set: { x: 10 + i * 0.8, z: -5 + i * 0.3, gone: i === 9 } }] });
        if (i === 5) H.run({ f: 'emitter', i: 15, set: { off: false } });
        if (i === 8) H.run({ f: 'view', cam: [120, 10, 60], fog: [100, 200] });
        if (i === 11) H.run({ f: 'emitter', i: 3, set: { t: 0 } });
      }
      H.run({ f: 'clear' });
      H.run({ f: 'update', dt: 0.25 });
    },
  },
  {
    name: 'emitter_cap', seed: 404,
    build(H, r, look) {
      H.run({ f: 'chimney', a: [0, 20, 0, 0.5] });
      H.run({ f: 'repeat', n: 72, op: { f: 'burn', a: [4, 1, 4, 0.05, 0.3] } });
      H.run({ f: 'update', dt: 0.2 });
      H.run({ f: 'repeat', n: 3, op: { f: 'burn', a: [8, 1, 4, 0.05, 0.3] } });
      H.run({ f: 'update', dt: 0.02 });
      H.run({ f: 'update', dt: 0.04 });
    },
  },
  {
    name: 'debris', seed: 505,
    build(H, r, look) {
      H.run({ f: 'view', cam: [-30, 8, 0], fog: [125, 250] });
      H.run({ f: 'explode', a: [SEA_X + 3, gy(SEA_X + 3, 0) + 0.5, 0, 0.5], o: { debris: 14 } });
      if (look) for (let i = 0; i < 6; i++) H.run({ f: 'casing', a: [-30, 1.5, i * 0.2, r.range(-1, 1), r.range(1, 2), r.range(-1, 1)] });
      for (let i = 0; i < 45; i++) H.run({ f: 'update', dt: 1 / 20 });
      for (let i = 0; i < 3; i++) H.run({ f: 'update', dt: 0.5 });
    },
  },
  {
    name: 'rotorwash', seed: 606, lookOnly: true,
    build(H, r, look) {
      H.run({ f: 'view', cam: [0, 10, 0], fog: [125, 250] });
      for (let i = 0; i < 10; i++) { H.run({ f: 'downwash', a: [1, gy(1, 1), 1, 0.8, false] }); H.run({ f: 'update', dt: DT }); }
      for (let i = 0; i < 6; i++) { H.run({ f: 'downwash', a: [SEA_X - 5, 0, 1, 1, true] }); H.run({ f: 'update', dt: 0.1 }); }
      for (let i = 0; i < 6; i++) H.run({ f: 'update', dt: 0.1 });
      H.run({ f: 'downwash', a: [2, gy(2, 1), 1, 0.5, false] });
      H.run({ f: 'clear' });
      H.run({ f: 'update', dt: DT });
    },
  },
  {
    // main.js updateHeli's rotor wash (its own lines, see run.mjs heliWash), then fx.update, frame by frame
    name: 'heliwash', seed: 909,
    build(H, r, look) {
      H.run({ f: 'view', cam: [0, 8, 10], fog: [125, 250] });
      const frame = (x, z, agl, rpm, thrust, dt = DT) => H.run({ f: 'seq', ops: [{ f: 'heliWash', a: [x, z], agl, rpm, thrust, dt }, { f: 'update', dt }] });
      for (let i = 0; i < 12; i++) frame(2 + i * 0.3, 1, 18 - i * 1.5, 1, 30000 + i * 1500);
      frame(6, 1, 25, 1, 40000); frame(6, 1, 3, 0.4, 40000); frame(6, 1, 3, 1, 8000); frame(6, 1, 0.5, 1, 20000, 0);
      for (let i = 0; i < 14; i++) frame(SEA_X - 6 - i * 0.5, 2, 6 + (i % 4), 0.95, 26000 + (i % 5) * 4000, 0.05);
      frame(SEA_X - 12, 2, 19.9, 1, 9000);
      for (let i = 0; i < 4; i++) H.run({ f: 'update', dt: 0.1 });
    },
  },
  {
    name: 'rings', seed: 707, lookOnly: true,
    build(H, r, look) {
      H.run({ f: 'repeat', n: 905, op: { f: 'wake', a: [SEA_X - 30, 0, 1] } });
      H.run({ f: 'repeat', n: 452, op: { f: 'decal', layer: 'scorch', d: { x: 5, y: 0.6, z: 5, size: 1, tile: 0 } } });
      H.run({ f: 'update', dt: 0.5 });
      H.run({ f: 'repeat', n: 163, op: { f: 'casing', a: [0, 1.5, 0, 0.5, 1, 0] } });
      H.run({ f: 'explode', a: [10, gy(10, 0) + 0.4, 0, 0.2], o: { debris: 703 } });
      H.run({ f: 'repeat', n: 905, op: { f: 'tracer', side: 1, a: [10, 5, 10, 8, 5, 9] } });
      H.run({ f: 'update', dt: 1 / 30 });
    },
  },
  {
    name: 'pools_full', seed: 808, lookOnly: true,
    build(H, r, look) {
      H.run({ f: 'repeat', n: 6000, op: { f: 'trail', a: [5, 3, 5] } });
      H.run({ f: 'repeat', n: 1002, op: { f: 'impact', a: [12, 2, -4], kind: 'metal' } });
      H.run({ f: 'update', dt: DT });
    },
  },
];

/** Run every scenario for one build and write native/golden/fx/<file>. */
export async function exportBuild({ classic, file }) {
  const cases = [];
  for (const sc of SCENARIOS) {
    if (classic && sc.lookOnly) continue;
    const H = await createHarness({ classic, seed: sc.seed, reducedMotion: !!sc.reducedMotion });
    sc.build(H, sampler(sc.seed * 7 + 1), !classic);
    H.done();
    cases.push({ name: sc.name, input: { seed: sc.seed, classic, reducedMotion: !!sc.reducedMotion, seaX: SEA_X }, steps: H.steps });
  }
  report(writeGolden(file, { module: 'fx.js', cases, note: 'steps[k].state is the state after steps[k].op; the test loads steps[k-1].state and replays steps[k].op' }));
}
