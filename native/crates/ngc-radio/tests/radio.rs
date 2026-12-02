use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_radio::radio::{self, Automation, Ducking, SaturationCurves};
use serde_json::json;
use std::sync::Arc;
#[test]
fn net_duration_curve_and_one_step_ducking_match_source() {
    let mut arithmetic = Acc::new("radio net/duration/ducking source rules", Tol::EXACT);
    let mut f32s = Acc::new("radio saturation Float32 table", Tol::F32);
    let mut bits = Acc::new("radio saturation Float32 source bits", Tol::EXACT);
    let mut curves = SaturationCurves::default();
    for c in Golden::load("radio/radio.reference.json").cases() {
        let a = &c["input"]["args"];
        let name = c["name"].as_str().unwrap();
        let out = match c["input"]["fn"].as_str().unwrap() {
            "net" => {
                let n = radio::net_kind(a[0].as_str().unwrap());
                json!({"hp":n.highpass,"lp":n.lowpass,"drive":n.drive,"hiss":n.hiss,"sq":n.squelch,"tail":n.tail,"het":n.heterodyne,"click":n.click})
            }
            "line" => json!(radio::line_seconds(a[0].as_str().unwrap(), f64_of(&a[1]))),
            "curve" => {
                let k = f64_of(&a[0]);
                let curve = curves.curve(k);
                f32s.json(&json!(*curve), &c["output"]["values"], name);
                bits.json(&json!(curve.iter().map(|x| x.to_bits()).collect::<Vec<_>>()), &c["output"]["bits"], name);
                assert_eq!(Arc::ptr_eq(&curve, &curves.curve(k)), c["output"]["same"] == true);
                continue;
            }
            "signal" => {
                let steps = a[1].as_array().unwrap().iter().map(|s| [f64_of(&s[0]), f64_of(&s[1])]).collect::<Vec<_>>();
                json!(radio::signal_duration(f64_of(&a[0]), &steps))
            }
            "duck" => {
                let i = &a[0];
                let s = &i["state"];
                let mut d = Ducking { duck: f64_of(&s["duck"]), base: s["base"].as_f64(), ducks: f64_of(&s["ducks"]) };
                let command = i["command"].as_str().unwrap();
                let commands = if command.ends_with("on") {
                    d.on(i["master"].as_f64(), f64_of(&i["now"]))
                } else {
                    d.off(!i["master"].is_null(), f64_of(&i["now"]), command == "cut")
                };
                let calls = commands
                    .into_iter()
                    .map(|c| match c {
                        Automation::Cancel { at } => json!({"f":"cancel","a":[at]}),
                        Automation::Target { value, at, tau } => json!({"f":"target","a":[value,at,tau]}),
                    })
                    .collect::<Vec<_>>();
                json!({"duck":d.duck,"base":d.base,"ducks":d.ducks,"calls":calls})
            }
            _ => panic!("unknown source function"),
        };
        arithmetic.json(&out, &c["output"], name);
    }
    assert!(arithmetic.report());
    assert!(f32s.report());
    assert!(bits.report());
}
