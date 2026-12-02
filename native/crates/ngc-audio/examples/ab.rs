//! The renderer's side of tools/audio-ab.mjs: test tapes, one or a few node kinds each, made on an offline context
//! and rendered here. For each tape it writes `<name>.replay.json` (the calls with the buffers' samples, and the
//! number of frames) and `<name>.f32` (the rendered left channel then the right, little-endian `f32`).
//!
//!   cd native && cargo run -j 6 --release -p ngc-audio --example ab -- /tmp/ab [name-filter]
//!   CHROME_PATH=<chrome> node tools/audio-ab.mjs /tmp/ab
//!   cargo run ... --example ab -- replay <tape.replay.json> /tmp/ab <name>   # a tape edited by hand, rendered here
use ngc_audio::offline::Offline;
use ngc_audio::{AudioCtx, Node};
use ngc_core::rng::Mulberry32;
use std::io::Write;

/// The rate the tapes are rendered at: 48 kHz, or `AB_SR` (to check that nothing assumes 48 kHz: the program runs at
/// the device's rate).
fn sr() -> f64 {
    std::env::var("AB_SR").ok().and_then(|s| s.parse().ok()).unwrap_or(48000.0)
}
/// a "game frame" in these scripts: 6 quanta (16 ms)
const STEP: u64 = 768;

fn noise_buffer(c: &mut AudioCtx, seed: u32, seconds: f64) -> ngc_audio::Buffer {
    let len = (sr() * seconds) as u32;
    let b = c.create_buffer(1, len, sr());
    let mut r = Mulberry32::new(seed);
    for v in c.channel_data_mut(b, 0) {
        *v = (r.next_f64() * 2.0 - 1.0) as f32;
    }
    b
}

fn looped_noise(c: &mut AudioCtx, b: ngc_audio::Buffer, offset: f64) -> Node {
    let s = c.create_buffer_source();
    c.set_buffer(s, Some(b));
    c.set_loop(s, true);
    c.start_offset(s, 0.0, offset);
    s
}

type Script = fn(&mut Offline) -> u64;

fn tapes() -> Vec<(&'static str, Script)> {
    vec![
        ("osc-sine", |o| osc_sweep(o, "sine")),
        ("osc-square", |o| osc_sweep(o, "square")),
        ("osc-sawtooth", |o| osc_sweep(o, "sawtooth")),
        ("osc-triangle", |o| osc_sweep(o, "triangle")),
        ("osc-steady", osc_steady),
        ("osc-custom", osc_custom),
        ("osc-fm", osc_fm),
        ("buffer-loop", buffer_loop),
        ("buffer-rate", buffer_rate),
        ("biquad-lowpass", |o| biquad(o, "lowpass")),
        ("biquad-highpass", |o| biquad(o, "highpass")),
        ("biquad-bandpass", |o| biquad(o, "bandpass")),
        ("biquad-notch", |o| biquad(o, "notch")),
        ("biquad-peaking", |o| biquad(o, "peaking")),
        ("biquad-lowshelf", |o| biquad(o, "lowshelf")),
        ("biquad-highshelf", |o| biquad(o, "highshelf")),
        ("biquad-allpass", |o| biquad(o, "allpass")),
        ("gain-automation", gain_automation),
        ("panner", panner),
        ("constant-source", constant),
        ("waveshaper", waveshaper),
        ("compressor", compressor),
        ("compressor-moves", compressor_moves),
        ("convolver", convolver),
        ("convolver-exact", convolver_exact),
        ("convolver-mono", convolver_mono),
        ("panner-exact-moving", |o| panner_exact(o, true)),
        ("panner-exact-fixed", |o| panner_exact(o, false)),
    ]
}

/// An oscillator swept 40 Hz -> 9 kHz and back with ramps and targets (every band-limited table is crossed).
fn osc_sweep(o: &mut Offline, ty: &str) -> u64 {
    let c = &mut o.ctx;
    let (osc, g, dest) = (c.create_oscillator(), c.create_gain(), c.destination());
    c.set_type(osc, ty);
    c.set_value(g.gain(), 0.3);
    c.connect(osc, g);
    c.connect(g, dest);
    c.set_value(osc.frequency(), 40.0);
    c.start(osc);
    c.exponential_ramp_to_value_at_time(osc.frequency(), 9000.0, 1.0);
    o.to(48000);
    let c = &mut o.ctx;
    c.set_target_at_time(osc.frequency(), 60.0, c.current_time(), 0.15);
    o.to(48000 + 38400);
    let c = &mut o.ctx;
    c.linear_ramp_to_value_at_time(osc.frequency(), 3000.0, c.current_time() + 0.3);
    c.stop_at(osc, c.current_time() + 0.4);
    96000 + 9600
}

