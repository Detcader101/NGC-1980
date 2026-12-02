#!/usr/bin/env node
// Golden traces for what game/js/ships.js still builds itself for the war (RenderKit surface on): buildGun (the
// generic gun mount; side 0, 1, 2 and a scale), buildStructure('shipyard', side) (the RUNAWAY slipway the LEVIATHAN
// is built on), buildRubble(r) (the game code's Math.random seeded just before it: 63 draws) and addLiftFans (the SKY
// CARRIER refit's outriggers, built into an empty group standing for the carrier's). Per model the build (every
// object: name, type, parent, visible, renderOrder, matrixWorld; per mesh its geometry digest and material) and the
// material table; then what war.js does to them, written here line for line as war.js has it (they are war.js's
// closures, not exported): the gun laid (userData.yaw / pitch), the shipyard's hull growing (war.js:1157) and its
// team colour on capture (war.js:244), the fans unfolding (skyRefit, war.js:374), spinning (skyVisuals, war.js:435)
// and dying (skyFall, war.js:459). Rust: native/crates/ngc-models-naval/tests/warships.rs.
import { useThree, game, writeGolden, report, mulberry32 } from '../lib.mjs';
import { recorder, gameRandom } from './_support/warwalk.mjs';

useThree();
const THREE = await import('three');
const SH = await game('ships.js');

const cases = [];
function record(key, group, input, steps = []) {
  const R = recorder();
  const b = R.walk(group, true);
  cases.push({ name: `${key}-build`, input, output: { objects: b.rows, geometries: b.geoList } });
  for (const [k, st] of steps.entries()) {
    const inp = st();
    cases.push({ name: `${key}-step-${k}`, input: inp, output: { objects: R.walk(group, false).rows, materials: R.colours() } });
  }
  cases.push({ name: `${key}-materials`, input: {}, output: R.materials() });
}

for (const [side, s] of [[0, 1], [1, 1], [2, 1.6]]) {
  const g = SH.buildGun(side, s), U = g.userData;
  record(`gun-${side}`, g, { side, s }, [() => { U.yaw.rotation.y = 0.7; U.pitch.rotation.x = 0.4; return { yaw: 0.7, pitch: 0.4 }; }]);
}
{
  const g = SH.buildStructure('shipyard', 2), ud = g.userData;
  const grow = b => () => { ud.hull.scale.y = Math.max(0.01, b / 100); return { bship: b }; };
  const capture = side => () => { const c = SH.TEAM[side]; g.traverse(o => { if (o.material && o.material === ud.team) o.material.color.setHex(c); }); return { side }; };
  record('shipyard', g, { side: 2, h: ud.h, r: ud.r, kind: ud.kind }, [grow(0), grow(42.5), grow(130), capture(1)]);
}
{
  const rnd = gameRandom(9071, mulberry32);
  const g = SH.buildRubble(5 * 0.9);
  rnd.restore();
  record('rubble', g, { r: 5 * 0.9, seed: 9071, random: rnd.values.length });
}
{
  const parts = { group: new THREE.Group() };
  const fans = SH.addLiftFans(parts);
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const refit = refitLeft => () => { const k = clamp(1 - refitLeft / 8, 0, 1); for (const f of fans) { f.arm.visible = k > 0; const e = k * k * (3 - 2 * k); f.arm.scale.set(Math.max(0.001, e), Math.max(0.001, e), Math.max(0.001, e)); } return { refit: refitLeft }; };
  const visuals = (dt, spin, liftV) => () => { const lifting = 0.5 + 0.5 * clamp(liftV + 0.6, 0, 1); for (const f of fans) { f.rotor.rotation.y += dt * (2 + 16 * spin * lifting) * f.sd; f.disc.material.opacity = 0.12 * spin; f.glow.material.opacity = 0.35 + 0.5 * spin * lifting; } return { dt, spin, liftV }; };
  const fall = dt => () => { for (const f of fans) { f.rotor.rotation.y += dt * 2; f.glow.material.opacity = 0; } return { fall: dt }; };
  record('liftfans', parts.group, { FAN_POS: SH.FAN_POS, CARRIER: SH.CARRIER }, [refit(9), refit(5.5), refit(0), visuals(0.016, 0.4, 0.2), visuals(0.05, 1, -1), fall(0.1)]);
}
report(writeGolden('models/naval-ships.json', { module: 'ships.js', cases }));
