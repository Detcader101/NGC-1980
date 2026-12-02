// dsp.mjs: the numbers analyze.mjs reports, and the pictures it draws (no dependencies: node's zlib for the PNG).
import zlib from 'node:zlib';

// ---------------------------------------------------------------- WAV
/** Reads a RIFF WAVE (PCM 16 / 24 / 32-bit integer or 32-bit float, any rate and channel count). */
export function readWav(buf) {
  if (buf.toString('ascii', 0, 4) !== 'RIFF' || buf.toString('ascii', 8, 12) !== 'WAVE') throw new Error('not a WAV file');
  let p = 12, fmt = null, data = null;
  while (p + 8 <= buf.length) {
    const id = buf.toString('ascii', p, p + 4), len = buf.readUInt32LE(p + 4);
    if (id === 'fmt ') fmt = { tag: buf.readUInt16LE(p + 8), ch: buf.readUInt16LE(p + 10), rate: buf.readUInt32LE(p + 12), bits: buf.readUInt16LE(p + 22) };
    if (id === 'data') data = buf.subarray(p + 8, Math.min(buf.length, p + 8 + len));
    p += 8 + len + (len & 1);
  }
  if (!fmt || !data) throw new Error('WAV without fmt or data');
  const tag = fmt.tag === 0xfffe ? (fmt.bits === 32 && data.length ? 3 : 1) : fmt.tag;
  const bps = fmt.bits / 8, n = Math.floor(data.length / (bps * fmt.ch));
  const ch = Array.from({ length: fmt.ch }, () => new Float32Array(n));
  for (let i = 0; i < n; i++) for (let c = 0; c < fmt.ch; c++) {
    const o = (i * fmt.ch + c) * bps;
    let v;
    if (tag === 3) v = data.readFloatLE(o);
    else if (fmt.bits === 16) v = data.readInt16LE(o) / 32768;
    else if (fmt.bits === 24) v = data.readIntLE(o, 3) / 8388608;
    else v = data.readInt32LE(o) / 2147483648;
    ch[c][i] = v;
  }
  return { rate: fmt.rate, ch };
}

/** Writes 32-bit float WAV. */
export function writeWav(rate, ch) {
  const n = ch[0].length, nc = ch.length, b = Buffer.alloc(44 + n * nc * 4);
  b.write('RIFF', 0); b.writeUInt32LE(36 + n * nc * 4, 4); b.write('WAVEfmt ', 8); b.writeUInt32LE(16, 16);
  b.writeUInt16LE(3, 20); b.writeUInt16LE(nc, 22); b.writeUInt32LE(rate, 24); b.writeUInt32LE(rate * nc * 4, 28);
  b.writeUInt16LE(nc * 4, 32); b.writeUInt16LE(32, 34); b.write('data', 36); b.writeUInt32LE(n * nc * 4, 40);
  for (let i = 0; i < n; i++) for (let c = 0; c < nc; c++) b.writeFloatLE(ch[c][i], 44 + (i * nc + c) * 4);
  return b;
}

// ---------------------------------------------------------------- FFT (radix 2, in place)
export function fft(re, im) {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) { [re[i], re[j]] = [re[j], re[i]]; [im[i], im[j]] = [im[j], im[i]]; }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const a = -2 * Math.PI / len, wr = Math.cos(a), wi = Math.sin(a);
    for (let i = 0; i < n; i += len) {
      let cr = 1, ci = 0;
      for (let k = 0; k < len / 2; k++) {
        const ur = re[i + k], ui = im[i + k], j = i + k + len / 2;
        const vr = re[j] * cr - im[j] * ci, vi = re[j] * ci + im[j] * cr;
        re[i + k] = ur + vr; im[i + k] = ui + vi; re[j] = ur - vr; im[j] = ui - vi;
        const t = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = t;
      }
    }
  }
}
const hannCache = new Map();
export function hann(n) {
  if (!hannCache.has(n)) { const w = new Float64Array(n); for (let i = 0; i < n; i++) w[i] = 0.5 - 0.5 * Math.cos(2 * Math.PI * i / n); hannCache.set(n, w); }
  return hannCache.get(n);
}
/** Power spectrum of x[at .. at + n) (Hann), one-sided, scaled so that its sum is the mean square. */
export function power(x, at, n) {
  const w = hann(n), re = new Float64Array(n), im = new Float64Array(n);
  let sw = 0;
  for (let i = 0; i < n; i++) { const k = at + i; re[i] = (k >= 0 && k < x.length ? x[k] : 0) * w[i]; sw += w[i] * w[i]; }
  fft(re, im);
  const p = new Float64Array(n / 2 + 1);
  for (let k = 0; k <= n / 2; k++) p[k] = (re[k] * re[k] + im[k] * im[k]) / (n * sw) * (k === 0 || k === n / 2 ? 1 : 2);
  return p;
}

