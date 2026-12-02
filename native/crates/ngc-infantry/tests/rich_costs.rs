mod common;
#[path = "common/richmarine.rs"]
mod rich_state;
use ngc_golden::{Acc, Golden, Tol, f64_of};
#[test]
fn fixed_live_rich_cost_paths_are_independently_restored_source_steps() {
    let mut raw = Acc::new("rich cost fixtures independently restored", Tol::EXACT);
    let mut next = Acc::new("rich cost fixtures whole step", Tol::DEFAULT);
    for c in Golden::load("infantry/rich-costs.reference.json").cases() {
        let step = &c["steps"][0];
        let (mut rm, mut inv, mut alloc) = rich_state::restore(&c["input"], &step["state"]);
        raw.json(
            &rich_state::snapshot(&rm, &inv, &alloc, &step["state"]["last"]),
            &step["state"],
            c["name"].as_str().unwrap(),
        );
        let cmd = &step["input"];
        let last = rm.step(
            f64_of(&cmd["dt"]),
            &cmd["ai"],
            &|_, _| 0.0,
            [f64_of(&cmd["steer"][0]), f64_of(&cmd["steer"][1])],
            &cmd["want"],
            &mut inv,
            &mut alloc,
        );
        rm.bridge.refresh(&mut rm.rifleman, &mut inv);
        next.json(&rich_state::snapshot(&rm, &inv, &alloc, &last), &step["next"], c["name"].as_str().unwrap());
    }
    assert!(raw.report());
    assert!(next.report());
}
