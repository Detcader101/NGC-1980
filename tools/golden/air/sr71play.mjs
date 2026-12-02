#!/usr/bin/env node
// Golden traces for the SR-71A as the player's aircraft: game/js/units/air/sr71play.js createSR71Play (everything but
// drawing, sound and cameras: the keyboard and HOTAS input with the MIL detent, the commands, the start cart, time
// compression, the flight model's steps with the component damage and their messages, the reconnaissance cameras and
// passes, the long-range SAMs, the caution words, and what render hands the cockpit). Rust side:
// native/crates/ngc-air/src/sr71play.rs, test native/crates/ngc-air/tests/sr71play_golden.rs.
//
//   node tools/golden/air/sr71play.mjs
//
// The real layer under Node (the cockpit draws on _support/dom.mjs's stub canvases; no sound: ctx.sfx absent), its
// closure state (`thrLastHw`, `samCd`) read through a load hook. The host (ctx.say / feed, ctx.hooks: reconTargets,
// onRecon, samSites, samLaunch, onLost, onEvent) is recorded: every call in order with its arguments and answer.
// `Math.random` (the ECM roll, the damage model's dice) is a recorded mulberry32; the sim's own `A.rand` a tracked one
// whose state is in the record. Every call of the API from outside (update, cmd, key, hurt, placeOnGround,
// placeInAir, reconStatus, reconSources, samSoon, lose) is wrapped; updates are kept every 20th frame and whenever they
// call the host or draw; each record holds the whole state before and after (the layer, the sim, the damage model)
// and, after a kept update, what `render` hands the cockpit (`extra`, captured from a stubbed cockpit.update).
import './_support/dom.mjs';
import { writeGolden, report, game, useThree } from '../lib.mjs';
import { instrument } from './_support/instrument.mjs';
import { trackedRng } from './_support/airframe.mjs';
import { sr71Snaps } from './_support/sr71snap.mjs';

useThree();
// the cockpit loads its panel art through three's ImageLoader: an image that never loads
globalThis.document.createElementNS ||= () => ({ addEventListener() {}, removeEventListener() {}, src: '' });
instrument({ 'units/air/sr71play.js': [['  return P;\n}\n', '  P.__hidden = { get thrLastHw() { return thrLastHw; }, get samCd() { return samCd; } };\n  return P;\n}\n'],
  ['if (Math.random() > ecm)', 'if (globalThis.__ecm(Math.random()) > ecm)']] });   // (the ECM roll: the probes below choose its die)
const THREE = await import('three');
const { createSR71Play } = await game('units/air/sr71play.js');
const { worldHOfFt, LB } = await game('units/air/sr71fm.js');
const { SR71_PARTS } = await game('units/air/sr71damage.js');
const DT = 1 / 60;

// ------------------------------------------------------------------------------------------------ dice, hooks
const rng = trackedRng(0x5271);
const draws = [], hooks = [];
Math.random = () => { const r = rng(); draws.push(r); return r; };
// the ECM roll's die as drawn, or (a probe) a chosen value in its place: the record carries the value used
let ecmDie = null;
globalThis.__ecm = r => { if (ecmDie === null) return r; const f = ecmDie; ecmDie = null; draws[draws.length - 1] = f; return f; };
const v3 = v => [v.x, v.y, v.z];
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));

// ------------------------------------------------------------------------------------------------ snapshots (_support/sr71snap.mjs)
const { idOf, tSnap, siteSnap, pstate } = sr71Snaps(SR71_PARTS);

// ------------------------------------------------------------------------------------------------ the host
let world = { g: 0, water: false };
const env = { groundY: (x, z) => world.g, water: () => world.water };
const H = { targets: null, sites: null, launch: null };
const hookFns = {
  reconTargets: () => { const a = H.targets ? H.targets() : []; hooks.push(['reconTargets', a.map(tSnap)]); return a; },
  onRecon: (found, pass) => hooks.push(['onRecon', found.map(tSnap), { from: pass.from, to: pass.to, swath: pass.swath, t: pass.t }]),
  samSites: () => { const a = H.sites ? H.sites() : []; hooks.push(['samSites', a.map(siteSnap)]); return a; },
  samLaunch: (s, pos, o) => { const L = H.launch ? H.launch(s, pos, o) : null; hooks.push(['samLaunch', idOf(s), v3(pos), o.boost, o.sustain, L ? { p: v3(L.p), dir: v3(L.dir) } : null]); return L; },
  onLost: why => hooks.push(['onLost', why]),
  onEvent: e => hooks.push(['onEvent', e.e, e.k ?? null]),
};
const keys = new Set();
const CTL = { state: {} };
const ctlSnap = s => ({ throttle: s.throttle ?? null, stick: s.stick ? { x: s.stick.x ?? null, y: s.stick.y ?? null } : null, rudder: s.rudder ?? null, brakeL: s.brakeL ?? null, brakeR: s.brakeR ?? null,
  actions: s.actions ? { ...s.actions } : null, pressed: s.pressed ? { ...s.pressed } : null });

