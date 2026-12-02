//! The feed's text: a small deterministic YAML writer and reader for one subset, the JSON twin, and the token count.
//!
//! No YAML dependency (the brief: a writer of our own). The subset is what the feed writes and what an action may be:
//! - a document is a **block map** at indent 0 (`key: value` per line, a fixed key order: the order the [`Node::Map`]
//!   holds);
//! - a value in it is a scalar, a **flow map** `{a: 1, b: x}`, a **flow list** `[1, 2]`, or (for a list of maps, such
//!   as `view`) a **block list** of flow items, one `  - {..}` per line;
//! - the reader also takes block maps nested by indentation (two spaces), `#` comments outside quotes, and the
//!   document markers `---` / `...`; anything else (anchors, tags, multi-line strings, `|` / `>`) is refused.
//!
//! Numbers are written with a fixed number of decimals per key ([`Node::Num`]), never in exponent form, and a rounded
//! zero never keeps its minus sign, so the same state always prints the same bytes.

use std::fmt::Write as _;

/// A value in a frame or an action.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Null,
    Bool(bool),
    /// a number and the decimals it is printed with (and compared at)
    Num(f64, u8),
    Str(String),
    List(Vec<Node>),
    /// keys in their fixed order
    Map(Vec<(String, Node)>),
}

/// `x` rounded to `d` decimals as it is printed (a rounded zero has no sign).
pub fn fixed(x: f64, d: u8) -> String {
    if !x.is_finite() {
        return "null".into();
    }
    let s = format!("{:.*}", d as usize, x);
    if s.starts_with('-') && s[1..].bytes().all(|b| b == b'0' || b == b'.') { s[1..].to_string() } else { s }
}

