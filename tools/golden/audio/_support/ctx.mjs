// A WebAudio AudioContext for Node that records what is asked of it: the JS side of native/crates/ngc-audio.
//
// The game makes all its sound itself with WebAudio (oscillators, filtered noise, gains driven by automation). Samples
// cannot be compared between a browser and the native build bit for bit; the calls can. This context keeps every call
// and every attribute set, in order, with the context's currentTime, in the form ngc_audio::Tape::to_json writes:
//
//   { sampleRate, calls: [ [time, name, ...arguments], ... ], buffers: [ { channels, length, sampleRate, sha256: [...] } ] }
//
//   - nodes are numbered in creation order from 1; 0 is ctx.destination. Buffers and periodic waves have their own
//     numbering, each from 0, in creation order.
//   - a node made:                 [t, 'createGain', id]   (the factory's name: createOscillator, createBiquadFilter, ...)
//   - a buffer made:               [t, 'createBuffer', buffer, channels, length, sampleRate]
//   - a periodic wave made:        [t, 'createPeriodicWave', wave, [real...], [imag...], disableNormalization | null]
//                                  (null: no constraints object was passed)
//   - a node attribute set:        [t, 'set', id, name, value]   type, loop, loopStart, loopEnd, buffer (its number),
//                                  fftSize, normalize, curve ([numbers]), oversample, onended ('function' or null)
//   - an AudioParam's value set:   [t, 'value', id, param, v]
//   - automation:                  [t, 'setValueAtTime', id, param, v, time], [t, 'linearRampToValueAtTime', id, param,
//                                  v, time], [t, 'exponentialRampToValueAtTime', id, param, v, time],
//                                  [t, 'setTargetAtTime', id, param, target, time, timeConstant],
//                                  [t, 'cancelScheduledValues', id, param, time]
//   - connect / disconnect:        [t, 'connect', from, to] or [t, 'connect', from, to, param] (into an AudioParam);
//                                  [t, 'disconnect', from] or with the destination as connect writes it
//   - start / stop:                [t, 'start', id, ...the arguments given], [t, 'stop', id, ...the arguments given]
//   - setPeriodicWave:             [t, 'setPeriodicWave', id, wave]
//   - a number JSON cannot carry (NaN, an infinity) is null
// A buffer's samples are written by the game through getChannelData(); they are not calls. The tape carries each
// channel's SHA-256 (of the Float32 samples, little-endian) as it is when the tape is taken.
//
// Not recorded (they change nothing): reads of currentTime, sampleRate, state, a param's value, and the analyser's
// getFloatTimeDomainData (gives silence: nothing is rendered here). A param's value read is the automation timeline
// evaluated at currentTime (the Web Audio specification's formulas, in doubles, then rounded to a float as the
// attribute is one): ngc_audio::timeline does the same. Anything else throws, so that nothing is dropped silently:
// teach this file and ngc_audio::AudioCtx the new call together.
//
// The clock: currentTime is frame / sampleRate; the exporter moves it with setFrame(ctx, frame). state is 'running'.
//
//   import { installAudio, setFrame, tapeOfCtx } from '../audio/_support/ctx.mjs';
//   installAudio();                 // window.AudioContext is now the recording context; location.search is ''
//   const sfx = new Sfx(); sfx.init(); setFrame(sfx.ctx, 768); sfx.huey({...}); tapeOfCtx(sfx.ctx)
import crypto from 'node:crypto';

const num = v => (typeof v === 'number' && !Number.isFinite(v) ? null : v);
const REC = Symbol('recorder');
const f32 = Math.fround;

// ---- the automation timeline (spec 1.6.2 / 1.6.3), only to answer param.value reads; mirrors ngc_audio::timeline
function valueAt(P, t) {
  const ev = P.events;
  let seg = { k: 'const', v: P.def }, lastT = 0;
  const evalSeg = (s, x) => s.k === 'const' ? s.v : s.tc === 0 ? s.target : s.target + (s.v0 - s.target) * Math.exp(-((x - s.t0) / s.tc));
  for (let i = 0; i < ev.length; i++) {
    const e = ev[i];
    if (e.k === 'linear' || e.k === 'exp') {
      let t0 = lastT, v0 = evalSeg(seg, lastT);
      if (seg.k === 'target') { if (e.at > seg.t0) { t0 = e.at; v0 = evalSeg(seg, e.at); } else { t0 = seg.t0; v0 = seg.v0; } }
      if (t < e.t) {
        if (t < t0) return evalSeg(seg, t);
        if (e.k === 'linear') return v0 + (e.v - v0) * ((t - t0) / (e.t - t0));
        if (v0 === 0 || (v0 > 0) !== (e.v > 0)) return v0;
        return v0 * Math.pow(e.v / v0, (t - t0) / (e.t - t0));
      }
      seg = { k: 'const', v: e.v }; lastT = e.t;
    } else {
      if (t < e.t) return evalSeg(seg, t);
      // a SetTarget replaced by a ramp scheduled right after it before it started (and from then on: Chrome's rule)
      if (e.k === 'target' && e.replaced) { lastT = e.t; seg = { k: 'const', v: evalSeg(seg, e.t) }; continue; }
      seg = e.k === 'set' ? { k: 'const', v: e.v } : { k: 'target', v0: evalSeg(seg, e.t), t0: e.t, target: e.v, tc: e.tc };
      lastT = e.t;
    }
  }
  return evalSeg(seg, t);
}
function insert(P, e) {
  let i = P.events.length;
  while (i > 0 && P.events[i - 1].t > e.t) i--;
  P.events.splice(i, 0, e);
  return i;
}

