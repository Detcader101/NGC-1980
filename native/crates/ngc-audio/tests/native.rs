//! The native departures (not ports: no golden): the rotor voice (`rotor`), the master (`mix`), the weight layers
//! (`weight`). What they must do, measured on their own renders: the rotor chops at its blade rate, slaps when the
//! disc says so, follows the listener; the master never lets a sample past full scale; the layers come late by
//! distance; and none of it allocates on the audio thread.

use ngc_audio::mix::Master;
use ngc_audio::rotor::{self, HeliIn, RotorVoice};
use ngc_audio::sfx::Sfx;
use ngc_audio::weight::{Place, Weight};
use ngc_audio::{AudioCtx, Limits, Renderer};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;
thread_local! {
    static WATCH: Cell<bool> = const { Cell::new(false) };
}
static AUDIO_ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if WATCH.with(|w| w.get()) {
            AUDIO_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if WATCH.with(|w| w.get()) {
            AUDIO_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if WATCH.with(|w| w.get()) {
            AUDIO_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static A: Counting = Counting;

struct Rig {
    sfx: Sfx,
    r: Renderer,
    out: Vec<f32>,
}

impl Rig {
    fn new(native_master: bool) -> (Rig, Option<Master>) {
        let (ctx, r) = AudioCtx::with_renderer(48000.0, Limits::default(), true);
        let mut ctx = Some(ctx);
        let mut sfx = Sfx::new();
        sfx.init(|| {
            let mut c = ctx.take().unwrap();
            c.record = false;
            c
        });
        let m = native_master.then(|| Master::install(&mut sfx));
        (Rig { sfx, r, out: Vec::new() }, m)
    }
    /// `frames` 60 Hz frames, `step` before each; the audio rendered in 480-frame blocks under the allocation watch.
    fn run(&mut self, frames: usize, mut step: impl FnMut(&mut Sfx, usize)) {
        let mut buf = vec![0.0f32; 960];
        for k in 0..frames {
            step(&mut self.sfx, k);
            self.sfx.ctx.as_mut().unwrap().poll();
            let mut n = 0;
            while n < 800 {
                WATCH.with(|w| w.set(true));
                self.r.render(&mut buf);
                WATCH.with(|w| w.set(false));
                self.out.extend(buf.chunks(2).map(|f| 0.5 * (f[0] + f[1])));
                n += 480;
            }
        }
    }
}

/// The modulation depth at `f` of the envelope (RMS in 2.5 ms steps) of `x` high-passed at ~400 Hz (the air band).
fn air_modulation(x: &[f32], f: f64) -> f64 {
    let a = (-std::f64::consts::TAU * 400.0 / 48000.0).exp();
    let (mut lp, mut hp) = (0.0f64, Vec::with_capacity(x.len()));
    for &v in x {
        lp = a * lp + (1.0 - a) * v as f64;
        hp.push(v as f64 - lp);
    }
    let env: Vec<f64> =
        hp.chunks(120).map(|c| (c.iter().map(|v| v * v).sum::<f64>() / c.len() as f64).sqrt()).collect();
    let mean = env.iter().sum::<f64>() / env.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, e) in env.iter().enumerate() {
        let w = std::f64::consts::TAU * f * i as f64 / 400.0;
        re += (e / mean - 1.0) * w.cos();
        im += (e / mean - 1.0) * w.sin();
    }
    2.0 * (re * re + im * im).sqrt() / env.len() as f64
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

fn hover(inside: bool) -> HeliIn {
    HeliIn {
        nr: 1.0,
        n1: 0.97,
        torque: 0.7,
        load: 1.0,
        nz: 1.0,
        inside,
        rel: if inside { [0.4, 0.6, 1.8] } else { [-18.0, -5.0, 23.5] },
        on: 1.0,
        ..Default::default()
    }
}

#[test]
fn the_rotor_chops_at_its_blade_rate() {
    let (mut rig, _) = Rig::new(false);
    let (noise, dest) = (rig.sfx.noise.unwrap(), rig.sfx.master.unwrap());
    let c = rig.sfx.ctx.as_mut().unwrap();
    let w = RotorVoice::waves(c, &rotor::UH1H);
    let mut v = RotorVoice::new(c, rotor::UH1H, noise, dest, &w);
    rig.run(300, |sfx, _| v.update(sfx.ctx.as_mut().unwrap(), &hover(false)));
    let x = &rig.out[48000..];
    let (at_blade, off) = (air_modulation(x, 10.8), air_modulation(x, 7.3));
    println!(
        "UH-1H at 30 m: modulation of the air band at 10.8 Hz {at_blade:.3}, at 7.3 Hz {off:.3}, rms {:.4}",
        rms(x)
    );
    // the reference recording of a UH-1 in the hover reads 0.62 here (findings, section 2)
    assert!(at_blade > 0.4, "no chop at the blade rate ({at_blade})");
    assert!(off < at_blade / 5.0, "the chop is not at the blade rate ({off} at 7.3 Hz)");
    assert_eq!(AUDIO_ALLOCS.load(Ordering::Relaxed), 0, "the audio thread allocated");
}

#[test]
fn the_slap_follows_the_disc_and_the_voice_follows_the_listener() {
    let (mut rig, _) = Rig::new(false);
    let (noise, dest) = (rig.sfx.noise.unwrap(), rig.sfx.master.unwrap());
    let c = rig.sfx.ctx.as_mut().unwrap();
    let w = RotorVoice::waves(c, &rotor::UH1H);
    let mut v = RotorVoice::new(c, rotor::UH1H, noise, dest, &w);
    let mut slaps = Vec::new();
    // hover; a descending turn; a fast run at the listener; then far away; then off
    let cases: [(&str, HeliIn); 5] = [
        ("hover", hover(false)),
        ("descending turn", HeliIn { tas: 25.0, vs: -3.0, nz: 1.35, load: 1.3, ..hover(false) }),
        ("fast, coming at you", HeliIn { tas: 60.0, rel: [0.0, -5.0, 200.0], vrel: [0.0, 0.0, 60.0], ..hover(false) }),
        ("1 km away", HeliIn { rel: [0.0, -50.0, 1000.0], ..hover(false) }),
        ("off", HeliIn { on: 0.0, ..hover(false) }),
    ];
    let mut levels = Vec::new();
    for (name, o) in &cases {
        let from = rig.out.len();
        rig.run(90, |sfx, _| v.update(sfx.ctx.as_mut().unwrap(), o));
        let l = rms(&rig.out[from + 24000..]);
        println!(
            "{name}: slap {:.2} (BVI {:.2}, HSI {:.2}), Doppler {:.3}, rms {l:.5}",
            v.last.slap, v.last.bvi, v.last.hsi, v.last.doppler
        );
        slaps.push(v.last.slap);
        levels.push(l);
    }
    assert!(slaps[1] > 4.0 * slaps[0], "a descending turn does not slap");
    assert!(slaps[2] > 4.0 * slaps[0], "a fast run at the listener does not slap");
    assert!(v.last.doppler == 1.0 || cases[4].1.vrel == [0.0; 3]);
    assert!(levels[3] < levels[0] / 10.0, "1 km away is not much quieter than 30 m");
    assert!(levels[4] < levels[0] / 300.0, "on = 0 does not silence it");
    assert_eq!(AUDIO_ALLOCS.load(Ordering::Relaxed), 0, "the audio thread allocated");
}

#[test]
fn the_master_never_clips_and_the_layers_come_late_by_distance() {
    let (mut rig, m) = Rig::new(true);
    let m = m.unwrap();
    let space = m.space_in();
    let mut w = Weight::new(&mut rig.sfx, space);
    // a magazine of own shots, a tank gun, a blast at 20 m: everything at once, then a blast 680 m away alone
    rig.run(240, |sfx, k| {
        let c = sfx.ctx.as_mut().unwrap();
        if k % 5 == 0 && k < 120 {
            w.report(c, "M60", 0.0, 0.0, Place::Town);
        }
        if k == 30 {
            w.report(c, "M68", 5.0, 0.0, Place::Open);
            w.blast(c, 20.0, 2.0, 0.0);
        }
    });
    let peak = rig.out.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    println!("everything at once: peak {peak:.3}");
    assert!(peak <= 1.0, "a sample past full scale ({peak})");
    // a blast 680 m away, alone (a fresh rig: no tails)
    let (mut rig, m) = Rig::new(true);
    let mut w = Weight::new(&mut rig.sfx, m.unwrap().space_in());
    rig.run(240, |sfx, k| {
        if k == 0 {
            w.blast(sfx.ctx.as_mut().unwrap(), 680.0, 1.0, 0.0);
        }
    });
    let x = &rig.out[..];
    let first = x.iter().position(|v| v.abs() > 1e-4).unwrap_or(x.len());
    println!(
        "a blast 680 m away: first heard after {:.2} s (ground wave at {:.2} s, air at 2.00 s)",
        first as f64 / 48000.0,
        680.0 / 1500.0
    );
    assert!(first as f64 / 48000.0 > 0.4, "the far blast is not late");
    assert_eq!(AUDIO_ALLOCS.load(Ordering::Relaxed), 0, "the audio thread allocated");
}
