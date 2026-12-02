//! The acceptance numbers as tests (SOLDIER.md "The controller" and "Acceptance": A2, A3, A7's movement part; the
//! stance, lean, sights, sway and recoil rows), the Golden Rules, the world's cases and the vault.
use ngc_soldier::data::{self, MOA, TICK};
use ngc_soldier::input::{Buttons, Input};
use ngc_soldier::measure::{self, NewRig};
use ngc_soldier::soldier::{Event, Part, Soldier, Stance};
use ngc_soldier::world::{BoxWorld, SoldierWorld};

fn rig() -> NewRig {
    NewRig::new("M16A1", BoxWorld::flat())
}
fn held(b: Buttons) -> Input {
    Input { held: b, ..Input::default() }
}
fn fwd(b: Buttons) -> Input {
    Input { held: b, move_y: 1.0, ..Input::default() }
}
fn ticks(s: &mut Soldier, w: &mut BoxWorld, n: usize, i: Input) {
    for _ in 0..n {
        s.step(&i, w);
    }
}
fn secs(t: f64) -> usize {
    (t * data::HZ as f64).round() as usize
}

#[test]
fn a2_start_and_stop() {
    for (b, stop_max) in [(Buttons::WALK, 0.3), (Buttons::NONE, 0.3), (Buttons::SPRINT, 0.8)] {
        let r = measure::start_stop(&mut rig(), 360.0, b, 3.0);
        println!("{b:?}: {r:?}");
        assert!(r.t90 <= 0.15 || b == Buttons::SPRINT, "90 % in ≤ 0.15 s: {r:?}");
        assert!(r.t90 <= 0.3, "into a sprint ≤ 0.3 s: {r:?}");
        assert!(r.t10 <= 0.15, "stop ≤ 0.15 s: {r:?}");
        assert!(r.dist <= stop_max, "stop distance: {r:?}");
    }
    let run = measure::start_stop(&mut rig(), 360.0, Buttons::NONE, 3.0);
    assert!((run.top - data::RUN).abs() < 1e-6);
}

#[test]
fn a3_bit_identical_at_60_144_360() {
    let a = measure::a3_run(60.0);
    let b = measure::a3_run(144.0);
    let c = measure::a3_run(360.0);
    assert_eq!(a.len(), 120);
    assert!(a == b, "60 vs 144 first differs at checkpoint {:?}", a.iter().zip(&b).position(|(x, y)| x != y));
    assert!(a == c, "60 vs 360 first differs at checkpoint {:?}", a.iter().zip(&c).position(|(x, y)| x != y));
}

#[test]
fn stance_times() {
    let t = |setup: &[Buttons], p| measure::stance_time(&mut rig(), 360.0, setup, p);
    let sc = t(&[], Buttons::CROUCH);
    let cs = t(&[Buttons::CROUCH], Buttons::CROUCH);
    let sp = t(&[], Buttons::PRONE);
    let ps = t(&[Buttons::PRONE], Buttons::PRONE);
    println!("stand>crouch {sc} crouch>stand {cs} stand>prone {sp} prone>stand {ps}");
    assert!((0.25..=0.3).contains(&sc) && (0.25..=0.3).contains(&cs));
    assert!((0.7..=0.9).contains(&sp));
    assert!((1.0..=1.2).contains(&ps));
}

#[test]
fn stance_times_scale_with_load_never_the_move_response() {
    let mut w = BoxWorld::flat();
    let mut light = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
    let mut heavy = light.clone();
    heavy.set_load(40.0);
    ticks(&mut light, &mut w, 1, held(Buttons::PRONE));
    ticks(&mut heavy, &mut w, 1, held(Buttons::PRONE));
    assert!(heavy.stance_dur > light.stance_dur * 1.2);
    // the response: 90 % of the target in the same time for both loads
    let mut a = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
    let mut b = a.clone();
    b.set_load(40.0);
    ticks(&mut a, &mut w, secs(0.138), fwd(Buttons::WALK));
    ticks(&mut b, &mut w, secs(0.138), fwd(Buttons::WALK));
    let (va, vb) = (a.vel[2].abs(), b.vel[2].abs());
    assert!((va - vb).abs() < 1e-9 && va > 0.89 * data::WALK, "{va} {vb}");
}

