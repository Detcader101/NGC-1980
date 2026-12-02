//! tools/sim/report.mjs: the numbers of a batch of CPU vs CPU wars (SIM MODE's warsim runner): win rates with 95 %
//! Wilson intervals, game length, how wars end, island control and materiel over time, units built / lost, research,
//! the fun metrics, the dominant-strategy check ([`aggregate`] -> a summary as JSON), the markdown report
//! ([`render_report`]) and the tech nodes no war researched ([`dead_branches`]).
//!
//! A run record is [`RunRecord`]: the JS's object, with its objects of counts as vectors in their insertion order (the
//! report lists them in that order). The summary is JSON in the JS's shape (`serde_json::Value`).

use ngc_core::jsmath::round;
use ngc_core::jsutil::{js_num_str, to_fixed};
use serde_json::{Value, json};

/// A sample of a war's timeline (`{ t, own, m1, m2, s1, s2 }`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    pub t: f64,
    /// islands owned: [neutral, TASK FORCE, RUNAWAY]
    pub own: [f64; 3],
    pub m1: f64,
    pub m2: f64,
    pub s1: f64,
    pub s2: f64,
}

/// `r.strike`: the AI Hornet strike wing's tally.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StrikeTally {
    pub sorties: f64,
    pub bombs: f64,
    pub lost: f64,
    /// kills: aa, building, ship
    pub kills: [f64; 3],
}

/// One war's record as the worker writes it (the fields the report reads; absent numbers as None).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunRecord {
    pub blue: String,
    pub red: String,
    pub tech: Option<String>,
    pub etech: Option<String>,
    pub time: f64,
    pub reason: Option<String>,
    /// 0: none (a draw), 1, 2
    pub winner: u8,
    pub decisive: bool,
    pub how: String,
    pub lead_changes: Option<f64>,
    pub comeback: bool,
    pub decisive_moments: Option<f64>,
    pub snowball: Option<f64>,
    pub dead_minutes: f64,
    pub minutes_total: f64,
    pub longest_lull: Option<f64>,
    pub samples: Vec<Sample>,
    /// `built[side]` / `lost[side]`: (type, count) in insertion order (index 0 unused)
    pub built: [Vec<(String, f64)>; 3],
    pub lost: [Vec<(String, f64)>; 3],
    /// `research[side]`: (node id, time s)
    pub research: [Vec<(String, f64)>; 3],
    /// `first`: shot, loss, capture (s)
    pub first: Option<[Option<f64>; 3]>,
    pub anomalies: Vec<String>,
    pub speed: Option<f64>,
    pub strike: Option<StrikeTally>,
    pub failed: bool,
    /// `r.sweep.value` (as the cell key shows it)
    pub sweep: Option<String>,
}

/// `meta`: the batch's set-up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub blues: Vec<String>,
    pub reds: Vec<String>,
    /// `base.tech`, `base.etech` (JSON as the report prints them; a null `tech` is the JS's undefined), `base.pilot`,
    /// `base.patch`
    pub tech: Value,
    pub etech: Option<Value>,
    pub pilot: String,
    pub patch: Vec<String>,
    pub tmax: f64,
    pub wall: f64,
    pub workers: f64,
    pub sim_sec: f64,
    /// `meta.sweep.key` (a sweep's cells carry its value)
    pub sweep: Option<String>,
}

/// A tech node as deadBranches reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub side: u8,
    pub tier: u8,
}

const CURVE_T: [f64; 7] = [5.0, 10.0, 15.0, 20.0, 30.0, 45.0, 60.0];

