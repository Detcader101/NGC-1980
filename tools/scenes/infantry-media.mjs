// Capture while timing measurements are deliberately deferred. Never manufactures benchmark samples.
import { fileURLToPath } from 'node:url';
import gait from './infantry-gait.mjs';
import handling from './infantry-handling.mjs';
export default {
  name: 'infantry-media', seed: 1980, query: '?debug&auto&peace&res=0.45',
  fixtureFiles: ['infantry-gait.mjs', 'infantry-handling.mjs'].map(f => fileURLToPath(new URL(f, import.meta.url))),
  run: async h => {
    const captureOnly = { ...h, benchmark: async name => {
      await h.eval(JSON.stringify({ measurementDeferred: name, reason: 'Capture-only run; use the original fixture on an idle host for timing.' }));
    } };
    await gait.run(captureOnly);
    await handling.run(captureOnly);
  },
};
