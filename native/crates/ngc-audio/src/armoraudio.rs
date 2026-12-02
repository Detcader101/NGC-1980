//! `game/js/units/armor/armoraudio.js` (`class ArmorAudio`): the tracked vehicles' sound, on the game's bus. The
//! diesel (firing pulses through a load-opened low-pass, the bark, a sub rumble), the M60's two cooling fans or the
//! M113's Roots blower, the supercharger whistle, the starter's grind and gear whine; the tracks (link clank, squeal,
//! rumble), water, wind, brakes; the M60's turret hydraulics, servo whine, valve hiss and gyros; one-shots: the engine
//! catching, range shifts, the main gun (with the breech and the case inside), the machine guns, switches, hatches,
//! loads, impacts at a distance. Inside, everything goes through the hull's low-pass. Golden:
//! tools/golden/audio/armoraudio.mjs.
//!
//! **What the program fills each frame**, as armorcraft.js does (one `ArmorAudio` per tank, made on first need with
//! `new` then [`ArmorAudio::init`]): while the tank is the one driven or (running or cranking) within 350 m of the
//! camera, [`ArmorAudio::update`]`(&ArmorIn, veh, inside, cam)` (`veh` `"m60"` / `"m113"`; `inside` = driven and in
//! the hull or at a sight; `cam` the camera's position); otherwise the program fades `out` to 0 itself
//! (`ctx.set_target_at_time(a.out().gain(), 0, now, 0.2)`, armorcraft.js line 848). [`ArmorIn`] from
//! `ngc_ground::armor` (the M60A3 `m60a3::Tank` / the M113): `fm` its `trackfm::TrackSim`: `w = fm.eng.w`,
//! `running = fm.eng.running`, `load = fm.eng.load`, `starter = fm.ctl.starter`, `brake = fm.ctl.brake`, `range =
//! fm.range`, `spr = fm.spr`, `sprocket_r` / `pitch` from the vehicle's parameters `TRACK`, `load_t = fm.load`, `mass =
//! fm.mass`, `yaw_rate` / `fwd` / `speed` from `fm.out`, `depth = fm.water.depth`, `pos = fm.pos`; the M60's turret:
//! `hyd_p = Some(tank.hyd_p)`, `az_rate`, `el_rate`, `gyro = Some(tank.gyro)` (`None` / NaN for the M113). Events:
//! `main_gun()` / `mg(weapon)` on a shot, `loaded()`, `click(relay)` on switches, `hatch(shut, mine)` when a hatch
//! crosses 0.02, `impact(big, distance to the ear)` for a round landing (armorgunnery.js line 69).

use crate::script::num;
use crate::sfx::Sfx;
use crate::{AudioCtx, Buffer, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;

/// What `update(V, veh, o)` reads (see the module's notes). NaN stands for undefined where `|| 0` reads it.
#[derive(Clone, Copy, Debug)]
pub struct ArmorIn<'a> {
    pub w: f64,
    pub running: bool,
    pub load: f64,
    pub starter: bool,
    pub brake: f64,
    pub range: &'a str,
    pub spr: [f64; 2],
    pub sprocket_r: f64,
    pub pitch: f64,
    /// `fm.load`: the two tracks' ground load
    pub load_t: [f64; 2],
    pub mass: f64,
    pub yaw_rate: f64,
    pub fwd: f64,
    pub speed: f64,
    pub depth: f64,
    pub pos: [f64; 3],
    /// `V.hydP` (`None`: undefined or null, no turret hydraulics)
    pub hyd_p: Option<f64>,
    pub az_rate: f64,
    pub el_rate: f64,
    /// `V.gyro` (`None`: undefined)
    pub gyro: Option<f64>,
}

