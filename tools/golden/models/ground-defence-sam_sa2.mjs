#!/usr/bin/env node
// Golden for the geometry of game/js/units/defence/sam_sa2.js: buildGuideline (baked, and bare), and the SA-2 site as
// models.js BUILD.sa2 makes it (buildSA2Site(side, { teamMat })): objects, geometries, the contract and the parts the
// site logic moves (six SM-63 launchers: root, turntable, beam, slot, lamp, round; the PR-11 loader; the FAN SONG's
// troughs; the SPOON REST; the cabins), a posed state, setState('destroyed') and back, every material.
// Rust: native/crates/ngc-models-ground/tests/defence.rs.
//   node tools/golden/models/ground-defence-sam_sa2.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { installCanvasTape } from '../canvas/_support/tape.mjs';
import { R, index, buildCase, poseCase } from './_support/defencewalk.mjs';

useThree();
installCanvasTape();
const S = await game('units/defence/sam_sa2.js');
const DM = await game('units/defence/models.js');
const cases = [];
for (const baked of [true, false]) {
  const m = S.buildGuideline({ baked }), b = R.walk(m.group, true), ix = index(m.group);
  cases.push({ name: `guideline ${baked}`, input: { baked }, output: { objects: b.rows, geometries: b.geoList, booster: ix(m.booster), sustainer: ix(m.sustainer), zTail: m.zTail, zSusTail: m.zSusTail, stats: m.group.userData.stats || null } });
}
const g = DM.buildDefence('sa2', 2), u = g.userData, ix = index(g);
const c = buildCase('site build', g, { side: 2 });
c.output.site = {
  launchers: u.launchers.map(L => ({ root: ix(L.root), az: ix(L.az), el: ix(L.el), slot: ix(L.slot), lamp: ix(L.lamp), msl: ix(L.msl.group), mslY: L.mslY, mslZ: L.mslZ, zR: L.zR, zF: L.zF, k: L.k, az0: L.az0 })),
  loader: { root: ix(u.loader.root), slot: ix(u.loader.slot), msl: ix(u.loader.msl.group), rearZ: u.loader.rearZ },
  fan: { root: ix(u.fan.root), azT: ix(u.fan.azT), elT: ix(u.fan.elT) }, spoon: ix(u.spoon.root), cabins: u.cabins.map(cb => ix(cb.root)),
};
cases.push(c);
cases.push(poseCase('site pose', g, { yaw: 1.1, pitch: 0.3, spin: 0, radar: 2.2, dish: 0.15 }));
u.setState('destroyed');
cases.push({ name: 'site destroyed', input: {}, output: { objects: R.walk(g, false).rows, materials: R.colours(), mats: R.walk(g, false).rows.map(r => r.mat ?? null) } });
u.setState('active');
cases.push({ name: 'site restored', input: {}, output: { objects: R.walk(g, false).rows, materials: R.colours(), mats: R.walk(g, false).rows.map(r => r.mat ?? null) } });
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/ground-defence-sam_sa2.json', { module: 'units/defence/sam_sa2.js (geometry)', cases }));
