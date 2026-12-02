use ngc_golden::{Acc, Golden, Tol};
use ngc_radio::commands::command_phrases;
use serde_json::json;
#[test]
fn source_grammar_priority_unique_order_and_two_thousand_cap() {
    let mut a = Acc::new("source command grammar", Tol::EXACT);
    for c in Golden::load("radio/grammar.reference.json").cases() {
        let p = &c["input"]["args"];
        let got = command_phrases(p[0].as_array().unwrap(), p[1].as_array().unwrap());
        a.json(&json!(got), &c["output"], c["name"].as_str().unwrap());
    }
    assert!(a.report());
}