struct Nodes {
    out: Node,
    muff: Node,
    fire: Node,
    fire_lp: Node,
    fire_g: Node,
    bark_n: Node,
    bark_d: Node,
    sub: Node,
    sub_g: Node,
    fan: Node,
    fan_f: Node,
    fan_g: Node,
    fan_n: Node,
    fan_ng: Node,
    sc: Node,
    sc_g: Node,
    st: Node,
    st_g: Node,
    clk: Node,
    clk_n: Node,
    clk_d: Node,
    clk2: Node,
    clk2_d: Node,
    sq: Node,
    sq_g: Node,
    sq_lfo_g: Node,
    rum_g: Node,
    wat_g: Node,
    wind_g: Node,
    hyd: Node,
    hyd_g: Node,
    srv: Node,
    srv_g: Node,
    fan2: Node,
    fan2_f: Node,
    fan2_g: Node,
    st_w: Node,
    st_wf: Node,
    st_wg: Node,
    brk_g: Node,
    hiss_g: Node,
    gyr: Node,
    gyr_g: Node,
    noise: Buffer,
}

/// `class ArmorAudio`
pub struct ArmorAudio {
    dest: Option<Node>,
    n: Option<Box<Nodes>>,
    /// `this._run` (undefined at first)
    run: Option<bool>,
    /// `this._rng`
    rng: Option<String>,
    /// `this.inside` (undefined at first: false)
    pub inside: bool,
}

impl ArmorAudio {
    /// `new ArmorAudio(ctx, dest)`: nothing is built until [`ArmorAudio::init`]. `dest` `None`: the destination.
    pub fn new(dest: Option<Node>) -> ArmorAudio {
        ArmorAudio { dest, n: None, run: None, rng: None, inside: false }
    }

    /// `this.built`
    pub fn built(&self) -> bool {
        self.n.is_some()
    }

    /// `this.out` (once built)
    pub fn out(&self) -> Option<Node> {
        self.n.as_ref().map(|n| n.out)
    }