#[test]
fn lean_everywhere() {
    let (t95, _) = measure::lean_time(&mut rig(), 360.0);
    assert!(t95 <= 0.2, "{t95}");
    // in every stance, still and moving, aimed and not: the head goes out by the stance's lean
    for (stance, k) in [(Stance::Stand, 0), (Stance::Crouch, 1), (Stance::Prone, 2)] {
        for moving in [false, true] {
            for aim in [false, true] {
                let mut w = BoxWorld::flat();
                let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 3);
                s.place([0.0; 3], 0.0, stance);
                let mut b = Buttons::LEAN_RIGHT;
                if aim {
                    b = b | Buttons::AIM;
                }
                let i = Input { held: b, move_y: if moving { 1.0 } else { 0.0 }, ..Input::default() };
                ticks(&mut s, &mut w, secs(0.4), i);
                let v = s.view();
                let head = v.hit.iter().find(|h| h.part == Part::Head).unwrap().cap.a;
                let side = head[0] - v.pos[0]; // facing -Z, right is +X
                assert!(v.lean > 0.97, "{stance:?} moving {moving} aim {aim}: lean {}", v.lean);
                assert!(side > 0.9 * data::LEAN[k], "{stance:?}: head out by {side}");
                assert!(v.cam_roll < -0.9 * data::LEAN_ROLL[k], "{stance:?}: roll {}", v.cam_roll);
            }
        }
    }
}

#[test]
fn sights_and_sprint_out() {
    for (key, t) in [("M16A1", 0.32), ("M60", 0.50), ("M1911A1", 0.22)] {
        let got = measure::ads_time(&mut NewRig::new(key, BoxWorld::flat()), 360.0);
        assert!((got - t).abs() <= 0.010, "{key}: {got} vs {t}");
    }
    let (sprinted, shot) = measure::from_sprint(&mut rig(), 360.0, Buttons::FIRE);
    assert!(sprinted && shot <= 0.25, "sprint > shot {shot}");
    let (sprinted, ads) = measure::from_sprint(&mut rig(), 360.0, Buttons::AIM);
    assert!(sprinted && ads <= 0.4, "sprint > sights {ads}");
}

#[test]
fn sway_at_the_calm_scale() {
    for (st, max) in [(Stance::Stand, 1.5), (Stance::Crouch, 1.0), (Stance::Prone, 0.4)] {
        let free = measure::sway_peak(st, 20.0, false);
        let held = measure::sway_peak(st, 6.0, true);
        println!("{st:?}: {free:.2} MOA free, {held:.2} held");
        assert!(free <= max, "{st:?}: {free}");
        assert!(held < 0.3 * free, "{st:?}: breath held {held} vs {free}");
    }
}

#[test]
fn recoil_pattern_same_at_every_rate_and_recovers() {
    let mut texts = Vec::new();
    for fps in [60.0, 144.0, 360.0] {
        let mut r = rig();
        let tr = measure::recoil(&mut r, fps, 0.75, 1);
        assert_eq!(tr.last().unwrap().3, 10, "ten rounds at 750 a minute in 0.75 s");
        let rec = measure::recovery(&tr);
        assert!((0.15..=0.25 + 1.0 / fps).contains(&rec), "recovery {rec} at {fps}");
        // part of the climb stays (he pulls it down)
        assert!(tr.last().unwrap().1 > 60.0 * MOA);
        texts.push(measure::state_text(&r.s));
    }
    assert!(texts[0] == texts[1] && texts[1] == texts[2]);
}

