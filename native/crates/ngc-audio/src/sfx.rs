//! `game/js/audio.js` (class `Sfx`): the game's sound effects on one context and master bus. The cue buffers, the
//! generic engine, the UH-1H's rotor and turbine (`huey_init` / `huey`), the ground vehicles' motor, the one-shots
//! (blips, noise bursts, booms, cues), the Hornet's jet, seeker and gun. Each method makes the JS's calls, with the
//! JS's arguments, in the JS's order (golden: tools/golden/audio/sfx.mjs).
//!
//! Left out: `routeSink` (picks an output device by its label: the program's audio device is its own business) and
//! `betty` (the warning voice goes to the voice engine or the browser's speech synthesis: another agent's domain).
//!
//! **What the program calls each frame for the UH-1H** (main.js `hueySound`): `sfx.run_timers()`, then
//! `sfx.huey(&HueyIn { nr: h.rpm(), n1: h.n1, load: h.thrust / (h.mass() * 9.81), torque: h.torque, vib: h.vib,
//! horn, inside, spd: hypot(h.vel.x, h.vel.z), on })` with `h` the `ngc_air::huey::HueySim`; `horn` is heli.js's
//! `SY.horn` (power on, the LOW RPM AUDIO switch on, `h.rpm() * 324` between 30 and 300, and not landed with the
//! collective below 0.05), `inside` is the cockpit view, `on` the volume (1 flying it; 0 when stowed, dead or
//! another craft is flown; `max(0, 1 - distance / 220)` for a parked Huey heard from outside). `sfx.engine(0)` when
//! the Huey is gone or swapped out.

use crate::{AudioCtx, Buffer, Node};
use ngc_core::jsmath as m;
use serde_json::Value;
use std::collections::HashMap;
use std::f64::consts::PI;

/// `CUES`: duration and cooldown (s) of the authored cues.
fn cue_spec(kind: &str) -> (f64, f64) {
    match kind {
        "ui" => (0.045, 0.025),
        "refuel" => (0.44, 0.65),
        "hit" => (0.22, 0.06),
        _ => panic!("cue {kind:?}"),
    }
}

/// `cueBuffer(c, kind)`: a short mechanical cue synthesised once at the context's rate (a seeded LCG's noise, its
/// lowpass, decaying sines). Pure arithmetic: the samples are compared with the JS's value by value.
pub fn cue_buffer(c: &mut AudioCtx, kind: &str) -> Buffer {
    let (duration, _) = cue_spec(kind);
    let sr = c.sample_rate();
    let b = c.create_buffer(1, (sr * duration).ceil() as u32, sr);
    let len = c.buffer_length(b) as usize;
    let d = c.channel_data_mut(b, 0);
    let low_a = 1.0 - m::exp(-2.0 * PI * 360.0 / sr);
    let mut seed: f64 = 0x1980 as f64;
    let mut low = 0.0;
    for (i, di) in d.iter_mut().enumerate().take(len) {
        let t = i as f64 / sr;
        seed = m::to_uint32(m::imul(m::to_int32(seed), 1664525) as f64 + 1013904223.0) as f64;
        let white = seed / 2147483648.0 - 1.0;
        low += low_a * (white - low);
        let v = if kind == "ui" {
            // a dry switch detent, with a smaller contact closing behind it
            let contact = if t >= 0.011 { 0.45 * m::exp(-(t - 0.011) / 0.004) } else { 0.0 };
            0.17 * (white - low) * (m::exp(-t / 0.006) + contact)
                + 0.06 * m::sin(2.0 * PI * 1600.0 * t) * m::exp(-t / 0.008)
        } else if kind == "refuel" {
            // service valve / extinguisher hiss, low pump hum, closing latch
            let flow = m::min(1.0, t / 0.012) * m::exp(-t / 0.13);
            let latch = if t >= 0.32 { m::exp(-(t - 0.32) / 0.008) } else { 0.0 };
            0.11 * (white - low) * flow
                + 0.045 * m::sin(2.0 * PI * 92.0 * t) * flow
                + 0.09 * (white - low) * (m::exp(-t / 0.008) + latch)
        } else {
            // a compact impact crack and body thud; also used for a player's injury feedback
            0.28 * white * m::exp(-t / 0.012)
                + 0.42 * low * m::exp(-t / 0.07)
                + 0.18 * m::sin(2.0 * PI * 92.0 * t) * m::exp(-t / 0.065)
                + 0.06 * m::sin(2.0 * PI * 830.0 * t) * m::exp(-t / 0.028)
        };
        // Soft boundaries prevent discontinuities, including at a non-integer sample-count duration.
        *di = (v * m::min(m::min(1.0, t / 0.0005), (len as f64 - 1.0 - i as f64) / (sr * 0.008))) as f32;
    }
    b
}

/// The UH-1H's inputs (`huey(o)`). `on` is the JS's `o.on` as a number (main.js passes a volume; a boolean is 1 / 0,
/// the JS's own `typeof o.on === 'number' ? o.on : o.on ? 1 : 0`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HueyIn {
    /// rotor speed / 100 % (`H.rpm`)
    pub nr: f64,
    /// gas producer speed, 0..1 (`H.n1`)
    pub n1: f64,
    /// rotor thrust / weight
    pub load: f64,
    /// engine torque, psi
    pub torque: f64,
    /// vibration 0..1 (turns, flares, blade-vortex interaction)
    pub vib: f64,
    /// the low rotor rpm horn
    pub horn: bool,
    /// in the cockpit
    pub inside: bool,
    /// ground speed, m/s
    pub spd: f64,
    /// volume (0 = silent)
    pub on: f64,
}

