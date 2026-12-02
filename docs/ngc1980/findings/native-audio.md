# Findings: ngc/native-audio (the game's sound in Rust: crate `ngc-audio`)

Branch `ngc/native-audio` off `ngc/native` 8923d2c1. Crate `native/crates/ngc-audio`. Brief:
`docs/ngc1980/native-briefs/common.md` + `audio.md`. Exporters `tools/golden/audio/<module>.mjs` (support in
`tools/golden/audio/_support/`), goldens `native/golden/audio/`, the browser check `tools/audio-ab.mjs` with
`native/crates/ngc-audio/examples/ab.rs`.

**Status 2026-11-13: the recorder, the renderer, audio.js (the UH-1H first) and the five aircraft modules done.**
Every golden passes; every tape value but 109 is bit-identical with the JS (those 109: one unit in the last place,
downstream of `Math.sin`). The UH-1H's scripted run rendered natively and in headless Chrome 156's
`OfflineAudioContext` differs by **-115.2 dB** RMS (worst sample 1.2e-6; the loudness envelopes identical). The renderer runs ~100x real time and never
allocates on the audio thread (tested with a counting allocator).

## The three parts

1. **The recorder** (`AudioCtx`, `Tape`; JS side `tools/golden/audio/_support/ctx.mjs`). Same form on both sides,
   written down at the top of both files: `{ sampleRate, calls: [[time, name, ...args]], buffers: [{ channels, length,
   sampleRate, sha256 }] }`. Nodes are numbered from 1 in creation order (0 = destination); buffers and periodic
   waves have their own numbering. A param's `value` read is the automation timeline evaluated at `currentTime` from
   the value the setter last assigned (both sides evaluate the specification's formulas the same way; the golden
   writes each read back as a value set, so reads are compared too). The Node recorder throws on anything it does
   not know. `audio/tape.json`: one script of every call form: **650 values, all bit-identical**, plus 74 buffer
   samples.
