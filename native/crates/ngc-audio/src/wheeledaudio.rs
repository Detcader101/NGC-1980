//! `game/js/units/wheeled/wheeledaudio.js` (`class WheeledAudio`): the wheeled vehicles' sound, on the game's bus.
//! The engine by type (petrol four, air-cooled flat four, multifuel diesel six: a pulse-train periodic wave through a
//! load-opened low-pass, the exhaust bark, the crank rumble, combustion clatter gated at the firing rate, intake hiss,
//! the cooling fan, the turbo), the driveline's gear whine, the tyres (tread howl, roar, squeal) and the surfaces
//! (gravel, mud, sand, wading), wind, the starter, the horn, one-shots (gear changes, stall, impacts, grinds, blowouts);
//! a muffle when inside a closed cab. Golden: tools/golden/audio/wheeledaudio.mjs.
//!
//! **What the program fills each frame**, as motorpool.js `updateAudio` (lines 357-372) does: two instances on
//! `sfx.master` (`own`: the vehicle driven, distance 0, `inside` = first person; `near`: the nearest running vehicle
//! within 110 m of the camera, never inside, at its distance). `set_enabled(true)` when a vehicle is taken,
//! `set_enabled(false)` when none. [`WheeledIn`] from `ngc_ground::wheeled::vehiclefm::VehicleSim` `S` (the look,
//! modelkit.js `lookFrom`, reads the same sim):
//! `rpm = S.eng.rpm`, `running = S.eng.running`, `kmh = S.kmh`, `horn = S.horn`; `id = S.spec.id`,
//! `diesel = S.spec.engine.diesel`, `aircooled = S.spec.engine.aircooled`, `ratios = &S.spec.gearbox.ratios`,
//! `reverse = S.spec.gearbox.reverse`, `spec_wheels = !S.spec.wheels.is_empty()`; `thr = S.eng.thr`,
//! `boost = S.eng.boost`, `starter = S.eng.starter`, `w1 = S.solver.w[1]`, `gear = S.gear`, `range_l = S.range ==
//! Range::L`, `battery = S.battery`; per wheel ([`WheelIn`]) `contact`, `ts.slide`, `ts.slip_v`, `surf as f64`,
//! `depth_w`, `r`; the step's events (`S.events`: `e` and the `speed` field of an impact).

use crate::script::num;
use crate::sfx::Sfx;
use crate::{AudioCtx, Buffer, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;
use std::f64::consts::PI;

/// A wheel as the update reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelIn {
    pub contact: bool,
    /// `W.ts.slide`
    pub slide: f64,
    /// `W.ts.slipV`
    pub slip_v: f64,
    /// `W.surf` (tyre.js SURF index)
    pub surf: f64,
    /// `W.depthW`
    pub depth_w: f64,
    pub r: f64,
}

/// One of the sim's events (`{ e, speed }`; `speed` NaN when the event has none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelEv<'a> {
    pub e: &'a str,
    pub speed: f64,
}

/// What `update(L, sim, dt, inside, distance)` reads (see the module's notes for where each comes from).
#[derive(Clone, Copy, Debug)]
pub struct WheeledIn<'a> {
    pub rpm: f64,
    pub running: bool,
    pub kmh: f64,
    pub horn: bool,
    pub id: &'a str,
    pub diesel: bool,
    pub aircooled: bool,
    pub ratios: &'a [f64],
    pub reverse: f64,
    /// `spec.wheels[0]` exists
    pub spec_wheels: bool,
    pub thr: f64,
    /// `sim.eng.boost` (NaN for undefined: `|| 0`)
    pub boost: f64,
    pub starter: bool,
    /// `sim.solver.w[1]`: the output shaft's speed
    pub w1: f64,
    pub gear: i32,
    /// `sim.range === 'L'`
    pub range_l: bool,
    pub wheels: &'a [WheelIn],
    pub battery: f64,
    pub events: &'a [WheelEv<'a>],
}

