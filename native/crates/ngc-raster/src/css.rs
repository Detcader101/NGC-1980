//! The two CSS micro-languages a canvas reads: colours (`fillStyle`) and the `font` shorthand.

/// A colour as the canvas takes it: red, green, blue, alpha in 0..1, not premultiplied. `None` for a string a
/// browser would reject (the canvas then keeps the style it had).
pub fn color(s: &str) -> Option<[f32; 4]> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        let d: Vec<u32> = hex.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
        let f = |v: u32| v as f32 / 255.0;
        return match d.len() {
            3 => Some([f(d[0] * 17), f(d[1] * 17), f(d[2] * 17), 1.0]),
            4 => Some([f(d[0] * 17), f(d[1] * 17), f(d[2] * 17), f(d[3] * 17)]),
            6 => Some([f(d[0] * 16 + d[1]), f(d[2] * 16 + d[3]), f(d[4] * 16 + d[5]), 1.0]),
            8 => Some([f(d[0] * 16 + d[1]), f(d[2] * 16 + d[3]), f(d[4] * 16 + d[5]), f(d[6] * 16 + d[7])]),
            _ => None,
        };
    }
    let lower = s.to_ascii_lowercase();
    for (name, with_alpha) in [("rgba(", true), ("rgb(", false)] {
        if let Some(body) = lower.strip_prefix(name).and_then(|b| b.strip_suffix(')')) {
            let parts: Vec<&str> = body.split([',', '/', ' ']).map(str::trim).filter(|p| !p.is_empty()).collect();
            if parts.len() < 3 || parts.len() > 4 {
                return None;
            }
            let chan = |p: &str| -> Option<f32> {
                match p.strip_suffix('%') {
                    Some(pc) => Some((pc.parse::<f32>().ok()? / 100.0).clamp(0.0, 1.0)),
                    None => Some((p.parse::<f32>().ok()? / 255.0).clamp(0.0, 1.0)),
                }
            };
            let alpha = |p: &str| -> Option<f32> {
                match p.strip_suffix('%') {
                    Some(pc) => Some((pc.parse::<f32>().ok()? / 100.0).clamp(0.0, 1.0)),
                    None => Some(p.parse::<f32>().ok()?.clamp(0.0, 1.0)),
                }
            };
            let a = if parts.len() == 4 { alpha(parts[3])? } else { 1.0 };
            let _ = with_alpha; // rgb() with four values and rgba() with three are both legal CSS
            return Some([chan(parts[0])?, chan(parts[1])?, chan(parts[2])?, a]);
        }
    }
    let rgb = |r: u8, g: u8, b: u8| Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]);
    match lower.as_str() {
        "transparent" => Some([0.0, 0.0, 0.0, 0.0]),
        "black" => rgb(0, 0, 0),
        "white" => rgb(255, 255, 255),
        "red" => rgb(255, 0, 0),
        "lime" => rgb(0, 255, 0),
        "green" => rgb(0, 128, 0),
        "blue" => rgb(0, 0, 255),
        "yellow" => rgb(255, 255, 0),
        "orange" => rgb(255, 165, 0),
        "cyan" | "aqua" => rgb(0, 255, 255),
        "magenta" | "fuchsia" => rgb(255, 0, 255),
        "gray" | "grey" => rgb(128, 128, 128),
        "silver" => rgb(192, 192, 192),
        "maroon" => rgb(128, 0, 0),
        "navy" => rgb(0, 0, 128),
        "olive" => rgb(128, 128, 0),
        "purple" => rgb(128, 0, 128),
        "teal" => rgb(0, 128, 128),
        _ => None,
    }
}

/// The `font` shorthand as far as the game writes it: `[italic] [bold | <weight>] <size>px <family>[, <family>...]`.
#[derive(Clone, Debug, PartialEq)]
pub struct FontSpec {
    /// px
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    /// in order of preference, lower case, unquoted; generic names (`sans-serif`, `monospace`) included
    pub families: Vec<String>,
}

impl Default for FontSpec {
    /// A new context's `10px sans-serif`.
    fn default() -> FontSpec {
        FontSpec { size: 10.0, bold: false, italic: false, families: vec!["sans-serif".into()] }
    }
}

/// `None` for a string a browser would reject (the canvas then keeps the font it had).
pub fn font(s: &str) -> Option<FontSpec> {
    let mut spec = FontSpec { size: 0.0, bold: false, italic: false, families: Vec::new() };
    let mut rest = s.trim();
    loop {
        let (word, tail) = match rest.find(char::is_whitespace) {
            Some(i) => (&rest[..i], rest[i..].trim_start()),
            None => (rest, ""),
        };
        let size = word.split('/').next().unwrap_or(word);
        if let Some(px) = size.strip_suffix("px").and_then(|n| n.parse::<f64>().ok()) {
            if !(px.is_finite() && px >= 0.0) || tail.is_empty() {
                return None;
            }
            spec.size = px;
            rest = tail;
            break;
        }
        match word.to_ascii_lowercase().as_str() {
            "bold" | "bolder" => spec.bold = true,
            "italic" | "oblique" => spec.italic = true,
            "normal" | "lighter" | "small-caps" => {}
            w => match w.parse::<f64>() {
                Ok(weight) => spec.bold = weight >= 600.0,
                Err(_) => return None, // not a style, a weight or a size
            },
        }
        if tail.is_empty() {
            return None; // no size
        }
        rest = tail;
    }
    for f in rest.split(',') {
        let f = f.trim().trim_matches(|c| c == '"' || c == '\'').trim().to_ascii_lowercase();
        if !f.is_empty() {
            spec.families.push(f);
        }
    }
    if spec.families.is_empty() { None } else { Some(spec) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(color("#fff"), Some([1.0, 1.0, 1.0, 1.0]));
        assert_eq!(color("#0c0d0e"), Some([12.0 / 255.0, 13.0 / 255.0, 14.0 / 255.0, 1.0]));
        assert_eq!(color("#00000080"), Some([0.0, 0.0, 0.0, 128.0 / 255.0]));
        assert_eq!(color("rgba(255,0,0,0.5)"), Some([1.0, 0.0, 0.0, 0.5]));
        assert_eq!(color("rgba(80,255,110,.8)"), Some([80.0 / 255.0, 1.0, 110.0 / 255.0, 0.8]));
        assert_eq!(color("rgb(0, 128, 255)"), Some([0.0, 128.0 / 255.0, 1.0, 1.0]));
        assert_eq!(color("red"), Some([1.0, 0.0, 0.0, 1.0]));
        assert_eq!(color("#12"), None);
        assert_eq!(color("nonsense"), None);
    }

    #[test]
    fn fonts() {
        let f = font("bold 14px Arial, \"Liberation Sans\", Helvetica, sans-serif").unwrap();
        assert_eq!((f.size, f.bold, f.italic), (14.0, true, false));
        assert_eq!(f.families, ["arial", "liberation sans", "helvetica", "sans-serif"]);
        let f = font("12px monospace").unwrap();
        assert_eq!((f.size, f.bold, f.families.as_slice()), (12.0, false, &["monospace".to_string()][..]));
        let f = font("italic 600 9.5px 'Consolas'").unwrap();
        assert_eq!((f.size, f.bold, f.italic), (9.5, true, true));
        assert_eq!(font("bold"), None);
        assert_eq!(font("bold "), None);
        assert_eq!(font("14px"), None);
        assert_eq!(font("big 14px Arial"), None);
    }
}