/// Each basic type and the slap wave at fixed frequencies, one after another (no automation: the tables and the
/// interpolation alone).
fn osc_steady(o: &mut Offline) -> u64 {
    let mut f = 0;
    for (k, ty) in ["sine", "square", "sawtooth", "triangle", "custom"].into_iter().enumerate() {
        for (j, hz) in [7.0, 10.8, 100.0, 1000.0, 5000.0, 15000.0].into_iter().enumerate() {
            f = ((k * 6 + j) * 9600) as u64;
            o.to(f);
            let c = &mut o.ctx;
            let (osc, g, dest) = (c.create_oscillator(), c.create_gain(), c.destination());
            if ty == "custom" {
                let n = 24;
                let mut re = vec![0.0f32; n];
                for (k, r) in re.iter_mut().enumerate().skip(1) {
                    *r = (ngc_core::jsmath::exp(-(k as f64) * 0.13) * if k % 2 == 1 { 1.0 } else { 0.85 }) as f32;
                }
                let w = c.create_periodic_wave(&re, &vec![0.0f32; n], Some(false));
                c.set_periodic_wave(osc, w);
            } else {
                c.set_type(osc, ty);
            }
            c.set_value(osc.frequency(), hz);
            c.set_value(g.gain(), 0.3);
            c.connect(osc, g);
            c.connect(g, dest);
            let t = c.current_time();
            c.start(osc);
            c.stop_at(osc, t + 0.2);
        }
    }
    f + 9600
}

/// The UH-1H's slap envelope: the pulse train as a PeriodicWave (audio.js hueyInit), at the blade passage rate,
/// gating a gain on a band of noise.
fn osc_custom(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let n = 24;
    let mut re = vec![0.0f32; n];
    let im = vec![0.0f32; n];
    for (k, r) in re.iter_mut().enumerate().skip(1) {
        *r = (ngc_core::jsmath::exp(-(k as f64) * 0.13) * if k % 2 == 1 { 1.0 } else { 0.85 }) as f32;
    }
    let w = c.create_periodic_wave(&re, &im, Some(false));
    let (osc, g, dest) = (c.create_oscillator(), c.create_gain(), c.destination());
    c.set_periodic_wave(osc, w);
    c.set_value(g.gain(), 0.4);
    c.connect(osc, g);
    c.connect(g, dest);
    c.set_value(osc.frequency(), 10.8);
    c.start(osc);
    let mut f = 0;
    for k in 0..60 {
        f = k * STEP;
        o.to(f);
        let c = &mut o.ctx;
        let t = c.current_time();
        c.set_target_at_time(osc.frequency(), 10.8 + (k as f64 * 0.2).sin() * 4.0 + k as f64 * 3.0, t, 0.06);
    }
    f + 9600
}

/// Frequency modulation through a param connection (the AIM-9 growl: an LFO through a gain into a frequency).
fn osc_fm(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let (osc, lfo, lg, g, dest) =
        (c.create_oscillator(), c.create_oscillator(), c.create_gain(), c.create_gain(), c.destination());
    c.set_type(osc, "triangle");
    c.set_value(lfo.frequency(), 11.0);
    c.set_value(lg.gain(), 120.0);
    c.connect(lfo, lg);
    c.connect_param(lg, osc.frequency());
    c.set_value(osc.frequency(), 420.0);
    c.set_value(g.gain(), 0.3);
    c.connect(osc, g);
    c.connect(g, dest);
    c.start(osc);
    c.start(lfo);
    o.to(24576);
    let c = &mut o.ctx;
    c.set_target_at_time(lg.gain(), 0.0, c.current_time(), 0.02);
    c.set_target_at_time(osc.frequency(), 1250.0, c.current_time(), 0.02);
    48000
}

/// Looped noise from a buffer (offsets of a fraction of a frame), as audio.js plays its noise.
fn buffer_loop(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let b = noise_buffer(c, 7, 0.25);
    let dest = c.destination();
    let s1 = looped_noise(c, b, 0.123456789);
    let g1 = c.create_gain();
    c.set_value(g1.gain(), 0.3);
    c.connect(s1, g1);
    c.connect(g1, dest);
    o.to(3840);
    let c = &mut o.ctx;
    let s2 = looped_noise(c, b, 0.2499);
    c.connect(s2, g1);
    c.stop_at(s2, c.current_time() + 0.3);
    36000 / 128 * 128
}

/// A one-shot buffer at playback rates other than 1 (linear interpolation), ending by itself.
fn buffer_rate(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let b = c.create_buffer(1, 4800, sr());
    for (i, v) in c.channel_data_mut(b, 0).iter_mut().enumerate() {
        *v = ((i as f64 * 0.05).sin() * 0.5) as f32;
    }
    let dest = c.destination();
    let s = c.create_buffer_source();
    c.set_buffer(s, Some(b));
    c.set_value(s.playback_rate(), 0.73);
    c.connect(s, dest);
    c.start(s);
    o.to(2560);
    let c = &mut o.ctx;
    c.set_target_at_time(s.playback_rate(), 1.6, c.current_time(), 0.01);
    let s2 = c.create_buffer_source();
    c.set_buffer(s2, Some(b));
    c.set_loop(s2, true);
    c.set_value(s2.playback_rate(), 1.37);
    c.connect(s2, dest);
    c.start_offset(s2, c.current_time(), 0.01);
    c.stop_at(s2, c.current_time() + 0.25);
    19200
}

/// Noise through a filter whose frequency, Q and gain move every 16 ms (setTargetAtTime, as the game drives them).
fn biquad(o: &mut Offline, ty: &str) -> u64 {
    let c = &mut o.ctx;
    let b = noise_buffer(c, 11, 1.0);
    let dest = c.destination();
    let s = looped_noise(c, b, 0.0);
    let (f, g) = (c.create_biquad_filter(), c.create_gain());
    c.set_type(f, ty);
    c.set_value(f.frequency(), 300.0);
    c.set_value(f.Q(), 2.0);
    c.set_value(f.gain(), 6.0);
    c.set_value(g.gain(), 0.25);
    c.connect(s, f);
    c.connect(f, g);
    c.connect(g, dest);
    let mut fr = 0;
    for k in 0..50u64 {
        fr = k * STEP;
        o.to(fr);
        let c = &mut o.ctx;
        let t = c.current_time();
        let x = k as f64 / 50.0;
        c.set_target_at_time(f.frequency(), 120.0 * (1.0 + 60.0 * x * x), t, 0.06);
        c.set_target_at_time(f.Q(), 0.7 + 8.0 * x, t, 0.06);
        c.set_target_at_time(f.gain(), -12.0 + 24.0 * x, t, 0.06);
        if k == 30 {
            c.set_value(f.detune(), 300.0);
        }
    }
    fr + 4608
}