// ------------------------------------------------------------------------------------------------ the recorder
const cases = [];
let cur = null;
function mk(name, o = {}) {
  const scene = new THREE.Scene();
  const ctx = { scene, keyDown: (...c) => c.some(k => keys.has(k)), say: (t, s) => hooks.push(['say', t, s]), feed: (t, k) => hooks.push(['feed', t, k ?? '']), env, hooks: { ...hookFns } };
  if (o.ctl !== false) ctx.CTL = CTL;
  if (o.noSites) delete ctx.hooks.samSites;
  if (o.noLaunch) delete ctx.hooks.samLaunch;
  if (o.noTargets) delete ctx.hooks.reconTargets;
  const P = createSR71Play(ctx);
  P.A.rand = trackedRng(o.seed ?? 71);
  // render without a renderer: the cockpit's data captured, the model and the damage view not posed
  P.model.animate = () => {}; P.dmgView.update = () => {}; P.cockpit.update = (A, c, dt, ex) => { P.__extra = ex; };
  cur = { name, input: { dt: DT, ctl: o.ctl !== false, hooks: Object.keys(ctx.hooks) }, calls: [], every: o.every ?? 20, cap: o.cap ?? 120, nS: 0, nE: 0, frame: 0 };
  cases.push(cur);
  const R = { depth: 0 };
  for (const fn of ['update', 'cmd', 'key', 'hurt', 'placeOnGround', 'placeInAir', 'reconStatus', 'reconSources', 'samSoon', 'lose']) {
    const f = P[fn];
    P[fn] = (...args) => {
      if (R.depth > 0) return f(...args);
      R.depth++; hooks.length = 0; draws.length = 0;
      const before = pstate(P), inp = { keys: [...keys].sort(), ctl: ctx.CTL ? ctlSnap(CTL.state) : null, world: { ...world } };
      let ret; try { ret = f(...args); } finally { R.depth--; }
      const call = { fn, args: js(args.map(a => (a && typeof a === 'object' && !Array.isArray(a) && 'shiftKey' in a ? { shiftKey: a.shiftKey } : a))), in: inp, before, after: pstate(P), hooks: js(hooks), draws: [...draws],
        override: P.override ? js(P.__ov) : null, ret: ret === undefined ? null : fn === 'reconSources' ? (ret ? ret.map(s => [s.x, s.z, s.r]) : null) : ret === P ? 'P' : js(ret) };
      let keep = true;
      if (fn === 'update') {
        const ev = hooks.some(h => h[0] !== 'reconTargets' && h[0] !== 'samSites') || draws.length > 0 || before.alive !== call.after.alive;
        keep = (ev && cur.nE++ < 150) || ((cur.frame % cur.every === 0 || cur.frame < 2) && cur.nS++ < cur.cap);
        cur.frame++;
        if (keep && P.exists) { P.__extra = null; P.render(DT, 0, true, null); const ex = P.__extra; call.extra = ex ? { brg: ex.brg, wptNm: ex.wptNm, wptRel: ex.wptRel, time: ex.time, sched: ex.sched, recon: ex.recon, reconOk: ex.reconOk, film: ex.film, filmRemain: ex.filmRemain, caution: ex.caution,
          map: { x: ex.map.x, z: ex.map.z, bound: ex.map.bound, range: ex.map.range, swath: ex.map.swath } } : null; }
      }
      if (keep) cur.calls.push(call);
      return ret;
    };
  }
  return P;
}
/** fly secs: script(t, P) -> { keys, ctl, cmds: [[fn, ...args]], active } */
function fly(P, secs, script = () => ({}), dt = DT) {
  for (let t = 0; t < secs; t += dt) {
    const s = script(t, P) || {};
    keys.clear(); for (const k of s.keys || []) keys.add(k);
    CTL.state = s.ctl || {};
    for (const [fn, ...a] of s.cmds || []) P[fn](...a);
    P.update(dt, s.active === false ? { active: false } : {});
    if (!P.alive || !P.exists) break;
  }
}
const at = (t, a) => Math.abs(t - a) < DT / 2 - 1e-9;
const on = (t, a, b) => t >= a && t < b;