    /// `init()`: builds the voices on the first call (the JS resumes a suspended context on later calls: this one
    /// is never suspended; the JS's own-context branch for the dev page is not ported).
    pub fn init(&mut self, c: &mut AudioCtx) {
        if self.n.is_some() {
            return;
        }
        let len = c.sample_rate() * 2.0;
        let b = c.create_buffer(1, len as u32, c.sample_rate());
        for i in 0..len as usize {
            let r = (c.random)();
            c.channel_data_mut(b, 0)[i] = (r * 2.0 - 1.0) as f32;
        }
        let out = c.create_gain();
        c.set_value(out.gain(), 0.6);
        let dest = self.dest.unwrap_or(c.destination());
        c.connect(out, dest);
        let muff = c.create_biquad_filter();
        c.set_type(muff, "lowpass");
        c.set_value(muff.frequency(), 18000.0);
        c.connect(muff, out);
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
        let gain = |c: &mut AudioCtx, src: Node| {
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            c.connect(src, g);
            c.connect(g, muff);
            g
        };
        let osc = |c: &mut AudioCtx, ty: &str| {
            let o = c.create_oscillator();
            c.set_type(o, ty);
            o
        };
        let filt = |c: &mut AudioCtx, ty: &str| {
            let f = c.create_biquad_filter();
            c.set_type(f, ty);
            f
        };
        let gain0 = |c: &mut AudioCtx| {
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            g
        };
        // ---- engine: a pulse wave at the firing frequency (sharp pulses = harmonics), low-passed
        let nn = 32;
        let (mut re, im) = (vec![0.0f32; nn], vec![0.0f32; nn]);
        for k in 1..nn {
            re[k] = (m::exp(-(k as f64) * 0.09) * if k % 3 == 0 { 1.2 } else { 1.0 }) as f32;
        }
        let fire = c.create_oscillator();
        let wv = c.create_periodic_wave(&re, &im, None);
        c.set_periodic_wave(fire, wv);
        let fire_lp = filt(c, "lowpass");
        c.set_value(fire_lp.Q(), 1.4);
        c.connect(fire, fire_lp);
        let fire_g = gain(c, fire_lp);
        // bark: noise amplitude-modulated by the firing pulses
        let bark_n = noise(c, "bandpass", 500.0, 0.8);
        let bark_g = gain0(c);
        c.connect(bark_n, bark_g);
        let bark_d = gain0(c);
        c.connect(fire, bark_d);
        c.connect_param(bark_d, bark_g.gain());
        c.connect(bark_g, muff);
        // sub rumble (an octave below, half-order: uneven firing / structure)
        let sub = osc(c, "triangle");
        let sub_g = gain(c, sub);
        // fan / blower whine and the supercharger whistle
        let fan = osc(c, "sawtooth");
        let fan_f = filt(c, "bandpass");
        c.set_value(fan_f.Q(), 6.0);
        c.connect(fan, fan_f);
        let fan_g = gain(c, fan_f);
        let fan_n = noise(c, "bandpass", 1200.0, 1.5);
        let fan_ng = gain(c, fan_n);
        let sc = osc(c, "sine");
        let sc_g = gain(c, sc);
        // starter
        let st = osc(c, "square");
        let st_f = filt(c, "lowpass");
        c.set_value(st_f.frequency(), 600.0);
        c.connect(st, st_f);
        let st_g = gain(c, st_f);
        // ---- tracks: clank pulses (noise gated by a fast pulse wave), squeal, rumble
        let (mut pr, pi) = (vec![0.0f32; 24], vec![0.0f32; 24]);
        for v in pr.iter_mut().skip(1) {
            *v = 1.0;
        }
        let clk = c.create_oscillator();
        let wv = c.create_periodic_wave(&pr, &pi, None);
        c.set_periodic_wave(clk, wv);
        let clk_n = noise(c, "bandpass", 1400.0, 1.2);
        let clk_g = gain0(c);
        c.connect(clk_n, clk_g);
        let clk_d = gain0(c);
        c.connect(clk, clk_d);
        c.connect_param(clk_d, clk_g.gain());
        c.connect(clk_g, muff);
        let clk2 = c.create_oscillator();
        let wv = c.create_periodic_wave(&pr, &pi, None);
        c.set_periodic_wave(clk2, wv);
        let clk2_n = noise(c, "bandpass", 700.0, 1.0);
        let clk2_g = gain0(c);
        c.connect(clk2_n, clk2_g);
        let clk2_d = gain0(c);
        c.connect(clk2, clk2_d);
        c.connect_param(clk2_d, clk2_g.gain());
        c.connect(clk2_g, muff);
        let sq = noise(c, "bandpass", 3200.0, 18.0);
        let sq_g = gain(c, sq);
        let sq_lfo = c.create_oscillator();
        c.set_value(sq_lfo.frequency(), 5.0);
        let sq_lfo_g = gain0(c);
        c.connect(sq_lfo, sq_lfo_g);
        c.connect_param(sq_lfo_g, sq.frequency());
        let rum = noise(c, "lowpass", 120.0, f64::NAN);
        let rum_g = gain(c, rum);
        let wat = noise(c, "lowpass", 500.0, f64::NAN);
        let wat_g = gain(c, wat);
        let wind = noise(c, "highpass", 1200.0, f64::NAN);
        let wind_g = gain(c, wind);
        // ---- turret: hydraulic pump hum + servo whine
        let hyd = osc(c, "sawtooth");
        c.set_value(hyd.frequency(), 400.0);
        let hyd_f = filt(c, "lowpass");
        c.set_value(hyd_f.frequency(), 900.0);
        c.connect(hyd, hyd_f);
        let hyd_g = gain(c, hyd_f);
        let srv = osc(c, "triangle");
        let srv_g = gain(c, srv);
        // polish: the second cooling fan, the starter motor's gear whine, brake squeal, the valve hiss
        let fan2 = osc(c, "sawtooth");
        let fan2_f = filt(c, "bandpass");
        c.set_value(fan2_f.Q(), 6.0);
        c.connect(fan2, fan2_f);
        let fan2_g = gain(c, fan2_f);
        let st_w = osc(c, "sawtooth");
        let st_wf = filt(c, "bandpass");
        c.set_value(st_wf.Q(), 4.0);
        c.connect(st_w, st_wf);
        let st_wg = gain(c, st_wf);
        let brk = noise(c, "bandpass", 3800.0, 22.0);
        let brk_g = gain(c, brk);
        let hiss = noise(c, "bandpass", 2200.0, 1.5);
        let hiss_g = gain(c, hiss);
        // the stabiliser's gyros running up after turret power on
        let gyr = osc(c, "sine");
        let gyr_g = gain(c, gyr);
        for o in [fire, sub, fan, fan2, st_w, sc, st, clk, clk2, sq_lfo, hyd, srv, gyr] {
            c.start(o);
        }
        self.n = Some(Box::new(Nodes {
            out,
            muff,
            fire,
            fire_lp,
            fire_g,
            bark_n,
            bark_d,
            sub,
            sub_g,
            fan,
            fan_f,
            fan_g,
            fan_n,
            fan_ng,
            sc,
            sc_g,
            st,
            st_g,
            clk,
            clk_n,
            clk_d,
            clk2,
            clk2_d,
            sq,
            sq_g,
            sq_lfo_g,
            rum_g,
            wat_g,
            wind_g,
            hyd,
            hyd_g,
            srv,
            srv_g,
            fan2,
            fan2_f,
            fan2_g,
            st_w,
            st_wf,
            st_wg,
            brk_g,
            hiss_g,
            gyr,
            gyr_g,
            noise: b,
        }));
    }

