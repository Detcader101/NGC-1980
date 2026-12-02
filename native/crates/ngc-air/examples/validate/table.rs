//! The validation table's row, tolerance and model choice (shared by the example and tests/fmaudit.rs).

/// How close the model must come. A chart read by eye from a scanned manual is good to a few per cent at best; a
/// limit or a printed example is sharper. Each row states its own.
#[derive(Clone, Copy, Debug)]
pub enum Tol {
    /// absolute, in the row's unit
    Abs(f64),
    /// relative to the published figure
    Rel(f64),
    /// the model must reach at least the published figure (a limit the aircraft is cleared to)
    AtLeast,
}
impl Tol {
    pub fn ok(self, publ: f64, model: f64) -> bool {
        match self {
            Tol::Abs(a) => (model - publ).abs() <= a,
            Tol::Rel(r) => (model - publ).abs() <= r * publ.abs(),
            Tol::AtLeast => model >= publ,
        }
    }
    pub fn show(self) -> String {
        match self {
            Tol::Abs(a) => format!("±{}", trim_num(a)),
            Tol::Rel(r) => format!("±{}%", trim_num(r * 100.0)),
            Tol::AtLeast => ">=".to_string(),
        }
    }
}
pub fn trim_num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

/// One validation row: the published figure and the model's (None: the model cannot fly or represent it).
#[derive(Clone, Debug)]
pub struct Row {
    pub id: &'static str,
    pub group: &'static str,
    pub cond: String,
    pub publ: f64,
    pub unit: &'static str,
    pub tol: Tol,
    pub src: &'static str,
    pub model: Option<f64>,
}
impl Row {
    pub fn new(
        id: &'static str,
        group: &'static str,
        cond: impl Into<String>,
        publ: f64,
        unit: &'static str,
        tol: Tol,
        src: &'static str,
        model: Option<f64>,
    ) -> Row {
        Row { id, group, cond: cond.into(), publ, unit, tol, src, model }
    }
    pub fn pass(&self) -> bool {
        self.model.is_some_and(|m| m.is_finite() && self.tol.ok(self.publ, m))
    }
}

/// Which model: the exact port, or the port with the native option the program should pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Port,
    Native,
}
