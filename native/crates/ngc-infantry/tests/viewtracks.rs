use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::viewmodel::{action_sample, authored_tracks};
use serde_json::json;
#[test]
fn source_all_authored_action_tracks_and_channel_samples() {
    let mut data = Acc::new("all35authored FP action tracks/channel samples", Tol::EXACT);
    let mut count = 0;
    for c in Golden::load("infantry/viewtracks.reference.json").cases() {
        let a = &c["input"]["args"];
        let got = if c["input"]["fn"] == "data" {
            authored_tracks().clone()
        } else {
            let sample = action_sample(
                a[0].as_str().unwrap(),
                a[1].as_str().unwrap(),
                a[2].as_str().unwrap(),
                a[3].as_f64().unwrap(),
                a[4].clone(),
            );
            json!({"a":sample.a,"b":sample.b,"t":sample.t})
        };
        data.json(&got, &c["output"], c["name"].as_str().unwrap());
        count += 1;
    }
    assert_eq!(count, 1507);
    assert!(data.report());
}
