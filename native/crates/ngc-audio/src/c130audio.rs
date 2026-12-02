//! `game/js/units/air/c130audio.js`: four T56s turning 54H60 propellers: each prop's blade-passage beat (a periodic
//! wave, the four a hair apart so they beat), each turbine's whine and howl panned to its engine, exhaust roar,
//! rumble, wind, the GTC; muffled on the flight deck, distance, air absorption and Doppler outside; a watchdog that
//! fades the sound out if `update` stops being called. Golden: tools/golden/audio/c130audio.mjs.

use crate::script::{num_or, opt, truthy};
use crate::sfx::Sfx;
use crate::{AudioCtx, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;

/// `DET`: per-prop detune (Hz at 68 Hz), the synchrophaser's slack.
const DET: [f64; 4] = [-0.12, 0.05, -0.03, 0.1];
const PANS: [f64; 4] = [-0.8, -0.4, 0.4, 0.8];

/// One engine as `update(o)` reads `o.eng[k]` (`None` fields are undefined in the JS).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C130Eng {
    /// N, 0..1
    pub n: f64,
    pub shp: Option<f64>,
    pub torque: Option<f64>,
    pub run: bool,
    /// blade angle, degrees (flat pitch below 23)
    pub beta: Option<f64>,
}

/// `update(o)`'s input. `eng` shorter than 4: the missing engines are `{ N: 0, shp: 0, torque: 0 }`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct C130In {
    pub eng: Vec<C130Eng>,
    pub tas: Option<f64>,
    pub inside: bool,
    pub dist: Option<f64>,
    pub vr: Option<f64>,
    pub level: Option<f64>,
    pub pans: Option<[f64; 4]>,
    pub gtc: Option<f64>,
    pub bleed: bool,
}

struct Prop {
    o: Node,
    g: Node,
    pan: Node,
}
struct Turb {
    w: Node,
    wf: Node,
    wg: Node,
    h: Node,
    hg: Node,
    tpan: Node,
}
struct Nodes {
    out: Node,
    air: Node,
    props: Vec<Prop>,
    turb: Vec<Turb>,
    roar: Node,
    roar_f: Node,
    rumble: Node,
    wind: Node,
    wind_f: Node,
    prop_lp: Node,
    gtc_o: Node,
    gtc_f: Node,
    gtc_g: Node,
    hiss: Node,
}

/// What `state()` reads back: the props' frequencies and gains and the output gain.
#[derive(Clone, Debug, PartialEq)]
pub struct C130State {
    pub freq: Vec<f64>,
    pub gain: Vec<f64>,
    pub out: f64,
}

/// `createC130Audio(sfx)`
#[derive(Default)]
pub struct C130Audio {
    a: Option<Nodes>,
}