/// The listener-relative level of the UH-1H, as main.js `hueySound(piloted)` computes `o.on` (lines 1504-1505): the
/// JS's only listener helper for the Huey (it has no pan; each other module scales by its own distance, in its own
/// file). `piloted`: the player flies the Huey (then `flying_heli`, `G.craft === 'heli'`, gives 1, else 0); otherwise
/// a parked Huey heard from outside, `max(0, 1 - |camera - huey| / 220)` (three.js `distanceTo`), silenced when
/// another aircraft is flown (`other_air`). `playing` (`G.state === 'play'`), `alive` (the Huey's craft alive) and
/// not `stowed`, else 0.
#[allow(clippy::too_many_arguments)]
pub fn huey_on(
    piloted: bool,
    flying_heli: bool,
    cam: [f64; 3],
    huey: [f64; 3],
    other_air: bool,
    playing: bool,
    alive: bool,
    stowed: bool,
) -> f64 {
    let vol = if piloted {
        if flying_heli { 1.0 } else { 0.0 }
    } else {
        // Vector3.distanceTo: sqrt(dx * dx + dy * dy + dz * dz)
        let (dx, dy, dz) = (cam[0] - huey[0], cam[1] - huey[1], cam[2] - huey[2]);
        m::max(0.0, 1.0 - (dx * dx + dy * dy + dz * dz).sqrt() / 220.0) * if other_air { 0.0 } else { 1.0 }
    };
    if playing && alive && !stowed { vol } else { 0.0 }
}

/// A ground vehicle's motor (`motor(o)`): `None` is a field the JS leaves undefined (`o.rpm || 0` and the like).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotorIn {
    pub rpm: Option<f64>,
    pub load: Option<f64>,
    pub cyl: Option<f64>,
    pub on: Option<f64>,
    pub inside: bool,
}

/// `a || b` for a number that may be undefined: `b` when `a` is undefined, 0 or NaN.
fn or(a: Option<f64>, b: f64) -> f64 {
    match a {
        Some(v) if v != 0.0 && !v.is_nan() => v,
        _ => b,
    }
}

struct HueyNodes {
    slap_f: Node,
    slap_g: Node,
    slap_l: Node,
    slap_d: Node,
    th_g: Node,
    th_d: Node,
    wh: Node,
    wh_f: Node,
    wh_g: Node,
    wh2: Node,
    wh2_g: Node,
    ex_f: Node,
    ex_g: Node,
    wi_f: Node,
    wi_g: Node,
    tr: Node,
    tr_g: Node,
    horn: Node,
    horn_g: Node,
    muff: Node,
    g: Node,
}

struct MotorNodes {
    osc: Node,
    osc_g: Node,
    nf: Node,
    ng: Node,
    f: Node,
    g: Node,
}

struct JetNodes {
    roar_f: Node,
    roar: Node,
    ab: Node,
    wind_f: Node,
    wind: Node,
    whine: Node,
    whine_f: Node,
    whine_g: Node,
    muff: Node,
    sk: Node,
    sk_lfo_g: Node,
    sk_g: Node,
}

/// A `setTimeout` the JS made: what the callback does (the sound modules' callbacks all play one of these).
#[derive(Clone, Copy, Debug)]
pub enum Timer {
    /// `blip(f0, f1, dur, type, vol)`
    Blip(f64, f64, f64, &'static str, f64),
    /// `noiseBurst(f0, f1, dur, vol)`
    NoiseBurst(f64, f64, f64, f64),
}

/// `class Sfx`. See the module's notes.
pub struct Sfx {
    pub ctx: Option<AudioCtx>,
    cue_buffers: HashMap<&'static str, Buffer>,
    cue_at: HashMap<&'static str, f64>,
    /// the shared 2 s of white noise
    pub noise: Option<Buffer>,
    /// the master bus (other sound modules connect to it)
    pub master: Option<Node>,
    tap: Option<Node>,
    eng_f: Option<Node>,
    eng_g: Option<Node>,
    h: Option<HueyNodes>,
    mo: Option<MotorNodes>,
    j: Option<JetNodes>,
    gun: Option<(Node, Node)>,
    al: Option<f64>,
    timers: Vec<(f64, Timer)>,
}

impl Default for Sfx {
    fn default() -> Self {
        Self::new()
    }
}

impl Sfx {
    pub fn new() -> Sfx {
        Sfx {
            ctx: None,
            cue_buffers: HashMap::new(),
            cue_at: HashMap::new(),
            noise: None,
            master: None,
            tap: None,
            eng_f: None,
            eng_g: None,
            h: None,
            mo: None,
            j: None,
            gun: None,
            al: None,
            timers: Vec::new(),
        }
    }

