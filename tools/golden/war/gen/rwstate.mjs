// Shared by the RUNAWAY exporters (not an exporter itself): the machines' and the squad AI's state as JSON.
// Rust side: native/crates/ngc-war/tests/common/runaway.rs reads and writes the same shapes.
export const nul = v => v === undefined ? null : v;
export const snap = o => JSON.parse(JSON.stringify(o));

export const striderSt = S => ({
  id: S.id, c: S.c, v: S.v, yaw: S.yaw, aimYaw: S.aimYaw, aimPitch: S.aimPitch, headYaw: S.headYaw, headPitch: S.headPitch, lean: S.lean, leanV: S.leanV,
  feet: S.feet.map(f => ({ i: f.i, x: f.x, y: f.y, z: f.z, yaw: f.yaw, n: f.n, stance: f.stance, lift: f.lift, glitch: f.glitch, sw: f.sw ? { ...f.sw } : null })),
  stance: S.stance, vI: S.vI, t: S.t, T: S.T, vRef: S.vRef, cop: S.cop, xi: S.xi, omega: S.omega, mode: S.mode, stumble: S.stumble,
  fall: S.fall ? { px: S.fall.px, py: S.fall.py, pz: S.fall.pz, dir: S.fall.dir, L: S.fall.L, L0: S.fall.L0, th: S.fall.th, thd: S.fall.thd, why: S.fall.why, yaw: S.fall.yaw, settle: S.fall.settle, impact: S.fall.impact, fwdDot: S.fall.fwdDot, th0: nul(S.fall.th0), Lg: nul(S.fall.Lg) } : null,
  getup: S.getup, downT: S.downT, hp: S.hp, dmgTaken: S.dmgTaken, glitch: S.glitch, blind: S.blind, armed: S.armed, alive: S.alive, crouch: S.crouch, run: S.run, speed: S.speed, servo: S.servo,
  time: S.time, stepCount: S.stepCount, falls: S.falls, bodyH: S.bodyH,
  stats: { maxStretch: S.stats.maxStretch, minFootClear: S.stats.minFootClear, legStop: nul(S.stats.legStop) },
  prep: S.prep ? { st: S.prep.st, t: S.prep.t, dx: nul(S.prep.dx), dz: nul(S.prep.dz) } : null,
  plan: nul(S.plan), dev: nul(S.dev), slope: nul(S.slope), stepT0: nul(S.stepT0), stepC: nul(S.stepC), vRefStep: nul(S.vRefStep),
});
export const hoverSt = T => ({ p: T.p, v: T.v, q: T.q, w: T.w, vInt: T.vInt, attI: T.attI, fan: T.fan, fanCmd: T.fanCmd, press: T.press, gap: T.gap, gapRate: T.gapRate, contact: T.contact,
  turretYaw: T.turretYaw, gunPitch: T.gunPitch, turretTgt: T.turretTgt, gunTgt: T.gunTgt, hp: T.hp, fanHp: T.fanHp, alive: T.alive, time: T.time, lift: T.lift, speed: T.speed, drift: T.drift,
  vec: T.vec, recoil: T.recoil, charge: T.charge, pdCool: T.pdCool, stats: T.stats, rideI: nul(T.rideI) });
export const mbtSt = T => ({ p: T.drive.p, yaw: T.drive.yaw, pitch: T.drive.pitch, roll: T.drive.roll, speed: T.drive.speed, yawRate: T.drive.yawRate, wheelSpin: T.drive.wheelSpin, engine: T.drive.engine, slip: T.drive.slip,
  turretYaw: T.turretYaw, gunPitch: T.gunPitch, reload: T.reload, hp: T.hp, alive: T.alive });

