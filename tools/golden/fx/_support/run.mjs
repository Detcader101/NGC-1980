// The fx exporters' harness: game/js/fx.js (createFx) under Node, driven by a script of calls, its whole state dumped
// after every call so the Rust test can load the state before a call, make the same call with the same dice and compare
// the state after it (one step from each recorded state).
//
// What is stubbed: the 2D canvas (the textures: fx.js draws them at import; nothing the simulation reads), and for
// the classic build (?rk=0) a localStorage that answers 'tz_rk' = '0'. The RenderKit's GPU emitters
// (renderkit/gamefx.js) keep their state in a closure: a load hook adds one read-only accessor `__peek` to the object
// it returns (no line of the module's logic is changed; the hook fails if the anchor text moved).
//
// Dice: Math.random is mulberry32(seed) (lib.mjs seedRandom); the dump carries the number of draws so far.
// Encoding: every Float32Array is written as the hex of its little-endian bytes (exact, and a third of the decimal
// size); the live part of a pool is written up to its high-water mark (slots above n keep a dead particle's colour and
// size, which a new particle in that slot shows until the next update: see findings, "JS defects carried").
import fs from 'node:fs';
import path from 'node:path';
import { register } from 'node:module';
import { useThree, game, seedRandom, ROOT } from '../../lib.mjs';
import { installCanvasStub } from '../../models/_support/canvas-stub.mjs';

const HOOK = `
export async function load(url, ctx, next) {
  const r = await next(url, ctx);
  if (!url.endsWith('/renderkit/gamefx.js')) return r;
  const src = String(r.source), anchor = '  const P = {\\n    group,';
  if (!src.includes(anchor)) throw new Error('gamefx.js: the __peek anchor moved');
  return { ...r, source: src.replace(anchor, '  const P = {\\n    __peek: () => ({ T, cam, fog, fires, bursts, nextBurst, wash }),\\n    group,') };
}`;

export const SEA_X = -40;
// the ground under the effects: a tilted plane (only + - * /, so the Rust test's copy is the same bits), the sea west of SEA_X
export const groundY = (x, z) => (x < SEA_X ? -3 : 0.5 + x * 0.01 + z * 0.005);
export const isWater = (x, z) => x < SEA_X;

const hex = (a, n) => Buffer.from(a.buffer, a.byteOffset, n * a.BYTES_PER_ELEMENT).toString('hex');
const num = v => (v === Infinity ? 'Infinity' : v === -Infinity ? '-Infinity' : v);

// main.js updateHeli's rotor-wash block, run as main.js has it: its source text, sliced out between two anchors
// (main.js is the whole game and cannot be imported under Node). Throws if an anchor moved.
function heliWashBlock() {
  const src = fs.readFileSync(path.join(ROOT, 'game', 'js', 'main.js'), 'utf8');
  const a = src.indexOf('  // rotor downwash: dust (or spray over water) blown out radially under the disc\n'), b = src.indexOf('\n  if (!piloted) return;', a);
  if (a < 0 || b < 0) throw new Error('main.js: the rotor-wash anchors moved');
  return new Function('H', 'P', 'groundY', 'waterAt', 'fx', 'Z', 'dt', 'rnd', src.slice(a, b));
}
const mainRnd = (a = 1, b) => b === undefined ? Math.random() * a : a + Math.random() * (b - a);   // main.js's rnd, verbatim

let mod = null;
/** Load fx.js once per process (the build, look or classic, is fixed at import: renderkit/adopt.js reads it then). */
async function load(classic) {
  if (mod) { if (mod.classic !== classic) throw new Error('one build per process'); return mod; }
  if (classic) globalThis.localStorage = { getItem: k => (k === 'tz_rk' ? '0' : null), setItem() {} };
  installCanvasStub();
  useThree();
  register('data:text/javascript,' + encodeURIComponent(HOOK));
  const THREE = await import('three');
  const { createFx } = await game('fx.js');
  mod = { classic, THREE, createFx, heliWash: heliWashBlock() };
  return mod;
}