    /// `init()`: on the first call, makes the context (`new_ctx`: the JS's `new AudioContext()`), the noise buffer,
    /// the master bus with its analyser tap, and the generic engine's filtered noise. Later calls do nothing (the
    /// JS resumes a suspended context; this one is never suspended).
    pub fn init(&mut self, new_ctx: impl FnOnce() -> AudioCtx) {
        if self.ctx.is_some() {
            return;
        }
        let mut c = new_ctx();
        let sr = c.sample_rate();
        let len = sr * 2.0;
        let b = c.create_buffer(1, len as u32, sr);
        for i in 0..len as usize {
            let r = (c.random)();
            c.channel_data_mut(b, 0)[i] = (r * 2.0 - 1.0) as f32;
        }
        self.noise = Some(b);
        let master = c.create_gain();
        c.set_value(master.gain(), 0.5);
        let dest = c.destination();
        c.connect(master, dest);
        // a tap on the master bus so the ?xrlog AUDIO line can say whether the game is actually making samples
        let tap = c.create_analyser();
        c.set_fft_size(tap, 2048.0);
        c.connect(master, tap);
        // (this.routeSink(): not ported, see the module's notes)
        let src = c.create_buffer_source();
        c.set_buffer(src, Some(b));
        c.set_loop(src, true);
        let eng_f = c.create_biquad_filter();
        c.set_type(eng_f, "lowpass");
        c.set_value(eng_f.frequency(), 200.0);
        let eng_g = c.create_gain();
        c.set_value(eng_g.gain(), 0.0);
        c.connect(src, eng_f);
        c.connect(eng_f, eng_g);
        c.connect(eng_g, master);
        c.start(src);
        c.release(src);
        self.master = Some(master);
        self.tap = Some(tap);
        self.eng_f = Some(eng_f);
        self.eng_g = Some(eng_g);
        self.ctx = Some(c);
    }

    /// `peak()`: the peak of the last ~43 ms on the master bus (0 = silence).
    pub fn peak(&self) -> f64 {
        match (&self.ctx, self.tap) {
            (Some(c), Some(tap)) => c.analyser_peak(tap),
            _ => 0.0,
        }
    }

    /// Run the `setTimeout` callbacks that are due (the program calls this once a frame, before the frame's sounds).
    pub fn run_timers(&mut self) {
        let Some(now) = self.ctx.as_ref().map(|c| c.current_time()) else { return };
        let mut i = 0;
        while i < self.timers.len() {
            if self.timers[i].0 <= now {
                let (_, tm) = self.timers.remove(i);
                match tm {
                    Timer::Blip(f0, f1, dur, ty, vol) => self.blip(f0, f1, dur, ty, vol),
                    Timer::NoiseBurst(f0, f1, dur, vol) => self.noise_burst(f0, f1, dur, vol),
                }
            } else {
                i += 1;
            }
        }
    }
    /// `setTimeout(callback, ms)`: due at the context's time now plus `ms`; run by [`Sfx::run_timers`].
    pub fn set_timeout(&mut self, tm: Timer, ms: f64) {
        let now = self.ctx.as_ref().map_or(0.0, |c| c.current_time());
        self.timers.push((now + ms / 1000.0, tm));
    }

    /// `engine(l)`: the generic engine level (0 = the helicopter is gone / swapped out).
    pub fn engine(&mut self, l: f64) {
        let Some(c) = self.ctx.as_mut() else { return };
        let t = c.current_time();
        let (eng_g, eng_f) = (self.eng_g.unwrap(), self.eng_f.unwrap());
        c.set_target_at_time(eng_g.gain(), l * 0.35, t, 0.05);
        c.set_target_at_time(eng_f.frequency(), 180.0 + l * 600.0, t, 0.05);
        // `!l`: 0 or NaN
        if l == 0.0 || l.is_nan() {
            if let Some(h) = &self.h {
                c.set_target_at_time(h.g.gain(), 0.0, t, 0.08);
            }
        }
    }

