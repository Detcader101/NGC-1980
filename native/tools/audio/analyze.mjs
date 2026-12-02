#!/usr/bin/env node
// analyze.mjs: a sound's numbers and its picture, so that sound can be argued about without ears.
//
//   node native/tools/audio/analyze.mjs <file.wav> [--start s] [--dur s] [--name label] [--blade hz]
//                                       [--png out.png [--small]] [--jsonl results.jsonl]
//
// Prints, and appends to --jsonl as one JSON line:
//   peak / RMS (dBFS) and crest (peak over RMS, dB); the loudness (ITU-R BS.1770: integrated LUFS, gated, and the
//   loudest 400 ms); the level of each band (20-60, 60-250, 250-2k, 2k-8k, 8k+ Hz, dBFS) and its share of the power;
//   the decay (from the loudest 5 ms to 20 dB below it, for 50 ms: a report's or a blast's tail);
//   the modulation spectrum (the spectrum of the envelope, 1-60 Hz: where a rotor's chop lives) of the whole signal
//   and of its 400 Hz - 4 kHz band (the air), its largest peak and, with --blade f, the depth at f, 2f and 3f.
// The picture (--png): a spectrogram (log frequency 20 Hz - 20 kHz, dB; two resolutions joined at 300 Hz so that
// both the low thump and the chop's striations show), and under it the two modulation spectra (grey: whole; orange:
// the air band) from 0 to 60 Hz, blue ticks at the blade rate's harmonics when given.
import fs from 'node:fs';
import { readWav, levels, loudness, modulation, depthAt, decay20, power, Img, colour } from './dsp.mjs';

const args = process.argv.slice(2);
const opt = (k, d) => { const i = args.indexOf('--' + k); return i >= 0 ? args[i + 1] : d; };
const file = args[0];
if (!file || file.startsWith('--')) { console.error('usage: analyze.mjs <file.wav> [--start s] [--dur s] [--name n] [--blade hz] [--png p] [--jsonl j]'); process.exit(2); }
const wav = readWav(fs.readFileSync(file));
const fs_ = wav.rate, start = Math.round(+opt('start', 0) * fs_);
const dur = opt('dur') ? Math.round(+opt('dur') * fs_) : wav.ch[0].length - start;
const chs = wav.ch.map(c => c.subarray(start, Math.min(c.length, start + dur)));
const mono = new Float32Array(chs[0].length);
for (const c of chs) for (let i = 0; i < c.length; i++) mono[i] += c[i] / chs.length;
const name = opt('name', file.split('/').pop().replace(/\.wav$/, ''));
const blade = opt('blade') ? +opt('blade') : null;

const lv = levels(mono, fs_), ld = loudness(chs, fs_);
const modAll = modulation(mono, fs_, null), modAir = modulation(mono, fs_, [400, 4000]);
const r = {
  name, file, start: start / fs_, dur: mono.length / fs_, rate: fs_,
  peak: lv.peak, rms: lv.rms, crest: lv.crest, lufs: ld.lufs, momentaryMax: ld.momentaryMax,
  bands: lv.bands, share: lv.share, decay20: decay20(mono, fs_),
  mod: { all: { peakHz: modAll.peakHz, peak: modAll.peak }, air: { peakHz: modAir.peakHz, peak: modAir.peak } },
};
if (blade) r.mod.blade = { f: blade, all: [1, 2, 3].map(k => depthAt(modAll, k * blade)), air: [1, 2, 3].map(k => depthAt(modAir, k * blade)) };
const f1 = v => (Number.isFinite(v) ? v.toFixed(1) : String(v)), f2 = v => (Number.isFinite(v) ? v.toFixed(2) : String(v));
console.log(`${name}: ${f1(r.dur)} s  peak ${f1(r.peak)} dBFS  rms ${f1(r.rms)}  crest ${f1(r.crest)} dB  ${f1(r.lufs)} LUFS (max ${f1(r.momentaryMax)})  decay -20 dB ${f2(r.decay20)} s`);
console.log(`  bands dBFS ${r.bands.map(f1).join(' / ')}  share % ${r.share.map(v => (100 * v).toFixed(0)).join(' / ')}`);
console.log(`  modulation: whole ${f2(r.mod.all.peak)} at ${f1(r.mod.all.peakHz)} Hz, air ${f2(r.mod.air.peak)} at ${f1(r.mod.air.peakHz)} Hz`
  + (blade ? `; at ${blade} Hz x1/x2/x3: whole ${r.mod.blade.all.map(f2).join('/')}, air ${r.mod.blade.air.map(f2).join('/')}` : ''));
