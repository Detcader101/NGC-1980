#!/usr/bin/env node
// Golden for the audio recorder itself: one script that makes every call and sets every attribute the game's sound
// code uses, on the recording context of _support/ctx.mjs. The Rust test (native/crates/ngc-audio/tests/tape.rs)
// makes the same calls on ngc_audio::AudioCtx and must get the same tape: the two recorders agree on every form, and
// on what a param's value reads as (the automation timeline at currentTime; each read is written back as a value set,
// so the tape shows it).
//   node tools/golden/audio/tape.mjs
import { writeGolden, report } from '../lib.mjs';
import { RecordingAudioContext, setFrame, tapeOfCtx, bufferData } from './_support/ctx.mjs';

const cases = [];
{
  const c = new RecordingAudioContext();
  const probe = c.createGain();                 // node 1: reads are written back on its gain
  const read = p => { probe.gain.value = p.value; };
  const b = c.createBuffer(1, 64, c.sampleRate), d = b.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = Math.sin(i * 0.3) * 0.5;
  const b2 = c.createBuffer(2, 8, 44100); b2.getChannelData(1).set([1, -1, 0.5, 0.25, 0, 3, 2, 1]);
  const w1 = c.createPeriodicWave(new Float32Array([0, 0.5, 0.25]), new Float32Array([0, 1, 0]), { disableNormalization: false });
  const w2 = c.createPeriodicWave(new Float32Array([0, 1]), new Float32Array([0, 0.3]));
  const o = c.createOscillator(), g = c.createGain(), f = c.createBiquadFilter(), s = c.createBufferSource();
  const p = c.createStereoPanner(), k = c.createConstantSource(), comp = c.createDynamicsCompressor(), cv = c.createConvolver();
  const ws = c.createWaveShaper(), an = c.createAnalyser();
  o.type = 'sawtooth'; o.setPeriodicWave(w1); o.type = 'square'; o.setPeriodicWave(w2);
  f.type = 'bandpass'; f.frequency.value = 260; f.Q.value = 1.1; f.gain.value = -3; f.detune.value = 12;
  s.buffer = b; s.loop = true; s.loopStart = 0.0001; s.loopEnd = 0.0009; s.playbackRate.value = 0.5; s.detune.value = -100;
  p.pan.value = -0.8; k.offset.value = 0.5;
  comp.threshold.value = -14; comp.knee.value = 30; comp.ratio.value = 6; comp.attack.value = 0.002; comp.release.value = 0.15;
  cv.normalize = false; cv.buffer = b2; ws.curve = new Float32Array([-1, 0, 0.7]); ws.oversample = '2x'; an.fftSize = 2048;
  o.connect(f); f.connect(g); g.connect(c.destination); o.connect(g.gain); k.connect(f.frequency); k.connect(p);
  s.connect(p); p.connect(comp); comp.connect(cv); cv.connect(ws); ws.connect(an); an.connect(c.destination);
  s.onended = () => {}; s.onended = null;
  o.start(); s.start(0, 0.25); k.start(0.01); k.stop(); o.stop(0.5); s.stop(1, 2);
  // automation, with reads in between
  setFrame(c, 128);
  g.gain.setValueAtTime(0.25, c.currentTime); read(g.gain);
  g.gain.setTargetAtTime(1, c.currentTime, 0.05);
  setFrame(c, 1280); read(g.gain);
  o.frequency.exponentialRampToValueAtTime(880, c.currentTime + 0.1);   // no event before it: an implicit setValueAtTime
  setFrame(c, 2560); read(o.frequency);
  f.frequency.setValueAtTime(200, c.currentTime); f.frequency.linearRampToValueAtTime(800, c.currentTime + 0.05); read(f.frequency);
  setFrame(c, 3072); read(f.frequency);
  f.Q.setTargetAtTime(5, c.currentTime + 0.01, 0);    // time constant 0: a jump at the start
  setFrame(c, 3840); read(f.Q);
  g.gain.setTargetAtTime(0, c.currentTime, 0.1); g.gain.setTargetAtTime(2, c.currentTime + 0.4, 0.15);
  setFrame(c, 4096); read(g.gain);
  g.gain.cancelScheduledValues(c.currentTime); g.gain.setTargetAtTime(0.7, c.currentTime, 0.06); read(g.gain);
  g.gain.setTargetAtTime(0.3, c.currentTime + 0.2, 0.05); g.gain.exponentialRampToValueAtTime(0.01, c.currentTime + 0.5);   // a ramp replaces a target not yet started
  setFrame(c, 4096 + 9600); read(g.gain);
  setFrame(c, 4096 + 24000); read(g.gain);
  p.pan.linearRampToValueAtTime(1, 0.01);               // a time in the past: clamped to now
  p.pan.setValueAtTime(-0.5, 0); read(p.pan);
  // a ramp scheduled between a replaced target and the ramp that replaced it (Chrome's rule: still replaced)
  const g2 = c.createGain();
  setFrame(c, 38400); g2.gain.value = 0.5; g2.gain.setTargetAtTime(0.2, c.currentTime + 0.05, 0.1); g2.gain.linearRampToValueAtTime(0.6, c.currentTime + 0.2);
  setFrame(c, 43008); read(g2.gain); g2.gain.exponentialRampToValueAtTime(0.001, c.currentTime + 0.1); read(g2.gain);
  setFrame(c, 45000); read(g2.gain); setFrame(c, 47900); read(g2.gain);
  // the value setter assigns [[current value]]: its event cancelled at once, the param still holds the value
  const g3 = c.createGain(); g3.gain.value = 0.25; g3.gain.cancelScheduledValues(c.currentTime); g3.gain.setTargetAtTime(1, c.currentTime, 0.1);
  setFrame(c, 47900 + 4800); read(g3.gain);
  g.gain.value = NaN; g.gain.setTargetAtTime(Infinity, c.currentTime, 0.1);
  o.disconnect(g.gain); o.disconnect(f); f.disconnect();
  cases.push({ name: 'script', input: {}, output: tapeOfCtx(c) });
  cases.push({ name: 'buffer', input: {}, output: { b0: bufferData(c, 0, 0), b1: bufferData(c, 1, 1) } });
}
report(writeGolden('audio/tape.json', { module: 'audio/tape', cases }));
