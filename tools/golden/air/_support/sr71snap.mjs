// Whole-state snapshots of the SR-71A's player layer (units/air/sr71play.js: the layer, the sim, the damage model) in the
// shape tools/golden/air/sr71play.mjs writes, so the craft's exporter (sr71craft.mjs) records the same thing and the Rust
// tests load both with the same code. Pure: the exporter hands in the damage table and reads `P.__hidden` (its own
// instrument patch of sr71play.js). Object identities (targets, sites, rounds) are numbered in the order first seen.

const v3 = v => [v.x, v.y, v.z];
const js = o => JSON.parse(JSON.stringify(o, (k, v) => (v === undefined ? null : v)));

export function sr71Snaps(SR71_PARTS) {
  let nextId = 1; const ids = new WeakMap();
  const idOf = o => { if (!o) return null; let i = ids.get(o); if (!i) { i = nextId++; ids.set(o, i); } return i; };
  const ENG = ['n', 'ab', 'run', 'start', 'thrust', 'ff', 'egt', 'nozzle', 'spike', 'bypass', 'unstart', 'restart', 'cit', 'overT', 'damaged', 'thr'];
  const NUMS = ['fuel', 'trim', 'gear', 'gearCmd', 'canopy', 'canopyCmd', 'steer', 'alpha', 'beta', 'tas', 'eas', 'kias', 'keas', 'mach', 'qbar', 'nz', 'ny', 'rho', 'sigma',
    'altFt', 'isaT', 'cit', 'skinT', 'burst', 'leak', 'refuel', 'tSim', 'wheelRot', 'nzMax', 'nzMin', 'overspeedT', 'damage'];
  function simSnap(A) {
    const s = { pos: v3(A.pos), vel: v3(A.vel), q: [A.q.x, A.q.y, A.q.z, A.q.w], w: v3(A.w), surf: { ...A.surf }, wow: [...A.wow], slip: [...A.slip], strut: [...A.strut],
      chute: A.chute, onGround: A.onGround, dead: A.dead || '', spikeMode: A.spikeMode, spikeManual: [...A.spikeManual], restartArm: A.restartArm, sas: { ...A.sas }, limiter: A.limiter,
      rng: A.rand.state(), ap: { ...A.ap } };
    for (const k of NUMS) s[k] = A[k];
    for (const k of ['gearT', 'hardT', 'chuteInfl']) if (A[k] !== undefined) s[k] = +A[k];
    for (const k of ['overG', 'osEv', 'tyreEv']) if (A[k] !== undefined) s[k] = !!A[k];
    if (A.forceUnstart !== undefined && A.forceUnstart !== null) s.forceUnstart = A.forceUnstart;
    if (A.dm) s.dm = JSON.parse(JSON.stringify(A.dm));
    s.eng = A.eng.map(e => { const o = {}; for (const k of ENG) o[k] = e[k]; for (const k of ['abFill', 'calm']) if (e[k] !== undefined) o[k] = e[k]; if (e.lit !== undefined) o.lit = !!e.lit; return o; });
    s.events = A.events.map(e => ({ ...e }));
    return s;
  }
  const H4 = o => [o.A, o.B, o.L, o.R];
  const dState = D => ({
    hp: SR71_PARTS.map(p => D.hp[p.id]), fire: [...D.fire], fireT: [...D.fireT], shutoff: [...D.shutoff], hydQ: H4(D.hydQ), hydP: H4(D.hydP),
    ln2: D.ln2, tankP: D.tankP, gen: [...D.gen], batt: D.batt, cabinAlt: D.cabinAlt, oil: [...D.oil], derich: [...D.derich], events: js(D.events),
    mods: D.mods ? { ...js(D.mods), hydP: H4(D.mods.hydP) } : null, caution: D.caution, warning: D.warning, cautionAck: D.cautionAck, warningAck: D.warningAck,
    lit: [...D.lit], leak: D.leak ?? null, key: D._key ?? null, warn: D._warn ?? null, last: D.C.last ?? null,
  });
  const tSnap = t => ({ x: t.x, y: t.y, z: t.z, kind: t.kind, name: t.name || '', u: idOf(t.u || t) });
  const siteSnap = s => ({ x: s.x, y: s.y ?? 0, z: s.z, name: s.name || '', id: idOf(s) });
  function pstate(P) {
    const R = P.recon, Hd = P.__hidden;
    return {
      seat: P.seat, view: P.view, active: P.active, alive: P.alive, exists: P.exists, thr: P.thr, thrDetent: P.thrDetent, thrSrc: P.thrSrc ?? null, kb: { ...P.kb }, ctl: js(P.ctl),
      timeK: P.timeK, lights: P.lights, cart: P.cart, starting: P.starting, def: P.def,
      recon: { on: R.on, film: R.film, frames: R.frames, pass: R.pass ? { t0: R.pass.t0, found: R.pass.found.map(tSnap), seen: [...R.pass.seen].map(idOf), x0: R.pass.x0, z0: R.pass.z0 } : null,
        seen: [...R.seen].map(idOf), last: R.last, swath: R.swath, ok: R.ok, why: R.why, marks: R.marks.map(m => ({ x: m.x, z: m.z, kind: m.kind, name: m.name, u: idOf(m.u), t: m.t })),
        trail: R.trail.map(p => ({ ...p })), strips: R.strips.map(s => ({ ...s })), passes: R.passes, cur: R.cur ? R.strips.indexOf(R.cur) : null },
      sams: P.sams.map(m => ({ p: v3(m.p), v: v3(m.v), t: m.t, site: siteSnap(m.site), miss: m.miss, doomed: !!m.doomed })),
      rwr: P.rwr, warn: P.warn, caution: P.caution, cautions: [...P.cautions], wpt: P.wpt ? [P.wpt.x, P.wpt.z] : null, time: P.time,
      thrLastHw: Hd.thrLastHw ?? null, samCd: Hd.samCd, A: simSnap(P.A), D: dState(P.dmg),
    };
  }
  return { idOf, simSnap, dState, tSnap, siteSnap, pstate };
}