/// `clamp(v, a, b)` (NaN passes through)
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

/// `class WheeledAudio`
pub struct WheeledAudio {
    pub enabled: bool,
    pub noise: Buffer,
    pub out: Node,
    pub muff: Node,
    e_osc: Node,
    e_lp: Node,
    e_g: Node,
    e2: Node,
    e2_lp: Node,
    e2_g: Node,
    sub: Node,
    sub_g: Node,
    cl_f: Node,
    cl_lfo: Node,
    cl_d: Node,
    intake: Node,
    in_g: Node,
    fan: Node,
    fan_g: Node,
    turbo: Node,
    turbo_g: Node,
    whine: Node,
    whine_g: Node,
    howl: Node,
    howl_bp: Node,
    howl_g: Node,
    roar: Node,
    roar_g: Node,
    squeal: Node,
    sq_g: Node,
    sq_d: Node,
    gr_lfo: Node,
    gr_d: Node,
    mud_g: Node,
    water_g: Node,
    wind: Node,
    wind_g: Node,
    starter: Node,
    st_g: Node,
    st_lfo: Node,
    st_d: Node,
    horn_a: Node,
    horn_b: Node,
    horn_g: Node,
    gear: i32,
}

impl WheeledAudio {
    /// `new WheeledAudio(ctx, dest)`: `dest` `None` is the context's destination.
    pub fn new(c: &mut AudioCtx, dest: Option<Node>) -> WheeledAudio {
        let dest = dest.unwrap_or(c.destination());
        let len = c.sample_rate() * 2.0;
        let b = c.create_buffer(1, len as u32, c.sample_rate());
        for i in 0..len as usize {
            let r = (c.random)();
            c.channel_data_mut(b, 0)[i] = (r * 2.0 - 1.0) as f32;
        }
        let out = c.create_gain();
        c.set_value(out.gain(), 0.0);
        let muff = c.create_biquad_filter();
        c.set_type(muff, "lowpass");
        c.set_value(muff.frequency(), 16000.0);
        c.connect(muff, out);
        c.connect(out, dest);
        let noise = |c: &mut AudioCtx, ty: &str, f: f64, q: f64| {
            let s = c.create_buffer_source();
            c.set_buffer(s, Some(b));
            c.set_loop(s, true);
            let fl = c.create_biquad_filter();
            c.set_type(fl, ty);
            c.set_value(fl.frequency(), f);
            // `if (q)`
            if q != 0.0 && !q.is_nan() {
                c.set_value(fl.Q(), q);
            }
            c.connect(s, fl);
            let r = (c.random)();
            c.start_offset(s, 0.0, r * 1.5);
            c.release(s);
            fl
        };
        let gain = |c: &mut AudioCtx, src: Node, to: Node| {
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            c.connect(src, g);
            c.connect(g, to);
            g
        };
        let osc = |c: &mut AudioCtx, ty: &str| {
            let o = c.create_oscillator();
            c.set_type(o, ty);
            o
        };
        // engine: a pulse-train periodic wave (sharp firing pulses), through a load-dependent lowpass
        let n = 32;
        let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
        for k in 1..n {
            let kf = k as f64;
            re[k] = (m::exp(-kf * 0.12) * if k % 2 != 0 { 1.0 } else { 0.7 }) as f32;
            im[k] = (m::exp(-kf * 0.2) * 0.3) as f32;
        }
        let pulse = c.create_periodic_wave(&re, &im, None);
        let e_osc = c.create_oscillator();
        c.set_periodic_wave(e_osc, pulse);
        let e_lp = c.create_biquad_filter();
        c.set_type(e_lp, "lowpass");
        c.set_value(e_lp.frequency(), 400.0);
        c.set_value(e_lp.Q(), 2.5);
        c.connect(e_osc, e_lp);
        let e_g = gain(c, e_lp, muff);
        // 2nd order / exhaust bark
        let e2 = osc(c, "sawtooth");
        let e2_lp = c.create_biquad_filter();
        c.set_type(e2_lp, "lowpass");
        c.set_value(e2_lp.frequency(), 900.0);
        c.connect(e2, e2_lp);
        let e2_g = gain(c, e2_lp, muff);
        // crank-speed rumble
        let sub = osc(c, "sine");
        let sub_g = gain(c, sub, muff);
        // combustion clatter / roughness: noise gated at the firing frequency
        let cl_f = noise(c, "bandpass", 1800.0, 1.4);
        let cl_g = c.create_gain();
        c.set_value(cl_g.gain(), 0.0);
        c.connect(cl_f, cl_g);
        c.connect(cl_g, muff);
        let cl_lfo = c.create_oscillator();
        c.set_periodic_wave(cl_lfo, pulse);
        let cl_d = c.create_gain();
        c.set_value(cl_d.gain(), 0.0);
        c.connect(cl_lfo, cl_d);
        c.connect_param(cl_d, cl_g.gain());
        let intake = noise(c, "bandpass", 1200.0, 0.8);
        let in_g = gain(c, intake, muff);
        let fan = osc(c, "triangle");
        let fan_g = gain(c, fan, muff);
        let turbo = osc(c, "sine");
        let turbo_g = gain(c, turbo, muff);
        // driveline and tyres
        let whine = osc(c, "triangle");
        let whine_g = gain(c, whine, muff);
        let howl = osc(c, "sawtooth");
        let howl_bp = c.create_biquad_filter();
        c.set_type(howl_bp, "bandpass");
        c.set_value(howl_bp.Q(), 6.0);
        c.connect(howl, howl_bp);
        let howl_g = gain(c, howl_bp, muff);
        let roar = noise(c, "lowpass", 300.0, f64::NAN);
        let roar_g = gain(c, roar, muff);
        let squeal = noise(c, "bandpass", 1400.0, 9.0);
        let sq_g = gain(c, squeal, muff);
        let sq_lfo = c.create_oscillator();
        c.set_value(sq_lfo.frequency(), 23.0);
        let sq_d = c.create_gain();
        c.set_value(sq_d.gain(), 0.0);
        c.connect(sq_lfo, sq_d);
        c.connect_param(sq_d, squeal.frequency());
        let gravel = noise(c, "highpass", 2500.0, f64::NAN);
        let gr_g = c.create_gain();
        c.set_value(gr_g.gain(), 0.0);
        c.connect(gravel, gr_g);
        c.connect(gr_g, muff);
        let gr_lfo = osc(c, "square");
        c.set_value(gr_lfo.frequency(), 37.0);
        let gr_d = c.create_gain();
        c.set_value(gr_d.gain(), 0.0);
        c.connect(gr_lfo, gr_d);
        c.connect_param(gr_d, gr_g.gain());
        let mud = noise(c, "lowpass", 180.0, f64::NAN);
        let mud_g = gain(c, mud, muff);
        let water = noise(c, "bandpass", 700.0, 0.6);
        let water_g = gain(c, water, muff);
        let wind = noise(c, "highpass", 600.0, f64::NAN);
        let wind_g = gain(c, wind, muff);
        // starter and horn bypass the muffle partly
        let starter = osc(c, "sawtooth");
        let st_lp = c.create_biquad_filter();
        c.set_type(st_lp, "lowpass");
        c.set_value(st_lp.frequency(), 900.0);
        c.connect(starter, st_lp);
        let st_g = gain(c, st_lp, muff);
        let st_lfo = osc(c, "square");
        let st_d = c.create_gain();
        c.set_value(st_d.gain(), 0.0);
        c.connect(st_lfo, st_d);
        c.connect_param(st_d, st_g.gain());
        let horn_a = osc(c, "square");
        let horn_b = osc(c, "square");
        let horn_bp = c.create_biquad_filter();
        c.set_type(horn_bp, "bandpass");
        c.set_value(horn_bp.Q(), 2.0);
        c.set_value(horn_bp.frequency(), 900.0);
        c.connect(horn_a, horn_bp);
        c.connect(horn_b, horn_bp);
        let horn_g = gain(c, horn_bp, out);
        for o in [e_osc, e2, sub, cl_lfo, fan, turbo, whine, howl, sq_lfo, gr_lfo, starter, st_lfo, horn_a, horn_b] {
            c.start(o);
        }
        WheeledAudio {
            enabled: false,
            noise: b,
            out,
            muff,
            e_osc,
            e_lp,
            e_g,
            e2,
            e2_lp,
            e2_g,
            sub,
            sub_g,
            cl_f,
            cl_lfo,
            cl_d,
            intake,
            in_g,
            fan,
            fan_g,
            turbo,
            turbo_g,
            whine,
            whine_g,
            howl,
            howl_bp,
            howl_g,
            roar,
            roar_g,
            squeal,
            sq_g,
            sq_d,
            gr_lfo,
            gr_d,
            mud_g,
            water_g,
            wind,
            wind_g,
            starter,
            st_g,
            st_lfo,
            st_d,
            horn_a,
            horn_b,
            horn_g,
            gear: 0,
        }
    }

