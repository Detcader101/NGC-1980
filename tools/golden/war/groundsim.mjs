#!/usr/bin/env node
// Golden traces for the ground war's host loop: game/js/units/groundwar/groundsim.js (battles per island on their maps,
// the RUNAWAY machines under the squad AI, the Marines, fire, projectiles, point defence, hits, blasts, the level of
// detail, transits, the war's rounds). Rust side: native/crates/ngc-war/src/groundwar/groundsim.rs.
//
//   node tools/golden/war/groundsim.mjs
//
// THE MARINES ARE ANOTHER DOMAIN'S (marine.js, marineai.js, richmarine.js, fieldcare.js, infantry medical / inventory /
// carepose). A loader patch wraps every call groundsim.js makes into them, and every call they make back into
// groundsim (field care's kill / rtd / drag / carry / ev / kitOf), and records them on a TAPE in call order: the
// arguments, the answer and what the call left behind that groundsim reads (a body's fields, the squad AI's intent,
// casualty records, the rich model's soldier, the cover spots claimed, the generator's cursor). The Rust test replays
// the tape: a call the JS made and the port did not (or the other way, or with other arguments) fails. The host's
// hooks (targetsFor, extSeg, extBlast) are taped the same way.
//
// Fights after tools/groundwarbench.mjs's fight() on the RUNAWAY sandbox island (13 Marines dug in round the pad, an
// MV-22 load of STRIDERs, an RW-7 and a seized MBT joining): near the camera with the island's obstacles and a
// helicopter overhead (the war's rounds through segHit / blast / hearWar; a synthetic host that shows it to the
// machines as an air target), far from the camera (no obstacles, the map baked 3 rows a step: the bake budget is an
// input), the camera coming and going (the level of detail both ways), an RW-7 crossing the sea, peace, and a fight
// with the rich Marines and casualty care on. Recorded iterations: the WHOLE ground war before (units with their sims
// and the Marines' views, the squad AIs, the rounds, the maps' progress and cover claims, both generators), every call
// of the iteration (the step and the war's ops) with its dice and its tape, the state after.
import { writeGolden, report, mulberry32 } from '../lib.mjs';
import { T, state, tapHook, snap, nul } from './gen/gsstate.mjs';

const { createGroundSim } = await import('../../../game/js/units/groundwar/groundsim.js');
const { MARINE } = await import('../../../game/js/units/groundwar/marine.js');
const { MAR_T } = await import('../../../game/js/units/groundwar/marineai.js');
const { ROLE_KIT } = await import('../../../game/js/units/groundwar/richmarine.js');
const { AI_RELEASE_T, AI_DRILL } = await import('../../../game/js/units/infantry/carepose.js');
const { sandboxIsland } = await import('../../../game/js/units/runaway/rwworld.js');

// the dice: Math.random for the machines' hits (and nothing else of groundsim's); the bench's own dice apart
// (both re-seeded for each run of a fight: the scan and the recording run are the same fight)
let MR = mulberry32(19800023), BR = mulberry32(19800024);
let draws = null;
T.draws = 0;
Math.random = () => { const v = MR(); T.draws++; if (draws) draws.push(v); return v; };