// the squad AI: contacts are objects shared between a squad's picture and its members' own (link up): each distinct
// object gets a reference number, the maps list [key, ref]
export function aiSt(AI, world) {
  const refs = new Map(), objs = [];
  const ref = k => { if (!refs.has(k)) { refs.set(k, objs.length); objs.push({ id: k.id, x: k.x, y: nul(k.y), z: k.z, vx: k.vx, vz: k.vz, h: k.h, kind: k.kind, t: k.t, conf: k.conf, err: k.err, seen: k.seen, heard: !!k.heard, by: k.by, firing: nul(k.firing), px: nul(k.px), pz: nul(k.pz) }); } return refs.get(k); };
  const cover = c => {
    if (!c) return null;
    if (c.terrain) return { x: c.x, z: c.z, y: c.y, h: c.h, nx: c.nx, nz: c.nz, terrain: true };
    const ob = world.obstacles.indexOf(c.ob); return { x: c.x, z: c.z, y: c.y, h: c.h, nx: c.nx, nz: c.nz, spot: [ob, c.ob.cover.indexOf(c)] };
  };
  const squads = AI.squads.map(S => ({
    id: S.id, side: S.side, members: S.members.map(m => m.id), order: S.order, state: S.state, stateT: S.stateT, know: [...S.know].map(([k, v]) => [k, ref(v)]),
    thinkT: S.thinkT, boundT: S.boundT, team: S.team, linkDown: S.linkDown, freeze: S.freeze, leader: nul(S.leader), volley0: S.volley0, flank: S.flank, rally: S.rally, ratio: S.ratio,
    contactT: S.contactT, lastEnemyCount: S.lastEnemyCount, note: S.note, patrolI: S.patrolI, holdUntil: nul(S.holdUntil), leaderNow: nul(S.leaderNow), cx: nul(S.cx), cz: nul(S.cz),
    threat: nul(S.threat), regroupT: nul(S.regroupT), fightT: nul(S.fightT), scanBase: nul(S.scanBase),
  }));
  const members = [];
  for (const S of AI.squads) for (const m of S.members) {
    const a = m.ai;
    members.push({ id: m.id, move: a.move, run: a.run, crouch: a.crouch, face: nul(a.face), aim: a.aim, aimId: a.aimId, fire: a.fire, state: a.state, note: a.note, supp: a.supp, team: a.team, dest: a.dest,
      cover: cover(a.cover), own: [...a.own].map(([k, v]) => [k, ref(v)]), spot: [...a.spot], lookAcc: nul(a.lookAcc), look: nul(a.look), flanker: !!a.flanker, boundI: nul(a.boundI), openDest: nul(a.openDest),
      vdest: nul(a.vdest), vdestT: nul(a.vdestT), wasAT: !!a.wasAT, lastFireT: nul(a.lastFireT), ring: nul(a.ring), ringT: nul(a.ringT), coverT: nul(a.coverT), prevState: nul(a.prevState), stateT0: nul(a.stateT0) });
  }
  return { time: AI.time, r: AI.__R.st(), sounds: AI.sounds.map(s => ({ x: s.x, y: s.y, z: s.z, loud: s.loud, side: s.side, kind: s.kind, src: nul(s.src), t: s.t })), logN: AI.log.length, squads, members, objs };
}
// the cover spots a squad AI or the sandbox has claimed
export const takenSt = world => { const out = []; world.obstacles.forEach((o, i) => o.cover.forEach((c, k) => { if (c.taken != null) out.push([i, k, c.taken, nul(c.takenT)]); })); return out; };

// the loader patches: rwworld.rng exposes its state, the sandbox and the squad AI their generators
export const loaderPatch = `
const patch = (src, a, b, who) => { if (!src.includes(a)) throw new Error('exporter: patch point not found in ' + who + ': ' + a); return src.replace(a, b); };
export async function load(u, c, n) {
  const r = await n(u, c);
  const rw = u.endsWith('/units/runaway/rwworld.js'), sb = u.endsWith('/units/runaway/sandbox.js'), sq = u.endsWith('/units/runaway/squadai.js');
  if (!rw && !sb && !sq) return r;
  let src = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
  if (rw) src = patch(src, 'export function rng(seed) { let a = seed >>> 0; return () => {', 'export function rng(seed) { let a = seed >>> 0; const __f = () => {', 'rwworld.js')
    .replace('return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }', 'return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; __f.st = () => a; return __f; }');
  if (sb) src = patch(src, '  const gauss = () =>', '  B.__R = R;\\n  const gauss = () =>', 'sandbox.js');
  if (sq) src = patch(src, '  const AI = { squads: [], time: 0, sounds: [], log: [] };', '  const AI = { squads: [], time: 0, sounds: [], log: [] }; AI.__R = R;', 'squadai.js');
  return { ...r, source: src, shortCircuit: true };
}`;
