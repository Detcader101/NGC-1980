// The harness of tools/golden/air/hueygame.mjs: main.js's helicopter layer run as main.js has it, its own source text
// cut out between anchor lines (main.js is the browser's entry and cannot be loaded under Node), against the real
// hueyfm.js / heli.js / damage.js / cm.js (createDispenser) / hueysight.js and a recording stub world for every other
// free variable the cut functions reach. Every anchor throws if its text moved; the segments' line ranges and hashes
// go into the golden.
//
// What is cut (main.js at the js_commit of the golden):
//   S1 doSwitch, toggleEngine                     'function doSwitch(id) {'            .. '// enemy fire / rams: break a part'
//   S2 hurtHeli                                   'function hurtHeli(amount, why, part) {' .. 'function callLogistics() {'
//   S3 killPlayerZ, serviceAt, service, _rk, COMPASS, bearing, advise
//                                                 'function killPlayerZ(why) {'        .. "// ---...--- the Huey's moving parts"
//   S4 _hl, heliLook, _hp, heliPanel, hueyLine, hueyHint, hueySound, HUEY_CM_KEYS, cmH, _cmQ, cmPose, _parkCtl, updateHeli
//                                                 "// ---...--- the Huey's moving parts" .. '// ===...=== FOUNDATION: the crafts'
//      with the rotor-wash block ('  // rotor downwash: dust (or spray' .. '  if (!piloted) return;', ported in ngc-fx)
//      replaced by one call to the world, `__wash(P, dt)`
//   S5 yawOfQ, _yawF                              'const yawOfQ = q =>'                .. '// --- the UH-1H: its flying'
//   S6 the heli craft (heliC)                     'const heliC = crafts.register({'    .. '// COMMANDER: what both jets get'
//   S7 refuelAtBase                               'function refuelAtBase() {'          .. '// ===...=== THRUST'
//   S8 pickSwitch                                 'function pickSwitch(ray = null) {'  .. 'const _ndc0'
//   S9 operateSwitch                              'function operateSwitch(id, alternate = false) {' .. "addEventListener('mousedown'"
//   S10 resetZarch                                'function resetZarch(fromPad, spot = null) {' .. '// Emergency landing: set down'
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { ROOT } from '../../lib.mjs';

const SRC = fs.readFileSync(path.join(ROOT, 'game', 'js', 'main.js'), 'utf8');
const lineOf = i => SRC.slice(0, i).split('\n').length;
function cut(name, a, b) {
  const n = SRC.split(a).length - 1;
  if (n !== 1) throw new Error(`main.js: the anchor of ${name} (${JSON.stringify(a)}) is found ${n} times`);
  const i = SRC.indexOf(a), j = SRC.indexOf(b, i + a.length);
  if (j < 0) throw new Error(`main.js: the end anchor of ${name} (${JSON.stringify(b)}) moved`);
  const text = SRC.slice(i, j);
  return { name, text, lines: [lineOf(i), lineOf(j) - (SRC[j] === '\n' ? 0 : 1)], sha: crypto.createHash('sha256').update(text).digest('hex').slice(0, 16) };
}
const MOVING = "// ---------------------------------------------------------------- the Huey's moving parts, panel and sound (heli.js)\n";
export const SEGMENTS = [
  cut('S1 doSwitch, toggleEngine', 'function doSwitch(id) {\n', '// enemy fire / rams: break a part instead of killing outright\n'),
  cut('S2 hurtHeli', 'function hurtHeli(amount, why, part) {\n', 'function callLogistics() {\n'),
  cut('S3 killPlayerZ .. advise', 'function killPlayerZ(why) {\n', MOVING),
  cut('S4 heliLook .. updateHeli', MOVING, '\n// ================================================================ FOUNDATION: the crafts\n'),
  cut('S5 yawOfQ', 'const yawOfQ = q =>', '// --- the UH-1H: its flying, HUD and cameras stay in main.js'),
  cut('S6 heliC', 'const heliC = crafts.register({\n', '// COMMANDER: what both jets get for the wingman'),
  cut('S7 refuelAtBase', 'function refuelAtBase() {\n', '\n// ================================================================ THRUST\n'),
  cut('S8 pickSwitch', 'function pickSwitch(ray = null) {\n', 'const _ndc0'),
  cut('S9 operateSwitch', 'function operateSwitch(id, alternate = false) {\n', "addEventListener('mousedown'"),
  cut('S10 resetZarch', 'function resetZarch(fromPad, spot = null) {', '// Emergency landing: set down safely anywhere'),
];
// the rotor-wash block inside S4, handed to the world (ngc_fx::rotor_wash in the native build)
const WASH_A = '  // rotor downwash: dust (or spray over water) blown out radially under the disc\n', WASH_B = '\n  if (!piloted) return;';
{
  const s4 = SEGMENTS[3], i = s4.text.indexOf(WASH_A), j = s4.text.indexOf(WASH_B, i);
  if (i < 0 || j < 0 || s4.text.split(WASH_A).length !== 2) throw new Error('main.js: the rotor-wash anchors moved');
  s4.wash = [lineOf(SRC.indexOf(WASH_A)), lineOf(SRC.indexOf(WASH_B, SRC.indexOf(WASH_A)))];
  s4.text = s4.text.slice(0, i) + '  __wash(P, dt);' + s4.text.slice(j);
}

// the free variables the cut code reaches: the parameters of the function it is compiled into
export const FREE = ['H', 'HI', 'SY', 'D', 'G', 'Z', 'T', 'kd', 'CTL', 'drop', 'helm', 'heliAI', 'heliAIenv', 'airlift', 'war', 'groundY', 'waterAt', 'fx', 'rnd', 'lerp',
  'sfx', 'say', 'sayMsg', 'feed', 'voices', 'holeOf', 'enterCave', 'autoNext', 'onUnitLost', 'cancelRescue', 'updateRescue', 'callLogistics', 'addScore', '_aimR',
  'fuelBurnPct', 'HELI', 'PARTS', 'PADS', 'ISLANDS', 'KIND_NAME', 'RES_MAX', 'ROCKETS_MAX', 'BOMBS_MAX', 'cockpit', 'document', 'zCam', 'crafts', 'THREE',
  'createDispenser', 'setMapSize', 'heliHome', 'head', 'JP', 'tomcatC', 'armCk', 'switchRay', 'canvas', 'mouseNdc', '_ndc0', 'spawnSpot', 'params', 'shipMesh',
  'shipShadow', 'performance', 'RWR', '__wash', '__W'];
/** Compile the segments into one function of the free variables; it returns the functions and the main.js `let`s. */
export function compile() {
  const body = `let cockpitCam = __W.cockpitCam, chaseCam = __W.chaseCam, bigMap = __W.bigMap;\n${SEGMENTS.map(s => s.text).join('\n')}\n` +
    'return { updateHeli, doSwitch, toggleEngine, hurtHeli, killPlayerZ, serviceAt, service, advise, bearing, heliLook, heliPanel, hueyLine, hueyHint, hueySound, refuelAtBase, operateSwitch, pickSwitch, resetZarch, heliC, cmH, ' +
    'get cockpitCam() { return cockpitCam; }, set cockpitCam(v) { cockpitCam = v; }, get chaseCam() { return chaseCam; }, set chaseCam(v) { chaseCam = v; }, get bigMap() { return bigMap; }, set bigMap(v) { bigMap = v; } };';
  return new Function(...FREE, body);
}
