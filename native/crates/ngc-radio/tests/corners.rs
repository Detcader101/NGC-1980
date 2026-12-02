use ngc_radio::{commands as c, phrases as p};
use serde_json::json;
#[test]
fn js_numeric_spelling_and_niner_word_boundaries() {
    assert_eq!(c::js_string(&json!(1.0)), "1");
    assert_eq!(c::js_string(&json!(-0.0)), "0");
    for (n, s) in
        [(1e-7, "1e-7"), (1e-6, "0.000001"), (1e20, "100000000000000000000"), (1e21, "1e+21"), (1.23e22, "1.23e+22")]
    {
        assert_eq!(c::number_text(n), s);
    }
    assert_eq!(c::radio_words("niner_foo"), "niner foo");
    assert_eq!(c::radio_words("niner2"), "nine two");
    assert_eq!(c::radio_words("niner-foo"), "nine foo");
}
#[test]
fn fuel_decimal_ties_follow_js_to_fixed() {
    assert_eq!(p::fuel_call(1250.0), "1 point 3");
    assert_eq!(p::fuel_call(2250.0), "2 point 3");
    assert_eq!(p::fill("{x}/{missing}/{n}", &json!({"x":false,"n":0})), "false//0");
}
