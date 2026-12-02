//! LANDING HARDS: a port of `game/js/units/armor/landinghard.js` (the part SIM MODE's ground needs: `planHards`,
//! `hardsH`, `onHard`; the concrete strip's mesh is lcm8.js, renderer work).
//!
//! The archipelago's coasts are cliffs, so the task force's engineers have cut a hard on each island: a straight ramp
//! at 1 in 5 from 2 m under the sea up to the island's own ground, 9 m wide, with 45 degree cut and fill slopes. It is
//! part of the terrain (main.js and sim/zone.js fold it into `terrainH`).
//!
//! (The armour domain's crate may take this module over later; it lives here because sim/zone.js needs it.)

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin};

/// `HARD`.
pub const HARD_G: f64 = 0.2;
pub const HARD_U0: f64 = -16.0;
pub const HARD_Y0: f64 = -2.2;
pub const HARD_W: f64 = 4.5;
pub const HARD_K: f64 = 1.0;
pub const HARD_MAXCOST: f64 = 16.0;
pub const HARD_MAXLEN: f64 = 110.0;

/// What `planHards` reads of an island: `I.name`, `I.x`, `I.z`, `I.r`.
#[derive(Clone, Debug)]
pub struct HardIsland {
    pub name: String,
    pub x: f64,
    pub z: f64,
    pub r: f64,
}

/// A keep-out circle (`o.keepOut(I)` entries).
#[derive(Clone, Copy, Debug)]
pub struct KeepOut {
    pub x: f64,
    pub z: f64,
    pub r: f64,
}

/// One hard: `{ I, name, x, z (the waterline point), fx, fz (inland unit), g, u0, u1, y0, w, score, cost, bx0..bz1, yaw }`.
#[derive(Clone, Debug)]
pub struct Hard {
    /// The island's index in the list given to [`plan_hards`].
    pub isl: usize,
    pub name: String,
    pub x: f64,
    pub z: f64,
    pub fx: f64,
    pub fz: f64,
    pub g: f64,
    pub u0: f64,
    pub u1: f64,
    pub y0: f64,
    pub w: f64,
    pub score: f64,
    pub cost: f64,
    pub bx0: f64,
    pub bx1: f64,
    pub bz0: f64,
    pub bz1: f64,
    pub yaw: f64,
}

impl Hard {
    /// `h.y(u)`: the ramp's height at u (clamped to the ends).
    #[inline]
    pub fn y(&self, u: f64) -> f64 {
        self.y0 + self.g * (min(self.u1, max(self.u0, u)) - self.u0)
    }

    /// `h.at(u, lat)`: the world point u along and lat across.
    #[inline]
    pub fn at(&self, u: f64, lat: f64) -> [f64; 2] {
        [self.x + self.fx * u - self.fz * lat, self.z + self.fz * u + self.fx * lat]
    }
}

/// The ground `planHards` is given, and its optional hooks (`H`, `o.cleared`, `o.keepOut`). One trait so the three can
/// share one mutable world (the lived-in world's network generates itself as it is asked).
pub trait HardsGround {
    /// `H(x, z)`.
    fn h(&mut self, x: f64, z: f64) -> f64;
    /// `o.cleared(x, z)`; `None` when there is no such hook (every candidate passes).
    fn cleared(&mut self, _x: f64, _z: f64) -> Option<bool> {
        None
    }
    /// `o.keepOut(I)` (island index); empty when there is no such hook.
    fn keep_out(&mut self, _isl: usize, _i: &HardIsland) -> Vec<KeepOut> {
        Vec::new()
    }
}

