// Offline PCM and routing contracts; this does not establish loudspeaker/headset audibility or mix quality.
import assert from 'node:assert/strict';
import { Sfx } from '../game/js/audio.js';
import { createVoices } from '../game/js/voice/voice.js';

let checks = 0;
const check = (ok, label) => { assert.ok(ok, label); checks++; console.log('PASS ' + label); };
function fixture(sampleRate = 48000) {
  const sfx = new Sfx(), sources = [], buffers = [], master = {};
  const ctx = {
    sampleRate, currentTime: 0, state: 'running',
    createBuffer(channels, length, rate) {
      assert.equal(channels, 1); const data = new Float32Array(length);
      const b = { length, duration: length / rate, sampleRate: rate, getChannelData: () => data };
      buffers.push(b); return b;
    },
    createBufferSource() {
      const source = { connect(to) { this.output = to; }, disconnect() { this.output = null; }, start(at) { this.started = at; } };
      sources.push(source); return source;
    },
  };
  sfx.ctx = ctx; sfx.master = master;
  return { sfx, ctx, sources, buffers, master };
}
function energy(data, first = 0, end = data.length) {
  let sum = 0; for (let i = first; i < end; i++) sum += data[i] ** 2;
  return Math.sqrt(sum / (end - first));
}
for (const rate of [22050, 44100, 48000, 96000]) {
  const f = fixture(rate), levels = [];
  for (const [kind, seconds] of [['ui', 0.045], ['refuel', 0.44], ['hit', 0.22]]) {
    f.sfx[kind](); const source = f.sources.at(-1), b = source.buffer, data = b.getChannelData(0);
    const peak = data.reduce((p, v) => Math.max(p, Math.abs(v)), 0), rms = energy(data);
    levels.push(rms);
    check(data.every(Number.isFinite) && peak > 0.03 && peak < 0.7 && rms > 0.005 && rms < 0.1,
      `${kind} ${rate} Hz: finite non-silent PCM with headroom (peak ${peak.toFixed(3)}, RMS ${rms.toFixed(3)})`);
    assert.ok(data[0] === 0 && data.at(-1) === 0);
    assert.ok(Math.abs(b.duration - seconds) <= 1 / rate);
    assert.ok(energy(data, Math.floor(data.length * 0.9)) < energy(data, 0, Math.floor(data.length * 0.1)));
    assert.equal(source.output, f.master); assert.equal(source.started, 0);
    source.onended(); assert.equal(source.output, null); assert.equal(source.onended, null);
  }
  check(levels[2] > levels[0] && levels[0] > levels[1], `${rate} Hz: impact, detent, service level ordering; bounded tails and source cleanup`);
}

const f = fixture();
let fallback = 0;
const damage = sfx => sfx.hit?.() ?? fallback++;
damage(new Sfx());
damage(f.sfx); damage(f.sfx);
check(fallback === 0 && f.sources.length === 1, 'hit is handled before unlock and during cooldown; nullish fallback never doubles the impact');
f.ctx.currentTime = 0.061; damage(f.sfx);
check(f.sources.length === 2 && f.buffers.length === 1 && f.sources[0].buffer === f.sources[1].buffer,
  'a later impact sounds again and reuses its PCM');
f.sfx.ui('select'); f.sfx.refuel();
check(f.sources.length === 4, 'damage cooldown does not silence independent UI and service cues');
f.sfx.refuel(); f.ctx.currentTime += 0.3; f.sfx.refuel();
check(f.sources.length === 4, 'multiple arriving fuel crew do not stack the service hiss');
f.ctx.currentTime += 0.36; f.sfx.refuel();
check(f.sources.length === 5 && f.buffers.length === 3, 'service cue recovers after cooldown with only three cached buffers');
f.ctx.state = 'closed'; damage(f.sfx); f.sfx.ui(); f.sfx.refuel();
check(f.sources.length === 5 && fallback === 0, 'closed audio context creates no sources and does not invoke a damage fallback');

const names = ['window', 'speechSynthesis', 'SpeechSynthesisUtterance', 'localStorage', 'fetch', 'performance'];
const saved = new Map(names.map(k => [k, Object.getOwnPropertyDescriptor(globalThis, k)]));
let seconds = 0;
const native = [], synth = { speaking: false, getVoices: () => [], speak: u => native.push(u) };
try {
  globalThis.window = { speechSynthesis: synth };
  globalThis.speechSynthesis = synth;
  globalThis.SpeechSynthesisUtterance = class { constructor(text) { this.text = text; } };
  globalThis.localStorage = { getItem: () => null, setItem() {} };
  globalThis.fetch = async () => ({ ok: false });
  globalThis.performance = { now: () => seconds * 1000 };
  const legacy = new Sfx();
  legacy.betty('ALTITUDE'); legacy.betty('ALTITUDE');
  check(native.length === 1, 'standalone native fallback remains compatible and rate-limits a first warning at time zero');
  legacy.muteVoice = true; legacy.betty('ENGINE FIRE');
  check(native.length === 1, 'muteVoice blocks the unmanaged native fallback');

  const queued = new Sfx(), V = createVoices({ sfx: queued, params: new URLSearchParams('debug&voices=mock') });
  queued.voiceEngine = V; queued.muteVoice = true;
  window.__voiceEngine = { betty() { assert.fail('bound warning engine must win over a stale global engine'); } };
  V.update(0.01, { state: 'play', unit: 'jet' });
  const warning = queued.betty('ALTITUDE', 9);
  check(warning?.role === 'betty' && V.queue.length === 1 && native.length === 1,
    'bound voice queue gets Betty even with fallback muted; no native duplicate');
  queued.betty('ALTITUDE', 9);
  check(V.queue.length === 1 && V.log.at(-1).state === 'cooldown', 'managed warning cooldown uses the supplied interval');
  V.update(0.01); V.setMode('off'); queued.betty('ENGINE FIRE');
  check(!V.cur && V.queue.length === 0 && V.log.at(-1).state === 'muted' && native.length === 1,
    'voices OFF stops and rejects Betty without escaping to native speech');
  V.setMode('radio'); queued.betty('FUEL LOW');
  check(V.queue.length === 1, 'radio-only mode retains own-cockpit warnings');
  V.update(0.01, { state: 'paused' }); queued.betty('GEAR');
  check(V.queue.length === 0 && V.log.at(-1).state === 'paused' && native.length === 1,
    'paused voice engine does not fall through to native speech');
  queued.voiceEngine = null; delete window.__voiceEngine; queued.betty('WARNING');
  check(native.length === 1, 'loss of the engine and global hook cannot reactivate fallback when main has muted it');
  window.__voiceEngine = { betty: () => 'legacy-global' };
  check(new Sfx().betty('ALTITUDE') === 'legacy-global', 'legacy global queue integration stays compatible');
  await new Promise(resolve => setImmediate(resolve));
} finally {
  for (const [name, descriptor] of saved) {
    if (descriptor) Object.defineProperty(globalThis, name, descriptor); else delete globalThis[name];
  }
}
console.log(`${checks}/${checks} passed; PCM/contract evidence only, listening and final game mix remain manual.`);
