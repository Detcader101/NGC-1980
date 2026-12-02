// Unit voice contracts: real state edges / completion feeds, identities, resets and phrase coverage.
// No browser, generated audio or simulator mutation. Full airbase flight evidence is captured separately.
import assert from 'node:assert/strict';
import {createHooks} from '../game/js/voice/hooks.js';
import {PHRASES, fill} from '../game/js/voice/phrases.js';
let checks = 0;
const check = (ok, label) => { assert.ok(ok, label); checks++; console.log('PASS ' + label); };
function aircraft(id) {
  const A = {onGround:true, eng:Array.from({length:id === 'sr71' ? 2 : 4}, () => ({run:false})), chute:'stowed'};
  const D = {id, out:true, alive:true, sortie:{airborne:false, onBase:true, stopped:true, t:0},
    present(){return this.out && this.alive;}};
  if (id === 'sr71') Object.assign(D, {sim:A, home:null, P:{time:0, starting:false, recon:{on:false, pass:null, frames:0, last:0}}});
  else Object.assign(D, {S:A, ap:null});
  return D;
}
function fixture(craft = 'sr71') {
  const calls = [], G = {craft,state:'play'}, refs = {G, c130C:aircraft('c130'), sr71C:aircraft('sr71')};
  const V = {ctx:{state:'play',unit:craft,craft,ear:{x:0,y:0,z:0,yaw:0}},queue:[],speak:o=>{calls.push(o);return o;}};
  const H = createHooks(V); H.attach(refs);
  const tick = () => H.update(1 / 60), cats = id => calls.filter(c => c.role === id).map(c => c.cat);
  tick();
  return {H,V,G,refs,calls,tick,cats};
}
const s = fixture(), sr = s.refs.sr71C;
check(s.calls.length === 0, 'initial grounded aircraft do not invent engine or flight events');
sr.P.starting = true; s.tick(); sr.sim.eng.forEach(e => {e.run = true;}); s.tick();
check(s.cats('sr71').join(',') === 'start,engines', 'SR-71 start cart and both running are observed separately');
const beforeIdle = s.calls.length; s.tick(); s.tick();
check(s.calls.length === beforeIdle, 'unchanged simulation state remains silent');
sr.sim.onGround = false; sr.sortie.airborne = true; s.tick();
check(s.calls.at(-1).cat === 'airborne' && s.calls.at(-1).net === 'uhf', 'SR-71 airborne sortie transition reaches the radio');
sr.P.recon.on = true; s.tick();
check(s.calls.at(-1).cat === 'camerasOn' && !s.cats('sr71').includes('reconPhoto'), 'camera power does not claim a completed photographic pass');
s.H.hud('RECON PASS COMPLETE: 3 TARGETS PHOTOGRAPHED  -  3 TANKS', 'feed');
check(!s.cats('sr71').includes('reconPhoto'), 'no captured frames cannot produce film results');
sr.P.recon.frames = 12; sr.P.recon.last = 6; sr.P.recon.pass = {found:[{}, {}, {}]};
s.H.hud('RECON PASS COMPLETE: 3 TARGETS PHOTOGRAPHED  -  3 TANKS', 'feed');
check(!s.cats('sr71').includes('reconPhoto'), 'an ongoing pass cannot be announced complete');
sr.P.recon.pass = null;
s.H.hud('RECON PASS COMPLETE: 3 TARGETS PHOTOGRAPHED  -  3 TANKS', 'feed');
const film = s.calls.at(-1); s.H.hud('RECON PASS COMPLETE: 3 TARGETS PHOTOGRAPHED  -  3 TANKS', 'feed');
check(s.calls.at(-1) === film && film.vars.n === '3', 'completed pass reports its actual count once');
sr.P.recon.frames = 14; sr.P.recon.last = 7;
s.H.hud('RECON PASS COMPLETE: 3 TARGETS PHOTOGRAPHED  -  3 TANKS', 'feed');
check(s.calls.at(-1).cat === 'reconPhoto' && s.calls.at(-1).key !== film.key, 'another completed pass with the same target count gets a fresh event');
sr.P.recon.frames = 16; sr.P.recon.last = 8;
s.H.hud('RECON PASS COMPLETE: NOTHING ON THE FILM', 'feed');
check(s.calls.at(-1).cat === 'reconEmpty', 'empty film is distinct from photographed targets');
sr.P.recon.on = false; s.tick(); sr.home = {}; s.tick(); sr.home.final = true; sr.home.end = {num:6}; s.tick();
check(s.calls.at(-1).vars.runway === 'zero six' && s.cats('sr71').includes('camerasOff') && s.cats('sr71').includes('home'), 'camera shutdown and actual return/final phases use the selected runway');
sr.sim.onGround = true; sr.sim.chute = 'deployed'; s.tick();
check(s.cats('sr71').slice(-2).join(',') === 'touchdown,chute', 'touchdown and deployed drag chute come from separate observed states');
const completeSR = 'WESTGATE AFB: SR-71A IN HER SHELTER  -  SORTIE COMPLETE';
s.H.hud(completeSR, 'feed');
check(!s.cats('sr71').includes('complete'), 'a still active aircraft cannot be reported parked');
sr.out = false; s.H.hud(completeSR, 'feed'); const finished = s.calls.at(-1); s.H.hud(completeSR, 'feed');
check(s.calls.at(-1) === finished && finished.cat === 'complete', 'hand-in completion survives same-frame parking and is deduplicated');
sr.out = true; sr.sortie.airborne = false; sr.sim.onGround = true; sr.P.recon.on = false; s.tick();
sr.sim.onGround = false; sr.sortie.airborne = true; s.tick();
check(s.cats('sr71').filter(c => c === 'airborne').length === 2, 'same aircraft can fly and call another sortie');
sr.out = false; s.tick();
check(s.cats('sr71').filter(c => c === 'complete').length === 1, 'disappearance alone never claims successful recovery');
s.H.hud('SR-71 LOST  -  CRASHED', 'feed'); const loss = s.calls.at(-1); s.H.hud('SR-71 LOST  -  CRASHED', 'feed');
check(s.calls.at(-1) === loss && loss.cat === 'lost', 'duplicate SR-71 loss feeds produce one urgent call');