const PARAMS = {
  createGain: { gain: 1 },
  createBiquadFilter: { frequency: 350, detune: 0, Q: 1, gain: 0 },
  createOscillator: { frequency: 440, detune: 0 },
  createBufferSource: { playbackRate: 1, detune: 0 },
  createStereoPanner: { pan: 0 },
  createConstantSource: { offset: 1 },
  createDynamicsCompressor: { threshold: -24, knee: 30, ratio: 12, attack: 0.003, release: 0.25 },
  createConvolver: {}, createWaveShaper: {}, createAnalyser: {},
};
const ATTRS = {
  createBiquadFilter: { type: 'lowpass' },
  createOscillator: { type: 'sine' },
  createBufferSource: { buffer: null, loop: false, loopStart: 0, loopEnd: 0 },
  createConvolver: { buffer: null, normalize: true },
  createWaveShaper: { curve: null, oversample: 'none' },
  createAnalyser: { fftSize: 2048 },
};
const SOURCES = new Set(['createOscillator', 'createBufferSource', 'createConstantSource']);

export class RecordingAudioContext {
  constructor({ sampleRate = 48000 } = {}) {
    const R = this[REC] = { sampleRate, frame: 0, calls: [], buffers: [], waves: 0, nodes: 0 };
    R.t = () => R.frame / R.sampleRate;
    R.push = (name, ...a) => R.calls.push([R.t(), name, ...a]);
    this.destination = makeNode(R, 'destination', 0);
    return guard(this, 'ctx');
  }
  get currentTime() { return this[REC].t(); }
  get sampleRate() { return this[REC].sampleRate; }
  get state() { return 'running'; }
  createBuffer(channels, length, sampleRate) {
    const R = this[REC], id = R.buffers.length, data = Array.from({ length: channels }, () => new Float32Array(length));
    R.buffers.push({ channels, length, sampleRate, data });
    R.push('createBuffer', id, num(channels), num(length), num(sampleRate));
    return { [REC]: id, length, sampleRate, numberOfChannels: channels, duration: length / sampleRate, getChannelData: ch => data[ch] };
  }
  createPeriodicWave(real, imag, constraints) {
    const R = this[REC], id = R.waves++;
    R.push('createPeriodicWave', id, Array.from(real, v => num(f32(v))), Array.from(imag, v => num(f32(v))), constraints === undefined ? null : !!constraints.disableNormalization);
    return { [REC]: id };
  }
}
for (const f of Object.keys(PARAMS)) RecordingAudioContext.prototype[f] = function () {
  if (arguments.length) throw new Error(`audio ctx: ${f} with arguments is not recorded`);
  const R = this[REC], id = ++R.nodes;
  R.push(f, id);
  return makeNode(R, f, id);
};

