// Golden traces for the native Rust port (ngc/native): shared helpers for every exporter under tools/golden/.
//
// An exporter runs the JS game code under Node (no browser), records inputs and outputs, and writes
//   native/golden/<domain>/<module>.<set>.json   (.json.gz once the JSON passes 1 MB)
// in the shape { schema, module, js_commit, seed, cases: [ { name, input, output, steps? } ] }.
// The Rust tests replay those files (crate ngc-golden). Rules the helpers enforce:
//   - deterministic: no clock, no unseeded dice, stable key order; two runs give byte-identical files
//   - every number finite: a NaN or Infinity is a failed export. Where the JS really does produce NaN and the port has
//     to reproduce it, the exporter says so field by field with nanAsNull(): null in the file means NaN, on purpose
//   - js_commit names the last commit that touched game/js, so a golden only changes when the oracle does
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { register } from 'node:module';
import { fileURLToPath, pathToFileURL } from 'node:url';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
export const GOLDEN_DIR = path.join(ROOT, 'native', 'golden');
export const SCHEMA = 1;
const GZIP_OVER = 1 << 20;

/** Import a game module by its path under game/js (for example 'world/terrain.js'). */
export const game = rel => import(pathToFileURL(path.join(ROOT, 'game', 'js', rel)).href);

let threeReady = false;
/** Make the bare specifier 'three' resolve to the vendored build, as the node benches do. Call before importing game code that uses three. */
export function useThree() {
  if (threeReady) return;
  const url = pathToFileURL(path.join(ROOT, 'game', 'vendor', 'three.module.min.js')).href;
  register('data:text/javascript,' + encodeURIComponent(
    `export async function resolve(s,c,n){return s==='three'?{url:${JSON.stringify(url)},shortCircuit:true}:n(s,c);}`));
  threeReady = true;
}

/** mulberry32 exactly as game/js/units/infantry/medical.js seeds it (state = seed >>> 0). Rust: ngc_core::rng::Mulberry32::new. */
export function mulberry32(seed) {
  let a = seed >>> 0;
  return () => { a |= 0; a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
}

/** A seeded sampler for choosing test inputs. */
export function sampler(seed) {
  const r = mulberry32(seed);
  r.range = (lo, hi) => lo + r() * (hi - lo);
  r.int = (lo, hi) => lo + Math.floor(r() * (hi - lo + 1));
  r.pick = a => a[Math.floor(r() * a.length)];
  return r;
}

/** Replace Math.random with mulberry32(seed) while the game code under test runs. Returns { restore, calls }. */
export function seedRandom(seed) {
  const native = Math.random, g = mulberry32(seed), R = { seed, calls: 0, restore: () => { Math.random = native; } };
  Math.random = () => { R.calls++; return g(); };
  return R;
}

/** The last commit that touched game/js: the version of the oracle these goldens describe. */
export function jsCommit() {
  return execFileSync('git', ['-C', ROOT, 'log', '-1', '--format=%H', '--', 'game/js'], { encoding: 'utf8' }).trim();
}

export const sha256 = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
/** The bytes of a typed array, little-endian (every machine this runs on is little-endian; asserted here). */
export function leBytes(typed) {
  if (new Uint8Array(new Uint16Array([1]).buffer)[0] !== 1) throw new Error('big-endian host: golden byte hashes assume little-endian');
  return new Uint8Array(typed.buffer, typed.byteOffset, typed.byteLength);
}

/** Mark the NaNs of an array as intended: they are written as null (the Rust reader reads null as NaN and demands NaN back). */
export const nanAsNull = a => Array.from(a, v => Number.isNaN(v) ? null : v);

function plain(v, where) {
  if (typeof v === 'number') { if (!Number.isFinite(v)) throw new Error(`non-finite number at ${where}: ${v}`); return v; }
  if (v === null || typeof v === 'string' || typeof v === 'boolean') return v;
  if (ArrayBuffer.isView(v)) return Array.from(v, (x, i) => plain(x, `${where}[${i}]`));
  if (Array.isArray(v)) return v.map((x, i) => plain(x, `${where}[${i}]`));
  if (typeof v === 'object') { const o = {}; for (const k of Object.keys(v)) { if (v[k] !== undefined && typeof v[k] !== 'function') o[k] = plain(v[k], `${where}.${k}`); } return o; }
  throw new Error(`cannot export a ${typeof v} at ${where}`);
}

/**
 * Write one golden file. `file` is relative to native/golden, without .gz (for example 'world/terrain.zone.json').
 * `doc` = { module, seed, cases, ...anything else that belongs in the header }. Returns { file, bytes, cases, sha }.
 */
export function writeGolden(file, doc) {
  if (!file.endsWith('.json')) throw new Error(`golden file must end in .json: ${file}`);
  if (!doc.module || !Array.isArray(doc.cases)) throw new Error(`${file}: a golden needs module and cases`);
  const { module, seed = 0, cases, ...rest } = doc;
  const head = plain({ schema: SCHEMA, module, js_commit: jsCommit(), seed, ...rest }, file);
  // one case per line: stable, and a diff shows which case moved
  const lines = cases.map((c, i) => { if (!c.name) throw new Error(`${file}: case ${i} has no name`); return JSON.stringify(plain(c, `${file}#${c.name}`)); });
  const json = JSON.stringify(head).slice(0, -1) + ',"cases":[\n' + lines.join(',\n') + '\n]}\n';
  const out = path.join(GOLDEN_DIR, file);
  fs.mkdirSync(path.dirname(out), { recursive: true });
  const raw = Buffer.from(json, 'utf8');
  const gz = raw.length > GZIP_OVER;
  // The JS moved on but this golden's content did not: keep the file as it is, with the js_commit it was first
  // exported at (still true: this run just reproduced it). A golden changes only when what the JS computes changes.
  const kept = gz ? out + '.gz' : out;
  if (fs.existsSync(kept) && !fs.existsSync(gz ? out : out + '.gz')) {
    const oldBody = fs.readFileSync(kept), old = (gz ? zlib.gunzipSync(oldBody) : oldBody).toString('utf8');
    const commit = /"js_commit":"[0-9a-f]{40}"/;
    if (old.replace(commit, '') === json.replace(commit, '')) return { file: path.relative(ROOT, kept), bytes: oldBody.length, cases: cases.length, sha: sha256(oldBody) };
  }
  for (const stale of [out, out + '.gz']) fs.rmSync(stale, { force: true });
  const body = gz ? zlib.gzipSync(raw, { level: 9 }) : raw;
  fs.writeFileSync(gz ? out + '.gz' : out, body);
  return { file: path.relative(ROOT, gz ? out + '.gz' : out), bytes: body.length, cases: cases.length, sha: sha256(body) };
}

/** Standard exporter ending: print what was written (one line per file) so tools/golden/all.mjs can compare two runs. */
export function report(results) {
  for (const r of [].concat(results)) console.log(`golden ${r.file} cases=${r.cases} bytes=${r.bytes} sha256=${r.sha}`);
}