    // ---------------------------------------------------------------- HUEY
    /// `hueyInit()`: the blade slap (a noise band pulsed at the blade passage rate by a pulse-train periodic wave),
    /// the low "wop", the T53's whine and its high harmonic, exhaust roar, wind, the tail rotor's buzz, the low rotor
    /// rpm horn; all through a lowpass that muffles them in the cockpit.
    pub fn huey_init(&mut self) {
        if self.ctx.is_none() || self.h.is_some() {
            return;
        }
        let noise_buf = self.noise.unwrap();
        let master = self.master.unwrap();
        let c = self.ctx.as_mut().unwrap();
        let noise = |c: &mut AudioCtx, ty: &str, f: f64, q: f64| -> Node {
            let s = c.create_buffer_source();
            c.set_buffer(s, Some(noise_buf));
            c.set_loop(s, true);
            let fl = c.create_biquad_filter();
            c.set_type(fl, ty);
            c.set_value(fl.frequency(), f);
            if q != 0.0 {
                c.set_value(fl.Q(), q);
            }
            c.connect(s, fl);
            let r = (c.random)();
            c.start_offset(s, 0.0, r);
            c.release(s);
            fl
        };
        // a sharp pulse train (period = one blade passage) as a periodic wave: the slap envelope
        let n = 24;
        let mut re = vec![0.0f32; n];
        let im = vec![0.0f32; n];
        for k in 1..n {
            re[k] = (m::exp(-(k as f64) * 0.13) * if k % 2 != 0 { 1.0 } else { 0.85 }) as f32;
        }
        let pulse = c.create_periodic_wave(&re, &im, Some(false));
        let slap_f = noise(c, "bandpass", 260.0, 1.1);
        let slap_g = c.create_gain();
        c.set_value(slap_g.gain(), 0.0);
        c.connect(slap_f, slap_g);
        let slap_l = c.create_oscillator();
        c.set_periodic_wave(slap_l, pulse);
        let slap_d = c.create_gain();
        c.set_value(slap_d.gain(), 0.0);
        c.connect(slap_l, slap_d);
        c.connect_param(slap_d, slap_g.gain());
        let th_f = noise(c, "lowpass", 90.0, 0.0);
        let th_g = c.create_gain();
        c.set_value(th_g.gain(), 0.0);
        c.connect(th_f, th_g); // the low "wop"
        let th_d = c.create_gain();
        c.set_value(th_d.gain(), 0.0);
        c.connect(slap_l, th_d);
        c.connect_param(th_d, th_g.gain());
        let wh = c.create_oscillator();
        c.set_type(wh, "sawtooth");
        let wh_f = c.create_biquad_filter();
        c.set_type(wh_f, "bandpass");
        c.set_value(wh_f.Q(), 9.0);
        let wh_g = c.create_gain();
        c.set_value(wh_g.gain(), 0.0);
        c.connect(wh, wh_f);
        c.connect(wh_f, wh_g);
        let wh2 = c.create_oscillator();
        c.set_type(wh2, "sine");
        let wh2_g = c.create_gain();
        c.set_value(wh2_g.gain(), 0.0);
        c.connect(wh2, wh2_g);
        let ex_f = noise(c, "lowpass", 400.0, 0.0);
        let ex_g = c.create_gain();
        c.set_value(ex_g.gain(), 0.0);
        c.connect(ex_f, ex_g);
        let wi_f = noise(c, "highpass", 900.0, 0.0);
        let wi_g = c.create_gain();
        c.set_value(wi_g.gain(), 0.0);
        c.connect(wi_f, wi_g);
        // ngc/hornethuey: the tail rotor's buzz, 2 blades x 5.123 x rotor speed = 55 Hz at 324 rpm, a sawtooth
        let tr = c.create_oscillator();
        c.set_type(tr, "sawtooth");
        let tr_f = c.create_biquad_filter();
        c.set_type(tr_f, "lowpass");
        c.set_value(tr_f.frequency(), 420.0);
        let tr_g = c.create_gain();
        c.set_value(tr_g.gain(), 0.0);
        c.connect(tr, tr_f);
        c.connect(tr_f, tr_g);
        c.start(tr);
        let horn = c.create_oscillator();
        c.set_type(horn, "square");
        let horn_g = c.create_gain();
        c.set_value(horn_g.gain(), 0.0);
        c.connect(horn, horn_g);
        let muff = c.create_biquad_filter();
        c.set_type(muff, "lowpass");
        c.set_value(muff.frequency(), 18000.0);
        let g = c.create_gain();
        c.set_value(g.gain(), 0.0);
        for nd in [slap_g, th_g, wh_g, wh2_g, ex_g, wi_g, tr_g] {
            c.connect(nd, muff);
        }
        c.connect(muff, g);
        c.connect(horn_g, g);
        c.connect(g, master);
        for o in [slap_l, wh, wh2, horn] {
            c.start(o);
        }
        self.h = Some(HueyNodes {
            slap_f,
            slap_g,
            slap_l,
            slap_d,
            th_g,
            th_d,
            wh,
            wh_f,
            wh_g,
            wh2,
            wh2_g,
            ex_f,
            ex_g,
            wi_f,
            wi_g,
            tr,
            tr_g,
            horn,
            horn_g,
            muff,
            g,
        });
    }

