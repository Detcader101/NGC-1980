#!/usr/bin/env node
// Golden traces for the game-level air-to-air missile (game/js/units/air/gameproj.js: homeAAM, decoyCheck).
// Rust side: native/crates/ngc-air/src/gameproj.rs, test native/crates/ngc-air/tests/gameproj_golden.rs.
//
//   node tools/golden/air/gameproj.mjs
//
// 40 engagements: a missile fired at a target that flies straight, weaves or turns hard (or dies, or is gone), with
// decoys or without; every frame records the missile and the target before, the decoy check's dice and result, and
// the missile after homeAAM.
import { writeGolden, report, sampler, useThree, game } from '../lib.mjs';

useThree();
const THREE = await import('three');
const { homeAAM, decoyCheck } = await game('units/air/gameproj.js');
const S = sampler(41), DT = 1 / 60, cases = [];
const v3 = v => [v.x, v.y, v.z];
for (let k = 0; k < 40; k++) {
  const tgt = { p: new THREE.Vector3(S.range(-1500, 1500), S.range(100, 600), S.range(-2500, -600)), v: new THREE.Vector3(S.range(-90, 90), S.range(-10, 10), S.range(-90, 90)), decoys: S.int(0, 3) };
  const turn = S.range(-0.6, 0.6), weave = S.range(0, 2);
  const b = { p: new THREE.Vector3(0, 250, 0), v: new THREE.Vector3(S.range(-30, 30), S.range(-5, 15), S.range(-120, -60)), tgt, age: S.range(0, 1), spd: S.range(60, 200) };
  const dieAt = k % 7 === 3 ? S.int(60, 200) : -1, goneAt = k % 11 === 5 ? S.int(30, 150) : -1;
  const c = { name: `aam-${k}`, steps: [] }; cases.push(c);
  const rnd = sampler(1000 + k), dice = [];
  const r = () => { const x = rnd(); dice.push(x); return x; };
  for (let f = 0; f < 600 && b.p.distanceTo(tgt.p) > 7; f++) {
    if (f === dieAt) tgt.dying = true;
    if (f === goneAt) tgt.gone = true;
    const before = { b: { p: v3(b.p), v: v3(b.v), tgt: b.tgt ? 1 : null, age: b.age, spd: b.spd, dc: b.dc }, t: { p: v3(tgt.p), v: v3(tgt.v), dead: !!tgt.dead, dying: !!tgt.dying, gone: !!tgt.gone, decoys: tgt.decoys, flares: tgt.flares } };
    dice.length = 0;
    const dropped = decoyCheck(b, b.tgt ? tgt : null, r);
    homeAAM(b, DT);
    if (f % 6 === 0 || dropped) c.steps.push({ before, dice: [...dice], dropped, after: { b: { p: v3(b.p), v: v3(b.v), tgt: b.tgt ? 1 : null, age: b.age, spd: b.spd, dc: b.dc }, decoys: tgt.decoys, flares: tgt.flares } });
    // the target flies on: a turn and a weave
    const a = turn * DT + Math.sin(f * DT * weave) * 0.01, co = Math.cos(a), si = Math.sin(a);
    tgt.v.set(tgt.v.x * co - tgt.v.z * si, tgt.v.y, tgt.v.x * si + tgt.v.z * co); tgt.p.addScaledVector(tgt.v, DT);
    b.p.addScaledVector(b.v, DT);
  }
}
let n = 0; for (const c of cases) n += c.steps.length;
console.error(`gameproj: ${cases.length} engagements, ${n} recorded frames`);
report(writeGolden('air/gameproj.json', { module: 'gameproj', seed: 41, cases }));
