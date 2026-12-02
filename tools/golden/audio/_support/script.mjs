// Run a sound module of the game on a fresh Sfx (game/js/audio.js) and the recording AudioContext, from a script of
// steps, and return the tape. The steps are what the goldens carry as input, so the Rust tests replay them exactly:
//   { frame, fn, args }   fn 'sfx.init' (Sfx.init()) or 'sfx.<method>', else a method of the module
// Math.random is seeded with `seed` (mulberry32, as lib.mjs's seedRandom); setTimeout callbacks are kept, due at the
// context time they were set plus their delay, and run before the next step whose time has reached them (in the order
// they were set): ngc_audio::sfx::Sfx::run_timers does the same.
import { seedRandom, game } from '../../lib.mjs';
import { installAudio, setFrame, tapeOfCtx } from './ctx.mjs';

installAudio();
const timers = [];
let now = () => 0;
globalThis.setTimeout = (fn, ms) => { timers.push({ fn, due: now() + ms / 1000 }); };
const { Sfx } = await game('audio.js');

/** `make(sfx)` builds the module; returns { tape, randomCalls }. */
export function runScript(make, steps, seed) {
  const R = seedRandom(seed);
  timers.length = 0;
  try {
    const sfx = new Sfx(), mod = make(sfx);
    now = () => (sfx.ctx ? sfx.ctx.currentTime : 0);
    for (const s of steps) {
      if (sfx.ctx) {
        setFrame(sfx.ctx, s.frame);
        for (let i = 0; i < timers.length; i++) if (timers[i].due <= sfx.ctx.currentTime) { const [tm] = timers.splice(i--, 1); tm.fn(); }
      }
      const args = structuredClone(s.args || []);   // the module may write into its inputs (rotorsound's p._d)
      if (s.fn.startsWith('sfx.')) sfx[s.fn.slice(4)](...args);
      else mod[s.fn](...args);
    }
    return { tape: tapeOfCtx(sfx.ctx), randomCalls: R.calls };
  } finally { R.restore(); timers.length = 0; }
}
