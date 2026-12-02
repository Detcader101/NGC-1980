#!/usr/bin/env node
// Golden traces for the tracked vehicles' AI driver: game/js/units/armor/armordriver.js (createTrackDriver: goTo,
// follow, reverse, stop, hold, update). Rust side: native/crates/ngc-ground/src/armor/armordriver.rs, test
// tests/armordriver_golden.rs.
//
//   node tools/golden/ground/armordriver.mjs
//
// Each record is ONE D.update(dt) from a recorded state: the driver's (route, index, speed loop, stuck and progress
// timers, the jam and its tries, the back-off, the reverse, the avoidance) and what it reads of the track sim (the hull
// origin through pos and attitude, forward speed, pitch, yaw rate, heading, engine). The runs are on the test ground
// with its trees and target hulks as obstacles: routes across the range and through the hulks (avoidance, jams,
// backing off), a pivot on the spot (M60A3) and creeping round (M113A2), a loop, a reverse, stop / hold, a dead engine.
import { writeGolden, report } from '../lib.mjs';
import { M60, M113, envOf } from './_support/armor.mjs';
import { game as g2 } from '../lib.mjs';

const DR = await g2('units/armor/armordriver.js');
const DT = 1 / 60;
const cases = [];
const TG = envOf({ kind: 'testground' });
const dstate = D => {
  const o = {};
  for (const k of ['state', 'i', 'speed', 'arrive', 'loop', 'dist', 'err', 've', 'stuckT', 'backT', 'tries', 'rev', 'off', 'jams', 'halt', 'progT', 'best', 'low', 'jamTogo', 'backD', 'backSteer', 'avoiding', 'avoidT']) o[k] = D[k] === undefined ? null : D[k] === Infinity ? 'inf' : D[k];
  o.route = D.route; o.jam = D.jam ? { ...D.jam, id: String(D.jam.id) } : null; o.backFrom = D.backFrom ?? null; o.revFrom = D.revFrom ? [...D.revFrom] : null; o.inp = { ...D.inp };
  return o;
};
const fmView = fm => ({ pos: [...fm.pos], q: [fm.q.x, fm.q.y, fm.q.z, fm.q.w], fwd: fm.out.fwd, pitch: fm.out.pitch, yawRate: fm.out.yawRate, heading: fm.out.heading, running: fm.eng.running });
function drive(veh, name, setup, secs, { every = 10, cap = 60, opt = {} } = {}) {
  const V = veh === 'm113' ? M113.createM113() : M60.createM60A3();
  const D = DR.createTrackDriver(V, { env: TG, ...opt });
  const c = { name, input: { veh, opt: { pivot: opt.pivot ?? null, push: opt.push ?? null } }, steps: [] }; cases.push(c);
  setup(V, D);
  let f = 0;
  for (let t = 0; t < secs; t += DT) {
    const before = { d: dstate(D), fm: fmView(V.fm) };
    const inp = D.update(DT);
    if ((f % every === 0 || before.d.state !== D.state || before.d.tries !== D.tries) && c.steps.length < cap) c.steps.push({ before, out: { ...inp }, after: dstate(D) });
    V.step(DT, TG, { ...inp }); f++;
    if (D.state === 'stuck' || D.state === 'arrived') { if (t > 2 && D.state === 'arrived') break; }
  }
}
drive('m60', 'm60/across-the-hulks', (V, D) => { V.reset(14, -440, 0, TG); D.follow([[14, -460], [16, -470], [16, -500]], { speed: 4, arrive: 3 }); }, 60, { every: 15 });
drive('m60', 'm60/into-a-tree', (V, D) => { V.reset(-175, 80, Math.PI / 2, TG); D.follow([[-175, 40], [-175, 0]], { speed: 3 }); }, 60, { every: 12 });
drive('m60', 'm60/pivot', (V, D) => { V.reset(0, 40, 0, TG); D.goTo(0, 80, { speed: 5 }); }, 20, { every: 6 });
drive('m113', 'm113/creep-round', (V, D) => { V.reset(0, 40, 0, TG); D.goTo(-5, 70, { speed: 5 }); }, 25, { every: 8 });
drive('m113', 'm113/loop', (V, D) => { V.reset(0, 0, 0, TG); D.follow([[0, -30], [20, -30], [20, 0], [0, 0]], { speed: 6, loop: true }); }, 40, { every: 20 });
drive('m60', 'm60/reverse-stop-hold', (V, D) => { V.reset(0, 20, 0, TG); D.reverse(8, { speed: 2 }); }, 15, { every: 8 });
drive('m60', 'm60/dead-engine', (V, D) => { V.reset(0, 20, 0, TG, { running: false }); D.goTo(0, -10, { speed: 4 }); }, 2, { every: 20 });
drive('m60', 'm60/push-trees', (V, D) => { V.reset(-172, 110, Math.PI, TG); D.follow([[-172, 60]], { speed: 4 }); }, 30, { every: 15, opt: { push: 5e5 } });
drive('m60', 'm60/hill', (V, D) => { V.reset(58, -30, 0, TG); D.follow([[58, -50], [58, -60]], { speed: 4 }); }, 30, { every: 12 });
report(writeGolden('ground/armordriver.json', { module: 'game/js/units/armor/armordriver.js', cases }));