/// `x || d` for a number that may be undefined
fn or(v: Option<f64>, d: f64) -> f64 {
    match v {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => d,
    }
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

impl C130Audio {
    pub fn new() -> C130Audio {
        C130Audio { a: None }
    }

    fn init(&mut self, sfx: &mut Sfx) {
        if self.a.is_some() || sfx.ctx.is_none() || sfx.noise.is_none() {
            return;
        }
        let (noise_buf, master) = (sfx.noise, sfx.master.unwrap());
        let c = sfx.ctx.as_mut().unwrap();
        let out = c.create_gain();
        c.set_value(out.gain(), 0.0);
        let air = c.create_biquad_filter();
        c.set_type(air, "lowpass");
        c.set_value(air.frequency(), 18000.0); // distance / insulation
        c.connect(air, out);
        c.connect(out, master);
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
            c.start_offset(s, 0.0, r * 1.5);
            c.release(s);
            fl
        };
        // blade-passage wave: strong fundamental and 2nd, a buzzy tail of harmonics
        let n = 24;
        let re = vec![0.0f32; n];
        let mut im = vec![0.0f32; n];
        for (k, v) in im.iter_mut().enumerate().skip(1) {
            let base = if k == 1 {
                1.0
            } else if k == 2 {
                0.55
            } else {
                0.5 / m::pow(k as f64, 1.05)
            };
            *v = (base * if k % 4 == 0 { 1.3 } else { 1.0 }) as f32;
        }
        let wave = c.create_periodic_wave(&re, &im, None);
        let mut props = Vec::new();
        let mut turb = Vec::new();
        let prop_bus = c.create_gain();
        c.set_value(prop_bus.gain(), 1.0);
        let prop_lp = c.create_biquad_filter();
        c.set_type(prop_lp, "lowpass");
        c.set_value(prop_lp.frequency(), 700.0);
        c.set_value(prop_lp.Q(), 0.7);
        c.connect(prop_bus, prop_lp);
        c.connect(prop_lp, air);
        for k in 0..4 {
            // each engine on its own stereo position: on the flight deck #1 and #2 are on the pilot's left
            let pan = c.create_stereo_panner();
            c.set_value(pan.pan(), PANS[k]);
            c.connect(pan, prop_bus);
            let tpan = c.create_stereo_panner();
            c.set_value(tpan.pan(), PANS[k]);
            c.connect(tpan, air);
            let o = c.create_oscillator();
            c.set_periodic_wave(o, wave);
            c.set_value(o.frequency(), 68.0);
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            c.connect(o, g);
            c.connect(g, pan);
            c.start(o);
            // turbine: a saw through a narrow band-pass high up, and the howl
            let w = c.create_oscillator();
            c.set_type(w, "sawtooth");
            c.set_value(w.frequency(), 230.0);
            let wf = c.create_biquad_filter();
            c.set_type(wf, "bandpass");
            c.set_value(wf.Q(), 7.0);
            c.set_value(wf.frequency(), 3200.0);
            let wg = c.create_gain();
            c.set_value(wg.gain(), 0.0);
            c.connect(w, wf);
            c.connect(wf, wg);
            c.connect(wg, tpan);
            c.start(w);
            let h = c.create_oscillator();
            c.set_type(h, "triangle");
            c.set_value(h.frequency(), 1000.0);
            let hg = c.create_gain();
            c.set_value(hg.gain(), 0.0);
            c.connect(h, hg);
            c.connect(hg, tpan);
            c.start(h);
            props.push(Prop { o, g, pan });
            turb.push(Turb { w, wf, wg, h, hg, tpan });
        }
        let roar_f = noise(c, "bandpass", 420.0, 0.6);
        let roar = c.create_gain();
        c.set_value(roar.gain(), 0.0);
        c.connect(roar_f, roar);
        c.connect(roar, air);
        let rumble_f = noise(c, "lowpass", 90.0, 0.0);
        let rumble = c.create_gain();
        c.set_value(rumble.gain(), 0.0);
        c.connect(rumble_f, rumble);
        c.connect(rumble, air);
        let wind_f = noise(c, "highpass", 1200.0, 0.0);
        let wind = c.create_gain();
        c.set_value(wind.gain(), 0.0);
        c.connect(wind_f, wind);
        c.connect(wind, out);
        // the GTC (APU) on the ground: a thin turbine scream with a hiss of bleed air
        let gtc_o = c.create_oscillator();
        c.set_type(gtc_o, "sawtooth");
        c.set_value(gtc_o.frequency(), 600.0);
        let gtc_f = c.create_biquad_filter();
        c.set_type(gtc_f, "bandpass");
        c.set_value(gtc_f.Q(), 10.0);
        c.set_value(gtc_f.frequency(), 5200.0);
        let gtc_g = c.create_gain();
        c.set_value(gtc_g.gain(), 0.0);
        c.connect(gtc_o, gtc_f);
        c.connect(gtc_f, gtc_g);
        c.connect(gtc_g, air);
        c.start(gtc_o);
        let hiss_f = noise(c, "highpass", 3500.0, 0.0);
        let hiss = c.create_gain();
        c.set_value(hiss.gain(), 0.0);
        c.connect(hiss_f, hiss);
        c.connect(hiss, air);
        self.a = Some(Nodes {
            out,
            air,
            props,
            turb,
            roar,
            roar_f,
            rumble,
            wind,
            wind_f,
            prop_lp,
            gtc_o,
            gtc_f,
            gtc_g,
            hiss,
        });
    }

    /// `update(o)`
    pub fn update(&mut self, sfx: &mut Sfx, o: &C130In) {
        self.init(sfx);
        let Some(a) = &self.a else { return };
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: Param, v: f64, k: f64| c.set_target_at_time(p, v, t, k);
        let inside = o.inside;
        let d = m::max(1.0, or(o.dist, 1.0));
        let dop = 340.0 / m::max(120.0, 340.0 - clamp(or(o.vr, 0.0), -150.0, 150.0));
        let mut load_sum = 0.0;
        let mut pow_sum = 0.0;
        for k in 0..4 {
            let e = o.eng.get(k).copied().unwrap_or(C130Eng {
                n: 0.0,
                shp: Some(0.0),
                torque: Some(0.0),
                run: false,
                beta: None,
            });
            let n = m::max(0.0, e.n);
            let (p, tb) = (&a.props[k], &a.turb[k]);
            // the synchrophaser holds the props within a fraction of a percent but hunts slowly: the beat comes and goes
            let load = m::max(0.0, or(e.torque, 0.0)) / 19600.0;
            let f0 = (68.0 * n + (DET[k] + 0.07 * m::sin(t * 0.31 + k as f64 * 1.7)) * n) * dop;
            // flat pitch on the ground: the famous buzz-saw
            let flat = match e.beta {
                Some(b) if b < 23.0 && n > 0.5 => 1.0 + (23.0 - b) / 18.0,
                _ => 1.0,
            };
            let pan_v = |o: &C130In| match o.pans {
                Some(ps) => ps[k],
                None => PANS[k] * if inside { 1.0 } else { 0.3 },
            };
            sp(c, p.pan.pan(), pan_v(o), 0.1);
            sp(c, tb.tpan.pan(), pan_v(o), 0.1);
            load_sum += load;
            pow_sum += or(e.shp, 0.0) / 4591.0;
            sp(c, p.o.frequency(), m::max(1.0, f0), 0.05);
            // the beat gets louder and buzzier with blade loading; a windmilling or feathered prop barely speaks
            let pg = m::pow(m::min(1.0, n * 1.2), 2.0)
                * (0.05 + 0.12 * m::min(1.2, load + 0.15))
                * flat
                * if inside { 1.3 } else { 1.0 };
            sp(c, p.g.gain(), pg, 0.08);
            sp(c, tb.w.frequency(), (120.0 + 110.0 * n) * dop, 0.1);
            sp(c, tb.wf.frequency(), (900.0 + 2900.0 * n) * dop, 0.1);
            sp(
                c,
                tb.wg.gain(),
                m::min(1.0, n * 1.5) * (if inside { 0.006 } else { 0.022 }) * if e.run { 1.0 } else { 0.5 },
                0.08,
            );
            sp(c, tb.h.frequency(), (500.0 + 560.0 * n) * dop, 0.1);
            sp(c, tb.hg.gain(), m::min(1.0, n * 1.3) * if inside { 0.004 } else { 0.012 }, 0.08);
        }
        let g_n = or(o.gtc, 0.0);
        sp(c, a.gtc_o.frequency(), 120.0 + 560.0 * g_n, 0.08);
        sp(c, a.gtc_f.frequency(), 1200.0 + 4200.0 * g_n, 0.08);
        sp(c, a.gtc_g.gain(), g_n * if inside { 0.01 } else { 0.03 }, 0.08);
        sp(c, a.hiss.gain(), if g_n > 0.95 && o.bleed { if inside { 0.01 } else { 0.025 } } else { 0.0 }, 0.08);
        sp(c, a.prop_lp.frequency(), (if inside { 380.0 } else { 900.0 }) + 500.0 * m::min(1.0, load_sum / 4.0), 0.08);
        sp(
            c,
            a.roar.gain(),
            m::min(1.0, pow_sum / 4.0 + 0.1 * load_sum / 4.0) * if inside { 0.05 } else { 0.16 },
            0.08,
        );
        sp(c, a.roar_f.frequency(), 280.0 + 400.0 * m::min(1.0, pow_sum / 4.0), 0.08);
        sp(
            c,
            a.rumble.gain(),
            m::min(1.0, load_sum / 4.0 + 0.2)
                * (if inside { 0.25 } else { 0.12 })
                * if pow_sum > 0.02 { 1.0 } else { 0.3 },
            0.08,
        );
        let spd = m::max(0.0, or(o.tas, 0.0)) * 2.0; // real-equivalent airspeed
        sp(c, a.wind.gain(), m::min(0.14, m::pow(spd / 160.0, 2.0) * 0.12) * if inside { 0.6 } else { 1.0 }, 0.08);
        sp(c, a.wind_f.frequency(), 700.0 + spd * 6.0, 0.08);
        // listener: inside = the insulated flight deck; outside = distance (the highs go first)
        let lvl = o.level.unwrap_or(1.0) * if inside { 0.85 } else { m::min(1.0, m::pow(90.0 / d, 1.15)) };
        let af = if inside { 1500.0 } else { clamp(16000.0 * m::exp(-d / 700.0), 350.0, 16000.0) };
        sp(c, a.air.frequency(), af, 0.1);
        c.cancel_scheduled_values(a.out.gain(), t);
        c.set_target_at_time(a.out.gain(), lvl, t, 0.06);
        c.set_target_at_time(a.out.gain(), 0.0, t + 0.4, 0.15); // watchdog
    }

    /// `state()`: the params' values as read now (`None` before the first update).
    pub fn state(&self, sfx: &Sfx) -> Option<C130State> {
        let a = self.a.as_ref()?;
        let c = sfx.ctx.as_ref()?;
        Some(C130State {
            freq: a.props.iter().map(|p| c.value(p.o.frequency())).collect(),
            gain: a.props.iter().map(|p| c.value(p.g.gain())).collect(),
            out: c.value(a.out.gain()),
        })
    }

    /// `stop()`
    pub fn stop(&mut self, sfx: &mut Sfx) {
        let Some(a) = &self.a else { return };
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        c.cancel_scheduled_values(a.out.gain(), t);
        c.set_target_at_time(a.out.gain(), 0.0, t, 0.1);
    }

    /// Run one step of a golden script (tools/golden/audio/c130audio.mjs).
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        match f {
            "update" => {
                let o = &a[0];
                let i = C130In {
                    eng: o["eng"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|e| C130Eng {
                            n: num_or(e, "N", f64::NAN),
                            shp: opt(e, "shp"),
                            torque: opt(e, "torque"),
                            run: truthy(e, "run"),
                            beta: opt(e, "beta"),
                        })
                        .collect(),
                    tas: opt(o, "tas"),
                    inside: truthy(o, "inside"),
                    dist: opt(o, "dist"),
                    vr: opt(o, "vr"),
                    level: opt(o, "level"),
                    pans: o.get("pans").and_then(Value::as_array).map(|p| {
                        let v: Vec<f64> = p.iter().map(|x| x.as_f64().unwrap()).collect();
                        [v[0], v[1], v[2], v[3]]
                    }),
                    gtc: opt(o, "gtc"),
                    bleed: truthy(o, "bleed"),
                };
                self.update(sfx, &i);
            }
            "stop" => self.stop(sfx),
            _ => panic!("c130audio step {f}"),
        }
    }
}
