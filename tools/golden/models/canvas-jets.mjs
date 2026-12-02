#!/usr/bin/env node
// Golden for the fixed-wing aircraft's markings, on recording canvases (tools/golden/canvas/_support/tape.mjs): each
// model built as its model golden builds it, every canvas it made, by the key the port names it (in creation order):
//   hornet   jetmodel.js buildJetMesh(1, 0) (FSD #3, BuNo 160777): texOf stencils, the ejection triangle, test square,
//            starBar, chevron
//   tomcat   tomcatmodel.js buildTomcatModel(1, { modex: 201 }): tail art per side, meshkit.js drawStarBar, stencils
//   c130     c130model.js buildC130Mesh(): decalTex markings, the prop blur's radial gradient. Its text and star draw
//            Math.random flecks and scuffs: Math.random is seedRandom(SEED) from just before the build, and
//            randomAt is how many numbers it had given when each canvas was made
//   sr71     sr71model.js buildSR71Model() (61-7964)
//   shrike / reaper / shahed   rwmodel.js: meshkit.js drawRunawayMark
// Rust: native/crates/ngc-models-air/tests/canvas_jets.rs.
import { useThree, game, seedRandom, writeGolden, report } from '../lib.mjs';
import { installCanvasTape, tapeOf } from '../canvas/_support/tape.mjs';

const made = installCanvasTape();
// the C-130's draws take Math.random: where the seeded generator stands as each canvas is made (the build draws
// numbers for other things between them)
let rand = null;
const stamps = [];
{ const mk = document.createElement; document.createElement = (...a) => { stamps.push(rand ? rand.calls : 0); return mk(...a); }; }
useThree();
const SEED = 1980;
const cases = [];
const record = (model, keys, build, input = {}) => {
  const first = made.length;
  const extra = build();
  const cvs = made.slice(first);
  if (cvs.length !== keys.length) throw new Error(`${model}: ${cvs.length} canvases made, ${keys.length} named`);
  cases.push({ name: `${model} canvases`, input, output: { keys, sizes: cvs.map(c => [c.width, c.height]), ...extra } });
  cvs.forEach((c, i) => cases.push({ name: `${model} ${keys[i]}`, input: {}, output: tapeOf(c) }));
};

const JM = await game('jetmodel.js');
record('hornet', ['fsdNose3', 'fsdNavy', 'ejectTri', 'testSq', 'starBar', 'chevron', 'titleMarines', 'fsdFinW3', 'buno160777'], () => { JM.buildJetMesh(1, 0); }, { side: 1, fsd: 0 });
const TM = await game('units/air/tomcatmodel.js');
record('tomcat', ['tcatTailAJ201L', 'tcatTailAJ201R', 'starbar', 'tcatStnavyW', 'tcatModex201', 'tcatStnavy', 'tcatStrescue'], () => { TM.buildTomcatModel(1, { modex: 201 }); }, { modex: 201 });
const CM = await game('units/air/c130model.js');
record('c130', ['blur', 'marines', 'qb', 'buno', 'navy', 'star', 'nostep', 'rescue', 'propwarn', 'walk'], () => {
  const at = stamps.length;
  rand = seedRandom(SEED); CM.buildC130Mesh(); rand.restore();
  return { randomCalls: rand.calls, randomAt: stamps.slice(at) };
}, { seed: SEED });
const SM = await game('units/air/sr71model.js');
record('sr71', ['sr71usaf', 'sr71star', 'sr71nac964', 'sr71ser17964'], () => { SM.buildSR71Model(); }, { serial: '17964' });
const RW = await game('units/air/rwmodel.js');
record('shrike', ['rwmarkRW-4'], () => { RW.buildShrikeModel(); });
record('reaper', ['rwmarkRW-Q9'], () => { RW.buildReaperModel(); });
record('shahed', ['rwmarkRW-S'], () => { RW.buildShahedModel(); });
report(writeGolden('models/canvas-jets.json', { module: 'the fixed-wing aircraft\'s markings (jetmodel.js, tomcatmodel.js, c130model.js, sr71model.js, rwmodel.js, meshkit.js)', seed: SEED, cases }));