if (opt('jsonl')) fs.appendFileSync(opt('jsonl'), JSON.stringify(r) + '\n');

if (opt('png')) {
  const small = args.includes('--small'), W = small ? 560 : 900, SH = small ? 200 : 330, MH = small ? 90 : 150, L = 46, B = 18, img = new Img(L + W + 8, SH + MH + B * 2 + 12);
  const fmin = 20, fmax = Math.min(20000, fs_ / 2), yOf = f => Math.round(SH - SH * Math.log(f / fmin) / Math.log(fmax / fmin));
  const nLo = 8192, nHi = 1024, cols = W, hop = mono.length / cols;
  for (let x = 0; x < cols; x++) {
    const c = Math.round(x * hop + hop / 2);
    const pl = power(mono, c - nLo / 2, nLo), ph = power(mono, c - nHi / 2, nHi);
    for (let y = 0; y < SH; y++) {
      const f = fmin * Math.pow(fmax / fmin, (SH - y - 0.5) / SH);
      // a density in dB per Hz-ish: power per bin scaled to the bin's width, so the two resolutions agree
      const v = f < 300 ? pl[Math.round(f * nLo / fs_)] * nLo / fs_ : ph[Math.round(f * nHi / fs_)] * nHi / fs_;
      const dB = 10 * Math.log10(v + 1e-20);
      img.set(L + x, y, colour((dB + 120) / 90));
    }
  }
  for (const f of [50, 100, 200, 500, 1000, 2000, 5000, 10000]) {
    const y = yOf(f);
    for (let x = L - 4; x < L; x++) img.set(x, y, [200, 200, 200]);
    img.text(2, y - 4, f >= 1000 ? f / 1000 + 'k' : f, [200, 200, 200], 2);
  }
  const secs = mono.length / fs_, tick = secs > 30 ? 10 : secs > 8 ? 2 : secs > 3 ? 1 : 0.5;
  for (let t = 0; t <= secs + 1e-9; t += tick) {
    const x = L + Math.round(t / secs * (W - 1));
    for (let y = SH; y < SH + 4; y++) img.set(x, y, [200, 200, 200]);
    img.text(x - 4, SH + 6, +(t + start / fs_).toFixed(1) + 's', [200, 200, 200], 2);
  }
  // the modulation spectra, 0 - 60 Hz
  const top = SH + B + 8, plot = (mod, c) => {
    let mx = 0.05; for (const m of [modAll, modAir]) for (let i = 1; i * m.df <= 60; i++) mx = Math.max(mx, m.curve[i]);
    let px = null, py = null;
    for (let i = 1; i * mod.df <= 60; i++) {
      const x = L + Math.round(i * mod.df / 60 * (W - 1)), y = top + MH - 1 - Math.round(mod.curve[i] / mx * (MH - 4));
      if (px !== null) img.line(px, py, x, y, c);
      px = x; py = y;
    }
    return mx;
  };
  for (let x = L; x < L + W; x++) img.set(x, top + MH, [120, 120, 120]);
  for (let f = 0; f <= 60; f += 10) { const x = L + Math.round(f / 60 * (W - 1)); for (let y = top; y < top + MH; y += 3) img.set(x, y, [70, 70, 70]); img.text(x - 4, top + MH + 4, f + 'Hz', [200, 200, 200], 2); }
  if (blade) for (let k = 1; k * blade <= 60; k++) { const x = L + Math.round(k * blade / 60 * (W - 1)); for (let y = top; y < top + 10; y++) img.set(x, y, [90, 160, 255]); }
  const mx = plot(modAll, [170, 170, 170]);
  plot(modAir, [255, 150, 40]);
  img.text(2, top, 'm', [200, 200, 200], 2);
  img.text(2, top + 14, mx.toFixed(2), [200, 200, 200], 2);
  fs.writeFileSync(opt('png'), img.png());
}
