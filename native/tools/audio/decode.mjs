#!/usr/bin/env node
// decode.mjs: a recording (Ogg, WebM, MP3, FLAC, WAV: whatever the browser decodes; a video's sound track) to a
// 48 kHz float WAV, by headless Chrome's decodeAudioData (no ffmpeg on this machine). The file is served to the page
// from a local server and the samples come back the same way; nothing of the file is run.
//
//   CHROME_PATH=<chrome> node native/tools/audio/decode.mjs <in> <out.wav> [rate]
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { writeWav } from './dsp.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
function loadPuppeteer() {
  const roots = [path.join(HERE, '..', '..', '..', 'tools')];
  try { roots.push(path.join(path.dirname(execFileSync('git', ['-C', HERE, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim()), 'tools')); } catch { /* not a git checkout */ }
  for (const r of roots) { try { return createRequire(path.join(r, 'x.js'))('puppeteer-core'); } catch { /* next */ } }
  throw new Error('puppeteer-core not found (npm install in tools/)');
}
const [inp, out, rateArg] = process.argv.slice(2);
if (!inp || !out) { console.error('usage: decode.mjs <in> <out.wav> [rate]'); process.exit(2); }
const rate = +(rateArg || 48000);
const data = fs.readFileSync(inp);
let result = null;
const server = http.createServer((req, res) => {
  if (req.method === 'GET' && req.url === '/') { res.writeHead(200, { 'content-type': 'text/html' }); res.end('<!doctype html><title>decode</title>'); return; }
  if (req.method === 'GET' && req.url === '/in') { res.writeHead(200, { 'content-type': 'application/octet-stream' }); res.end(data); return; }
  if (req.method === 'POST' && req.url.startsWith('/out')) {
    const parts = [];
    req.on('data', d => parts.push(d)).on('end', () => { result = Buffer.concat(parts); res.end('ok'); });
    return;
  }
  res.writeHead(404); res.end();
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const port = server.address().port;
const puppeteer = loadPuppeteer();
const exe = [process.env.CHROME_PATH].filter(Boolean).find(p => fs.existsSync(p));
if (!exe) { console.error('no Chrome found: set CHROME_PATH'); process.exit(2); }
const browser = await puppeteer.launch({ executablePath: exe, headless: 'new', args: ['--no-first-run', '--no-default-browser-check'] });
try {
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${port}/`);
  const info = await page.evaluate(async rate => {
    const buf = await (await fetch('/in')).arrayBuffer();
    const c = new OfflineAudioContext(1, 1, rate);
    const a = await c.decodeAudioData(buf);
    const n = a.length, ch = a.numberOfChannels, all = new Float32Array(n * ch);
    for (let k = 0; k < ch; k++) all.set(a.getChannelData(k), k * n);
    await fetch('/out', { method: 'POST', body: all });
    return { n, ch, rate: a.sampleRate };
  }, rate);
  const f = new Float32Array(result.buffer, result.byteOffset, result.length / 4);
  const chs = Array.from({ length: info.ch }, (_, k) => f.subarray(k * info.n, (k + 1) * info.n));
  fs.writeFileSync(out, writeWav(info.rate, chs));
  console.log(`${path.basename(inp)} -> ${out}: ${(info.n / info.rate).toFixed(2)} s, ${info.ch} channels, ${info.rate} Hz`);
} finally {
  await browser.close();
  server.close();
}
