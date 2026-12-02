//! Stable casting/performance profile from game/js/voice/delivery.js.
use ngc_core::jsmath as m;

fn hash(s: &str) -> u32 {
    let mut h = 2166136261u32;
    // JS for-of walks code points, then charCodeAt(0) takes that point's first UTF-16 unit.
    for c in s.chars() {
        let mut units = [0; 2];
        h = (h ^ c.encode_utf16(&mut units)[0] as u32).wrapping_mul(16777619);
    }
    h
}
fn fraction(id: &str, key: &str) -> f64 {
    hash(&(id.to_owned() + ":" + key)) as f64 / 4294967296.0
}
#[derive(Clone, Debug)]
pub struct Delivery {
    pub female: bool,
    pub voice: &'static str,
    pub rate: f64,
    pub pitch: f64,
    pub urgent: bool,
}
pub fn delivery_for(who: &str, role: &str, urgent: bool) -> Delivery {
    let female = role == "betty" || (role == "civ" && fraction(who, "sex") < 0.45);
    let measured = ["command", "tower", "boss", "rto", "lso"].contains(&role);
    Delivery {
        female,
        voice: if female {
            "Microsoft Zira"
        } else if fraction(who, "cast") < 0.5 {
            "Microsoft Mark"
        } else {
            "Microsoft David"
        },
        rate: m::round(
            (if measured { 0.97 } else { 1.01 }) * 100.0
                + fraction(who, "tempo") * 6.0
                + if urgent { 5.0 } else { 0.0 },
        ),
        pitch: m::round(-4.0 + fraction(who, "tone") * 8.0),
        urgent,
    }
}

const DIGITS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "niner"];
fn word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}
fn whitespace(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}' | '\u{0020}' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
fn replace_words(text: &str, patterns: &[&str], replacement: &str, insensitive: bool) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < text.len() {
        let before = text[..i].chars().next_back();
        let found = patterns.iter().find(|pattern| {
            !word(before)
                && text
                    .get(i..i + pattern.len())
                    .is_some_and(|s| if insensitive { s.eq_ignore_ascii_case(pattern) } else { s == **pattern })
                && !word(text.get(i + pattern.len()..).and_then(|s| s.chars().next()))
        });
        if let Some(pattern) = found {
            out.push_str(replacement);
            i += pattern.len();
        } else {
            let c = text[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}
fn callsign_numbers(text: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < text.len() {
        let mut matched = false;
        if !word(text[..i].chars().next_back()) {
            for name in ["Victory", "Raider", "Hotel", "Falcon", "Bullet", "Knight", "Huey"] {
                if !text.get(i..i + name.len()).is_some_and(|s| s.eq_ignore_ascii_case(name)) {
                    continue;
                }
                let mut end = i + name.len();
                while let Some(c) = text[end..].chars().next().filter(|c| whitespace(*c)) {
                    end += c.len_utf8();
                }
                if end == i + name.len() {
                    continue;
                }
                let begin = end;
                while text.as_bytes().get(end).is_some_and(u8::is_ascii_digit) {
                    end += 1;
                }
                if end == begin || word(text[end..].chars().next()) {
                    continue;
                }
                out.push_str(&text[i..i + name.len()]);
                out.push(' ');
                out.push_str(
                    &text[begin..end].bytes().map(|d| DIGITS[(d - b'0') as usize]).collect::<Vec<_>>().join(" "),
                );
                i = end;
                matched = true;
                break;
            }
        }
        if !matched {
            let c = text[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}
pub fn speech_text(text: &str) -> String {
    let mut s = callsign_numbers(text);
    s = replace_words(&s, &["RTB"], "returning to base", false);
    s = replace_words(&s, &["CAP"], "combat air patrol", false);
    s = replace_words(&s, &["UH1H", "UH-1H"], "Huey", true);
    s = replace_words(&s, &["CH46", "CH46E", "CH-46", "CH-46E"], "Sea Knight", true);
    s = replace_words(
        &s,
        &["FA18", "FA18A", "FA-18", "FA-18A", "F/A18", "F/A18A", "F/A-18", "F/A-18A"],
        "Hornet",
        true,
    );
    s = replace_words(&s, &["F14", "F14A", "F-14", "F-14A"], "Tomcat", true);
    s = replace_words(
        &s,
        &[
            "K130", "K130R", "K130H", "K-130", "K-130R", "K-130H", "KC130", "KC130R", "KC130H", "KC-130", "KC-130R",
            "KC-130H",
        ],
        "Hercules",
        true,
    );
    for (pattern, replacement) in [
        ("M113A2", "M one one three"),
        ("M151A2", "M one five one"),
        ("M35A2", "M three five"),
        ("M60A3", "M six zero"),
    ] {
        s = replace_words(&s, &[pattern], replacement, true);
    }
    s = replace_words(&s, &["AA"], "air defence", false).replace('%', " percent");
    let chars: Vec<char> = s.chars().collect();
    let mut dash = String::new();
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '—' | '–') {
            dash.push_str(". ");
        } else if i + 2 < chars.len() && whitespace(chars[i]) && chars[i + 1] == '-' && whitespace(chars[i + 2]) {
            dash.push_str(". ");
            i += 2;
        } else {
            dash.push(chars[i]);
        }
        i += 1;
    }
    let mut out = String::new();
    let mut space = false;
    for c in dash.chars() {
        if whitespace(c) {
            space = true;
        } else {
            if space && !out.is_empty() && !matches!(c, '.' | ',' | ';' | '!' | '?') {
                out.push(' ');
            }
            out.push(c);
            space = false;
        }
    }
    out.to_lowercase()
}
pub fn speech_ssml(text: &str, delivery: &Delivery) -> String {
    let mut escaped = String::new();
    for c in speech_text(text).chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(c),
        }
    }
    let pitch = if delivery.pitch >= 0.0 { format!("+{}", delivery.pitch) } else { delivery.pitch.to_string() };
    format!(
        "<speak version=\"1.0\" xmlns=\"http://www.w3.org/2001/10/synthesis\" xml:lang=\"en-US\"><prosody rate=\"{}%\" pitch=\"{}%\">{escaped}</prosody></speak>",
        delivery.rate, pitch
    )
}
