//! Golden traces: what the JS game computed, for the Rust port to reproduce.
//!
//! Files live in `native/golden/<domain>/<module>.<set>.json` (`.json.gz` above 1 MB) and are written by the exporters
//! in `tools/golden/` (see `tools/golden/lib.mjs` for the shape). A test loads one, runs the ported code on each
//! case's input and compares with [`compare`]:
//!
//! ```ignore
//! let g = Golden::load("world/noise.json");
//! let c = g.case("noise");
//! let got: Vec<f64> = pairs(&c["input"]["xz"]).iter().map(|p| noise(p[0], p[1])).collect();
//! compare("noise", &got, &f64s(&c["output"]["v"]), Tol::DEFAULT).assert_ok();
//! ```
//!
//! The standard: [`Tol::DEFAULT`] (1e-9 relative, 1e-12 absolute floor). Stepped simulations are compared one step
//! from each recorded state, never as a free run, so drift can neither hide nor fake a difference. A `null` in a
//! golden number array is a NaN the JS really produces: the port has to produce NaN there too.

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::PathBuf;

pub use serde_json::Value;
use sha2::Digest as _;

/// The schema number this reader understands (`tools/golden/lib.mjs` SCHEMA).
pub const SCHEMA: u64 = 1;

/// `native/golden`, located from this crate's manifest (native/crates/ngc-golden).
pub fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("golden")
}

/// One golden file.
pub struct Golden {
    pub file: String,
    pub doc: Value,
}

impl Golden {
    /// Load `rel` (for example `"world/terrain.zone.json"`); the gzipped form is found by itself.
    /// Panics with a pointer to the exporter when the file is missing: a test without its golden must not pass.
    pub fn load(rel: &str) -> Golden {
        let plain = golden_dir().join(rel);
        let gz = golden_dir().join(format!("{rel}.gz"));
        let text = if plain.exists() {
            std::fs::read_to_string(&plain).unwrap_or_else(|e| panic!("golden {rel}: {e}"))
        } else if gz.exists() {
            let bytes = std::fs::read(&gz).unwrap_or_else(|e| panic!("golden {rel}.gz: {e}"));
            let mut s = String::new();
            flate2::read::GzDecoder::new(&bytes[..])
                .read_to_string(&mut s)
                .unwrap_or_else(|e| panic!("golden {rel}.gz: {e}"));
            s
        } else {
            panic!(
                "golden {rel} not found under {}: run `node tools/golden/all.mjs` from the repository root",
                golden_dir().display()
            );
        };
        let doc: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("golden {rel}: {e}"));
        assert_eq!(
            doc["schema"].as_u64(),
            Some(SCHEMA),
            "golden {rel}: schema {} is not the {SCHEMA} this reader knows",
            doc["schema"]
        );
        assert!(doc["cases"].is_array(), "golden {rel}: no cases");
        Golden { file: rel.to_string(), doc }
    }

    /// The case called `name`. Panics when there is none.
    pub fn case(&self, name: &str) -> &Value {
        self.cases().find(|c| c["name"] == name).unwrap_or_else(|| panic!("golden {}: no case {name:?}", self.file))
    }

    pub fn cases(&self) -> impl Iterator<Item = &Value> {
        self.doc["cases"].as_array().expect("cases").iter()
    }

    /// The commit of game/js these values came from.
    pub fn js_commit(&self) -> &str {
        self.doc["js_commit"].as_str().unwrap_or("")
    }
}

/// A JSON number, or NaN for the `null` an exporter writes with `nanAsNull`. Panics on anything else.
pub fn f64_of(v: &Value) -> f64 {
    match v {
        Value::Null => f64::NAN,
        Value::Number(n) => n.as_f64().expect("number"),
        Value::Bool(b) => f64::from(u8::from(*b)),
        other => panic!("expected a number, found {other}"),
    }
}

/// An array of numbers (`null` = NaN).
pub fn f64s(v: &Value) -> Vec<f64> {
    v.as_array().unwrap_or_else(|| panic!("expected an array, found {v}")).iter().map(f64_of).collect()
}

/// An array of `[x, z]` pairs.
pub fn pairs(v: &Value) -> Vec<[f64; 2]> {
    v.as_array()
        .unwrap_or_else(|| panic!("expected an array of pairs, found {v}"))
        .iter()
        .map(|p| {
            let a = f64s(p);
            assert_eq!(a.len(), 2, "expected a pair");
            [a[0], a[1]]
        })
        .collect()
}

/// An array of `[x, y, z]` triples.
pub fn triples(v: &Value) -> Vec<[f64; 3]> {
    v.as_array()
        .unwrap_or_else(|| panic!("expected an array of triples, found {v}"))
        .iter()
        .map(|p| {
            let a = f64s(p);
            assert_eq!(a.len(), 3, "expected a triple");
            [a[0], a[1], a[2]]
        })
        .collect()
}

