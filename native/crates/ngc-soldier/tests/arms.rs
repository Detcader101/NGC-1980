//! arms1: the M21 and its telescope (src/arms.rs). The weapon passes the controller's frame-rate check (A3: the full
//! state bit-identical at 60 / 144 / 360 fps) as the M16A1 does, and its recoil traces are the same at every rate.

use ngc_soldier::arms::{self, ART2, M21};
use ngc_soldier::gun::{Mode, Profile};
use ngc_soldier::input::Buttons;
use ngc_soldier::measure::{self, Cue, NewRig, Rig};
use ngc_soldier::{BoxWorld, Soldier};

#[test]
fn the_m21_is_a_profile_like_the_others() {
    let p = Profile::of(M21).expect("the M21");
    println!(
        "M21: mass {:.2} kg, cap {}, modes {:?}, interval {:.3} s, ads {:.2} s, impulse {:.2} N s, rise {}, reload {:.1} / {:.1} s",
        p.mass, p.cap, p.modes, p.interval, p.ads_time, p.impulse, p.rise, p.reload_empty.dur, p.reload_tactical.dur
    );
    assert_eq!(p.cap, 20);
    assert_eq!(p.modes, vec![Mode::Safe, Mode::Semi]);
    assert!((p.mass - 5.128).abs() < 0.01);
    // the M80's 9.53 g at 853 m/s and its 2.98 g charge at 1250 m/s: the same impulse as the M60's round
    assert!((p.impulse - 11.85).abs() < 0.05, "{}", p.impulse);
    assert!((p.impulse - arms::recoil_impulse()).abs() < 1e-12);
    assert!((p.ads_time - 0.42).abs() < 1e-12);
    // a soldier can carry it
    let s = Soldier::new([0.0; 3], 0.0, M21, 1);
    assert!(format!("{s:?}").contains("\"M21\""));
}

/// The A3 script (walk, turn, crouch, lean, aim, fire, prone, stand, sprint, reload) with the M21 in his hands.
fn a3_m21(fps: f64) -> Vec<String> {
    let mut rig = NewRig::new(M21, BoxWorld::flat());
    let dt = 1.0 / fps;
    let per = (fps / 12.0).round() as usize;
    let mut out = Vec::new();
    for i in 0..(10 * 12 * per) {
        rig.frame(dt, &measure::a3_script(i as f64 * dt));
        if (i + 1) % per == 0 {
            out.push(measure::state_text(&rig.s));
        }
    }
    out
}

#[test]
fn a3_with_the_m21_bit_identical_at_60_144_360() {
    let a = a3_m21(60.0);
    let b = a3_m21(144.0);
    let c = a3_m21(360.0);
    assert_eq!(a.len(), 120);
    assert!(a == b, "60 vs 144 first differs at checkpoint {:?}", a.iter().zip(&b).position(|(x, y)| x != y));
    assert!(a == c, "60 vs 360 first differs at checkpoint {:?}", a.iter().zip(&c).position(|(x, y)| x != y));
}

/// Aimed, the trigger pressed on every quarter second from 1 s (held for 1/12 s): semi-automatic shots.
fn taps(fps: f64) -> Vec<(f64, f64, f64, u32)> {
    let mut rig = NewRig::new(M21, BoxWorld::flat());
    let s = measure::run(&mut rig, fps, 3.5, &|t| {
        let mut held = Buttons::AIM;
        let k = ((t - 1.0) * 12.0 + 1e-9).floor() as i64;
        if t >= 1.0 - 1e-9 && t < 2.5 - 1e-9 && k % 3 == 0 {
            held = held | Buttons::FIRE;
        }
        Cue { held, ..Cue::default() }
    });
    let p0 = *s.iter().rev().find(|x| x.t <= 1.0 + 1e-9).expect("a frame before the trigger");
    s.iter()
        .filter(|x| x.t > 1.0 + 1e-9)
        .map(|x| (x.t - 1.0, x.aim_pitch - p0.aim_pitch, x.kick, x.shots - p0.shots))
        .collect()
}

#[test]
fn semi_automatic_recoil_the_same_at_every_rate() {
    let a = taps(60.0);
    let b = taps(144.0);
    let c = taps(360.0);
    // compare at the common frames (every 1/12 s)
    let at = |v: &[(f64, f64, f64, u32)], fps: f64| -> Vec<String> {
        let per = (fps / 12.0).round() as usize;
        v.iter().skip(per - 1).step_by(per).map(|x| format!("{:?}", (x.1, x.2, x.3))).collect()
    };
    assert_eq!(at(&a, 60.0), at(&b, 144.0));
    assert_eq!(at(&a, 60.0), at(&c, 360.0));
    let shots = a.last().unwrap().3;
    let climb = a.iter().rev().find(|x| x.3 == 1).map(|x| x.1).unwrap_or(0.0);
    let moa = 10800.0 / std::f64::consts::PI;
    println!(
        "M21: {shots} shots in 1.5 s; after the first the aim stays {:.1} MOA up; recovery {:.3} s",
        climb * moa,
        measure::recovery(&a)
    );
    assert_eq!(shots, 6);
    let r = measure::recovery(&a);
    assert!((0.15..=0.25).contains(&r), "recovery {r}");
}

