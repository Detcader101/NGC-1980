//! game/js/units/armor/testground.js: the armour test ground (a pure environment in trackfm's interface): the road, the
//! obstacle lanes (steps, trenches, the 60 % ramp, the 30 % ridge), soft ground, the ford and the lake, the bump
//! course, the firing range's targets and the trees. `gridLines` (the render grid's edges) is the renderer's.

use super::trackfm::{Obstacle, TrackEnv, clamp, soil, soil_of_name};
use ngc_core::jsmath;

const G0: f64 = 0.5;
fn inside(x: f64, z: f64, x0: f64, x1: f64, z0: f64, z1: f64) -> bool {
    x >= x0 && x <= x1 && z >= z0 && z <= z1
}
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

const ROAD: [f64; 4] = [-6.0, 6.0, -2200.0, 200.0];
const MUD: [f64; 4] = [-60.0, -30.0, -40.0, 0.0];
const BOG: [f64; 4] = [-60.0, -30.0, -80.0, -50.0];
const SAND: [f64; 4] = [-60.0, -30.0, 10.0, 50.0];
const FORD: [f64; 4] = [-100.0, -80.0, -60.0, 60.0];
const LAKE: [f64; 4] = [-150.0, -100.0, -60.0, 60.0];
const BANK: f64 = 0.25;
const BUMPS: [f64; 4] = [130.0, 230.0, -120.0, 120.0];

/// A firing-range target (`TARGETS`).
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: String,
    pub panel: bool,
    pub x: f64,
    pub z: f64,
    pub w: f64,
    pub h: f64,
    pub l: f64,
    pub range: f64,
}

/// `TARGETS`: a panel and a hulk at 500 / 1000 / 1500 / 2000 m.
pub fn targets() -> Vec<Target> {
    let mut v = Vec::new();
    for (i, r) in [500.0, 1000.0, 1500.0, 2000.0].iter().enumerate() {
        let i = i as f64;
        v.push(Target {
            id: format!("panel{r}"),
            panel: true,
            x: -8.0 + i * 5.0,
            z: 40.0 - r,
            w: 3.4,
            h: 2.4,
            l: f64::NAN,
            range: *r,
        });
        v.push(Target {
            id: format!("hulk{r}"),
            panel: false,
            x: 12.0 + i * 4.0,
            z: 40.0 - r - 6.0,
            w: 3.6,
            h: 2.3,
            l: 6.8,
            range: *r,
        });
    }
    v
}

/// `TREES` (cylinders, breakable).
pub fn trees() -> Vec<Obstacle> {
    (0..60)
        .map(|i| {
            let fi = i as f64;
            let z = 120.0 - fi * 7.3;
            let x = -175.0 + jsmath::sin(fi * 2.7) * 10.0;
            Obstacle {
                cyl: true,
                x,
                z,
                r: 0.25,
                hx: 0.0,
                hz: 0.0,
                yaw: 0.0,
                top: G0 + 9.0,
                id: format!("tree{i}"),
                break_n: Some(4.5e5),
            }
        })
        .collect()
}