fn mean(a: &[f64]) -> f64 {
    if a.is_empty() {
        return 0.0;
    }
    let mut s = 0.0;
    for x in a {
        s += x;
    }
    s / a.len() as f64
}
fn median(a: &[f64]) -> f64 {
    if a.is_empty() {
        return 0.0;
    }
    let mut s = a.to_vec();
    // `[...a].sort((x, y) => x - y)`: a consistent comparator, V8's sort is stable there
    s.sort_by(|x, y| (x - y).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
    let m = s.len() >> 1;
    if s.len() % 2 == 1 { s[m] } else { (s[m - 1] + s[m]) / 2.0 }
}
fn r1(x: f64) -> f64 {
    round(x * 10.0) / 10.0
}
fn r2(x: f64) -> f64 {
    round(x * 100.0) / 100.0
}
fn pct(x: f64) -> String {
    format!("{}%", js_num_str(round(x * 100.0)))
}
fn n(x: f64) -> Value {
    json!(x)
}
/// A number as a JS template string prints it.
fn s(x: f64) -> String {
    js_num_str(x)
}

/// `wilson(k, n, z = 1.96)`: the Wilson score interval for k successes in n.
pub fn wilson(k: f64, nn: f64, z: f64) -> [f64; 2] {
    if nn == 0.0 {
        return [0.0, 1.0];
    }
    let p = k / nn;
    let d = 1.0 + z * z / nn;
    let c = (p + z * z / (2.0 * nn)) / d;
    let h = z * (p * (1.0 - p) / nn + z * z / (4.0 * nn * nn)).sqrt() / d;
    [ngc_core::jsmath::max(0.0, c - h), ngc_core::jsmath::min(1.0, c + h)]
}

/// `at(samples, tmin)`: the sample at or before t minutes (the last one if the war ended earlier).
fn at(samples: &[Sample], tmin: f64) -> Option<&Sample> {
    let mut best = samples.first();
    for x in samples {
        if x.t <= tmin * 60.0 {
            best = Some(x);
        } else {
            break;
        }
    }
    best
}
fn get(v: &[(String, f64)], k: &str) -> f64 {
    v.iter().find(|e| e.0 == k).map_or(0.0, |e| e.1)
}
fn ok_rec(r: &RunRecord) -> bool {
    !r.failed && r.reason.as_deref() != Some("error")
}

/// One cell of the matrix (`cell(rs)`), as JSON in the JS's shape, and its `how` in insertion order.
fn cell(rs: &[&RunRecord]) -> (Value, Vec<(String, f64)>) {
    let ok: Vec<&RunRecord> = rs.iter().copied().filter(|r| ok_rec(r)).collect();
    let nn = ok.len() as f64;
    let b = ok.iter().filter(|r| r.winner == 1).count() as f64;
    let e = ok.iter().filter(|r| r.winner == 2).count() as f64;
    let d = nn - b - e;
    let bd = ok.iter().filter(|r| r.winner == 1 && r.decisive).count() as f64;
    let ed = ok.iter().filter(|r| r.winner == 2 && r.decisive).count() as f64;
    let mut how: Vec<(String, f64)> = Vec::new();
    for r in &ok {
        let k = if r.decisive {
            r.how.clone()
        } else {
            format!(
                "timeout ({} ahead)",
                match r.winner {
                    1 => "TASK FORCE",
                    2 => "RUNAWAY",
                    _ => "even",
                }
            )
        };
        match how.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 += 1.0,
            None => how.push((k, 1.0)),
        }
    }
    let curves: Vec<Value> = CURVE_T
        .iter()
        .map(|&t| {
            // (`.filter(Boolean)` then `ok[i]`: the index is into the filtered list, as the JS does)
            let sv: Vec<&Sample> = ok.iter().filter_map(|r| at(&r.samples, t)).collect();
            let m = |f: &dyn Fn(&Sample) -> f64| mean(&sv.iter().map(|x| f(x)).collect::<Vec<_>>());
            let alive = sv.iter().enumerate().filter(|(i, _)| ok.get(*i).is_some_and(|r| r.time >= t * 60.0)).count();
            json!({ "t": t, "own1": r1(m(&|x| x.own[1])), "own2": r1(m(&|x| x.own[2])), "m1": round(m(&|x| x.m1)),
                "m2": round(m(&|x| x.m2)), "s1": r1(m(&|x| x.s1)), "s2": r1(m(&|x| x.s2)), "alive": alive })
        })
        .collect();
    let mut units = json!({ "1": {}, "2": {} });
    for side in [1usize, 2] {
        let mut types: Vec<String> = Vec::new();
        for r in &ok {
            for k in r.built[side].iter().map(|e| &e.0).chain(r.lost[side].iter().map(|e| &e.0)) {
                if !types.contains(k) {
                    types.push(k.clone());
                }
            }
        }
        for t in &types {
            let bm = mean(&ok.iter().map(|r| get(&r.built[side], t)).collect::<Vec<_>>());
            let lm = mean(&ok.iter().map(|r| get(&r.lost[side], t)).collect::<Vec<_>>());
            units[side.to_string()][t] = json!({ "built": r1(bm), "lost": r1(lm) });
        }
    }
    let fnk =
        |f: &dyn Fn(&RunRecord) -> Option<f64>| r2(mean(&ok.iter().map(|r| f(r).unwrap_or(0.0)).collect::<Vec<_>>()));
    let first = |k: usize| -> Value {
        let v: Vec<f64> = ok.iter().filter_map(|r| r.first.and_then(|f| f[k])).collect();
        if v.is_empty() { Value::Null } else { n(r1(mean(&v) / 60.0)) }
    };
    let mut atext: Vec<String> = Vec::new();
    for r in &ok {
        for a in &r.anomalies {
            let t = strip_anomaly(a);
            if !atext.contains(&t) {
                atext.push(t);
            }
        }
    }
    atext.truncate(6);
    let strike = match ok.first().and_then(|r| r.strike.as_ref()) {
        Some(_) => {
            let st = |f: &dyn Fn(&StrikeTally) -> f64| {
                r1(mean(&ok.iter().map(|r| r.strike.as_ref().map_or(f64::NAN, f)).collect::<Vec<_>>()))
            };
            json!({ "sorties": st(&|x| x.sorties), "bombs": st(&|x| x.bombs), "lost": st(&|x| x.lost),
                "kills": st(&|x| x.kills[0] + x.kills[1] + x.kills[2]) })
        }
        None => Value::Null,
    };
    let how_json: serde_json::Map<String, Value> = how.iter().map(|(k, v)| (k.clone(), n(*v))).collect();
    let v = json!({
        "n": nn, "failed": rs.len() as f64 - nn, "blue": b, "red": e, "draw": d, "blueDecisive": bd, "redDecisive": ed,
        "blueRate": if nn > 0.0 { (b + d * 0.5) / nn } else { 0.0 }, "blueCI": wilson(b, nn, 1.96), "redCI": wilson(e, nn, 1.96),
        "decisiveRate": if nn > 0.0 { (bd + ed) / nn } else { 0.0 },
        "lenMean": r1(mean(&ok.iter().map(|r| r.time / 60.0).collect::<Vec<_>>())),
        "lenMedian": r1(median(&ok.iter().map(|r| r.time / 60.0).collect::<Vec<_>>())), "how": how_json,
        "fun": {
            "leadChanges": fnk(&|r| r.lead_changes),
            "comebackRate": r2(mean(&ok.iter().map(|r| if r.comeback { 1.0 } else { 0.0 }).collect::<Vec<_>>())),
            "decisiveMoments": fnk(&|r| r.decisive_moments), "snowball": fnk(&|r| r.snowball),
            "deadShare": r2(mean(&ok.iter().map(|r| if r.minutes_total != 0.0 && !r.minutes_total.is_nan() { r.dead_minutes / r.minutes_total } else { 0.0 }).collect::<Vec<_>>())),
            "longestLull": fnk(&|r| r.longest_lull),
            "firstShot": first(0), "firstLoss": first(1), "firstCapture": first(2),
        },
        "curves": curves, "units": units, "anomalies": ok.iter().map(|r| r.anomalies.len()).sum::<usize>(), "anomalyText": atext,
        "speed": r2(mean(&ok.iter().map(|r| r.speed.unwrap_or(f64::NAN)).collect::<Vec<_>>())), "strike": strike,
    });
    (v, how)
}