impl Node {
    pub fn num(x: f64, d: u8) -> Node {
        Node::Num(x, d)
    }
    pub fn int(x: i64) -> Node {
        Node::Num(x as f64, 0)
    }
    pub fn str(s: impl Into<String>) -> Node {
        Node::Str(s.into())
    }
    /// A map from pairs (the order given is the order printed).
    pub fn map(kv: Vec<(&str, Node)>) -> Node {
        Node::Map(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    /// The value of `key` in a map.
    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(kv) => kv.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Node> {
        match self {
            Node::Map(kv) => kv.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    /// A dotted path (`hud.agl_m`).
    pub fn path(&self, p: &str) -> Option<&Node> {
        p.split('.').try_fold(self, |n, k| n.get(k))
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Node::Num(x, _) => Some(*x),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Node::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Node::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_list(&self) -> Option<&[Node]> {
        match self {
            Node::List(l) => Some(l),
            _ => None,
        }
    }
    /// Set (or append) `key` in a map.
    pub fn set(&mut self, key: &str, v: Node) {
        if let Node::Map(kv) = self {
            match kv.iter_mut().find(|(k, _)| k == key) {
                Some(e) => e.1 = v,
                None => kv.push((key.to_string(), v)),
            }
        }
    }
    /// Remove `key` from a map.
    pub fn remove(&mut self, key: &str) -> Option<Node> {
        if let Node::Map(kv) = self {
            if let Some(i) = kv.iter().position(|(k, _)| k == key) {
                return Some(kv.remove(i).1);
            }
        }
        None
    }

    /// Equal as printed: numbers compare by their printed text (so a change below the resolution is no change).
    pub fn same(&self, o: &Node) -> bool {
        match (self, o) {
            (Node::Num(a, da), Node::Num(b, db)) => da == db && fixed(*a, *da) == fixed(*b, *db),
            (Node::List(a), Node::List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y)),
            (Node::Map(a), Node::Map(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|((ka, va), (kb, vb))| ka == kb && va.same(vb))
            }
            _ => self == o,
        }
    }
}

// ------------------------------------------------------------------------------------------------ writing

/// A plain scalar needs no quotes: letters, digits and `_ . - / + %`, not empty, not read back as a number, a bool or
/// null.
fn plain_ok(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/' | b'+' | b'%'))
        && !matches!(s, "true" | "false" | "null" | "~")
        && s.parse::<f64>().is_err()
        && !s.starts_with('-')
}

fn write_str(out: &mut String, s: &str) {
    if plain_ok(s) {
        out.push_str(s);
        return;
    }
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// One value in flow style.
pub fn write_flow(out: &mut String, n: &Node) {
    match n {
        Node::Null => out.push_str("null"),
        Node::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Node::Num(x, d) => out.push_str(&fixed(*x, *d)),
        Node::Str(s) => write_str(out, s),
        Node::List(l) => {
            out.push('[');
            for (i, v) in l.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_flow(out, v);
            }
            out.push(']');
        }
        Node::Map(kv) => {
            out.push('{');
            for (i, (k, v)) in kv.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_str(out, k);
                out.push_str(": ");
                write_flow(out, v);
            }
            out.push('}');
        }
    }
}

/// A document: the top map in block style; a list of maps as a block list of flow items; everything else in flow.
pub fn to_yaml(doc: &Node) -> String {
    let mut out = String::new();
    let Node::Map(kv) = doc else {
        write_flow(&mut out, doc);
        out.push('\n');
        return out;
    };
    for (k, v) in kv {
        write_str(&mut out, k);
        out.push(':');
        match v {
            Node::List(l) if !l.is_empty() && l.iter().all(|x| matches!(x, Node::Map(_))) => {
                out.push('\n');
                for it in l {
                    out.push_str("  - ");
                    write_flow(&mut out, it);
                    out.push('\n');
                }
            }
            _ => {
                out.push(' ');
                write_flow(&mut out, v);
                out.push('\n');
            }
        }
    }
    out
}

/// The JSON twin: the same structure, numbers rounded to their decimals (JSON prints them without trailing zeros).
pub fn to_json(n: &Node) -> serde_json::Value {
    use serde_json::Value;
    match n {
        Node::Null => Value::Null,
        Node::Bool(b) => Value::Bool(*b),
        Node::Num(x, d) => {
            let t = fixed(*x, *d);
            if *d == 0 {
                t.parse::<i64>().map(Value::from).unwrap_or(Value::Null)
            } else {
                t.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map_or(Value::Null, Value::Number)
            }
        }
        Node::Str(s) => Value::String(s.clone()),
        Node::List(l) => Value::Array(l.iter().map(to_json).collect()),
        Node::Map(kv) => {
            // serde_json's map keeps insertion order only with its `preserve_order` feature, which the workspace does
            // not turn on: the twin's keys come out sorted. The YAML is the one with the fixed order.
            Value::Object(kv.iter().map(|(k, v)| (k.clone(), to_json(v))).collect())
        }
    }
}

// ------------------------------------------------------------------------------------------------ tokens

/// The tokens a model's tokenizer makes of `s`, counted without a tokenizer: the pre-tokens of OpenAI's cl100k
/// splitting rule, applied by hand (ASCII text): a run of letters with at most one other character before it (a space,
/// `_`, `{`: `_fwd` and ` flying` are one each), digits in groups of at most three, a run of punctuation with at most
/// one space before it, a newline with the spaces around it, other spaces. A byte-pair tokenizer never merges across
/// pre-tokens and only sometimes splits one, so this is a lower bound that real tokenizers of 2024-26 exceed by a
/// little on this text (rare fragments such as `isl` or `ralt` split in two): read it as within about +15 %. Not
/// checked against a real tokenizer in this job (no model calls; a calibration to do once one is at hand).
pub fn tokens(s: &str) -> usize {
    let b = s.as_bytes();
    let (mut i, mut n) = (0, 0);
    let alpha = |c: u8| c.is_ascii_alphabetic() || c >= 0x80;
    let punct = |c: u8| !alpha(c) && !c.is_ascii_digit() && !c.is_ascii_whitespace();
    while i < b.len() {
        let c = b[i];
        n += 1;
        if alpha(c) || (c != b'\n' && !c.is_ascii_digit() && i + 1 < b.len() && alpha(b[i + 1])) {
            i += 1;
            while i < b.len() && alpha(b[i]) {
                i += 1;
            }
        } else if c.is_ascii_digit() {
            let mut k = 0;
            while i < b.len() && b[i].is_ascii_digit() && k < 3 {
                i += 1;
                k += 1;
            }
        } else if punct(c) || (c == b' ' && i + 1 < b.len() && punct(b[i + 1])) {
            i += 1;
            while i < b.len() && punct(b[i]) {
                i += 1;
            }
            while i < b.len() && b[i] == b'\n' {
                i += 1;
            }
        } else if c == b'\n' || c == b' ' {
            // spaces, then newlines: one; spaces alone before a digit: one
            while i < b.len() && b[i] == b' ' {
                i += 1;
            }
            while i < b.len() && b[i] == b'\n' {
                i += 1;
            }
            while i < b.len() && b[i] == b' ' && i + 1 < b.len() && b[i + 1] == b' ' {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    n
}

// ------------------------------------------------------------------------------------------------ reading

/// Why a text was refused.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(s: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError(s.into()))
}

/// The line without a `#` comment (outside quotes) and trailing spaces.
fn strip_comment(l: &str) -> &str {
    let b = l.as_bytes();
    let mut q = false;
    for i in 0..b.len() {
        match b[i] {
            b'"' if i == 0 || b[i - 1] != b'\\' => q = !q,
            b'#' if !q && (i == 0 || b[i - 1] == b' ') => return l[..i].trim_end(),
            _ => {}
        }
    }
    l.trim_end()
}

/// One document (block map, or a single flow value).
pub fn parse(text: &str) -> Result<Node, ParseError> {
    let mut lines: Vec<(usize, &str)> = Vec::new();
    for raw in text.lines() {
        if raw.contains('\t') {
            return err("a tab in the indentation");
        }
        let l = strip_comment(raw);
        let t = l.trim_start();
        if t.is_empty() || t == "---" || t == "..." {
            continue;
        }
        lines.push((l.len() - t.len(), t));
    }
    if lines.is_empty() {
        return Ok(Node::Map(Vec::new()));
    }
    if lines.len() == 1 && (lines[0].1.starts_with('{') || lines[0].1.starts_with('[')) {
        return flow_all(lines[0].1);
    }
    let mut i = 0;
    let n = block(&lines, &mut i, 0)?;
    if i != lines.len() {
        return err(format!("unexpected indentation at `{}`", lines[i].1));
    }
    Ok(n)
}

fn block(lines: &[(usize, &str)], i: &mut usize, ind: usize) -> Result<Node, ParseError> {
    if lines[*i].1.starts_with("- ") || lines[*i].1 == "-" {
        let mut out = Vec::new();
        while *i < lines.len() && lines[*i].0 == ind && (lines[*i].1.starts_with("- ") || lines[*i].1 == "-") {
            let rest = lines[*i].1[1..].trim_start();
            if rest.is_empty() || rest.contains(": ") && !rest.starts_with('{') {
                return err("a block list item must be a flow value");
            }
            out.push(flow_all(rest)?);
            *i += 1;
        }
        return Ok(Node::List(out));
    }
    let mut kv: Vec<(String, Node)> = Vec::new();
    while *i < lines.len() && lines[*i].0 == ind {
        let t = lines[*i].1;
        let (k, rest) = split_key(t)?;
        if kv.iter().any(|(kk, _)| *kk == k) {
            return err(format!("key `{k}` twice"));
        }
        *i += 1;
        let v = if rest.is_empty() {
            if *i < lines.len() && lines[*i].0 > ind {
                let ni = lines[*i].0;
                block(lines, i, ni)?
            } else if *i < lines.len() && lines[*i].0 == ind && lines[*i].1.starts_with("- ") {
                // a block list at the key's own indentation (YAML allows it)
                block(lines, i, ind)?
            } else {
                Node::Null
            }
        } else {
            flow_all(rest)?
        };
        kv.push((k, v));
    }
    if *i < lines.len() && lines[*i].0 > ind {
        return err(format!("unexpected indentation at `{}`", lines[*i].1));
    }
    Ok(Node::Map(kv))
}

fn split_key(t: &str) -> Result<(String, &str), ParseError> {
    let (k, rest) = if let Some(p) = t.strip_prefix('"') {
        let e = p.find('"').ok_or_else(|| ParseError("unterminated key".into()))?;
        let after = &p[e + 1..];
        let r = after.strip_prefix(':').ok_or_else(|| ParseError(format!("no `:` after the key in `{t}`")))?;
        (p[..e].to_string(), r)
    } else {
        let p = t.find(':').ok_or_else(|| ParseError(format!("not `key: value`: `{t}`")))?;
        (t[..p].trim().to_string(), &t[p + 1..])
    };
    if !rest.is_empty() && !rest.starts_with(' ') {
        return err(format!("no space after `:` in `{t}`"));
    }
    if k.is_empty() {
        return err("an empty key");
    }
    Ok((k, rest.trim()))
}

fn flow_all(s: &str) -> Result<Node, ParseError> {
    let b = s.as_bytes();
    let mut i = 0;
    let n = flow(b, &mut i)?;
    skip_ws(b, &mut i);
    if i != b.len() {
        return err(format!("trailing text `{}`", &s[i..]));
    }
    Ok(n)
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && b[*i] == b' ' {
        *i += 1;
    }
}

fn flow(b: &[u8], i: &mut usize) -> Result<Node, ParseError> {
    skip_ws(b, i);
    if *i >= b.len() {
        return err("a value is missing");
    }
    match b[*i] {
        b'{' => {
            *i += 1;
            let mut kv: Vec<(String, Node)> = Vec::new();
            loop {
                skip_ws(b, i);
                if *i < b.len() && b[*i] == b'}' {
                    *i += 1;
                    break;
                }
                let k = match flow(b, i)? {
                    Node::Str(s) => s,
                    Node::Num(x, d) => fixed(x, d),
                    _ => return err("a map key must be a word"),
                };
                skip_ws(b, i);
                if *i >= b.len() || b[*i] != b':' {
                    return err(format!("no `:` after `{k}`"));
                }
                *i += 1;
                let v = flow(b, i)?;
                if kv.iter().any(|(kk, _)| *kk == k) {
                    return err(format!("key `{k}` twice"));
                }
                kv.push((k, v));
                skip_ws(b, i);
                match b.get(*i) {
                    Some(b',') => *i += 1,
                    Some(b'}') => {}
                    _ => return err("a flow map is not closed"),
                }
            }
            Ok(Node::Map(kv))
        }
        b'[' => {
            *i += 1;
            let mut l = Vec::new();
            loop {
                skip_ws(b, i);
                if *i < b.len() && b[*i] == b']' {
                    *i += 1;
                    break;
                }
                l.push(flow(b, i)?);
                skip_ws(b, i);
                match b.get(*i) {
                    Some(b',') => *i += 1,
                    Some(b']') => {}
                    _ => return err("a flow list is not closed"),
                }
            }
            Ok(Node::List(l))
        }
        b'"' => {
            *i += 1;
            let mut s = String::new();
            let start = *i;
            let mut raw: Vec<u8> = Vec::new();
            while *i < b.len() && b[*i] != b'"' {
                if b[*i] == b'\\' && *i + 1 < b.len() {
                    *i += 1;
                    match b[*i] {
                        b'n' => raw.push(b'\n'),
                        c => raw.push(c),
                    }
                } else {
                    raw.push(b[*i]);
                }
                *i += 1;
            }
            if *i >= b.len() {
                return err(format!("unterminated string from byte {start}"));
            }
            *i += 1;
            s.push_str(&String::from_utf8_lossy(&raw));
            Ok(Node::Str(s))
        }
        b'&' | b'*' | b'!' | b'|' | b'>' => err("anchors, tags and block scalars are not taken"),
        _ => {
            let st = *i;
            while *i < b.len() && !matches!(b[*i], b',' | b']' | b'}') {
                if b[*i] == b':' && (*i + 1 >= b.len() || b[*i + 1] == b' ') {
                    break;
                }
                *i += 1;
            }
            let t = std::str::from_utf8(&b[st..*i]).unwrap_or("").trim();
            Ok(scalar(t))
        }
    }
}

fn scalar(t: &str) -> Node {
    match t {
        "true" => return Node::Bool(true),
        "false" => return Node::Bool(false),
        "null" | "~" | "" => return Node::Null,
        _ => {}
    }
    if let Ok(x) = t.parse::<f64>() {
        if t.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.')) {
            let d = t.split_once('.').map_or(0, |(_, f)| f.len().min(9)) as u8;
            return Node::Num(x, d);
        }
    }
    Node::Str(t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_back() {
        let doc = Node::map(vec![
            ("v", Node::int(0)),
            ("t", Node::num(92.05, 2)),
            ("kind", Node::str("full")),
            ("seat", Node::map(vec![("craft", Node::str("UH-1H")), ("side", Node::str("blue"))])),
            ("neg", Node::num(-0.0001, 2)),
            ("list", Node::List(vec![Node::num(0.02, 2), Node::num(-0.1, 2)])),
            ("view", Node::List(vec![Node::map(vec![("id", Node::str("pad-16")), ("rel_deg", Node::num(12.5, 1))])])),
            ("msg", Node::str("DUSTOFF 2, CLEARED: \"BRAVO\"")),
            ("empty", Node::List(vec![])),
        ]);
        let y = to_yaml(&doc);
        assert!(y.contains("neg: 0.00\n"), "{y}");
        assert!(y.contains("view:\n  - {id: pad-16, rel_deg: 12.5}\n"), "{y}");
        let back = parse(&y).unwrap();
        assert!(back.same(&doc), "{y}\n{back:?}");
        assert_eq!(to_yaml(&back), y);
    }

    #[test]
    fn reads_the_arena_example_action() {
        let a = "seq: 1841                 # the frame this answers\n\
                 set: {cyclic: [0.00, -0.06], collective: 0.52, pedal: 0.02}   # axes hold\n\
                 press: [force_trim]\nhead: {yaw_deg: 20, pitch_deg: -10}\n";
        let n = parse(a).unwrap();
        assert_eq!(n.path("set.collective").and_then(Node::as_f64), Some(0.52));
        assert_eq!(n.path("head.pitch_deg").and_then(Node::as_f64), Some(-10.0));
        assert_eq!(n.get("press").and_then(Node::as_list).map(|l| l.len()), Some(1));
        // nested block maps
        let b = parse("set:\n  collective: 0.5\n  pedal: -0.1\nseq: 3\n").unwrap();
        assert_eq!(b.path("set.pedal").and_then(Node::as_f64), Some(-0.1));
    }

    #[test]
    fn refuses_what_it_does_not_take() {
        assert!(parse("a: &x 1\n").is_err());
        assert!(parse("a: {b: 1\n").is_err());
        assert!(parse("a:1\n").is_err());
        assert!(parse("a: 1\na: 2\n").is_err());
        assert!(parse("a: 1\n   b: 2\n").is_err());
    }

    #[test]
    fn token_estimate() {
        assert_eq!(tokens("seq: 1841"), 5); // seq : ␠ 184 1
        assert_eq!(tokens("{a: 1}"), 5); // {a : ␠ 1 }
        assert_eq!(tokens("hello world"), 2);
        assert_eq!(tokens("drift_fwd_kt: 0"), 6); // drift _fwd _kt : ␠ 0
    }
}