/// Every automation call on a gain: setValueAtTime, both ramps, a chain of targets, a cancel, the value setter.
fn gain_automation(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let (osc, g, dest) = (c.create_oscillator(), c.create_gain(), c.destination());
    c.set_value(osc.frequency(), 220.0);
    c.connect(osc, g);
    c.connect(g, dest);
    c.start(osc);
    let gp = g.gain();
    c.set_value_at_time(gp, 0.0, 0.0);
    c.linear_ramp_to_value_at_time(gp, 0.8, 0.1);
    c.exponential_ramp_to_value_at_time(gp, 0.05, 0.3);
    c.set_value_at_time(gp, 0.3, 0.35);
    c.set_target_at_time(gp, 0.9, 0.4, 0.05);
    o.to(24576);
    let c = &mut o.ctx;
    for k in 0..20u64 {
        let t = c.current_time() + k as f64 * 0.016;
        c.set_target_at_time(gp, if k % 2 == 0 { 0.1 } else { 0.7 }, t, 0.03);
    }
    o.to(30720);
    let c = &mut o.ctx;
    c.cancel_scheduled_values(gp, c.current_time() + 0.05);
    o.to(38400);
    let c = &mut o.ctx;
    c.set_value(gp, 0.5);
    c.set_target_at_time(gp, 0.2, c.current_time() + 0.05, 0.1);
    c.linear_ramp_to_value_at_time(gp, 0.6, c.current_time() + 0.2);
    o.to(43008);
    let c = &mut o.ctx;
    c.exponential_ramp_to_value_at_time(gp, 0.001, c.current_time() + 0.1);
    57600
}

/// The stereo panner's equal-power law, mono and stereo inputs, pan automated.
fn panner(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let (osc, p1, p2, p3, dest) = (
        c.create_oscillator(),
        c.create_stereo_panner(),
        c.create_stereo_panner(),
        c.create_stereo_panner(),
        c.destination(),
    );
    let g = c.create_gain();
    c.set_value(g.gain(), 0.3);
    c.set_value(osc.frequency(), 330.0);
    c.connect(osc, g);
    c.connect(g, p1);
    c.set_value(p1.pan(), -1.0);
    c.linear_ramp_to_value_at_time(p1.pan(), 1.0, 0.5);
    c.connect(p1, p2); // a stereo input
    c.set_value(p2.pan(), 0.6);
    c.set_target_at_time(p2.pan(), -0.7, 0.25, 0.1);
    c.connect(p2, dest);
    c.connect(g, p3);
    c.set_value(p3.pan(), 0.3);
    c.connect(p3, dest);
    c.start(osc);
    48000
}

/// A constant source into a gain's param and into the output (audio-rate modulation of a gain).
fn constant(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let (osc, g, k, dest) = (c.create_oscillator(), c.create_gain(), c.create_constant_source(), c.destination());
    c.set_type(osc, "square");
    c.set_value(osc.frequency(), 50.0);
    c.set_value(g.gain(), 0.0);
    c.set_value(k.offset(), 0.5);
    c.connect_param(k, g.gain());
    c.connect(osc, g);
    c.connect(g, dest);
    c.start(osc);
    c.start_at(k, 0.05);
    c.stop_at(k, 0.4);
    c.linear_ramp_to_value_at_time(k.offset(), 0.1, 0.3);
    38400
}

/// A wave shaper (the radio's saturation idiom: a tanh curve).
fn waveshaper(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let (osc, ws, g, dest) = (c.create_oscillator(), c.create_wave_shaper(), c.create_gain(), c.destination());
    let curve: Vec<f32> = (0..1024).map(|i| ((i as f64 / 511.5 - 1.0) * 3.0).tanh() as f32).collect();
    c.set_curve(ws, Some(&curve));
    c.set_value(osc.frequency(), 200.0);
    c.set_value(g.gain(), 0.3);
    c.connect(osc, ws);
    c.connect(ws, g);
    c.connect(g, dest);
    c.start(osc);
    c.exponential_ramp_to_value_at_time(osc.frequency(), 2000.0, 0.5);
    28800
}

/// The infantry's master compressor settings on bursts of noise.
fn compressor(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let b = noise_buffer(c, 5, 1.0);
    let dest = c.destination();
    let s = looped_noise(c, b, 0.0);
    let (g, comp) = (c.create_gain(), c.create_dynamics_compressor());
    c.set_value(comp.threshold(), -14.0);
    c.set_value(comp.ratio(), 6.0);
    c.set_value(comp.attack(), 0.002);
    c.set_value(comp.release(), 0.15);
    c.connect(s, g);
    c.connect(g, comp);
    c.connect(comp, dest);
    let gp = g.gain();
    c.set_value_at_time(gp, 0.05, 0.0);
    for k in 0..4 {
        let t = 0.1 + k as f64 * 0.2;
        c.set_value_at_time(gp, 0.9, t);
        c.exponential_ramp_to_value_at_time(gp, 0.05, t + 0.15);
    }
    48000
}