#[test]
fn the_telescope_as_documented() {
    let t = ART2;
    let deg = 180.0 / std::f64::consts::PI;
    println!(
        "ART II: true FOV {:.2} / {:.2} deg, apparent {:.1} / {:.1} deg, exit pupil {:.1} / {:.1} mm, reticle 1 m stadia {:.2} mrad, dots {:.2} mrad (apparent)",
        t.fov_at(3.0) * deg,
        t.fov_at(9.0) * deg,
        2.0 * t.apparent_half(3.0) * deg,
        2.0 * t.apparent_half(9.0) * deg,
        t.exit_pupil(3.0) * 1e3,
        t.exit_pupil(9.0) * 1e3,
        t.reticle_apparent().0 * 1e3,
        t.reticle_apparent().1 * 1e3
    );
    assert!((t.fov_at(3.0) - 0.113_252).abs() < 1e-9 && (t.fov_at(9.0) - 0.043_327).abs() < 1e-9);
    // the apparent field of a 3-9x eyepiece: ~20 deg
    assert!((0.16..0.21).contains(&t.apparent_half(3.0)) && (0.17..0.21).contains(&t.apparent_half(9.0)));
    assert_eq!(t.range_for_power(3.0), 300.0);
    assert_eq!(t.range_for_power(9.0), 900.0);
    assert_eq!(t.power_for_range(600.0), 6.0);
    // second focal plane: 1 m at 300 m seen at 3x is 10 mrad in the eye at every power
    assert!((t.reticle_apparent().0 - 0.010).abs() < 1e-12);
    assert!((t.reticle_apparent().1 - 0.00762).abs() < 1e-12);
    // the cam: 0 at the zero, rising with the range, inside the asset's 0.70 deg of travel (arms.json `scope`)
    let mrad = |r: f64| t.cam_angle(r) * 1e3;
    println!("cam: 300 m {:.3}, 600 m {:.3}, 900 m {:.3} mrad", mrad(300.0), mrad(600.0), mrad(900.0));
    assert_eq!(t.cam_angle(300.0), 0.0);
    assert!(t.cam_angle(600.0) > 0.0 && t.cam_angle(900.0) > t.cam_angle(600.0));
    assert!(t.cam_angle(900.0) * deg < 0.70);
}

#[test]
fn the_eye_box() {
    let t = ART2;
    let er = t.eye_relief;
    // on the axis at the eye relief: the whole field lit at both powers
    assert_eq!(t.eye_box([0.0, 0.0], [0.0, 0.0], er, 3.0), 1.0);
    assert_eq!(t.eye_box([0.15, 0.0], [0.0, 0.0], er, 9.0), 1.0);
    // 4 mm off the axis: still lit at 3x (exit pupil 13 mm), black at 9x (4.4 mm)
    assert_eq!(t.eye_box([0.0, 0.0], [0.004, 0.0], er, 3.0), 1.0);
    assert_eq!(t.eye_box([0.0, 0.0], [0.004, 0.0], er, 9.0), 0.0);
    // 2.5 mm off at 9x: partly lit, the same over the field (at the eye relief the field dims as one)
    let a = t.eye_box([0.0, 0.0], [0.0025, 0.0], er, 9.0);
    let b = t.eye_box([0.15, 0.1], [0.0025, 0.0], er, 9.0);
    assert!(a > 0.0 && a < 1.0 && (a - b).abs() < 1e-12);
    // 30 mm too close at 9x: the centre lit, the edge of the field black (the black closes in)
    assert_eq!(t.eye_box([0.0, 0.0], [0.0, 0.0], er - 0.03, 9.0), 1.0);
    assert_eq!(t.eye_box([0.18, 0.0], [0.0, 0.0], er - 0.03, 9.0), 0.0);
    println!(
        "eye box at 9x, 30 mm too close: lit to tan {:.3} of the field's {:.3}",
        (0..200)
            .map(|i| i as f64 * 0.001)
            .take_while(|&x| t.eye_box([x, 0.0], [0.0, 0.0], er - 0.03, 9.0) > 0.5)
            .last()
            .unwrap_or(0.0),
        t.apparent_half(9.0).tan()
    );
}