function makeNode(R, kind, id) {
  const node = { [REC]: id };
  for (const [p, def] of Object.entries(PARAMS[kind] || {})) {
    const P = { def: f32(def), events: [] };
    const tclamp = x => Math.max(x, R.t());
    const ev = (name, k, rest) => { R.push(name, id, p, ...rest.map(num)); };
    node[p] = guard({
      [REC]: [id, p],
      get value() { return f32(valueAt(P, R.t())); },
      set value(v) { ev('value', '', [v]); P.def = f32(v); insert(P, { k: 'set', v: f32(v), t: R.t() }); },   // the setter assigns [[current value]]
      setValueAtTime(v, t) { ev('setValueAtTime', '', [v, t]); insert(P, { k: 'set', v: f32(v), t: tclamp(t) }); return this; },
      linearRampToValueAtTime(v, t) { ev('linearRampToValueAtTime', '', [v, t]); ramp(P, R, 'linear', v, tclamp(t)); return this; },
      exponentialRampToValueAtTime(v, t) { ev('exponentialRampToValueAtTime', '', [v, t]); ramp(P, R, 'exp', v, tclamp(t)); return this; },
      setTargetAtTime(v, t, tc) { ev('setTargetAtTime', '', [v, t, tc]); insert(P, { k: 'target', v: f32(v), t: tclamp(t), tc: f32(tc) }); return this; },
      cancelScheduledValues(t) { ev('cancelScheduledValues', '', [t]); const c = tclamp(t); P.events = P.events.filter(e => e.t < c); return this; },
    }, `node ${id} ${p}`);
  }
  const attrs = { ...(ATTRS[kind] || {}) };
  for (const a of Object.keys(attrs)) Object.defineProperty(node, a, {
    get: () => attrs[a],
    set: v => {
      attrs[a] = v;
      const w = a === 'buffer' ? (v ? v[REC] : null) : a === 'curve' ? (v ? Array.from(v, x => num(f32(x))) : null) : typeof v === 'number' ? num(v) : v;
      R.push('set', id, a, w);
    },
  });
  if (kind === 'createAnalyser') node.getFloatTimeDomainData = d => d.fill(0);
  if (SOURCES.has(kind)) {
    let onended = null;
    Object.defineProperty(node, 'onended', { get: () => onended, set: v => { onended = v; R.push('set', id, 'onended', typeof v === 'function' ? 'function' : null); } });
    node.start = (...a) => { R.push('start', id, ...a.map(num)); };
    node.stop = (...a) => { R.push('stop', id, ...a.map(num)); };
  }
  if (kind === 'createOscillator') node.setPeriodicWave = w => { attrs.type = 'custom'; R.push('setPeriodicWave', id, w[REC]); };
  const target = d => {
    if (d && Array.isArray(d[REC])) return d[REC];
    if (d && typeof d[REC] === 'number') return [d[REC]];
    throw new Error('audio ctx: connect to something that is not a recording node or param');
  };
  node.connect = (d, ...more) => { if (more.length) throw new Error('audio ctx: connect with output / input indices is not recorded'); R.push('connect', id, ...target(d)); return d; };
  node.disconnect = (...a) => { if (a.length > 1) throw new Error('audio ctx: disconnect with indices is not recorded'); R.push('disconnect', id, ...(a.length ? target(a[0]) : [])); };
  return guard(node, `node ${id} (${kind})`);
}
function ramp(P, R, k, v, t) {
  // no event before it: as if setValueAtTime(the current value, currentTime) had been called first
  if (!P.events.length) insert(P, { k: 'set', v: f32(valueAt(P, R.t())), t: R.t() });
  const i = insert(P, { k, v: f32(v), t, at: R.t() }), prev = P.events[i - 1];
  if (prev && prev.k === 'target' && R.t() <= prev.t) prev.replaced = true;
}

// reads and writes of anything not defined above throw
function guard(obj, what) {
  return new Proxy(obj, {
    get(o, k, r) {
      if (k in o || typeof k === 'symbol' || k === 'then' || k === 'toJSON') return Reflect.get(o, k, r);
      throw new Error(`audio ctx: ${what}.${String(k)} is not recorded (add it to ctx.mjs and to ngc_audio::AudioCtx)`);
    },
    set(o, k, v, r) {
      const d = Object.getOwnPropertyDescriptor(o, k) || Object.getOwnPropertyDescriptor(Object.getPrototypeOf(o), k);
      if (!d || (!d.set && !d.writable)) throw new Error(`audio ctx: ${what}.${String(k)} = ... is not recorded (add it to ctx.mjs and to ngc_audio::AudioCtx)`);
      return Reflect.set(o, k, v, r);
    },
  });
}

const leBytes = a => Buffer.from(a.buffer, a.byteOffset, a.byteLength);
/** Move the recording context's clock: currentTime = frame / sampleRate. */
export function setFrame(ctx, frame) { ctx[REC].frame = frame; }
/** What was asked of the context so far: { sampleRate, calls, buffers }. */
export function tapeOfCtx(ctx) {
  const R = ctx[REC];
  return {
    sampleRate: R.sampleRate,
    calls: R.calls.map(c => c.slice()),
    buffers: R.buffers.map(b => ({ channels: b.channels, length: b.length, sampleRate: b.sampleRate, sha256: b.data.map(d => crypto.createHash('sha256').update(leBytes(d)).digest('hex')) })),
  };
}
/** A buffer's samples (channel `ch`), for a golden that compares them value by value. */
export function bufferData(ctx, buffer, ch = 0) { return Array.from(ctx[REC].buffers[buffer].data[ch]); }

/** window.AudioContext is the recording context, location.search is '' (Sfx.routeSink reads it). */
export function installAudio() {
  globalThis.window = { AudioContext: RecordingAudioContext };
  globalThis.location = { search: '' };
}
