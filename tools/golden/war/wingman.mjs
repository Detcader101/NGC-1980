#!/usr/bin/env node
// Golden traces for the commander's AI wingman: game/js/units/commander/wingman.js (createWingman: the escorts' pilot
// with the WINGMAN numbers on the player's HORNET or TOMCAT, the state picked from what the jet is doing; recall).
// Rust side: native/crates/ngc-war/src/wingman.rs (on ngc-air's Pilot::new_on and wingman_params).
//
//   node tools/golden/war/wingman.mjs
//
// Each jet on the ground, in the air low with the gear down, low with it up, high, with the hook and gear down for the
// approach; recall() from each state the pilot was put in. The pilot's state, its flight director's throttle and
// integrator, and what createPilot writes on the jet (the deck's landing and catapult lines, the brakes).
import { writeGolden, report, useThree } from '../lib.mjs';
useThree();
const { createJetSim } = await import('../../../game/js/jetfm.js');
const { createTomcatSim } = await import('../../../game/js/units/air/tomcatfm.js');
const { createWingman } = await import('../../../game/js/units/commander/wingman.js');
const nul = v => v === undefined ? null : v;
const cases = [];
const SITS = [
  ['ground', { airborne: false }, {}],
  ['lowGear', { airborne: true, alt: 60, speed: 90 }, { gearCmd: 1 }],
  ['lowClean', { airborne: true, alt: 80, speed: 120 }, { gearCmd: 0 }],
  ['high', { airborne: true, alt: 900, speed: 180 }, { gearCmd: 0 }],
  ['approach', { airborne: true, alt: 300, speed: 75 }, { gearCmd: 1, hookCmd: 1 }],
  ['highGear', { airborne: true, alt: 400, speed: 100 }, { gearCmd: 1 }],
  ['cat', { airborne: false }, {}, true],   // on the ALBATROSS's catapult (A.attachCat on a deck at x 120, z -40, yaw 0.3, 8 m)
];
const CAT_ENV = { groundY: () => 0, carrier: () => ({ x: 120, z: -40, yaw: 0.3, deck: 8 }) };
for (const kind of ['HORNET', 'TOMCAT']) {
  for (const [name, ro, set, cat] of SITS) {
    const A = kind === 'HORNET' ? createJetSim(9) : createTomcatSim(9);
    A.reset(100, 2, -50, 0.4, { running: true, ...ro });
    Object.assign(A, set);
    if (cat && !A.attachCat(CAT_ENV)) throw new Error('attachCat refused');
    const P = createWingman(A, kind, `${kind} 1`);
    const st = () => ({ state: P.state, stateT: P.stateT, thr: P.FD.thr, ti: nul(P.FD.ti), brakeCmd: nul(A.brakeCmd), landX: nul(A.landX), catX: nul(A.catX), msg: nul(P.msg) });
    const made = st();
    P.recall();
    cases.push({ name: `${kind}.${name}`, input: { kind, reset: { airborne: !!ro.airborne, alt: ro.alt ?? 0, speed: ro.speed ?? 0 }, gearCmd: A.gearCmd, hookCmd: A.hookCmd,
      onGround: A.onGround, posY: A.pos.y, cat: !!cat, onCat: !!A.cat }, output: { made, recalled: st() } });
  }
}
report(writeGolden('war/wingman.json', { module: 'units/commander/wingman', cases }));