    /// `setEnabled(on)`: the whole voice faded in or out (0.1 s). (The JS also resumes a suspended context: this one
    /// is never suspended.)
    pub fn set_enabled(&mut self, c: &mut AudioCtx, on: bool) {
        self.enabled = on;
        let t = c.current_time();
        c.set_target_at_time(self.out.gain(), if on { 0.9 } else { 0.0 }, t, 0.1);
    }

    /// `thump(f0, f1, dur, vol = 0.2, type = 'lowpass')`: a one-shot noise thump / clunk.
    pub fn thump(&self, c: &mut AudioCtx, f0: f64, f1: f64, dur: f64, vol: f64, ty: &str) {
        let t = c.current_time();
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(self.noise));
        let fl = c.create_biquad_filter();
        c.set_type(fl, ty);
        c.set_value_at_time(fl.frequency(), f0, t);
        c.exponential_ramp_to_value_at_time(fl.frequency(), m::max(20.0, f1), t + dur);
        let g = c.create_gain();
        c.set_value_at_time(g.gain(), vol, t);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.001, t + dur);
        c.connect(s, fl);
        c.connect(fl, g);
        c.connect(g, self.muff);
        let r = (c.random)();
        c.start_offset(s, t, r);
        c.stop_at(s, t + dur + 0.05);
        for n in [s, fl, g] {
            c.release(n);
        }
    }

    /// `update(L, sim, dt, inside = false, distance = 0)`: `l` `None` is a missing look (nothing happens).
    pub fn update(&mut self, c: &mut AudioCtx, l: Option<&WheeledIn>, inside: bool, distance: f64) {
        let Some(s) = l else { return };
        if !self.enabled {
            return;
        }
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: Param, v: f64, k: f64| c.set_target_at_time(p, v, t, k);
        let (id, diesel, aircooled) = (s.id, s.diesel, s.aircooled);
        let cyl = if diesel { 6.0 } else { 4.0 };
        let mil = id == "m151" || id == "m35";
        let (rpm, run) = (s.rpm, s.running);
        let fire = rpm / 60.0 * cyl / 2.0;
        let load = clamp(s.thr, 0.0, 1.0);
        let boost = if s.boost == 0.0 || s.boost.is_nan() { 0.0 } else { s.boost };
        let far = m::pow(clamp(1.0 - distance / 400.0, 0.0, 1.0), 2.0);
        let near = 1.0 / (1.0 + distance * 0.05);
        let vol = far * near;
        // engine
        let on = if run { 1.0 } else { 0.0 };
        sp(c, self.e_osc.frequency(), m::max(4.0, fire), 0.05);
        sp(c, self.e2.frequency(), m::max(4.0, fire * (if diesel { 1.0 } else { 2.0 })), 0.05);
        sp(c, self.sub.frequency(), m::max(4.0, rpm / 60.0), 0.05);
        sp(c, self.cl_lfo.frequency(), m::max(4.0, fire), 0.05);
        let lp = (if diesel { 260.0 } else { 320.0 })
            + fire * (if diesel { 4.0 } else { 6.0 })
            + load * (if diesel { 900.0 } else { 1600.0 });
        sp(c, self.e_lp.frequency(), lp, 0.05);
        sp(c, self.e2_lp.frequency(), lp * 1.3, 0.05);
        let e_vol = on * vol * (0.16 + 0.22 * load) * (if aircooled { 0.8 } else { 1.0 });
        sp(c, self.e_g.gain(), e_vol, 0.05);
        sp(c, self.e2_g.gain(), on * vol * (0.02 + 0.05 * load) * (if aircooled { 1.6 } else { 1.0 }), 0.05);
        sp(c, self.sub_g.gain(), on * vol * 0.12, 0.05);
        // clatter: diesel knock (hard at low rpm / load), air-cooled valve clatter; a petrol engine is smoother
        let knock = if diesel {
            0.25 * (0.4 + 0.6 * load) * (1.3 - m::min(1.0, rpm / 2600.0))
        } else if aircooled {
            0.1
        } else {
            0.035
        };
        sp(c, self.cl_d.gain(), on * vol * knock, 0.05);
        sp(c, self.cl_f.frequency(), if diesel { 1500.0 + rpm * 0.4 } else { 2400.0 }, 0.05);
        sp(
            c,
            self.in_g.gain(),
            on * vol * (if diesel { 0.01 } else { 0.05 }) * load * clamp(rpm / 3000.0, 0.0, 1.0),
            0.05,
        );
        sp(c, self.intake.frequency(), 700.0 + rpm * 0.4, 0.05);
        sp(c, self.fan.frequency(), rpm / 60.0 * (if aircooled { 2.0 * 28.0 } else { 6.0 }), 0.05);
        sp(
            c,
            self.fan_g.gain(),
            on * vol * (if aircooled { 0.025 } else { 0.006 }) * clamp(rpm / 3000.0, 0.0, 1.3),
            0.05,
        );
        sp(c, self.turbo.frequency(), 1800.0 + 5200.0 * boost, 0.05);
        sp(c, self.turbo_g.gain(), if diesel { on * vol * 0.022 * boost * boost } else { 0.0 }, 0.05);
        // driveline: gear whine (low gears, the M35 transfer), louder inside an open military cab
        let w_out = s.w1.abs();
        let gear_r = if s.gear != 0 {
            if s.gear < 0 { s.reverse } else { s.ratios.get((s.gear - 1) as usize).copied().unwrap_or(f64::NAN) }
        } else {
            0.0
        };
        let wh = if gear_r > 1.5 || s.gear < 0 || s.range_l { 1.0 } else { 0.35 };
        sp(
            c,
            self.whine.frequency(),
            m::max(20.0, w_out * 23.0 / (2.0 * PI) * (if s.range_l { 1.8 } else { 1.0 })),
            0.05,
        );
        sp(
            c,
            self.whine_g.gain(),
            vol * clamp(w_out / 60.0, 0.0, 1.0)
                * (if mil { 0.035 } else { 0.012 })
                * wh
                * (0.4 + 0.6 * load)
                * (if inside { 1.3 } else { 0.7 }),
            0.05,
        );
        // tyres: howl (tread blocks), roar, squeal, surface noises
        let v = s.kmh.abs() / 3.6;
        let (mut slide, mut surf, mut wade, mut n_c) = (0.0, 0.0, 0.0, 0);
        for w in s.wheels {
            if w.contact {
                n_c += 1;
                slide = m::max(slide, w.slide * clamp(w.slip_v / 4.0, 0.0, 1.0));
                surf = w.surf;
                wade = m::max(wade, w.depth_w);
            }
        }
        let hard = surf == 0.0 || surf == 1.0 || surf == 6.0;
        let xc = s.spec_wheels && mil;
        let tyre_r = s.wheels[0].r;
        let tread = if xc { 26.0 } else { 60.0 };
        sp(c, self.howl.frequency(), m::max(20.0, v / (2.0 * PI * tyre_r) * tread), 0.05);
        sp(c, self.howl_bp.frequency(), m::max(40.0, v / (2.0 * PI * tyre_r) * tread), 0.05);
        let ct = if n_c != 0 { 1.0 } else { 0.0 };
        sp(
            c,
            self.howl_g.gain(),
            vol * (if hard && n_c != 0 { 1.0 } else { 0.0 })
                * clamp(v / 25.0, 0.0, 1.0)
                * (if xc { 0.06 } else { 0.015 }),
            0.05,
        );
        sp(c, self.roar_g.gain(), vol * ct * clamp(v / 30.0, 0.0, 1.0) * 0.12, 0.05);
        sp(c, self.roar.frequency(), 180.0 + v * 12.0, 0.05);
        sp(c, self.sq_g.gain(), vol * (if hard { 1.0 } else { 0.0 }) * clamp(slide * 1.5, 0.0, 1.0) * 0.12, 0.03);
        sp(c, self.sq_d.gain(), 120.0 * clamp(slide, 0.0, 1.0), 0.05);
        sp(c, self.squeal.frequency(), 1100.0 + 400.0 * clamp(slide, 0.0, 1.0), 0.05);
        let gravel = if (surf == 2.0 || surf == 7.0) && n_c != 0 { clamp(v / 12.0, 0.0, 1.0) } else { 0.0 };
        sp(c, self.gr_d.gain(), vol * gravel * 0.07, 0.05);
        sp(c, self.gr_lfo.frequency(), 18.0 + v * 3.0, 0.05);
        sp(
            c,
            self.mud_g.gain(),
            vol * ((if surf == 5.0 && n_c != 0 { 1.0 } else { 0.0 }) * clamp((v + slide * 4.0) / 8.0, 0.0, 1.0) * 0.2
                + (if surf == 4.0 && n_c != 0 { 1.0 } else { 0.0 }) * clamp(v / 10.0, 0.0, 1.0) * 0.06),
            0.05,
        );
        sp(c, self.water_g.gain(), vol * clamp(wade * 2.0, 0.0, 1.0) * clamp(v / 4.0, 0.0, 1.0) * 0.3, 0.05);
        sp(c, self.wind_g.gain(), vol * clamp(m::pow(v / 30.0, 2.0), 0.0, 1.0) * (if mil { 0.12 } else { 0.06 }), 0.05);
        sp(c, self.wind.frequency(), 500.0 + v * 15.0, 0.05);
        // starter: whirr with compression beats (one per cylinder pair per rev)
        let crank = s.starter;
        sp(c, self.starter.frequency(), if crank { 180.0 + rpm * 0.5 } else { 60.0 }, 0.05);
        sp(c, self.st_lfo.frequency(), m::max(2.0, rpm / 60.0 * cyl / 2.0), 0.05);
        sp(c, self.st_g.gain(), if crank { vol * 0.05 } else { 0.0 }, 0.02);
        sp(c, self.st_d.gain(), if crank { vol * 0.05 } else { 0.0 }, 0.02);
        // horn
        let horn = s.horn && s.battery > 0.05;
        let (ha, hb) = if mil {
            (if id == "m35" { 340.0 } else { 410.0 }, if id == "m35" { 342.0 } else { 413.0 })
        } else if id == "beetle" {
            (440.0, 440.0)
        } else {
            (370.0, 466.0)
        };
        sp(c, self.horn_a.frequency(), ha, 0.05);
        sp(c, self.horn_b.frequency(), hb, 0.05);
        sp(c, self.horn_g.gain(), if horn { vol * 0.12 } else { 0.0 }, 0.01);
        // one-shots: gear changes, stall, start, impacts
        if s.gear != self.gear {
            self.thump(c, 500.0, 120.0, 0.12, vol * (if mil { 0.2 } else { 0.1 }), "lowpass");
            self.gear = s.gear;
        }
        for e in s.events {
            match e.e {
                "stall" | "drowned" | "hydrolock" => self.thump(c, 300.0, 40.0, 0.5, vol * 0.3, "lowpass"),
                "impact" => self.thump(c, 900.0, 60.0, 0.35, vol * clamp(e.speed / 8.0, 0.1, 0.7), "lowpass"),
                "grind" => self.thump(c, 3500.0, 1800.0, 0.25, vol * 0.15, "bandpass"),
                "blowout" => self.thump(c, 2000.0, 100.0, 0.25, vol * 0.5, "lowpass"),
                _ => {}
            }
        }
        // inside a closed civilian car the world is muffled; the open military cabs much less
        sp(c, self.muff.frequency(), if inside { if mil { 6000.0 } else { 2200.0 } } else { 16000.0 }, 0.2);
    }

    /// `dispose()`
    pub fn dispose(&self, c: &mut AudioCtx) {
        c.disconnect(self.out);
    }
}