/// The compressor on a mono input (a sine in bursts), every parameter moved (a ramp on the threshold, a target on
/// the ratio, the knee, attack and release set mid-run), the input stopped (the tail and its silencing).
fn compressor_moves(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let dest = c.destination();
    let (osc, g, comp) = (c.create_oscillator(), c.create_gain(), c.create_dynamics_compressor());
    c.set_value(osc.frequency(), 220.0);
    c.connect(osc, g);
    c.connect(g, comp);
    c.connect(comp, dest);
    let gp = g.gain();
    c.set_value_at_time(gp, 0.02, 0.0);
    for k in 0..6 {
        let t = 0.05 + k as f64 * 0.25;
        c.set_value_at_time(gp, 1.2, t);
        c.linear_ramp_to_value_at_time(gp, 0.02, t + 0.12);
    }
    c.set_value_at_time(comp.threshold(), -40.0, 0.0);
    c.linear_ramp_to_value_at_time(comp.threshold(), -10.0, 1.2);
    c.set_target_at_time(comp.ratio(), 20.0, 0.4, 0.2);
    c.set_value_at_time(comp.knee(), 5.0, 0.6);
    c.set_value_at_time(comp.attack(), 0.05, 0.8);
    c.set_value_at_time(comp.release(), 0.6, 1.0);
    c.start(osc);
    c.stop_at(osc, 1.6);
    3 * 48000
}

/// The infantry's outdoor reverb: a decaying noise impulse (1.6 s, stereo) on a short burst.
fn convolver(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let rl = (sr() * 1.6) as u32;
    let ir = c.create_buffer(2, rl, sr());
    let mut r = Mulberry32::new(3);
    for ch in 0..2 {
        for (i, v) in c.channel_data_mut(ir, ch).iter_mut().enumerate() {
            let t = i as f64 / sr();
            *v = ((r.next_f64() * 2.0 - 1.0) * (-t * 3.2).exp() * if t < 0.04 { t / 0.04 } else { 1.0 } * 0.6) as f32;
        }
    }
    let dest = c.destination();
    let (osc, g, cv) = (c.create_oscillator(), c.create_gain(), c.create_convolver());
    c.set_buffer(cv, Some(ir));
    c.set_value(osc.frequency(), 440.0);
    c.connect(osc, g);
    c.connect(g, cv);
    c.connect(cv, dest);
    c.set_value_at_time(g.gain(), 0.0, 0.0);
    c.set_value_at_time(g.gain(), 0.5, 0.05);
    c.set_value_at_time(g.gain(), 0.0, 0.1);
    c.start(osc);
    76800
}

/// The convolver on an input Chrome and the renderer make bit for bit (looped noise through gains set on quantum
/// boundaries): a 1.6 s stereo response like the infantry's, fed mono, then mono and stereo (a stereo noise buffer)
/// together, then silence (the tail and the silencing), then again; 3 s past the response's length.
fn convolver_exact(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let rl = (sr() * 1.6) as u32;
    let ir = c.create_buffer(2, rl, sr());
    let mut r = Mulberry32::new(5);
    for ch in 0..2 {
        for (i, v) in c.channel_data_mut(ir, ch).iter_mut().enumerate() {
            let t = i as f64 / sr();
            *v = ((r.next_f64() * 2.0 - 1.0) * (-t * 3.2).exp() * if t < 0.04 { t / 0.04 } else { 1.0 } * 0.6) as f32;
        }
    }
    let b = noise_buffer(c, 11, 0.5);
    let dest = c.destination();
    let cv = c.create_convolver();
    c.set_buffer(cv, Some(ir));
    c.connect(cv, dest);
    let s1 = looped_noise(c, b, 0.0);
    let g1 = c.create_gain();
    c.set_value(g1.gain(), 0.0);
    c.connect(s1, g1);
    c.connect(g1, cv);
    let b2 = c.create_buffer(2, (sr() * 0.5) as u32, sr());
    let mut r2 = Mulberry32::new(17);
    for ch in 0..2 {
        for v in c.channel_data_mut(b2, ch) {
            *v = (r2.next_f64() * 2.0 - 1.0) as f32;
        }
    }
    let s2 = looped_noise(c, b2, 0.25);
    let g2 = c.create_gain();
    c.set_value(g2.gain(), 0.0);
    c.connect(s2, g2);
    c.connect(g2, cv);
    let q = |t: f64| (t * sr() / 128.0).round() * 128.0 / sr();
    c.set_value_at_time(g1.gain(), 0.4, q(0.05));
    c.set_value_at_time(g1.gain(), 0.0, q(0.2));
    c.set_value_at_time(g2.gain(), 0.3, q(0.6));
    c.set_value_at_time(g1.gain(), 0.2, q(0.7));
    c.set_value_at_time(g1.gain(), 0.0, q(0.9));
    c.set_value_at_time(g2.gain(), 0.0, q(1.0));
    c.set_value_at_time(g1.gain(), 0.5, q(4.0));
    c.set_value_at_time(g1.gain(), 0.0, q(4.1));
    (sr() * 7.0) as u64
}