/// `height(x, z)`.
pub fn height(x: f64, z: f64) -> f64 {
    let mut h = G0;
    if !inside(x, z, -8.0, 120.0, -80.0, 60.0)
        && !inside(x, z, -160.0, -20.0, -90.0, 70.0)
        && !inside(x, z, -60.0, 60.0, -2200.0, 60.0)
    {
        h += 0.6 * jsmath::sin(x * 0.021) * jsmath::sin(z * 0.017) + 0.25 * jsmath::sin(x * 0.07 + z * 0.05);
    }
    if x >= 20.0 && x <= 32.0 && z < -40.0 && z > -40.0 - 30.0 {
        h = G0 + 0.91;
    }
    if x >= 88.0 && x <= 100.0 && z < -40.0 && z > -40.0 - 30.0 {
        h = G0 + 1.2;
    }
    if x >= 36.0 && x <= 48.0 && z > -42.6 && z < -40.0 {
        h = G0 - 2.0;
    }
    if x >= 104.0 && x <= 116.0 && z > -43.4 && z < -40.0 {
        h = G0 - 2.0;
    }
    {
        let (z0, rise, grade, len) = (-40.0, 4.0, 0.6, 8.0);
        if x >= 52.0 && x <= 64.0 && z < z0 {
            let d = z0 - z;
            let up = rise / grade;
            h = G0
                + (if d < up {
                    d * grade
                } else if d < up + len {
                    rise
                } else if d < 2.0 * up + len {
                    rise - (d - up - len) * grade
                } else {
                    0.0
                });
        }
    }
    {
        let (x0, x1, z0, z1, grade) = (68.0, 84.0, -70.0, -10.0, 0.3);
        if x >= x0 && x <= x1 && z >= z0 && z <= z1 {
            h = G0 + ((x1 - x0) / 2.0 - (x - (x0 + x1) / 2.0).abs()) * grade;
        }
    }
    let (fd, lk, bk) = (FORD, LAKE, BANK);
    if z > fd[2] && z < fd[3] && x < fd[1] + (G0 + 1.2) / bk && x > lk[0] - (G0 + 4.0) / bk {
        let mut t = if x > fd[1] {
            jsmath::min(G0, -1.2 + (x - fd[1]) * bk)
        } else if x > fd[0] {
            -1.2
        } else if x > lk[0] {
            jsmath::max(-4.0, -1.2 - (fd[0] - x) * bk * 2.0)
        } else {
            jsmath::min(G0, -4.0 + (lk[0] - x) * bk)
        };
        let ez = jsmath::min(z - fd[2], fd[3] - z);
        t = jsmath::max(t, G0 - ez * bk);
        h = jsmath::min(h, t);
    }
    let bu = BUMPS;
    if inside(x, z, bu[0], bu[1], bu[2], bu[3]) {
        let m = jsmath::min(jsmath::min(jsmath::min(x - bu[0], bu[1] - x), z - bu[2]), bu[3] - z);
        let e = smooth(clamp(m / 10.0, 0.0, 1.0));
        h += e
            * (0.24 * jsmath::sin(z * 0.45 + 0.7 * jsmath::sin(x * 0.11))
                + 0.1 * jsmath::sin(z * 1.05 + x * 0.31)
                + 0.08 * jsmath::sin(x * 0.83 - z * 0.2));
    }
    h
}

/// `surface(x, z)` as a soil index.
pub fn surface(x: f64, z: f64) -> usize {
    if inside(x, z, ROAD[0], ROAD[1], ROAD[2], ROAD[3]) {
        return soil::PAVED;
    }
    if x >= 52.0 && x <= 64.0 && z < -40.0 + 4.0 && z > -40.0 - 30.0 {
        return soil::PAVED;
    }
    if inside(x, z, MUD[0], MUD[1], MUD[2], MUD[3]) {
        return soil::MUD;
    }
    if inside(x, z, BOG[0], BOG[1], BOG[2], BOG[3]) {
        return soil::BOG;
    }
    if inside(x, z, SAND[0], SAND[1], SAND[2], SAND[3]) {
        return soil::SAND;
    }
    if x < FORD[1] + 8.0 && x > LAKE[0] - 20.0 && z > FORD[2] - 6.0 && z < FORD[3] + 6.0 {
        return soil::SAND;
    }
    if inside(x, z, -60.0, 60.0, -2200.0, 60.0) {
        return soil::DIRT;
    }
    soil_of_name("grass")
}

/// `water(x, z)`.
pub fn water(x: f64, z: f64) -> f64 {
    if x < FORD[1] + 10.0 && x > LAKE[0] - 20.0 && z > FORD[2] - 2.0 && z < FORD[3] + 2.0 {
        0.0
    } else {
        f64::NEG_INFINITY
    }
}