    /// `huey(o)`: drive the UH-1H's sound for this frame.
    pub fn huey(&mut self, o: &HueyIn) {
        if self.ctx.is_none() {
            return;
        }
        self.huey_init();
        let c = self.ctx.as_mut().unwrap();
        let h = self.h.as_ref().unwrap();
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: crate::Param, v: f64| c.set_target_at_time(p, v, t, 0.06);
        let eng_g = self.eng_g.unwrap();
        if c.value(eng_g.gain()) > 0.001 {
            sp(c, eng_g.gain(), 0.0); // the old generic engine stays quiet
        }
        let nr = m::max(0.0, o.nr);
        let bpf = 2.0 * 5.4 * nr;
        let rot = m::min(1.0, nr * 1.1);
        let ld = m::max(0.0, m::min(2.0, o.load));
        // the slap gets sharper and louder with load (and in turns / flares / blade-vortex interaction = vib)
        let slap = rot * rot * (0.05 + 0.16 * ld + 0.25 * o.vib);
        let depth = 0.6 + 0.4 * m::min(1.0, ld);
        sp(c, h.slap_l.frequency(), m::max(0.5, bpf));
        sp(c, h.slap_g.gain(), slap * (1.0 - depth) * 0.5);
        sp(c, h.slap_d.gain(), slap * depth);
        sp(c, h.slap_f.frequency(), 180.0 + 140.0 * m::min(1.0, ld) + 200.0 * o.vib);
        sp(c, h.th_g.gain(), rot * 0.12 * (0.5 + ld) * 0.3);
        sp(c, h.th_d.gain(), rot * rot * 0.22 * (0.6 + 0.6 * m::min(1.4, ld)));
        // turbine: whine follows N1 (starter spin-up is audible), exhaust roar with power
        let n1 = m::max(0.0, o.n1);
        sp(c, h.wh.frequency(), 180.0 + 760.0 * n1);
        sp(c, h.wh_f.frequency(), 900.0 + 2600.0 * n1);
        sp(c, h.wh_g.gain(), 0.035 * m::min(1.0, n1 * 2.0) * if o.inside { 1.3 } else { 0.8 });
        sp(c, h.wh2.frequency(), 2600.0 + 4200.0 * n1);
        sp(c, h.wh2_g.gain(), 0.008 * m::min(1.0, n1 * 1.6));
        sp(c, h.ex_g.gain(), 0.06 * m::max(0.0, n1 - 0.4) * (0.6 + o.torque / 60.0));
        sp(c, h.ex_f.frequency(), 250.0 + 300.0 * m::min(1.0, o.torque / 50.0));
        sp(c, h.wi_g.gain(), m::min(0.12, m::pow(o.spd / 60.0, 2.0) * 0.12));
        sp(c, h.wi_f.frequency(), 700.0 + o.spd * 12.0);
        sp(c, h.tr.frequency(), m::max(1.0, 2.0 * 5.123 * 5.4 * nr));
        sp(c, h.tr_g.gain(), rot * rot * 0.028 * (0.6 + 0.5 * m::min(1.4, ld)) * if o.inside { 0.5 } else { 1.0 }); // tail rotor buzz
        // low rotor rpm warning: the UH-1H's pulsing horn in the headset
        let horn_on = o.horn && (t % 0.5) < 0.32;
        c.set_target_at_time(h.horn_g.gain(), if horn_on { 0.05 } else { 0.0 }, t, 0.01);
        c.set_target_at_time(h.horn.frequency(), if (t % 1.0) < 0.5 { 640.0 } else { 560.0 }, t, 0.01);
        sp(c, h.muff.frequency(), if o.inside { 2400.0 } else { 18000.0 });
        c.set_target_at_time(h.g.gain(), o.on, t, 0.1); // FOUNDATION: on may be a volume (a parked Huey heard from outside)
    }

    // ---------------------------------------------------------------- GROUND VEHICLES (FOUNDATION hook)
    /// `motorInit()`: a piston engine's firing pulse (a sawtooth) and exhaust rumble (lowpassed noise).
    pub fn motor_init(&mut self) {
        if self.ctx.is_none() || self.mo.is_some() {
            return;
        }
        let noise_buf = self.noise.unwrap();
        let master = self.master.unwrap();
        let c = self.ctx.as_mut().unwrap();
        let osc = c.create_oscillator();
        c.set_type(osc, "sawtooth");
        let osc_g = c.create_gain();
        c.set_value(osc_g.gain(), 0.0);
        c.connect(osc, osc_g);
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(noise_buf));
        c.set_loop(s, true);
        let nf = c.create_biquad_filter();
        c.set_type(nf, "lowpass");
        c.set_value(nf.frequency(), 300.0);
        c.connect(s, nf);
        let ng = c.create_gain();
        c.set_value(ng.gain(), 0.0);
        c.connect(nf, ng);
        let f = c.create_biquad_filter();
        c.set_type(f, "lowpass");
        c.set_value(f.frequency(), 900.0);
        let g = c.create_gain();
        c.set_value(g.gain(), 0.0);
        c.connect(osc_g, f);
        c.connect(ng, f);
        c.connect(f, g);
        c.connect(g, master);
        c.start(osc);
        let r = (c.random)();
        c.start_offset(s, 0.0, r);
        c.release(s);
        self.mo = Some(MotorNodes { osc, osc_g, nf, ng, f, g });
    }

    /// `motor(o)`: rpm, load 0..1, cylinders, volume (0 = silent), inside.
    pub fn motor(&mut self, o: &MotorIn) {
        if self.ctx.is_none() {
            return;
        }
        self.motor_init();
        let c = self.ctx.as_mut().unwrap();
        let mo = self.mo.as_ref().unwrap();
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: crate::Param, v: f64| c.set_target_at_time(p, v, t, 0.06);
        let f = m::max(8.0, or(o.rpm, 0.0) / 60.0 * or(o.cyl, 4.0) / 2.0);
        let ld = m::max(0.0, m::min(1.0, or(o.load, 0.0)));
        sp(c, mo.osc.frequency(), f);
        sp(c, mo.osc_g.gain(), 0.06 + 0.1 * ld);
        sp(c, mo.nf.frequency(), 120.0 + f * 3.0);
        sp(c, mo.ng.gain(), 0.12 + 0.25 * ld);
        sp(c, mo.f.frequency(), if o.inside { 500.0 + f * 4.0 } else { 900.0 + f * 8.0 });
        let running = o.rpm.is_some_and(|r| r > 50.0);
        sp(c, mo.g.gain(), (if running { 1.0 } else { 0.0 }) * m::max(0.0, m::min(1.0, or(o.on, 0.0))) * 0.55);
    }