let lastR = null;
/** A fresh effects system with Math.random = mulberry32(seed). */
export async function createHarness({ classic = false, seed, reducedMotion = false }) {
  const { THREE, createFx, heliWash } = await load(classic);
  const Z = {};   // main.js's player record: the wash keeps Z.washT
  lastR?.restore();
  // createFx asks matchMedia once (a throw, as under Node without the stub, leaves reduced motion off)
  if (reducedMotion) globalThis.matchMedia = () => ({ matches: true, addEventListener() {} }); else delete globalThis.matchMedia;
  // the camera setView is given (three draws Math.random for an Object3D's uuid: made before the dice are seeded)
  const cam = new THREE.PerspectiveCamera(60, 16 / 9, 0.5, 4000);
  const R = lastR = seedRandom(seed);
  const nrm = new THREE.Vector3(-0.01, 1, -0.005);
  const normalAt = () => nrm.clone().normalize();
  const fx = createFx(new THREE.Scene(), { groundY, isWater, normalAt });
  if (classic !== !fx.rk) throw new Error(`the build is not the one asked for (classic ${classic}, rk ${!!fx.rk})`);

  // the high-water mark of a pool: the wrapper only notes how far up the slots have been written
  const track = P => { if (!P) return; P.hw = 0; const spawn = P.spawn; P.spawn = (...a) => { spawn.apply(P, a); P.hw = Math.max(P.hw, P.n); }; };
  track(fx.add); track(fx.mix);

  const follows = [];   // what a burning emitter follows ({ x, y, z, gone }) and what a decal drifts with ({ vx, vz })
  const fkey = o => follows.indexOf(o);
  const emitterIndex = e => fx.emitters.indexOf(e);

  // the live slots whole; col and size (the draw buffers a spawn does not write) up to the high-water mark
  const pool = P => { const n = P.n; return {
    n, hw: P.hw,
    p: hex(P.p, n * 3), v: hex(P.v, n * 3), col: hex(P.col, P.hw * 4), size: hex(P.size, P.hw), life: hex(P.life, n), L: hex(P.L, n),
    s0: hex(P.s0, n), s1: hex(P.s1, n), rgb: hex(P.rgb, n * 3), a: hex(P.a, n), grav: hex(P.grav, n), drag: hex(P.drag, n),
    wind: hex(P.wind, n), heat: hex(P.heat, n), hd: hex(P.hd, n),
  }; };
  const decal = d => {
    if (!d) return null;
    const o = {};
    for (const k of Object.keys(d).sort()) {
      const v = d[k];
      if (k === 'n') o.n = v ? [v.x, v.y, v.z] : null;
      else if (k === 'follow') o.follow = v ? fkey(v) : null;
      else if (typeof v === 'number') o[k] = num(v);
      else if (v !== undefined) o[k] = v;
    }
    return o;
  };
  const decals = D => {
    const len = Math.max(D.n, D.items.length), items = [];
    for (let i = 0; i < len; i++) items.push(decal(D.items[i]));
    return { n: D.n, next: D.next, count: D.mesh.count, items, ad: hex(D.ad.array, D.n * 4), m: hex(D.mesh.instanceMatrix.array, D.n * 16) };
  };
  const debris = D => {
    const items = [];
    for (let i = 0; i < D.items.length; i++) {
      const d = D.items[i];
      items.push(d ? { x: d.x, y: d.y, z: d.z, vx: d.vx, vy: d.vy, vz: d.vz, rx: d.rx, ry: d.ry, rz: d.rz, wx: d.wx, wy: d.wy, wz: d.wz, sx: d.sx, sy: d.sy, sz: d.sz, moving: d.moving, sink: d.sink, smoky: !!d.smoky, sinking: !!d.sinking } : null);
    }
    const c = D.mesh.count;
    return { next: D.next, count: c, items, m: hex(D.mesh.instanceMatrix.array, c * 16), c: hex(D.mesh.instanceColor.array, c * 3) };
  };
  // a streak's spawn writes every field of its slot: the live slots are the whole state
  const streaks = S => { const n = S.n; return {
    n, p: hex(S.p, n * 3), d: hex(S.d, n * 4), col: hex(S.col, n * 4), w: hex(S.w, n), v: hex(S.v, n * 3),
    life: hex(S.life, n), L: hex(S.L, n), a0: hex(S.a0, n), grav: hex(S.grav, n), fade: hex(S.fade, n),
  }; };
  const emitter = (e, slots) => {
    const o = {};
    for (const k of Object.keys(e).sort()) {
      const v = e[k];
      if (k === 'follow') o.follow = v ? fkey(v) : null;
      else if (k === 'rk') o.rk = v ? slots.indexOf(v) : null;
      else if (typeof v === 'number') o[k] = num(v);
      else if (v !== undefined && v !== null) o[k] = v;
    }
    return o;
  };
  const sys = s => ({ visible: s.mesh.visible, pos: [s.mesh.position.x, s.mesh.position.y, s.mesh.position.z], scale: s.mesh.scale.x, size: s.uniforms.rkSize.value, opacity: s.uniforms.rkOpacity.value, time: s.uniforms.rkTime.value });
  const rk = () => {
    const k = fx.rk.__peek();
    // a slot's emitter: its index in fx.emitters, or -2 when it is no longer in the list (shifted out, cleared)
    const ref = e => (e ? (emitterIndex(e) >= 0 ? emitterIndex(e) : -2) : null);
    return {
      T: k.T, cam: [k.cam.x, k.cam.y, k.cam.z], fog: [k.fog.near, k.fog.far], nextBurst: k.nextBurst,
      fires: k.fires.map(f => ({ e: ref(f.e), op: f.op, fire: sys(f.fire), embers: sys(f.embers) })),
      bursts: k.bursts.map(b => ({ t0: b.t0, life: b.life, op: b.op, s: sys(b.s) })),
      wash: { k: k.wash.k, level: k.wash.level, wet: k.wash.wet, fed: k.wash.fed, x: k.wash.x, y: k.wash.y, z: k.wash.z, dust: sys(k.wash.dust), spray: sys(k.wash.spray) },
    };
  };
  const dump = () => {
    const slots = fx.rk ? fx.rk.__peek().fires : [];
    const s = {
      calls: R.calls, time: fx.time, dtLast: fx.dtLast, shake: fx.shake, wind: [fx.wind.x, fx.wind.y], ear: [fx.ear.x, fx.ear.y, fx.ear.z],
      reducedMotion: fx.reducedMotion,
      add: pool(fx.add), mix: pool(fx.mix), scorch: decals(fx.scorch), water: decals(fx.water), debris: debris(fx.debris),
      emitters: fx.emitters.map(e => emitter(e, slots)),
      follows: follows.map(f => ({ ...f })),
    };
    if (fx.streaks) s.streaks = streaks(fx.streaks);
    if (fx.casings) s.casings = debris(fx.casings);
    if (fx.rk) s.rk = rk();
    if (Z.washT !== undefined) s.washT = Z.washT;
    return s;
  };

  // one call of the script; the op is written to the golden as it is given here
  const apply = op => {
    const a = op.a || [];
    switch (op.f) {
      case 'repeat': for (let i = 0; i < op.n; i++) apply(op.op); return;
      case 'seq': for (const o of op.ops) apply(o); return;
      case 'update': fx.update(op.dt); return;
      case 'clear': fx.clear(); return;
      case 'flash': fx.flash(...a); return;
      case 'hit': fx.hit(op.kind, ...a, op.o); return;
      case 'explode': fx.explode(...a, op.o); return;
      case 'explodeLook': fx.explodeLook(...a, op.o); return;
      case 'muzzleLook': fx.muzzleLook(...a); return;
      case 'muzzle': fx.muzzle?.(...a); return;
      case 'tracer': fx.tracer?.({ col: op.col, side: op.side }, ...a); return;
      case 'casing': fx.casing(...a); return;
      case 'burn': { const e = fx.burn(a[0], a[1], a[2], a[3], a[4], op.follow == null ? null : follows[op.follow]); if (op.set) Object.assign(e, op.set); return; }
      case 'chimney': { const e = fx.chimney(...a); if (op.set) Object.assign(e, op.set); return; }
      case 'emitter': Object.assign(fx.emitters[op.i], op.set); return;
      case 'follow': if (op.i === follows.length) follows.push({ x: 0, y: 0, z: 0, vx: 0, vz: 0, gone: false }); Object.assign(follows[op.i], op.set); return;
      case 'splash': fx.splash(...a); return;
      case 'impact': fx.impact(...a, op.kind); return;
      case 'flak': fx.flak(...a); return;
      case 'wake': fx.wake(...a); return;
      case 'trail': fx.trail(...a); return;
      case 'downwash': fx.downwash(...a); return;
      case 'heliWash': heliWash({ agl: op.agl, rpm: op.rpm, thrust: op.thrust }, { x: a[0], z: a[1] }, groundY, isWater, fx, Z, op.dt, mainRnd); return;
      case 'decal': { const d = { ...op.d }; if (d.n) d.n = new THREE.Vector3(...d.n); if (d.follow != null) d.follow = follows[d.follow]; else delete d.follow; fx[op.layer].add(d); return; }
      case 'ear': fx.ear.set(...a); return;
      case 'view': {   // setView: the camera's position and the fog are what the simulation reads (the rest is the renderer's)
        cam.position.set(...op.cam);
        fx.setView(cam, 1080, { near: op.fog[0], far: op.fog[1], color: new THREE.Color(0.6, 0.65, 0.7) });
        return;
      }
      default: throw new Error(`unknown op ${op.f}`);
    }
  };

  const steps = [{ op: { f: 'init' }, state: dump() }];
  const run = op => { apply(op); steps.push({ op, state: dump() }); };
  const done = () => R.restore();
  return { fx, THREE, run, steps, follows, emitterIndex, done, R };
}
