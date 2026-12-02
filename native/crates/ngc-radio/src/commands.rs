//! game/js/voice/commands.js. Protocol records are JSON data; no recognizer or game engine is imported.
use serde_json::{Value, json};

pub fn js_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => number_text(n.as_f64().expect("JS number")),
        Value::Array(v) => {
            v.iter().map(|v| if v.is_null() { String::new() } else { js_string(v) }).collect::<Vec<_>>().join(",")
        }
        Value::Object(_) => "[object Object]".into(),
    }
}
pub fn number_text(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n == f64::INFINITY {
        return "Infinity".into();
    }
    if n == f64::NEG_INFINITY {
        return "-Infinity".into();
    }
    if n == 0.0 {
        return "0".into();
    }
    if n.abs() >= 1e21 || n.abs() < 1e-6 {
        let scientific = format!("{n:e}");
        let (mantissa, exponent) = scientific.split_once('e').expect("scientific number");
        let exponent: i32 = exponent.parse().unwrap();
        format!("{mantissa}e{}{exponent}", if exponent >= 0 { "+" } else { "" })
    } else {
        n.to_string()
    }
}
pub fn radio_words(s: &str) -> String {
    const DIGITS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    let mut digits = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_digit() {
            digits.push(' ');
            digits.push_str(DIGITS[c as usize - '0' as usize]);
            digits.push(' ');
        } else {
            digits.push(c);
        }
    }
    let mut normalized = String::new();
    let mut i = 0;
    while i < digits.len() {
        let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if digits.get(i..i + 5) == Some("niner")
            && !word(digits[..i].chars().next_back())
            && !word(digits.get(i + 5..).and_then(|s| s.chars().next()))
        {
            normalized.push_str("nine");
            i += 5;
        } else {
            let c = digits[i..].chars().next().unwrap();
            normalized.push(c);
            i += c.len_utf8();
        }
    }
    let words =
        normalized.chars().map(|c| if c.is_ascii_lowercase() || c == ' ' { c } else { ' ' }).collect::<String>();
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}
pub fn radio_number(s: &str) -> String {
    const DIGITS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "niner"];
    s.chars()
        .map(|c| if c.is_ascii_digit() { DIGITS[c as usize - '0' as usize] } else { "" })
        .collect::<Vec<_>>()
        .join(" ")
}
fn order_text(action: &str) -> Option<&'static str> {
    Some(match action {
        "check" => "Radio check",
        "status" => "Report status",
        "again" => "Say again",
        "hold" => "Hold position",
        "rtb" => "Return to base",
        "move" => "Move to",
        "proceed" => "Proceed to",
        "defend" => "Defend",
        "correct" => "Correct",
        "disregard" => "Disregard",
        _ => return None,
    })
}
pub fn orders_for(target: &Value, places: &[Value]) -> Vec<Value> {
    let mut orders = target["orders"].as_array().cloned().unwrap_or_default();
    if let Some(actions) = target["actions"].as_array() {
        for action in actions {
            let Some(action) = action.as_str() else { continue };
            if orders.iter().any(|o| o["action"] == action) {
                continue;
            }
            let Some(text) = order_text(action) else { continue };
            if ["move", "proceed", "defend"].contains(&action) {
                for place in places {
                    orders.push(json!({"action":action,"body":format!("{text} {}",place["name"].as_str().unwrap()),"label":text,"destination":place["name"],"place":place}));
                }
            } else {
                orders.push(json!({"action":action,"body":text,"label":text,"ending":if action=="disregard"{"Out"}else{"Over"}}));
            }
        }
    }
    orders
}
fn ending(order: &Value) -> &str {
    order["ending"].as_str().filter(|s| !s.is_empty()).unwrap_or("Over")
}
pub fn command_call(target: &Value, order: &Value) -> String {
    format!(
        "{}, this is Command. {}. {}.",
        target["call"].as_str().unwrap(),
        order["body"].as_str().unwrap(),
        ending(order)
    )
}
/// localrecognition.js's pure grammar list: procedure calls first, stable deduplication, original 2,000-call cap.
pub fn command_phrases(targets: &[Value], places: &[Value]) -> Vec<String> {
    let mut calls = targets
        .iter()
        .flat_map(|t| {
            orders_for(t, places).into_iter().map(move |o| {
                let destination = &o["destination"];
                let truth = match destination {
                    Value::Null => false,
                    Value::Bool(v) => *v,
                    Value::Number(v) => v.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
                    Value::String(v) => !v.is_empty(),
                    _ => true,
                };
                (!truth, command_call(t, &o))
            })
        })
        .collect::<Vec<_>>();
    calls.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut seen = std::collections::HashSet::new();
    calls.into_iter().map(|(_, call)| call).filter(|call| seen.insert(call.clone())).take(2000).collect()
}
fn no(reason: &str) -> Value {
    json!({"ok":false,"reason":reason})
}
pub fn parse_command(text: &str, targets: &[Value], places: &[Value]) -> Value {
    let s = radio_words(text);
    if s.is_empty() || s.len() > 240 {
        return no("Say again. Send one short call.");
    }
    let spaced = format!(" {s} ");
    if spaced.contains(" over and out ") || spaced.contains(" roger wilco ") {
        return no("Use OVER when a reply is expected. Do not combine ROGER and WILCO.");
    }
    let malformed = || no("Say again: station callsign, THIS IS COMMAND, order, OVER.");
    let Some((call, rest)) = s.split_once(" this is command ") else { return malformed() };
    let Some((body, end)) = rest.rsplit_once(' ') else { return malformed() };
    if call.is_empty() || body.is_empty() || !["over", "out"].contains(&end) {
        return malformed();
    }
    let matches: Vec<_> = targets
        .iter()
        .filter(|t| {
            radio_words(t["call"].as_str().unwrap()) == call
                || t["aliases"]
                    .as_array()
                    .is_some_and(|aliases| aliases.iter().any(|a| radio_words(a.as_str().unwrap()) == call))
        })
        .collect();
    if matches.len() != 1 {
        return no(if matches.is_empty() {
            "Station not available. Use a callsign on the radio roster."
        } else {
            "Ambiguous callsign. Use the full callsign."
        });
    }
    let target = matches[0];
    let body = if body == "return to mother" { "return to base" } else { body };
    let orders: Vec<_> =
        orders_for(target, places).into_iter().filter(|o| radio_words(o["body"].as_str().unwrap()) == body).collect();
    if orders.len() != 1 {
        return no("Say again. Use one of this station’s listed orders and the complete destination.");
    }
    let order = &orders[0];
    if end != radio_words(ending(order)) {
        return no(if ending(order) == "Out" {
            "End DISREGARD with OUT."
        } else {
            "End this call with OVER to request a reply."
        });
    }
    json!({"ok":true,"target":target,"action":order["action"],"place":order["place"],"order":order,"key":format!("{}:{}",target["id"].as_str().unwrap(),radio_words(order["body"].as_str().unwrap()))})
}
pub fn select_command(alternatives: &[Value], targets: &[Value], places: &[Value]) -> Value {
    let Some(first) = alternatives.first() else { return no("Nothing heard. Say again.") };
    let confidence = first["confidence"].as_f64().unwrap_or(f64::NAN);
    if confidence > 0.0 && confidence < 0.65 {
        return no("Reception unclear. Say again.");
    }
    let primary = parse_command(first["transcript"].as_str().unwrap_or("undefined"), targets, places);
    if primary["ok"] != true {
        return primary;
    }
    for a in &alternatives[1..] {
        let p = parse_command(a["transcript"].as_str().unwrap_or("undefined"), targets, places);
        if p["ok"] == true && p["key"] != primary["key"] {
            return no("Ambiguous reception. Say again the callsign and order.");
        }
    }
    primary
}
