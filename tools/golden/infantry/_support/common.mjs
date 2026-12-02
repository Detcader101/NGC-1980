import {sourcesFor} from './provenance.mjs';
// Shared Node-only oracle support. Lives in the assigned infantry tools domain.
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {execFileSync} from 'node:child_process';
import {gunzipSync} from 'node:zlib';
import assert from 'node:assert/strict';
export const root = fileURLToPath(new URL('../../../../', import.meta.url));
const canonical=new URL('../../lib.mjs',import.meta.url);
const shared=await import(fs.existsSync(canonical)?canonical.href:new URL('./shared-lib.mjs',import.meta.url).href);
export const nanAsNull=shared.nanAsNull;
export const SEED = 19801110;
export function mulberry32(seed = SEED) {
  let a = seed >>> 0;
  const rng = () => { a = (a + 0x6D2B79F5) >>> 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
  rng.state = () => a;
  rng.load = n => { a = n >>> 0; };
  return rng;
}
// Method properties and undefined object members have no serialized state. All
// numeric leaves are checked BEFORE JSON.stringify can silently turn them null.
export function plain(v, skip = [], location = '$', seen = new Set()) {
  if (typeof v === 'number') { assert(Number.isFinite(v), `non-finite number at ${location}`); return v; }
  if (v === null || typeof v !== 'object') { assert(!['bigint','symbol','function'].includes(typeof v), `unsupported value at ${location}`); return v; }
  assert(!seen.has(v), `cycle at ${location}`); seen.add(v);
  let out;
  if (Array.isArray(v) || ArrayBuffer.isView(v)) out = Array.from(v, (x,i) => plain(x, [], `${location}[${i}]`, seen));
  else if (v instanceof Map) out = plain([...v], [], location, seen);
  else if (v instanceof Set) out = plain([...v], [], location, seen);
  else {
    out = {};
    for (const k of Object.keys(v)) if (!skip.includes(k) && typeof v[k] !== 'function' && v[k] !== undefined) out[k] = plain(v[k], [], `${location}.${k}`, seen);
  }
  seen.delete(v); return out;
}
export const clone = v => structuredClone(v);
export function assertParity(actual,expected,location='$') {
  if(typeof expected==='number'){
    assert(typeof actual==='number'&&Number.isFinite(actual),`non-numeric replay at ${location}`);
    assert(Math.abs(actual-expected)<=Math.max(1e-12,1e-9*Math.max(Math.abs(actual),Math.abs(expected))),`numeric parity at ${location}: ${actual} != ${expected}`);return;
  }
  if(expected===null||typeof expected!=='object'){assert.equal(actual,expected,location);return;}
  assert(actual&&typeof actual==='object',`missing object at ${location}`);
  assert.equal(Array.isArray(actual),Array.isArray(expected),`array shape at ${location}`);
  assert.deepEqual(Object.keys(actual),Object.keys(expected),`keys at ${location}`);
  for(const key of Object.keys(expected))assertParity(actual[key],expected[key],location+'.'+key);
}
export function assignState(target, state) {
  for (const [k,v] of Object.entries(state)) if (!Object.getOwnPropertyDescriptor(target,k)?.get) target[k] = clone(v);
  return target;
}
export const pure = (name, fn, args, value) => ({name, input:{fn,args:plain(args)}, output:plain(value === undefined ? null : value)});
// Each step is also run on a freshly restored object. Exact JS equality here
// catches missing state, RNG cursors, parent links and accidental aliasing.
export function trace(name, init, commands, adapter) {
  const model = adapter.create(init), steps = [];
  for (const command of commands) {
    const state = plain(adapter.read(model));
    adapter.step(model, clone(command));
    const next = plain(adapter.read(model));
    const restored = adapter.restore(clone(state), init);
    assert.deepEqual(plain(adapter.read(restored)), state, `${name}: restore before step`);
    adapter.step(restored, clone(command));
    assert.deepEqual(plain(adapter.read(restored)), next, `${name}: isolated one-step replay`);
    const roundtrip=adapter.restore(JSON.parse(JSON.stringify(state)),init);
    assertParity(plain(adapter.read(roundtrip)),state,`${name}: JSON restore`);
    adapter.step(roundtrip,JSON.parse(JSON.stringify(command)));
    assertParity(plain(adapter.read(roundtrip)),next,`${name}: JSON one-step replay`);
    steps.push({state, input:plain(command), next});
  }
  return {name, input:plain(init), output:plain(adapter.read(model)), steps};
}
export async function exportGolden(module, build, set = 'reference') {
  const previous = Math.random, rng = mulberry32(); Math.random = rng;
  let cases;
  try { cases = plain(await build(rng)); } finally { Math.random = previous; }
  assert(cases.length > 0, `${module}: no cases`);
  const dir = path.join(root, 'native/golden', path.dirname(module));
  const stem = path.join(dir, `${path.basename(module)}.${set}.json`);
  const check = process.argv.includes('--check');
  let existing,existingFile;
  if (check) {
    const file = fs.existsSync(stem) ? stem : stem+'.gz';
    existingFile=file;existing=fs.readFileSync(file);
    const raw=file.endsWith('.gz')?gunzipSync(existing):existing,commit=JSON.parse(raw).js_commit;
    execFileSync('git',['diff','--exit-code',commit,'--',...sourcesFor(module)],{cwd:root,stdio:'pipe'});
  }
  try {
    const result=shared.writeGolden(`${module}.${set}.json`,{module,seed:SEED,cases});
    if(check)assert.deepEqual(fs.readFileSync(path.join(root,result.file)),existing,`${module}: committed golden differs`);
    shared.report(result);
  } finally {
    if(check){fs.rmSync(stem,{force:true});fs.rmSync(stem+'.gz',{force:true});fs.writeFileSync(existingFile,existing);}
  }
}
