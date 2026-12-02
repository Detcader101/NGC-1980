//! game/js/voice/phrases.js. Authored dialogue data is emitted separately from the JS source, not from goldens.
use crate::commands::{js_string, number_text};
use ngc_core::jsmath as m;
use serde_json::{Value, json};
use std::sync::LazyLock;
pub static PHRASES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/phrases.json")).expect("authored phrases"));
pub static RW_SIGNALS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/rw-signals.json")).expect("authored signals"));
pub fn digits(s: &str) -> String {
    const ONES: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "niner"];
    s.chars()
        .map(|c| {
            if c == '.' {
                "point".into()
            } else if c.is_ascii_digit() {
                ONES[c as usize - '0' as usize].into()
            } else {
                c.to_string()
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}
pub fn metres(d: f64) -> String {
    let r = if d < 60.0 {
        50.0
    } else if d < 175.0 {
        m::round(d / 50.0) * 50.0
    } else if d < 450.0 {
        m::round(d / 100.0) * 100.0
    } else if d < 700.0 {
        m::round(d / 200.0) * 200.0
    } else {
        let r = m::round(d / 1000.0) * 1000.0;
        if r == 0.0 || r.is_nan() { 1000.0 } else { r }
    };
    match r {
        50.0 => "fifty".into(),
        100.0 => "one hundred".into(),
        150.0 => "one-fifty".into(),
        200.0 => "two hundred".into(),
        250.0 => "two-fifty".into(),
        300.0 => "three hundred".into(),
        400.0 => "four hundred".into(),
        500.0 => "five hundred".into(),
        600.0 => "six hundred".into(),
        800.0 => "eight hundred".into(),
        1000.0 => "one thousand".into(),
        _ => number_text(r),
    }
}
pub fn clock(rel: f64) -> String {
    const CLOCK: [&str; 12] =
        ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
    let mut h = m::round(rel / (std::f64::consts::PI / 6.0)) % 12.0;
    if h < 0.0 {
        h += 12.0;
    }
    format!("{} o'clock", if h.is_finite() { CLOCK[h as usize] } else { "undefined" })
}
pub fn fire_dir(rel: f64) -> String {
    let a = ((rel % (2.0 * std::f64::consts::PI)) + 3.0 * std::f64::consts::PI) % (2.0 * std::f64::consts::PI)
        - std::f64::consts::PI;
    let d = a.abs() * 180.0 / std::f64::consts::PI;
    let s = if a > 0.0 { "right" } else { "left" };
    if d < 25.0 {
        "front".into()
    } else if d < 65.0 {
        format!("{s} front")
    } else if d < 115.0 {
        s.into()
    } else if d < 155.0 {
        format!("{s} rear")
    } else {
        "rear".into()
    }
}
// Exact positive binary-rational rounding for JS toFixed(1), whose ties differ
// from Rust formatting. This branch receives 0.1 <= k < 10 from fuel_call.
fn fixed_one(k: f64) -> String {
    if !k.is_finite() {
        return number_text(k);
    }
    let bits = k.to_bits();
    let mantissa = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    let exponent = ((bits >> 52) & 2047) as i32 - 1023 - 52;
    let numerator = mantissa as u128 * 10;
    let n = if exponent >= 0 {
        numerator << (exponent as u32)
    } else {
        let denominator = 1u128 << (-exponent as u32);
        numerator / denominator + u128::from((numerator % denominator) * 2 >= denominator)
    };
    format!("{}.{}", n / 10, n % 10)
}
pub fn fuel_call(lbs: f64) -> String {
    let k = m::max(0.1, lbs / 1000.0);
    if k >= 10.0 { number_text(m::round(k)) } else { fixed_one(k).replace('.', " point ") }
}
pub fn fill(t: &str, values: &Value) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < t.len() {
        if t.as_bytes()[i] == b'{' {
            let mut end = i + 1;
            while t.as_bytes().get(end).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
                end += 1;
            }
            if end > i + 1 && t.as_bytes().get(end) == Some(&b'}') {
                if let Some(value) = values.get(&t[i + 1..end]) {
                    out.push_str(&js_string(value));
                }
                i = end + 1;
                continue;
            }
        }
        let c = t[i..].chars().next().unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    out
}
pub fn count(lib: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for (role, cats) in lib.as_object().expect("phrase roles") {
        let cats = cats.as_object().expect("phrase categories");
        let n: usize = cats.values().map(|v| v.as_array().expect("phrase variants").len()).sum();
        out.insert(role.clone(), json!({"categories":cats.len(),"lines":n}));
    }
    Value::Object(out)
}
