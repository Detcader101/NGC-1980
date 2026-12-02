#!/usr/bin/env node
// audio-ab.mjs - the native audio renderer against a browser's, on the same calls.
//
// ngc-audio records the game's WebAudio calls (a tape) and renders them to samples (ngc_audio::Renderer). This tool
// replays the same tape in headless Chrome's OfflineAudioContext (no sound device) and compares the two renderings.
//
//   cd native && cargo run -j 6 --release -p ngc-audio --example ab -- /tmp/ab        # writes <name>.replay.json + <name>.f32
//   CHROME_PATH=<chrome> node tools/audio-ab.mjs /tmp/ab [name-filter]
//
// The replay: an OfflineAudioContext(2, frames, sampleRate); the calls at time 0 are made before rendering, the
// calls at a later time t are made with the context suspended at t (suspend(t), then resume). The tapes' times are
// whole render quanta (128 frames), so a suspension lands exactly where the native renderer applies the calls.
// Per tape it prints the RMS of the browser's signal, the RMS of the difference (and the ratio in dB), and the worst
// sample difference with where it is, and the loudness envelopes compared (RMS per 1024 frames, in dB: a
// difference of phase alone leaves the envelope equal). The .f32 file is the native rendering: left channel then right, f32 LE.
// AB_DUMP=1 also writes the browser's rendering beside it (<name>.chrome.f32, the same layout).
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
function loadPuppeteer() {
  // this worktree's tools/node_modules, else the main checkout's (worktrees share one install)
  const roots = [HERE];
  try { roots.push(path.join(path.dirname(execFileSync('git', ['-C', HERE, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim()), 'tools')); } catch { /* not a git checkout */ }
  for (const r of roots) { try { return createRequire(path.join(r, 'x.js'))('puppeteer-core'); } catch { /* next */ } }
  throw new Error('puppeteer-core not found (npm install in tools/)');
}

// ---- the tape in a real OfflineAudioContext (runs in the page); returns the two channels as plain arrays
async function replayInPage(tape) {
  const sr = tape.sampleRate, c = new OfflineAudioContext(2, tape.frames, sr);
  const num = v => (v === null ? NaN : v);   // a null in a tape is a number JSON could not carry
  const nodes = [c.destination], buffers = [], waves = [];
  const param = (id, p) => nodes[id][p];
  const apply = ([, name, ...a]) => {
    switch (name) {
      case 'createBuffer': { const b = c.createBuffer(a[1], a[2], a[3]); tape.buffers[a[0]].data.forEach((d, ch) => b.getChannelData(ch).set(d)); buffers[a[0]] = b; return; }
      case 'createPeriodicWave': waves[a[0]] = a[3] === null ? c.createPeriodicWave(new Float32Array(a[1]), new Float32Array(a[2])) : c.createPeriodicWave(new Float32Array(a[1]), new Float32Array(a[2]), { disableNormalization: a[3] }); return;
      case 'set': {
        const [id, attr, v] = a, n = nodes[id];
        if (attr === 'buffer') n.buffer = v === null ? null : buffers[v];
        else if (attr === 'curve') n.curve = v === null ? null : new Float32Array(v);
        else if (attr === 'onended') { /* callbacks are not replayed */ }
        else n[attr] = typeof v === 'number' || v === null ? num(v) : v;
        return;
      }
      case 'value': param(a[0], a[1]).value = num(a[2]); return;
      case 'setValueAtTime': case 'linearRampToValueAtTime': case 'exponentialRampToValueAtTime': case 'setTargetAtTime': case 'cancelScheduledValues':
        param(a[0], a[1])[name](...a.slice(2).map(num)); return;
      case 'connect': nodes[a[0]].connect(a.length > 2 ? param(a[1], a[2]) : nodes[a[1]]); return;
      case 'disconnect': if (a.length === 1) nodes[a[0]].disconnect(); else nodes[a[0]].disconnect(a.length > 2 ? param(a[1], a[2]) : nodes[a[1]]); return;
      case 'start': case 'stop': nodes[a[0]][name](...a.slice(1).map(num)); return;
      case 'setPeriodicWave': nodes[a[0]].setPeriodicWave(waves[a[1]]); return;
      default:
        if (name.startsWith('create')) { const n = c[name](); if (nodes.length !== a[0]) throw new Error(`node ${a[0]} made as ${nodes.length}`); nodes.push(n); return; }
        throw new Error('audio-ab: unknown call ' + name);
    }
  };
  const byTime = new Map();
  for (const call of tape.calls) { const t = call[0]; if (!byTime.has(t)) byTime.set(t, []); byTime.get(t).push(call); }
  for (const [t, calls] of byTime) {
    if (t === 0) { calls.forEach(apply); continue; }
    if (Math.abs(t * sr / 128 - Math.round(t * sr / 128)) > 1e-6) throw new Error(`calls at ${t} s are not on a render quantum`);
    c.suspend(t).then(() => { calls.forEach(apply); c.resume(); });
  }
  const rb = await c.startRendering();
  return [Array.from(rb.getChannelData(0)), Array.from(rb.getChannelData(1))];
}

const [dir, filter = ''] = process.argv.slice(2);
if (!dir) { console.error('usage: audio-ab.mjs <dir written by the ab example> [name-filter]'); process.exit(2); }
const names = fs.readdirSync(dir).filter(f => f.endsWith('.replay.json')).map(f => f.slice(0, -'.replay.json'.length)).filter(n => n.includes(filter)).sort();
const exe = [process.env.CHROME_PATH, 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe'].filter(Boolean).find(p => fs.existsSync(p));
if (!exe) { console.error('no Chrome found: set CHROME_PATH'); process.exit(2); }
const puppeteer = loadPuppeteer();
const browser = await puppeteer.launch({ executablePath: exe, headless: 'new', args: ['--no-first-run', '--no-default-browser-check'] });
const rows = [];
try {
  const page = await browser.newPage();
  await page.setContent('<!doctype html><title>audio a/b</title>');
  console.log(`browser: ${await browser.version()}`);
  for (const name of names) {
    const tape = JSON.parse(fs.readFileSync(path.join(dir, name + '.replay.json'), 'utf8'));
    const chrome = await page.evaluate(replayInPage, tape);
    const raw = fs.readFileSync(path.join(dir, name + '.f32')), n = tape.frames;
    if (process.env.AB_DUMP) fs.writeFileSync(path.join(dir, name + '.chrome.f32'), Buffer.concat(chrome.map(d => Buffer.from(new Float32Array(d).buffer))));
    const native = [0, 1].map(ch => new Float32Array(raw.buffer.slice(raw.byteOffset + ch * n * 4, raw.byteOffset + (ch + 1) * n * 4)));
    let sig = 0, diff = 0, worst = 0, at = 0, wch = 0;
    for (let ch = 0; ch < 2; ch++) for (let i = 0; i < n; i++) {
      const a = native[ch][i], b = chrome[ch][i], d = Math.abs(a - b);
      sig += b * b; diff += d * d;
      if (d > worst) { worst = d; at = i; wch = ch; }
    }
    const rs = Math.sqrt(sig / (2 * n)), rd = Math.sqrt(diff / (2 * n));
    // the loudness envelope: RMS per 1024-frame block (both channels), compared in dB where the browser's is above -80 dBFS
    let envMax = 0, envSum = 0, envN = 0;
    for (let k = 0; (k + 1) * 1024 <= n; k++) {
      let ea = 0, eb = 0;
      for (let ch = 0; ch < 2; ch++) for (let i = k * 1024; i < (k + 1) * 1024; i++) { ea += native[ch][i] ** 2; eb += chrome[ch][i] ** 2; }
      if (eb / 2048 < 1e-8) continue;
      const d = Math.abs(10 * Math.log10(Math.max(ea, 1e-30) / eb)); envMax = Math.max(envMax, d); envSum += d; envN++;
    }
    const row = { name, frames: n, rmsSignal: rs, rmsDiff: rd, dB: rd > 0 ? 20 * Math.log10(rd / Math.max(rs, 1e-30)) : -Infinity, worst, at, ch: wch, envMeanDb: envN ? envSum / envN : 0, envMaxDb: envMax };
    rows.push(row);
    console.log(`${name.padEnd(22)} ${String(n).padStart(7)} frames  signal RMS ${rs.toExponential(3)}  difference RMS ${rd.toExponential(3)} (${row.dB.toFixed(1)} dB)  worst ${worst.toExponential(3)} at frame ${at} ch ${wch} (native ${native[wch][at].toFixed(6)}, chrome ${chrome[wch][at].toFixed(6)})  envelope mean ${row.envMeanDb.toFixed(3)} dB, max ${row.envMaxDb.toFixed(3)} dB`);
  }
} finally { await browser.close(); }
if (process.env.AB_JSON) fs.writeFileSync(process.env.AB_JSON, JSON.stringify(rows, null, 1));