/// `a.replace(/^t \d+: /, '').replace(/near -?\d+, -?\d+/, '').trim()`.
fn strip_anomaly(a: &str) -> String {
    let mut t = a.to_string();
    if let Some(rest) = t.strip_prefix("t ") {
        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 && rest[digits..].starts_with(": ") {
            t = rest[digits + 2..].to_string();
        }
    }
    // the first "near <int>, <int>"
    let bytes: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i + 5 <= bytes.len() {
        if bytes[i..].starts_with(&['n', 'e', 'a', 'r', ' ']) {
            let mut j = i + 5;
            let num = |j: &mut usize| -> bool {
                if *j < bytes.len() && bytes[*j] == '-' {
                    *j += 1;
                }
                let s0 = *j;
                while *j < bytes.len() && bytes[*j].is_ascii_digit() {
                    *j += 1;
                }
                *j > s0
            };
            if num(&mut j) && j + 2 <= bytes.len() && bytes[j] == ',' && bytes[j + 1] == ' ' {
                let mut k = j + 2;
                if num(&mut k) {
                    let out: String = bytes[..i].iter().chain(bytes[k..].iter()).collect();
                    return out.trim().to_string();
                }
            }
        }
        i += 1;
    }
    t.trim().to_string()
}

/// A research row: (node id, share, mean time in minutes, the side's win rate with it, without it).
pub type ResearchRow = (String, f64, f64, Option<f64>, Option<f64>);

