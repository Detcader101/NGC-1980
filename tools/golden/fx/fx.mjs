// Golden: game/js/fx.js, the effects system as the game builds it (RenderKit fx on: the lit pools, streaks, brass, the
// GPU emitters' slots). Scripts of calls and update steps; the whole state after every call (see _support/run.mjs).
import { exportBuild } from './_support/scenarios.mjs';
await exportBuild({ classic: false, file: 'fx/fx.look.json' });
