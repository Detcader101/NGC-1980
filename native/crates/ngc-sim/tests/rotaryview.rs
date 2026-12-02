//! What the helicopter models read, in the views (sim3 goal 2): `RotaryView`'s fields taken from the rotary module's
//! own state as ch46unit.js, mv22unit.js and waspunit.js hand them to their models, over a war's first twelve minutes.
//! And a WASP given a target (sim4): the player flown beside one, its `aim` checked against him.
use std::collections::BTreeMap;

use ngc_air::rotary::host::Craft;
use ngc_air::rotary::unit::Airframe;
use ngc_sim::{Player, Sim, SimOptions, bake_ground};

#[test]
fn rotary_views_carry_what_the_models_read() {
    let mut sim =
        Sim::new(&SimOptions { grid: Some(bake_ground()), headless: false, telemetry: false, ..SimOptions::default() });
    let pl = Player::none();
    // per airframe: views seen, landing light on, an aim, th75 given
    let mut seen: BTreeMap<&'static str, [usize; 4]> = BTreeMap::new();
    for _ in 0..(12 * 60 * 30) {
        sim.step(1.0 / 30.0, &pl);
        for v in sim.rotary() {
            let r = sim.rotary_module().units.iter().find(|r| r.id == v.unit.id).unwrap();
            let e = seen.entry(v.airframe).or_default();
            e[0] += 1;
            match &r.craft {
                Craft::Transport(t) => match &t.craft {
                    Airframe::Ch46 { s, .. } => {
                        assert_eq!(v.tpp, [(s.rf.tx, s.rf.ty), (s.ra.tx, s.ra.ty)]);
                        assert_eq!((v.coll, v.n1), (s.c.coll, s.eng[0].n1));
                        assert!(v.cone >= 0.0 && v.cone <= 0.12);
                        assert!(v.th75.is_none() && v.controls == [0.0; 3]);
                        e[1] += v.landing_light as usize;
                    }
                    Airframe::Mv22 { s, .. } => {
                        assert_eq!(v.tpp, [(s.r_r.tx, s.r_r.ty), (s.r_l.tx, s.r_l.ty)]);
                        assert_eq!((v.coll, v.gear, v.flap, v.th75), (s.c.tcl, s.gear, s.flap, s.th75));
                        assert_eq!(v.controls, [-s.c.lon, s.c.ped, s.c.lat]);
                        assert!(!v.landing_light);
                        e[3] += v.th75.is_some() as usize;
                    }
                },
                Craft::Wasp(w) => {
                    assert_eq!(v.fan, w.s.power / ngc_air::rotary::wasp::spec::P_MAX);
                    assert!(v.fan > 0.0 && v.fan <= 1.0, "the fans' power share {}", v.fan);
                    assert_eq!(v.vanes, (0.0, w.p.ctl.lat));
                    assert!((0.0..=1.0).contains(&v.legs));
                    assert_eq!(v.aim.is_some(), w.target.is_some());
                    e[2] += v.aim.is_some() as usize;
                }
                Craft::Squad(_) => unreachable!(),
            }
        }
    }
    println!("per airframe: [views, landing light on, aim, th75 given]: {seen:?}");
    let ch = seen.get("ch46").expect("Sea Knights fly");
    assert!(ch[1] > 0 && ch[1] < ch[0], "the landing light on for the descents only");
    // (no WASP is given a target in these twelve minutes of SIM MODE's war without a player: the aim is checked
    // against the unit's target step by step above, the target's own case is not reached)
    assert!(seen.get("wasp").is_some_and(|w| w[0] > 0), "WASPs fly");
    if let Some(m) = seen.get("mv22") {
        assert!(m[3] > 0, "the MV-22's th75 once it has flown");
    }
}

/// A WASP given a target (sim4 goal 3): the player flies 100 m off the first WASP up and 20 m above it, and keeps
/// there; inside 170 m the WASP takes the player for its target (rotary.js's retarget), and `RotaryView::aim` is the
/// player's place (the target the module was handed this step) less the WASP's body, exactly.
#[test]
fn a_wasp_with_a_target_aims_at_it() {
    let mut sim =
        Sim::new(&SimOptions { grid: Some(bake_ground()), headless: false, telemetry: false, ..SimOptions::default() });
    let mut pl = Player::none();
    let (mut aimed, mut others, mut nan) = (0usize, 0usize, 0usize);
    let mut first: Option<f64> = None;
    let mut step = 0;
    while step < 12 * 60 * 30 && first.is_none_or(|t| sim.time() < t + 20.0) {
        step += 1;
        // the player beside the first WASP up (none: he stays out of the war)
        let wasp = sim.rotary().find(|v| v.airframe == "wasp" && v.unit.hp > 0.0).map(|v| v.unit.id);
        if let Some(id) = wasp {
            let r = sim.rotary_module().units.iter().find(|r| r.id == id).unwrap();
            if let Craft::Wasp(w) = &r.craft {
                let b = w.s.body.pos;
                pl = Player::flying("heli", "huey", [b[0], b[1] + 20.0, b[2] + 100.0], [0.0; 3]);
            }
        }
        sim.step(1.0 / 30.0, &pl);
        for v in sim.rotary().filter(|v| v.airframe == "wasp") {
            let r = sim.rotary_module().units.iter().find(|r| r.id == v.unit.id).unwrap();
            let Craft::Wasp(w) = &r.craft else { unreachable!() };
            let b = w.s.body.pos;
            match w.target {
                Some(g) if pl.alive && [g.x, g.y, g.z] == pl.pos && [g.vx, g.vy, g.vz] == pl.vel => {
                    assert_eq!(v.aim, Some([pl.pos[0] - b[0], pl.pos[1] - b[1], pl.pos[2] - b[2]]));
                    aimed += 1;
                    first.get_or_insert(sim.time());
                }
                Some(g) => {
                    let a = v.aim.expect("a target and no aim");
                    if g.x.is_nan() {
                        // (an island for a target: rotary.js hands the JS island, which has no x / y / z)
                        assert!(a.iter().all(|x| x.is_nan()));
                        nan += 1;
                    } else {
                        assert_eq!(a, [g.x - b[0], g.y - b[1], g.z - b[2]]);
                        others += 1;
                    }
                }
                None => assert_eq!(v.aim, None),
            }
        }
    }
    println!(
        "WASP views aimed at the player: {aimed} (from {:.0} s); at another target: {others}; at an island (NaN): {nan}",
        first.unwrap_or(f64::NAN)
    );
    assert!(aimed > 0, "no WASP took the player for its target");
}
