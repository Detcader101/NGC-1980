//! The sound lab: renders the game's sound scenarios offline through the crate's own renderer, as the program plays
//! them (a context whose clock is the renderer's, the renderer pulled in 10 ms device blocks of 480 frames at 48 kHz,
//! the game's update every 60 Hz frame), to 32-bit float WAV files for native/tools/audio/analyze.mjs. Also prints
//! each scenario's worst and mean 10 ms block on the audio thread and the most nodes alive.
//!
//!   cd native && cargo run -j 6 --release -p ngc-audio --example lab -- <out-dir> [js|native] [name-filter]
//!
//! `js`: every sound as the ported JS modules make it (the "before"); `native`: the native departures (the rotor
//! voice, the weight and space layers, the master's limiter: the "after"). The scenarios and what each stands for
//! are listed in docs/ngc1980/findings/native-app-sound.md.
//!
//! The man on foot (docs/ngc1980/findings/native-footsound.md): `foot-walk-grass`, `foot-walk-deck`, `foot-mag` are
//! the sound board's own scenarios (`ngc_audio::board`), and `foot-replay` plays the calls a program run on foot
//! wrote down (`<shot>.footsound.jsonl`, the path in `LAB_FOOT`) at their times, through the same `OnFoot`.
use ngc_audio::armoraudio::{ArmorAudio, ArmorIn};
use ngc_audio::board::Board;
use ngc_audio::field::{Field, FieldEvent};
use ngc_audio::infantryaudio::{InfantryAudio, ShotIn};
use ngc_audio::onfoot::{FootCall, OnFoot};
use ngc_audio::rotor::{self, HeliIn, RotorVoice};
use ngc_audio::rotorsound::{Ear, RotorSound, Rotorcraft};
use ngc_audio::sfx::{HueyIn, Sfx};
use ngc_audio::tomcatsound::{TomcatIn, TomcatSound};
use ngc_audio::weight::{Place, Weight};
use ngc_audio::wheeledaudio::{WheelIn, WheeledAudio, WheeledIn};
use ngc_audio::{AudioCtx, Limits, Renderer, mix};
use ngc_core::rng::Mulberry32;
use std::time::{Duration, Instant};

const RATE: f64 = 48000.0;
const BLOCK: usize = 480;
const FRAME: u64 = 800; // 60 Hz

struct Lab {
    sfx: Sfx,
    r: Renderer,
    native: bool,
    mix: Option<mix::Master>,
    weight: Option<Weight>,
    out: [Vec<f32>; 2],
    buf: Vec<f32>,
    worst: Duration,
    total: Duration,
    blocks: u64,
    peak_nodes: usize,
    /// the limiter's deepest gain reduction (dB)
    red: f64,
}