// ------------------------------------------------------------------------------------------------- fights
const isl = sandboxIsland(1980);
const cases = [];
// a fight is run twice: a scan that notes in which iterations each kind of call and event happens, then the recording
// run: every `every`-th iteration, the ones named, and for each kind that is not everywhere a few spread over the fight
function fight(name, o, every, frames0 = [], nPick = 3) {
  const scan = run(o, () => false, true), pick = new Set(frames0);
  for (const its of Object.values(scan.kinds)) {
    if (its.length > scan.n / 4) continue;
    for (let q = 0; q < nPick && q < its.length; q++) pick.add(its[Math.floor(q * its.length / Math.min(nPick, its.length))]);
  }
  const res = run(o, i => i % every === 0 || pick.has(i), false);
  const s = res.GS.stats;
  console.error(`${name}: ${res.out.length} frames (${Object.keys(scan.kinds).length} kinds); t ${res.GS.time.toFixed(0)} shots ${s.shots[1]}/${s.shots[2]} hits ${s.hits[1]}/${s.hits[2]} kia ${s.kia} wia ${s.wia} rtd ${s.rtd} kills ${s.kills[1]}/${s.kills[2]} rich ${s.richShots} units ${res.GS.units.length}`);
  console.error('  ' + Object.entries(scan.kinds).map(([k, v]) => `${k} ${v.length}`).join(', '));
  cases.push({ name, input: { seed: o.seed, obstacles: !!o.obstacles, full: !!o.full, rich: o.rich || null, care: !!o.care, hooks: !!o.hooks, cave: !!o.cave }, output: { frames: res.out } });
}
function run(o, recOf, scanning) {
  MR = mulberry32(19800023 + o.seed); BR = mulberry32(19800024 + o.seed);
  const kinds = {};
  const I = { id: 0, name: 'TEST', x: 0, z: 0, r: 215, pad: { x: 0, z: 30, r: 8.5, h: isl.height(0, 30) }, structs: [], owner: 1, cave: !!o.cave };
  const heliP = { x: 0, y: 0, z: 0, vx: 0, vz: 0, hits: 0 };
  const hooks = o.hooks ? {
    targetsFor: (B, side) => tapHook('targetsFor', [B.I.id, side], () => side === 2 && GS.time > 20 ? [{ id: 'player', side: 1, kind: 'air', x: heliP.x, y: heliP.y - 1.5, z: heliP.z, vx: heliP.vx, vz: heliP.vz, h: 3, alive: true, firing: 99, cover: 0 }] : []),
    extSeg: (p, ax, ay, az, bx, by, bz) => tapHook('extSeg', [{ ammo: p.ammo, side: p.side, src: p.src, vx: p.vx, vy: p.vy, vz: p.vz }, ax, ay, az, bx, by, bz], () => {
      const sx = bx - ax, sy = by - ay, sz = bz - az, L2 = sx * sx + sy * sy + sz * sz || 1e-9, k = Math.min(1, Math.max(0, ((heliP.x - ax) * sx + (heliP.y - ay) * sy + (heliP.z - az) * sz) / L2));
      const d = Math.hypot(ax + sx * k - heliP.x, ay + sy * k - heliP.y, az + sz * k - heliP.z);
      return d < 2.6 ? { t: k, apply: (x, y, z) => tapHook('apply', [x, y, z], () => { heliP.hits++; }) } : null;
    }, r => r ? { t: r.t } : null),
    extBlast: (x, y, z, r, power, side) => tapHook('extBlast', [x, y, z, r, power, side], () => {}),
  } : {};
  const GS = createGroundSim({ terrainH: isl.heightExact, islands: [I], seed: o.seed, hooks, full: o.full, rich: o.rich, care: o.care });
  T.GS = GS;
  if (o.obstacles) { GS.maps.bakeAll(); GS.maps.setObstacles(I, isl.obstacles.map(q => ({ ...q }))); }
  const B = GS.battle(I), mar = [], rw = [];
  const roles = o.roles || MARINE.ROLES;
  for (let k = 0; k < roles.length; k++) mar.push(GS.addMarine(B, roles[k], (k % 5) * 3 - 6, 40 + Math.floor(k / 5) * 3, 0, { seed: k + 13 * o.seed, name: o.care ? `M${k}` : undefined }));
  GS.squadMarines(B, mar, { type: 'defend', x: 0, z: 30, r: 25 });
  const nR = o.striders ?? 8;
  for (let k = 0; k < nR; k++) rw.push(GS.addStrider(B, -40 + (k % 4) * 4, -130 + Math.floor(k / 4) * 4, Math.PI, { weapon: k % 4 === 0 ? 'coil' : 'xm7', tag: `R-${k}` }));
  for (let k = 0; k < nR; k += 4) GS.squadRW(B, rw.slice(k, k + 4), { type: 'take', x: 0, z: 30, r: 30 });
  for (const v of o.vehicles || []) { const u = v.kind === 'hovertank' ? GS.addHover(B, v.x, v.z, Math.PI) : GS.addMBT(v.kind, B, v.x, v.z, Math.PI, { placeholder: true }); GS.join(B, u, { type: 'take', x: 0, z: 30, r: 30 }); rw.push(u); }
  const out = [], dt = 1 / 30, n = Math.round(o.secs / dt);
  let heliT = 0, rocketT = 5;
  for (let i = 0; i < n; i++) {
    const rec = recOf(i);
    if (scanning) T.count = {};
    const calls = [], pre = rec ? state(GS) : null;
    // run one of the ground war's calls, recording it (args, dice, tape, result) when the iteration is recorded
    const op = (name, args, f, res = r => r) => {
      if (!rec) return f();
      const c = { op: name, args }; draws = []; T.rec = [];
      const r = f();
      c.r = res(r); c.draws = draws; c.tape = snap(T.rec); calls.push(c); draws = null; T.rec = null;
      return r;
    };
    // scripted ops of the case
    for (const s of (o.script || [])) if (typeof s.at === 'function' ? s.at(i) : s.at === i) s.run({ GS, B, I, op, mar, rw });
    const cam = o.cam(GS.time);
    op('step', { dt, cam, peace: !!o.peace?.(GS.time), peaceMar: !!o.peace?.(GS.time), bakeMs: 2 }, () => { GS.peaceMar = !!o.peace?.(GS.time); return GS.step(dt, { cam: { ...cam }, peace: !!o.peace?.(GS.time), bakeMs: 2 }); }, () => null);
    // the helicopter overhead (bench part 4): door gun bursts through segHit, rockets and their blasts, its sound
    if (o.heli && GS.time > o.heli.from) {
      const a = GS.time * 0.08, hx = Math.cos(a) * 220, hz = 30 + Math.sin(a) * 220, hy = 55 + isl.height(hx, hz) * 0.3;
      heliP.vx = (hx - heliP.x) / dt; heliP.vz = (hz - heliP.z) / dt; heliP.x = hx; heliP.y = hy; heliP.z = hz;
      heliT -= dt;
      if (heliT <= 0) {
        heliT = (i % 40 < 26) ? 0.16 : 0.5;
        let best = null, bd = 350;
        for (const u of rw) if (u.alive) { const d = Math.hypot(u.x - hx, u.y - hy, u.z - hz); if (d < bd && B.M.world.los(hx, hy, hz, u.x, u.y + 1.4, u.z)) { bd = d; best = u; } }
        if (best) {
          let px = hx, py = hy, pz = hz; const sp = 0.03, dx = best.x - hx + (BR() - 0.5) * bd * sp, dy = best.y + 1.2 - hy + (BR() - 0.5) * bd * sp, dz = best.z - hz + (BR() - 0.5) * bd * sp, L = Math.hypot(dx, dy, dz);
          let vx = dx / L * 75, vy = dy / L * 75 + 2.2 * L / 75 / 2, vz = dz / L * 75;
          for (let s = 0; s < 200; s++) {
            const nx = px + vx * dt, ny = py + vy * dt, nz = pz + vz * dt; vy -= 2.2 * dt;
            const r = op('segHit', [1, 'm60', px, py, pz, nx, ny, nz, 60, 0], () => GS.segHit(1, 'm60', px, py, pz, nx, ny, nz, 60), r => r ? { t: r.t, unit: r.unit.id, x: r.x, y: r.y, z: r.z } : null);
            if (r || ny < isl.height(nx, nz)) break;
            px = nx; py = ny; pz = nz;
          }
          op('hearWar', [hx, hy, hz, 1, 380, 'player'], () => GS.hearWar(hx, hy, hz, 1, 380), () => null);
          if ((rocketT -= 0.16) <= 0) {
            rocketT = 10;
            for (let q = 0; q < 2; q++) {
              let px = hx, py = hy, pz = hz; const e = 0.012 * bd, dx = best.x - hx + (BR() - 0.5) * e, dy = best.y + 1 - hy + (BR() - 0.5) * e, dz = best.z - hz + (BR() - 0.5) * e, L = Math.hypot(dx, dy, dz);
              let vx = dx / L * 105, vy = dy / L * 105 + 1.2 * L / 105 / 2, vz = dz / L * 105;
              for (let st = 0; st < 200; st++) {
                const nx = px + vx * dt, ny = py + vy * dt, nz = pz + vz * dt; vy -= 1.2 * dt;
                const hit = op('segHit', [1, 'ffar', px, py, pz, nx, ny, nz, 300, 0.3], () => GS.segHit(1, 'ffar', px, py, pz, nx, ny, nz, 300, 0.3), r => r ? { t: r.t, unit: r.unit.id, x: r.x, y: r.y, z: r.z } : null);
                if (hit || ny < isl.height(nx, nz)) { const q2 = hit || { x: nx, y: Math.max(ny, isl.height(nx, nz)), z: nz }; op('blast', [q2.x, q2.y, q2.z, 6 * 0.9, 1, 1], () => GS.blast(q2.x, q2.y, q2.z, 6 * 0.9, 1, 1), () => null); break; }
                px = nx; py = ny; pz = nz;
              }
            }
          }
        }
      }
    }
    if (rec) out.push({ i, pre, calls, post: state(GS) });
    if (scanning) { for (const e of GS.events) T.count['ev.' + e.e] = 1; for (const k of Object.keys(T.count)) (kinds[k] ||= []).push(i); }
  }
  T.count = null; T.GS = null;
  return { out, kinds, n, GS };
}
const near = () => ({ x: 0, y: 60, z: 0 }), far = () => ({ x: 3000, y: 50, z: 3000 });
// scripted ops: an RW-7 off the sea (transit), an evacuation, the war's own round at a man (hitUnit), a casualty moved (place)
const transitHover = at => ({ at, run: ({ GS, B, op }) => {
  const u = op('addHover', [null, -260, -200, 0.6], () => GS.addHover(null, -260, -200, 0.6, { tag: 'RW7-T' }), u => u.id);
  op('transit', [u.id, [[-200, -170], [-120, -140], [-60, -110]], 0, { type: 'take', x: 0, z: 30, r: 30 }], () => GS.transit(u, [[-200, -170], [-120, -140], [-60, -110]], B, { type: 'take', x: 0, z: 30, r: 30 }), () => null);
} });
const evac = at => ({ at, run: ({ GS, op }) => {
  const list = op('casualties', [0, 40, 60], () => GS.casualties(0, 40, 60), r => r.map(u => u.id));
  if (list.length) op('evacuate', [list[0].id], () => GS.evacuate(list[0]), () => null);
} });
const hitUnit = at => ({ at, run: ({ GS, op, rw }) => {
  const u = rw.find(q => q.alive && q.kind === 'strider'); if (!u) return;
  op('hitUnit', [1, 'm16', u.id, u.x, u.y + 1.5, u.z, [1, 0, 0], 60], () => GS.hitUnit(1, 'm16', u, u.x, u.y + 1.5, u.z, [1, 0, 0], 60), r => r ? { part: nul(r.part), pen: nul(r.pen) } : null);
} });
const placeMan = at => ({ at, run: ({ GS, op, mar }) => {
  const u = mar.find(q => q.alive); if (!u) return;
  op('place', [u.id, u.x + 1.5, u.z - 0.5, 0.3], () => GS.place(u, u.x + 1.5, u.z - 0.5, 0.3), () => null);
} });
fight('near.1', { seed: 1, secs: 150, obstacles: true, cam: near, heli: { from: 40 }, hooks: true, vehicles: [{ kind: 'hovertank', x: 0, z: -150 }, { kind: 'm1a2', x: 20, z: -150 }],
  script: [hitUnit(1500), placeMan(1800)] }, 151, [1201, 1202, 1500, 1800, 3000]);