/// `rayTarget(t, o, d)`.
pub fn ray_target(t: &Target, o: &[f64; 3], d: &[f64; 3]) -> Option<f64> {
    let hx = t.w / 2.0;
    let hz = if t.panel { 0.05 } else { t.l / 2.0 };
    let (y0, y1) = (G0, G0 + t.h);
    let (mut t0, mut t1) = (0.0, 1e9);
    for (oc, dc, lo, hi) in [(o[0], d[0], t.x - hx, t.x + hx), (o[1], d[1], y0, y1), (o[2], d[2], t.z - hz, t.z + hz)] {
        if dc.abs() < 1e-9 {
            if oc < lo || oc > hi {
                return None;
            }
            continue;
        }
        let mut a = (lo - oc) / dc;
        let mut b = (hi - oc) / dc;
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        t0 = jsmath::max(t0, a);
        t1 = jsmath::min(t1, b);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// The test ground as an env (`ENV`), with its target list, trees and hulks.
pub struct TestGround {
    pub targets: Vec<Target>,
    pub trees: Vec<Obstacle>,
    pub hulks: Vec<Obstacle>,
}
impl Default for TestGround {
    fn default() -> Self {
        Self::new()
    }
}
impl TestGround {
    pub fn new() -> TestGround {
        let targets = targets();
        let hulks = targets
            .iter()
            .filter(|t| !t.panel)
            .map(|t| Obstacle {
                cyl: false,
                x: t.x,
                z: t.z,
                r: 0.0,
                hx: t.w / 2.0,
                hz: t.l / 2.0,
                yaw: 0.0,
                top: G0 + t.h,
                id: t.id.clone(),
                break_n: None,
            })
            .collect();
        TestGround { targets, trees: trees(), hulks }
    }
    /// `raycast(o, d, max, skipId)`.
    pub fn raycast_skip(&self, o: &[f64; 3], d: &[f64; 3], max: f64, skip_id: Option<&str>) -> Option<f64> {
        let mut best: Option<f64> = None;
        for t in &self.targets {
            if Some(t.id.as_str()) == skip_id {
                continue;
            }
            if let Some(hit) = ray_target(t, o, d) {
                if hit < max && best.is_none_or(|b| hit < b) {
                    best = Some(hit);
                }
            }
        }
        let (mut prev, mut step) = (0.0, 2.0);
        let mut s = 2.0;
        while s < jsmath::min(max, best.unwrap_or(max)) {
            let (x, y, z) = (o[0] + d[0] * s, o[1] + d[1] * s, o[2] + d[2] * s);
            if y < height(x, z) {
                let (mut a, mut b) = (prev, s);
                for _ in 0..10 {
                    let m = (a + b) / 2.0;
                    if o[1] + d[1] * m < height(o[0] + d[0] * m, o[2] + d[2] * m) {
                        b = m;
                    } else {
                        a = m;
                    }
                }
                best = Some(b);
                break;
            }
            prev = s;
            step = jsmath::min(10.0, 2.0 + s * 0.01);
            s += step;
        }
        let _ = step;
        best
    }
}
impl TrackEnv for TestGround {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        height(x, z)
    }
    fn surface(&mut self, x: f64, z: f64) -> usize {
        surface(x, z)
    }
    fn has_water(&self) -> bool {
        true
    }
    fn water(&mut self, x: f64, z: f64) -> Option<f64> {
        Some(water(x, z))
    }
    fn has_obstacles(&self) -> bool {
        true
    }
    fn obstacles(&mut self, x: f64, z: f64, r: f64) -> Vec<Obstacle> {
        let mut out = Vec::new();
        for t in &self.trees {
            if (t.x - x).abs() < r + 1.0 && (t.z - z).abs() < r + 1.0 && t.top > 0.0 {
                out.push(t.clone());
            }
        }
        for t in &self.hulks {
            if (t.x - x).abs() < r + 4.0 && (t.z - z).abs() < r + 4.0 {
                out.push(t.clone());
            }
        }
        out
    }
    fn has_raycast(&self) -> bool {
        true
    }
    fn raycast(&mut self, o: &[f64; 3], d: &[f64; 3], max: f64) -> Option<f64> {
        self.raycast_skip(o, d, max, None)
    }
}