/// Lower-case hex SHA-256, as `tools/golden/lib.mjs` `sha256` prints it.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(64);
    for b in sha2::Sha256::digest(bytes) {
        write!(s, "{b:02x}").unwrap();
    }
    s
}

/// The little-endian bytes of an `f32` slice (a JS `Float32Array`'s buffer).
pub fn f32_le_bytes(a: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len() * 4);
    for v in a {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// A comparison tolerance: `|got - want| <= max(abs, rel * max(|got|, |want|))`.
#[derive(Clone, Copy, Debug)]
pub struct Tol {
    pub rel: f64,
    pub abs: f64,
}

impl Tol {
    /// The port's parity standard.
    pub const DEFAULT: Tol = Tol { rel: 1e-9, abs: 1e-12 };
    /// Identical: the same bits, or both NaN, or both zero (JSON cannot carry the sign of a zero, so a golden never has -0).
    pub const EXACT: Tol = Tol { rel: 0.0, abs: 0.0 };
    /// Values that were stored in a `Float32Array` on the JS side and compared after a different rounding path.
    pub const F32: Tol = Tol { rel: 1e-6, abs: 1e-6 };

    pub fn ok(&self, got: f64, want: f64) -> bool {
        if same(got, want) {
            return true;
        }
        if self.rel == 0.0 && self.abs == 0.0 {
            return false;
        }
        if got.is_nan() || want.is_nan() {
            return false;
        }
        let d = (got - want).abs();
        d <= self.abs.max(self.rel * got.abs().max(want.abs()))
    }
}

/// Identical for a golden's purposes: the same bits, both NaN, or both zero.
#[inline]
pub fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()) || (a == 0.0 && b == 0.0)
}

/// What a comparison found.
#[derive(Clone, Debug)]
pub struct Stats {
    pub label: String,
    pub n: usize,
    /// How many values are identical ([`same`]).
    pub exact: usize,
    /// How many are outside the tolerance.
    pub bad: usize,
    /// The largest relative error among finite pairs, and where.
    pub worst_rel: f64,
    pub worst_at: usize,
    pub worst_got: f64,
    pub worst_want: f64,
    pub tol: Tol,
}

impl Stats {
    pub fn summary(&self) -> String {
        format!(
            "{}: {} values, {} bit-identical ({:.3} %), {} outside rel {:e} / abs {:e}; worst rel err {:.3e} at [{}] (got {:?}, want {:?})",
            self.label,
            self.n,
            self.exact,
            if self.n == 0 { 100.0 } else { 100.0 * self.exact as f64 / self.n as f64 },
            self.bad,
            self.tol.rel,
            self.tol.abs,
            self.worst_rel,
            self.worst_at,
            self.worst_got,
            self.worst_want
        )
    }

    /// Print the summary (shown with `cargo test -- --nocapture`) and panic if anything is outside the tolerance.
    pub fn assert_ok(&self) {
        println!("{}", self.summary());
        assert!(self.bad == 0, "{}", self.summary());
    }

    pub fn all_exact(&self) -> bool {
        self.exact == self.n
    }
}

/// Compare what the port computed with what the JS computed.
pub fn compare(label: &str, got: &[f64], want: &[f64], tol: Tol) -> Stats {
    assert_eq!(got.len(), want.len(), "{label}: {} values computed, {} in the golden", got.len(), want.len());
    let mut st = Stats {
        label: label.to_string(),
        n: got.len(),
        exact: 0,
        bad: 0,
        worst_rel: 0.0,
        worst_at: 0,
        worst_got: 0.0,
        worst_want: 0.0,
        tol,
    };
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        if same(g, w) {
            st.exact += 1;
            continue;
        }
        let rel = if g.is_nan() || w.is_nan() {
            f64::INFINITY
        } else {
            let m = g.abs().max(w.abs());
            if m == 0.0 { 0.0 } else { (g - w).abs() / m }
        };
        let bad = !tol.ok(g, w);
        // report the worst offender; a value outside the tolerance outranks any that is inside
        if (bad && st.bad == 0) || (rel > st.worst_rel && (bad || st.bad == 0)) {
            st.worst_rel = rel;
            st.worst_at = i;
            st.worst_got = g;
            st.worst_want = w;
        }
        if bad {
            st.bad += 1;
        }
    }
    st
}

/// A running comparison for replay tests whose records mix numbers with ids, kinds and flags: how many values, how
/// many bit-identical, how many outside the tolerance, the worst, and the first mismatches with where they are.
/// [`compare`] is the simpler tool for two flat arrays.
pub struct Acc {
    pub label: String,
    pub tol: Tol,
    pub n: usize,
    pub exact: usize,
    pub bad: usize,
    pub worst: f64,
    pub worst_at: String,
    pub mismatch: Vec<String>,
}

