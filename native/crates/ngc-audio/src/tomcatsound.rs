//! `game/js/units/air/tomcatsound.js`: the player's F-14A, heard: two TF30s (roar, each engine's whine, the fan's
//! howl), afterburner rumble and crackle with a thump per zone lighting, the huffer, the compressor stall's chug, wind,
//! all muffled in the cockpit; the 1980 warning tones (fire, ALT LOW, the ALR-45), the pedal shaker; the clicks and the
//! master caution chime. Golden: tools/golden/audio/tomcatsound.mjs.
//!
//! JS defect carried: in `update` the starter whine's two calls (`sp(N.stG.gain, ...)`, `sp(N.st.frequency, ...)`)
//! sit inside the comment that ends the huffer's line, so the starter is never driven (its gain stays 0); the port
//! makes no call either.

use crate::script::{num, num_or, truthy};
use crate::sfx::{Sfx, Timer};
use crate::{AudioCtx, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;
use std::f64::consts::PI;

/// `update(o)`'s input.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TomcatIn {
    pub n: [f64; 2],
    pub ab: [f64; 2],
    pub tas: f64,
    pub inside: bool,
    /// canopy open 0..1
    pub canopy: f64,
    /// volume 0..1 (1 = the player's aircraft)
    pub on: f64,
    /// cranking, per engine
    pub start: [bool; 2],
    pub stalled: [bool; 2],
    pub shaker: f64,
    pub low_alt: bool,
    pub fire: bool,
    /// 0 | 1 (search / lock) | 2 (missile launch)
    pub rwr: u32,
    /// the start cart beside the jet
    pub cart: bool,
}

struct Wh {
    o: Node,
    f: Node,
    g: Node,
}

struct Nodes {
    muff: Node,
    out: Node,
    roar_f: Node,
    roar: Node,
    low: Node,
    ab: Node,
    ab_cr: Node,
    wind_f: Node,
    wind: Node,
    wh: [Wh; 2],
    howl: Node,
    howl_g: Node,
    huf: Node,
    chug: Node,
    chug_d: Node,
    shk_g: Node,
    tone: Node,
    tone_g: Node,
    rwr: Node,
    rwr_g: Node,
}

/// `createTomcatSound(sfx)`
#[derive(Default)]
pub struct TomcatSound {
    n: Option<Nodes>,
    last_zone: [f64; 2],
}

impl TomcatSound {
    pub fn new() -> TomcatSound {
        TomcatSound { n: None, last_zone: [0.0, 0.0] }
    }

