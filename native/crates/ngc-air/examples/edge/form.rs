//! The behaviour harness's form (heli-edge1; docs/ngc1980/QUALITY.md part 6): craft-independent. A case is data (a
//! start, a scripted input over time, how long, and the quantities read with their targets and sources); a craft
//! module turns (case, option, frame rate) into a [`Trace`]; the probes read the trace; [`table`] prints one row per
//! probe and option with the value at each frame rate, the target and whether it is met.
//!
//! To add a craft in this crate: a module beside `uh1h.rs` with its starts, its options, a `run(case, option, rate) ->
//! Trace` and its `cases()`, and one line in `main.rs`. Another crate (ngc-ground, ngc-naval, ngc-soldier) copies this
//! file into its own `examples/edge/` unchanged until the shared dev crate `native/tools/edge` exists (a workspace
//! member: requested in the findings), and prints its rows in the same format so the tables join.

/// The frame rates every case is flown at (the program's 60 and 144 Hz monitors, and 360 for the limit).
pub const RATES: [f64; 3] = [60.0, 144.0, 360.0];

/// A scripted input. Grammar: entries separated by spaces; `T:axis=V` sets `axis` to `V` from `T` s (a step);
/// `T:axis=V~D` ramps it from its value at `T` to `V` over `D` s. An axis no entry has reached yet is `None` (the
/// craft's runner then uses its trim or its closed loop). Same idea as the soldier's `NGC_SOLDIER_SCRIPT`, for axes.
#[derive(Clone, Debug, Default)]
pub struct Script {
    ev: Vec<(f64, String, f64, f64)>,
}
impl Script {
    pub fn parse(s: &str) -> Script {
        let mut ev = Vec::new();
        for tok in s.split_whitespace() {
            let (t, rest) = tok.split_once(':').unwrap_or_else(|| panic!("script entry {tok}: want T:axis=V"));
            let (axis, val) = rest.split_once('=').unwrap_or_else(|| panic!("script entry {tok}: want T:axis=V"));
            let (v, d) = match val.split_once('~') {
                Some((v, d)) => (v.parse().unwrap(), d.parse().unwrap()),
                None => (val.parse().unwrap(), 0.0),
            };
            ev.push((t.parse::<f64>().unwrap(), axis.to_string(), v, d));
        }
        ev.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        Script { ev }
    }
    /// The axis's value at `t` (`None` before its first entry). `before`: its value before the first entry (for a
    /// ramp that starts from the trim).
    pub fn get(&self, axis: &str, t: f64, before: f64) -> Option<f64> {
        let mut v: Option<f64> = None;
        for (te, a, val, d) in &self.ev {
            if a != axis {
                continue;
            }
            if t < *te {
                break;
            }
            let from = v.unwrap_or(before);
            v = Some(if *d > 0.0 && t < te + d { from + (val - from) * (t - te) / d } else { *val });
        }
        v
    }
    /// Whether any entry names `axis`.
    pub fn has(&self, axis: &str) -> bool {
        self.ev.iter().any(|e| e.1 == axis)
    }
}