impl Acc {
    pub fn new(label: &str, tol: Tol) -> Acc {
        Acc {
            label: label.into(),
            tol,
            n: 0,
            exact: 0,
            bad: 0,
            worst: 0.0,
            worst_at: String::new(),
            mismatch: Vec::new(),
        }
    }
    pub fn num(&mut self, got: f64, want: f64, at: impl Fn() -> String) {
        self.n += 1;
        if same(got, want) {
            self.exact += 1;
            return;
        }
        if !self.tol.ok(got, want) {
            self.bad += 1;
            if self.mismatch.len() < 12 {
                self.mismatch.push(format!("{}: got {got:?} want {want:?}", at()));
            }
        }
        let rel = (got - want).abs() / got.abs().max(want.abs()).max(1e-300);
        if rel > self.worst || rel.is_nan() {
            self.worst = rel;
            self.worst_at = at();
        }
    }
    pub fn val(&mut self, got: f64, want: &Value, at: impl Fn() -> String) {
        let w = if want.is_null() {
            f64::NAN
        } else {
            want.as_f64().unwrap_or_else(|| panic!("{} not a number: {want}", at()))
        };
        self.num(got, w, at);
    }
    pub fn eq<T: PartialEq + std::fmt::Debug>(&mut self, got: T, want: T, at: impl Fn() -> String) {
        self.n += 1;
        if got == want {
            self.exact += 1;
        } else {
            self.bad += 1;
            if self.mismatch.len() < 12 {
                self.mismatch.push(format!("{}: got {got:?} want {want:?}", at()));
            }
        }
    }
    /// Two JSON trees, value by value: numbers at the tolerance (a `null` in the golden is a NaN or an infinity the
    /// JSON could not carry), strings, booleans and shapes exactly. `at` names the root for the mismatch lines.
    pub fn json(&mut self, got: &Value, want: &Value, at: &str) {
        match (got, want) {
            (Value::Array(g), Value::Array(w)) => {
                self.eq(g.len(), w.len(), || format!("{at}.length"));
                for (i, (g, w)) in g.iter().zip(w).enumerate() {
                    self.json(g, w, &format!("{at}[{i}]"));
                }
            }
            (Value::Object(g), Value::Object(w)) => {
                let (gk, wk): (Vec<&String>, Vec<&String>) = (g.keys().collect(), w.keys().collect());
                self.eq(gk, wk, || format!("{at} keys"));
                for (k, w) in w {
                    if let Some(g) = g.get(k) {
                        self.json(g, w, &format!("{at}.{k}"));
                    }
                }
            }
            (Value::Number(g), _) if want.is_number() || want.is_null() => {
                self.val(g.as_f64().unwrap_or(f64::NAN), want, || at.to_string());
            }
            (Value::Null, Value::Number(w)) => self.num(f64::NAN, w.as_f64().unwrap_or(f64::NAN), || at.to_string()),
            _ => self.eq(got, want, || at.to_string()),
        }
    }
    pub fn report(&self) -> bool {
        println!(
            "{}: {} values, {} bit-identical ({:.3} %), {} outside rel {:e}; worst rel err {:.3e} at {}",
            self.label,
            self.n,
            self.exact,
            if self.n == 0 { 100.0 } else { 100.0 * self.exact as f64 / self.n as f64 },
            self.bad,
            self.tol.rel,
            self.worst,
            self.worst_at
        );
        for m in &self.mismatch {
            println!("    {m}");
        }
        self.bad == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tolerance() {
        assert!(Tol::DEFAULT.ok(1.0, 1.0 + 1e-10));
        assert!(!Tol::DEFAULT.ok(1.0, 1.0 + 1e-8));
        assert!(Tol::DEFAULT.ok(0.0, 1e-13));
        assert!(Tol::DEFAULT.ok(f64::NAN, f64::NAN));
        assert!(!Tol::DEFAULT.ok(f64::NAN, 0.0));
        assert!(Tol::EXACT.ok(0.0, -0.0));
        assert!(!Tol::EXACT.ok(1.0, 1.0 + f64::EPSILON));
        let st = compare("t", &[1.0, 2.0, f64::NAN], &[1.0, 2.0 + 1e-6, f64::NAN], Tol::DEFAULT);
        assert_eq!((st.n, st.exact, st.bad, st.worst_at), (3, 2, 1, 1));
    }

    #[test]
    fn readers() {
        let v: Value = serde_json::from_str("[[1,2],[3,null]]").unwrap();
        let p = pairs(&v);
        assert_eq!(p[0], [1.0, 2.0]);
        assert!(p[1][1].is_nan());
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(f32_le_bytes(&[1.0]), vec![0, 0, 0x80, 0x3f]);
    }
}