/// The golden script's driver (tools/golden/audio/wheeledaudio.mjs): two instances, `own` and `near`.
#[derive(Default)]
pub struct WheeledScript {
    own: Option<WheeledAudio>,
    near: Option<WheeledAudio>,
}
impl WheeledScript {
    pub fn new() -> WheeledScript {
        WheeledScript::default()
    }
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        let master = sfx.master;
        let c = sfx.ctx.as_mut().unwrap();
        let which = match a[0].as_str().unwrap() {
            "own" => &mut self.own,
            _ => &mut self.near,
        };
        match f {
            "make" => *which = Some(WheeledAudio::new(c, master)),
            "enable" => which.as_mut().unwrap().set_enabled(c, a[1].as_bool().unwrap()),
            "dispose" => which.as_ref().unwrap().dispose(c),
            "update" => {
                let d = &a[2];
                let n = |o: &Value, k: &str| o.get(k).map_or(f64::NAN, num);
                let b = |o: &Value, k: &str| o.get(k).and_then(Value::as_bool).unwrap_or(false);
                let spec = &d["spec"];
                let ratios: Vec<f64> = spec["ratios"].as_array().unwrap().iter().map(num).collect();
                let wheels: Vec<WheelIn> = d["wheels"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|w| WheelIn {
                        contact: b(w, "contact"),
                        slide: n(w, "slide"),
                        slip_v: n(w, "slipV"),
                        surf: n(w, "surf"),
                        depth_w: n(w, "depthW"),
                        r: n(w, "r"),
                    })
                    .collect();
                let events: Vec<WheelEv> = d["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| WheelEv { e: e["e"].as_str().unwrap(), speed: n(e, "speed") })
                    .collect();
                let l = &a[1];
                let inp = (!l.is_null()).then(|| WheeledIn {
                    rpm: n(l, "rpm"),
                    running: b(l, "running"),
                    kmh: n(l, "kmh"),
                    horn: b(l, "horn"),
                    id: spec["id"].as_str().unwrap(),
                    diesel: b(spec, "diesel"),
                    aircooled: b(spec, "aircooled"),
                    ratios: &ratios,
                    reverse: n(spec, "reverse"),
                    spec_wheels: spec["wheels"].as_u64().unwrap() > 0,
                    thr: n(d, "thr"),
                    boost: n(d, "boost"),
                    starter: b(d, "starter"),
                    w1: n(d, "w1"),
                    gear: d["gear"].as_i64().unwrap() as i32,
                    range_l: d["range"].as_str() == Some("L"),
                    wheels: &wheels,
                    battery: n(d, "battery"),
                    events: &events,
                });
                which.as_mut().unwrap().update(c, inp.as_ref(), a[4].as_bool().unwrap(), num(&a[5]))
            }
            _ => panic!("wheeledaudio step {f}"),
        }
    }
}
