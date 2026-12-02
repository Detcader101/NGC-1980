//! lcm8.js (LCM8, lcmDeck) against the JS: native/golden/ground/lcm8.json (exporter: tools/golden/ground/lcm8.mjs).

use ngc_golden::{Acc, Golden, Tol, f64_of, f64s};
use ngc_ground::armor::lcm8::{LCM8, lcm_deck};

#[test]
fn lcm8_golden() {
    let g = Golden::load("ground/lcm8.json");
    let c = g.case("deck");
    let l = &c["input"]["LCM8"];
    let mut t = Acc::new("lcm8.js LCM8", Tol::EXACT);
    for (got, k) in [
        (LCM8.l, "L"),
        (LCM8.b, "B"),
        (LCM8.draft, "DRAFT"),
        (LCM8.speed, "SPEED"),
        (LCM8.speed_light, "SPEED_LIGHT"),
        (LCM8.gunwale, "GUNWALE"),
        (LCM8.stern_deck, "STERN_DECK"),
        (LCM8.bow, "BOW"),
        (LCM8.stern, "STERN"),
    ] {
        t.num(got, f64_of(&l[k]), || k.into());
    }
    for (got, k, s) in [
        (LCM8.well.x, "WELL", "x"),
        (LCM8.well.z0, "WELL", "z0"),
        (LCM8.well.z1, "WELL", "z1"),
        (LCM8.well.y, "WELL", "y"),
        (LCM8.pilothouse.z, "PILOTHOUSE", "z"),
        (LCM8.pilothouse.w, "PILOTHOUSE", "w"),
        (LCM8.pilothouse.d, "PILOTHOUSE", "d"),
        (LCM8.pilothouse.roof, "PILOTHOUSE", "roof"),
        (LCM8.ramp.len, "RAMP", "len"),
        (LCM8.ramp.hw, "RAMP", "hw"),
        (LCM8.ramp.up, "RAMP", "up"),
        (LCM8.ramp.down, "RAMP", "down"),
    ] {
        t.num(got, f64_of(&l[k][s]), || format!("{k}.{s}"));
    }
    // sin / cos in the ramp: the default tolerance
    let mut d = Acc::new("lcm8.js lcmDeck", Tol::DEFAULT);
    for (i, r) in c["output"].as_array().unwrap().iter().enumerate() {
        let r = f64s(r);
        d.num(lcm_deck(r[0], r[1], r[2]), r[3], || format!("#{i} ({}, {}, {})", r[0], r[1], r[2]));
    }
    assert!(t.report() & d.report());
}