#[test]
fn the_first_shot_goes_where_aimed() {
    let mut w = BoxWorld::flat();
    let mut s = Soldier::new([0.0; 3], 0.3, "M16A1", 5);
    ticks(&mut s, &mut w, secs(0.6), held(Buttons::AIM));
    let before = s.view();
    s.step(&held(Buttons::AIM | Buttons::FIRE), &mut w);
    let shot = s
        .events
        .iter()
        .find_map(|e| if let Event::Shot { dir, string, .. } = e { Some((*dir, *string)) } else { None });
    let (dir, n) = shot.expect("a shot in the tick the trigger is pulled");
    assert_eq!(n, 0);
    // the aim ray of the shot is the one drawn before it (only that tick's sway step differs: under 0.05 MOA)
    let d = before.aim_dir;
    let err = ((dir[0] - d[0]).powi(2) + (dir[1] - d[1]).powi(2) + (dir[2] - d[2]).powi(2)).sqrt();
    assert!(err < 0.05 * MOA, "{}", err / MOA);
    // in the sights the camera is the sight line
    let v = s.view();
    assert!((v.cam_yaw - v.aim_yaw).abs() < 1e-12 && (v.cam_pitch - v.aim_pitch).abs() < 1e-12);
}

/// G1: every input is answered in the tick it arrives (except in a vault and a stance drop).
#[test]
fn golden_rule_every_input_answered_in_its_tick() {
    let mut w = BoxWorld::flat();
    let base = || {
        let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 9);
        s.step(&Input::default(), &mut BoxWorld::flat());
        s
    };
    // move
    let mut s = base();
    s.step(&fwd(Buttons::NONE), &mut w);
    assert!(s.vel[2] < 0.0);
    // look
    let mut s = base();
    s.step(&Input { look_yaw: 0.01, look_pitch: 0.01, ..Input::default() }, &mut w);
    assert!(s.yaw > 0.0 && s.pitch > 0.0);
    // each button
    for (b, check) in [
        (Buttons::CROUCH, &(|s: &Soldier| s.stance_to == Stance::Crouch) as &dyn Fn(&Soldier) -> bool),
        (Buttons::PRONE, &|s: &Soldier| s.stance_to == Stance::Prone),
        (Buttons::LEAN_LEFT, &|s: &Soldier| s.lean < 0.0),
        (Buttons::LEAN_RIGHT, &|s: &Soldier| s.lean > 0.0),
        (Buttons::AIM, &|s: &Soldier| s.ads > 0.0),
        (Buttons::FIRE, &|s: &Soldier| s.events.iter().any(|e| matches!(e, Event::Shot { .. }))),
        (Buttons::WALK, &|s: &Soldier| s.walk_mode),
        (Buttons::SELECTOR, &|s: &Soldier| s.events.iter().any(|e| matches!(e, Event::Gun(_)))),
        (Buttons::VAULT, &|s: &Soldier| s.events.iter().any(|e| matches!(e, Event::NoVault))),
    ] {
        let mut s = base();
        s.step(&held(b), &mut w);
        assert!(check(&s), "{b:?} not answered in its tick");
    }
    // reload (after a shot, so the magazine is not full)
    let mut s = base();
    s.step(&held(Buttons::FIRE), &mut w);
    ticks(&mut s, &mut w, 40, Input::default());
    s.step(&held(Buttons::RELOAD), &mut w);
    assert!(s.gun.reloading.is_some());
    // sprint
    let mut s = base();
    s.step(&fwd(Buttons::SPRINT), &mut w);
    assert!(s.sprinting);
    // breath hold (in the sights)
    let mut s = base();
    ticks(&mut s, &mut w, secs(0.4), held(Buttons::AIM));
    s.step(&held(Buttons::AIM | Buttons::BREATH), &mut w);
    assert!(s.body.holding);
}

/// G1's two exceptions are the only locks, and they end.
#[test]
fn golden_rule_only_vault_and_stance_drop_lock() {
    let mut w = BoxWorld::flat();
    let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 9);
    s.step(&held(Buttons::PRONE), &mut w);
    assert!(s.locked());
    s.step(&fwd(Buttons::FIRE), &mut w);
    assert!(s.vel[2].abs() < 1e-9 && !s.events.iter().any(|e| matches!(e, Event::Shot { .. })));
    ticks(&mut s, &mut w, secs(1.0), Input::default());
    assert!(!s.locked() && s.stance == Stance::Prone);
    // crouching is not a lock: he moves and fires through it
    let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 9);
    s.step(&held(Buttons::CROUCH), &mut w);
    assert!(!s.locked());
    s.step(&fwd(Buttons::FIRE), &mut w);
    assert!(s.vel[2] < 0.0 && s.events.iter().any(|e| matches!(e, Event::Shot { .. })));
}

