//! Original scalar assertions from infantryanimationbench and infantrymotionbench; thresholds unchanged.
use ngc_core::jsmath as m;
use ngc_infantry::{animation as a, locomotion as l};
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} != {b}");
}
#[test]
fn spring_response_is_independent_of_fixed_target_frame_rate() {
    for damping in [0.65, 0.82, 1.0] {
        let mut expected = a::Spring { position: -0.2, velocity: 2.0 };
        a::step_spring(&mut expected, 0.1, 18.0, damping, 1.0);
        for hz in [30, 60, 120, 240] {
            let mut state = a::Spring { position: -0.2, velocity: 2.0 };
            for _ in 0..hz {
                a::step_spring(&mut state, 0.1, 18.0, damping, 1.0 / hz as f64);
            }
            close(state.position, expected.position);
            close(state.velocity, expected.velocity);
        }
    }
}
#[test]
fn spring_skips_invalid_time_and_handles_two_second_stall() {
    let mut s = a::Spring { position: 0.2, velocity: 2.0 };
    for dt in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        a::step_spring(&mut s, 0.0, 24.0, 0.78, dt);
    }
    assert_eq!(s, a::Spring { position: 0.2, velocity: 2.0 });
    a::step_spring(&mut s, 0.0, 24.0, 0.78, 2.0);
    assert!((s.position + s.velocity).is_finite());
    assert!(s.position.abs() < 1e-10);
}
#[test]
fn unrelated_keys_do_not_restart_wrist_interpolation() {
    use ngc_golden::Value;
    let plain =
        a::compile_track(&vec![(0.0, vec![("L".into(), Value::from(0))]), (1.0, vec![("L".into(), Value::from(1))])]);
    let sparse = a::compile_track(&vec![
        (0.0, vec![("L".into(), Value::from(0))]),
        (0.3, vec![("mag".into(), Value::from(false))]),
        (0.55, vec![("charge".into(), Value::from(1))]),
        (1.0, vec![("L".into(), Value::from(1))]),
    ]);
    for i in 0..=1000 {
        let a = a::sample_channel(&plain, "L", i as f64 / 1000.0, Value::from(0));
        let b = a::sample_channel(&sparse, "L", i as f64 / 1000.0, Value::from(0));
        let n = |v: &Value| v.as_f64().unwrap();
        close(n(&a.a) + (n(&a.b) - n(&a.a)) * a.t, n(&b.a) + (n(&b.b) - n(&b.a)) * b.t);
    }
}
#[test]
fn idle_bounds_still_intervals_and_cycle_continuity() {
    let (mut still, mut maximum, mut step, mut prev) = (0, 0.0, 0.0, a::active_idle(0.0));
    for i in 0..7300 {
        let v = a::active_idle(i as f64 / 1000.0);
        assert!(v >= 0.0 && v <= 1.0);
        if v == 0.0 {
            still += 1;
        }
        maximum = m::max(maximum, v);
        step = m::max(step, (v - prev).abs());
        prev = v;
    }
    assert!(still > 6000 && maximum > 0.99 && step < 0.009);
    close(a::active_idle(7.3 - 1e-8), a::active_idle(7.3 + 1e-8));
}
#[test]
fn gait_is_periodic_and_alternating_at_each_original_speed() {
    let tau = std::f64::consts::PI * 2.0;
    for speed in [0.0, 0.1, 1.52, 2.74, 5.8] {
        let (mut minimum, mut maximum, mut opposition) = (f64::INFINITY, 0.0, 0.0);
        for n in 0..240 {
            let phase = n as f64 / 240.0 * tau;
            let left = l::gait_foot(phase, speed, 0.0, l::step_length(speed, "stand"));
            let right = l::gait_foot(phase + std::f64::consts::PI, speed, 1.0, l::step_length(speed, "stand"));
            minimum = m::min(minimum, left.lift);
            maximum = m::max(maximum, left.lift);
            opposition = m::max(m::max(opposition, (left.along - right.along).abs()), (left.lift - right.lift).abs());
        }
        let left = l::gait_foot(tau - 1e-7, speed, 0.0, l::step_length(speed, "stand"));
        let right = l::gait_foot(1e-7, speed, 0.0, l::step_length(speed, "stand"));
        let seam = m::hypot2(left.along - right.along, left.lift - right.lift);
        assert!(seam < 1e-5 && opposition < 1e-9 && minimum >= 0.0 && maximum < 0.25);
    }
}

