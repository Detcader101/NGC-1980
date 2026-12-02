#!/usr/bin/env node
// Golden for game/js/units/defence/sam_talon.js buildTalonRound: objects, geometries, the dart and booster groups,
// materials. Rust: native/crates/ngc-models-ground/tests/defence.rs.
//   node tools/golden/models/ground-defence-sam_talon.mjs
import { useThree, game, writeGolden, report } from '../lib.mjs';
import { R, index } from './_support/defencewalk.mjs';

useThree();
const T = await game('units/defence/sam_talon.js');
const m = T.buildTalonRound(), b = R.walk(m.group, true), ix = index(m.group);
const cases = [{ name: 'round', input: {}, output: { objects: b.rows, geometries: b.geoList, dart: ix(m.dart), booster: ix(m.booster), stats: m.group.userData.stats, TALON_RND: T.TALON_RND } },
  { name: 'materials', input: {}, output: R.materials() }];
report(writeGolden('models/ground-defence-sam_talon.json', { module: 'units/defence/sam_talon.js (geometry)', cases }));