/// G2: a reload is cancelled by the trigger and the weapon fires within 0.25 s; the magazine state stays honest.
#[test]
fn golden_rule_reload_cancelled_to_shoot() {
    let mut w = BoxWorld::flat();
    let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 9);
    s.step(&held(Buttons::FIRE), &mut w);
    ticks(&mut s, &mut w, 40, Input::default());
    s.step(&held(Buttons::RELOAD), &mut w);
    ticks(&mut s, &mut w, secs(1.0), Input::default()); // past the magazine release (0.08 of 4.2 s)
    assert!(s.gun.mag.is_none() && s.gun.chambered, "the magazine is out, a round is in the chamber");
    let mut t = 0;
    loop {
        s.step(&held(Buttons::FIRE), &mut w);
        t += 1;
        if s.events.iter().any(|e| matches!(e, Event::Shot { .. })) {
            break;
        }
        assert!(t < secs(0.25), "no shot within 0.25 s of the trigger");
    }
    assert!(s.gun.reloading.is_none() && s.gun.mag.is_none() && !s.gun.chambered, "honest: that was the last round");
}

#[test]
fn walls_slide_never_stick_never_pass() {
    // a wall along x = 1 (its face), walked into at 45°
    let mut w = BoxWorld::flat().with([1.0, 0.0, -20.0], [1.5, 3.0, 20.0]);
    let mut s = Soldier::new([0.0; 3], -std::f64::consts::FRAC_PI_4, "M16A1", 1);
    let mut along = 0.0;
    for _ in 0..secs(3.0) {
        let z0 = s.pos[2];
        s.step(&fwd(Buttons::NONE), &mut w);
        along += (s.pos[2] - z0).abs();
        assert!(s.pos[0] <= 1.0 - data::RADIUS + 1e-3, "through the wall: {}", s.pos[0]);
    }
    assert!(w.push_out(&s.capsule()).is_none());
    assert!(along > 3.0, "slid {along} m along the wall in 3 s");
}

#[test]
fn slopes_ditches_steps_and_ceilings() {
    // a 1:5 slope up along -z: slower than on the flat (Tobler)
    let mut w = BoxWorld { ground: |_, z| (-z * 0.2).max(0.0), ..BoxWorld::flat() };
    let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
    ticks(&mut s, &mut w, secs(2.0), fwd(Buttons::NONE));
    let v = s.vel[2].abs();
    assert!(v < 0.85 * data::RUN && v > 0.3 * data::RUN && s.on_ground, "uphill {v}");
    assert!((s.pos[1] - (-s.pos[2] * 0.2)).abs() < 1e-9);

    // a step of 0.3 m: walked up, the eye smoothed (no jump of more than 1 cm a tick... at 360 Hz: 2 cm)
    let mut w = BoxWorld::flat().with([-5.0, 0.0, -20.0], [5.0, 0.3, -2.0]);
    let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
    let mut eye_y = s.view().eye[1];
    let mut worst = 0.0f64;
    for _ in 0..secs(2.0) {
        s.step(&fwd(Buttons::WALK), &mut w);
        let y = s.view().eye[1];
        worst = worst.max((y - eye_y).abs());
        eye_y = y;
    }
    assert!((s.pos[1] - 0.3).abs() < 1e-9, "on the step: {:?}", s.pos);
    assert!(worst < 0.02, "eye moved {worst} m in one tick");

    // a ditch 1 m deep: he falls in and lands; the far bank stops him; the vault takes him out
    let mut w = BoxWorld { ground: |_, z| if (-4.0..-2.0).contains(&z) { -1.0 } else { 0.0 }, ..BoxWorld::flat() };
    let mut s = Soldier::new([0.0, 0.0, -1.0], 0.0, "M16A1", 1);
    let mut fell = false;
    let mut landed = false;
    for _ in 0..secs(3.0) {
        s.step(&fwd(Buttons::WALK), &mut w);
        fell |= s.events.iter().any(|e| matches!(e, Event::Fall));
        landed |= s.events.iter().any(|e| matches!(e, Event::Land { .. }));
    }
    assert!(fell && landed && s.on_ground && (s.pos[1] + 1.0).abs() < 1e-9);
    assert!(s.pos[2] > -4.0, "the bank stops him: {}", s.pos[2]);
    s.step(&held(Buttons::VAULT), &mut w);
    assert!(s.vault.is_some(), "out of the ditch by the vault");
    ticks(&mut s, &mut w, secs(1.0), Input::default());
    assert!(s.pos[1].abs() < 1e-9 && s.pos[2] < -4.0);

    // a ceiling at 1.5 m: crouched he goes under, there he cannot stand
    let mut w = BoxWorld::flat().with([-5.0, 1.5, -10.0], [5.0, 2.0, -2.0]);
    let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
    ticks(&mut s, &mut w, secs(2.0), fwd(Buttons::NONE));
    assert!(s.pos[2] > -2.0 + data::RADIUS - 0.01, "standing, the beam stops him: {}", s.pos[2]);
    s.step(&held(Buttons::CROUCH), &mut w);
    ticks(&mut s, &mut w, secs(2.0), fwd(Buttons::NONE));
    assert!(s.pos[2] < -4.0, "crouched he goes under: {}", s.pos[2]);
    s.step(&held(Buttons::CROUCH), &mut w);
    assert!(s.events.iter().any(|e| matches!(e, Event::StanceBlocked(Stance::Stand))) && s.stance == Stance::Crouch);
}