2. **The renderer** (`Renderer`, `render.rs`): 48 kHz stereo `f32`, quanta of 128 frames, push order (Kahn's
   topological sort; a cycle's nodes are silent). See "Node kinds" below.
3. **The A/B** (`tools/audio-ab.mjs`): replays a tape in headless Chrome's `OfflineAudioContext` (calls at time 0
   before rendering, later calls inside `suspend(t)` / `resume()`; all tape times are whole quanta) and compares the
   samples with the renderer's: RMS of the signal, RMS of the difference (and in dB), the worst sample, and the
   loudness envelope (RMS per 1024 frames in dB, insensitive to phase). `examples/ab.rs` writes 23 unit tapes, the
   five `Sfx` scripts and the five aircraft scripts from the goldens; `ab replay <tape>` renders a hand-edited tape
   (used to isolate the UH-1H's components).

## Node kinds and calls implemented

Counted in the game (`grep` over game/js, voice/ and xr/bench.js excluded where noted): gain 127, biquad 86,
oscillator 78, buffer source 31, buffer 10, periodic wave 7, stereo panner 4, analyser 3, wave shaper 1 (voice),
compressor 1 (infantry), convolver 1 (infantry), constant source 1. All twelve are in the recorder and the renderer:

| Node | Renderer |
|---|---|
| `GainNode` | a-rate gain |
| `BiquadFilterNode` | all eight types, the specification's coefficient formulas (§ 1.13.5, read), coefficients per frame when a param moves; f0 / Q edge cases (0, Nyquist, Q <= 0) as Chromium's limits (from memory, never reached by the game) |
| `OscillatorNode` | sine, square, sawtooth, triangle, custom: Chrome's band-limited tables (4096 points at 48 kHz, 36 tables, 3 per octave, partials `floor(2^(-r/3) * 2048)`, two tables mixed), normalised by the full table's peak (§ 1.28.5); read as Chromium reads them (below); a-rate frequency / detune, param inputs (FM) |
| `PeriodicWave` | `createPeriodicWave(real, imag, { disableNormalization })` (§ 1.28, read): built on the game thread |
| `AudioBufferSourceNode` | the specification's playback algorithm (§ 1.9.6, read), loop / loopStart / loopEnd, k-rate `playbackRate` / `detune`, linear interpolation; the start offset rounded to the nearest frame (Chrome, measured) |
| `AudioBuffer` | `createBuffer`, `getChannelData` (written by the game thread, frozen into an `Arc` when a node takes it) |
| `StereoPannerNode` | the specification's equal-power algorithm (§ 6.3, read), mono and stereo inputs |
| `ConstantSourceNode` | a-rate `offset` |
| `WaveShaperNode` | the specification's curve lookup (§ 1.31.2, read); `oversample` recorded, not applied |
| `DynamicsCompressorNode` | simpler than a browser's: see below |
| `ConvolverNode` | uniform partitioned convolution: see below |
| `AnalyserNode` | pass-through; keeps the last 2048 frames (down-mixed) and publishes their peak (what audio.js's `peak()` computes) |

Calls: `connect` (to a node or an `AudioParam`), `disconnect` (all, to a node, to a param), `start(when, offset,
duration)`, `stop(when)`, `setPeriodicWave`, the attributes `type`, `buffer`, `loop`, `loopStart`, `loopEnd`,
`fftSize`, `normalize`, `curve`, `oversample`, `onended`; on params `value` (set and read), `setValueAtTime`,
`linearRampToValueAtTime`, `exponentialRampToValueAtTime`, `setTargetAtTime`, `cancelScheduledValues`
(`cancelAndHoldAtTime` and `setValueCurveAtTime` are not used by the game: not implemented, the recorder throws).
Mixing: mono up-mixed to stereo as L = R = M, stereo down-mixed to mono for params as `0.5 (L + R)` (§ 4, read);
destination 2 channels explicit.

**The automation timeline** (`timeline.rs`, from § 1.6.2 / 1.6.3, read): set, both ramps, targets, the implicit
`setValueAtTime(current, now)` before a first ramp, a ramp after a target that has / has not started, cancellation,
pruning that keeps every value (unit-tested). Where the specification is silent, Chrome's behaviour, measured: a
target replaced by a ramp stays replaced for a later ramp scheduled in between; the value setter's assignment of
`[[current value]]` survives `cancelScheduledValues` at the same time (both now in the recorder golden).

**Rendered as Chrome renders, not by the formula:** `setTargetAtTime`. The specification's `v(t)` and Chrome's float
recursion differ in the last bits, and an oscillator integrates its frequency's difference into a phase that drifts
(the UH-1H was -18 dB apart that way). Chromium's `AudioParamHandler::ProcessSetTarget` (BSD-3-Clause,
third_party/blink/renderer/modules/webaudio/audio_param_handler.cc, read from chromium.googlesource.com for this
port) is followed: the value carried from the last frame, `value += (target - value) * c` in float, the SSE path's
four-frame unrolling, the convergence test (`e^-10` relative, or ten time constants), and the hand-over between two
targets, which depends on whether `T0 * rate` lands on, a hair past, or a hair before the quantum's first frame
(probed in Chrome with a chain every 768 frames: all three cases reproduced). Ramps are still the specification's
formulas in doubles (-76 to -91 dB from Chrome where they drive an oscillator: see the table).

**The oscillator is read as Chromium reads it** (oscillator_handler.cc, cpu/x86/oscillator_kernel_sse2.cc,
periodic_wave_handler.cc, read): a k-rate path when neither `frequency` nor `detune` has automation running this
quantum (Chromium's `HasSampleAccurateValues`, emulated, with its removal of converged old events
`HandleAllEventsInThePast`): one table pair, float read positions four at a time, the phase advanced by `n * incr`;
an a-rate path otherwise: per-frame float increments, double read positions four at a time, the fraction
`float(position) - float(index)`, `a + f (b - a)`; Lagrange interpolation (3 / 5 points) below 0.3 / 0.16 table points
a frame; the sub-frame start (a start a hair past its frame skips that frame).

**Sources start and stop on Chrome's frames:** Chromium's `TimeToSampleFrame(t, rate, kRoundUp)` (`t * rate` rounded to
1/1024 of a frame, then up; audio_utilities.cc, read) for every start and stop, the start clamped to `currentTime`
(confirmed by probes: `start()` at 13056 / 48000 s, a product of 13056.000000000002, starts a constant or buffer source
on frame 13056 and an oscillator one frame later, its phase 0 there).

**Other choices made as Chrome:** the phase increment formed in float; the convolver's calibration `10^(-58/20)`
where the specification rounds it to 0.00125 (Chrome's scale is 1.00714 times the specification's on every
response, measured).

### What the compressor and the convolver do

- **Compressor** (simpler than a browser's; the game's only one is the infantry's master bus): per frame the
  detector is the larger channel magnitude in dB; the static curve is the identity below `threshold`, `x + (1/ratio
  - 1)(x - threshold)^2 / (2 knee)` over the knee and slope `1/ratio` above `threshold + knee`; the gain reduction (dB)
  follows it with one-pole smoothing (`attack` going down, `release` going up); the output is the input delayed by the
  specification's fixed 6 ms look-ahead, times the reduction, times the specification's makeup gain `(1 /
  curve(1))^0.6`. No detector average or adaptive release (§ 1.19's envelope follower). `reduction` is published in
  dB. Against Chrome: -26.7 dB, envelope within 0.9 dB mean, 14 dB at the worst block (an attack transient).
- **Convolver**: uniform partitioned convolution (partitions of one quantum, transforms of two, overlap-save): the
  exact linear convolution, no latency; the specification's `calculateNormalizationScale` with Chrome's calibration;
  a one-channel response convolves each input channel, a two-channel response gives stereo (left with left, right
  with right; a mono input feeds both). Four-channel responses unsupported (none in the game). Against Chrome:
  **-110.3 dB**. The response's partitions are transformed on the game thread.

## The A/B, per test tape (Chrome 156.0.8078.47, headless)

| Tape | Difference RMS / signal | Worst sample | Envelope mean / max |
|---|---|---|---|
| buffer-loop (two looped noise sources, fractional offsets) | bit-identical | 0 | 0 / 0 dB |
| buffer-rate (rates 0.73, 1.37, a target on the rate, ends by itself) | -122.2 dB | 1.6e-6 | 0 / 0 |
| biquad-lowpass / highpass / bandpass / notch / peaking / lowshelf / highshelf / allpass (noise, frequency Q and gain moved every 16 ms, detune) | -126.4 / -114.5 / -116.7 / -113.3 / -114.8 / -120.1 / -108.5 / -113.0 dB | <= 5.4e-6 | 0 / 0 |
| panner (mono and stereo inputs, pan ramped and targeted) | -137.9 dB | 3.0e-7 | 0 / 0 |
| waveshaper (a 1024-point tanh curve, swept sine) | -111.7 dB | 6.1e-6 | 0 / 0 |
| convolver (1.6 s stereo noise response, normalised) | -111.4 dB | 3.6e-7 | 0 / 0 |
| osc-steady (each type and the slap wave at 7, 10.8, 100, 1k, 5k, 15k Hz) | -140.9 dB | 1.2e-7 | 0 / 0 |
| osc-custom (the UH-1H's pulse wave under a chain of targets) | -138.6 dB | 8.9e-8 | 0 / 0 |
| osc-fm (an LFO through a gain into a frequency) | -123.7 dB | 2.7e-7 | 0 / 0 |
| osc-sine / square / sawtooth / triangle (40 Hz to 9 kHz exponential ramp, a target, a linear ramp) | -84.2 / -79.3 / -77.5 / -83.6 dB | <= 2.2e-4 | 0 / 0 |
| gain-automation (every call: set, both ramps, target chains, cancel, the setter, a ramp after targets) | -91.3 dB | 7.6e-5 | 0 / 0.004 |
| constant-source (started mid-quantum with a ramp scheduled before its start) | **-19.0 dB** | 6.0e-2 | 0.63 / 1.18 |
| compressor (bursts of noise, the infantry's settings) | **-26.7 dB** | 0.60 | 0.90 / 14.2 |
| sfx-huey (the UH-1H's scripted start, hover, climb, cruise, horn, cockpit view, fade-out) | **-115.2 dB** | 1.2e-6 | 0 / 0 |
| sfx-engine / sfx-motor / sfx-jet / sfx-oneshots | -122.7 / -124.1 / -117.0 / -87.0 dB | <= 6.9e-5 | <= 0.016 dB |
| rotorsound / airsound / tomcatsound / sr71sound / c130audio | -115.3 / -121.7 / -82.5 / -95.5 / -118.0 dB | <= 2.8e-5 | <= 0.003 dB |

(The UH-1H's components replayed one at a time: rotor slap -104.8, thump -98.8, turbine whine -120.8, its harmonic
-134.9, exhaust -117.8, wind -130.6, tail rotor -112.4, horn -112.6 dB.)

**What does not match the browser, and why:**
- `constant-source`: Chrome computes a source's params only while the source plays, so a ramp scheduled to start
  before the source starts begins (in Chrome) at the first played quantum, from the value then. Not emulated; the game
  starts its sources at the time it schedules their automation (`blip`, `noiseBurst`, infantry `_tone`), where this
  does not arise.
- `compressor`: the simpler compressor above.
- Oscillators under exponential / linear ramps (the one-shots' blips and the Tomcat's clicks, the sweeps; -77 to -87
  dB): the ramps are the specification's formulas in doubles, not Chromium's `ProcessExponentialRamp` (a double
  accumulator times a per-frame multiplier) / `ProcessLinearRamp` (float, four frames at a time); the oscillator
  integrates the difference into its phase. The Tomcat (-82.5 dB) and the SR-71 (-95.5 dB) owe theirs to those
  one-shots.

## Modules

| JS file | Lines | Rust | Golden | Values | Bit-identical | Status |
|---|---|---|---|---|---|---|
| (the recorder) tools/golden/audio/_support/ctx.mjs | 192 | src/ctx.rs, src/tape.rs, src/timeline.rs | audio/tape.json: one script, every call form, 9 value reads | 650 + 74 buffer samples | 100 % | done |
| game/js/audio.js `cueBuffer` | 27 | src/sfx.rs `cue_buffer` | audio/sfx.json cueBuffer#ui / #refuel / #hit | 33,843 samples | 100 % (`Tol::EXACT`) | done |
| game/js/audio.js `Sfx` (init, peak, engine, hueyInit / huey, motorInit / motor, blip, shot, enemyShot, pickup, dock, ui, refuel, hit, _cue, rocket, bombDrop, flak, alarm, noiseBurst, boom, jetInit / jet, seeker, missile, jetGun, thump, catShot) | 228 | src/sfx.rs | audio/sfx.json: 5 scripts (huey 421 steps, engine, motor 92, oneshots 32 incl. the alarm's timer, jet 213) | 94,445 | 100 % | done |
| game/js/units/air/rotary/rotorsound.js | 96 | src/rotorsound.rs | audio/rotorsound.json: a 152-step fly-by (7 aircraft, 3 kinds, chirps, out of range) | 109,437 | 100 % | done |
| game/js/units/air/airsound.js | 76 | src/airsound.rs | audio/airsound.json: a 121-step air war (jets, shrike, reapers, shaheds, dead / dying / no-sim units, `on` false, silence) | 28,496 | 100 % | done |
| game/js/units/air/tomcatsound.js | 90 | src/tomcatsound.rs | audio/tomcatsound.json: a 214-step sortie (start, huffer, AB zones, stall, shaker, every tone, every click, bang, light-off, chime, silence) | 43,429 | 99.756 % (106 values 1 ulp: `Math.sin` in the howl and the RWR warble) | done |
| game/js/units/air/sr71sound.js | 66 | src/sr71sound.rs | audio/sr71sound.json: a 207-step mission (cart, light-off, Mach 3, unstart with its timer, chute, gear, chime, silence) | 39,900 | 100 % | done |
| game/js/units/air/c130audio.js | 86 | src/c130audio.rs | audio/c130audio.json: a 182-step start, run-up in flat pitch, take-off, fly-by with Doppler and distance, stop | 72,924 | 99.996 % (3 values 1 ulp: `Math.sin` in the prop beat) | done |

Bench assertions: none exist for sound in the JS (no node bench). The real-time test (tests/realtime.rs) is the
renderer's own: on its own thread, 6,000 device blocks, no allocation or free on the audio thread, > 20x real time
(measured 100x in the dev profile), one-shots freed.

## JS defects carried

1. **tomcatsound.js line 56: the starter whine is never driven.** `sp(N.stG.gain, crank ? 0.05 : 0, 0.2);
   sp(N.st.frequency, ...)` sits inside the comment that ends the huffer's line, so the starter's gain stays 0. The
   port makes no call either (comment in src/tomcatsound.rs).

## The hand-over between the game thread and the audio thread

`AudioCtx::with_renderer(48000.0, Limits::default(), true)` gives the pair. The `AudioCtx` stays on the game thread
(inside `Sfx`); the `Renderer` moves to the audio thread. Every call on the context is recorded (unless
`ctx.record = false`, which the program should set: the tape grows forever) and becomes a `Cmd`, stamped with the
context's `currentTime`, pushed into a lock-free single-producer single-consumer ring (`ring.rs`, 16,384 entries; if
it is ever full the context keeps the commands in an overflow queue and retries on the next call or `poll()`). At the
start of each quantum the renderer pops every command whose time has come and applies it: no lock is held across a
block, nothing waits. Everything that allocates is built on the game thread and moved through the ring: a new node's
whole state (`Box<NodeState>`, with its param event lists pre-reserved to 64 events), a buffer's samples (`Arc`), a
periodic wave's tables (`Arc`, the basic types built once), a convolver's transformed response (`Box`). Node slots and
connections live in arrays sized once (`Limits`: 1,024 nodes, 4,096 connections). A finished node (see below) and a
replaced response go back through a second ring to be dropped on the game thread (`AudioCtx::poll`, called on every
call that makes a node and by the program once a frame). Commands carry the slot's generation, so a command for a
node freed and reused is ignored. `currentTime` on the game thread is the renderer's frame counter (an atomic).
Safe to call from the game thread while the audio thread renders: every `AudioCtx` method; `Sfx` and the modules
only call those. The analyser's peak and the compressor's reduction are published as atomics.

**Node lifetime.** The JS drops a one-shot's nodes and the browser collects them once silent; the port says so with
`AudioCtx::release(node)` (not WebAudio, not on the tape). A released source is freed once it has ended (or was never
started); a released processing node once nothing is connected into it; their connections go with them.

## What the program must call to make the UH-1H sound

```rust
// once, at start-up (the audio device's callback thread gets `renderer`)
let (ctx, mut renderer) = ngc_audio::AudioCtx::with_renderer(48000.0, ngc_audio::Limits::default(), true);
let mut ctx = Some(ctx);
let mut sfx = ngc_audio::sfx::Sfx::new();
sfx.init(|| { let mut c = ctx.take().unwrap(); c.record = false; c });   // Math.random: c.random (defaults to 0.5;
                                                                         // give it a generator: the noise buffer uses it)
// the device callback (interleaved stereo f32, any length): renderer.render(out);

// every game frame, as main.js hueySound(piloted) does:
sfx.run_timers();
sfx.ctx.as_mut().unwrap().poll();
sfx.huey(&ngc_audio::sfx::HueyIn {
    nr: h.rpm(),                                    // ngc_air::huey::HueySim
    n1: h.n1,
    load: h.thrust / (h.mass() * 9.81),
    torque: h.torque,
    vib: h.vib,
    horn,       // heli.js SY.horn: battery / power on && the LOW RPM AUDIO switch on && 30 < h.rpm() * 324 < 300
                //   && !(h.landed && h.c.coll < 0.05)   (heli.js systems are not ported yet: compute it here)
    inside,     // piloted && the cockpit is shown
    spd: ngc_core::jsmath::hypot2(h.vel.x, h.vel.z),
    on,         // volume: piloted ? (flying the Huey ? 1 : 0) : max(0, 1 - distance to the Huey / 220)
                //   * (another aircraft flown ? 0 : 1); 0 when not playing, dead or stowed
});
// when the Huey is gone or swapped out: sfx.engine(0.0);
```

The program needs `ngc-audio = { path = "crates/ngc-audio" }` in `native/Cargo.toml`'s `[workspace.dependencies]`
(the crate is in the workspace by the glob, but not in that table: the orchestrator's file) and an audio device
crate in `app/ngc-app` (cpal or the engine's); `render` never allocates, frees or locks.

## Left out, and why

- audio.js `routeSink` (picks an output device by its label: the program's device is its own business), `betty`
  (the warning voice: the voice engine / speech synthesis, another agent's domain).
- `AnalyserNode` keeps 2048 frames whatever `fftSize` says (the game only asks for 2048) and does no FFT
  (`getFloatTimeDomainData`'s peak only).
- `WaveShaperNode.oversample` (the specification leaves the filters to the browser; only voice/radio.js uses it).
- `cancelAndHoldAtTime`, `setValueCurveAtTime`, `PannerNode`, `DelayNode`, `ChannelSplitter` / `Merger`,
  `IIRFilterNode`, media nodes: not used by the game.
- Chrome's not computing a source's params until it plays (see `constant-source`).
- c130audio.js `state()` is ported (reads); the modules' `script_step` functions are for the goldens and the A/B.

**The other sound modules, for the next agent** (lines; all play on `Sfx`'s context and bus, same pattern):
`units/wheeled/wheeledaudio.js` 126, `units/armor/armoraudio.js` 151, `units/runaway/rwaudio.js` 124,
`units/defence/sound.js` 70 (the constant source), `units/air/airlift/airliftaudio.js` 67, the audio in
`units/armor/lcm8.js` (238 lines, its engine sound at lines ~160-200), `interiors/interiors.js` (318 lines, the door
and furniture sounds at lines ~265-290: a fresh noise buffer per sound), `units/infantry/infantryaudio.js` 235 (the
compressor and the convolver; marine.js drives it: the infantry domain's, not touched here), `voice/**` (radio.js's
wave shaper, voice.js's analyser: another agent's).

## Requests

- `native/Cargo.toml`: `ngc-audio` in `[workspace.dependencies]` for the program (above). No ngc-core or lint
  requests.

## Next

1. Port Chromium's `ProcessLinearRamp` / `ProcessExponentialRamp` (audio_param_handler.cc) into the renderer's
   automation, as `ProcessSetTarget` is: the swept oscillators and the one-shots should then reach the -115 dB or so of
   the rest.
2. The remaining modules listed above, the same way (exporter on `_support/script.mjs`, `script_step`, a test in
   tests/aircraft.rs, a tape in examples/ab.rs).

# Second pass (branch `ngc/native-audio2` off `ngc/native` c5c80856)

### State (rewritten at every commit)

- Done and committed: Chromium's timeline / ramps / silence and tails / biquad (3874b36d); Chromium's buffer source,
  defence/sound.js, airliftaudio.js, lcm8 `lcmSound`, interiors `doorSound` (81cbe914); rwaudio.js (49807998,
  -137.8 dB); wheeledaudio.js (ec37be49, -120.5 dB); armoraudio.js (00087acc, -125.0 dB); Chromium's compressor
  (fdbc5950: bit-identical); the program's asks (this commit: no hidden rate, checked at 44.1 kHz in the A/B and at
  22.05-96 kHz in tests/program.rs; `Volume`; `sfx::huey_on`) and the whole A/B table (sections 4, 5). The brief's
  four goals are done. Every test green; fmt and clippy clean.
- In progress: nothing.
- Next (for a successor): isolate the -120 to -127 dB modules voice by voice (`ab replay`); the convolver as
  Chromium's `ReverbConvolver` if the infantry's sound needs it; the program should call `sfx::huey_on` and expose
  `Volume`.
- Do not trip over: the A/B needs `cargo run -j 6 --release -p ngc-audio --example ab -- <dir> [filter]` first
  (`AB_SR=44100` for another rate), then `CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh node tools/audio-ab.mjs <dir>
  [filter]`; Chrome is not bit-reproducible run to run (-139 dB, section 5); no python on this machine.

Brief: `docs/ngc1980/native-briefs/audio2.md`. Chromium read from chromium.googlesource.com at revision
**0bb8befa5fc4e66a0f4831dd7820f98fd068e9d7** (refs/heads/main, 2026-11-13); every transcription keeps its BSD notice in
the Rust file's header. The A/B: headless Chrome 156.0.8078.47, as before.

## 1. The renderer as Chrome computes it

### 1a. The automation: Chromium's timeline, transcribed (`src/automation.rs`)

The first pass rendered the specification's formulas and special-cased `ProcessSetTarget`. The renderer's params now
run a transcription of `AudioParamHandler`'s timeline (modules/webaudio/audio_param_handler.cc, function for
function: `InsertEvent` with its pruning, `CancelScheduledValues`, `HasSampleAccurateValues`, `ValueForContextTime`,
`ValuesForFrameRange(Impl)`, `HandleFirstEvent`, `IsEventCurrent`, `ClampNewEventsToCurrentTime`,
`HandleAllEventsInThePast`, `ProcessSetTargetFollowedByRamp`, `ProcessLinearRamp` and `ProcessSetTarget` (their x86
SSE paths, lane for lane in `f32`), `ProcessExponentialRamp` (the double accumulator), `RemoveOldEvents`,
`HasSetTargetConverged`, `DiscreteTimeConstantForSampleRate`). The recorder (`timeline.rs`, game thread) keeps the
specification's formulas: the tape and the goldens are unchanged.

Around it, `compute_param` is `CalculateFinalValues`: sample-accurate (control rate = sample rate, 128 values) when
the param is a-rate and `HasSampleAccurateValues` (or has an input), otherwise `ValueForContextTime` (one value,
control rate = rate / 128, so a k-rate `setTargetAtTime` steps once a quantum as in Chrome); every param clamped to its
nominal range (the first pass left frequency / detune / playbackRate unclamped); the value setter is `SetValue(v)`
(clamped) then `setValueAtTime(intrinsic, now)`; a ramp carries the intrinsic value at its scheduling as its
`initial_value` (the implicit starting event when the list is empty); `setTargetAtTime(v, t, 0)` is a `SetValue`.

**A source's params only while it plays** (`UpdateSchedulingInfo` first, nothing more without frames): an oscillator,
buffer source or constant source computes its params only in a quantum where it plays; the events scheduled before are
clamped to its first played quantum (`ClampNewEventsToCurrentTime`). This is what made `constant-source` -19 dB.

Effect (the A/B, first pass -> this step): osc-sine / square / sawtooth / triangle -84.2 / -79.3 / -77.5 / -83.6 ->
-140.5 / -140.4 / -140.2 / -140.1 dB; gain-automation -91.3 -> -141.0; constant-source -19.0 -> -140.4; buffer-rate
-122.2 -> -148.3; waveshaper -111.7 -> -140.9 (its sweep is a ramp); sfx-huey -115.2 -> -120.8; c130audio -118.0 ->
-121.4. Unchanged: sfx-oneshots -87.0, sr71sound -95.5, tomcatsound -82.5: not the ramps (next).

### 1b. Silence, tails and when a node may go (`render.rs` `process` / `collect`, `src/tail.rs`)

The one-shots' worst sample was native 0 where Chrome still had -6.9e-5, at the frame where a noise burst's buffer
ran out (sfx-oneshots frame 108416, the 2 s noise buffer started 0.333 s in): the port freed the released band-pass
filter the moment nothing was connected into it, cutting its ring. Chrome keeps such a node processing for its tail
and only then silences it. Now, as `AudioHandler::ProcessIfNecessary` (audio_handler.cc):

- each output carries Chrome's silence hint: a source is silent in a quantum without frames (and a constant source
  at a k-rate offset of 0); a gain is silent when not connected, when its input is silent, or at a k-rate gain of 0
  (`CopyWithGainFrom` / `CopyWithSampleAccurateGainValuesFrom` zero the bus for a silent source); a panner when not
  connected; anything else when Chrome's silencing (next) applies;
- a node whose inputs are all silent and which "propagates silence" (a source not started or finished; any other
  node once `last_non_silent_time + LatencyTime() + TailTime() < currentTime`) outputs zeros, computes its params
  only, and its state stands still;
- `last_non_silent_time` is the end of the last quantum with a non-silent input;
- tails (s): gain, panner, wave shaper 0; biquad from its poles (Chromium's `Biquad::TailFrame`, `RootFinder`,
  `RepeatedRootResponse` transcribed, at most 30 s, `|h(n)| < 1/32768`); convolver the response's length (latency 0,
  `ReverbConvolver::LatencyFrames`); analyser 32768 frames; compressor its look-ahead plus `5 * 0.325f`.

`collect` now frees a released processing node with nothing connected into it only once it would propagate silence in
the next quantum: freeing it then changes no sample. Effect: sfx-oneshots -87.0 -> -130.0 dB, sr71sound -95.5 ->
-113.2, tomcatsound -82.5 -> -106.5.

### 1c. The biquad: Chromium's, transcribed (`src/biquad.rs`)

What was left in the Tomcat (-106.5 dB) sat in a 0.18 s window at 2.24 s: a noise one-shot through a band-pass swept
260 -> 60 Hz every frame (`exponentialRampToValueAtTime` on `frequency`), 1e-6 off on a 0.03 signal. The first pass's
biquad was the cookbook in doubles; Chromium's (`Biquad` in platform/audio/biquad.cc and the coefficient update in
`BiquadFilterHandler::Process`) differs in four ways that a per-frame sweep integrates: the frequency is normalised to
Nyquist first (`f / nyquist * exp2f(detune / 1200)`, then `w0 = pi * f`), `10^x` is fdlibm's `expf` of a float
(`(float)exp((float)x)`), the coefficients are multiplied by `1 / a0` (not divided), and **each output sample is rounded
to a float before it enters the filter's memory**. Also transcribed: when coefficients are recomputed (any of the four
params sample-accurate: per frame unless all four are constant over the quantum; otherwise only when the final values
change, always right after a reset), a type change resets the filter's memory, denormal state flushed per quantum.

Effect: **every biquad tape bit-identical with Chrome** (eight types, -108.5 to -126.4 dB before); tomcatsound -106.5
-> -122.6; sfx-huey -120.8 -> -133.2; sr71sound -113.2 -> -132.0; sfx-oneshots -130.0 -> -141.4; sfx-engine -122.8 ->
-159.2; airsound -122.3 -> -129.9; rotorsound -116.4 -> -132.8; c130audio -121.4 -> -127.3.

Chromium revisions: the files above were read at main 0bb8befa and then compared with the A/B's own browser, tag
**156.0.8078.47** (1d17a2e2ee147bb7d6ae2ab6abdb3a2510c17775): audio_param_handler.cc, biquad.cc, biquad_filter_handler.cc,
audio_handler.cc, audio_scheduled_source_handler.cc, audio_buffer_source_handler.cc, dynamics_compressor(_handler).cc
differ only in initialisers, log messages and where `HasConstantValues` lives. Later transcriptions cite the tag.

### 1d. The buffer source: Chromium's, transcribed (`src/bufsrc.rs`)

Found with the airlift (below, -4.9 dB at first): a chute heard `d / 340` s late starts its noise between two frames.
Chrome's `UpdateSchedulingInfo` gives the first played quantum a `start_frame_offset` (`start_time * rate -
start_frame`, negative), and `RenderFromBuffer` **advances the read position by that fraction**, so the whole sound is
read between the buffer's samples, linearly interpolated in double; on white noise every sample differs from a
frame-aligned read (native 0.146 where Chrome had -0.184). Transcribed from audio_buffer_source_handler.cc (tag 156):
`StartSource`, `ClampGrainParameters` (the offset rounded to a frame, `TimeToSampleFrame`, only when `playbackRate.value
== 1 && detune.value == 0`, else fractional), `SetBuffer` (which zeroes the read position), `UpdateEffectiveLoopPoints`
with `TimeToFloatingSampleFrame` (floating loop frames, snapped within 10 ulps), `ComputePlaybackRate`
(`pow(2, detune / 1200)` always), `RenderFromBuffer` with `ProcessFastPath` (rate 1 on whole frames: copies) and
`ProcessInterpolatedPath` (the loop's last frame interpolating towards its start, extrapolation from the last two
samples at the buffer's end, the given duration counted in buffer frames played), `RenderSilenceAndFinish`.

Effect: airliftaudio -4.9 -> -143.4 dB; buffer-rate -148.3 dB -> **bit-identical**; buffer-loop still bit-identical.

## 2. The remaining modules

| JS file | Lines | Rust | Golden | Values | Bit-identical | A/B | Status |
|---|---|---|---|---|---|---|---|
| game/js/units/defence/sound.js | 70 | src/defencesound.rs | audio/defencesound.json: 161 frames of warn / laser (every mode, charging, firing), bursts per gun type and with the default options, thud, whine (both forms), launch, vent, out-of-range calls, calls before the context | 8,272 | 100 % | -135.1 dB | done |
| game/js/units/air/airlift/airliftaudio.js | 67 | src/airliftaudio.rs | audio/airliftaudio.json: a sling lift (hook, strain aboard / not, release), chutes near / far / out of earshot, rollers, thuds, silence | 3,434 | 100 % | -143.4 dB | done |
| game/js/units/armor/lcm8.js `lcmSound` (lines 161-183) | 23 | src/lcmsound.rs | audio/lcmsound.json: made before / after the context, a run's phases at closing range, stop | 6,334 | 100 % | -128.4 dB | done |
| game/js/interiors/interiors.js `doorSound` (lines 268-292) | 25 | src/doorsound.rs | audio/doorsound.json: every door kind open / closed / shut / locked, with and without a camera, out of earshot (the function's source run on its own: it is a closure of `createInteriors`) | 7,350 | 100 % | -138.5 dB | done |
| game/js/units/wheeled/wheeledaudio.js | 126 | src/wheeledaudio.rs | audio/wheeledaudio.json(.gz): motorpool's two instances (`own`, `near`); updates before enabling and without a look; the M151 (crank, idle, four gears, horn, a slide on tarmac, gravel, rock, mud, sand, wading, impact / grind / blowout / scrape / drowned events, inside), the M35 (diesel, boost undefined then rising, low range, reverse, a gear past the box), the Beetle, the Hilux (inside, a flat battery), the Land Rover heard from 105 m to beyond 400 m; disable, dispose. Synthetic sim / look objects with the game's own specs (the update reads only the fields listed in the exporter) | 240,488 | 100 % | -120.5 dB | done |
| game/js/units/armor/armoraudio.js | 151 | src/armoraudio.rs | audio/armoraudio.json(.gz): two instances as armorcraft.js makes them; calls before init (no-ops), init twice; the M60A3 cranked, catching, through N / L / H / R (the range clunks), turning, braking, swimming, lifted off the ground, a stall and a restart, turret power with traverse / elevation and the gyros running up, inside and outside, a camera near / far / absent, the main gun outside and inside (the clangs), loads inside / outside, coax and .50, clicks, hatches (mine, not mine), impacts big / small / default / capped; the M113 (no hydraulics) started and driven, with and without a camera. Synthetic V / fm objects with the game's own TRACK parameters | 183,738 | 100 % | -125.0 dB | done |
| game/js/units/runaway/rwaudio.js | 124 | src/rwaudio.rs | audio/rwaudio.json: made as groundwar.js makes it (out 0.7), 220 frames of a war: the ear every frame (one non-finite, kept out), loops every 0.1 s (striders near / far / out of range, hover tanks charging, both MBT types, non-finite and missing fields, a unit with no type), every event kind and ammo, pen false / true, stumbles, every chirp kind and an unknown one, an event without x, NaN y, NaN v, an infinite `big` (the burst refuses), out of range, loops([]) | 15,446 | 100 % | -137.8 dB | done |

**What the program fills each frame, per new module** (in each Rust file's header, with the field names):
rwaudio.rs `RwUnit` / `RwEvent` from `ngc_war::runaway::sandbox` (`SbUnit`: kind, x y z, `mbt_type`, `Strider::servo`,
`HoverTank::fan` / `charge`, MBT `drive.speed` / `drive.engine`; `SbEvent`) as groundwar.js `sound()` does;
wheeledaudio.rs `WheeledIn` / `WheelIn` / `WheelEv` from `ngc_ground::wheeled::vehiclefm::VehicleSim` (`eng.rpm`,
`eng.running`, `kmh`, `horn`, `spec.*`, `eng.thr` / `boost` / `starter`, `solver.w[1]`, `gear`, `range`, `battery`,
`wheels[i].contact` / `ts.slide` / `ts.slip_v` / `surf` / `depth_w` / `r`, `events`) as motorpool.js `updateAudio`
does; armoraudio.rs `ArmorIn` from `ngc_ground::armor` (`trackfm` `eng.w` / `running` / `load`, `ctl.starter` /
`brake`, `range`, `spr`, `TRACK.SPROCKET_R` / `PITCH`, `load`, `mass`, `out.yaw_rate` / `fwd` / `speed`,
`water.depth`, `pos`; the M60A3's `hyd_p`, `az_rate`, `el_rate`, `gyro`) as armorcraft.js line 847 does.

## 3. The compressor: Chromium's, transcribed (`src/compressor.rs`)

`DynamicsCompressor` (platform/audio/dynamics_compressor.cc / .h) and `DynamicsCompressorHandler::Process`
(modules/webaudio/dynamics_compressor_handler.cc), tag 156.0.8078.47, BSD notice in the file: the static curve with
its exponential knee and the bisection for `k` (`KneeCurve`, `Saturate`, `KAtSlope`, `UpdateStaticCurveParameters`),
the detector average, the 32-frame divisions with their attack / adaptive release (the polynomial through the four
release zones), the `asin` pre-warp and `sin` warp, the makeup gain `fdlibm::powf(1 / Saturate(1, k), 0.6)`, the
pre-delay ring of 1024 frames (256 frames before the first quantum, then `(unsigned)(0.006f * rate)` = 288 at 48
kHz), the metering (`reduction`), the denormal flushes, `TailTime` + `LatencyTime`. The output is always stereo (a
mono input duplicated). The math functions are the ones Chrome calls: `fdlibm::powf` / `asinf` (V8's fdlibm in
double: `ngc_core::jsmath`), the C library's `powf` / `log10f` / `exp` / `sin` (Rust's `f32` / `f64` methods: glibc
on Linux, as Chrome's).

Effect: `compressor` (the infantry's settings on noise bursts) **-26.7 dB -> bit-identical**; a new tape
`compressor-moves` (a mono sine in bursts, threshold ramped, ratio targeted, knee / attack / release set mid-run, the
input stopped: the tail) **-140.4 dB** (worst 4.8e-7 on a 2.23 sample). No other tape uses a compressor.

## 4. What the program asks for

**No sample rate assumed.** Every module makes its buffers and times from `ctx.sample_rate()` (`cueBuffer`, the
noise buffers of Sfx / rwaudio / wheeledaudio / armoraudio / lcmSound / doorSound: the JS's `c.sampleRate`); the
renderer's rate-dependent pieces follow the context's rate (the periodic-wave table size and count, Chromium's 2048 /
4096 / 16384 points; the setTarget discrete time constant; the compressor's pre-delay `(unsigned)(0.006f * rate)`,
its attack / release frames and metering constant; the biquad's Nyquist; frame rounding of starts / stops / grains).
The only literal 48,000s left are in tests, and two Chrome constants that are rates on purpose (the convolver's
calibration rate 44,100 and the analyser's 32,768-frame tail). Checked two ways: the whole A/B rendered at 44.1 kHz
(`AB_SR=44100` for examples/ab.rs; Chrome's `OfflineAudioContext` at the tape's rate): every tape at the same level
as at 48 kHz (table below); tests/program.rs `any_sample_rate`: the UH-1H hover, driven as the program drives it, at
22.05 / 44.1 / 88.2 / 96 kHz is finite and within +0.71 / -0.05 / -0.39 / -0.38 dB of 48 kHz's level.

**A master volume** (`ngc_audio::Volume`, from `AudioCtx::volume()` on the game thread or `Renderer::volume()`):
`vol.set(v)` (linear; negative -> 0, non-finite ignored) at any time from any thread; an `f32` in an atomic, read
once per `Renderer::render` call, glided to per frame with a 10 ms time constant (no click; snapped once within
1e-4: in `f32` the glide alone stalls ~7e-6 short). Applied only to what `render` hands the device: at the default 1
the samples are untouched (tested bit-equal), and `quantum()` (the A/B, the tests) never applies it. Not WebAudio,
not on the tape. Tests: tests/program.rs `master_volume` (untouched at 1; a glide, not a step; exactly a quarter
160 ms after `set(0.25)`; NaN ignored; negative -> 0); tests/realtime.rs still passes (no allocation on the audio
thread).

**A listener-relative gain and pan.** The JS has no general helper: each module scales by its own distance in its own
file (rwaudio `near`, wheeledaudio `far * near`, armoraudio `0.6 min(1, 12 / max(6, d))`, c130audio `dist` and its
fixed engine pans, defence / airlift / lcm / door `k` or `d`), and no pan anywhere but c130audio's engines and the
infantry's (another domain). For the Huey, main.js `hueySound` computes the level: ported as
`ngc_audio::sfx::huey_on(piloted, flying_heli, cam, huey, other_air, playing, alive, stowed)` (lines 1504-1505:
1 / 0 when piloted, else `max(0, 1 - |cam - huey| / 220)` silenced when another aircraft is flown; 0 unless playing,
alive and not stowed); tests/program.rs `huey_level`. The program today passes `on = 1` wherever the camera is: it
should call `huey_on` with the camera and the Huey's position. No pan is invented.

## 5. The A/B, whole (Chrome 156.0.8078.47, headless; difference RMS / signal RMS)

| Tape | First pass | Second pass, 48 kHz | Second pass, 44.1 kHz |
|---|---|---|---|
| buffer-loop | bit-identical | bit-identical | bit-identical |
| buffer-rate | -122.2 dB | **bit-identical** | bit-identical |
| biquad-lowpass / highpass / bandpass / notch | -126.4 / -114.5 / -116.7 / -113.3 | **bit-identical** (all four) | bit-identical |
| biquad-peaking / lowshelf / highshelf / allpass | -114.8 / -120.1 / -108.5 / -113.0 | **bit-identical** (all four) | bit-identical |
| panner | -137.9 | -139.9 | -139.9 |
| waveshaper | -111.7 | -140.9 | -141.0 |
| convolver | -111.4 | -111.4 | -109.5 |
| osc-steady | -140.9 | -140.9 | -140.3 |
| osc-custom | -138.6 | -138.6 | -138.7 |
| osc-fm | -123.7 | -123.7 | -128.5 |
| osc-sine / square / sawtooth / triangle | -84.2 / -79.3 / -77.5 / -83.6 | -140.5 / -140.4 / -140.2 / -140.1 | -140.9 / -140.3 / -140.2 / -140.6 |
| gain-automation | -91.3 | -141.0 | -141.2 |
| constant-source | **-19.0** | -140.4 | -140.3 |
| compressor | **-26.7** | **bit-identical** | bit-identical |
| compressor-moves (new) | | -140.4 | -139.0 |
| sfx-huey | -115.2 | -133.2 | -133.6 |
| sfx-engine / motor / jet / oneshots | -122.7 / -124.1 / -117.0 / -87.0 | -159.2 / -131.3 / -125.3 / -140.9 | -159.2 / -132.9 / -129.6 / -141.4 |
| rotorsound / airsound | -115.3 / -121.7 | -132.8 / -129.9 | -132.8 / -130.4 |
| tomcatsound / sr71sound / c130audio | -82.5 / -95.5 / -118.0 | -122.6 / -132.0 / -127.3 | -121.3 / -133.8 / -127.4 |
| defencesound / airliftaudio (new) | | -135.0 / -143.2 | -135.9 / -143.6 |
| lcmsound / doorsound (new) | | -127.1 / -138.6 | -128.6 / -138.3 |
| rwaudio / wheeledaudio / armoraudio (new) | | -138.0 / -120.5 / -125.1 | -138.7 / -121.7 / -125.9 |

Every loudness envelope equal (0.000 dB mean and max on every tape); the worst sample anywhere 4.8e-7
(compressor-moves, on a 2.23 sample).

**Chrome is not bit-reproducible run to run.** The same tape replayed twice in the same browser
(`AB_DUMP=1`, rwaudio) gives two renderings that differ in 238,748 of 435,456 samples, by -139.1 dB RMS (worst
3.7e-8) from the first frames on, while the native rendering is byte-identical run to run (checked on rwaudio,
armoraudio, wheeledaudio). So the A/B's last ~0.3 dB moves between runs (rwaudio -137.8 / -138.0 / -138.1,
armoraudio -125.0 / -125.1), and differences near -139 dB are at Chrome's own floor. Not investigated further (the
replay's suspend / resume, or threads inside the browser).

**What is left, and where:** the convolver (-111 dB: uniform partitioned convolution in doubles, not Chromium's
`ReverbConvolver` with its float FFT stages; only the infantry, another domain, uses one); the swept modules at -120
to -127 dB (wheeledaudio, tomcatsound, armoraudio, lcmsound, c130audio, sfx-jet: all have oscillators under long
chains of `setTargetAtTime` on frequency; the cause is not isolated: the next step is `ab replay` on one voice at a
time, as was done for the UH-1H);
osc-fm -123.7 (an a-rate frequency input). None is audible (the envelopes are equal).

**Samples of tapes already checked that changed in the renderer this pass:** everything the first pass had (the
timeline, silence and tails, the biquad, the buffer source: section 1, each with its before / after); the compressor
(section 3) changed only the `compressor` tape (no other tape has one). The master volume changes no tape (the A/B
uses `quantum()`; at volume 1 `render()` is unchanged, tested).

# Third pass (branch `ngc/native-audio3` off `ngc/native` 341c2b81): the infantry's sound

### State (rewritten at every commit)

- Done and committed: goal 1 (b870bad5: src/infantryaudio.rs, golden audio/infantryaudio.json, 127,109 values, 7 not
  bit-identical, 1 ulp); A/B scenarios + Chromium's convolution reverb (3f99febd); rustfft's AVX FFTs + Chromium's
  stereo panner (e4cd699e); costs, real-time test, sections 4-5 (9cb1a711); the oscillators' tables on Chrome's FFT
  (190708d2); the wave shaper (4b2bc226); this commit: the findings' A/B tables and the summation-order analysis.
  Goals 1-6 done; every test green, fmt and clippy clean, `node tools/golden/all.mjs audio/` 15/15.
- In progress: nothing.
- Next (for a successor): nothing left that can be matched in the A/B (section 3: every module at its input-order
  floor). The program's wiring (section 4) and the m16 / m60 / m203 decision (section 5) are the orchestrator's.
- Do not trip over: Chrome 156's FFTFrame is rustfft (not PFFFT / FFmpeg); on this CPU its planner is FftPlannerAvx
  (src/rustfft.rs gives those numbers on any CPU). kMaxFftSize is 8192. Bit-exact checks need inputs both renderers
  make bit for bit and one input per node (Chrome's input sum order is a hash set's). The golden is 1 MB
  uncompressed; an unknown weapon is not in it (tests/infantry.rs checks where Chrome throws).

Brief: `docs/ngc1980/native-briefs/audio3.md`. The infantry crate owner's binding: the mailbox, CDX-20261114-034 / -035.

## 1. infantryaudio.js -> `ngc_audio::infantryaudio::InfantryAudio`

| Case (audio/infantryaudio.json) | What it reaches | Values | Bit-identical | Worst |
|---|---|---|---|---|
| uninit | every function before `init()` (no-ops), `init()` twice | 461 | 100 % | 0 |
| shots | each of the six weapons own (0 and 1.5 m) with / without the echo, far (150, 300, 600, 2000 m) with / without, the crack options, the defaults, pans beyond +-1, a three-round burst | 29,945 | 100 % | 0 |
| cracks | defaults, near (the whine), the 1.5 m edge, far, delayed | 1,651 | 100 % | 0 |
| impacts | steel, armour, water, wood, brick, concrete, soil (the default branch), flesh: stop and ricochet; near / far; defaults | 5,594 | 100 % | 0 |
| explosions | near, far with a pan, a dud (size 0.2), defaults, size 2 | 2,185 | 99.954 % | 1 value 1 ulp (`Math.pow`, below) |
| mech | every name of the switch on the M16A1, the M60 / M1911A1 / M203 / M72A2 variants, the default branch (an unknown name, `safeTrigger`, `eject`), weapon undefined | 7,861 | 100 % | 0 |
| footsteps | every surface at a walk; every gait x stance x load (10, 24, 30, 40 kg) on dirt and metal; runs on grass, sand, water, wood; defaults; the nested `gear` | 50,911 | 100 % | 0 |
| gear | `gear()` on its own: defaults, every gait x stance x load (10, 23, 40) | 8,869 | 100 % | 0 |
| aid | every kind and the default branch, `aid()` | 6,019 | 100 % | 0 |
| misc | `swim` (default, 0.35), `rung`, `gasp` | 1,473 | 100 % | 0 |
| body | per frame: at rest, after a sprint (heartbeats, the 1.4 breath), held, shallow, hr just over 150, a second without calls, `held` as numbers | 12,140 | 99.951 % | 6 values 1 ulp (`Math.sin` of the phase) |

Every branch of the JS is reached but these (V8 block coverage of the exporter, `NODE_V8_COVERAGE`): `init`'s
own-context and suspended-context branches (the game always passes its context; ported as the other modules: not), `||
c.destination` (the game always passes `sfx.master`; the Rust takes `None` for it), `_dist` without
`createStereoPanner` (every browser has it), `P = {}` for an unknown weapon (below). Both buffers (the 2 s noise, the
1.6 s stereo response) are compared by their SHA-256: identical.

**The `Math.pow` ulp:** `_dist`'s gain `min(1, 6 / max(6, d)) ** 0.9` at d = 90: Node 22's `Math.pow(0.0666..., 0.9)`
is 0.08740129486931665, `ngc_core::jsmath::pow` (musl's `libm::pow`) one ulp off. V8 computes `Math.pow` with its own
port of fdlibm's `e_pow.c`, not the C library's: a request for ngc-core (report).

**An unknown weapon.** `shot`'s table falls back to `{}`, so every number is NaN: Chrome throws (`TypeError`, the value
is non-finite) at the blast filter's `setValueAtTime(NaN)`, after the distance chain, the source, its buffer, the
filter and its type. The Rust makes those calls and stops there (tests/infantry.rs); the Node recorder does not throw,
so this is not in the golden. The game passes only the six weapons of the table.

**JS defect carried (2):** `_noise` starts its source at a random offset up to 1.5 s into the 2 s noise buffer, which
is not looped: any noise longer than 0.5 s can run out of buffer before its envelope ends and stops there (the
explosion's 1.2 x size s blast and 1.8 s rumble, the M72's 0.9 s backblast, aid's cloth, the M72's report). Chrome and
the renderer both stop the source at the buffer's end; ported as it is (src/infantryaudio.rs, `noise`).

## 2. What the infantry's sound needed of the renderer

### 2a. The convolver: Chromium's convolution reverb (`src/reverb.rs`)

The A/B before showed what was wrong, and it was not precision: own shots at -56.3 dB (singles) and -45.2 dB (the
burst), the difference all in the right channel and starting when the first echo's panner, already connected to the
reverb, began to sound. The first pass's convolver kept an input history per *input* channel; with a mono input (the
own shot's send) it filled only the left history and fed it to both response channels; once a stereo input (an echo's
panner) joined, the right output read a right history that had never seen the mono past, and lost its tail. Chrome
keeps one `ReverbConvolver` per *response* channel, each fed per `Reverb::Process`'s matrix, so the state is per
output and the mono-to-stereo switch costs nothing.

Transcribed from Chromium at tag 156.0.8078.47 (BSD notice in the file): `Reverb` (the matrix for 1, 2, 4 response
channels and 1, 2 input channels; at least two convolvers), `CalculateNormalizationScale` in float (the AVX `Vsvesq`'s
eight-lane sum; the calibration `fdlibm::powf(10, -58 * 0.05f)`; 44100 / rate), `ReverbConvolver` (stages from 128 to
`kMaxFftSize` = 8192 of convolver_handler.cc, each stage's render phase one quantum later, the second convolver one
quantum later again), `ReverbConvolverStage` (the direct first stage of 64 frames, the pre-delay ring and post-delay
from the render phase, the FFT stage's `fft_size / 2` latency taken off), `ReverbAccumulationBuffer`, `FFTConvolver`
(overlap-add), `DirectConvolver` with the AVX `Conv` (products of the reversed kernel summed in float from 0),
`FFTFrame` (`DoFFT`, `DoInverseFFT`, `DoPaddedFFT`, `ScaleFFT`, `Multiply` with `Zvmul` and the packed DC / Nyquist).
`ConvolverHandler`'s output channel count is `clamp(max(input, response), 1, 2)`. Note: Chrome 156 no longer has the
background-thread stages or the input ring of older Chromiums (`ReverbConvolver` is all on the audio thread).

**Chrome 156's FFT is the `rustfft` crate** (third_party/rust/rustfft/v6, 6.4.1, called through
platform/audio/rustfft_ffi.rs: a real FFT of N as a complex FFT of N / 2, packed and unpacked with twiddles `0.5
e^(-2 pi i k / N)` computed in double). `FftPlanner::new()` picks `FftPlannerAvx` on a CPU with AVX and FMA (this
machine: AVX2, AVX-512, FMA), whose f32 plans for the convolver's sizes are `Butterfly64Avx`, `Butterfly128Avx`,
`Butterfly256Avx`, `Butterfly512Avx`, `MixedRadix4xnAvx(256)` (1024), `MixedRadix8xnAvx(256)` (2048),
`MixedRadix8xnAvx(512)` (4096). `src/rustfft.rs` transcribes them from the crate's source (MIT / Apache-2.0, notice
in the file) lane for lane on plain floats: the FMA instructions as `f32::mul_add` (one rounding), the shuffles and
transposes as moves, `xor` with sign masks as negations. Result: **the convolver is bit-identical with Chrome** (new
tapes on inputs both renderers make bit for bit: `convolver-exact`, a 1.6 s normalised stereo response fed mono, then
mono and stereo together, then silence past the tail and again; `convolver-mono`, a mono response of 14,477 frames,
not normalised, nine stages). The old `convolver` tape (an oscillator input, itself -141 dB apart then) went -111.4 ->
-131.8 dB, and to bit-identical once the oscillator was (2c). On a CPU without AVX and FMA, Chrome would plan with its SSE or scalar planner (other roundings); the port
gives the AVX numbers everywhere.

### 2b. The stereo panner: Chromium's (`render.rs`, `Dsp::StereoPanner`)

Every distant sound of the module goes through `_dist`'s panner. Transcribed `StereoPannerHandler::Process` and
`StereoPanner` (stereo_panner.cc): with sample-accurate pan values (automation running) per frame in double with
`fdlibm::cos` / `sin` of `(pan * 0.5 + 0.5) * pi / 2` (mono) or `(pan <= 0 ? pan + 1 : pan) * pi / 2` (stereo), the
products rounded once; with a fixed pan, the gains rounded to float and applied in float (`Vsmul`, `Vsma`). The first
pass used the specification's formula in double on both paths. New tapes on noise: `panner-exact-moving` and
`panner-exact-fixed` (mono into stereo input, pans -1, -0.4, -0, 0, 0.25, 1, a ramp, a target): **bit-identical**.
(The old `panner` tape, on an oscillator, became bit-identical with the oscillators, 2c.)

### 2c. The oscillators' tables: Chromium's, on Chrome's FFT (`src/wave.rs`)

With the convolver and the panner exact, the infantry's limit was the oscillators (`_tone`: the thump, the twang,
the heartbeat, the ricochet), -140 dB on every oscillator tape since the first pass and -124 dB under frequency
modulation. The reading of the tables was already Chromium's; the tables were not: the first pass built them with a
double-precision FFT from the specification's coefficients. Chrome builds them in `PeriodicWaveHandler::
CreateBandLimitedTables` with an `FFTFrame`, i.e. rustfft: per range the coefficients times the table size in float
(the imaginary parts negated), partials above `NumberOfPartialsForRange` (`pow(2, -cents / 1200)` in double into a
float, times N / 2, truncated) and the DC zeroed, the inverse real FFT, the first table's `1 / max |x|` (float) applied
to all; the basic types' coefficients from `GenerateBasicWaveform` in float (`2 / (n * kPiFloat)`). Transcribed
(tag 156.0.8078.47) on the Chrome-exact `FFTFrame` of 2a (rustfft's 8192 plan, `4 x (8 x 256)`, added for the
16,384-point tables above 88.2 kHz). Result: **every oscillator tape bit-identical with Chrome** (osc-sine / square /
sawtooth / triangle under ramps and targets, osc-steady, osc-custom, osc-fm), and with them gain-automation,
constant-source, compressor-moves, the old `convolver` and `panner` tapes, sfx-motor and inf-breath.

### 2d. The wave shaper: Chromium's (`render.rs`, `shape`)

Not the infantry's (voice/radio.js uses it), but the A/B showed it once the oscillators were exact (-143.4 dB):
`WaveShaperCurveValues` is float throughout (`(x + 1) * float(0.5 (N - 1))`, clipped, truncated, `f * (c[i + 1] -
c[i]) + c[i]`) where the port used the specification's formula in double. Transcribed: **bit-identical**. Also its tail
(`SetCurve`): infinite when the curve maps 0 to a non-zero value (the node then never falls silent), else 0.

## 3. The A/B (Chrome 156.0.8078.47, headless; difference RMS / signal RMS)

| Tape (examples/ab.rs `inf-*`) | Before | After 2a / 2b | After 2c |
|---|---|---|---|
| inf-singles: a magazine of 20 single shots, one every 0.48 s, own, with echoes and the reverb | **-56.3 dB** | -138.6 dB | -140.2 dB |
| inf-burst: 30 rounds on automatic, 80 ms apart | **-45.2 dB** | -137.1 dB | -137.9 dB |
| inf-walk-soil: 30 steps on dirt at a walk, 24 kg, the gear | -143.7 dB | -144.2 dB | -147.8 dB |
| inf-walk-deck: 30 steps on a steel deck (`metal`) | -140.1 dB | -139.9 dB | -146.9 dB |
| inf-reload: magazine out, in, slap, bolt release, charge, forward assist, selector | -141.3 dB | -141.3 dB | -152.2 dB |
| inf-breath: a minute after a sprint (heart 185 -> 80, breath 42 -> 15 a minute, held 2 s, the gasp), `body` every 16 ms | -141.6 dB | -141.6 dB | **bit-identical** |

Every loudness envelope equal (0.000 dB mean and max). Each scenario drives the breath every frame, as marine.js does.

**What limits it now: the order in which a node sums its inputs.** Chrome sums a node's inputs in the order of its
`rendering_outputs_`, filled from `outputs_`, a hash set of pointers: neither the connection order nor reproducible;
the renderer sums in connection order, and float addition is not associative. Measured: the whole A/B rendered a
second time natively with every node's inputs summed in the reverse order (a temporary switch in `process`, not
committed) differs from the normal rendering by as much as each tape differs from Chrome: inf-singles -139.2 dB (A/B
-140.2), inf-burst -136.9 (-137.9), inf-walk-deck -145.7 (-146.9), inf-walk-soil -146.9 (-147.8), inf-reload -146.4
(-152.2). The own shot's nine one-shots, its echoes and the reverb all meet in the master bus, which has dozens of
inputs during a burst. Chrome's own run-to-run difference is about -139 dB (second pass, section 5): the same cause,
presumably (not verified).

### The whole A/B after this pass (every tape; second pass's number before the arrow)

| Tape | Second pass | Third pass |
|---|---|---|
| buffer-loop, buffer-rate, the eight biquads, compressor | bit-identical | bit-identical |
| osc-sine / square / sawtooth / triangle | -140.5 / -140.4 / -140.2 / -140.1 | **bit-identical** (all four) |
| osc-steady / osc-custom / osc-fm | -140.9 / -138.6 / -123.7 | **bit-identical** (all three) |
| gain-automation / constant-source / compressor-moves | -141.0 / -140.4 / -140.4 | **bit-identical** (all three) |
| panner / waveshaper / convolver | -139.9 / -140.9 / -111.4 | **bit-identical** (all three) |
| convolver-exact / convolver-mono / panner-exact-moving / panner-exact-fixed (new) | | bit-identical |
| sfx-huey / engine / motor / jet / oneshots | -133.2 / -159.2 / -131.3 / -125.3 / -140.9 | -142.1 / -171.7 / **bit-identical** / -134.6 / -143.9 |
| rotorsound / airsound | -132.8 / -129.9 | -140.5 / -137.2 |
| tomcatsound / sr71sound / c130audio | -122.6 / -132.0 / -127.3 | -133.0 / -139.1 / -128.0 |
| defencesound / airliftaudio / lcmsound / doorsound | -135.0 / -143.2 / -127.1 / -138.6 | -144.7 / -147.2 / -130.0 / -142.0 |
| rwaudio / wheeledaudio / armoraudio | -138.0 / -120.5 / -125.1 | -140.0 / -141.1 / -136.7 |

(waveshaper measured after 2d; the rest in one run after 2c.) **Every module that is not bit-identical sits at its
summation-order floor**, measured as above (native reversed against native normal, dB): c130audio -129.0 (A/B
-128.0), lcmsound -130.0 (-130.0), tomcatsound -132.2 (-133.0), sfx-jet -134.6 (-134.6), armoraudio -136.2 (-136.7),
airsound -136.3 (-137.2), sr71sound -137.9 (-139.1), rwaudio -138.7 (-140.0), wheeledaudio -139.8 (-141.1),
rotorsound -140.3 (-140.5), doorsound -141.2 (-142.0), sfx-huey -142.2 (-142.1), sfx-oneshots -143.2 (-143.9),
defencesound -144.2 (-144.7), airliftaudio -145.6 (-147.2), sfx-engine -170.7 (-171.7). c130audio, the worst, has a
low-pass summing nine stereo panners (its four engines' two voices each and the wind): reversing only those 13
connections gives -129.0 dB by itself. This answers the second pass's "Next" item 1 (the -120 to -127 dB modules
isolated): it was the oscillators' tables, and what is left is the input order, which cannot be matched (Chrome's
order is a hash set's).

## 4. For the program's agent: wiring the infantry's sound

**Built once and kept** (marine.js `A()`, line 170): when the player first needs it and both `sfx.ctx` and
`sfx.master` exist, `let mut inf = InfantryAudio::new(sfx.master); inf.init(sfx.ctx.as_mut().unwrap());` and keep it
for the rest of the run (across frames, deaths, vehicles: the JS never drops it; its breath voice runs for ever, its
`last_heart` carries over, its one-shots finish on their own). It connects to `sfx.master`, not to the device. The
context is the program's realtime one (`record = false`; `c.random` given a generator: `init` draws `2 rate + 2
floor(1.6 rate)` values from it, the one-shots draw more; not the Marine's combat RNG). motorpool.js makes a second,
separate instance for the vehicles' guns (`infAudio()`, line 44): a second bus, compressor and reverb (the JS does
that; sharing one would be a departure). No mute on leaving the body exists in the JS (CDX-034): any is the program's
departure.

**The calls** (CDX-20261114-034 / -035 is the binding, event by event and in order; `c` is `sfx.ctx.as_mut().unwrap()`):

| Event (ngc-infantry) | Call |
|---|---|
| `MarineSim` shot | `inf.shot(c, &ShotIn { weapon: &e.weapon, dist: 0.0, pan: 0.0, crack: None, echo: true })` |
| impact | `inf.impact(c, &e.material, hypot3(e.xyz - S.eye), 0.0, &e.result)` |
| hit (a figure) | `inf.impact(c, "flesh", hypot3(e.hit.point - S.eye), 0.0, "stop")` |
| explode | `inf.explosion(c, hypot3(e.xyz - S.eye), 0.0, if e.info.dud { 0.2 } else { 1.0 })` |
| crack | `inf.crack(c, e.miss, 0.0)`; incomingCracks (once per round, marked): `inf.crack(c, distance, 0.0)` |
| drop / swap | `inf.mech(c, "drop", "M16A1")` / `inf.mech(c, "chargeFwd", "M1911A1")` |
| wpn | `inf.mech(c, MECH[ev.e], &e.weapon)` (CDX-034's list; `safeTrigger` -> `"click"`; unmapped: nothing) |
| body.ev.footstep | `inf.footstep(c, floor_surface(...), &ev.gait, ev.load, &ev.stance)` (it calls `gear` itself: never again) |
| body.ev.stance / bipod | `inf.mech(c, "stance", "M16A1")` / `inf.mech(c, "bipod", "M16A1")` |
| body.ev.breath, `!hold && gasp` | `inf.gasp(c)` |
| walker.ev.rung | `inf.footstep(c, "metal", "walk", 10.0, "stand"); inf.rung(c)` |
| medical treatStart | `inf.aid(c, &e.action)` |
| resupply accepted | `inf.mech(c, "magIn", "M16A1")` |
| grenade: pin, spoon, smoke, detonation | `mech("pin")`, `mech("click")`, `mech("pin")`, `inf.explosion(c, d, 0.0, if wet { 0.4 } else { 1.0 })` |
| swim stroke | `inf.swim(c, if hypot2(W.vx, W.vz) > 0.15 { 1.0 } else { 0.35 })` |
| every rendered frame (`Mr.render(exists = true)`) | `inf.body(c, &BodyIn { phase, depth, rate, held, hr })` from the soldier's state: `breathPhase`, `breathDepth`, `breathRate`, `holdBreath` (truthy), `hr` (ngc-infantry's soldier.rs keeps them in its state object, read with `get` / `flag`) |

The JS's default arguments are the caller's in Rust: `CRACK_MISS` (3), `DEFAULT_DIST` (50), `DEFAULT_LOAD` (20) and
the strings `"M16A1"`, `"grass"`, `"walk"`, `"stand"`, `"stop"`, `"dress"` (the module's header lists them). `ShotIn`
keeps the JS's `||` and `!== false`: an empty weapon is the M16A1, a NaN distance or pan is 0. Departure from
CDX-034's proposed signature: `shot` and `body` take typed structs (`ShotIn`, `CrackIn`, `BodyIn`) instead of
`&serde_json::Value` (no JSON on the game thread every frame; CDX-034 allowed it). Everything else is as proposed
(`new(Option<Node>)`, `init(&mut self, c)`, the methods `&self` with `c` first, `body(&mut self, ...)`).

**What it costs** (examples/infantry_cost.rs, release build, this machine with six other agents' builds running:
load average 1.6-1.9; the renderer pulled in 10 ms device blocks of 480 frames at 48 kHz on the same thread):

| On the game thread, a call | Time |
|---|---|
| `shot`, own (blast, body, thump, the action, the reverb send, two echoes: 9 one-shots) | 44 us |
| `shot` of an M60 at 250 m with a crack | 24 us |
| `impact` steel at 40 m with a ricochet | 15 us |
| `explosion` at 60 m | 13 us |
| `footstep` (dirt, run, 30 kg, with the gear) | 17 us |
| `mech("magIn")` | 9 us |
| `aid("dress")` | 17 us |
| `body` (two `setTargetAtTime`, a heartbeat now and then) | 0.4 us |
| once: `AudioCtx::with_renderer` (the basic waves' 4 x 36 tables, Chrome's FFT) / `InfantryAudio::init` (the noise, the response, the reverb's 2 x 25 stages and their kernels' FFTs) | 4.5 ms / 16.1 ms (measured with the workspace's tests running: load 3.4) |

| On the audio thread, a 10 ms block (480 frames) | Worst | Mean | Most nodes alive |
|---|---|---|---|
| idle (the breath; the reverb silenced after its tail) | 1.03 ms | 0.28 ms | 18 |
| a magazine on automatic (30 rounds 80 ms apart) and 3 s of tails | 2.04 ms | 0.83 ms | 245 |
| thirty shots in one game frame (all their echoes alive at once) and 3 s of tails | 4.20 ms | 0.77 ms | 794 |

So thirty shots' echoes at once fit in a 10 ms buffer at 48 kHz with 2.4 times to spare on this machine under this
load; the convolution (two convolvers of 25 stages) is the steady part of the cost while anything feeds it. 794 nodes
is under `Limits::default()`'s 1,024 node slots: **a program that lets more than about 35 own shots overlap (or
shares the context with heavy vehicle sound) should raise `Limits::nodes`**. tests/realtime.rs
`infantry_never_allocates_on_the_audio_thread` (a magazine, impacts, footsteps, the breath every frame, on its own
audio thread): no allocation or free there, 35x real time in the test profile, the one-shots given back (14 nodes left).

## 5. The war's Marines are silent: m16 / m60 / m203 (a departure to decide, not made)

groundsim.js's weapons fire with `ammo: 'm16'` (rifle and auto), `'m60'` (the MG) and `'m203'` (the grenade launcher)
(groundsim.js lines 53-56), and so do the rich Marines; rwaudio.js's `shot` switch (lines 102-111) knows `xm7`,
`needle`, `rifle`, `mg`, `law`, `tankgun` / `mbt120` / `mbt125`, `coil120`, and nothing else, so in the JS and in the
port (`rwaudio.rs`, unchanged) a Marine's shot makes no sound at any range. For them to be heard, the program would
pass `RwEvent { ammo: Some("rifle"), .. }` for `m16` and `"mg"` for `m60` (both as rwaudio already sounds the other
side's small arms: a band-passed noise burst from 2 kHz / 1.6 kHz with, for the MG, a 140 Hz thump; 500 m range, level
by distance as for every war sound). For the M203 there is no ammo of rwaudio's that fits: `law` is a rocket's 0.7 s
roar, wrong for a 40 mm grenade's soft pop; the faithful sound is this module's: `InfantryAudio::shot` with `weapon:
"M203"` is a weak blast (0.45), a 500 Hz body, a 140 Hz thump and the 380 -> 160 Hz "bloop", at the Marine's distance
and pan (late by distance / 340, dulled and quieter, with the echo). Two ways: remap `m203` -> `law` in rwaudio (wrong
sound, one bus), or send the war's M203s to an `InfantryAudio` (a third instance, or the player's; through its
compressor and reverb, a different mix from the rest of the war). The remaps are departures from the JS (where the
Marines are silent); the orchestrator decides. A cheaper middle way for M16 / M60 too: the same `InfantryAudio::shot`
with `weapon: "M16A1"` / `"M60"` and the distance, which gives the Marines the player's own guns' sound (crack and echo
included) at the cost of 9 one-shots a round (see section 4's costs: a squad on automatic is hundreds of nodes).

## 6. Requests, JS defects carried, not verified (third pass)

**Requests.** ngc-core: `jsmath::pow` should be V8's `Math.pow`; it is musl's `libm::pow`, which differs by one ulp
at least at `pow(0.06666666666666667, 0.9)` (Node 22: 0.08740129486931665; the explosions case's one non-identical
value). The fix is a port of the routine V8 uses (believed to be its fdlibm `e_pow.c` port, `base::ieee754::pow`; not
checked against V8's source in this pass): `pub fn pow(x: f64, y: f64) -> f64` unchanged in signature. Workspace:
none new (`ngc-audio` in `[workspace.dependencies]` for the program, asked by the first pass, still stands). No
request of ngc-infantry or ngc-radio: the module takes plain arguments.

**JS defects carried:** `_noise`'s random start offset into a non-looped 2 s buffer can cut noises longer than 0.5 s
short (section 1). Not a defect, but worth knowing: `impact('flesh')` sounds as soil (the default branch).

**Not verified:** nobody has listened to any of it (the A/B compares numbers with Chrome, not with ears); the costs were
measured on this machine only, with other agents' builds running (load average 1.6-3.4); rustfft's planner choices
were read from its source and confirmed only through the A/B on this CPU (AVX2 + FMA), not on a CPU without FMA
(where Chrome would plan differently and the port would still give the AVX numbers); the ngc-infantry field names in
section 4 were read from soldier.rs's state keys, not compiled against.
