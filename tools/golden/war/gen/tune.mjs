#!/usr/bin/env node
// Generates the rows of DEF in native/crates/ngc-war/src/defence/tune.rs from game/js/units/defence/tune.js (paste
// between `pub static DEF: &[Def] = &[` and `];`, then cargo fmt). tests/defence.rs checks the table against the JS.
//   node tools/golden/war/gen/tune.mjs
const { DEF, DEF_WAR } = await import('../../../../game/js/units/defence/tune.js');
const f = v => { const s = String(v); return /[.e]/.test(s) ? s : s + '.0'; };
const opt = v => v === undefined ? 'None' : `Some(${f(v)})`;
const os = v => v === undefined ? 'None' : `Some(${JSON.stringify(v)})`;
let out = [];
for (const [k, T] of Object.entries(DEF)) {
  const G = T.gun, M = T.msl, B = T.beam;
  const gun = G ? `Some(Gun { range: ${f(G.range)}, near: ${f(G.near)}, rate: ${f(G.rate)}, burst: ${f(G.burst)}, pause: ${f(G.pause)}, speed: ${f(G.speed)}, spread: ${f(G.spread)}, flak_rate: ${opt(G.flakRate)}, flak_jit: ${opt(G.flakJit)}, flak_err: ${opt(G.flakErr)}, flak_err_player: ${opt(G.flakErrPlayer)}, ramp: ${opt(G.ramp)} })` : 'None';
  const msl = M ? `Some(Msl { min: ${f(M.min)}, range: ${f(M.range)}, salvo: ${f(M.salvo)}, gap: ${f(M.gap)}, reload: ${f(M.reload)}, speed0: ${f(M.speed0)}, speed: ${f(M.speed)}, accel: ${f(M.accel)}, turn: ${f(M.turn)}, life: ${f(M.life)}, prox: ${f(M.prox)}, dmg: ${f(M.dmg)}, player_dmg: ${f(M.playerDmg)}, lock_extra: ${f(M.lockExtra)}, vis: ${os(M.vis)}, radar: ${!!M.radar}, chaff_p: ${opt(M.chaffP)} })` : 'None';
  const beam = B ? `Some(Beam { range: ${f(B.range)}, charge: ${f(B.charge)}, on: ${f(B.on)}, dwell: ${f(B.dwell)}, dps: ${f(B.dps)}, player_dps: ${f(B.playerDps)}, cool: ${f(B.cool)}, width: ${f(B.width)}, full: ${f(B.full)}, falloff: ${f(B.falloff)} })` : 'None';
  out.push(`    Def { key: ${JSON.stringify(k)}, name: ${JSON.stringify(T.name)}, side: ${T.side}, hp: ${f(T.hp)}, r: ${f(T.r)}, h: ${f(T.h)}, yaw_rate: ${f(T.yawRate)}, pitch_rate: ${f(T.pitchRate)}, pitch_min: ${f(T.pitchMin)}, pitch_max: ${f(T.pitchMax)}, scan: ${f(T.scan)}, lock: ${f(T.lock)}, lock_keep: ${opt(T.lockKeep)}, tol: ${f(T.tol)}, spin: ${opt(T.spin)}, min_alt: ${opt(T.minAlt)}, search_r: ${opt(T.searchR)}, chaff_range: ${opt(T.chaffRange)}, tone_range: ${opt(T.toneRange)}, rwr: ${os(T.rwr)}, gun: ${gun}, msl: ${msl}, beam: ${beam} },`);
}
console.log(out.join('\n'));