#[test]
fn the_vault() {
    let wall = |h: f64, d: f64| BoxWorld::flat().with([-3.0, 0.0, -1.0 - d], [3.0, h, -1.0]);
    for (h, d) in [(1.0, 0.3), (0.6, 0.2), (1.1, 0.6)] {
        let mut w = wall(h, d);
        let mut s = Soldier::new([0.0, 0.0, -0.6], 0.0, "M16A1", 1);
        s.step(&held(Buttons::VAULT), &mut w);
        let Some(Event::VaultStart { dur, over, .. }) =
            s.events.iter().find(|e| matches!(e, Event::VaultStart { .. })).copied()
        else {
            panic!("no vault over {h} x {d}")
        };
        assert!(over);
        if (h - 1.0).abs() < 1e-9 {
            assert!((0.5..=0.7).contains(&dur), "{dur}");
        }
        let mut t = TICK;
        while s.vault.is_some() {
            s.step(&Input::default(), &mut w);
            t += TICK;
            assert!(s.locked() || s.vault.is_none());
        }
        assert!((t - dur).abs() < 2.0 * TICK);
        assert!(s.pos[2] < -1.0 - d && s.pos[1].abs() < 1e-9 && w.push_out(&s.capsule()).is_none());
        // the weapon up within 0.25 s of landing
        let mut k = 0;
        while s.raise < data::RAISED {
            s.step(&Input::default(), &mut w);
            k += 1;
        }
        assert!(k as f64 * TICK <= 0.25);
    }
    // too high: no vault
    let mut w = wall(1.3, 0.3);
    let mut s = Soldier::new([0.0, 0.0, -0.6], 0.0, "M16A1", 1);
    s.step(&held(Buttons::VAULT), &mut w);
    assert!(s.events.iter().any(|e| matches!(e, Event::NoVault)) && s.vault.is_none());
    // onto a 1 m platform
    let mut w = wall(1.0, 5.0);
    let mut s = Soldier::new([0.0, 0.0, -0.6], 0.0, "M16A1", 1);
    s.step(&held(Buttons::VAULT), &mut w);
    assert!(s.events.iter().any(|e| matches!(e, Event::VaultStart { over: false, .. })));
    ticks(&mut s, &mut w, secs(1.0), Input::default());
    assert!((s.pos[1] - 1.0).abs() < 1e-9 && s.on_ground);
}