impl Lab {
    fn new(native: bool) -> Lab {
        let (ctx, r) = AudioCtx::with_renderer(RATE, Limits { max_nodes: 2048, max_edges: 8192, queue: 16384 }, true);
        let mut ctx = Some(ctx);
        let mut sfx = Sfx::new();
        sfx.init(|| {
            let mut c = ctx.take().unwrap();
            c.record = false;
            let mut g = Mulberry32::new(1980);
            c.random = Box::new(move || g.next_f64());
            c
        });
        let (mix, weight) = if native {
            let m = mix::Master::install(&mut sfx);
            let w = Weight::new(&mut sfx, m.space_in());
            (Some(m), Some(w))
        } else {
            (None, None)
        };
        Lab {
            sfx,
            r,
            native,
            mix,
            weight,
            out: [Vec::new(), Vec::new()],
            buf: vec![0.0; BLOCK * 2],
            worst: Duration::ZERO,
            total: Duration::ZERO,
            blocks: 0,
            peak_nodes: 0,
            red: 0.0,
        }
    }
    fn c(&mut self) -> &mut AudioCtx {
        self.sfx.ctx.as_mut().unwrap()
    }
    /// Run for `secs`, calling `step(lab, t, frame)` once per 60 Hz frame before that frame's samples.
    fn run(&mut self, secs: f64, mut step: impl FnMut(&mut Lab, f64, u64)) {
        let end = (secs * RATE) as u64;
        let mut next = self.r.frame();
        let start = next;
        let mut k = 0;
        while self.r.frame() < start + end {
            if self.r.frame() >= next {
                let t = (self.r.frame() - start) as f64 / RATE;
                self.sfx.run_timers();
                self.c().poll();
                step(self, t, k);
                k += 1;
                next += FRAME;
            }
            let t0 = Instant::now();
            self.r.render(&mut self.buf);
            let d = t0.elapsed();
            self.worst = self.worst.max(d);
            self.total += d;
            self.blocks += 1;
            self.peak_nodes = self.peak_nodes.max(self.r.live_nodes());
            if let Some(m) = &self.mix {
                let red = m.reduction(self.sfx.ctx.as_ref().unwrap());
                if std::env::var("LAB_DEBUG").is_ok() && self.blocks.is_multiple_of(50) {
                    eprintln!("block {} reduction {red:.2}", self.blocks);
                }
                // (the compressor's own start-up: its meter falls from ~20 dB over the first second, silence or not)
                if self.r.frame() > 2 * RATE as u64 {
                    self.red = self.red.min(red);
                }
            }
            for f in self.buf.chunks(2) {
                self.out[0].push(f[0]);
                self.out[1].push(f[1]);
            }
        }
    }
    fn write(&self, dir: &str, name: &str) {
        let n = self.out[0].len();
        let mut b = Vec::with_capacity(44 + n * 8);
        let u32le = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
        let u16le = |b: &mut Vec<u8>, v: u16| b.extend_from_slice(&v.to_le_bytes());
        b.extend_from_slice(b"RIFF");
        u32le(&mut b, 36 + n as u32 * 8);
        b.extend_from_slice(b"WAVEfmt ");
        u32le(&mut b, 16);
        u16le(&mut b, 3);
        u16le(&mut b, 2);
        u32le(&mut b, RATE as u32);
        u32le(&mut b, RATE as u32 * 8);
        u16le(&mut b, 8);
        u16le(&mut b, 32);
        b.extend_from_slice(b"data");
        u32le(&mut b, n as u32 * 8);
        for i in 0..n {
            b.extend_from_slice(&self.out[0][i].to_le_bytes());
            b.extend_from_slice(&self.out[1][i].to_le_bytes());
        }
        std::fs::write(format!("{dir}/{name}.wav"), b).unwrap();
        let pk = self.out.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()));
        println!(
            "{name}: {:.1} s, peak {:.3} ({:+.1} dBFS); audio thread: worst {:.2} ms, mean {:.3} ms per 10 ms block; {} nodes at most; limiter {:.1} dB",
            n as f64 / RATE,
            pk,
            20.0 * (pk.max(1e-9) as f64).log10(),
            self.worst.as_secs_f64() * 1e3,
            self.total.as_secs_f64() * 1e3 / self.blocks.max(1) as f64,
            self.peak_nodes,
            self.red
        );
    }
}

// ---------------------------------------------------------------- the helicopters
/// A scripted flight state, as both voices read it.
#[derive(Clone, Copy, Default)]
struct Heli {
    nr: f64,
    n1: f64,
    /// fraction of the maximum (the JS's torque gauge is psi: 60 x this)
    torque: f64,
    load: f64,
    vib: f64,
    nz: f64,
    vs: f64,
    /// the aircraft's position and velocity (heading +z), the listener's position (world, m)
    pos: [f64; 3],
    vel: [f64; 3],
    ear: [f64; 3],
    inside: bool,
}