    /// `update(V, veh, { inside, cam })`
    pub fn update(&mut self, c: &mut AudioCtx, v_in: &ArmorIn, veh: &str, inside: bool, cam: Option<[f64; 3]>) {
        if self.n.is_none() {
            return;
        }
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: Param, v: f64, k: f64| c.set_target_at_time(p, v, t, k);
        let s = v_in;
        let rpm = s.w * 9.549;
        let run = if s.running { 1.0 } else { 0.0 };
        let load = m::max(0.0, m::min(1.0, s.load));
        let m60 = veh != "m113";
        let pick = |a: f64, b: f64| if m60 { a } else { b };
        // engine: firing frequency and brightness
        let ff = m::max(1.0, rpm / 60.0 * 6.0);
        {
            let n = self.n.as_ref().unwrap();
            sp(c, n.fire.frequency(), ff, 0.05);
            sp(c, n.fire_lp.frequency(), 180.0 + ff * pick(2.2, 3.0) * (0.6 + 0.8 * load), 0.05);
            let ev = if run != 0.0 {
                0.06 + 0.12 * load
            } else if rpm > 60.0 {
                0.04 * rpm / 300.0
            } else {
                0.0
            };
            sp(c, n.fire_g.gain(), ev * (if inside { 1.4 } else { 1.0 }), 0.05);
            sp(c, n.bark_d.gain(), run * (0.04 + 0.1 * load), 0.05);
            sp(c, n.bark_n.frequency(), if m60 { 380.0 + 300.0 * load } else { 700.0 + 500.0 * load }, 0.05);
            sp(c, n.sub.frequency(), ff / 2.0, 0.05);
            sp(
                c,
                n.sub_g.gain(),
                (if run != 0.0 { 0.05 + 0.06 * load } else { 0.0 }) * (if inside { 1.8 } else { 1.0 }),
                0.05,
            );
            // fans (M60: big cooling fans geared to the crank) / Roots blower (6V53)
            let fan_hz = if m60 { rpm / 60.0 * 3.1 * 12.0 } else { rpm / 60.0 * 2.0 * 3.0 * 1.8 };
            sp(c, n.fan.frequency(), m::max(20.0, fan_hz), 0.05);
            sp(c, n.fan_f.frequency(), m::max(100.0, fan_hz * 1.02), 0.05);
            sp(c, n.fan_g.gain(), run * pick(0.03, 0.045) * m::min(1.0, rpm / 1200.0), 0.05);
            sp(c, n.fan2.frequency(), m::max(20.0, fan_hz * pick(1.017, 2.0)), 0.05);
            sp(c, n.fan2_f.frequency(), m::max(100.0, fan_hz * pick(1.03, 2.02)), 0.05);
            sp(c, n.fan2_g.gain(), run * pick(0.026, 0.015) * m::min(1.0, rpm / 1200.0), 0.05);
            sp(c, n.fan_n.frequency(), pick(500.0, 900.0) + rpm * 0.6, 0.05);
            sp(c, n.fan_ng.gain(), run * pick(0.08, 0.045) * m::min(1.0, rpm / 1500.0), 0.05);
            sp(c, n.sc.frequency(), 1500.0 + rpm * pick(1.6, 0.9), 0.05);
            sp(c, n.sc_g.gain(), run * pick(0.006, 0.01) * (0.3 + load), 0.05);
            let cranking = s.starter && !s.running;
            sp(c, n.st.frequency(), 18.0 + rpm / 60.0 * 3.0, 0.05);
            sp(c, n.st_g.gain(), if cranking { 0.12 } else { 0.0 }, 0.02);
            sp(c, n.st_w.frequency(), 260.0 + rpm * 1.4, 0.05);
            sp(c, n.st_wf.frequency(), 500.0 + rpm * 2.5, 0.05);
            sp(c, n.st_wg.gain(), if cranking { 0.035 } else { 0.0 }, 0.03);
        }
        // one-shots on state changes: the engine catching (a cough, then it runs up), a range shift (the clunk)
        if self.run == Some(false) && s.running {
            self.burst(c, 500.0, 70.0, 0.7, 0.45, "lowpass", 0.6, 0.0);
            self.tone(c, 55.0, 90.0, 0.4, 0.25, "sine", 0.0);
        }
        if self.rng.as_deref().is_some_and(|r| r != s.range) && s.running {
            self.burst(c, 260.0, 70.0, 0.18, 0.3, "bandpass", 1.2, 0.0);
            self.tone(c, 95.0, 60.0, 0.14, 0.18, "sine", 0.0);
        }
        self.run = Some(s.running);
        if self.rng.as_deref() != Some(s.range) {
            self.rng = Some(s.range.to_string());
        }
        let n = self.n.as_ref().unwrap();
        // tracks
        let v = ((s.spr[0] + s.spr[1]) / 2.0 * s.sprocket_r).abs();
        let lf = v / s.pitch;
        let on_ground = if s.load_t[0] + s.load_t[1] > 0.2 * s.mass * 9.81 { 1.0 } else { 0.2 };
        sp(c, n.clk.frequency(), m::max(0.5, lf), 0.05);
        sp(c, n.clk_d.gain(), on_ground * m::min(0.5, v * 0.06), 0.05);
        sp(c, n.clk_n.frequency(), 1100.0 + v * 30.0, 0.05);
        sp(c, n.clk2.frequency(), m::max(0.5, lf * 0.5 + 0.3), 0.05);
        sp(c, n.clk2_d.gain(), on_ground * m::min(0.3, v * 0.03), 0.05);
        let turn = s.yaw_rate.abs();
        let slip_lat = m::min(1.0, turn * (v + 1.0) * 0.3);
        sp(c, n.sq_g.gain(), on_ground * slip_lat * 0.05 + (if v > 0.5 && v < 6.0 { 0.006 } else { 0.0 }), 0.05);
        sp(c, n.sq_lfo_g.gain(), 300.0 * slip_lat, 0.05);
        sp(c, n.sq.frequency(), 2800.0 + v * 40.0, 0.05);
        sp(c, n.rum_g.gain(), m::min(0.3, v * 0.025) * on_ground * (if inside { 1.6 } else { 1.0 }), 0.05);
        let vg = s.fwd.abs();
        let brake = if s.brake == 0.0 || s.brake.is_nan() { 0.0 } else { s.brake };
        sp(c, n.brk_g.gain(), if brake > 0.2 && vg > 0.3 && vg < 6.0 { 0.018 * (1.0 - vg / 6.0) } else { 0.0 }, 0.04);
        sp(c, n.wat_g.gain(), if s.depth > 0.3 { m::min(0.25, 0.04 + v * 0.06) } else { 0.0 }, 0.05);
        sp(c, n.wind_g.gain(), if inside { 0.0 } else { m::min(0.06, m::pow(s.speed / 20.0, 2.0) * 0.06) }, 0.05);
        // turret hydraulics (M60)
        match s.hyd_p {
            Some(hyd_p) if m60 => {
                let or0 = |a: f64| if a.is_nan() { 0.0 } else { a };
                let tr = or0(s.az_rate).abs() + or0(s.el_rate).abs() * 2.0;
                sp(c, n.hyd_g.gain(), hyd_p * (if inside { 0.03 } else { 0.008 }), 0.05);
                sp(c, n.hyd.frequency(), 380.0 + 30.0 * hyd_p, 0.05);
                sp(c, n.srv.frequency(), 900.0 + tr * 1800.0, 0.05);
                sp(c, n.srv_g.gain(), m::min(0.05, tr * 0.12) * (if inside { 1.0 } else { 0.3 }), 0.05);
                sp(c, n.hiss_g.gain(), m::min(0.04, tr * 0.1) * hyd_p * (if inside { 1.0 } else { 0.2 }), 0.05);
                let gy = s.gyro.unwrap_or(0.0);
                sp(c, n.gyr.frequency(), 120.0 + 1500.0 * gy, 0.05);
                sp(
                    c,
                    n.gyr_g.gain(),
                    if hyd_p > 0.5 {
                        (if gy < 1.0 { 0.012 + 0.01 * gy } else { 0.004 }) * (if inside { 1.0 } else { 0.15 })
                    } else {
                        0.0
                    },
                    0.3,
                );
            }
            _ => {
                sp(c, n.hyd_g.gain(), 0.0, 0.05);
                sp(c, n.srv_g.gain(), 0.0, 0.05);
                sp(c, n.hiss_g.gain(), 0.0, 0.05);
            }
        }
        // inside: the hull filters the highs; outside: distance from the camera
        sp(c, n.muff.frequency(), if inside { 1100.0 } else { 16000.0 }, 0.1);
        let mut g = 0.6;
        if let (false, Some(cm)) = (inside, cam) {
            let p = s.pos;
            let d = m::hypot3(p[0] - cm[0], p[1] - cm[1], p[2] - cm[2]);
            g = 0.6 * m::min(1.0, 12.0 / m::max(6.0, d));
        }
        sp(c, n.out.gain(), g, 0.1);
        self.inside = inside;
    }

