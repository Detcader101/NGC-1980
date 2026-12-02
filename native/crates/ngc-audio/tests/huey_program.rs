//! What the program does for the UH-1H, as docs/ngc1980/findings/native-audio.md writes it: `HueyIn` filled from
//! `ngc_air::huey::HueySim` each frame (main.js `hueySound`), the renderer pulled for the samples. The rotor coming up
//! must be heard, louder in flight than with the engine off, and silent when `on` is 0.

use ngc_air::huey::HueySim;
use ngc_audio::sfx::{HueyIn, Sfx};
use ngc_audio::{AudioCtx, Limits};

/// main.js `hueySound(piloted)` for a piloted Huey; `horn` as heli.js computes `SY.horn` with power on and the LOW RPM
/// AUDIO switch on.
fn huey_in(h: &HueySim, inside: bool, on: f64) -> HueyIn {
    let nr = h.rpm() * 324.0;
    HueyIn {
        nr: h.rpm(),
        n1: h.n1,
        load: h.thrust / (h.mass() * 9.81),
        torque: h.torque,
        vib: h.vib,
        horn: nr < 300.0 && nr > 30.0 && !(h.landed && h.c.coll < 0.05),
        inside,
        spd: ngc_core::jsmath::hypot2(h.vel.x, h.vel.z),
        on,
    }
}

fn rms(v: &[f32]) -> f64 {
    (v.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>() / v.len() as f64).sqrt()
}

#[test]
fn the_huey_is_heard() {
    let (ctx, mut r) = AudioCtx::with_renderer(48000.0, Limits::default(), true);
    let mut ctx = Some(ctx);
    let mut sfx = Sfx::new();
    sfx.init(|| {
        let mut c = ctx.take().unwrap();
        c.record = false;
        c
    });
    let mut h = HueySim::new(9.81);
    let mut out = vec![0.0f32; 1600]; // 800 frames: one 60 Hz frame of sound
    let mut level = |sfx: &mut Sfx, h: &HueySim, on: f64, frames: usize, r: &mut ngc_audio::Renderer| {
        let mut all = Vec::new();
        for _ in 0..frames {
            sfx.run_timers();
            sfx.ctx.as_mut().unwrap().poll();
            sfx.huey(&huey_in(h, false, on));
            r.render(&mut out);
            all.extend_from_slice(&out);
        }
        rms(&all[all.len() / 2..])
    };
    // engine off, rotor stopped
    h.set_rpm(0.0);
    h.n1 = 0.0;
    let off = level(&mut sfx, &h, 1.0, 60, &mut r);
    // running at flight idle, rotor at 100 %, in a hover
    h.set_rpm(1.0);
    h.n1 = 0.9;
    h.torque = 40.0;
    h.thrust = h.mass() * 9.81;
    h.vib = 0.2;
    let running = level(&mut sfx, &h, 1.0, 120, &mut r);
    // the same, `on` = 0 (another aircraft flown)
    let muted = level(&mut sfx, &h, 0.0, 120, &mut r);
    println!("rms: engine off {off:.5}, running {running:.5}, on = 0 {muted:.6}");
    assert!(running > 0.003, "the running Huey is not heard ({running})"); // the game's level: about -41 dBFS RMS
    assert!(running > 5.0 * off, "running {running} is not louder than off {off}");
    assert!(muted < running / 100.0, "on = 0 does not silence it ({muted})");
}
