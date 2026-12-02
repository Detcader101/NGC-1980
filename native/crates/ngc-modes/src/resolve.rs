//! A definition's places made coordinates from the world: the chain from the islands, the hill from the terrain.
use crate::def::{ChainDef, HillRule, ModeDef, Place, Start, ZoneRule};
use crate::intake::IslandAt;

/// A zone resolved to a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub name: String,
    /// The island it stands on (its pad), if any.
    pub island: Option<usize>,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    /// Its holder at the start (0 neutral).
    pub holder: u8,
    pub rule: ZoneRule,
    /// Its place in the chain (0 the first the attacker takes).
    pub chain: Option<usize>,
}

/// Why a definition does not fit the world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolveError(pub String);
impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "mode does not fit the world: {}", self.0)
    }
}
impl std::error::Error for ResolveError {}

/// A side's headquarters: the island of kind `hq` the side owns (the first in the war's order).
pub fn hq(islands: &[IslandAt], side: u8) -> Option<&IslandAt> {
    islands.iter().find(|i| i.kind == "hq" && i.owner == side)
}

/// A cave island (the war's `hq` and `fortress`: the TASK FORCE never lands on one).
pub fn cave(i: &IslandAt) -> bool {
    i.kind == "hq" || i.kind == "fortress"
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
}

/// The chain's islands in order (the attacker's headquarters first, the defender's last): Dijkstra over the islands'
/// pads, legs of at most `max_leg`, a leg's cost its length squared; ties to the lower island index.
pub fn chain_path(islands: &[IslandAt], c: &ChainDef) -> Result<Vec<usize>, ResolveError> {
    let a = hq(islands, c.attacker).ok_or_else(|| ResolveError(format!("side {} has no headquarters", c.attacker)))?;
    let b =
        hq(islands, c.defender()).ok_or_else(|| ResolveError(format!("side {} has no headquarters", c.defender())))?;
    let n = islands.len();
    let (start, goal) = (
        islands.iter().position(|i| i.index == a.index).unwrap(),
        islands.iter().position(|i| i.index == b.index).unwrap(),
    );
    let mut cost = vec![f64::INFINITY; n];
    let mut prev = vec![usize::MAX; n];
    let mut done = vec![false; n];
    cost[start] = 0.0;
    loop {
        let mut u = usize::MAX;
        for k in 0..n {
            if !done[k] && cost[k].is_finite() && (u == usize::MAX || cost[k] < cost[u]) {
                u = k;
            }
        }
        if u == usize::MAX || u == goal {
            break;
        }
        done[u] = true;
        for v in 0..n {
            if done[v] || v == u {
                continue;
            }
            // (modes2) no cave in the middle of a chain that avoids them (the ends are the headquarters)
            if !c.caves && v != goal && cave(&islands[v]) {
                continue;
            }
            let d = dist(islands[u].pad, islands[v].pad);
            if d > c.max_leg {
                continue;
            }
            let nc = cost[u] + d * d;
            if nc < cost[v] {
                cost[v] = nc;
                prev[v] = u;
            }
        }
    }
    if !cost[goal].is_finite() {
        return Err(ResolveError(format!("no chain of legs within {} m between the headquarters", c.max_leg)));
    }
    let mut path = vec![goal];
    while *path.last().unwrap() != start {
        path.push(prev[*path.last().unwrap()]);
    }
    path.reverse();
    Ok(path)
}

/// The hill ([`HillRule`]) on `height(x, z)`: None when no point of the search qualifies.
pub fn hill(islands: &[IslandAt], h: &HillRule, height: &dyn Fn(f64, f64) -> f64) -> Option<[f64; 2]> {
    let a = hq(islands, 1)?.pad;
    let b = hq(islands, 2)?.pad;
    let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let n = (h.within / h.step).floor() as i64;
    let e = h.step / 2.0;
    let mut best: Option<([f64; 2], f64)> = None;
    for j in -n..=n {
        for i in -n..=n {
            let p = [m[0] + i as f64 * h.step, m[1] + j as f64 * h.step];
            if dist(p, m) > h.within {
                continue;
            }
            let y = height(p[0], p[1]);
            if y.is_nan() || y < h.min_h {
                continue;
            }
            let slope =
                [height(p[0] + e, p[1]), height(p[0] - e, p[1]), height(p[0], p[1] + e), height(p[0], p[1] - e)]
                    .iter()
                    .map(|q| (q - y).abs() / e)
                    .fold(0.0, f64::max);
            if !(slope <= h.max_slope) {
                continue;
            }
            let s = y - h.fair * (dist(p, a) - dist(p, b)).abs();
            if best.is_none_or(|(_, bs)| s > bs) {
                best = Some((p, s));
            }
        }
    }
    best.map(|b| b.0)
}

