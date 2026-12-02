#!/usr/bin/env node
// Golden for game/js/units/armor/armorenv.js makeArmorEnv: the surface classes and the water on a 2 x 2 km grid over a
// stub island (beach, steep cliffs, a 70 m peak, wet hollows) with a paved square and a forest band, and vnoise
// samples. Rust side: native/crates/ngc-ground/src/armor/armorenv.rs, test tests/armorenv_golden.rs.
//   node tools/golden/ground/armorenv.mjs
import { game, writeGolden, report } from '../lib.mjs';

const AE = await game('units/armor/armorenv.js');
const H = (x, z) => { const r = Math.hypot(x, z); return 75 * Math.max(-0.3, 1 - (r / 700) ** 2) + 30 * Math.max(0, Math.sin(x * 0.01)) * (r < 300 ? 1 : 0) - 8 + 3 * Math.sin(z * 0.03); };
const env = AE.makeArmorEnv({ height: H, seaLevel: 0, paved: (x, z) => Math.abs(x - 100) < 20 && Math.abs(z) < 20, forest: (x, z) => z > 300 && z < 400 });
const pts = [];
for (let x = -1000; x <= 1000; x += 13.7) for (let z = -1000; z <= 1000; z += 41.3) pts.push([x, z]);
const cases = [{ name: 'grid', input: { pts }, output: { surface: pts.map(([x, z]) => env.surface(x, z)), water: pts.map(([x, z]) => env.water(x, z) === -Infinity ? null : env.water(x, z)) } }];
report(writeGolden('ground/armorenv.json', { module: 'game/js/units/armor/armorenv.js', cases }));
