//! Copy a source-owned JSON mirror while retaining stable allocation shape. Arithmetic and f64 bits are untouched.
use serde_json::Value;
pub(crate) fn mirror(to: &mut Value, from: &Value) {
    match (to, from) {
        (Value::Object(a), Value::Object(b)) if a.len() == b.len() && a.keys().eq(b.keys()) => {
            for (a, b) in a.values_mut().zip(b.values()) {
                mirror(a, b);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (a, b) in a.iter_mut().zip(b) {
                mirror(a, b);
            }
        }
        (Value::String(a), Value::String(b)) => a.clone_from(b),
        // Do not use Value equality as a shortcut: -0 and +0 compare equal but carry distinct arithmetic bits.
        (a, b) => *a = b.clone(),
    }
}