/// The summary: the JSON in the JS's shape plus what the report needs in order (the cells' keys and `how`s).
#[derive(Clone, Debug)]
pub struct Summary {
    pub json: Value,
    pub cell_keys: Vec<String>,
    pub hows: Vec<Vec<(String, f64)>>,
    /// per side: (type, built, lost) in the overall cell's insertion order
    pub units: [Vec<(String, f64, f64)>; 3],
    /// per side: (node id, share, meanT, winWith, winWithout) in insertion order
    pub research: [Vec<ResearchRow>; 3],
    pub meta: Meta,
    /// `S.techNever` (set by the runner after deadBranches; None: not shown)
    pub tech_never: Option<Vec<(u8, String, String)>>,
}

/// `aggregate(recs, meta)`.
pub fn aggregate(recs: &[RunRecord], meta: &Meta) -> Summary {
    let ok: Vec<&RunRecord> = recs.iter().filter(|r| ok_rec(r)).collect();
    let key = |r: &RunRecord| match &r.sweep {
        Some(v) => format!("{}|{}|{v}", r.blue, r.red),
        None => format!("{}|{}", r.blue, r.red),
    };
    let mut groups: Vec<(String, Vec<&RunRecord>)> = Vec::new();
    for r in recs {
        let k = key(r);
        match groups.iter_mut().find(|g| g.0 == k) {
            Some(g) => g.1.push(r),
            None => groups.push((k, vec![r])),
        }
    }
    let mut cells = serde_json::Map::new();
    let mut hows = Vec::new();
    for (k, rs) in &groups {
        let (c, how) = cell(rs);
        cells.insert(k.clone(), c);
        hows.push(how);
    }
    // research: how often each node is done, when, and the side's win rate with and without it
    let mut research_json = json!({ "1": {}, "2": {} });
    let mut research: [Vec<ResearchRow>; 3] = Default::default();
    for side in [1usize, 2] {
        let mut ids: Vec<String> = Vec::new();
        for r in &ok {
            for x in &r.research[side] {
                if !ids.contains(&x.0) {
                    ids.push(x.0.clone());
                }
            }
        }
        let all: Vec<&RunRecord> = ok
            .iter()
            .copied()
            .filter(|r| r.tech.as_deref() != Some("all") || side == 2 && r.etech.as_deref() != Some("all"))
            .collect();
        for id in &ids {
            let has = |r: &RunRecord| r.research[side].iter().any(|x| &x.0 == id);
            let w: Vec<&RunRecord> = all.iter().copied().filter(|r| has(r)).collect();
            let wo: Vec<&RunRecord> = all.iter().copied().filter(|r| !has(r)).collect();
            let wr = |rs: &[&RunRecord]| {
                if rs.is_empty() {
                    None
                } else {
                    Some(rs.iter().filter(|r| r.winner as usize == side).count() as f64 / rs.len() as f64)
                }
            };
            let share = r2(w.len() as f64 / if all.is_empty() { 1.0 } else { all.len() as f64 });
            let mt = r1(mean(
                &w.iter().map(|r| r.research[side].iter().find(|x| &x.0 == id).unwrap().1 / 60.0).collect::<Vec<_>>(),
            ));
            let (ww, wwo) = (wr(&w).map(r2), wr(&wo).map(r2));
            research_json[side.to_string()][id] =
                json!({ "share": share, "meanT": mt, "winWith": ww, "winWithout": wwo, "n": w.len() });
            research[side].push((id.clone(), share, mt, ww, wwo));
        }
    }
    // unit contribution: mean built in the side's wins vs its losses
    let mut contrib = json!({ "1": {}, "2": {} });
    for side in [1usize, 2] {
        let wins: Vec<&RunRecord> = ok.iter().copied().filter(|r| r.winner as usize == side).collect();
        let losses: Vec<&RunRecord> =
            ok.iter().copied().filter(|r| r.winner != 0 && r.winner as usize != side).collect();
        let mut types: Vec<String> = Vec::new();
        for r in &ok {
            for e in &r.built[side] {
                if !types.contains(&e.0) {
                    types.push(e.0.clone());
                }
            }
        }
        for t in &types {
            let m = |rs: &[&RunRecord], f: &dyn Fn(&RunRecord) -> f64| {
                r1(mean(&rs.iter().map(|r| f(r)).collect::<Vec<_>>()))
            };
            contrib[side.to_string()][t] = json!({ "inWins": m(&wins, &|r| get(&r.built[side], t)),
                "inLosses": m(&losses, &|r| get(&r.built[side], t)), "lostPerWar": m(&ok, &|r| get(&r.lost[side], t)) });
        }
    }
    // dominance: over 70 % against every opponent it met
    let mut dominant = Vec::new();
    if meta.sweep.is_none() {
        let rate = |c: &Value| c["blueRate"].as_f64().unwrap();
        for b in &meta.blues {
            let cs: Vec<&Value> = meta.reds.iter().filter_map(|r| cells.get(&format!("{b}|{r}"))).collect();
            if cs.len() > 1 && cs.iter().all(|c| rate(c) > 0.7) {
                let worst = cs.iter().map(|c| rate(c)).fold(f64::INFINITY, ngc_core::jsmath::min);
                let sure = cs.iter().all(|c| c["blueCI"][0].as_f64().unwrap() > 0.5);
                dominant.push(json!({ "side": 1, "name": b, "worst": r2(worst), "sure": sure }));
            }
        }
        for r in &meta.reds {
            let cs: Vec<&Value> = meta.blues.iter().filter_map(|b| cells.get(&format!("{b}|{r}"))).collect();
            if cs.len() > 1 && cs.iter().all(|c| 1.0 - rate(c) > 0.7) {
                let worst = cs.iter().map(|c| 1.0 - rate(c)).fold(f64::INFINITY, ngc_core::jsmath::min);
                let sure = cs.iter().all(|c| c["redCI"][0].as_f64().unwrap() > 0.5);
                dominant.push(json!({ "side": 2, "name": r, "worst": r2(worst), "sure": sure }));
            }
        }
    }
    let all: Vec<&RunRecord> = recs.iter().collect();
    let (overall, _) = cell(&all);
    let mut units: [Vec<(String, f64, f64)>; 3] = Default::default();
    for side in [1usize, 2] {
        let mut types: Vec<String> = Vec::new();
        for r in all.iter().filter(|r| ok_rec(r)) {
            for k in r.built[side].iter().map(|e| &e.0).chain(r.lost[side].iter().map(|e| &e.0)) {
                if !types.contains(k) {
                    types.push(k.clone());
                }
            }
        }
        for t in types {
            let u = &overall["units"][side.to_string()][&t];
            units[side].push((t.clone(), u["built"].as_f64().unwrap(), u["lost"].as_f64().unwrap()));
        }
    }
    let json = json!({
        "meta": { "n": recs.len(), "failed": recs.len() - ok.len() },
        "cells": cells, "overall": overall, "research": research_json, "contrib": contrib, "dominant": dominant, "techNodes": null,
    });
    Summary {
        json,
        cell_keys: groups.into_iter().map(|g| g.0).collect(),
        hows,
        units,
        research,
        meta: meta.clone(),
        tech_never: None,
    }
}