#[test]
fn camera_bob_and_calm() {
    for (b, max) in [(Buttons::WALK, 0.01), (Buttons::NONE, 0.02), (Buttons::SPRINT, 0.03)] {
        let mut w = BoxWorld::flat();
        let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
        ticks(&mut s, &mut w, secs(1.0), fwd(b));
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for _ in 0..secs(2.0) {
            s.step(&fwd(b), &mut w);
            let y = s.view().eye[1];
            lo = lo.min(y);
            hi = hi.max(y);
        }
        assert!(hi - lo <= max + 1e-9 && hi - lo > 0.5 * max, "{b:?}: bob {}", hi - lo);
    }
    // aimed: no bob, and no roll without lean
    let mut w = BoxWorld::flat();
    let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
    ticks(&mut s, &mut w, secs(1.0), fwd(Buttons::AIM));
    let y0 = s.view().eye[1];
    for _ in 0..secs(1.0) {
        s.step(&fwd(Buttons::AIM), &mut w);
        let v = s.view();
        assert!((v.eye[1] - y0).abs() < 1e-12 && v.cam_roll == 0.0);
    }
}

#[test]
fn metabolic_demand_is_the_source_s() {
    use ngc_soldier::phys::{Effort, metabolic_demand};
    for v in [0.0, 0.5, 1.52, 2.1, 2.74, 4.0, 5.5] {
        for g in [-10.0, 0.0, 12.0] {
            for (crouch, crawl, sprint) in
                [(false, false, false), (true, false, false), (false, true, false), (false, false, true)]
            {
                let e = Effort { w: 80.0, l: 27.0, v, g, eta: 1.2, crouch, crawl, sprint };
                let old = ngc_infantry::soldier::metabolic_demand(&serde_json::json!({
                    "W": 80, "L": 27, "V": v, "G": g, "eta": 1.2,
                    "stance": if crouch { "crouch" } else { "stand" }, "crawl": crawl, "sprint": sprint
                }));
                assert_eq!(metabolic_demand(&e).to_bits(), old.to_bits(), "v {v} g {g}");
            }
        }
    }
}

#[test]
fn arena_actions_and_observation() {
    let i = ngc_soldier::arena::input_of(&[("move_y", 1.0), ("lean_left", 1.0), ("aim", 1.0), ("nonsense", 1.0)]);
    assert_eq!(i.move_y, 1.0);
    assert!(i.held.has(Buttons::LEAN_LEFT) && i.held.has(Buttons::AIM) && !i.held.has(Buttons::FIRE));
    let s = Soldier::new([0.0; 3], 0.0, "M16A1", 1);
    let o = ngc_soldier::arena::observe(&s.view());
    assert!(o.iter().any(|(k, v)| *k == "rounds" && *v == 21.0));
}

#[test]
fn a_landing_dips_at_most_one_degree_and_settles() {
    // off a 3 m ledge at a run: the view dips ≤ 1° and is back within 0.3 s; the aim ray is not moved by it
    let mut w = BoxWorld { ground: |_, z| if z > -2.0 { 3.0 } else { 0.0 }, ..BoxWorld::flat() };
    let mut s = Soldier::new([0.0, 3.0, 0.0], 0.0, "M16A1", 1);
    let mut landed_at = None;
    let mut peak = 0.0f64;
    for t in 0..secs(3.0) {
        s.step(&fwd(Buttons::NONE), &mut w);
        if landed_at.is_none() && s.events.iter().any(|e| matches!(e, Event::Land { .. })) {
            landed_at = Some(t);
        }
        peak = peak.max(s.dip.abs());
        let v = s.view();
        assert!((v.aim_pitch - (s.pitch + s.rec[1] + s.sway[1])).abs() < 1e-15);
        if let Some(t0) = landed_at {
            if t - t0 == secs(0.3) {
                assert!(s.dip.abs() < 0.05 * peak, "dip {} of {peak} after 0.3 s", s.dip);
            }
        }
    }
    assert!(landed_at.is_some() && peak > 0.2 * data::DEG && peak <= data::DIP_MAX + 1e-12, "{peak}");
}