// ---------------------------------------------------------------- filters (RBJ cookbook biquads, in double)
export function biquad(type, f0, q, fs, gainDb = 0) {
  const w0 = 2 * Math.PI * f0 / fs, cs = Math.cos(w0), al = Math.sin(w0) / (2 * q), A = Math.pow(10, gainDb / 40);
  let b, a;
  if (type === 'lowpass') { b = [(1 - cs) / 2, 1 - cs, (1 - cs) / 2]; a = [1 + al, -2 * cs, 1 - al]; }
  else if (type === 'highpass') { b = [(1 + cs) / 2, -(1 + cs), (1 + cs) / 2]; a = [1 + al, -2 * cs, 1 - al]; }
  else if (type === 'highshelf') {
    const s = 2 * Math.sqrt(A) * al;
    b = [A * ((A + 1) + (A - 1) * cs + s), -2 * A * ((A - 1) + (A + 1) * cs), A * ((A + 1) + (A - 1) * cs - s)];
    a = [(A + 1) - (A - 1) * cs + s, 2 * ((A - 1) - (A + 1) * cs), (A + 1) - (A - 1) * cs - s];
  } else throw new Error(type);
  return { b: b.map(v => v / a[0]), a: [1, a[1] / a[0], a[2] / a[0]] };
}
export function filt(x, f) {
  const y = new Float64Array(x.length);
  let x1 = 0, x2 = 0, y1 = 0, y2 = 0;
  const [b0, b1, b2] = f.b, [, a1, a2] = f.a;
  for (let i = 0; i < x.length; i++) {
    const v = b0 * x[i] + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
    x2 = x1; x1 = x[i]; y2 = y1; y1 = v; y[i] = v;
  }
  return y;
}

// ---------------------------------------------------------------- the numbers
export const BANDS = [[20, 60], [60, 250], [250, 2000], [2000, 8000], [8000, 24000]];
const db = v => (v > 0 ? 10 * Math.log10(v) : -Infinity);

/** Levels: peak and RMS (dBFS), crest (dB), each band's level (dBFS, from a Welch spectrum) and share of the power. */
export function levels(x, fs) {
  let pk = 0, ms = 0;
  for (const v of x) { pk = Math.max(pk, Math.abs(v)); ms += v * v; }
  ms /= x.length;
  const n = 16384, hop = n / 2, acc = new Float64Array(n / 2 + 1);
  let k = 0;
  for (let at = 0; at + n <= Math.max(x.length, n); at += hop, k++) { const p = power(x, at, n); for (let i = 0; i < p.length; i++) acc[i] += p[i]; }
  const bands = BANDS.map(([lo, hi]) => {
    let s = 0;
    for (let i = 0; i < acc.length; i++) { const f = i * fs / n; if (f >= lo && f < hi) s += acc[i] / k; }
    return s;
  });
  const tot = bands.reduce((a, b) => a + b, 0) || 1;
  return {
    peak: 20 * Math.log10(pk || 1e-12), rms: db(ms), crest: 20 * Math.log10(pk || 1e-12) - db(ms),
    bands: bands.map(db), share: bands.map(b => b / tot), spectrum: { acc: acc.map(v => v / k), n },
  };
}

