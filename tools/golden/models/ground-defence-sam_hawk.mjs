#!/usr/bin/env node
// Golden for the geometry of game/js/units/defence/sam_hawk.js: buildHawkMissile and buildHawkBattery (three M192
// launchers with their rounds, the PAR, CWAR, HPIR and the command post): objects, geometries, the handles, a posed
// state, every material. Rust: native/crates/ngc-models-ground/tests/defence.rs.
//   node tools/golden/models/ground-defence-sam_hawk.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { R, index } from './_support/defencewalk.mjs';

useThree();
const H = await game('units/defence/sam_hawk.js');
const cases = [];
{ const m = H.buildHawkMissile(), b = R.walk(m, true); cases.push({ name: 'missile', input: {}, output: { objects: b.rows, geometries: b.geoList, stats: m.userData.stats } }); }
const g = H.buildHawkBattery(), u = g.userData, ix = index(g), b = R.walk(g, true);
cases.push({ name: 'battery build', input: {}, output: { objects: b.rows, geometries: b.geoList, stats: g.userData.stats || null,
  lnch: u.lnch.map(L => ({ root: ix(L.root), az: ix(L.az), el: ix(L.el), slots: L.slots.map(ix), msl: L.msl.map(ix) })),
  par: [ix(u.par.root), ix(u.par.rot)], cwar: [ix(u.cwar.root), ix(u.cwar.rot)], hpir: [ix(u.hpir.root), ix(u.hpir.az), ix(u.hpir.el)], pcp: ix(u.pcp) } });
const P = { lnchAz: [0.3, -0.5, 1.2], lnchEl: [0.4, 0.6, 0.05], par: 1.7, cwar: -2.2, hpirAz: 0.8, hpirEl: 0.35 };
u.lnch.forEach((L, i) => { L.az.rotation.y = P.lnchAz[i]; L.el.rotation.x = P.lnchEl[i]; });
u.par.rot.rotation.y = P.par; u.cwar.rot.rotation.y = P.cwar; u.hpir.az.rotation.y = P.hpirAz; u.hpir.el.rotation.x = P.hpirEl;
cases.push({ name: 'battery pose', input: P, output: { objects: R.walk(g, false).rows, materials: R.colours() } });
cases.push({ name: 'materials', input: {}, output: R.materials() });
report(writeGolden('models/ground-defence-sam_hawk.json', { module: 'units/defence/sam_hawk.js (geometry)', cases }));
