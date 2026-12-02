//! What the program asks for: no sample rate assumed (the context runs at the device's rate), a master volume it can
//! set while the audio thread renders, and the Huey's listener-relative level (main.js `hueySound`).

use ngc_audio::sfx::{HueyIn, Sfx, huey_on};
use ngc_audio::{AudioCtx, Limits};

fn rms(v: &[f32]) -> f64 {
    (v.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>() / v.len() as f64).sqrt()
}

const HOVER: HueyIn =
    HueyIn { nr: 1.0, n1: 0.9, load: 1.0, torque: 40.0, vib: 0.2, horn: false, inside: false, spd: 0.0, on: 1.0 };

/// The UH-1H in a hover for two seconds at `sr`, as the program drives it (60 game frames a second, the device
/// pulling blocks); the RMS of the second second, and whether every sample was finite.
fn huey_at(sr: f64) -> (f64, bool) {
    let (ctx, mut r) = AudioCtx::with_renderer(sr, Limits::default(), true);
    let mut ctx = Some(ctx);
    let mut sfx = Sfx::new();
    sfx.init(|| {
        let mut c = ctx.take().unwrap();
        c.record = false;
        c
    });
    let per = (sr / 60.0).round() as usize;
    let mut out = vec![0.0f32; per * 2];
    let mut all = Vec::new();
    for _ in 0..120 {
        sfx.run_timers();
        sfx.ctx.as_mut().unwrap().poll();
        sfx.huey(&HOVER);
        r.render(&mut out);
        all.extend_from_slice(&out);
    }
    (rms(&all[all.len() / 2..]), all.iter().all(|v| v.is_finite()))
}

#[test]
fn any_sample_rate() {
    let (base, _) = huey_at(48000.0);
    for sr in [22050.0, 44100.0, 88200.0, 96000.0] {
        let (lv, finite) = huey_at(sr);
        let db = 20.0 * (lv / base).log10();
        println!("UH-1H hover at {sr} Hz: rms {lv:.5} ({db:+.2} dB from 48 kHz)");
        assert!(finite, "a non-finite sample at {sr} Hz");
        assert!(db.abs() < 1.0, "the level at {sr} Hz is {db:+.2} dB from 48 kHz's");
    }
}

#[test]
fn master_volume() {
    // two identical contexts; the second's volume is changed while it plays
    let make = || {
        let (ctx, r) = AudioCtx::with_renderer(48000.0, Limits::default(), true);
        let mut ctx = Some(ctx);
        let mut sfx = Sfx::new();
        sfx.init(|| {
            let mut c = ctx.take().unwrap();
            c.record = false;
            c
        });
        (sfx, r)
    };
    let ((mut a, mut ra), (mut b, mut rb)) = (make(), make());
    let vol = b.ctx.as_ref().unwrap().volume().unwrap().clone();
    assert_eq!(vol.get(), 1.0);
    let mut oa = vec![0.0f32; 1600];
    let mut ob = vec![0.0f32; 1600];
    for k in 0..90 {
        if k == 30 {
            vol.set(0.25);
        }
        if k == 31 {
            vol.set(f32::NAN); // ignored
        }
        for (s, r, o) in [(&mut a, &mut ra, &mut oa), (&mut b, &mut rb, &mut ob)] {
            s.run_timers();
            s.ctx.as_mut().unwrap().poll();
            s.huey(&HOVER);
            r.render(o);
        }
        if k < 30 {
            // at the default volume the samples are untouched
            assert_eq!(oa, ob, "volume 1 changed the samples (frame {k})");
        }
        if k == 30 {
            // a glide, not a step: the first frame after the change is still near full level
            let (x, y) = (oa[0], ob[0]);
            assert!(x == 0.0 || (y / x - 1.0).abs() < 0.01, "volume stepped: {x} -> {y}");
        }
        if k > 40 {
            // ten frames (160 ms) on: exactly a quarter
            for (x, y) in oa.iter().zip(&ob) {
                assert_eq!(*y, *x * 0.25);
            }
        }
    }
    assert_eq!(vol.get(), 0.25);
    vol.set(-1.0);
    assert_eq!(vol.get(), 0.0);
}

#[test]
fn huey_level() {
    let (c, h) = ([0.0, 2.0, 0.0], [110.0, 2.0, 0.0]);
    assert_eq!(huey_on(true, true, c, h, false, true, true, false), 1.0);
    assert_eq!(huey_on(true, false, c, h, false, true, true, false), 0.0); // piloted, another craft in hand
    assert_eq!(huey_on(false, false, c, h, false, true, true, false), 0.5); // parked, 110 m away
    assert_eq!(huey_on(false, false, c, [300.0, 2.0, 0.0], false, true, true, false), 0.0);
    assert_eq!(huey_on(false, false, c, h, true, true, true, false), 0.0); // another aircraft flown
    assert_eq!(huey_on(true, true, c, h, false, false, true, false), 0.0); // not playing
    assert_eq!(huey_on(true, true, c, h, false, true, false, false), 0.0); // dead
    assert_eq!(huey_on(true, true, c, h, false, true, true, true), 0.0); // stowed
}
