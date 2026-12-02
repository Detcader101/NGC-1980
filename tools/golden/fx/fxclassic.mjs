// Golden: game/js/fx.js in the classic build (?rk=0: no RenderKit; explode is the classic recipe, no streaks, no brass,
// no GPU slots, and tracer / muzzle are absent). The same scripts as fx.mjs, less the RenderKit-only ones.
import { exportBuild } from './_support/scenarios.mjs';
await exportBuild({ classic: true, file: 'fx/fx.classic.json' });
