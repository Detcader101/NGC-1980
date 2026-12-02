//! Reading the goldens' scripts (steps `{ frame, fn, args }` with the JS's argument objects): a number field the JS
//! may leave undefined, a boolean the JS may give as a number.

use serde_json::Value;

/// A JS value as a number: a boolean is 1 / 0.
pub fn num(v: &Value) -> f64 {
    match v {
        Value::Bool(b) => *b as u8 as f64,
        _ => v.as_f64().unwrap_or_else(|| panic!("not a number: {v}")),
    }
}
/// A field that may be undefined (`None`).
pub fn opt(v: &Value, k: &str) -> Option<f64> {
    v.get(k).filter(|x| !x.is_null()).map(num)
}
/// A field with a default when undefined.
pub fn num_or(v: &Value, k: &str, d: f64) -> f64 {
    opt(v, k).unwrap_or(d)
}
/// A field's truthiness (`!!o.k`): undefined, false, 0 and NaN are false.
pub fn truthy(v: &Value, k: &str) -> bool {
    match v.get(k) {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