/// What a run recorded: one sample a frame of named channels, the craft's events, and why it stopped early.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    pub names: Vec<&'static str>,
    pub t: Vec<f64>,
    pub v: Vec<Vec<f64>>,
    pub events: Vec<(f64, &'static str)>,
    pub end: Option<&'static str>,
}
impl Trace {
    pub fn new(names: &[&'static str]) -> Trace {
        Trace { names: names.to_vec(), ..Default::default() }
    }
    pub fn push(&mut self, t: f64, row: Vec<f64>) {
        self.t.push(t);
        self.v.push(row);
    }
    fn ch(&self, name: &str) -> usize {
        self.names.iter().position(|n| *n == name).unwrap_or_else(|| panic!("no channel {name}"))
    }
    fn series(&self, name: &str, t0: f64, t1: f64) -> Vec<(f64, f64)> {
        let c = self.ch(name);
        self.t
            .iter()
            .zip(&self.v)
            .filter(|(t, _)| **t >= t0 - 1e-9 && **t <= t1 + 1e-9)
            .map(|(t, r)| (*t, r[c]))
            .collect()
    }
    pub fn csv(&self) -> String {
        let mut s = format!("t,{}\n", self.names.join(","));
        for (t, r) in self.t.iter().zip(&self.v) {
            s += &format!("{t:.5},{}\n", r.iter().map(|x| format!("{x:.6}")).collect::<Vec<_>>().join(","));
        }
        for (t, e) in &self.events {
            s += &format!("# event {t:.4} {e}\n");
        }
        if let Some(e) = self.end {
            s += &format!("# end {e}\n");
        }
        s
    }
}

/// A quantity read off a trace (times in s from the case's start; channels by name).
#[derive(Clone, Copy, Debug)]
pub enum Probe {
    Mean(&'static str, f64, f64),
    MeanAbs(&'static str, f64, f64),
    MaxAbs(&'static str, f64, f64),
    Max(&'static str, f64, f64),
    Min(&'static str, f64, f64),
    /// the last sample at or before t
    At(&'static str, f64),
    /// mean(a) / mean(b) over [t0, t1]
    Ratio(&'static str, &'static str, f64, f64),
    /// the time from t0 after which |ch - final| stays within band to the end (final = the mean of the last second)
    Settle(&'static str, f64, f64),
    /// the time from t0 until ch - ch(t0) first reaches frac of its extreme over [t0, end]
    Rise(&'static str, f64, f64),
    /// overshoot: (extreme - final) / (final - start) of ch after t0, as a fraction (0 for none)
    Overshoot(&'static str, f64),
    /// the time of the craft's first event of this name (NaN: none)
    Event(&'static str),
    /// the first time from t0 at which ch >= value (NaN: never)
    FirstAbove(&'static str, f64, f64),
    /// the first time from t0 at which ch <= value (NaN: never)
    FirstBelow(&'static str, f64, f64),
    /// the value of the first channel at the first time the second reaches the threshold (NaN: never)
    AtFirstAbove(&'static str, &'static str, f64),
}
fn mean(s: &[(f64, f64)]) -> f64 {
    s.iter().map(|x| x.1).sum::<f64>() / s.len() as f64
}
impl Probe {
    pub fn read(&self, tr: &Trace) -> f64 {
        let end = tr.t.last().copied().unwrap_or(0.0);
        let nan = f64::NAN;
        match *self {
            Probe::Mean(c, a, b) => mean(&tr.series(c, a, b)),
            Probe::MeanAbs(c, a, b) => {
                tr.series(c, a, b).iter().map(|x| x.1.abs()).sum::<f64>() / tr.series(c, a, b).len() as f64
            }
            Probe::MaxAbs(c, a, b) => tr.series(c, a, b).iter().fold(0.0, |m, x| m.max(x.1.abs())),
            Probe::Max(c, a, b) => tr.series(c, a, b).iter().fold(f64::NEG_INFINITY, |m, x| m.max(x.1)),
            Probe::Min(c, a, b) => tr.series(c, a, b).iter().fold(f64::INFINITY, |m, x| m.min(x.1)),
            Probe::At(c, t) => tr.series(c, 0.0, t).last().map(|x| x.1).unwrap_or(nan),
            Probe::Ratio(a, b, t0, t1) => mean(&tr.series(a, t0, t1)) / mean(&tr.series(b, t0, t1)),
            Probe::Settle(c, band, t0) => {
                let s = tr.series(c, t0, end);
                let fin = mean(&tr.series(c, end - 1.0, end));
                let mut last_out = t0;
                for (t, x) in &s {
                    if (x - fin).abs() > band {
                        last_out = *t;
                    }
                }
                last_out - t0
            }
            Probe::Rise(c, frac, t0) => {
                let s = tr.series(c, t0, end);
                if s.is_empty() {
                    return nan;
                }
                let x0 = s[0].1;
                let ext = s.iter().fold(0.0f64, |m, x| if (x.1 - x0).abs() > m.abs() { x.1 - x0 } else { m });
                s.iter().find(|x| (x.1 - x0) * ext.signum() >= frac * ext.abs()).map(|x| x.0 - t0).unwrap_or(nan)
            }
            Probe::Overshoot(c, t0) => {
                let s = tr.series(c, t0, end);
                if s.is_empty() {
                    return nan;
                }
                let x0 = s[0].1;
                let fin = mean(&tr.series(c, end - 1.0, end));
                let d = fin - x0;
                let ext = s.iter().map(|x| (x.1 - x0) * d.signum()).fold(0.0, f64::max);
                if d.abs() < 1e-9 { 0.0 } else { (ext - d.abs()).max(0.0) / d.abs() }
            }
            Probe::Event(e) => tr.events.iter().find(|x| x.1 == e).map(|x| x.0).unwrap_or(nan),
            Probe::FirstAbove(c, v, t0) => {
                tr.series(c, t0, end).iter().find(|x| x.1 >= v).map(|x| x.0 - t0).unwrap_or(nan)
            }
            Probe::FirstBelow(c, v, t0) => {
                tr.series(c, t0, end).iter().find(|x| x.1 <= v).map(|x| x.0 - t0).unwrap_or(nan)
            }
            Probe::AtFirstAbove(c, cond, v) => {
                let a = tr.series(c, 0.0, end);
                let b = tr.series(cond, 0.0, end);
                b.iter().position(|x| x.1 >= v).map(|i| a[i].1).unwrap_or(nan)
            }
        }
    }
}

/// The target a value is judged against.
#[derive(Clone, Copy, Debug)]
pub enum Tk {
    /// value +- tolerance
    Within(f64, f64),
    /// value +- fraction of it
    WithinRel(f64, f64),
    AtMost(f64),
    AtLeast(f64),
    Range(f64, f64),
    /// no target: the model's own behaviour, printed for the record
    Info,
}
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub k: Tk,
    pub source: &'static str,
    /// true: a published source backs the target; false: the target is the game's own (a handling goal, a limit
    /// the model sets itself)
    pub published: bool,
}
impl Target {
    pub fn met(&self, x: f64) -> Option<bool> {
        Some(
            match self.k {
                Tk::Within(v, d) => (x - v).abs() <= d,
                Tk::WithinRel(v, f) => (x - v).abs() <= f * v.abs(),
                Tk::AtMost(v) => x <= v,
                Tk::AtLeast(v) => x >= v,
                Tk::Range(a, b) => x >= a && x <= b,
                Tk::Info => return None,
            } && x.is_finite(),
        )
    }
    pub fn show(&self, unit: &str) -> String {
        match self.k {
            Tk::Within(v, d) => format!("{} ± {} {unit}", num(v), num(d)),
            Tk::WithinRel(v, f) => format!("{} {unit} ± {}%", num(v), num(f * 100.0)),
            Tk::AtMost(v) => format!("≤ {} {unit}", num(v)),
            Tk::AtLeast(v) => format!("≥ {} {unit}", num(v)),
            Tk::Range(a, b) => format!("{}-{} {unit}", num(a), num(b)),
            Tk::Info => "(model)".into(),
        }
    }
}
pub fn num(v: f64) -> String {
    if !v.is_finite() {
        return "-".into();
    }
    let a = v.abs();
    if a >= 1000.0 {
        format!("{v:.0}")
    } else if a >= 100.0 {
        format!("{v:.1}")
    } else if a >= 10.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.3}")
    }
}

/// One quantity a case reads: label (the row id's suffix), what it is, unit, the probe, the target.
#[derive(Clone, Copy, Debug)]
pub struct Read {
    pub label: &'static str,
    pub what: &'static str,
    pub unit: &'static str,
    pub probe: Probe,
    pub target: Target,
}

/// A case: an id, what it does, the craft's start (`S`), the script, how long, which options fly it, what is read.
#[derive(Clone, Debug)]
pub struct Case<S> {
    pub id: &'static str,
    pub what: &'static str,
    pub start: S,
    pub script: &'static str,
    pub secs: f64,
    pub options: Vec<&'static str>,
    pub reads: Vec<Read>,
}

/// A row of the table: one read of one case under one option, at each rate.
#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub what: String,
    pub unit: &'static str,
    pub target: Target,
    pub option: &'static str,
    pub vals: Vec<f64>,
}
impl Row {
    /// "met" at every rate, "NOT", or which rates met; "" for Info rows.
    pub fn verdict(&self) -> String {
        let m: Vec<Option<bool>> = self.vals.iter().map(|v| self.target.met(*v)).collect();
        if m.iter().all(|x| x.is_none()) {
            return String::new();
        }
        if m.iter().all(|x| *x == Some(true)) {
            "met".into()
        } else if m.iter().all(|x| *x == Some(false)) {
            "NOT".into()
        } else {
            let at: Vec<String> =
                m.iter().zip(RATES).filter(|(x, _)| **x == Some(true)).map(|(_, r)| format!("{r:.0}")).collect();
            format!("at {} only", at.join("/"))
        }
    }
    /// Whether the value depends on the frame rate: spread over the rates > 2 % of the value and > 1 % of the target.
    pub fn rate_dep(&self) -> bool {
        let lo = self.vals.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = self.vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let scale = match self.target.k {
            Tk::Within(v, _) | Tk::WithinRel(v, _) | Tk::AtMost(v) | Tk::AtLeast(v) => v.abs(),
            Tk::Range(a, b) => (a.abs() + b.abs()) / 2.0,
            Tk::Info => 0.0,
        };
        hi.is_finite() && lo.is_finite() && hi - lo > 0.02 * lo.abs().max(hi.abs()) && hi - lo > 0.01 * scale
    }
}

/// Flies every case under each of its options at each rate and returns the rows.
pub fn fly<S, F>(
    cases: &[Case<S>],
    only: Option<&[String]>,
    mut run: F,
    mut keep: impl FnMut(&str, &str, f64, &Trace),
) -> Vec<Row>
where
    F: FnMut(&Case<S>, &str, f64) -> Trace,
{
    let mut rows = Vec::new();
    for c in cases {
        if let Some(o) = only
            && !o.iter().any(|x| c.id.starts_with(x.as_str()))
        {
            continue;
        }
        for &opt in &c.options {
            let traces: Vec<Trace> = RATES.iter().map(|&r| run(c, opt, r)).collect();
            for (tr, r) in traces.iter().zip(RATES) {
                keep(c.id, opt, r, tr);
            }
            for rd in &c.reads {
                rows.push(Row {
                    id: format!("{}.{}", c.id, rd.label),
                    what: format!("{}: {}", c.what, rd.what),
                    unit: rd.unit,
                    target: rd.target,
                    option: opt,
                    vals: traces.iter().map(|t| rd.probe.read(t)).collect(),
                });
            }
        }
    }
    rows
}

/// The table: plain text, or markdown with `md`. A value that depends on the frame rate is marked `~`.
pub fn table(title: &str, rows: &[Row], md: bool) -> String {
    let mut s = String::new();
    if md {
        s += &format!(
            "#### {title}\n\n| id | what | target | source | option | @60 | @144 | @360 | |\n|---|---|---|---|---|---|---|---|---|\n"
        );
    } else {
        s += &format!("== {title}\n");
    }
    // the options of one read together, in the order the reads first appear
    let mut order: Vec<&str> = Vec::new();
    for r in rows {
        if !order.contains(&r.id.as_str()) {
            order.push(&r.id);
        }
    }
    let mut sorted: Vec<&Row> = rows.iter().collect();
    sorted.sort_by_key(|r| order.iter().position(|x| *x == r.id).unwrap());
    let mut last = String::new();
    for r in sorted {
        let src = format!(
            "{}{}",
            r.target.source,
            if r.target.published || matches!(r.target.k, Tk::Info) { "" } else { " (goal)" }
        );
        let v: Vec<String> = r.vals.iter().map(|x| num(*x)).collect();
        let dep = if r.rate_dep() { " ~" } else { "" };
        let (id, what, tgt, src) = if r.id == last {
            (String::new(), String::new(), String::new(), String::new())
        } else {
            (r.id.clone(), r.what.clone(), r.target.show(r.unit), src)
        };
        if md {
            s += &format!(
                "| {id} | {what} | {tgt} | {src} | {} | {} | {} | {} | {}{dep} |\n",
                r.option,
                v[0],
                v[1],
                v[2],
                r.verdict()
            );
        } else {
            s += &format!(
                "{id:<22} {:<10} {:>9} {:>9} {:>9}  {:<10} {tgt:<20} {what} [{src}]\n",
                r.option,
                v[0],
                v[1],
                v[2],
                format!("{}{dep}", r.verdict())
            );
        }
        last = r.id.clone();
    }
    let met = rows.iter().filter(|r| r.verdict() == "met").count();
    let judged = rows.iter().filter(|r| !r.verdict().is_empty()).count();
    s += &format!("\n({} rows, {judged} with a target, {met} met at every rate)\n", rows.len());
    s
}