const c = fixture('c130'), herc = c.refs.c130C;
herc.S.eng[0].run = true; c.tick();
check(c.calls.length === 0, 'one running C-130 engine does not claim all four');
herc.S.eng.forEach(e => {e.run = true;}); c.tick();
herc.S.onGround = false; herc.sortie.airborne = true; c.tick();
herc.ap = {mode:'hold'}; c.tick();
check(c.cats('c130').join(',') === 'engines,airborne', 'C-130 readiness and take-off are observed; altitude hold is not a return');
herc.ap = {mode:'home'}; c.tick(); herc.ap.final = true; herc.ap.end = {num:24}; c.tick();
check(c.calls.at(-1).vars.runway === 'two four' && c.cats('c130').includes('home'), 'C-130 return and final use the selected runway');
herc.S.onGround = true; c.tick(); herc.out = false;
const completeC = 'WESTGATE AFB: C-130H PARKED IN THE HANGAR  -  SORTIE COMPLETE';
c.H.hud(completeC, 'feed'); c.H.hud(completeC, 'feed');
check(c.cats('c130').slice(-2).join(',') === 'touchdown,complete', 'C-130 recovery and hangar completion each speak once');
check(c.calls.find(e => e.cat === 'engines').who !== s.calls.find(e => e.cat === 'engines').who && c.calls.find(e => e.cat === 'engines').unit === 'c130', 'engineers and RSO retain distinct unit-scoped intercom identities');

const oldKeys = new Set(c.calls.map(e => e.key));
c.refs.c130C = aircraft('c130'); c.H.attach(c.refs); const atReplace = c.calls.length; c.tick();
check(c.calls.length === atReplace, 'replacement aircraft gets an observation baseline without false transitions');
c.refs.c130C.S.onGround = false; c.refs.c130C.sortie.airborne = true; c.tick();
check(!oldKeys.has(c.calls.at(-1).key), 'replacement using the same unit id has fresh dedup identity');
c.H.event('reset'); const atReset = c.calls.length; c.tick();
check(c.calls.length === atReset, 'new-game reset does not fabricate a take-off for an already airborne snapshot');
c.refs.c130C.S.onGround = true; c.tick();
check(c.calls.at(-1).cat === 'touchdown' && !oldKeys.has(c.calls.at(-1).key), 'real transitions resume after reset with fresh dedup keys');

const t = fixture('tomcat'); t.H.hud('AIRBORNE  -  GEAR UP', 'say'); t.H.hud('ALBATROSS: TOMCAT LAUNCHED', 'feed');
check(t.calls.some(e => e.text === 'Victory two zero one, airborne.') && t.calls.filter(e => e.vars?.cs).every(e => e.vars.cs === 'Victory two zero one'), 'player Tomcat and controller use the game-assigned Victory 201 callsign');
t.H.hud('VICTORY 102: FOX TWO', 'feed');
check(t.calls.at(-1).who === 'VICTORY 102', 'AI aircraft keeps its own modex identity');
const all = [...s.calls, ...c.calls].filter(e => ['sr71','c130'].includes(e.role));
check(all.every(e => PHRASES[e.role]?.[e.cat]?.length && PHRASES[e.role][e.cat].every(line => [...line.matchAll(/\{(\w+)\}/g)].every(m => e.vars?.[m[1]] !== undefined) && fill(line,e.vars).trim())), 'every unit event resolves an authored phrase with all variables supplied');
check(all.every(e => e.src === 'aircraft' && e.cd === 0 && (e.net === 'uhf' || e.net === 'ic')), 'new lines use the normal serialized voice pipeline with event-owned deduplication');
console.log(`${checks}/${checks} passed`);
