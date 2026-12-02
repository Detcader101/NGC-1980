// Whole-state snapshots of the C-130H (c130fm.js) and the SR-71A (sr71fm.js) sims, in the shapes the existing exporters
// write (tools/golden/air/c130fm.mjs, sr71fm.mjs) so the Rust tests load them with the same code (tests/c130state,
// tests/sr71state). Copied, not imported: those exporters write their goldens when imported.

const v3 = v => [v.x, v.y, v.z];

const C_ENG_OPT = ['peakTit', 'shpGov', 'Ndot', 'shpCmd', 'wasRun'];
export function snapC130(A) {
  const s = { pos: v3(A.pos), vel: v3(A.vel), q: [A.q.x, A.q.y, A.q.z, A.q.w], w: v3(A.w), fuel: A.fuel, payload: A.payload, surf: { ...A.surf }, trim: A.trim, flap: A.flap, flapSel: A.flapSel,
    gear: A.gear, gearCmd: A.gearCmd, ramp: A.ramp, rampCmd: A.rampCmd, door: [...A.door], doorCmd: [...A.doorCmd], autoFeatherArm: A.autoFeatherArm, steer: A.steer, wow: [...A.wow], slip: [...A.slip],
    onGround: A.onGround, dead: A.dead || '', alpha: A.alpha, beta: A.beta, tas: A.tas, eas: A.eas, kias: A.kias, mach: A.mach, qbar: A.qbar, nz: A.nz, ny: A.ny, sep: A.sep, buffet: A.buffet,
    rho: A.rho, sigma: A.sigma, Tc: A.Tc, tSim: A.tSim, ap: { ...A.apState }, battery: A.battery, gtc: { ...A.gtc }, bleedValve: A.bleedValve };
  for (const k of ['nzMax', 'nzMin', 'hardT']) if (A[k] !== undefined) s[k] = A[k];
  if (A.overT !== undefined) s.overT = !!A.overT;
  if (A.dm) s.dm = JSON.parse(JSON.stringify(A.dm));
  if (A.wind) s.wind = { ...A.wind };
  s.eng = A.eng.map(e => { const o = { cond: e.cond, run: e.run, N: e.N, beta: e.beta, shp: e.shp, tit: e.tit, ff: e.ff, torque: e.torque, thrust: e.thrust, Qa: e.Qa, vi: [...e.vi], start: e.start,
    fire: e.fire === 'out' ? 'out' : e.fire ? 'burning' : '', hp: e.hp, nts: e.nts, autoFeathered: e.autoFeathered, lever: e.lever, light: e.light, starter: e.starter };
    for (const k of C_ENG_OPT) if (e[k] !== undefined) o[k] = k === 'wasRun' ? !!e[k] : e[k]; return o; });
  return s;
}

const S_ENG = ['n', 'ab', 'run', 'start', 'thrust', 'ff', 'egt', 'nozzle', 'spike', 'bypass', 'unstart', 'restart', 'cit', 'overT', 'damaged', 'thr'];
const S_NUMS = ['fuel', 'trim', 'gear', 'gearCmd', 'canopy', 'canopyCmd', 'steer', 'alpha', 'beta', 'tas', 'eas', 'kias', 'keas', 'mach', 'qbar', 'nz', 'ny', 'rho', 'sigma',
  'altFt', 'isaT', 'cit', 'skinT', 'burst', 'leak', 'refuel', 'tSim', 'wheelRot', 'nzMax', 'nzMin', 'overspeedT', 'damage'];
const S_OPT = ['gearT', 'hardT', 'chuteInfl'];
const S_OPTB = ['overG', 'osEv', 'tyreEv'];
export function snapSR71(A) {
  const s = { pos: v3(A.pos), vel: v3(A.vel), q: [A.q.x, A.q.y, A.q.z, A.q.w], w: v3(A.w), surf: { ...A.surf }, wow: [...A.wow], slip: [...A.slip], strut: [...A.strut],
    chute: A.chute, onGround: A.onGround, dead: A.dead || '', spikeMode: A.spikeMode, spikeManual: [...A.spikeManual], restartArm: A.restartArm, sas: { ...A.sas }, limiter: A.limiter,
    rng: A.rand.state(), ap: { ...A.ap } };
  for (const k of S_NUMS) { if (typeof A[k] !== 'number') throw new Error(`A.${k} is ${A[k]}`); s[k] = A[k]; }
  for (const k of S_OPT) if (A[k] !== undefined) s[k] = +A[k];
  for (const k of S_OPTB) if (A[k] !== undefined) s[k] = !!A[k];
  if (A.forceUnstart !== undefined && A.forceUnstart !== null) s.forceUnstart = A.forceUnstart;
  if (A.dm) s.dm = JSON.parse(JSON.stringify(A.dm));
  s.eng = A.eng.map(e => { const o = {}; for (const k of S_ENG) o[k] = e[k]; for (const k of ['abFill', 'calm']) if (e[k] !== undefined) o[k] = e[k]; if (e.lit !== undefined) o.lit = !!e.lit; return o; });
  return s;
}
