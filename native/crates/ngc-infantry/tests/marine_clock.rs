//! The rich-to-cheap stance copy made by groundsim: undefined duration and a persistent NaN clock.
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_infantry::marine::Marine;
use serde_json::{Value, json};

fn height(x: f64, z: f64) -> f64 {
    0.3 * x - 0.2 * z
}
fn read(b: &Marine) -> Value {
    let n = |k: &str| f64_of(&b.state[k]);
    json!({"body":b.state,"clock":[b.stance_t(),b.stance_dur()],"height":b.height(),
        "part":b.part_at([n("x")+0.23,n("y")+0.9,n("z")]),
        "segments":[b.seg_hit([-4.0,0.22,0.0],[4.0,0.22,0.0],0.02),b.seg_hit([-4.0,1.0,0.0],[4.0,1.0,0.0],0.02)]})
}
#[test]
fn undefined_duration_nan_clock_isolated_replay() {
    let mut a = Acc::new("Marine NaN stance-clock isolated state/observations", Tol::DEFAULT);
    let mut clock = Acc::new("Marine NaN stance arithmetic", Tol::EXACT);
    let mut steps = 0;
    for c in Golden::load("infantry/marine-clock.reference.json").cases() {
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}/{i}", c["name"]);
            let mut b = Marine { state: s["state"]["body"].clone() };
            a.json(&read(&b), &s["state"], &format!("{at} restored"));
            // Compare the actual f64 accessors: JSON null/null equality alone cannot prove a NaN.
            clock.val(b.stance_t(), &s["state"]["clock"][0], || format!("{at} restored clock"));
            clock.val(b.stance_dur(), &s["state"]["clock"][1], || format!("{at} restored duration"));
            b.step(f64_of(&s["input"]["dt"]), &s["input"]["command"], &height, None);
            clock.val(b.stance_t(), &s["next"]["clock"][0], || format!("{at} next clock"));
            clock.val(b.stance_dur(), &s["next"]["clock"][1], || format!("{at} next duration"));
            a.json(&read(&b), &s["next"], &at);
            steps += 1;
        }
    }
    assert_eq!(steps, 405);
    assert!(clock.report());
    assert!(a.report());
}
#[test]
fn adapter_access_preserves_nan_through_sync_and_snapshot() {
    let mut b = Marine::new(&json!({}), Some(&height));
    assert!(b.stance_dur().is_nan());
    assert!(b.state.get("stanceDur").is_none());
    // The host copies the rich stance clock while the body still has no duration.
    b.set_stance_t(0.25);
    b.step(1.0 / 60.0, &json!({"stance":"stand"}), &height, None);
    assert!(b.stance_t().is_nan());
    assert!(b.state["stanceT"].is_null());
    let state: Value = serde_json::from_str(&serde_json::to_string(&b.state).unwrap()).unwrap();
    let mut restored = Marine { state };
    assert!(restored.stance_t().is_nan());
    restored.set_stance_t(b.stance_t());
    for _ in 0..5 {
        restored.step(0.5, &json!({"stance":"prone"}), &height, None);
        assert!(restored.stance_t().is_nan());
        assert_eq!(restored.state["stanceTo"], "stand");
    }
    restored.set_stance_dur(f64::NAN);
    assert!(restored.stance_dur().is_nan());
    restored.set_stance_t(0.25);
    restored.set_stance_dur(0.5);
    restored.step(0.125, &json!({"stance":"stand"}), &height, None);
    assert_eq!(restored.stance_t(), 0.5);
}