impl Heli {
    fn dist(&self) -> f64 {
        let d = [self.ear[0] - self.pos[0], self.ear[1] - self.pos[1], self.ear[2] - self.pos[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }
    /// main.js `hueySound`: piloted (in the seat) 1, else `max(0, 1 - d / 220)`
    fn js(&self) -> HueyIn {
        HueyIn {
            nr: self.nr,
            n1: self.n1,
            load: self.load,
            torque: self.torque * 60.0,
            vib: self.vib,
            horn: false,
            inside: self.inside,
            spd: (self.vel[0] * self.vel[0] + self.vel[2] * self.vel[2]).sqrt(),
            on: if self.inside { 1.0 } else { (1.0 - self.dist() / 220.0).max(0.0) },
        }
    }
    fn native(&self) -> HeliIn {
        let rel = if self.inside {
            [0.4, 0.6, 1.8]
        } else {
            [self.ear[0] - self.pos[0], self.ear[1] - self.pos[1], self.ear[2] - self.pos[2]]
        };
        let tas = (self.vel[0] * self.vel[0] + self.vel[2] * self.vel[2]).sqrt();
        // the listener faces +x (the flight path crosses in front of him from his left to his right when it flies +z):
        // pan = the source's direction along his right (-z)
        let d = self.dist().max(1.0);
        let pan = if self.inside { 0.0 } else { ((self.pos[2] - self.ear[2]) / d).clamp(-1.0, 1.0) };
        HeliIn {
            nr: self.nr,
            n1: self.n1,
            torque: self.torque,
            load: self.load,
            tas,
            vs: self.vs,
            nz: if self.nz == 0.0 { 1.0 } else { self.nz },
            vib: self.vib,
            inside: self.inside,
            rel,
            vrel: self.vel,
            pan,
            on: 1.0,
        }
    }
}

enum HeliVoice {
    Js,
    Native(Box<RotorVoice>),
    JsAi(RotorSound, &'static str),
}

fn heli_voice(lab: &mut Lab, spec: rotor::Spec, ai: Option<&'static str>) -> HeliVoice {
    if lab.native {
        let noise = lab.sfx.noise.unwrap();
        let dest = lab.sfx.master.unwrap();
        let c = lab.c();
        let w = RotorVoice::waves(c, &spec);
        HeliVoice::Native(Box::new(RotorVoice::new(c, spec, noise, dest, &w)))
    } else if let Some(kind) = ai {
        HeliVoice::JsAi(RotorSound::new(), kind)
    } else {
        HeliVoice::Js
    }
}

fn drive(lab: &mut Lab, v: &mut HeliVoice, h: &Heli) {
    match v {
        HeliVoice::Js => lab.sfx.huey(&h.js()),
        HeliVoice::Native(r) => r.update(lab.sfx.ctx.as_mut().unwrap(), &h.native()),
        HeliVoice::JsAi(rs, kind) => {
            let p = Rotorcraft {
                kind: kind.to_string(),
                x: h.pos[0],
                y: h.pos[1],
                z: h.pos[2],
                vx: Some(h.vel[0]),
                vy: Some(h.vel[1]),
                vz: Some(h.vel[2]),
                nr: Some(h.nr),
                load: Some(h.load),
                nac: None,
                chirp: false,
            };
            rs.update(&mut lab.sfx, &[p], Ear { x: h.ear[0], y: h.ear[1], z: h.ear[2] }, 1.0 / 60.0, 1500.0);
        }
    }
}

fn ease(t: f64, a: f64, b: f64) -> f64 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn hover(inside: bool, ear: [f64; 3]) -> Heli {
    Heli {
        nr: 1.0,
        n1: 0.97,
        torque: 0.68,
        load: 1.0,
        vib: 0.08,
        nz: 1.0,
        vs: 0.0,
        pos: [0.0, 3.0, 0.0],
        vel: [0.0; 3],
        ear,
        inside,
    }
}

fn heli_scenario(lab: &mut Lab, name: &str) -> bool {
    let (spec, ai) = if name.starts_with("ch46") { (rotor::CH46E, Some("ch46")) } else { (rotor::UH1H, None) };
    let mut v = heli_voice(lab, spec, ai);
    match name {
        "heli-start" => lab.run(50.0, |lab, t, _| {
            let mut h = hover(false, [22.0, 0.0, 20.0]);
            h.n1 = 0.6 * ease(t, 1.0, 12.0) + 0.37 * ease(t, 14.0, 30.0);
            h.nr = ease(t, 5.0, 40.0);
            h.torque = 0.05 + 0.25 * h.nr;
            h.load = 0.1 * h.nr * h.nr;
            h.pos = [0.0, 0.0, 0.0];
            drive(lab, &mut v, &h);
        }),
        "heli-hover-seat" => lab.run(8.0, |lab, _, _| drive(lab, &mut v, &hover(true, [0.0; 3]))),
        "heli-hover-30m" | "ch46-hover-30m" => {
            lab.run(8.0, |lab, _, _| drive(lab, &mut v, &hover(false, [-18.0, -2.0, 23.5])))
        }
        "heli-pass" | "ch46-pass" => lab.run(12.0, |lab, t, _| {
            let mut h = hover(false, [0.0, 0.0, 0.0]);
            h.vel = [0.0, 0.0, 55.0];
            h.pos = [30.0, 25.0, -330.0 + 55.0 * t];
            h.torque = 0.75;
            h.load = 1.05;
            h.vib = 0.12;
            drive(lab, &mut v, &h);
        }),
        "heli-descend-turn" => lab.run(10.0, |lab, t, _| {
            let mut h = hover(true, [0.0; 3]);
            let k = ease(t, 1.0, 3.0);
            h.vel = [0.0, -3.0 * k, 25.0];
            h.vs = -3.0 * k;
            h.nz = 1.0 + 0.35 * k;
            h.load = 1.0 + 0.3 * k;
            h.torque = 0.68 - 0.3 * k;
            h.vib = 0.08 + 0.25 * k;
            drive(lab, &mut v, &h);
        }),
        "heli-approach-out" => lab.run(10.0, |lab, t, _| {
            // a descending approach towards the listener: 25 m/s, sinking 3 m/s, from 300 m out
            let mut h = hover(false, [0.0, 0.0, 0.0]);
            h.vel = [0.0, -3.0, 25.0];
            h.vs = -3.0;
            h.pos = [10.0, 60.0 - 3.0 * t, -300.0 + 25.0 * t];
            h.load = 0.95;
            h.torque = 0.35;
            h.vib = 0.15;
            drive(lab, &mut v, &h);
        }),
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------- weapons, blasts
fn inf(lab: &mut Lab) -> InfantryAudio {
    let mut a = InfantryAudio::new(lab.sfx.master);
    a.init(lab.c());
    a
}

fn shot(lab: &mut Lab, a: &InfantryAudio, weapon: &str, dist: f64, place: Place) {
    let c = lab.sfx.ctx.as_mut().unwrap();
    a.shot(c, &ShotIn { weapon, dist, pan: 0.0, crack: None, echo: true });
    if let Some(w) = lab.weight.as_mut() {
        w.report(c, weapon, dist, 0.0, place);
    }
}

fn weapon_scenario(lab: &mut Lab, name: &str) -> bool {
    match name {
        "m16-own" | "m16-own-town" => {
            let a = inf(lab);
            let place = if name.ends_with("town") { Place::Town } else { Place::Open };
            lab.run(5.0, |lab, t, _| {
                if [0.2, 0.9, 1.6, 2.3].iter().any(|s| (t - s).abs() < 0.5 / 60.0) {
                    shot(lab, &a, "M16A1", 0.0, place);
                }
            });
        }
        "m60-own-burst" => {
            let a = inf(lab);
            lab.run(4.0, |lab, t, k| {
                if t > 0.2 && t < 1.1 && k % 6 == 0 {
                    shot(lab, &a, "M60", 0.0, Place::Open);
                }
            });
        }
        "rifle-300m" => {
            let a = inf(lab);
            lab.run(5.0, |lab, t, _| {
                if [0.2, 1.4].iter().any(|s| (t - s).abs() < 0.5 / 60.0) {
                    shot(lab, &a, "M16A1", 300.0, Place::Open);
                }
            });
        }
        "war-rifle-150m" | "war-mg-150m" | "war-m16-150m" | "war-blast-40m" | "war-blast-600m" | "war-tankgun-800m" => {
            // the program's host: ngc_audio::field (the JS's RwAudio as it is, or with the native departures)
            let master = lab.sfx.master;
            let native = lab.native;
            let mut f = Field::new(lab.c(), master, native);
            f.listener([0.0; 3], [0.0, 0.0, 1.0]);
            let (ammo, e, d, rate) = match name {
                "war-rifle-150m" => ("rifle", "shot", 150.0, 30),
                "war-m16-150m" => ("m16", "shot", 150.0, 30),
                "war-mg-150m" => ("mg", "shot", 150.0, 6),
                "war-blast-40m" => ("", "blast", 40.0, 0),
                "war-blast-600m" => ("", "blast", 600.0, 0),
                _ => ("tankgun", "shot", 800.0, 0),
            };
            lab.run(5.0, |lab, t, k| {
                let c = lab.sfx.ctx.as_mut().unwrap();
                f.tick(c);
                let fire = if rate == 0 { k == 12 } else { t > 0.2 && t < 1.2 && k % rate == 0 };
                if fire {
                    let ev = FieldEvent {
                        e: e.into(),
                        x: Some(d),
                        y: Some(0.0),
                        z: 0.0,
                        v: f64::NAN,
                        stumble: f64::NAN,
                        ammo: ammo.into(),
                        big: 1.0,
                        ..Default::default()
                    };
                    f.event(c, lab.weight.as_mut(), ev);
                }
            });
        }
        "busy" => {
            // the busiest the program gets: the Huey hovering 30 m away, your own M16 twice a second, the war's MG
            // bursts at 150 m and a blast every second (between 40 and 600 m) for 10 s
            let mut v = heli_voice(lab, rotor::UH1H, None);
            let a = inf(lab);
            let master = lab.sfx.master;
            let native = lab.native;
            let mut f = Field::new(lab.c(), master, native);
            f.listener([0.0; 3], [0.0, 0.0, 1.0]);
            // LAB_SKIP=rotor,own,mg,blast leaves parts out (to see what costs what)
            let skip = std::env::var("LAB_SKIP").unwrap_or_default();
            lab.run(10.0, |lab, t, k| {
                if !skip.contains("rotor") {
                    drive(lab, &mut v, &hover(false, [-18.0, -2.0, 23.5]));
                }
                if k % 30 == 0 && !skip.contains("own") {
                    shot(lab, &a, "M16A1", 0.0, Place::Open);
                }
                let c = lab.sfx.ctx.as_mut().unwrap();
                f.tick(c);
                let ev = |e: &str, ammo: &str, d: f64| FieldEvent {
                    e: e.into(),
                    x: Some(d),
                    y: Some(0.0),
                    z: 0.0,
                    v: f64::NAN,
                    stumble: f64::NAN,
                    ammo: ammo.into(),
                    big: 1.0,
                    ..Default::default()
                };
                if k % 6 == 0 && !skip.contains("mg") {
                    f.event(c, lab.weight.as_mut(), ev("shot", "m60", 150.0));
                }
                if k % 60 == 30 && !skip.contains("blast") {
                    f.event(c, lab.weight.as_mut(), ev("blast", "", 40.0 + 56.0 * (t % 10.0)));
                }
            });
        }
        "explosion-40m" | "explosion-600m" => {
            let a = inf(lab);
            let d = if name == "explosion-40m" { 40.0 } else { 600.0 };
            lab.run(6.0, |lab, _, k| {
                if k == 12 {
                    let c = lab.sfx.ctx.as_mut().unwrap();
                    a.explosion(c, d, 0.0, 1.0);
                    if let Some(w) = lab.weight.as_mut() {
                        w.blast(c, d, 1.0, 0.0);
                    }
                }
            });
        }
        "huey-rocket-boom" => lab.run(4.0, |lab, _, k| {
            if k == 12 {
                lab.sfx.boom(1.0);
                if let Some(w) = lab.weight.as_mut() {
                    let c = lab.sfx.ctx.as_mut().unwrap();
                    w.blast(c, 250.0, 0.6, 0.0);
                }
            }
        }),
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------- vehicles
fn m60a3(w: f64, running: bool, speed: f64) -> ArmorIn<'static> {
    ArmorIn {
        w,
        running,
        load: if speed > 0.5 { 0.7 } else { 0.1 },
        starter: false,
        brake: 0.0,
        range: "H",
        spr: [speed / 0.33, speed / 0.33],
        sprocket_r: 0.33,
        pitch: 0.16,
        load_t: [24000.0, 24000.0],
        mass: 52600.0,
        yaw_rate: 0.0,
        fwd: speed,
        speed,
        depth: 0.0,
        pos: [0.0, 0.0, 0.0],
        hyd_p: Some(1.0),
        az_rate: 0.0,
        el_rate: 0.0,
        gyro: Some(1.0),
    }
}

fn vehicle_scenario(lab: &mut Lab, name: &str) -> bool {
    match name {
        "tank-gun-out" | "tank-gun-in" => {
            let inside = name.ends_with("in");
            let mut a = ArmorAudio::new(lab.sfx.master);
            a.init(lab.c());
            lab.run(5.0, |lab, _, k| {
                let c = lab.sfx.ctx.as_mut().unwrap();
                a.update(c, &m60a3(80.0, true, 0.0), "m60a3", inside, Some([8.0, 2.0, 6.0]));
                if k == 30 {
                    a.main_gun(c);
                    if let Some(w) = lab.weight.as_mut() {
                        w.report(
                            c,
                            if inside { "M68-inside" } else { "M68" },
                            if inside { 0.0 } else { 10.0 },
                            0.0,
                            Place::Open,
                        );
                    }
                }
            });
        }
        "m60a3-idle" | "m60a3-drive" => {
            let drv = name.ends_with("drive");
            let mut a = ArmorAudio::new(lab.sfx.master);
            a.init(lab.c());
            let mut tracks = lab.weight.as_mut().map(|_| {
                ngc_audio::weight::Engine::new(
                    lab.sfx.ctx.as_mut().unwrap(),
                    lab.sfx.noise.unwrap(),
                    lab.sfx.master.unwrap(),
                    ngc_audio::weight::DIESEL_V12,
                )
            });
            lab.run(8.0, |lab, t, _| {
                let c = lab.sfx.ctx.as_mut().unwrap();
                let (w, sp) =
                    if drv { (90.0 + 140.0 * ease(t, 0.5, 4.0), 7.0 * ease(t, 1.0, 6.0)) } else { (80.0, 0.0) };
                a.update(c, &m60a3(w, true, sp), "m60a3", false, Some([8.0, 2.0, 6.0]));
                if let Some(e) = tracks.as_mut() {
                    e.update(
                        c,
                        w * 60.0 / std::f64::consts::TAU,
                        if drv { 0.3 + 0.6 * ease(t, 0.5, 4.0) } else { 0.1 },
                        sp,
                        10.0,
                        false,
                    );
                }
            });
        }
        "m35-idle" | "m35-drive" => {
            let drv = name.ends_with("drive");
            let master = lab.sfx.master;
            let mut wa = WheeledAudio::new(lab.c(), master);
            wa.set_enabled(lab.c(), true);
            let mut eng = lab.weight.as_mut().map(|_| {
                ngc_audio::weight::Engine::new(
                    lab.sfx.ctx.as_mut().unwrap(),
                    lab.sfx.noise.unwrap(),
                    lab.sfx.master.unwrap(),
                    ngc_audio::weight::DIESEL_I6,
                )
            });
            let wheels: Vec<WheelIn> = (0..6)
                .map(|_| WheelIn { contact: true, slide: 0.0, slip_v: 0.0, surf: 0.0, depth_w: 0.0, r: 0.56 })
                .collect();
            let ratios = [6.4, 3.58, 2.09, 1.36, 1.0];
            lab.run(8.0, |lab, t, _| {
                let c = lab.sfx.ctx.as_mut().unwrap();
                let (rpm, thr, kmh) = if drv {
                    (700.0 + 1800.0 * ease(t, 0.5, 4.0), 0.2 + 0.8 * ease(t, 0.5, 1.0), 25.0 * ease(t, 1.0, 7.0))
                } else {
                    (700.0, 0.0, 0.0)
                };
                let l = WheeledIn {
                    rpm,
                    running: true,
                    kmh,
                    horn: false,
                    id: "m35",
                    diesel: true,
                    aircooled: false,
                    ratios: &ratios,
                    reverse: 6.4,
                    spec_wheels: true,
                    thr,
                    boost: f64::NAN,
                    starter: false,
                    w1: kmh / 3.6 / 0.56,
                    gear: if drv { 2 } else { 0 },
                    range_l: false,
                    wheels: &wheels,
                    battery: 1.0,
                    events: &[],
                };
                wa.update(c, Some(&l), false, 8.0);
                if let Some(e) = eng.as_mut() {
                    e.update(c, rpm, thr, kmh / 3.6, 8.0, false);
                }
            });
        }
        "hornet-cat" | "hornet-pass" => {
            let pass = name.ends_with("pass");
            let mut jet = lab.weight.as_mut().map(|_| {
                ngc_audio::weight::Jet::new(
                    lab.sfx.ctx.as_mut().unwrap(),
                    lab.sfx.noise.unwrap(),
                    lab.sfx.master.unwrap(),
                    2,
                )
            });
            lab.run(10.0, |lab, t, k| {
                let (n, ab, tas, inside, on, d, fw) = if pass {
                    let x = -400.0 + 120.0 * t;
                    let d = (x * x + 60.0f64 * 60.0).sqrt();
                    (0.95, 1.0, 120.0, false, (1.0 - d / 150.0).max(0.0), d, -x / d)
                } else {
                    let ab = if t > 2.0 { 1.0 } else { 0.0 };
                    (
                        0.7 + 0.3 * ease(t, 0.3, 2.0),
                        ab,
                        if t > 3.0 { 70.0 * ease(t, 3.0, 5.0) } else { 0.0 },
                        false,
                        1.0,
                        25.0,
                        -0.6,
                    )
                };
                lab.sfx.jet(n, ab, tas, inside, on);
                if !pass && k == 180 {
                    lab.sfx.cat_shot();
                }
                if let Some(j) = jet.as_mut() {
                    let c = lab.sfx.ctx.as_mut().unwrap();
                    let closing = if pass { 120.0 * fw } else { 0.0 };
                    j.update(c, &[n, n], &[ab, ab], d, fw, closing, inside, 1.0);
                    if !pass && k == 180 {
                        j.cat(c, d);
                    }
                }
            });
        }
        "tomcat-ab" => {
            let mut v = TomcatSound::new();
            let mut jet = lab.weight.as_mut().map(|_| {
                ngc_audio::weight::Jet::new(
                    lab.sfx.ctx.as_mut().unwrap(),
                    lab.sfx.noise.unwrap(),
                    lab.sfx.master.unwrap(),
                    2,
                )
            });
            lab.run(8.0, |lab, t, _| {
                let n = 0.7 + 0.3 * ease(t, 0.3, 2.0);
                let ab = if t > 2.5 { 1.0 } else { 0.0 };
                let o = TomcatIn {
                    n: [n, n],
                    ab: [ab, ab],
                    tas: 0.0,
                    inside: false,
                    canopy: 0.0,
                    on: 1.0,
                    ..Default::default()
                };
                v.update(&mut lab.sfx, &o);
                if let Some(j) = jet.as_mut() {
                    j.update(lab.sfx.ctx.as_mut().unwrap(), &[n, n], &[ab, ab], 30.0, -0.7, 0.0, false, 1.1);
                }
            });
        }
        _ => return false,
    }
    true
}

const ALL: &[&str] = &[
    "foot-walk-grass",
    "foot-walk-deck",
    "foot-mag",
    "foot-replay",
    "heli-start",
    "heli-hover-seat",
    "heli-hover-30m",
    "heli-pass",
    "heli-descend-turn",
    "heli-approach-out",
    "ch46-hover-30m",
    "ch46-pass",
    "m16-own",
    "m16-own-town",
    "m60-own-burst",
    "rifle-300m",
    "war-rifle-150m",
    "war-m16-150m",
    "war-mg-150m",
    "war-blast-40m",
    "war-blast-600m",
    "war-tankgun-800m",
    "busy",
    "explosion-40m",
    "explosion-600m",
    "huey-rocket-boom",
    "tank-gun-out",
    "tank-gun-in",
    "m60a3-idle",
    "m60a3-drive",
    "m35-idle",
    "m35-drive",
    "hornet-cat",
    "hornet-pass",
    "tomcat-ab",
];

// ---------------------------------------------------------------- the man on foot
/// `Some(true)`: rendered; `Some(false)`: skipped (no recorded list); `None`: not a foot scenario.
fn foot_scenario(lab: &mut Lab, name: &str) -> Option<bool> {
    match name {
        "foot-walk-grass" | "foot-walk-deck" | "foot-mag" => {
            let mut b = Board::new(name).expect("a board scenario");
            let secs = if name == "foot-mag" { 14.0 } else { 10.0 };
            lab.run(secs, |lab, _, _| b.step(&mut lab.sfx, lab.weight.as_mut(), 1.0 / 60.0));
            Some(true)
        }
        "foot-replay" => {
            let path = std::env::var("LAB_FOOT")
                .unwrap_or_else(|_| "../docs/ngc1980/evidence/native-app-foot/autowalk-sound.footsound.jsonl".into());
            let Ok(text) = std::fs::read_to_string(&path) else {
                println!("foot-replay: no recorded list at {path} (LAB_FOOT=<file>): skipped");
                return Some(false);
            };
            let native = lab.native;
            let mut list: Vec<(f64, FootCall)> = text
                .lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .filter_map(|v| Some((v["t"].as_f64()?, FootCall::from_json(&v)?)))
                // the JS's way: no pan, and the breath is not let go on leaving
                .filter_map(|(t, c)| match c {
                    _ if native => Some((t, c)),
                    FootCall::Quiet => None,
                    FootCall::Impact { material, dist, result, .. } => {
                        Some((t, FootCall::Impact { material, dist, pan: 0.0, result }))
                    }
                    FootCall::Explosion { dist, size, .. } => Some((t, FootCall::Explosion { dist, pan: 0.0, size })),
                    c => Some((t, c)),
                })
                .collect();
            let t0 = list.first().map_or(0.0, |x| x.0);
            for x in &mut list {
                x.0 -= t0;
            }
            let end = list.last().map_or(0.0, |x| x.0) + 3.0;
            let master = lab.sfx.master;
            let mut f = OnFoot::new(lab.c(), master);
            let mut next = 0;
            lab.run(end, |lab, t, _| {
                while next < list.len() && list[next].0 <= t + 0.5 / 60.0 {
                    f.play(&mut lab.sfx, lab.weight.as_mut(), &list[next].1);
                    next += 1;
                }
            });
            println!("foot-replay: {} calls from {path}", list.len());
            print!("{}", f.summary());
            Some(true)
        }
        _ => None,
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = a.first().expect("usage: lab <out-dir> [js|native] [filter]").clone();
    let native = a.get(1).is_some_and(|m| m == "native");
    let filter = a.get(2).cloned().unwrap_or_default();
    std::fs::create_dir_all(&dir).unwrap();
    for name in ALL {
        if !name.contains(filter.as_str()) {
            continue;
        }
        let mut lab = Lab::new(native);
        let ok = match foot_scenario(&mut lab, name) {
            Some(true) => true,
            Some(false) => continue,
            None => {
                heli_scenario(&mut lab, name) || weapon_scenario(&mut lab, name) || vehicle_scenario(&mut lab, name)
            }
        };
        assert!(ok, "no scenario {name}");
        lab.write(&dir, name);
    }
}