    /// `burst(f0, f1, dur, vol, type = 'bandpass', q = 0.8, delay = 0)` (the JS's `dest` argument is never given:
    /// `out`).
    #[allow(clippy::too_many_arguments)]
    pub fn burst(&self, c: &mut AudioCtx, f0: f64, f1: f64, dur: f64, vol: f64, ty: &str, q: f64, delay: f64) {
        let Some(n) = self.n.as_ref() else { return };
        let t = c.current_time() + delay;
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(n.noise));
        let f = c.create_biquad_filter();
        c.set_type(f, ty);
        c.set_value(f.Q(), q);
        c.set_value_at_time(f.frequency(), f0, t);
        c.exponential_ramp_to_value_at_time(f.frequency(), m::max(20.0, f1), t + dur);
        let g = c.create_gain();
        c.set_value_at_time(g.gain(), vol, t);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.0008, t + dur);
        c.connect(s, f);
        c.connect(f, g);
        c.connect(g, n.out);
        let r = (c.random)();
        c.start_offset(s, t, r);
        c.stop_at(s, t + dur + 0.05);
        for x in [s, f, g] {
            c.release(x);
        }
    }

    /// `tone(f0, f1, dur, vol, type = 'sine', delay = 0)`
    #[allow(clippy::too_many_arguments)]
    pub fn tone(&self, c: &mut AudioCtx, f0: f64, f1: f64, dur: f64, vol: f64, ty: &str, delay: f64) {
        let Some(n) = self.n.as_ref() else { return };
        let t = c.current_time() + delay;
        let (o, g) = (c.create_oscillator(), c.create_gain());
        c.set_type(o, ty);
        c.set_value_at_time(o.frequency(), f0, t);
        c.exponential_ramp_to_value_at_time(o.frequency(), m::max(15.0, f1), t + dur);
        c.set_value_at_time(g.gain(), vol, t);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.0008, t + dur);
        c.connect(o, g);
        c.connect(g, n.out);
        c.start_at(o, t);
        c.stop_at(o, t + dur + 0.05);
        c.release(o);
        c.release(g);
    }

    /// `clang(f, vol, delay = 0)`: metal on metal.
    pub fn clang(&self, c: &mut AudioCtx, f: f64, vol: f64, delay: f64) {
        self.tone(c, f, f * 0.98, 0.35, vol, "triangle", delay);
        self.tone(c, f * 2.76, f * 2.7, 0.2, vol * 0.5, "sine", delay);
        self.burst(c, 4000.0, 2000.0, 0.05, vol * 0.6, "highpass", 0.7, delay);
    }

    /// `mainGun()`: the blast, the thump, the crack, the echo; inside, the breech and the case.
    pub fn main_gun(&self, c: &mut AudioCtx) {
        if !self.built() {
            return;
        }
        let ins = self.inside;
        self.burst(c, if ins { 900.0 } else { 3000.0 }, 60.0, 1.6, if ins { 0.9 } else { 1.0 }, "lowpass", 0.5, 0.0);
        self.tone(c, 70.0, 28.0, 0.9, if ins { 0.9 } else { 0.6 }, "sine", 0.0);
        self.burst(c, 6000.0, 1500.0, 0.08, if ins { 0.2 } else { 0.6 }, "highpass", 0.7, 0.0);
        self.burst(c, 400.0, 80.0, 3.0, 0.25, "lowpass", 0.4, 0.15);
        if ins {
            self.clang(c, 420.0, 0.25, 0.35);
            self.clang(c, 260.0, 0.3, 0.75);
            self.clang(c, 310.0, 0.18, 0.95);
        }
    }

    /// `mg(weapon)`: one report of the coax (`'coax'`) or the .50 (`'mg50'`).
    pub fn mg(&self, c: &mut AudioCtx, weapon: &str) {
        if !self.built() {
            return;
        }
        let (big, ins) = (weapon == "mg50", self.inside);
        let k = if ins { if weapon == "coax" { 0.8 } else { 0.5 } } else { 1.0 };
        self.burst(
            c,
            if big { 1800.0 } else { 2600.0 },
            if big { 200.0 } else { 400.0 },
            if big { 0.13 } else { 0.08 },
            (if big { 0.35 } else { 0.22 }) * k,
            "bandpass",
            0.6,
            0.0,
        );
        self.tone(
            c,
            if big { 110.0 } else { 160.0 },
            if big { 50.0 } else { 80.0 },
            if big { 0.08 } else { 0.05 },
            if big { 0.2 } else { 0.1 },
            "sine",
            0.0,
        );
    }

    /// `click(relay = false)`: a switch thrown (a relay: a heavier clunk).
    pub fn click(&self, c: &mut AudioCtx, relay: bool) {
        if !self.built() {
            return;
        }
        self.burst(c, 5200.0, 2600.0, 0.025, 0.22, "bandpass", 2.0, 0.0);
        if relay {
            self.tone(c, 140.0, 90.0, 0.08, 0.2, "square", 0.02);
            self.burst(c, 700.0, 200.0, 0.12, 0.25, "lowpass", 1.0, 0.02);
        }
    }

    /// `hatch(shut, mine = true)`
    pub fn hatch(&self, c: &mut AudioCtx, shut: bool, mine: bool) {
        if !self.built() {
            return;
        }
        let v = if mine { 1.0 } else { 0.4 };
        if shut {
            self.clang(c, 180.0, 0.35 * v, 0.0);
            self.burst(c, 900.0, 120.0, 0.25, 0.45 * v, "lowpass", 0.8, 0.0);
        } else {
            self.burst(c, 2200.0, 600.0, 0.08, 0.2 * v, "bandpass", 1.5, 0.0);
            self.clang(c, 330.0, 0.12 * v, 0.05);
        }
    }

    /// `loaded()`: the round rammed (heard inside only).
    pub fn loaded(&self, c: &mut AudioCtx) {
        if self.inside {
            self.clang(c, 520.0, 0.2, 0.0);
            self.burst(c, 900.0, 300.0, 0.12, 0.25, "bandpass", 1.0, 0.05);
        }
    }

    /// `impact(big, dist = 100)`: a round landing, late by the speed of sound and muffled with range.
    pub fn impact(&self, c: &mut AudioCtx, big: bool, dist: f64) {
        if !self.built() {
            return;
        }
        let d = m::max(0.0, dist);
        let delay = m::min(6.0, d / 343.0);
        let att = m::min(1.0, 80.0 / m::max(80.0, d));
        if big {
            self.burst(c, 1600.0 * att + 200.0, 60.0, 1.4, 0.7 * att, "lowpass", 0.5, delay);
            self.tone(c, 55.0, 30.0, 0.6, 0.4 * att, "sine", delay);
        } else {
            self.burst(c, 2500.0, 800.0, 0.05, 0.12 * att, "bandpass", 0.8, delay);
        }
    }
}