    /// `blip(f0, f1, dur, type = 'square', vol = 0.15)`: an oscillator swept exponentially, decaying.
    pub fn blip(&mut self, f0: f64, f1: f64, dur: f64, ty: &str, vol: f64) {
        let Some(c) = self.ctx.as_mut() else { return };
        let master = self.master.unwrap();
        let t = c.current_time();
        let o = c.create_oscillator();
        let g = c.create_gain();
        c.set_type(o, ty);
        c.set_value_at_time(o.frequency(), f0, t);
        c.exponential_ramp_to_value_at_time(o.frequency(), m::max(20.0, f1), t + dur);
        c.set_value_at_time(g.gain(), vol, t);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.001, t + dur);
        c.connect(o, g);
        c.connect(g, master);
        c.start_at(o, t);
        c.stop_at(o, t + dur);
        c.release(o);
        c.release(g);
    }
    pub fn shot(&mut self) {
        self.blip(900.0, 200.0, 0.12, "square", 0.15);
    }
    pub fn enemy_shot(&mut self) {
        self.blip(300.0, 120.0, 0.2, "sawtooth", 0.1);
    }
    pub fn pickup(&mut self) {
        self.blip(400.0, 1200.0, 0.25, "triangle", 0.2);
    }
    pub fn dock(&mut self) {
        self.blip(200.0, 800.0, 0.6, "sine", 0.25);
    }
    /// `ui(kind)`: the switch detent cue (the kind is not used).
    pub fn ui(&mut self) -> bool {
        self.cue("ui")
    }
    pub fn refuel(&mut self) -> bool {
        self.cue("refuel")
    }
    pub fn hit(&mut self) -> bool {
        self.cue("hit")
    }
    /// `_cue(kind)`: play a cue unless it played within its cooldown. Returns true (callers use `hit?.() ?? boom()`).
    fn cue(&mut self, kind: &'static str) -> bool {
        // Return a handled value even before audio unlock or during cooldown
        let (Some(c), Some(master)) = (self.ctx.as_mut(), self.master) else { return true };
        if c.state() == "closed" {
            return true;
        }
        let t = c.current_time();
        if t - self.cue_at.get(kind).copied().unwrap_or(f64::NEG_INFINITY) < cue_spec(kind).1 {
            return true;
        }
        self.cue_at.insert(kind, t);
        if !self.cue_buffers.contains_key(kind) {
            let b = cue_buffer(c, kind);
            self.cue_buffers.insert(kind, b);
        }
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(self.cue_buffers[kind]));
        c.connect(s, master);
        // s.onended = () => { s.disconnect(); s.onended = null; }: the renderer frees it when it ends
        c.set_onended(s, true);
        c.start_at(s, t); // a finite buffer ends itself; no release timers can survive into another scene
        c.release(s);
        true
    }
    pub fn rocket(&mut self) {
        self.noise_burst(2400.0, 300.0, 0.35, 0.25);
        self.blip(500.0, 1400.0, 0.25, "sawtooth", 0.05);
    }
    pub fn bomb_drop(&mut self) {
        self.blip(1600.0, 600.0, 0.9, "sine", 0.05);
    }
    pub fn flak(&mut self) {
        self.noise_burst(900.0, 120.0, 0.25, 0.18);
    }
    /// `alarm()`: two short square blips 260 ms apart, at most every 3 s (the second through a timer).
    pub fn alarm(&mut self) {
        let Some(c) = self.ctx.as_ref() else { return };
        let t = c.current_time();
        if t - self.al.unwrap_or(0.0) < 3.0 {
            return;
        }
        self.al = Some(t);
        self.blip(880.0, 660.0, 0.18, "square", 0.08);
        self.set_timeout(Timer::Blip(880.0, 660.0, 0.18, "square", 0.08), 260.0);
    }
    /// `noiseBurst(f0, f1, dur, vol)`: band-passed noise, the band swept, decaying.
    pub fn noise_burst(&mut self, f0: f64, f1: f64, dur: f64, vol: f64) {
        let Some(c) = self.ctx.as_mut() else { return };
        let (noise, master) = (self.noise.unwrap(), self.master.unwrap());
        let t = c.current_time();
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(noise));
        let f = c.create_biquad_filter();
        c.set_type(f, "bandpass");
        c.set_value_at_time(f.frequency(), f0, t);
        c.exponential_ramp_to_value_at_time(f.frequency(), f1, t + dur);
        let g = c.create_gain();
        c.set_value_at_time(g.gain(), vol, t);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.001, t + dur);
        c.connect(s, f);
        c.connect(f, g);
        c.connect(g, master);
        let r = (c.random)();
        c.start_offset(s, t, r);
        c.stop_at(s, t + dur + 0.05);
        for n in [s, f, g] {
            c.release(n);
        }
    }
    /// `boom(big = 1)`
    pub fn boom(&mut self, big: f64) {
        let Some(c) = self.ctx.as_mut() else { return };
        let (noise, master) = (self.noise.unwrap(), self.master.unwrap());
        let t = c.current_time();
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(noise));
        let f = c.create_biquad_filter();
        c.set_type(f, "lowpass");
        c.set_value_at_time(f.frequency(), 1500.0 * big, t);
        c.exponential_ramp_to_value_at_time(f.frequency(), 80.0, t + 0.8);
        let g = c.create_gain();
        c.set_value_at_time(g.gain(), 0.6 * big, t);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.001, t + 0.8);
        c.connect(s, f);
        c.connect(f, g);
        c.connect(g, master);
        let r = (c.random)();
        c.start_offset(s, t, r);
        c.stop_at(s, t + 0.85);
        for n in [s, f, g] {
            c.release(n);
        }
    }

    // ---------------------------------------------------------------- HORNET
    /// `jetInit()`: two engines' roar, afterburner rumble, wind, turbine whine (muffled in the cockpit), and the
    /// AIM-9 seeker's tone.
    pub fn jet_init(&mut self) {
        if self.ctx.is_none() || self.j.is_some() {
            return;
        }
        let (noise, master) = (self.noise.unwrap(), self.master.unwrap());
        let c = self.ctx.as_mut().unwrap();
        let src_of = |c: &mut AudioCtx| {
            let s = c.create_buffer_source();
            c.set_buffer(s, Some(noise));
            c.set_loop(s, true);
            s
        };
        let src = src_of(c);
        let roar_f = c.create_biquad_filter();
        c.set_type(roar_f, "bandpass");
        c.set_value(roar_f.Q(), 0.7);
        let roar = c.create_gain();
        c.set_value(roar.gain(), 0.0);
        c.connect(src, roar_f);
        c.connect(roar_f, roar);
        let src2 = src_of(c);
        let ab_f = c.create_biquad_filter();
        c.set_type(ab_f, "lowpass");
        c.set_value(ab_f.frequency(), 160.0);
        let ab = c.create_gain();
        c.set_value(ab.gain(), 0.0);
        c.connect(src2, ab_f);
        c.connect(ab_f, ab);
        let src3 = src_of(c);
        let wind_f = c.create_biquad_filter();
        c.set_type(wind_f, "highpass");
        c.set_value(wind_f.frequency(), 900.0);
        let wind = c.create_gain();
        c.set_value(wind.gain(), 0.0);
        c.connect(src3, wind_f);
        c.connect(wind_f, wind);
        let whine = c.create_oscillator();
        c.set_type(whine, "sawtooth");
        let whine_f = c.create_biquad_filter();
        c.set_type(whine_f, "bandpass");
        c.set_value(whine_f.Q(), 8.0);
        let whine_g = c.create_gain();
        c.set_value(whine_g.gain(), 0.0);
        c.connect(whine, whine_f);
        c.connect(whine_f, whine_g);
        let muff = c.create_biquad_filter();
        c.set_type(muff, "lowpass");
        c.set_value(muff.frequency(), 20000.0);
        let jg = c.create_gain();
        c.set_value(jg.gain(), 1.0);
        for n in [roar, ab, wind, whine_g] {
            c.connect(n, muff);
        }
        c.connect(muff, jg);
        c.connect(jg, master);
        // seeker tone: AIM-9 growl (low, warbling) and the high lock tone
        let sk = c.create_oscillator();
        c.set_type(sk, "triangle");
        let sk_lfo = c.create_oscillator();
        c.set_value(sk_lfo.frequency(), 11.0);
        let sk_lfo_g = c.create_gain();
        c.set_value(sk_lfo_g.gain(), 0.0);
        c.connect(sk_lfo, sk_lfo_g);
        c.connect_param(sk_lfo_g, sk.frequency());
        let sk_g = c.create_gain();
        c.set_value(sk_g.gain(), 0.0);
        c.connect(sk, sk_g);
        c.connect(sk_g, master);
        for s in [src, src2, src3] {
            c.start(s);
            c.release(s);
        }
        c.start(whine);
        c.start(sk);
        c.start(sk_lfo);
        self.j = Some(JetNodes { roar_f, roar, ab, wind_f, wind, whine, whine_f, whine_g, muff, sk, sk_lfo_g, sk_g });
    }

    /// `jet(n, ab, spd, inside, on = true)`: n mean rpm 0..1.05, ab 0..1, spd m/s, inside the cockpit, on: the volume
    /// (the JS's `typeof on === 'number' ? on : on ? 1 : 0`; pass 1.0 for the default `true`).
    pub fn jet(&mut self, n: f64, ab: f64, spd: f64, inside: bool, on: f64) {
        if self.ctx.is_none() {
            return;
        }
        self.jet_init();
        let c = self.ctx.as_mut().unwrap();
        let j = self.j.as_ref().unwrap();
        let t = c.current_time();
        let k = on;
        let sp = |c: &mut AudioCtx, p: crate::Param, x: f64| c.set_target_at_time(p, x, t, 0.08);
        let run = m::max(0.0, (n - 0.2) / 0.85);
        sp(c, j.roar.gain(), k * (0.05 + 0.32 * run * run));
        sp(c, j.roar_f.frequency(), 300.0 + 900.0 * run);
        sp(c, j.whine_g.gain(), k * 0.05 * m::min(1.0, n * 1.5) * if inside { 1.4 } else { 0.8 });
        sp(c, j.whine.frequency(), 220.0 + 900.0 * n);
        sp(c, j.whine_f.frequency(), 1200.0 + 2800.0 * n);
        sp(c, j.ab.gain(), k * 0.55 * ab);
        sp(c, j.wind.gain(), k * m::min(0.35, m::pow(spd / 180.0, 2.0) * 0.35));
        sp(c, j.wind_f.frequency(), 700.0 + spd * 6.0);
        sp(c, j.muff.frequency(), if inside { 1500.0 } else { 18000.0 });
    }
    /// `seeker(mode)`: 0 = off, 1 = growl (the seeker sees a heat source), 2 = lock
    pub fn seeker(&mut self, mode: u32) {
        let (Some(c), Some(j)) = (self.ctx.as_mut(), self.j.as_ref()) else { return };
        let t = c.current_time();
        c.set_target_at_time(j.sk_g.gain(), if mode != 0 { 0.05 } else { 0.0 }, t, 0.03);
        c.set_target_at_time(j.sk.frequency(), if mode == 2 { 1250.0 } else { 420.0 }, t, 0.02);
        c.set_target_at_time(j.sk_lfo_g.gain(), if mode == 1 { 120.0 } else { 0.0 }, t, 0.02);
    }
    pub fn missile(&mut self) {
        self.noise_burst(3000.0, 200.0, 0.9, 0.35);
        self.blip(300.0, 120.0, 0.6, "sawtooth", 0.06);
    }
    /// `jetGun(on)`: the M61's buzz-saw while the trigger is held.
    pub fn jet_gun(&mut self, on: bool) {
        let Some(c) = self.ctx.as_mut() else { return };
        let t = c.current_time();
        if self.gun.is_none() {
            let o = c.create_oscillator();
            c.set_type(o, "square");
            c.set_value(o.frequency(), 100.0);
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            c.connect(o, g);
            c.connect(g, self.master.unwrap());
            c.start(o);
            self.gun = Some((o, g));
        }
        let g = self.gun.unwrap().1;
        c.set_target_at_time(g.gain(), if on { 0.09 } else { 0.0 }, t, 0.02);
    }
    /// `thump(v = 0.5)`
    pub fn thump(&mut self, v: f64) {
        self.noise_burst(220.0, 60.0, 0.3, 0.4 * v);
    }
    pub fn cat_shot(&mut self) {
        self.noise_burst(500.0, 90.0, 2.0, 0.45);
    }
}