    fn init(&mut self, sfx: &mut Sfx) -> bool {
        if self.n.is_some() {
            return true;
        }
        if sfx.ctx.is_none() {
            return false;
        }
        let (noise_buf, master) = (sfx.noise, sfx.master.unwrap());
        let c = sfx.ctx.as_mut().unwrap();
        let noise = |c: &mut AudioCtx, ty: &str, f: f64, q: f64| {
            let s = c.create_buffer_source();
            c.set_buffer(s, noise_buf);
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
        let gain = |c: &mut AudioCtx, src: Node| {
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            c.connect(src, g);
            g
        };
        let osc = |c: &mut AudioCtx, ty: &str, f: f64| {
            let o = c.create_oscillator();
            c.set_type(o, ty);
            c.set_value(o.frequency(), f);
            c.start(o);
            o
        };
        let muff = c.create_biquad_filter();
        c.set_type(muff, "lowpass");
        c.set_value(muff.frequency(), 18000.0);
        let out = c.create_gain();
        c.set_value(out.gain(), 0.0);
        c.connect(muff, out);
        c.connect(out, master);
        let roar_f = noise(c, "bandpass", 260.0, 0.6);
        let roar = gain(c, roar_f);
        c.connect(roar, muff);
        let low_f = noise(c, "lowpass", 90.0, 0.0);
        let low = gain(c, low_f);
        c.connect(low, muff);
        let ab_f = noise(c, "lowpass", 150.0, 0.0);
        let ab = gain(c, ab_f);
        c.connect(ab, muff);
        let ab_cr_f = noise(c, "bandpass", 900.0, 1.2);
        let ab_cr = gain(c, ab_cr_f);
        c.connect(ab_cr, muff); // AB crackle
        let wind_f = noise(c, "highpass", 900.0, 0.0);
        let wind = gain(c, wind_f);
        c.connect(wind, muff);
        let wh_one = |c: &mut AudioCtx| {
            let o = osc(c, "sawtooth", 300.0);
            let f = c.create_biquad_filter();
            c.set_type(f, "bandpass");
            c.set_value(f.Q(), 10.0);
            c.connect(o, f);
            let g = gain(c, f);
            c.connect(g, muff);
            Wh { o, f, g }
        };
        let wh = [wh_one(c), wh_one(c)];
        let howl = osc(c, "sine", 140.0);
        let howl_g = gain(c, howl);
        c.connect(howl_g, muff);
        // the huffer and starter
        let huf_f = noise(c, "bandpass", 1400.0, 2.0);
        let huf = gain(c, huf_f);
        c.connect(huf, muff);
        let st = osc(c, "sawtooth", 600.0);
        let st_f = c.create_biquad_filter();
        c.set_type(st_f, "bandpass");
        c.set_value(st_f.Q(), 6.0);
        c.connect(st, st_f);
        let st_g = gain(c, st_f);
        c.connect(st_g, muff);
        // surge chug (a stalled engine): noise gated by a ~6 Hz pulse
        let chug_f = noise(c, "lowpass", 300.0, 0.0);
        let chug = gain(c, chug_f);
        c.connect(chug, muff);
        let chug_l = osc(c, "square", 6.0);
        let chug_d = gain(c, chug_l);
        c.connect_param(chug_d, chug.gain());
        // pedal shaker (stall warning): a low buzz
        let shk = osc(c, "square", 28.0);
        let shk_f = c.create_biquad_filter();
        c.set_type(shk_f, "lowpass");
        c.set_value(shk_f.frequency(), 120.0);
        c.connect(shk, shk_f);
        let shk_g = gain(c, shk_f);
        c.connect(shk_g, master);
        // warning tones straight into the headset (not muffled)
        let tone = osc(c, "square", 1000.0);
        let tone_f = c.create_biquad_filter();
        c.set_type(tone_f, "lowpass");
        c.set_value(tone_f.frequency(), 2500.0);
        c.connect(tone, tone_f);
        let tone_g = gain(c, tone_f);
        c.connect(tone_g, master);
        let rwr = osc(c, "triangle", 1800.0);
        let rwr_g = gain(c, rwr);
        c.connect(rwr_g, master);
        self.n = Some(Nodes {
            muff,
            out,
            roar_f,
            roar,
            low,
            ab,
            ab_cr,
            wind_f,
            wind,
            wh,
            howl,
            howl_g,
            huf,
            chug,
            chug_d,
            shk_g,
            tone,
            tone_g,
            rwr,
            rwr_g,
        });
        true
    }

    /// `update(o)`
    pub fn update(&mut self, sfx: &mut Sfx, o: &TomcatIn) {
        if !self.init(sfx) {
            return;
        }
        let nd = self.n.as_ref().unwrap();
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: Param, v: f64, k: f64| c.set_target_at_time(p, v, t, k);
        let on = o.on;
        let n = (o.n[0] + o.n[1]) / 2.0;
        let run = m::max(0.0, (n - 0.2) / 0.85);
        let ab = m::max(o.ab[0], o.ab[1]);
        sp(c, nd.out.gain(), on, 0.1);
        sp(c, nd.roar.gain(), 0.04 + 0.3 * run * run, 0.08);
        sp(c, nd.roar_f.frequency(), 200.0 + 700.0 * run, 0.08);
        sp(c, nd.low.gain(), 0.08 * run + 0.35 * ab, 0.08);
        sp(c, nd.ab.gain(), 0.5 * ab, 0.08);
        let r = (c.random)();
        sp(c, nd.ab_cr.gain(), 0.06 * ab * (0.6 + 0.4 * r), 0.08);
        let w = m::min(0.3, m::pow(o.tas / 180.0, 2.0) * 0.3) * if o.inside { 0.8 + o.canopy } else { 1.0 };
        sp(c, nd.wind.gain(), w, 0.08);
        sp(c, nd.wind_f.frequency(), 700.0 + o.tas * 6.0, 0.08);
        for k in 0..2 {
            let (e, w) = (o.n[k], &nd.wh[k]);
            sp(c, w.o.frequency(), 180.0 + 820.0 * e + k as f64 * 3.0, 0.08);
            sp(c, w.f.frequency(), 1000.0 + 2600.0 * e, 0.08);
            sp(c, w.g.gain(), 0.04 * m::min(1.0, e * 1.6) * if o.inside { 1.4 } else { 0.8 }, 0.08);
        }
        sp(c, nd.howl.frequency(), 90.0 + 140.0 * n, 0.08);
        sp(c, nd.howl_g.gain(), 0.03 * m::max(0.0, m::sin(PI * m::min(1.0, m::max(0.0, (n - 0.6) / 0.4)))), 0.08);
        let crank = o.start[0] || o.start[1];
        // the huffer: idling beside a cold jet, roaring as it cranks one (the starter's two calls are commented out
        // in the JS: see the module's notes)
        sp(
            c,
            nd.huf.gain(),
            if crank {
                0.06
            } else if o.cart {
                0.022
            } else {
                0.0
            },
            0.3,
        );
        let st = o.stalled[0] || o.stalled[1];
        sp(c, nd.chug.gain(), if st { 0.12 } else { 0.0 }, 0.05);
        sp(c, nd.chug_d.gain(), if st { 0.12 } else { 0.0 }, 0.05); // 0..0.24, pulsing
        sp(c, nd.shk_g.gain(), 0.08 * o.shaker * on, 0.03);
        sp(c, nd.muff.frequency(), if o.inside { 1300.0 + 4000.0 * o.canopy } else { 18000.0 }, 0.08);
        // warning tones (the cockpit only: on = player's aircraft)
        let mut tone = 0.0;
        let mut f = 1000.0;
        if o.fire {
            tone = if (t % 0.6) < 0.4 { 0.05 } else { 0.0 };
            f = 800.0;
        } else if o.low_alt {
            tone = 0.045;
            f = if (t % 0.25) < 0.125 { 1050.0 } else { 820.0 };
        }
        sp(c, nd.tone_g.gain(), if on >= 0.99 { tone } else { 0.0 }, 0.01);
        sp(c, nd.tone.frequency(), f, 0.005);
        let rw = if o.rwr == 2 {
            0.05
        } else if o.rwr == 1 {
            if (t % 1.2) < 0.15 { 0.03 } else { 0.0 }
        } else {
            0.0
        };
        sp(c, nd.rwr_g.gain(), if on >= 0.99 { rw } else { 0.0 }, 0.01);
        let rf = if o.rwr == 2 { 1700.0 + 900.0 * m::sin(t * 30.0).abs() } else { 1200.0 };
        sp(c, nd.rwr.frequency(), rf, 0.005);
        // afterburner zones lighting: a thump per zone (0.2 steps)
        for k in 0..2 {
            let z = (o.ab[k] * 5.0 + 0.2).floor();
            if z > self.last_zone[k] && on > 0.05 {
                sfx.noise_burst(260.0, 60.0, 0.18, 0.1 * on * if o.inside { 0.6 } else { 1.0 });
            }
            self.last_zone[k] = z;
        }
    }

    /// `bang(v = 1)`: a compressor stall.
    pub fn bang(&mut self, sfx: &mut Sfx, v: f64) {
        if sfx.ctx.is_none() {
            return;
        }
        sfx.boom(0.9 * v);
        sfx.noise_burst(2600.0, 180.0, 0.12, 0.5 * v);
    }
    pub fn lightoff(&mut self, sfx: &mut Sfx) {
        sfx.noise_burst(400.0, 80.0, 0.5, 0.25);
    }
    /// `click(kind = 'toggle')`: a cockpit control moving.
    pub fn click(&mut self, sfx: &mut Sfx, kind: &str) {
        if sfx.ctx.is_none() {
            return;
        }
        match kind {
            "toggle" => {
                sfx.noise_burst(4200.0, 2400.0, 0.025, 0.22);
                sfx.blip(1900.0, 900.0, 0.015, "square", 0.03);
            }
            "button" => {
                sfx.noise_burst(2600.0, 1700.0, 0.02, 0.13);
                sfx.blip(1300.0, 1100.0, 0.012, "square", 0.02);
            }
            "handle" => {
                sfx.noise_burst(700.0, 180.0, 0.13, 0.32);
                sfx.blip(180.0, 80.0, 0.09, "sine", 0.14);
            }
            "lever" => {
                sfx.noise_burst(1300.0, 380.0, 0.08, 0.22);
                sfx.blip(260.0, 160.0, 0.05, "triangle", 0.06);
            }
            "guard" => {
                sfx.noise_burst(3200.0, 1500.0, 0.03, 0.2);
                sfx.set_timeout(Timer::NoiseBurst(900.0, 300.0, 0.06, 0.18), 70.0);
            }
            "crank" => {
                sfx.noise_burst(950.0, 280.0, 0.07, 0.22);
                sfx.blip(140.0, 70.0, 0.1, "square", 0.07);
            }
            "thumb" => sfx.noise_burst(3600.0, 2600.0, 0.015, 0.1),
            _ => {}
        }
    }
    pub fn chime(&mut self, sfx: &mut Sfx) {
        sfx.blip(880.0, 870.0, 0.18, "sine", 0.07);
        sfx.set_timeout(Timer::Blip(660.0, 650.0, 0.25, "sine", 0.07), 190.0);
    }
    pub fn silence(&mut self, sfx: &mut Sfx) {
        let Some(nd) = &self.n else { return };
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        for g in [nd.out, nd.shk_g, nd.tone_g, nd.rwr_g] {
            c.set_target_at_time(g.gain(), 0.0, t, 0.03);
        }
    }

    /// Run one step of a golden script (tools/golden/audio/tomcatsound.mjs).
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        let pair = |o: &Value, k: &str| [num(&o[k][0]), num(&o[k][1])];
        let bools = |o: &Value, k: &str| [num(&o[k][0]) != 0.0, num(&o[k][1]) != 0.0];
        match f {
            "update" => {
                let o = &a[0];
                let i = TomcatIn {
                    n: pair(o, "n"),
                    ab: pair(o, "ab"),
                    tas: num_or(o, "tas", f64::NAN),
                    inside: truthy(o, "inside"),
                    canopy: num_or(o, "canopy", f64::NAN),
                    on: num_or(o, "on", f64::NAN),
                    start: bools(o, "start"),
                    stalled: bools(o, "stalled"),
                    shaker: num_or(o, "shaker", f64::NAN),
                    low_alt: truthy(o, "lowAlt"),
                    fire: truthy(o, "fire"),
                    rwr: num_or(o, "rwr", 0.0) as u32,
                    cart: truthy(o, "cart"),
                };
                self.update(sfx, &i);
            }
            "bang" => self.bang(sfx, a.first().map_or(1.0, num)),
            "lightoff" => self.lightoff(sfx),
            "click" => self.click(sfx, a.first().and_then(Value::as_str).unwrap_or("toggle")),
            "chime" => self.chime(sfx),
            "silence" => self.silence(sfx),
            _ => panic!("tomcatsound step {f}"),
        }
    }
}
