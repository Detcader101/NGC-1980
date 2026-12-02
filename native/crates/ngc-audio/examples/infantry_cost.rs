//! What the infantry's sound costs, measured as the program would run it: the module on `Sfx`'s master, the context
//! not recording, the renderer pulled in 10 ms device blocks (480 frames at 48 kHz) on this thread between game frames
//! of 16 ms. Prints the time of each kind of call on the game thread, and for two scenarios the worst and mean time
//! of a 10 ms block on the audio thread and the most nodes alive: a magazine on automatic (30 rounds 80 ms apart, own
//! shots: blast, body, thump, the action, the reverb send and the two echoes each) and thirty shots in one game frame
//! (every echo of the thirty alive at once), each with the breath driven every frame.
//!
//!   cd native && cargo run -j 6 --release -p ngc-audio --example infantry_cost
use ngc_audio::infantryaudio::{BodyIn, InfantryAudio, ShotIn};
use ngc_audio::sfx::Sfx;
use ngc_audio::{AudioCtx, Limits, Renderer};
use ngc_core::rng::Mulberry32;
use std::time::{Duration, Instant};

struct Rig {
    sfx: Sfx,
    a: InfantryAudio,
    r: Renderer,
    buf: Vec<f32>,
    worst: Duration,
    total: Duration,
    blocks: u64,
    peak_nodes: usize,
}

impl Rig {
    fn new() -> Rig {
        let (ctx, r) = AudioCtx::with_renderer(48000.0, Limits::default(), true);
        let mut ctx = Some(ctx);
        let mut sfx = Sfx::new();
        sfx.init(|| {
            let mut c = ctx.take().unwrap();
            c.record = false;
            let mut g = Mulberry32::new(1980);
            c.random = Box::new(move || g.next_f64());
            c
        });
        let mut a = InfantryAudio::new(sfx.master);
        a.init(sfx.ctx.as_mut().unwrap());
        Rig { sfx, a, r, buf: vec![0.0; 960], worst: Duration::ZERO, total: Duration::ZERO, blocks: 0, peak_nodes: 0 }
    }
    /// Render up to the frame `f` in 480-frame device blocks, timing each.
    fn render_to(&mut self, f: u64) {
        while self.r.frame() < f {
            let t = Instant::now();
            self.r.render(&mut self.buf);
            let d = t.elapsed();
            self.worst = self.worst.max(d);
            self.total += d;
            self.blocks += 1;
            self.peak_nodes = self.peak_nodes.max(self.r.live_nodes());
            self.sfx.ctx.as_mut().unwrap().poll();
        }
    }
    fn body(&mut self, k: u64) {
        let b = BodyIn { phase: k as f64 * 0.12, depth: 0.8, rate: 36.0, held: false, hr: 170.0 };
        self.a.body(self.sfx.ctx.as_mut().unwrap(), &b);
    }
    fn report(&self, what: &str) {
        println!(
            "{what}: {} blocks of 10 ms, worst {:.3} ms, mean {:.3} ms, most nodes alive {}",
            self.blocks,
            self.worst.as_secs_f64() * 1e3,
            self.total.as_secs_f64() * 1e3 / self.blocks as f64,
            self.peak_nodes
        );
    }
}

fn main() {
    const FRAME: u64 = 768; // a 16 ms game frame
    // the context's creation (the four basic waves' 36 tables each, Chrome's inverse FFT of 4096) and the module's
    // init (the noise, the response, the reverb's 50 stages and their kernels' FFTs)
    let t = Instant::now();
    let (mut c0, _r0) = AudioCtx::with_renderer(48000.0, Limits::default(), true);
    let made = t.elapsed();
    c0.record = false;
    let t = Instant::now();
    InfantryAudio::new(None).init(&mut c0);
    println!(
        "AudioCtx::with_renderer: {:.1} ms; InfantryAudio::init: {:.1} ms",
        made.as_secs_f64() * 1e3,
        t.elapsed().as_secs_f64() * 1e3
    );
    let own = ShotIn { weapon: "M16A1", dist: 0.0, pan: 0.0, crack: None, echo: true };
    // ---- the calls' time on the game thread (each call between renders, so the queue never fills)
    let mut rig = Rig::new();
    let mut times: Vec<(&str, Duration, u32)> = Vec::new();
    let mut time = |name: &'static str, rig: &mut Rig, f: &mut dyn FnMut(&mut InfantryAudio, &mut AudioCtx)| {
        let mut total = Duration::ZERO;
        for k in 0..200 {
            let next = rig.r.frame() + FRAME;
            rig.render_to(next);
            let c = rig.sfx.ctx.as_mut().unwrap();
            let t = Instant::now();
            f(&mut rig.a, c);
            total += t.elapsed();
            let _ = k;
        }
        times.push((name, total, 200));
    };
    time("shot (own, M16A1, echo)", &mut rig, &mut |a, c| a.shot(c, &own));
    let far = ShotIn {
        weapon: "M60",
        dist: 250.0,
        pan: 0.4,
        crack: Some(ngc_audio::infantryaudio::CrackIn { miss: 1.0, delay: 0.0 }),
        echo: true,
    };
    time("shot (M60 at 250 m, crack)", &mut rig, &mut |a, c| a.shot(c, &far));
    time("impact (steel, 40 m, ricochet)", &mut rig, &mut |a, c| a.impact(c, "steel", 40.0, 0.2, "ricochet"));
    time("explosion (60 m)", &mut rig, &mut |a, c| a.explosion(c, 60.0, 0.0, 1.0));
    time("mech (magIn)", &mut rig, &mut |a, c| a.mech(c, "magIn", "M16A1"));
    time("footstep (dirt, run, 30 kg) with gear", &mut rig, &mut |a, c| a.footstep(c, "dirt", "run", 30.0, "stand"));
    let mut k = 0u64;
    time("body", &mut rig, &mut |a, c| {
        k += 1;
        a.body(c, &BodyIn { phase: k as f64 * 0.12, depth: 0.8, rate: 36.0, held: false, hr: 170.0 })
    });
    time("aid (dress)", &mut rig, &mut |a, c| a.aid(c, "dress"));
    for (name, total, n) in &times {
        println!("{name}: {:.2} us a call (mean of {n})", total.as_secs_f64() * 1e6 / *n as f64);
    }

    // ---- a magazine on automatic: 30 rounds 80 ms apart (5 game frames), then 3 s of tails
    let mut rig = Rig::new();
    for k in 0..(30 * 5 + 190) {
        let f = (k + 1) * FRAME;
        rig.render_to(f);
        rig.body(k);
        if k < 30 * 5 && k % 5 == 0 {
            rig.a.shot(rig.sfx.ctx.as_mut().unwrap(), &own);
        }
    }
    rig.report("a magazine on automatic (30 rounds, 80 ms apart)");

    // ---- thirty shots in one game frame, then 3 s of tails
    let mut rig = Rig::new();
    for k in 0..200 {
        let f = (k + 1) * FRAME;
        rig.render_to(f);
        rig.body(k);
        if k == 10 {
            for _ in 0..30 {
                rig.a.shot(rig.sfx.ctx.as_mut().unwrap(), &own);
            }
        }
    }
    rig.report("thirty shots in one game frame");
    let mut idle = Rig::new();
    for k in 0..200 {
        idle.render_to((k + 1) * FRAME);
        idle.body(k);
    }
    idle.report("idle (the breath and the reverb's input silent)");
}