// ---------------------------------------------------------------- scripts
use crate::script::{num, opt};

impl Sfx {
    /// Run one step `{ frame, fn, args }` of a script as tools/golden/audio/sfx.mjs writes them: move the clock to
    /// `frame`, run the due timers, call `fn` with the JS arguments (`init` makes its context with `new_ctx`). The
    /// golden test and examples/ab.rs replay the exporter's scripts with it.
    pub fn script_step(&mut self, s: &Value, new_ctx: &mut dyn FnMut() -> AudioCtx) {
        let sfx = self;
        let frame = s["frame"].as_u64().unwrap();
        if let Some(c) = sfx.ctx.as_mut() {
            c.set_frame(frame);
            sfx.run_timers();
        }
        let a = s.get("args").and_then(Value::as_array).cloned().unwrap_or_default();
        let n = |i: usize, d: f64| a.get(i).map_or(d, num);
        match s["fn"].as_str().unwrap() {
            "init" => {
                sfx.init(new_ctx);
                sfx.ctx.as_mut().unwrap().set_frame(frame);
            }
            "huey" => {
                let o = &a[0];
                sfx.huey(&HueyIn {
                    nr: num(&o["nr"]),
                    n1: num(&o["n1"]),
                    load: num(&o["load"]),
                    torque: num(&o["torque"]),
                    vib: num(&o["vib"]),
                    horn: o["horn"].as_bool().unwrap(),
                    inside: o["inside"].as_bool().unwrap(),
                    spd: num(&o["spd"]),
                    on: num(&o["on"]),
                })
            }
            "engine" => sfx.engine(n(0, 0.0)),
            "motor" => {
                let o = &a[0];
                sfx.motor(&MotorIn {
                    rpm: opt(o, "rpm"),
                    load: opt(o, "load"),
                    cyl: opt(o, "cyl"),
                    on: opt(o, "on"),
                    inside: o.get("inside").and_then(Value::as_bool).unwrap_or(false),
                })
            }
            "blip" => {
                let ty = a.get(3).and_then(Value::as_str).unwrap_or("square").to_string();
                sfx.blip(n(0, 0.0), n(1, 0.0), n(2, 0.0), &ty, n(4, 0.15))
            }
            "shot" => sfx.shot(),
            "enemyShot" => sfx.enemy_shot(),
            "pickup" => sfx.pickup(),
            "dock" => sfx.dock(),
            "ui" => assert!(sfx.ui()),
            "refuel" => assert!(sfx.refuel()),
            "hit" => assert!(sfx.hit()),
            "rocket" => sfx.rocket(),
            "bombDrop" => sfx.bomb_drop(),
            "flak" => sfx.flak(),
            "alarm" => sfx.alarm(),
            "noiseBurst" => sfx.noise_burst(n(0, 0.0), n(1, 0.0), n(2, 0.0), n(3, 0.0)),
            "boom" => sfx.boom(n(0, 1.0)),
            "jet" => sfx.jet(n(0, 0.0), n(1, 0.0), n(2, 0.0), a[3].as_bool().unwrap(), n(4, 1.0)),
            "seeker" => sfx.seeker(n(0, 0.0) as u32),
            "missile" => sfx.missile(),
            "jetGun" => sfx.jet_gun(a[0].as_bool().unwrap()),
            "thump" => sfx.thump(n(0, 0.5)),
            "catShot" => sfx.cat_shot(),
            // a recording context answers 0 (the JS asserts it in the exporter); a rendering one what it hears
            "peak" => {
                let _ = sfx.peak();
            }
            f => panic!("step {f}"),
        }
    }
}
