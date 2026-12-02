// Golden: renderkit/effects.js createParticleSystem (the presets, the options' rules, the per-particle buffers its
// generator fills, the uniforms, the kind as the shader's RK_KIND, the blending) and the systems renderkit/gamefx.js
// builds from it (10 fire + 10 ember slots, 8 burst slots with their own spray, the two rotor-wash emitters with their
// own ring of origins and velocities), read from a fresh RenderKit fx. The particles' motion is the vertex shader's:
// ported as a transcription (ngc-fx effects.rs), no golden.
import { game, writeGolden, report } from '../lib.mjs';
import { createHarness } from './_support/run.mjs';

const H = await createHarness({ classic: false, seed: 1 });
const THREE = H.THREE;
const { createParticleSystem, PARTICLE_PRESETS } = await game('renderkit/effects.js');
H.done();

const hex = a => Buffer.from(a.buffer, a.byteOffset, a.byteLength).toString('hex');
const sys = s => {
  const u = s.uniforms, g = s.mesh.geometry, c = k => [u[k].value.r, u[k].value.g, u[k].value.b];
  return {
    kind: s.material.defines.RK_KIND, count: g.instanceCount, additive: s.material.blending === THREE.AdditiveBlending, fog: s.material.fog,
    renderOrder: s.mesh.renderOrder,
    life: u.rkLife.value, gravity: u.rkGravity.value, size: u.rkSize.value, stretch: u.rkStretch.value, loop: u.rkLoop.value,
    color: c('rkColor'), endColor: c('rkEndColor'), opacity: u.rkOpacity.value, softness: u.rkSoftness.value, near: u.rkNear.value, far: u.rkFar.value,
    origin: hex(g.getAttribute('rkOrigin').array), velocity: hex(g.getAttribute('rkVelocity').array), seed: hex(g.getAttribute('rkSeed').array),
  };
};

const cases = [];
cases.push({ name: 'presets', input: {}, output: Object.fromEntries(Object.entries(PARTICLE_PRESETS).map(([k, p]) => [k, { ...p }])) });
const made = [];
for (const kind of Object.keys(PARTICLE_PRESETS)) made.push({ opts: { kind }, out: sys(createParticleSystem({ kind })) });
made.push({ opts: {}, out: sys(createParticleSystem()) });
made.push({ opts: { kind: 'rain', count: 40, seed: 4294967295, spread: 3, loop: false }, out: sys(createParticleSystem({ kind: 'rain', count: 40, seed: 4294967295, spread: 3, loop: false })) });
made.push({ opts: { kind: 'dust', count: 7, seed: -5, spread: 0, speed: -2, size: 0.4, stretch: 2, additive: true, color: 0x123456, endColor: 0xfedcba, opacity: 0.6, gravity: 1, life: 0.5 }, out: sys(createParticleSystem({ kind: 'dust', count: 7, seed: -5, spread: 0, speed: -2, size: 0.4, stretch: 2, additive: true, color: 0x123456, endColor: 0xfedcba, opacity: 0.6, gravity: 1, life: 0.5 })) });
made.push({ opts: { kind: 'smoke', count: 1, seed: 2.7 }, out: sys(createParticleSystem({ kind: 'smoke', count: 1, seed: 2.7 })) });
cases.push({ name: 'create', input: made.map(m => m.opts), output: made.map(m => m.out) });

// the options' rules: what throws
const bad = [{ kind: 'lava' }, { count: 0 }, { count: 100001 }, { count: 2.5 }, { spread: -1 }, { life: 0 }, { size: -1 }, { stretch: 0 }, { spread: Infinity }, { count: 100000, kind: 'snow' }];
const safe = o => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, v === Infinity ? 'Infinity' : v]));
cases.push({ name: 'validation', input: bad.map(safe), output: bad.map(o => { try { createParticleSystem(o); return 'ok'; } catch (e) { return e.constructor.name; } }) });

// renderkit/gamefx.js's systems as fx builds them
const k = H.fx.rk.__peek();
cases.push({
  name: 'gamefx', input: {},
  output: { fires: k.fires.map(f => sys(f.fire)), embers: k.fires.map(f => sys(f.embers)), bursts: k.bursts.map(b => sys(b.s)), washDust: sys(k.wash.dust), washSpray: sys(k.wash.spray) },
});

report(writeGolden('fx/effects.json', { module: 'renderkit/effects.js', cases }));
