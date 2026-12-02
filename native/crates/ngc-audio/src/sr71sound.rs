//! `game/js/units/air/sr71sound.js`: the SR-71A, heard: two J58s (roar, whines, afterburner rumble and the shock
//! diamonds' crackle), the start cart's two V8s, the inlet's duct rumble and the unstart, wind with KEAS, the drag
//! chute and the gear; the 1980 tones (caution, steady tone, the radar warning). Golden:
//! tools/golden/audio/sr71sound.mjs.

use crate::script::{num, num_or, truthy};
use crate::sfx::{Sfx, Timer};
use crate::{AudioCtx, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;

/// `update(o)`'s input.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sr71In {
    pub n: [f64; 2],
    pub ab: [f64; 2],
    pub keas: f64,
    pub mach: f64,
    /// air density ratio
    pub sigma: f64,
    pub inside: bool,
    pub canopy: f64,
    pub on: f64,
    /// the start cart: 1 cranking, 0.3 idling (`o.cart || 0`: `None` / 0 = no cart)
    pub cart: Option<f64>,
    pub unstart: bool,
    /// 0 none | 1 caution tone | 2 steady tone
    pub warn: u32,
    /// 0 | 1 search | 2 launch
    pub rwr: u32,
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
    crk: Node,
    crk_d: Node,
    wind_f: Node,
    wind: Node,
    duct: Node,
    wh: [Wh; 2],
    v8: Node,
    v8b: Node,
    v8_g: Node,
    tone: Node,
    tone_g: Node,
    rwr: Node,
    rwr_g: Node,
}

/// `createSR71Sound(sfx)`
#[derive(Default)]
pub struct Sr71Sound {
    n: Option<Nodes>,
}

impl Sr71Sound {
    pub fn new() -> Sr71Sound {
        Sr71Sound { n: None }
    }