fight('far.2', { seed: 2, secs: 160, cam: t => (t > 90 && t < 120 ? near() : far()), vehicles: [{ kind: 't90m', x: -20, z: -150 }],
  peace: t => t > 140, script: [transitHover(300)] }, 157, [300, 2700, 2701, 3600, 4200]);
fight('care.3', { seed: 3, secs: 150, obstacles: true, cam: near, rich: { r: 120, max: 14 }, care: true, roles: [...MARINE.ROLES.slice(0, 12), 'doc'],
  heli: { from: 60 }, script: [evac(3000), evac(4000), placeMan(2500)] }, 149, [2500, 3000, 4000]);
fight('cave.4', { seed: 4, secs: 40, cave: true, cam: near, striders: 4, full: true, vehicles: [{ kind: 'm1a2', x: 0, z: -60 }] }, 37);
// casualty care: no machines; the war's rounds (side 2: a WASP's gun) wound a few men, the corpsman and buddies treat them,
// drag and carry them to the collection point; the four nearest on the rich model, the rest on the cheap one
const wound = (at, ks) => ({ at, run: ({ GS, op, mar }) => {
  for (const k of ks) { const u = mar[k]; if (!u.alive) continue; const a = [u.x + 6, u.y + 0.35, u.z + 0.2], b = [u.x - 1, u.y + 0.35, u.z];
    op('segHit', [2, 'mg', ...a, ...b, 40, 0], () => GS.segHit(2, 'mg', ...a, ...b, 40), r => r ? { t: r.t, unit: r.unit.id, x: r.x, y: r.y, z: r.z } : null); }
} });
fight('care.5', { seed: 5, secs: 240, obstacles: true, cam: near, striders: 0, rich: { r: 66, max: 4 }, care: true, roles: [...MARINE.ROLES.slice(0, 12), 'doc'],
  script: [wound(30, [1, 3, 5, 7, 9, 11, 4]), wound(31, [1, 3, 9, 10, 6]), wound(32, [3, 2, 0, 9]), wound(33, [1, 7, 8]), evac(5000), evac(6000)] }, 199, [30, 31, 32, 33, 5000, 6000]);