/// `planHards(islands, H, { pads, holes, cleared, keepOut })`: at most one hard per island, in island order.
/// `pads` and `holes` are the `[x, z]` of `o.pads` / `o.holes`.
pub fn plan_hards(islands: &[HardIsland], g: &mut dyn HardsGround, pads: &[[f64; 2]], holes: &[[f64; 2]]) -> Vec<Hard> {
    let mut out = Vec::new();
    for (ii, isl) in islands.iter().enumerate() {
        let mut cands: Vec<Hard> = Vec::new();
        let keep = g.keep_out(ii, isl);
        for k in 0..120 {
            let a = k as f64 * std::f64::consts::PI / 60.0;
            let cx = cos(a);
            let sz = sin(a);
            let mut shore = -1.0;
            // (I.r || 80): 0 and NaN fall back to 80
            let ir = if isl.r != 0.0 && !isl.r.is_nan() { isl.r } else { 80.0 };
            let mut r = 6.0;
            while r < ir + 180.0 {
                if g.h(isl.x + cx * r, isl.z + sz * r) < 0.0 {
                    shore = r;
                    break;
                }
                r += 1.0;
            }
            if shore < 0.0 {
                continue;
            }
            let fx = -cx;
            let fz = -sz;
            let x0 = isl.x + cx * shore;
            let z0 = isl.z + sz * shore;
            let ramp = |u: f64| HARD_Y0 + HARD_G * (u - HARD_U0);
            let pt = |u: f64, lat: f64| [x0 + fx * u - fz * lat, z0 + fz * u + fx * lat];
            let mut u1 = -1.0;
            let mut cost = 0.0;
            let mut ok = true;
            let mut u = HARD_U0;
            while u <= HARD_MAXLEN && ok {
                let [x, z] = pt(u, 0.0);
                let n = g.h(x, z);
                let r = ramp(u);
                if u > 2.0 && n <= r + 0.3 {
                    // the ramp has come up to the island's ground: is it fit to drive on from there?
                    let [x2, z2] = pt(u + 8.0, 0.0);
                    let s = (g.h(x2, z2) - n).abs() / 8.0;
                    // and drivable on inland: no dune bank or cliff step in the next 40 m
                    let mut on = s < 0.3;
                    let mut kk = 8.0;
                    while on && kk < 48.0 {
                        let [xa, za] = pt(u + kk, 0.0);
                        let [xb, zb] = pt(u + kk + 4.0, 0.0);
                        let hb = g.h(xb, zb);
                        let ha = g.h(xa, za);
                        if (hb - ha).abs() / 4.0 > 0.32 {
                            on = false;
                        }
                        kk += 4.0;
                    }
                    if on {
                        u1 = u;
                        break;
                    }
                }
                let mut c = (n - r).abs();
                for lat in [-HARD_W, HARD_W] {
                    let [xl, zl] = pt(u, lat);
                    c = max(c, (g.h(xl, zl) - r).abs());
                }
                cost = max(cost, c);
                if cost > HARD_MAXCOST {
                    ok = false;
                }
                for p in pads {
                    if hypot2(x - p[0], z - p[1]) < 36.0 {
                        ok = false;
                    }
                }
                for q in &keep {
                    if hypot2(x - q.x, z - q.z) < q.r {
                        ok = false;
                    }
                }
                for b in holes {
                    if hypot2(x - b[0], z - b[1]) < 30.0 {
                        ok = false;
                    }
                }
                u += 2.0;
            }
            if !ok || u1 < 0.0 {
                continue;
            }
            cands.push(Hard {
                isl: ii,
                name: format!("{} HARD", isl.name),
                x: x0,
                z: z0,
                fx,
                fz,
                g: HARD_G,
                u0: HARD_U0,
                u1,
                y0: HARD_Y0,
                w: HARD_W,
                score: cost + u1 * 0.04,
                cost,
                bx0: 0.0,
                bx1: 0.0,
                bz0: 0.0,
                bz1: 0.0,
                yaw: 0.0,
            });
        }
        // the best one that keeps off the village and its roads (a consistent comparator: V8's sort is stable)
        cands.sort_by(|a, b| (a.score - b.score).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut best = None;
        'cand: for (ci, c) in cands.iter().enumerate() {
            let mut u = -2.0;
            while u <= c.u1 + 4.0 {
                for lat in [-c.w - 2.0, 0.0, c.w + 2.0] {
                    let [x, z] = c.at(u, lat);
                    match g.cleared(x, z) {
                        None => {
                            best = Some(ci);
                            break 'cand;
                        }
                        Some(true) => continue 'cand,
                        Some(false) => {}
                    }
                }
                u += 2.0;
            }
            best = Some(ci);
            break;
        }
        if let Some(ci) = best {
            let mut h = cands.swap_remove(ci);
            finish(&mut h);
            out.push(h);
        }
    }
    out
}

/// `finish(h)`: the quick-reject box and the craft's yaw.
fn finish(h: &mut Hard) {
    let r = 2.0 + h.cost + h.w;
    let e0 = h.at(h.u0 - r, 0.0);
    let e1 = h.at(h.u1 + r, 0.0);
    h.bx0 = min(e0[0], e1[0]) - r;
    h.bx1 = max(e0[0], e1[0]) + r;
    h.bz0 = min(e0[1], e1[1]) - r;
    h.bz1 = max(e0[1], e1[1]) + r;
    h.yaw = atan2(-h.fx, -h.fz); // the craft convention: facing inland
}

/// `hardsH(hards, x, z, h)`: the terrain with the hards: in the core the ramp; outside it the ground held within a
/// 45 degree slope of the ramp's edge.
pub fn hards_h(hards: &[Hard], x: f64, z: f64, mut h: f64) -> f64 {
    for hd in hards {
        if x < hd.bx0 || x > hd.bx1 || z < hd.bz0 || z > hd.bz1 {
            continue;
        }
        let dx = x - hd.x;
        let dz = z - hd.z;
        let u = dx * hd.fx + dz * hd.fz;
        let lat = -dx * hd.fz + dz * hd.fx;
        let d = max(max(max(0.0, lat.abs() - hd.w), hd.u0 - u), u - hd.u1);
        let rf = hd.y(u);
        let m = HARD_K * d;
        if h > rf + m {
            h = rf + m;
        } else if h < rf - m {
            h = rf - m;
        }
    }
    h
}

/// `onHard(hards, x, z, m)`: the index of the hard whose concrete (plus margin m) holds (x, z).
pub fn on_hard(hards: &[Hard], x: f64, z: f64, m: f64) -> Option<usize> {
    for (i, hd) in hards.iter().enumerate() {
        if x < hd.bx0 || x > hd.bx1 || z < hd.bz0 || z > hd.bz1 {
            continue;
        }
        let dx = x - hd.x;
        let dz = z - hd.z;
        let u = dx * hd.fx + dz * hd.fz;
        let lat = -dx * hd.fz + dz * hd.fx;
        if lat.abs() <= hd.w + m && u >= hd.u0 - m && u <= hd.u1 + 3.0 + m {
            return Some(i);
        }
    }
    None
}