/// (modes2) The middle island ([`crate::def::Place::Middle`]): of the islands that are neither side's headquarters
/// (and not a cave unless `caves`), the one whose pad's distance to the farther headquarters' pad is least; the first
/// of equals in the war's order.
pub fn middle(islands: &[IslandAt], caves: bool) -> Option<&IslandAt> {
    let a = hq(islands, 1)?.pad;
    let b = hq(islands, 2)?.pad;
    let mut best: Option<(&IslandAt, f64)> = None;
    for i in islands {
        if i.kind == "hq" || (!caves && cave(i)) {
            continue;
        }
        let d = dist(i.pad, a).max(dist(i.pad, b));
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best.map(|b| b.0)
}

/// The NATO letters, the chain's default names.
pub const LETTERS: [&str; 10] =
    ["ALPHA", "BRAVO", "CHARLIE", "DELTA", "ECHO", "FOXTROT", "GOLF", "HOTEL", "INDIA", "JULIET"];

/// Every zone of a definition on this world (the named zones, then the chain's).
pub fn zones(
    def: &ModeDef,
    islands: &[IslandAt],
    height: &dyn Fn(f64, f64) -> f64,
) -> Result<Vec<Resolved>, ResolveError> {
    let mut out = Vec::new();
    for (k, z) in def.zones.iter().enumerate() {
        let (island, x, zz, name) = match &z.place {
            Place::Island(n) => {
                let i = islands.iter().find(|i| i.name == *n).ok_or_else(|| ResolveError(format!("no island {n}")))?;
                (Some(i.index), i.pad[0], i.pad[1], i.name.clone())
            }
            Place::Point { x, z } => (None, *x, *z, format!("POINT {}", LETTERS[k % LETTERS.len()])),
            Place::Hill(h) => {
                let p = hill(islands, h, height).ok_or_else(|| ResolveError("no hill fits the rule".into()))?;
                (None, p[0], p[1], "THE HILL".into())
            }
            Place::Middle { caves } => {
                let i = middle(islands, *caves).ok_or_else(|| ResolveError("no middle island".into()))?;
                (Some(i.index), i.pad[0], i.pad[1], i.name.clone())
            }
        };
        let holder = match z.start {
            Start::Neutral => 0,
            Start::Side(s) => s,
            Start::War => island.and_then(|n| islands.iter().find(|i| i.index == n)).map_or(0, |i| i.owner),
        };
        out.push(Resolved {
            name: if z.name.is_empty() { name } else { z.name.clone() },
            island,
            x,
            z: zz,
            r: z.radius,
            holder,
            rule: z.rule,
            chain: None,
        });
    }
    if let Some(c) = &def.chain {
        let mut path = chain_path(islands, c)?;
        if !c.hq_zone {
            path.pop(); // the defender's headquarters: his base, not a zone
        }
        if path.len() < 2 {
            return Err(ResolveError("a chain without a zone between the headquarters".into()));
        }
        for (k, &i) in path.iter().skip(1).enumerate() {
            let isl = &islands[i];
            let letter = c.names.get(k).map_or_else(|| LETTERS[k % LETTERS.len()].to_string(), String::clone);
            out.push(Resolved {
                name: format!("{letter} ({})", isl.name),
                island: Some(isl.index),
                x: isl.pad[0],
                z: isl.pad[1],
                r: c.radius,
                holder: c.defender(),
                rule: c.rule,
                chain: Some(k),
            });
        }
    }
    Ok(out)
}