// (fifth pass) a grenade dropped live: a man in the middle of his M67 drill with the pin out (ready or cooking) is cut
// down by a burst (twice in the fight); and men dying of their wounds: the whole squad wounded with nobody left to
// treat them (field care's kill after the bleed-out clock, 4-12 min)
const dropLive = { at: () => true, run: ({ GS, op, mar }) => {
  if ((GS.__dropN || 0) >= 2) return;
  const u = mar.find(q => q.alive && q.able && q.thr && !q.thr.gone && (q.thr.phase === 'ready' || q.thr.phase === 'cook')); if (!u) return;
  GS.__dropN = (GS.__dropN || 0) + 1;
  const a = [u.x + 6, u.y + 1.2, u.z + 0.1], b = [u.x - 1, u.y + 1.2, u.z];
  op('segHit', [2, 'hmg', ...a, ...b, 400, 0], () => GS.segHit(2, 'hmg', ...a, ...b, 400), r => r ? { t: r.t, unit: r.unit.id, x: r.x, y: r.y, z: r.z } : null);
} };
fight('drop.6', { seed: 6, secs: 120, obstacles: true, cam: near, roles: [...MARINE.ROLES.slice(0, 12), 'doc'], script: [dropLive] }, 401);
// (the men still on their feet are hit again, and again every 5 s, until nobody is left to treat the others)
const woundAble = at => ({ at, run: ({ GS, op, mar }) => {
  for (const u of mar) { if (!u.alive || !u.able) continue; const a = [u.x + 6, u.y + 0.35, u.z + 0.2], b = [u.x - 1, u.y + 0.35, u.z];
    op('segHit', [2, 'mg', ...a, ...b, 40, 0], () => GS.segHit(2, 'mg', ...a, ...b, 40), r => r ? { t: r.t, unit: r.unit.id, x: r.x, y: r.y, z: r.z } : null); }
} });
fight('dow.7', { seed: 7, secs: 760, obstacles: true, cam: near, striders: 0, care: true, roles: [...MARINE.ROLES.slice(0, 12), 'doc'],
  script: [30, 31, 32, 33, 34, 35, ...Array.from({ length: 140 }, (_, k) => 180 + k * 150)].map(at => woundAble(at)) }, 1499, [30, 31, 32, 33, 34, 35]);
// two files (each under ~5 MB gzipped): the bench's fights near and far; casualty care with the rich Marines, a cave island
const consts = { speed: MAR_T.SPEED, roleKit: ROLE_KIT, releaseT: AI_RELEASE_T, cookS: AI_DRILL.find(d => d[0] === 'cook')[1] };
const pick = names => cases.filter(c => names.includes(c.name));
report(writeGolden('war/groundsim.fights.json', { module: 'units/groundwar/groundsim', consts, cases: pick(['near.1', 'far.2']) }));
report(writeGolden('war/groundsim.care.json', { module: 'units/groundwar/groundsim', consts, cases: pick(['care.3', 'cave.4']) }));
report(writeGolden('war/groundsim.wounded.json', { module: 'units/groundwar/groundsim', consts, cases: pick(['care.5', 'drop.6', 'dow.7']) }));