/** ITU-R BS.1770 loudness: integrated (gated, LUFS) and the loudest momentary (400 ms) value. Channels summed. */
export function loudness(chs, fs) {
  const s1 = biquad('highshelf', 1681.974450955533, 0.7071752369554196, fs, 3.999843853973347);
  const s2 = biquad('highpass', 38.13547087602444, 0.5003270373238773, fs);
  const kw = chs.map(x => filt(filt(Float64Array.from(x), s1), s2));
  const blk = Math.round(0.4 * fs), hop = Math.round(0.1 * fs), z = [];
  for (let at = 0; at + blk <= kw[0].length; at += hop) {
    let s = 0;
    for (const c of kw) for (let i = at; i < at + blk; i++) s += c[i] * c[i];
    z.push(s / blk);
  }
  const L = v => -0.691 + 10 * Math.log10(v);
  const abs = z.filter(v => L(v) > -70);
  if (!abs.length) return { lufs: -Infinity, momentaryMax: -Infinity };
  const rel = L(abs.reduce((a, b) => a + b, 0) / abs.length) - 10;
  const g = abs.filter(v => L(v) > rel);
  return { lufs: L(g.reduce((a, b) => a + b, 0) / g.length), momentaryMax: L(Math.max(...z)) };
}

/**
 * The modulation spectrum: the envelope (RMS in 2.5 ms steps, 400 a second) of the signal, or of a band of it, its
 * mean taken out and divided by its mean, Welch-averaged over 5.12 s Hann windows. `m[f]` is the modulation depth at f
 * (a pure amplitude modulation 1 + m cos(2 pi f t) reads m). Returns the curve from 0 to 60 Hz and its biggest peak
 * between 1 and 60 Hz.
 */
export function modulation(x, fs, band) {
  let y = Float64Array.from(x);
  if (band) y = filt(filt(filt(filt(y, biquad('highpass', band[0], 0.7071, fs)), biquad('highpass', band[0], 0.7071, fs)), biquad('lowpass', band[1], 0.7071, fs)), biquad('lowpass', band[1], 0.7071, fs));
  const step = Math.round(fs / 400), env = [];
  for (let at = 0; at + step <= y.length; at += step) { let s = 0; for (let i = at; i < at + step; i++) s += y[i] * y[i]; env.push(Math.sqrt(s / step)); }
  const n = 2048, mean = env.reduce((a, b) => a + b, 0) / (env.length || 1);
  const curve = new Float64Array(n / 2 + 1);
  if (mean <= 0 || env.length < 64) return { curve, df: 400 / n, peakHz: NaN, peak: 0 };
  const w = hann(n);
  let sw = 0; for (let i = 0; i < n; i++) sw += w[i];
  let k = 0;
  for (let at = 0; at === 0 || at + n <= env.length; at += n / 2, k++) {
    const re = new Float64Array(n), im = new Float64Array(n);
    for (let i = 0; i < n; i++) re[i] = ((at + i < env.length ? env[at + i] : mean) / mean - 1) * w[i];
    fft(re, im);
    for (let f = 0; f <= n / 2; f++) curve[f] += 2 * Math.hypot(re[f], im[f]) / sw;
  }
  for (let f = 0; f <= n / 2; f++) curve[f] /= k;
  const df = 400 / n;
  let peakHz = NaN, peak = 0;
  for (let f = Math.ceil(1 / df); f * df <= 60; f++) if (curve[f] > peak) { peak = curve[f]; peakHz = f * df; }
  return { curve, df, peakHz, peak };
}
/** The modulation depth near f (the largest value within +-4 % or one bin). */
export function depthAt(mod, f) {
  const lo = Math.max(1, Math.floor(f * 0.96 / mod.df)), hi = Math.max(lo + 1, Math.ceil(f * 1.04 / mod.df));
  let v = 0;
  for (let i = lo; i <= hi && i < mod.curve.length; i++) v = Math.max(v, mod.curve[i]);
  return v;
}

/** The decay: from the loudest 5 ms of the signal, the time (s) until its envelope falls 20 dB below that and stays
 * there for 50 ms (a report's or a blast's tail; Infinity if it never does). */