/// The stereo panner on looped noise (an input both renderers make bit for bit), one chain into the destination (a
/// node with several inputs sums them in an order Chrome does not fix): a mono-input panner into a stereo-input one;
/// `moving`: a ramp and a target (Chrome's per-frame double path), else fixed pans (its float path), stepping through
/// -1, -0.4, -0, 0, 0.25, 1 every 0.1 s.
fn panner_exact(o: &mut Offline, moving: bool) -> u64 {
    let c = &mut o.ctx;
    let b = noise_buffer(c, 21, 0.5);
    let dest = c.destination();
    let s1 = looped_noise(c, b, 0.0);
    let g = c.create_gain();
    c.set_value(g.gain(), 0.3);
    c.connect(s1, g);
    let (p, p2) = (c.create_stereo_panner(), c.create_stereo_panner());
    c.connect(g, p);
    c.connect(p, p2);
    c.connect(p2, dest);
    if moving {
        c.set_value(p.pan(), -1.0);
        c.linear_ramp_to_value_at_time(p.pan(), 0.9, 0.5);
        c.set_value(p2.pan(), 0.6);
        c.set_target_at_time(p2.pan(), -0.5, 0.25, 0.1);
    } else {
        let q = |t: f64| (t * sr() / 128.0).round() * 128.0 / sr();
        for (k, pv) in [-1.0, -0.4, -0.0, 0.0, 0.25, 1.0].into_iter().enumerate() {
            c.set_value_at_time(p.pan(), pv, q(k as f64 * 0.1));
            c.set_value_at_time(p2.pan(), -pv * 0.7, q(k as f64 * 0.1 + 0.05));
        }
    }
    48000
}