#[test]
fn exterior_ballistics_original_manual_and_range_assertions() {
    use ngc_infantry::ballistics as b;
    for (key, mv) in [("M193", 991.0), ("M80", 853.0), ("M1911", 253.0), ("M433", 76.0), ("M72", 145.0)] {
        assert!((b::round(key).mv - mv).abs() < 1.0);
    }
    assert!((b::energy(b::round("M193"), 991.0) - 1750.0).abs() < 40.0);
    for (key, published, tol) in [
        ("M193", 2653.0, 0.12),
        ("M80", 3725.0, 0.12),
        ("M1911", 1500.0, 0.08),
        ("M433", 400.0, 0.05),
        ("M72", 1000.0, 0.05),
    ] {
        let result = b::max_range(b::round(key), &b::RangeOptions::default());
        assert!((result.0 / published - 1.0).abs() < tol);
    }
    // The source sight-height constant belongs to the M16A1 definition; no sight algorithm is substituted.
    let sh = 0.066;
    let o = b::TrajectoryOptions { sight_height: sh, ..Default::default() };
    let a250 = b::zero_angle(b::round("M193"), 250.0, &o);
    let tr = b::trajectory(
        b::round("M193"),
        &b::TrajectoryOptions { angle: a250, sight_height: sh, x_max: 500.0, every: 5.0, ..Default::default() },
    );
    let mut near = 0.0;
    for i in 1..tr.len() {
        if tr[i - 1].y < 0.0 && tr[i].y >= 0.0 {
            near = tr[i - 1].x + 5.0 * (-tr[i - 1].y) / (tr[i].y - tr[i - 1].y);
            break;
        }
    }
    let max_ord = tr.iter().filter(|s| s.x <= 250.0).fold(f64::NEG_INFINITY, |v, s| m::max(v, s.y));
    let at = |x: f64| tr.iter().find(|s| s.x == x).unwrap();
    assert!(near > 22.0 && near < 48.0);
    let a25 = b::zero_angle(b::round("M193"), 25.0, &o);
    let tr25 = b::trajectory(
        b::round("M193"),
        &b::TrajectoryOptions { angle: a25, sight_height: sh, x_max: 600.0, every: 5.0, ..Default::default() },
    );
    let mut far = 0.0;
    for i in 10..tr25.len() {
        if tr25[i - 1].y > 0.0 && tr25[i].y <= 0.0 {
            far = tr25[i].x;
            break;
        }
    }
    assert!(far > 280.0 && far < 420.0);
    assert!(max_ord < 0.12);
    assert!(at(300.0).y > -0.2 && at(300.0).y < 0.0);
    let aperture = b::zero_angle(b::round("M193"), 375.0, &o) - a250;
    assert!(aperture > 0.6e-3 && aperture < 2e-3);
    let a600 =
        b::zero_angle(b::round("M80"), 600.0, &b::TrajectoryOptions { sight_height: 0.075, ..Default::default() });
    let grazing = b::trajectory(
        b::round("M80"),
        &b::TrajectoryOptions { angle: a600, sight_height: 0.075, x_max: 650.0, every: 5.0, ..Default::default() },
    );
    let ordinate = grazing.iter().filter(|s| s.x <= 600.0).fold(f64::NEG_INFINITY, |v, s| m::max(v, s.y));
    assert!(ordinate <= 1.15);
    let q: Vec<_> = [50.0, 150.0, 250.0, 350.0, 400.0]
        .into_iter()
        .map(|range| {
            let a = b::elevation_for(b::round("M433"), range, &b::RangeOptions::default()).unwrap();
            let info = b::ground_range(b::round("M433"), a, &b::RangeOptions::default()).1.unwrap();
            (range, a, info.t)
        })
        .collect();
    assert!(q.iter().enumerate().all(|(i, x)| x.1 != 0.0 && (i == 0 || x.1 > q[i - 1].1)));
    assert!(q[1].2 > 1.8 && q[1].2 < 2.8);
    let a = b::elevation_for(b::round("M72"), 200.0, &b::RangeOptions::default()).unwrap();
    let info = b::ground_range(b::round("M72"), a, &b::RangeOptions::default()).1.unwrap();
    assert!(info.t > 1.35 && info.t < 1.7);
    assert!((b::air_density(15.0, 1013.25, 0.0) - 1.225).abs() < 0.002);
    assert!((b::speed_of_sound(15.0) - 340.3).abs() < 0.5);
    let hot = b::trajectory(
        b::round("M193"),
        &b::TrajectoryOptions {
            x_max: 400.0,
            every: 400.0,
            atmos: b::atmosphere(35.0, 1013.25, 0.8, 0.0, [0.0; 3], b::G0),
            ..Default::default()
        },
    )[1]
    .y;
    let cold = b::trajectory(
        b::round("M193"),
        &b::TrajectoryOptions {
            x_max: 400.0,
            every: 400.0,
            atmos: b::atmosphere(-10.0, 1013.25, 0.3, 0.0, [0.0; 3], b::G0),
            ..Default::default()
        },
    )[1]
    .y;
    assert!(hot > cold);
}
#[test]
fn ballistics_original_cover_and_ricochet_assertions() {
    use ngc_infantry::ballistics as b;
    let at = |key: &str, range: f64| {
        b::trajectory(b::round(key), &b::TrajectoryOptions { x_max: range, every: range, ..Default::default() })[1].v
    };
    assert!(
        b::penetration(b::round("M80"), at("M80", 25.0), b::material("sandbag")) < 300.0
            && b::penetration(b::round("M193"), at("M193", 25.0), b::material("sandbag")) < 300.0
    );
    assert!(b::penetration(b::round("M193"), at("M193", 100.0), b::material("wood")) > 25.0);
    assert!(
        b::penetration(b::round("M80"), 853.0, b::material("brick"))
            > b::penetration(b::round("M193"), 991.0, b::material("brick"))
    );
    assert!(b::penetration(b::round("M80"), 853.0, b::material("steel")) < 10.0);
    assert!(b::penetration(b::round("M193"), at("M193", 200.0), b::material("sheet")) > 2.0);
    assert!(b::penetration(b::round("M1911"), 253.0, b::material("brick")) < 100.0);
    let mut rng = b::rng_seeded(3);
    let mut ric = 0;
    for _ in 0..200 {
        let mut p = b::create_projectile(
            b::round("M193"),
            [0.0, 1.0, 0.0],
            [1.0, -m::tan(4.0 * std::f64::consts::PI / 180.0), 0.0],
            Some(900.0),
            b::ProjectileOptions::default(),
        );
        if b::impact(&mut p, [0.0, 1.0, 0.0], b::material("water"), 1e9, &mut || rng.next_f64()).result == "ricochet" {
            ric += 1;
        }
    }
    assert!(ric > 100);
    let p =
        b::create_projectile(b::round("M80"), [0.0; 3], [1.0, 0.0, 0.0], Some(700.0), b::ProjectileOptions::default());
    let hit = b::make_hit_info(&p, "thorax", [1.0, 0.0, 0.0], b::HitExtra::default());
    assert_eq!(hit.round, "M80");
    assert_eq!(hit.part, "thorax");
    assert_eq!(hit.armour.len(), 0);
}