    fn init(&mut self, sfx: &mut Sfx) -> bool {
        if self.n.is_some() {
            return true;
        }
        if sfx.ctx.is_none() || sfx.noise.is_none() {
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
            c.start_offset(s, 0.0, r * 1.2);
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
        let roar_f = noise(c, "bandpass", 220.0, 0.5);
        let roar = gain(c, roar_f);
        c.connect(roar, muff);
        let low_f = noise(c, "lowpass", 80.0, 0.0);
        let low = gain(c, low_f);
        c.connect(low, muff);
        let ab_f = noise(c, "lowpass", 130.0, 0.0);
        let ab = gain(c, ab_f);
        c.connect(ab, muff);
        let crk_f = noise(c, "bandpass", 700.0, 1.0);
        let crk = gain(c, crk_f);
        c.connect(crk, muff);
        let crk_l = osc(c, "square", 11.0);
        let crk_d = gain(c, crk_l);
        c.connect_param(crk_d, crk.gain()); // the diamonds' ragged crackle
        let wind_f = noise(c, "highpass", 800.0, 0.0);
        let wind = gain(c, wind_f);
        c.connect(wind, muff);
        let duct_f = noise(c, "lowpass", 55.0, 0.0);
        let duct = gain(c, duct_f);
        c.connect(duct, muff); // the inlet at high Mach
        let wh_one = |c: &mut AudioCtx| {
            let o = osc(c, "sawtooth", 300.0);
            let f = c.create_biquad_filter();
            c.set_type(f, "bandpass");
            c.set_value(f.Q(), 9.0);
            c.connect(o, f);
            let g = gain(c, f);
            c.connect(g, muff);
            Wh { o, f, g }
        };
        let wh = [wh_one(c), wh_one(c)];
        // the start cart: two V8s (firing ~ rpm/60 x 4 per engine) through an exhaust-ish low-pass
        let v8 = osc(c, "sawtooth", 30.0);
        let v8b = osc(c, "sawtooth", 30.6);
        let v8_f = c.create_biquad_filter();
        c.set_type(v8_f, "lowpass");
        c.set_value(v8_f.frequency(), 320.0);
        c.connect(v8, v8_f);
        c.connect(v8b, v8_f);
        let v8_g = gain(c, v8_f);
        c.connect(v8_g, muff);
        let tone = osc(c, "square", 1000.0);
        let tone_f = c.create_biquad_filter();
        c.set_type(tone_f, "lowpass");
        c.set_value(tone_f.frequency(), 2400.0);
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
            crk,
            crk_d,
            wind_f,
            wind,
            duct,
            wh,
            v8,
            v8b,
            v8_g,
            tone,
            tone_g,
            rwr,
            rwr_g,
        });
        true
    }

    /// `update(o)`
    pub fn update(&mut self, sfx: &mut Sfx, o: &Sr71In) {
        if !self.init(sfx) {
            return;
        }
        let nd = self.n.as_ref().unwrap();
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: Param, v: f64, k: f64| c.set_target_at_time(p, v, t, k);
        let on = o.on;
        let n = (o.n[0] + o.n[1]) / 2.0;
        let run = m::max(0.0, (n - 0.2) / 0.8);
        let ab = m::max(o.ab[0], o.ab[1]);
        let dens = m::min(1.0, 0.25 + o.sigma);
        // in the pressure suit's helmet the engines are far off; outside they are loud
        let fade = if o.inside { 0.55 } else { 1.0 };
        sp(c, nd.out.gain(), on, 0.1);
        sp(c, nd.roar.gain(), (0.05 + 0.32 * run * run) * dens * fade, 0.08);
        sp(c, nd.roar_f.frequency(), 160.0 + 600.0 * run, 0.08);
        sp(c, nd.low.gain(), (0.1 * run + 0.4 * ab) * dens * fade, 0.08);
        sp(c, nd.ab.gain(), 0.55 * ab * dens * fade, 0.08);
        sp(c, nd.crk.gain(), 0.12 * ab * dens * if o.inside { 0.2 } else { 1.0 }, 0.08);
        sp(c, nd.crk_d.gain(), 0.12 * ab * dens * if o.inside { 0.2 } else { 1.0 }, 0.08);
        let wf = if o.inside { (if o.mach > 1.2 { 0.25 } else { 0.7 }) + o.canopy } else { 1.0 };
        sp(c, nd.wind.gain(), m::min(0.35, m::pow(o.keas / 450.0, 2.0) * 0.35) * wf, 0.08);
        sp(c, nd.wind_f.frequency(), 600.0 + o.keas * 4.0, 0.08);
        let duct = 0.25 * m::max(0.0, m::min(1.0, (o.mach - 1.6) / 1.2)) * if o.inside { 1.0 } else { 0.4 }
            + if o.unstart { 0.5 } else { 0.0 };
        sp(c, nd.duct.gain(), duct, 0.15);
        for k in 0..2 {
            let (e, w) = (o.n[k], &nd.wh[k]);
            sp(c, w.o.frequency(), 160.0 + 760.0 * e + k as f64 * 4.0, 0.08);
            sp(c, w.f.frequency(), 900.0 + 2300.0 * e, 0.08);
            sp(c, w.g.gain(), 0.035 * m::min(1.0, e * 1.6) * fade, 0.08);
        }
        let cr = match o.cart {
            Some(v) if v != 0.0 && !v.is_nan() => v,
            _ => 0.0,
        };
        sp(c, nd.v8_g.gain(), 0.09 * cr, 0.3);
        sp(c, nd.v8.frequency(), 18.0 + 34.0 * cr + 10.0 * n, 0.4);
        sp(c, nd.v8b.frequency(), 18.5 + 34.0 * cr + 10.0 * n, 0.4);
        sp(c, nd.muff.frequency(), if o.inside { 1100.0 + 4000.0 * o.canopy } else { 18000.0 }, 0.08);
        let mut tone = 0.0;
        let mut f = 1000.0;
        if o.warn == 2 {
            tone = 0.045;
            f = 760.0;
        } else if o.warn == 1 {
            tone = if (t % 1.0) < 0.25 { 0.035 } else { 0.0 };
            f = 900.0;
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
    }

    /// `unstart()`: "like a train wreck"
    pub fn unstart(&mut self, sfx: &mut Sfx) {
        if sfx.ctx.is_none() {
            return;
        }
        sfx.boom(1.0);
        sfx.noise_burst(180.0, 40.0, 0.9, 0.7);
        sfx.set_timeout(Timer::NoiseBurst(900.0, 120.0, 0.25, 0.35), 90.0);
    }
    /// `lightoff()`: the TEB's green flash and whoomp
    pub fn lightoff(&mut self, sfx: &mut Sfx) {
        sfx.noise_burst(420.0, 70.0, 0.6, 0.3);
    }
    pub fn chute(&mut self, sfx: &mut Sfx) {
        sfx.noise_burst(1600.0, 300.0, 0.25, 0.3);
        sfx.set_timeout(Timer::NoiseBurst(300.0, 60.0, 0.5, 0.35), 350.0);
    }
    pub fn gear(&mut self, sfx: &mut Sfx) {
        sfx.noise_burst(700.0, 160.0, 0.4, 0.2);
    }
    pub fn chime(&mut self, sfx: &mut Sfx) {
        sfx.blip(880.0, 870.0, 0.18, "sine", 0.07);
        sfx.set_timeout(Timer::Blip(660.0, 650.0, 0.25, "sine", 0.07), 190.0);
    }
    pub fn silence(&mut self, sfx: &mut Sfx) {
        let Some(nd) = &self.n else { return };
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        for g in [nd.out, nd.tone_g, nd.rwr_g] {
            c.set_target_at_time(g.gain(), 0.0, t, 0.03);
        }
    }

    /// Run one step of a golden script (tools/golden/audio/sr71sound.mjs).
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        let pair = |o: &Value, k: &str| [num(&o[k][0]), num(&o[k][1])];
        match f {
            "update" => {
                let o = &a[0];
                let i = Sr71In {
                    n: pair(o, "n"),
                    ab: pair(o, "ab"),
                    keas: num_or(o, "keas", f64::NAN),
                    mach: num_or(o, "mach", f64::NAN),
                    sigma: num_or(o, "sigma", f64::NAN),
                    inside: truthy(o, "inside"),
                    canopy: num_or(o, "canopy", f64::NAN),
                    on: num_or(o, "on", f64::NAN),
                    cart: crate::script::opt(o, "cart"),
                    unstart: truthy(o, "unstart"),
                    warn: num_or(o, "warn", 0.0) as u32,
                    rwr: num_or(o, "rwr", 0.0) as u32,
                };
                self.update(sfx, &i);
            }
            "unstart" => self.unstart(sfx),
            "lightoff" => self.lightoff(sfx),
            "chute" => self.chute(sfx),
            "gear" => self.gear(sfx),
            "chime" => self.chime(sfx),
            "silence" => self.silence(sfx),
            _ => panic!("sr71sound step {f}"),
        }
    }
}