/// A mono response (the 1 -> 1 path), mono input, not normalised.
fn convolver_mono(o: &mut Offline) -> u64 {
    let c = &mut o.ctx;
    let rl = (sr() * 0.3) as u32 + 77;
    let ir = c.create_buffer(1, rl, sr());
    let mut r = Mulberry32::new(9);
    for (i, v) in c.channel_data_mut(ir, 0).iter_mut().enumerate() {
        *v = ((r.next_f64() * 2.0 - 1.0) * (-(i as f64) / 3000.0).exp() * 0.2) as f32;
    }
    let b = noise_buffer(c, 13, 0.5);
    let dest = c.destination();
    let cv = c.create_convolver();
    c.set_normalize(cv, false);
    c.set_buffer(cv, Some(ir));
    c.connect(cv, dest);
    let s1 = looped_noise(c, b, 0.0);
    let g1 = c.create_gain();
    c.set_value(g1.gain(), 0.0);
    c.connect(s1, g1);
    c.connect(g1, cv);
    let q = |t: f64| (t * sr() / 128.0).round() * 128.0 / sr();
    c.set_value_at_time(g1.gain(), 0.3, q(0.1));
    c.set_value_at_time(g1.gain(), 0.0, q(0.5));
    (sr() * 1.5) as u64
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("replay") {
        let tape: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&args[2]).unwrap()).unwrap();
        let dir = std::path::PathBuf::from(&args[3]);
        let mut o = Offline::new(tape["sampleRate"].as_f64().unwrap());
        replay(&mut o, &tape);
        let frames = tape["frames"].as_u64().unwrap();
        o.to(frames);
        write(&dir, &args[4], &o.ctx, &o.out, &o.r, frames);
        return;
    }
    let dir = std::path::PathBuf::from(args.get(1).expect("usage: ab <out dir> [filter]"));
    let filter = args.get(2).cloned().unwrap_or_default();
    std::fs::create_dir_all(&dir).unwrap();
    for (name, script) in tapes() {
        if !name.contains(&filter) {
            continue;
        }
        let mut o = Offline::new(sr());
        let frames = script(&mut o);
        let frames = frames.div_ceil(128) * 128;
        o.to(frames);
        write(&dir, name, &o.ctx, &o.out, &o.r, frames);
    }
    // the aircraft modules on their golden scripts
    type Step = Box<dyn FnMut(&mut ngc_audio::sfx::Sfx, &str, &[serde_json::Value])>;
    let mods: Vec<(&str, Step)> = vec![
        ("rotorsound", {
            let mut m = ngc_audio::rotorsound::RotorSound::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("airsound", {
            let mut m = ngc_audio::airsound::AirSound::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("tomcatsound", {
            let mut m = ngc_audio::tomcatsound::TomcatSound::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("sr71sound", {
            let mut m = ngc_audio::sr71sound::Sr71Sound::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("c130audio", {
            let mut m = ngc_audio::c130audio::C130Audio::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        // the second pass's modules
        ("defencesound", {
            let mut m = ngc_audio::defencesound::DefenceSound::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("airliftaudio", {
            let mut m = ngc_audio::airliftaudio::AirliftAudio::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("lcmsound", {
            let mut m = ngc_audio::lcmsound::LcmScript::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("doorsound", Box::new(ngc_audio::doorsound::script_step)),
        ("rwaudio", {
            let mut m = ngc_audio::rwaudio::RwScript::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("wheeledaudio", {
            let mut m = ngc_audio::wheeledaudio::WheeledScript::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
        ("armoraudio", {
            let mut m = ngc_audio::armoraudio::ArmorScript::new();
            Box::new(move |s, f, a| m.script_step(s, f, a))
        }),
    ];
    for (mname, mut step) in mods {
        if !mname.contains(&filter) {
            continue;
        }
        let g = ngc_golden::Golden::load(&format!("audio/{mname}.json"));
        let case = g.cases().next().unwrap();
        let seed = case["input"]["seed"].as_u64().unwrap() as u32;
        run_steps(&dir, mname, case["input"]["steps"].as_array().unwrap(), seed, &mut *step);
    }
    // the infantry's scenarios (built here, in the golden's step form)
    for (name, steps) in infantry_scenarios() {
        if !name.contains(&filter) {
            continue;
        }
        let mut m = ngc_audio::infantryaudio::InfantryScript::new();
        run_steps(&dir, &name, &steps, 19800411, &mut |s, f, a| m.script_step(s, f, a));
    }
    // the ported audio.js on its golden scripts (tools/golden/audio/sfx.mjs): the UH-1H first
    let g = ngc_golden::Golden::load("audio/sfx.json");
    for case in g.cases() {
        let cname = case["name"].as_str().unwrap();
        let name = format!("sfx-{cname}");
        if cname.starts_with("cueBuffer") || !name.contains(&filter) {
            continue;
        }
        let seed = case["input"]["seed"].as_u64().unwrap() as u32;
        let (ctx, mut r) = AudioCtx::with_renderer(sr(), ngc_audio::Limits::default(), false);
        let mut ctx = Some(ctx);
        let mut sfx = ngc_audio::sfx::Sfx::new();
        let mut out = [Vec::new(), Vec::new()];
        let mut render_to = |r: &mut ngc_audio::Renderer, sfx: &mut ngc_audio::sfx::Sfx, frame: u64| {
            while r.frame() < frame {
                let q = r.quantum();
                out[0].extend_from_slice(&q[0]);
                out[1].extend_from_slice(&q[1]);
                if let Some(c) = sfx.ctx.as_mut() {
                    c.poll();
                }
            }
        };
        let steps = case["input"]["steps"].as_array().unwrap();
        for s in steps {
            render_to(&mut r, &mut sfx, s["frame"].as_u64().unwrap());
            sfx.script_step(s, &mut || {
                let mut c = ctx.take().unwrap();
                let mut rng = Mulberry32::new(seed);
                c.random = Box::new(move || rng.next_f64());
                c
            });
        }
        let frames = steps.last().unwrap()["frame"].as_u64().unwrap() + 48000;
        let frames = frames.div_ceil(128) * 128;
        render_to(&mut r, &mut sfx, frames);
        write(&dir, &name, sfx.ctx.as_ref().unwrap(), &out, &r, frames);
    }
}

/// Run a module's script (steps `{ frame, fn, args }`, `sfx.*` on Sfx, the rest on `step`) on a realtime-shaped
/// pair, rendering up to each step's frame, then one second more; write the tape and the rendering.
fn run_steps(
    dir: &std::path::Path,
    mname: &str,
    steps: &[serde_json::Value],
    seed: u32,
    step: &mut dyn FnMut(&mut ngc_audio::sfx::Sfx, &str, &[serde_json::Value]),
) {
    let (ctx, mut r) = AudioCtx::with_renderer(sr(), ngc_audio::Limits::default(), false);
    let mut ctx = Some(ctx);
    let mut sfx = ngc_audio::sfx::Sfx::new();
    let mut out = [Vec::new(), Vec::new()];
    for s in steps {
        let frame = s["frame"].as_u64().unwrap();
        while r.frame() < frame {
            let q = r.quantum();
            out[0].extend_from_slice(&q[0]);
            out[1].extend_from_slice(&q[1]);
            if let Some(c) = sfx.ctx.as_mut() {
                c.poll();
            }
        }
        let f = s["fn"].as_str().unwrap();
        if let Some(m) = f.strip_prefix("sfx.") {
            let mut s2 = s.clone();
            s2["fn"] = serde_json::json!(m);
            sfx.script_step(&s2, &mut || {
                let mut c = ctx.take().unwrap();
                let mut rng = Mulberry32::new(seed);
                c.random = Box::new(move || rng.next_f64());
                c
            });
            continue;
        }
        if let Some(c) = sfx.ctx.as_mut() {
            c.set_frame(frame);
        }
        sfx.run_timers();
        let a = s.get("args").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
        step(&mut sfx, f, &a);
    }
    let frames = (steps.last().unwrap()["frame"].as_u64().unwrap() + 48000).div_ceil(128) * 128;
    while r.frame() < frames {
        let q = r.quantum();
        out[0].extend_from_slice(&q[0]);
        out[1].extend_from_slice(&q[1]);
    }
    write(dir, mname, sfx.ctx.as_ref().unwrap(), &out, &r, frames);
}

pub fn write(
    dir: &std::path::Path,
    name: &str,
    ctx: &AudioCtx,
    out: &[Vec<f32>; 2],
    r: &ngc_audio::Renderer,
    frames: u64,
) {
    let mut j = ctx.tape().to_replay_json();
    j["frames"] = serde_json::json!(frames);
    std::fs::write(dir.join(format!("{name}.replay.json")), serde_json::to_string(&j).unwrap()).unwrap();
    let mut f = std::fs::File::create(dir.join(format!("{name}.f32"))).unwrap();
    for ch in out {
        let bytes: Vec<u8> = ch[..frames as usize].iter().flat_map(|v| v.to_le_bytes()).collect();
        f.write_all(&bytes).unwrap();
    }
    println!("{name}: {frames} frames, {} calls, {} nodes live at the end", ctx.tape().calls.len(), r.live_nodes());
}

/// Make the calls of a replay tape (the form `Tape::to_replay_json` writes) on an offline context, each at its time:
/// the native side of an A/B for a tape edited by hand (`ab replay <tape.replay.json> <out dir> <name>`).
fn replay(o: &mut Offline, tape: &serde_json::Value) {
    use ngc_audio::{Buffer, Node, ParamName, Wave};
    let pn = |s: &serde_json::Value| -> ParamName {
        match s.as_str().unwrap() {
            "gain" => ParamName::Gain,
            "frequency" => ParamName::Frequency,
            "detune" => ParamName::Detune,
            "Q" => ParamName::Q,
            "playbackRate" => ParamName::PlaybackRate,
            "pan" => ParamName::Pan,
            "offset" => ParamName::Offset,
            "threshold" => ParamName::Threshold,
            "knee" => ParamName::Knee,
            "ratio" => ParamName::Ratio,
            "attack" => ParamName::Attack,
            "release" => ParamName::Release,
            p => panic!("param {p}"),
        }
    };
    let f = |v: &serde_json::Value| v.as_f64().unwrap_or(f64::NAN);
    let sr = tape["sampleRate"].as_f64().unwrap();
    for call in tape["calls"].as_array().unwrap() {
        let a = call.as_array().unwrap();
        let frame = (f(&a[0]) * sr).round() as u64;
        if frame > o.r.frame() {
            o.to(frame);
        }
        let c = &mut o.ctx;
        let name = a[1].as_str().unwrap();
        let id = |i: usize| Node(a[i].as_u64().unwrap() as u32);
        match name {
            "createBuffer" => {
                let b = c.create_buffer(a[3].as_u64().unwrap() as u32, a[4].as_u64().unwrap() as u32, f(&a[5]));
                let data = &tape["buffers"][b.0 as usize]["data"];
                for (ch, d) in data.as_array().unwrap().iter().enumerate() {
                    for (i, v) in d.as_array().unwrap().iter().enumerate() {
                        c.channel_data_mut(b, ch)[i] = f(v) as f32;
                    }
                }
            }
            "createPeriodicWave" => {
                let v32 = |v: &serde_json::Value| v.as_array().unwrap().iter().map(|x| f(x) as f32).collect::<Vec<_>>();
                let w = c.create_periodic_wave(&v32(&a[3]), &v32(&a[4]), a[5].as_bool());
                assert_eq!(w, Wave(a[2].as_u64().unwrap() as u32));
            }
            "set" => {
                let n = id(2);
                match a[3].as_str().unwrap() {
                    "type" => c.set_type(n, a[4].as_str().unwrap()),
                    "loop" => c.set_loop(n, a[4].as_bool().unwrap()),
                    "loopStart" => c.set_loop_start(n, f(&a[4])),
                    "loopEnd" => c.set_loop_end(n, f(&a[4])),
                    "buffer" => c.set_buffer(n, a[4].as_u64().map(|b| Buffer(b as u32))),
                    "fftSize" => c.set_fft_size(n, f(&a[4])),
                    "normalize" => c.set_normalize(n, a[4].as_bool().unwrap()),
                    "oversample" => c.set_oversample(n, a[4].as_str().unwrap()),
                    "onended" => c.set_onended(n, !a[4].is_null()),
                    "curve" => {
                        let cv: Option<Vec<f32>> = a[4].as_array().map(|v| v.iter().map(|x| f(x) as f32).collect());
                        c.set_curve(n, cv.as_deref())
                    }
                    s => panic!("set {s}"),
                }
            }
            "value" => c.set_value(id(2).param(pn(&a[3])), f(&a[4])),
            "setValueAtTime" => c.set_value_at_time(id(2).param(pn(&a[3])), f(&a[4]), f(&a[5])),
            "linearRampToValueAtTime" => c.linear_ramp_to_value_at_time(id(2).param(pn(&a[3])), f(&a[4]), f(&a[5])),
            "exponentialRampToValueAtTime" => {
                c.exponential_ramp_to_value_at_time(id(2).param(pn(&a[3])), f(&a[4]), f(&a[5]))
            }
            "setTargetAtTime" => c.set_target_at_time(id(2).param(pn(&a[3])), f(&a[4]), f(&a[5]), f(&a[6])),
            "cancelScheduledValues" => c.cancel_scheduled_values(id(2).param(pn(&a[3])), f(&a[4])),
            "connect" if a.len() == 4 => c.connect(id(2), id(3)),
            "connect" => c.connect_param(id(2), id(3).param(pn(&a[4]))),
            "disconnect" if a.len() == 3 => c.disconnect(id(2)),
            "disconnect" if a.len() == 4 => c.disconnect_from(id(2), id(3)),
            "disconnect" => c.disconnect_param(id(2), id(3).param(pn(&a[4]))),
            "start" => {
                let args: Vec<f64> = a[3..].iter().map(f).collect();
                c.start_args(id(2), &args)
            }
            "stop" => {
                let args: Vec<f64> = a[3..].iter().map(f).collect();
                c.stop_args(id(2), &args)
            }
            "setPeriodicWave" => c.set_periodic_wave(id(2), Wave(a[3].as_u64().unwrap() as u32)),
            factory => {
                let kind = ngc_audio::Kind::from_factory(factory).unwrap_or_else(|| panic!("call {factory}"));
                let n = match kind {
                    ngc_audio::Kind::Gain => c.create_gain(),
                    ngc_audio::Kind::Biquad => c.create_biquad_filter(),
                    ngc_audio::Kind::Oscillator => c.create_oscillator(),
                    ngc_audio::Kind::BufferSource => c.create_buffer_source(),
                    ngc_audio::Kind::StereoPanner => c.create_stereo_panner(),
                    ngc_audio::Kind::ConstantSource => c.create_constant_source(),
                    ngc_audio::Kind::Compressor => c.create_dynamics_compressor(),
                    ngc_audio::Kind::Convolver => c.create_convolver(),
                    ngc_audio::Kind::WaveShaper => c.create_wave_shaper(),
                    ngc_audio::Kind::Analyser => c.create_analyser(),
                    ngc_audio::Kind::Destination => unreachable!(),
                };
                assert_eq!(n, id(2));
            }
        }
    }
}

/// The infantry's A/B scenarios (game/js/units/infantry/infantryaudio.js as marine.js drives it), in the golden's
/// step form: a magazine of single shots, a magazine on automatic, a walk on soil and one on a steel deck, a reload,
/// a minute of breathing after a sprint. The breath (`body`) is called every game frame in each, as marine.js does.
fn infantry_scenarios() -> Vec<(String, Vec<serde_json::Value>)> {
    use serde_json::json;
    let head = || {
        vec![
            json!({ "frame": 0, "fn": "sfx.init" }),
            json!({ "frame": 0, "fn": "make" }),
            json!({ "frame": STEP, "fn": "init" }),
        ]
    };
    // `n` game frames of breathing from frame `f0` (phase advanced as the rate says), `b(i)` gives depth, rate, held, hr
    let breath = |steps: &mut Vec<serde_json::Value>,
                  f0: u64,
                  n: u64,
                  ph: &mut f64,
                  b: &dyn Fn(u64) -> (f64, f64, bool, f64)| {
        for i in 0..n {
            let (depth, rate, held, hr) = b(i);
            *ph += 2.0 * std::f64::consts::PI * rate / 60.0 * 0.016;
            steps.push(json!({ "frame": f0 + i * STEP, "fn": "body", "args": [{ "phase": *ph, "depth": depth, "rate": rate, "held": held, "hr": hr }] }));
        }
    };
    let rest = |_| (0.45, 15.0, false, 75.0);
    let sort = |mut v: Vec<serde_json::Value>| {
        v.sort_by_key(|s| s["frame"].as_u64().unwrap());
        v
    };
    let mut out = Vec::new();
    // a magazine of single shots: 20 rounds, one every 0.48 s
    {
        let (mut s, mut ph) = (head(), 0.0);
        breath(&mut s, 2 * STEP, 640, &mut ph, &rest);
        for i in 0..20 {
            s.push(json!({ "frame": (10 + i * 30) * STEP, "fn": "shot", "args": [{ "weapon": "M16A1", "dist": 0 }] }));
        }
        out.push(("inf-singles".to_string(), sort(s)));
    }
    // a magazine on automatic: 30 rounds 80 ms apart (750 a minute), then the echoes die
    {
        let (mut s, mut ph) = (head(), 0.0);
        breath(&mut s, 2 * STEP, 260, &mut ph, &rest);
        for i in 0..30 {
            s.push(json!({ "frame": (10 + i * 5) * STEP, "fn": "shot", "args": [{ "weapon": "M16A1", "dist": 0 }] }));
        }
        out.push(("inf-burst".to_string(), sort(s)));
    }
    // walks: a step every 0.32 s (20 frames) for 10 s, the gear's rattle with each, on soil and on a steel deck
    for (name, surface) in [("inf-walk-soil", "dirt"), ("inf-walk-deck", "metal")] {
        let (mut s, mut ph) = (head(), 0.0);
        breath(&mut s, 2 * STEP, 640, &mut ph, &|_| (0.55, 18.0, false, 95.0));
        for i in 0..30 {
            s.push(json!({ "frame": (10 + i * 20) * STEP, "fn": "footstep", "args": [surface, "walk", 24, "stand"] }));
        }
        out.push((name.to_string(), sort(s)));
    }
    // a reload (FM 23-9: magazine out, a fresh one in and tapped, the bolt released), then a press check
    {
        let (mut s, mut ph) = (head(), 0.0);
        breath(&mut s, 2 * STEP, 260, &mut ph, &rest);
        for (f, name) in [
            (10, "magOut"),
            (60, "magIn"),
            (75, "slap"),
            (100, "boltRelease"),
            (140, "chargeBack"),
            (160, "chargeFwd"),
            (175, "fa"),
            (200, "selector"),
        ] {
            s.push(json!({ "frame": f * STEP, "fn": "mech", "args": [name, "M16A1"] }));
        }
        out.push(("inf-reload".to_string(), sort(s)));
    }
    // a minute of breathing after a sprint: the heart from 185 to 80, the breath from 42 a minute to 15, deep to
    // easy, held for two seconds at 20 s, then the gasp
    {
        let (mut s, mut ph) = (head(), 0.0);
        let n = 3750; // 60 s of 16 ms frames
        breath(&mut s, 2 * STEP, n, &mut ph, &|i| {
            let k = i as f64 / n as f64;
            let held = (1250..1375).contains(&i);
            (0.95 - 0.5 * k, 42.0 - 27.0 * k, held, 185.0 - 105.0 * k)
        });
        s.push(json!({ "frame": (2 + 1375) * STEP, "fn": "gasp" }));
        out.push(("inf-breath".to_string(), sort(s)));
    }
    out
}
