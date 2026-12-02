//! A recursive comparison of a state the port serialised in the JS's shape with the state the JS recorded: numbers
//! within the accumulator's tolerance, everything else equal; keys the JS left out (undefined) must be absent or null.
use ngc_golden::{Acc, Value};

pub fn cmp(acc: &mut Acc, got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Number(_), Value::Number(w)) => {
            acc.num(got.as_f64().unwrap(), w.as_f64().unwrap(), || path.to_string())
        }
        (Value::Null, Value::Number(w)) => acc.num(f64::NAN, w.as_f64().unwrap(), || path.to_string()),
        (Value::Array(g), Value::Array(w)) => {
            acc.eq(g.len(), w.len(), || format!("{path} length"));
            for (k, (a, b)) in g.iter().zip(w).enumerate() {
                cmp(acc, a, b, &format!("{path}[{k}]"));
            }
        }
        (Value::Object(g), Value::Object(w)) => {
            for (k, b) in w {
                match g.get(k) {
                    Some(a) => cmp(acc, a, b, &format!("{path}.{k}")),
                    None => acc.eq("missing", "present", || format!("{path}.{k}")),
                }
            }
            for (k, a) in g {
                if !w.contains_key(k) && !a.is_null() {
                    acc.eq(format!("{a}"), "absent".to_string(), || format!("{path}.{k}"));
                }
            }
        }
        _ => acc.eq(got, want, || path.to_string()),
    }
}

/// A number for a JSON state: NaN (the JS's undefined) as null.
pub fn n(x: f64) -> Value {
    if x.is_nan() { Value::Null } else { serde_json::json!(x) }
}