/// The golden script's driver (tools/golden/audio/armoraudio.mjs): two instances, `m60` and `m113`.
#[derive(Default)]
pub struct ArmorScript {
    a: Vec<(String, ArmorAudio)>,
}
impl ArmorScript {
    pub fn new() -> ArmorScript {
        ArmorScript::default()
    }
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        let master = sfx.master;
        let c = sfx.ctx.as_mut().unwrap();
        let which = a[0].as_str().unwrap();
        if f == "make" {
            self.a.push((which.to_string(), ArmorAudio::new(master)));
            return;
        }
        let x = &mut self.a.iter_mut().find(|(w, _)| w == which).unwrap().1;
        let truthy = |v: Option<&Value>| match v {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(v) => v.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        };
        match f {
            "init" => x.init(c),
            "update" => {
                let d = &a[1];
                let n = |k: &str| d.get(k).map_or(f64::NAN, num);
                let a2 = |k: &str| [num(&d[k][0]), num(&d[k][1])];
                let inp = ArmorIn {
                    w: n("w"),
                    running: truthy(d.get("running")),
                    load: n("load"),
                    starter: truthy(d.get("starter")),
                    brake: n("brake"),
                    range: d["range"].as_str().unwrap(),
                    spr: a2("spr"),
                    sprocket_r: n("sprocketR"),
                    pitch: n("pitch"),
                    load_t: a2("loadT"),
                    mass: n("mass"),
                    yaw_rate: n("yawRate"),
                    fwd: n("fwd"),
                    speed: n("speed"),
                    depth: n("depth"),
                    pos: [num(&d["pos"][0]), num(&d["pos"][1]), num(&d["pos"][2])],
                    hyd_p: d.get("hydP").filter(|v| !v.is_null()).map(num),
                    az_rate: n("azRate"),
                    el_rate: n("elRate"),
                    gyro: d.get("gyro").filter(|v| !v.is_null()).map(num),
                };
                let o = &a[3];
                let cam = o.get("cam").filter(|v| !v.is_null()).map(|p| [num(&p["x"]), num(&p["y"]), num(&p["z"])]);
                x.update(c, &inp, a[2].as_str().unwrap(), truthy(o.get("inside")), cam)
            }
            "mainGun" => x.main_gun(c),
            "mg" => x.mg(c, a[1].as_str().unwrap()),
            "click" => x.click(c, truthy(a.get(1))),
            "hatch" => x.hatch(c, truthy(a.get(1)), a.get(2).is_none_or(|v| truthy(Some(v)))),
            "loaded" => x.loaded(c),
            "impact" => x.impact(c, truthy(a.get(1)), a.get(2).map_or(100.0, num)),
            _ => panic!("armoraudio step {f}"),
        }
    }
}