/// `renderReport(S)`: the markdown report.
pub fn render_report(sm: &Summary) -> String {
    let m = &sm.meta;
    let jn = |p: &str| sm.json.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    let (nn, failed) = (jn("/meta/n"), jn("/meta/failed"));
    let mut l: Vec<String> = Vec::new();
    l.push("# SIM MODE report".into());
    l.push(String::new());
    l.push(format!(
        "{} wars{}, up to {} min each, tech {}{}, pilot {}{}. {} simulated minutes in {} min on {} workers ({} sim-min per real second).",
        s(nn),
        if failed != 0.0 { format!(" ({} failed)", s(failed)) } else { String::new() },
        s(round(m.tmax / 60.0)),
        if m.tech.is_null() { "undefined".to_string() } else { m.tech.to_string() },
        m.etech.as_ref().map_or(String::new(), |e| format!(" / {e}")),
        m.pilot,
        if m.patch.is_empty() { String::new() } else { format!(", patch {}", m.patch.join(",")) },
        s(round(m.sim_sec / 60.0)),
        to_fixed(m.wall / 60.0, 1),
        s(m.workers),
        to_fixed(m.sim_sec / 60.0 / m.wall, 2),
    ));
    l.push(String::new());
    let sw = m.sweep.as_ref();
    l.push("## Outcomes".into());
    l.push(String::new());
    l.push(format!(
        "| TASK FORCE | RUNAWAY |{} n | TF wins | RW wins | draws | TF win rate (95% CI) | decisive | length min (median) | how it ends (most often) |",
        sw.map_or(String::new(), |k| format!(" {k} |"))
    ));
    l.push(format!("|---|---|{}---|---|---|---|---|---|---|---|", if sw.is_some() { "---|" } else { "" }));
    let cells = &sm.json["cells"];
    for (ci, k) in sm.cell_keys.iter().enumerate() {
        let c = &cells[k];
        let parts: Vec<&str> = k.split('|').collect();
        let mut how = sm.hows[ci].clone();
        how.sort_by(|x, y| (y.1 - x.1).partial_cmp(&0.0).unwrap()); // (stable, as V8's)
        let top: Vec<String> = how.iter().take(2).map(|(h, c)| format!("{} {}", h.to_lowercase(), s(*c))).collect();
        let f = |p: &str| c[p].as_f64().unwrap();
        l.push(format!(
            "| {} | {} |{} {} | {} | {} | {} | {} ({}-{}) | {} | {} ({}) | {} |",
            parts[0],
            parts[1],
            if sw.is_some() { format!(" {} |", parts.get(2).copied().unwrap_or("undefined")) } else { String::new() },
            s(f("n")),
            s(f("blue")),
            s(f("red")),
            s(f("draw")),
            pct(f("blueRate")),
            pct(c["blueCI"][0].as_f64().unwrap()),
            pct(c["blueCI"][1].as_f64().unwrap()),
            pct(f("decisiveRate")),
            s(f("lenMean")),
            s(f("lenMedian")),
            top.join("; ")
        ));
    }
    if sw.is_none() && m.blues.len() > 1 && m.reds.len() > 1 {
        l.push(String::new());
        l.push("## Round robin: TASK FORCE win rate".into());
        l.push(String::new());
        l.push(format!("| | {} | mean |", m.reds.join(" | ")));
        l.push(format!("|---|{}|---|", m.reds.iter().map(|_| "---").collect::<Vec<_>>().join("|")));
        let rate = |b: &str, r: &str| cells.get(format!("{b}|{r}")).map(|c| c["blueRate"].as_f64().unwrap());
        for b in &m.blues {
            let row: Vec<Option<f64>> = m.reds.iter().map(|r| rate(b, r)).collect();
            let some: Vec<f64> = row.iter().flatten().copied().collect();
            l.push(format!(
                "| **{b}** | {} | {} |",
                row.iter().map(|c| c.map_or("-".into(), pct)).collect::<Vec<_>>().join(" | "),
                if some.is_empty() { "-".into() } else { pct(mean(&some)) }
            ));
        }
        l.push(format!(
            "| **mean (RUNAWAY's view: 1 - this)** | {} | |",
            m.reds
                .iter()
                .map(|r| pct(mean(&m.blues.iter().filter_map(|b| rate(b, r)).collect::<Vec<_>>())))
                .collect::<Vec<_>>()
                .join(" | ")
        ));
    }
    l.push(String::new());
    l.push("Timeout outcomes are points leaders, not decisive victories. Draws count as half a point in rates; the Wilson intervals describe outright wins. A small or incomplete matrix does not establish balance.".into());
    l.push(String::new());
    l.push("## Dominant strategies".into());
    l.push(String::new());
    let dom = sm.json["dominant"].as_array().unwrap();
    l.push(if dom.is_empty() {
        "- No dominance flagged in the tested matchups; at least two opponent doctrines are needed to flag a candidate."
            .into()
    } else {
        dom.iter()
            .map(|d| {
                format!(
                    "- **{} {}** scores over 70% against every tested opponent (worst {}){}",
                    if d["side"] == 1 { "TASK FORCE" } else { "RUNAWAY" },
                    d["name"].as_str().unwrap(),
                    pct(d["worst"].as_f64().unwrap()),
                    if d["sure"] == true { ", and the 95% win interval stays above 50% everywhere" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    l.push(String::new());
    l.push("## Fun metrics".into());
    l.push(String::new());
    l.push("| matchup | lead changes | comeback rate | decisive moments | snowball (0 = winner clear from the start) | dead minutes | longest lull min | first shot min | first loss min | first capture min |".into());
    l.push("|---|---|---|---|---|---|---|---|---|---|".into());
    let opt = |v: &Value| v.as_f64().map_or("-".into(), s);
    for k in &sm.cell_keys {
        let f = &cells[k]["fun"];
        let mut name = k.replace('|', " vs ");
        // `.replace(/ vs ([\d.]+)$/, ' @ $1')`
        if let Some(i) = name.rfind(" vs ") {
            let tail = &name[i + 4..];
            if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit() || c == '.') {
                name = format!("{} @ {tail}", &name[..i]);
            }
        }
        let g = |p: &str| f[p].as_f64().unwrap();
        l.push(format!(
            "| {name} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            s(g("leadChanges")),
            pct(g("comebackRate")),
            s(g("decisiveMoments")),
            s(g("snowball")),
            pct(g("deadShare")),
            s(g("longestLull")),
            opt(&f["firstShot"]),
            opt(&f["firstLoss"]),
            opt(&f["firstCapture"])
        ));
    }
    let o = &sm.json["overall"];
    l.push(String::new());
    l.push("## Island control and materiel over time (all wars)".into());
    l.push(String::new());
    l.push(
        "| min | TF islands | RW islands | TF materiel | RW materiel | TF strength | RW strength | wars still going |"
            .into(),
    );
    l.push("|---|---|---|---|---|---|---|---|".into());
    for c in o["curves"].as_array().unwrap() {
        let g = |p: &str| s(c[p].as_f64().unwrap());
        l.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            g("t"),
            g("own1"),
            g("own2"),
            g("m1"),
            g("m2"),
            g("s1"),
            g("s2"),
            g("alive")
        ));
    }
    for side in [1usize, 2] {
        l.push(String::new());
        l.push(format!(
            "## {} units: built / lost per war, and built in wins vs losses",
            if side == 1 { "TASK FORCE" } else { "RUNAWAY" }
        ));
        l.push(String::new());
        l.push("| type | built | lost | built when winning | built when losing |".into());
        l.push("|---|---|---|---|---|".into());
        let mut us = sm.units[side].clone();
        us.sort_by(|a, b| (b.1 - a.1).partial_cmp(&0.0).unwrap());
        for (t, b, lo) in us {
            let c = &sm.json["contrib"][side.to_string()][&t];
            l.push(format!("| {t} | {} | {} | {} | {} |", s(b), s(lo), opt(&c["inWins"]), opt(&c["inLosses"])));
        }
    }
    for side in [1usize, 2] {
        let mut rr = sm.research[side].clone();
        if rr.is_empty() {
            continue;
        }
        l.push(String::new());
        l.push(format!("## {} research", if side == 1 { "TASK FORCE" } else { "RUNAWAY" }));
        l.push(String::new());
        l.push("| node | researched in | mean time (min) | side won when researched | when not |".into());
        l.push("|---|---|---|---|---|".into());
        rr.sort_by(|a, b| (a.2 - b.2).partial_cmp(&0.0).unwrap());
        for (id, share, mt, ww, wwo) in rr {
            l.push(format!(
                "| {id} | {} | {} | {} | {} |",
                pct(share),
                s(mt),
                ww.map_or("-".into(), pct),
                wwo.map_or("-".into(), pct)
            ));
        }
    }
    if let Some(never) = &sm.tech_never {
        l.push(String::new());
        l.push("## Never researched (dead branches)".into());
        l.push(String::new());
        let t = never.iter().map(|(sd, id, nm)| format!("- side {sd}: {id} {nm}")).collect::<Vec<_>>().join("\n");
        l.push(if t.is_empty() { "- none".into() } else { t });
    }
    if !o["strike"].is_null() {
        let g = |p: &str| s(o["strike"][p].as_f64().unwrap());
        l.push(String::new());
        l.push("## The AI Hornet strike wing".into());
        l.push(String::new());
        l.push(format!(
            "{} sorties, {} bombs, {} targets destroyed, {} Hornets lost per war (mean).",
            g("sorties"),
            g("bombs"),
            g("kills"),
            g("lost")
        ));
    }
    let an = o["anomalies"].as_f64().unwrap();
    if an != 0.0 {
        l.push(String::new());
        l.push("## Anomalies (game bugs the sim tripped over)".into());
        l.push(String::new());
        l.push(format!("{} in {} wars:", s(an), s(nn)));
        for a in o["anomalyText"].as_array().unwrap() {
            l.push(format!("- {}", a.as_str().unwrap()));
        }
    }
    l.join("\n") + "\n"
}

/// `deadBranches(recs, base, TECH)`: tech nodes no war researched (only for a side that started with something left).
/// `base_tech` / `base_etech`: `base.tech`, `base.etech` (None: absent).
pub fn dead_branches(
    recs: &[RunRecord],
    base_tech: Option<&str>,
    base_etech: Option<&str>,
    tech: &[Node],
) -> Vec<(u8, String, String, u8)> {
    let ok: Vec<&RunRecord> = recs.iter().filter(|r| ok_rec(r)).collect();
    let mut never = Vec::new();
    for side in [1u8, 2] {
        let runs: Vec<&RunRecord> = ok
            .iter()
            .copied()
            .filter(|r| (if side == 1 { r.tech.as_deref() } else { r.etech.as_deref() }) != Some("all"))
            .collect();
        if runs.is_empty() {
            continue;
        }
        let start = if side == 1 { base_tech } else { base_etech.or(base_tech) };
        for nd in tech.iter().filter(|nd| nd.side == side || nd.side == 0) {
            if (start == Some("default") || start.is_none() || start == Some("")) && nd.tier == 0 {
                continue; // (owned from the start)
            }
            if !runs.iter().any(|r| r.research[side as usize].iter().any(|x| x.0 == nd.id)) {
                never.push((side, nd.id.clone(), nd.name.clone(), nd.tier));
            }
        }
    }
    never
}