export function decay20(x, fs) {
  const step = Math.round(fs * 0.005), env = [];
  for (let at = 0; at + step <= x.length; at += step) { let s = 0; for (let i = at; i < at + step; i++) s += x[i] * x[i]; env.push(10 * Math.log10(s / step + 1e-20)); }
  let k = 0; for (let i = 1; i < env.length; i++) if (env[i] > env[k]) k = i;
  for (let i = k; i < env.length; i++) {
    let ok = true; for (let j = i; j < Math.min(env.length, i + 10); j++) if (env[j] > env[k] - 20) { ok = false; break; }
    if (ok && i + 10 <= env.length) return (i - k) * 0.005;
  }
  return Infinity;
}

// ---------------------------------------------------------------- pictures
const FONT = {
  // 3x5 glyphs, rows top to bottom, bits left to right
  '0': [7, 5, 5, 5, 7], '1': [2, 6, 2, 2, 7], '2': [7, 1, 7, 4, 7], '3': [7, 1, 7, 1, 7], '4': [5, 5, 7, 1, 1], '5': [7, 4, 7, 1, 7],
  '6': [7, 4, 7, 5, 7], '7': [7, 1, 1, 2, 2], '8': [7, 5, 7, 5, 7], '9': [7, 5, 7, 1, 7], '.': [0, 0, 0, 0, 2], '-': [0, 0, 7, 0, 0],
  'k': [4, 5, 6, 5, 5], 'H': [5, 5, 7, 5, 5], 'z': [0, 7, 1, 2, 7], 's': [0, 3, 6, 1, 6], 'd': [1, 1, 7, 5, 7], 'B': [6, 5, 6, 5, 6],
  ' ': [0, 0, 0, 0, 0], ':': [0, 2, 0, 2, 0], '/': [1, 1, 2, 4, 4], 'm': [0, 7, 7, 5, 5], 'x': [0, 5, 2, 5, 5], '%': [5, 1, 2, 4, 5],
};
export class Img {
  constructor(w, h) { this.w = w; this.h = h; this.px = Buffer.alloc(w * h * 3); }
  set(x, y, [r, g, b]) { if (x < 0 || y < 0 || x >= this.w || y >= this.h) return; const o = (y * this.w + x) * 3; this.px[o] = r; this.px[o + 1] = g; this.px[o + 2] = b; }
  text(x, y, s, c = [230, 230, 230], scale = 2) {
    for (const ch of String(s)) {
      const g = FONT[ch] || FONT[ch.toLowerCase()] || [7, 7, 7, 7, 7];
      for (let r = 0; r < 5; r++) for (let b = 0; b < 3; b++) if (g[r] & (4 >> b)) for (let i = 0; i < scale; i++) for (let j = 0; j < scale; j++) this.set(x + b * scale + i, y + r * scale + j, c);
      x += 4 * scale;
    }
  }
  line(x0, y0, x1, y1, c) {
    const n = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0), 1);
    for (let i = 0; i <= n; i++) this.set(Math.round(x0 + (x1 - x0) * i / n), Math.round(y0 + (y1 - y0) * i / n), c);
  }
  png() {
    const crcT = new Int32Array(256).map((_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c; });
    const crc = b => { let c = -1; for (const v of b) c = crcT[(c ^ v) & 255] ^ (c >>> 8); return (c ^ -1) >>> 0; };
    const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]); };
    const hdr = Buffer.alloc(13); hdr.writeUInt32BE(this.w, 0); hdr.writeUInt32BE(this.h, 4); hdr[8] = 8; hdr[9] = 2;
    const raw = Buffer.alloc((this.w * 3 + 1) * this.h);
    for (let y = 0; y < this.h; y++) this.px.copy(raw, y * (this.w * 3 + 1) + 1, y * this.w * 3, (y + 1) * this.w * 3);
    return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', hdr), chunk('IDAT', zlib.deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
  }
}
// an inferno-like colour ramp
const RAMP = [[0, 0, 4], [40, 11, 84], [101, 21, 110], [159, 42, 99], [212, 72, 66], [245, 125, 21], [250, 193, 39], [252, 255, 164]];
export function colour(t) {
  t = Math.min(1, Math.max(0, t)) * (RAMP.length - 1);
  const i = Math.min(RAMP.length - 2, Math.floor(t)), f = t - i;
  return RAMP[i].map((v, k) => Math.round(v + (RAMP[i + 1][k] - v) * f));
}