// ------------------------------------------------------------------------------------------------ the flights
// 1. on the ground: the cart start, the throttles to the MIL detent and through it, brakes, the switches
{
  world = { g: 0, water: false };
  const P = mk('ground', { every: 30, cap: 150 }); P.placeOnGround(0, 0, 0, 0.3, {});
  fly(P, 95, t => ({
    keys: [...(on(t, 40, 45) || on(t, 46, 47) ? ['ShiftLeft'] : []), ...(on(t, 50, 52) ? ['KeyZ'] : []), ...(on(t, 52, 55) ? ['KeyB'] : []), ...(on(t, 55, 56) ? ['Quote'] : []), ...(on(t, 56, 57) ? ['Semicolon'] : []), ...(on(t, 57, 58) ? ['KeyD', 'KeyE'] : [])],
    cmds: [[1, 'KeyI'], [2, 'KeyI'], [38, 'KeyI'], [60, 'KeyG'], [61, 'KeyU'], [61.5, 'KeyU'], [62, 'KeyC'], [62.5, 'KeyC'], [63, 'KeyT'], [64, 'KeyK'], [64.5, 'KeyK'], [65, 'KeyN'], [65.5, 'KeyV'], [66, 'KeyM'], [67, 'KeyX'], [68, 'BracketRight'], [69, 'BracketLeft'], [70, 'Semicolon']]
      .filter(([tt]) => at(t, tt)).map(([, c]) => ['key', c, { shiftKey: false }]).concat(at(t, 80) ? [['key', 'KeyO', {}]] : []).concat(at(t, 66.5) ? [['key', 'KeyM', { shiftKey: true }]] : []),
  }));
}
// 2. a hot jet takes off: the lever (HOTAS) to max AB, rotate, gear up; the HOTAS stick, rudder, toe brakes, buttons
{
  world = { g: 0, water: false };
  const P = mk('takeoff', { every: 20, cap: 150 }); P.placeOnGround(100, 0, -50, 0, { hot: true, fuelLb: 40000 });
  fly(P, 70, t => ({
    ctl: { throttle: t < 2 ? 0.3 : t < 3 ? 0.5 : 1, stick: { x: on(t, 40, 42) ? 0.3 : on(t, 42, 42.5) ? 0.0005 : 0, y: P.A.kias > 205 && t < 40 ? Math.max(-0.5, Math.min(0.5, (0.15 - P.A.attitude().pitch) * 3)) : on(t, 44, 46) ? -0.05 : undefined },
      rudder: on(t, 46, 47) ? -0.3 : 0, brakeL: on(t, 0, 2) ? 0.7 : 0, brakeR: on(t, 1, 2) ? 0.4 : 0, actions: { wheelbrake: on(t, 2, 2.5) }, pressed: { gear: at(t, 25) || at(t, 48), view: at(t, 50) } },
  }));
}
// 3. Mach 3.1 at 75,000 ft: the autopilot's modes, time compression, the cameras over targets (passes ended by a bank
//    and by switching off), the inlets, spikes manual, the seats, DEF, lights, F with nothing burning, hits
{
  const P = mk('cruise', { every: 40, cap: 150 }); world = { g: 0, water: true };
  P.placeInAir(0, 0, 0, 0, { ft: 75000, mach: 3.1, fuelLb: 50000 });
  const T = []; for (let i = 0; i < 14; i++) T.push({ x: (i % 3 - 1) * 1500 + 200 * i, y: 0, z: -2000 - i * 3000, kind: ['sam', 'tank', 'radar'][i % 3], name: i % 4 ? `T${i}` : '', u: i % 2 ? { id: i } : undefined });
  H.targets = () => T;
  fly(P, 80, t => ({
    keys: [...(on(t, 30, 31) ? ['KeyD'] : []), ...(on(t, 32.5, 33.5) ? ['KeyA'] : [])],
    cmds: [[1, 'Backquote'], [2, 'Backquote'], [3, 'Backquote'], [4, 'Backquote'], [5, 'Backquote'], [5.5, 'Backquote'], [5.7, 'Backquote'], [5.9, 'Backquote'], [6, 'KeyK'], [8, 'KeyT'], [9, 'KeyT'], [10, 'KeyT'], [11, 'KeyT'], [12, 'KeyT'],
      [40, 'KeyR'], [42, 'Comma'], [43, 'Period'], [44, 'BracketRight'], [45, 'BracketLeft'], [46, 'KeyN'], [47, 'KeyF'], [48, 'KeyV'], [55, 'KeyK'], [56, 'KeyK']]
      .filter(([tt]) => at(t, tt)).map(([, c]) => ['key', c, { shiftKey: false }])
      .concat(at(t, 41) ? [['key', 'KeyM', { shiftKey: true }]] : []).concat(at(t, 47.5) ? [['key', 'KeyF', { shiftKey: true }], ['key', 'KeyK', { shiftKey: true }], ['key', 'KeyK', { shiftKey: true }]] : [])
      .concat(at(t, 38) ? [['hurt', 0.4, 'FLAK', [-2.1, 0.6, 3.0]], ['hurt', 0.3], ['hurt', 0.5, '', undefined]] : []).concat(at(t, 20) || at(t, 37) ? [['reconStatus'], ['reconSources'], ['samSoon']] : []),
  }));
  H.targets = null;
}
// 4. a fire: an engine shot to pieces, F shuts the fuel off, SHIFT+F re-opens it; the wing burns through
{
  const P = mk('fire', { every: 30 }); world = { g: 0, water: true };
  P.placeInAir(0, 0, 0, 1.2, { ft: 60000, mach: 2.6 });
  fly(P, 50, (t, P) => {
    if (at(t, 1)) { P.dmg.hp.engL = 0.2; P.dmg.ignite(0); }
    if (at(t, 2)) { P.dmg.hp.engR = 0.2; P.dmg.ignite(1); }
    return { cmds: at(t, 4) ? [['key', 'KeyF', {}]] : at(t, 5) ? [['key', 'KeyF', {}]] : at(t, 6) ? [['key', 'KeyF', { shiftKey: true }]] : at(t, 7) ? [['key', 'KeyF', {}]] : at(t, 20) ? [['hurt', 3, 'CANNON'], ['hurt', 3]] : [] };
  });
}
// 5. SAMs: a site ahead with no launch hook (the round leaves from the site), a battery with rounds, one without;
//    DEF on and off; a round doomed by a HAWK; the ECM; bursts into the components
for (const [nm, def, launch, ft, mach, doom] of [['sam-nohook', false, 'none', 40000, 2.0, false], ['sam-launch', true, 'fire', 50000, 2.2, false], ['sam-refused', false, 'refuse', 40000, 2.0, false], ['sam-doomed', false, 'none', 42000, 1.8, true], ['sam-low', false, 'fire', 30000, 1.2, false], ['sam-ecm', true, 'fire', 25000, 0.9, false], ['sam-ecm2', true, 'fire', 24000, 0.8, false], ['sam-ecm3', true, 'none', 26000, 0.85, false]]) {
  const P = mk(nm, { every: 30, noLaunch: launch === 'none', seed: 72 }); world = { g: 0, water: true };
  P.placeInAir(0, 0, 0, 0, { ft, mach });
  if (!def) P.cmd('def');
  const site = { x: 300, y: 4, z: -26000, name: nm === 'sam-low' ? '' : 'SA-2 ALPHA' }, site2 = { x: -9000, z: 3000, name: 'SA-2 BRAVO' };
  H.sites = () => [site2, site];
  H.launch = launch === 'fire' ? (s, pos) => ({ p: new THREE.Vector3(s.x, (s.y || 0) + 8, s.z), dir: new THREE.Vector3(pos.x - s.x, pos.y - (s.y || 0), pos.z - s.z).normalize() }) : launch === 'refuse' ? () => null : null;
  fly(P, 70, (t, P) => { if (doom && P.sams.length) P.sams[0].doomed = true; return { cmds: at(t, 0.5) ? [['samSoon']] : [] }; });
  H.sites = null; H.launch = null;
}
// 5b. probes: the ECM roll's die just either side of DEF's 0.35 (a chosen value in place of the drawn one)
for (const [nm, die] of [['sam-ecm-0.3499', 0.3499], ['sam-ecm-0.3501', 0.3501]]) {
  const P = mk(nm, { every: 30, seed: 72 }); world = { g: 0, water: true };
  P.placeInAir(0, 0, 0, 0, { ft: 25000, mach: 0.9 });
  const site = { x: 300, y: 4, z: -26000, name: 'SA-2 ALPHA' }, site2 = { x: -9000, z: 3000, name: 'SA-2 BRAVO' };
  H.sites = () => [site2, site];
  H.launch = (s, pos) => ({ p: new THREE.Vector3(s.x, (s.y || 0) + 8, s.z), dir: new THREE.Vector3(pos.x - s.x, pos.y - (s.y || 0), pos.z - s.z).normalize() });
  ecmDie = die;
  fly(P, 70, t => ({ cmds: at(t, 0.5) ? [['samSoon']] : [] }));
  H.sites = null; H.launch = null;
  if (ecmDie !== null) throw new Error(`${nm}: no ECM roll`);
}
// 6. the cameras below 20,000 ft and on the ground; a dive into the sea; a crash on land; inactive (AI) frames, the RSO
{
  const P = mk('lowrecon', { every: 10 }); world = { g: 0, water: false };
  P.placeInAir(0, 0, 0, 0.5, { ft: 15000, keas: 380 });
  fly(P, 12, t => ({ cmds: at(t, 1) ? [['key', 'KeyK', {}]] : at(t, 2) ? [['key', 'KeyT', {}]] : [], keys: on(t, 3, 5) ? ['KeyS'] : [] }));
  const Q = mk('ditch', { every: 5, noTargets: true, noSites: true }); world = { g: 0, water: true };
  Q.placeInAir(0, 0, 0, 0, { y: 600, keas: 300 });
  fly(Q, 30, t => ({ keys: on(t, 0, 30) ? ['KeyW'] : [] }));
  const C = mk('crash', { every: 5 }); world = { g: 50, water: false };
  C.placeInAir(0, 0, 0, 0, { y: 700, keas: 300 });
  fly(C, 30, t => ({ keys: on(t, 0, 30) ? ['ArrowUp'] : [] }));
  const I = mk('inactive', { every: 6, ctl: false }); world = { g: 0, water: false };
  I.placeOnGround(0, 0, 0, 0, { hot: true });
  I.A.eng[1].run = false;
  fly(I, 4, t => ({ active: t < 2 ? false : undefined, keys: ['ShiftLeft', 'KeyW'] }));
  I.placeInAir(0, 0, 0, 0, { ft: 40000, mach: 1.5, thr: 0.7, pitch: 0.02 });
  fly(I, 4, t => ({ active: t < 2 ? false : undefined, cmds: at(t, 3) ? [['key', 'BracketRight', {}]] : [], keys: ['KeyD', 'KeyS'] }));
}
// 7. a test pilot's override hook, frame times
{
  const P = mk('override', { every: 3 }); world = { g: 0, water: true };
  P.placeInAir(0, 0, 0, 0, { ft: 30000, keas: 400 });
  P.override = c => { c.pitch = 0.1; c.roll = -0.2; c.throttle[0] = 0.66; c.throttle[1] = 0.5; P.__ov = js(c); };
  fly(P, 2, () => ({}));
  P.override = null; P.__ov = null;
  for (const dt of [1 / 30, 1 / 144, 0.1]) fly(P, 1, () => ({ keys: ['KeyE'] }), dt);
}

let n = 0; const byFn = {};
for (const c of cases) for (const k of c.calls) { n++; byFn[k.fn] = (byFn[k.fn] || 0) + 1; }
console.error(`sr71play: ${cases.length} flights, ${n} recorded calls (${Object.entries(byFn).map(([k, v]) => `${k} ${v}`).join(', ')})`);
report(writeGolden('air/sr71play.json', { module: 'sr71play', seed: 0x5271, cases: cases.map(c => ({ name: c.name, input: c.input, calls: c.calls })) }));
void worldHOfFt; void LB;
