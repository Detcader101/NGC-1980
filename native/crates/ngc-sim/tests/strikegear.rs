//! (sim5, the program's request) The war's strike Hornets: their gear after the catapult. pilot.js's 'climb' raises it
//! (`A.gearCmd = 0` once `A.vel.y > 1.5` and 1.5 s in the state); strike.js's `onAirborne` sets 'climb'. What the
//! air war's view ([`Sim::aircraft`]) says of each strike jet (and each escort Tomcat) above 150 m.
use ngc_sim::{Player, Sim, SimOptions, WORLD_AHEAD, bake_ground};

#[test]
fn strike_hornets_raise_their_gear() {
    let mut sim = Sim::new(&SimOptions {
        seed: 4,
        grid: Some(bake_ground()),
        headless: false,
        telemetry: false,
        strike_wing: true,
        world_ahead: Some(WORLD_AHEAD),
        ..SimOptions::default()
    });
    let pl = Player::none();
    // per strike jet: (samples airborne high, of them gear down)
    let mut seen = std::collections::BTreeMap::<String, (u32, u32, f64)>::new();
    for step in 1..=60 * 60 * 12u64 {
        sim.step(1.0 / 60.0, &pl);
        if step % 30 != 0 {
            continue;
        }
        for a in sim.aircraft().filter(|a| !a.drone) {
            if a.on_ground || a.on_cat || a.unit.pos[1] < 150.0 {
                continue;
            }
            let e = seen.entry(format!("{} {}", a.kind, a.name)).or_default();
            e.0 += 1;
            if a.gear > 0.5 {
                e.1 += 1;
            }
            e.2 = e.2.max(a.gear);
        }
    }
    println!("strike jets above 150 m: {seen:?}");
    assert!(seen.keys().any(|k| k.starts_with("strike")), "no strike jet flew in twelve minutes");
    for (name, (n, down, _)) in &seen {
        assert!(*down * 10 <= *n, "{name}: gear down in {down} of {n} samples above 150 m");
    }
}
