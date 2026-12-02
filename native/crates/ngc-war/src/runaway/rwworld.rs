//! units/runaway/rwworld.js: the WORLD QUERY the squad AI and the ground sims use (height, normal, water, line of
//! sight and raycasts through terrain and obstacles, cover spots and how well they hide, hull-down, local avoidance)
//! and the RUNAWAY sandbox island. Obstacles are binned on an 8 m grid keyed exactly as the JS keys it (its hash
//! collisions share a bin, as in the JS), and every walk over them keeps the JS's order (sums of steering pushes and
//! the first of equal hits depend on it).

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::atomic::{AtomicU64, Ordering};

use ngc_core::jsmath::{atan2, cos, exp, hypot2, hypot3, max, min, sin, to_int32};
use ngc_core::rng::Mulberry32;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
/// `sstep(a, b, x)`: smoothstep.
fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
fn or1(x: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { 1.0 }
}

/// `rng(seed)`: mulberry32.
pub fn rng(seed: f64) -> Mulberry32 {
    Mulberry32::new(ngc_core::jsmath::to_uint32(seed))
}

/// An obstacle's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObKind {
    Box,
    Cyl,
}

/// A cover spot round an obstacle (`n` points away from it: it protects against threats on the -n side).
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub h: f64,
    pub nx: f64,
    pub nz: f64,
    pub ob: usize,
    /// `cp.taken` / `cp.takenT`: a squad AI's claim on the spot (the AIs write them; a query rebuilt makes new spots)
    pub taken: Cell<Taken>,
    pub taken_t: Cell<Option<f64>>,
}

/// `{ kind: 'box', x, z, hx, hz, yaw, h, y } | { kind: 'cyl', x, z, r, h, y }` with what the query adds.
#[derive(Clone, Debug, PartialEq)]
pub struct Obstacle {
    pub kind: ObKind,
    pub x: f64,
    pub z: f64,
    pub hx: f64,
    pub hz: f64,
    pub r: f64,
    pub yaw: f64,
    pub h: f64,
    /// `o.y` (set to the ground under it when absent)
    pub y: Option<f64>,
    pub mat: &'static str,
    pub seed: Option<f64>,
    /// `o.R`, `o.c`, `o.s`, `o.cover` (the query's)
    pub big_r: f64,
    pub c: f64,
    pub s: f64,
    pub cover: Vec<Cover>,
    /// `o._s`: the stamp of the last `near` walk that listed it (0: never). It lives on the obstacle, not on the
    /// query: a query rebuilt over the same obstacles (gwmap.js, when a map's grid is ready) starts its own stamps at 1
    /// and skips an obstacle whose stale stamp it reaches before it lists the obstacle again, as the JS does.
    pub stamp: Cell<u32>,
}

impl Obstacle {
    pub fn boxed(x: f64, z: f64, hx: f64, hz: f64, yaw: f64, h: f64, mat: &'static str) -> Obstacle {
        Obstacle {
            kind: ObKind::Box,
            x,
            z,
            hx,
            hz,
            r: 0.0,
            yaw,
            h,
            y: None,
            mat,
            seed: None,
            big_r: 0.0,
            c: 0.0,
            s: 0.0,
            cover: Vec::new(),
            stamp: Cell::new(0),
        }
    }
    pub fn cyl(x: f64, z: f64, r: f64, h: f64, mat: &'static str) -> Obstacle {
        Obstacle {
            kind: ObKind::Cyl,
            x,
            z,
            hx: 0.0,
            hz: 0.0,
            r,
            yaw: 0.0,
            h,
            y: None,
            mat,
            seed: None,
            big_r: 0.0,
            c: 0.0,
            s: 0.0,
            cover: Vec::new(),
            stamp: Cell::new(0),
        }
    }
    fn y(&self) -> f64 {
        self.y.unwrap_or(f64::NAN)
    }
}

/// A raycast's first hit: the parameter along the segment and what it hit (`None`: the terrain).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub t: f64,
    pub ob: Option<usize>,
}

/// `coverScore(...)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverScore {
    pub hidden: bool,
    pub can_fire: bool,
    pub low: bool,
    pub facing: f64,
}

const CELL: f64 = 8.0;
fn key(i: f64, j: f64) -> i32 {
    to_int32(i * 73856093.0) ^ to_int32(j * 19349663.0)
}

/// What `makeWorldQuery` prepares from its obstacles and keeps: the obstacles (with their bases, radii, rotations and
/// cover spots) and the 8 m bins. Owned; a [`World`] sees it over a height function (gwmap.js keeps one per battle
/// map and rebuilds it when the map changes, as the JS rebuilds `M.inner`).
#[derive(Clone, Debug)]
pub struct Prepared {
    pub obstacles: Vec<Obstacle>,
    grid: HashMap<i32, Vec<usize>>,
    /// `stamp`, the `near` walks' counter (each query's starts at 1)
    stamp: Cell<u32>,
    /// which query this is (a fresh number for each one built): the JS's cover spots are objects of one query, and a
    /// holder of one (the Marine AI's `a.cover`) keeps the old object when the query is rebuilt (gwmap.js)
    query_id: u64,
}

impl Prepared {
    /// `makeWorldQuery`'s preparation: an obstacle without a base gets the ground under it from `height`; then the
    /// bins; then the cover spots (which read `height` and `water`).
    pub fn new(
        height: &dyn Fn(f64, f64) -> f64,
        water: Option<&dyn Fn(f64, f64) -> bool>,
        mut obstacles: Vec<Obstacle>,
    ) -> Prepared {
        let mut grid: HashMap<i32, Vec<usize>> = HashMap::new();
        for (k, o) in obstacles.iter_mut().enumerate() {
            let r = if o.kind == ObKind::Cyl { o.r } else { hypot2(o.hx, o.hz) };
            o.big_r = r;
            if o.y.is_none() {
                o.y = Some(height(o.x, o.z));
            }
            if o.kind == ObKind::Box {
                o.c = cos(o.yaw);
                o.s = sin(o.yaw);
            }
            let mut i = ((o.x - r) / CELL).floor();
            while i <= ((o.x + r) / CELL).floor() {
                let mut j = ((o.z - r) / CELL).floor();
                while j <= ((o.z + r) / CELL).floor() {
                    grid.entry(key(i, j)).or_default().push(k);
                    j += 1.0;
                }
                i += 1.0;
            }
        }
        static GEN: AtomicU64 = AtomicU64::new(1);
        let query_id = GEN.fetch_add(1, Ordering::Relaxed);
        let mut p = Prepared { obstacles, grid, stamp: Cell::new(1), query_id };
        let cover = World { height, water, prep: Cow::Borrowed(&p) }.build_cover();
        for (o, c) in p.obstacles.iter_mut().zip(cover) {
            o.cover = c;
        }
        p
    }
    /// Which query this is (see the field).
    pub fn query_id(&self) -> u64 {
        self.query_id
    }
}

/// `makeWorldQuery({ height, water, obstacles })`: prepared obstacles (owned, or borrowed from a battle map) seen over
/// a height function. Derefs to [`Prepared`] (`w.obstacles`).
pub struct World<'a> {
    pub height: &'a dyn Fn(f64, f64) -> f64,
    water: Option<&'a dyn Fn(f64, f64) -> bool>,
    prep: Cow<'a, Prepared>,
}

impl Deref for World<'_> {
    type Target = Prepared;
    fn deref(&self) -> &Prepared {
        &self.prep
    }
}

impl<'a> World<'a> {
    pub fn new(
        height: &'a dyn Fn(f64, f64) -> f64,
        water: Option<&'a dyn Fn(f64, f64) -> bool>,
        obstacles: Vec<Obstacle>,
    ) -> World<'a> {
        let prep = Prepared::new(height, water, obstacles);
        World { height, water, prep: Cow::Owned(prep) }
    }
    /// A query over obstacles prepared before (gwmap.js's facade over a map's current query).
    pub fn view(
        height: &'a dyn Fn(f64, f64) -> f64,
        water: Option<&'a dyn Fn(f64, f64) -> bool>,
        prep: &'a Prepared,
    ) -> World<'a> {
        World { height, water, prep: Cow::Borrowed(prep) }
    }
    /// The prepared obstacles, given up (gwmap.js keeps its obstacles, with their bases and stamps, across rebuilds).
    pub fn into_prepared(self) -> Prepared {
        self.prep.into_owned()
    }

    /// `isWater(x, z)` (default: the ground under 0.2 m).
    pub fn is_water(&self, x: f64, z: f64) -> bool {
        match self.water {
            Some(f) => f(x, z),
            None => (self.height)(x, z) < 0.2,
        }
    }
    /// `world.height(x, z)`.
    pub fn h(&self, x: f64, z: f64) -> f64 {
        (self.height)(x, z)
    }

    /// `near(ax, az, bx, bz, pad)`: the obstacles a 2D segment passes near (cells along it), each once, in order.
    /// Marked with the walk's stamp on the obstacle itself (`o._s`), as the JS marks them.
    fn near(&self, ax: f64, az: f64, bx: f64, bz: f64, pad: f64) -> Vec<usize> {
        let mut out = Vec::new();
        let stamp = self.stamp.get() + 1;
        self.stamp.set(stamp);
        let (dx, dz) = (bx - ax, bz - az);
        let l = hypot2(dx, dz);
        let n = max(1.0, (l / (CELL * 0.5)).ceil());
        let mut s = 0.0;
        while s <= n {
            let x = ax + dx * s / n;
            let z = az + dz * s / n;
            let (i0, i1) = (((x - pad) / CELL).floor(), ((x + pad) / CELL).floor());
            let (j0, j1) = (((z - pad) / CELL).floor(), ((z + pad) / CELL).floor());
            let mut i = i0;
            while i <= i1 {
                let mut j = j0;
                while j <= j1 {
                    if let Some(l) = self.grid.get(&key(i, j)) {
                        for &o in l {
                            let ob = &self.obstacles[o];
                            if ob.stamp.get() != stamp {
                                ob.stamp.set(stamp);
                                out.push(o);
                            }
                        }
                    }
                    j += 1.0;
                }
                i += 1.0;
            }
            s += 1.0;
        }
        out
    }

    /// `hitOb(o, a, b)`: the segment's entry parameter into the obstacle, or -1.
    #[allow(clippy::too_many_arguments)]
    fn hit_ob(&self, k: usize, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> f64 {
        let o = &self.obstacles[k];
        let (mut t0, mut t1) = (0.0, 1.0);
        let (dx, dz) = (bx - ax, bz - az);
        if o.kind == ObKind::Cyl {
            let (fx, fz) = (ax - o.x, az - o.z);
            let a = dx * dx + dz * dz;
            let b = 2.0 * (fx * dx + fz * dz);
            let c = fx * fx + fz * fz - o.r * o.r;
            if a < 1e-9 {
                if c > 0.0 {
                    return -1.0;
                }
            } else {
                let d = b * b - 4.0 * a * c;
                if d < 0.0 {
                    return -1.0;
                }
                let sq = d.sqrt();
                t0 = max(t0, (-b - sq) / (2.0 * a));
                t1 = min(t1, (-b + sq) / (2.0 * a));
            }
        } else {
            let lax = (ax - o.x) * o.c - (az - o.z) * o.s;
            let laz = (ax - o.x) * o.s + (az - o.z) * o.c;
            let ldx = dx * o.c - dz * o.s;
            let ldz = dx * o.s + dz * o.c;
            for (p, d, h) in [(lax, ldx, o.hx), (laz, ldz, o.hz)] {
                if d.abs() < 1e-9 {
                    if p.abs() > h {
                        return -1.0;
                    }
                    continue;
                }
                let mut u0 = (-h - p) / d;
                let mut u1 = (h - p) / d;
                if u0 > u1 {
                    std::mem::swap(&mut u0, &mut u1);
                }
                t0 = max(t0, u0);
                t1 = min(t1, u1);
            }
        }
        if t0 > t1 {
            return -1.0;
        }
        // height: the segment must be below the top somewhere in [t0, t1]
        let top = o.y() + o.h;
        let y0 = ay + (by - ay) * t0;
        let y1 = ay + (by - ay) * t1;
        if min(y0, y1) > top {
            return -1.0;
        }
        if max(y0, y1) < o.y() - 0.5 {
            return -1.0;
        }
        if y0 <= top {
            return t0;
        }
        let dy = y0 - y1;
        t0 + (t1 - t0) * (y0 - top) / (if dy != 0.0 && !dy.is_nan() { dy } else { 1e-9 })
    }

    /// `terrainHit(a, b, skip0, skip1)`: the first parameter where the segment goes under the ground, or -1.
    #[allow(clippy::too_many_arguments)]
    fn terrain_hit(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64, skip0: f64, skip1: f64) -> f64 {
        let l = hypot2(bx - ax, bz - az);
        let n = max(2.0, (l / 1.2).ceil());
        let mut i = 1.0;
        while i < n {
            let t = i / n;
            let d = t * l;
            if !(d < skip0 || l - d < skip1) {
                let x = ax + (bx - ax) * t;
                let z = az + (bz - az) * t;
                let y = ay + (by - ay) * t;
                if y < self.h(x, z) - 0.05 {
                    return t;
                }
            }
            i += 1.0;
        }
        -1.0
    }

    /// `normal(x, z, e = 0.5)`.
    pub fn normal(&self, x: f64, z: f64, e: f64) -> [f64; 3] {
        let hx = self.h(x + e, z) - self.h(x - e, z);
        let hz = self.h(x, z + e) - self.h(x, z - e);
        let nx = -hx / (2.0 * e);
        let nz = -hz / (2.0 * e);
        let l = hypot3(nx, 1.0, nz);
        [nx / l, 1.0 / l, nz / l]
    }

    /// `los(a, b)`: nothing (terrain or obstacle) blocks the segment.
    pub fn los(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> bool {
        if self.terrain_hit(ax, ay, az, bx, by, bz, 0.4, 0.4) >= 0.0 {
            return false;
        }
        for o in self.near(ax, az, bx, bz, 3.0) {
            if self.hit_ob(o, ax, ay, az, bx, by, bz) >= 0.0 {
                return false;
            }
        }
        true
    }

    /// `raycast(a, b)`: the first hit (terrain first, then the obstacles in order; the first of equal parameters).
    pub fn raycast(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> Option<RayHit> {
        let mut best = None;
        let tt = self.terrain_hit(ax, ay, az, bx, by, bz, 0.0, 0.0);
        if tt >= 0.0 {
            best = Some(RayHit { t: tt, ob: None });
        }
        for o in self.near(ax, az, bx, bz, 3.0) {
            let t = self.hit_ob(o, ax, ay, az, bx, by, bz);
            if t >= 0.0 && best.is_none_or(|b: RayHit| t < b.t) {
                best = Some(RayHit { t, ob: Some(o) });
            }
        }
        best
    }

    /// `coverPoints(x, z, r)`: the cover spots within r, as (obstacle, index in its `cover`).
    pub fn cover_points(&self, x: f64, z: f64, r: f64) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for o in self.near(x - r, z, x + r, z, r + 4.0) {
            for (k, cp) in self.obstacles[o].cover.iter().enumerate() {
                if hypot2(cp.x - x, cp.z - z) < r {
                    out.push((o, k));
                }
            }
        }
        out
    }

    /// `coverScore(cp, tx, ty, tz, crouchH = 0.9, standH = 1.85)`.
    #[allow(clippy::too_many_arguments)]
    pub fn cover_score(&self, cp: &Cover, tx: f64, ty: f64, tz: f64, crouch_h: f64, stand_h: f64) -> CoverScore {
        let (dx, dz) = (tx - cp.x, tz - cp.z);
        let d = or1(hypot2(dx, dz));
        let facing = -(dx * cp.nx + dz * cp.nz) / d;
        let hidden = facing > 0.3 && !self.los(tx, ty, tz, cp.x, cp.y + crouch_h * 0.75, cp.z);
        let mut can_fire = self.los(cp.x, cp.y + stand_h, cp.z, tx, ty, tz);
        if !can_fire && cp.h > 1.6 {
            // tall cover: peek round the side
            let (px, pz) = (-cp.nz, cp.nx);
            for s in [1.0, -1.0] {
                if self.los(cp.x + px * s * 0.9, cp.y + 1.6, cp.z + pz * s * 0.9, tx, ty, tz) {
                    can_fire = true;
                    break;
                }
            }
        }
        CoverScore { hidden, can_fire, low: cp.h < 1.6, facing }
    }

    /// `hullDown(x, z, t, hullH = 1.2, topH = 2.4)`.
    #[allow(clippy::too_many_arguments)]
    pub fn hull_down(&self, x: f64, z: f64, tx: f64, ty: f64, tz: f64, hull_h: f64, top_h: f64) -> bool {
        let y = self.h(x, z);
        !self.los(tx, ty, tz, x, y + hull_h, z) && self.los(x, y + top_h, z, tx, ty, tz)
    }

    /// `steer(x, z, dx, dz, rad = 0.6, look = 6, maxGrade = 0)`: a unit direction round obstacles (and away from
    /// water; along the contour where it is too steep for a vehicle).
    #[allow(clippy::too_many_arguments)]
    pub fn steer(&self, x: f64, z: f64, dx: f64, dz: f64, rad: f64, look: f64, max_grade: f64) -> [f64; 2] {
        let l = or1(hypot2(dx, dz));
        let (ux, uz) = (dx / l, dz / l);
        let (mut sx, mut sz) = (ux, uz);
        for k in self.near(x, z, x + ux * look, z + uz * look, rad + 3.0) {
            let o = &self.obstacles[k];
            let (ox, oz) = (o.x - x, o.z - z);
            let along = ox * ux + oz * uz;
            if along < -1.0 || along > look + o.big_r {
                continue;
            }
            let rr = o.big_r + rad + 0.4;
            let perp = ox * -uz + oz * ux;
            if perp.abs() < rr && hypot2(ox, oz) < look + rr {
                let side = if perp > 0.0 { -1.0 } else { 1.0 };
                let kk = (rr - perp.abs()) / rr * (1.0 - clamp(along / (look + rr), 0.0, 1.0)) * 2.2;
                sx += -uz * side * kk;
                sz += ux * side * kk;
            }
            let d = hypot2(ox, oz);
            if d < rr {
                sx -= ox / d * (rr - d);
                sz -= oz / d * (rr - d);
            }
        }
        if self.is_water(x + ux * 4.0, z + uz * 4.0) {
            let n = self.normal(x, z, 0.5);
            sx += n[0] * 3.0;
            sz += n[2] * 3.0;
        }
        if max_grade != 0.0 && !max_grade.is_nan() {
            let (px, pz) = (x + ux * 5.0, z + uz * 5.0);
            let gx = (self.h(px + 1.0, pz) - self.h(px - 1.0, pz)) / 2.0;
            let gz = (self.h(px, pz + 1.0) - self.h(px, pz - 1.0)) / 2.0;
            let up = gx * ux + gz * uz;
            if up > max_grade {
                let (mut cx, mut cz) = (-gz, gx);
                let cl = or1(hypot2(cx, cz));
                cx /= cl;
                cz /= cl;
                if cx * ux + cz * uz < 0.0 {
                    cx = -cx;
                    cz = -cz;
                }
                let k = clamp((up - max_grade) / 0.15, 0.0, 1.0) * 2.0;
                sx += cx * k;
                sz += cz * k;
            }
        }
        let l = or1(hypot2(sx, sz));
        [sx / l, sz / l]
    }

    /// The cover spots round every obstacle (faces every ~2 m, rings round the cylinders).
    fn build_cover(&self) -> Vec<Vec<Cover>> {
        let pi = std::f64::consts::PI;
        let mut all = Vec::with_capacity(self.obstacles.len());
        for k in 0..self.obstacles.len() {
            let mut cover = Vec::new();
            let o = &self.obstacles[k];
            let mut push = |px: f64, pz: f64, nx: f64, nz: f64| {
                if self.is_water(px, pz) {
                    return;
                }
                let y = self.h(px, pz);
                let cp = Cover {
                    x: px,
                    z: pz,
                    y,
                    h: o.h + o.y() - self.h(px, pz),
                    nx,
                    nz,
                    ob: k,
                    taken: Cell::new(Taken::None),
                    taken_t: Cell::new(None),
                };
                if cp.h > 0.7 {
                    cover.push(cp);
                }
            };
            if o.kind == ObKind::Cyl {
                let n = max(5.0, ngc_core::jsmath::round(o.r * 4.0));
                let mut kk = 0.0;
                while kk < n {
                    let a = kk / n * 2.0 * pi;
                    let (nx, nz) = (cos(a), sin(a));
                    push(o.x + nx * (o.r + 0.7), o.z + nz * (o.r + 0.7), nx, nz);
                    kk += 1.0;
                }
            } else {
                for (ax, h1, h2) in [(0, o.hx, o.hz), (1, o.hz, o.hx)] {
                    let n = max(1.0, ngc_core::jsmath::round(h2 * 2.0 / 2.2));
                    for sgn in [1.0, -1.0] {
                        let mut kk = 0.0;
                        while kk < n {
                            let u = -h2 + (kk + 0.5) * 2.0 * h2 / n;
                            let lx = if ax == 0 { sgn * (h1 + 0.7) } else { u };
                            let lz = if ax == 0 { u } else { sgn * (h1 + 0.7) };
                            let wx = o.x + lx * o.c + lz * o.s;
                            let wz = o.z - lx * o.s + lz * o.c;
                            let nlx = if ax == 0 { sgn } else { 0.0 };
                            let nlz = if ax == 0 { 0.0 } else { sgn };
                            push(wx, wz, nlx * o.c + nlz * o.s, -nlx * o.s + nlz * o.c);
                            kk += 1.0;
                        }
                    }
                }
            }
            all.push(cover);
        }
        all
    }

    /// `W.allCover`.
    pub fn all_cover(&self) -> Vec<&Cover> {
        self.obstacles.iter().flat_map(|o| o.cover.iter()).collect()
    }
}

/// `bakeHeight(fn, size = 560, res = 1)`: a height function sampled to a Float32Array grid, read bilinearly; outside
/// it the source function.
#[derive(Clone, Debug)]
pub struct Baked<F: Fn(f64, f64) -> f64> {
    pub f: F,
    n: usize,
    h0: f64,
    res: f64,
    g: Vec<f32>,
}
impl<F: Fn(f64, f64) -> f64> Baked<F> {
    pub fn new(f: F, size: f64, res: f64) -> Self {
        let n = ngc_core::jsmath::round(size / res) as usize + 1;
        let h0 = -size / 2.0;
        let mut g = vec![0f32; n * n];
        for j in 0..n {
            for i in 0..n {
                g[j * n + i] = f(h0 + i as f64 * res, h0 + j as f64 * res) as f32;
            }
        }
        Baked { f, n, h0, res, g }
    }
    pub fn at(&self, x: f64, z: f64) -> f64 {
        let (fx, fz) = ((x - self.h0) / self.res, (z - self.h0) / self.res);
        let (i, j) = (fx.floor(), fz.floor());
        let n = self.n;
        if i < 0.0 || j < 0.0 || i >= (n - 1) as f64 || j >= (n - 1) as f64 {
            return (self.f)(x, z);
        }
        let (u, v) = (fx - i, fz - j);
        let k = j as usize * n + i as usize;
        let g = |k: usize| self.g[k] as f64;
        g(k) * (1.0 - u) * (1.0 - v) + g(k + 1) * u * (1.0 - v) + g(k + n) * (1.0 - u) * v + g(k + n + 1) * u * v
    }
}

/// The sandbox island's exact ground (`height` in sandboxIsland).
pub fn sandbox_height(x: f64, z: f64) -> f64 {
    let r = 215.0;
    let ridge = |x: f64, z: f64| {
        let u = x * 0.8 + z * 0.6;
        let v = -x * 0.6 + z * 0.8;
        21.0 * exp(-((v - 20.0) / 44.0).powi(2))
            * (0.75 + 0.25 * cos(u * 0.03))
            * sstep(-190.0, -60.0, u)
            * (1.0 - sstep(80.0, 190.0, u))
            + 12.0 * exp(-((x - 95.0).powi(2) + (z + 60.0).powi(2)) / 1100.0)
    };
    let lumps = |x: f64, z: f64| {
        1.7 * sin(x * 0.07 + 1.1) * cos(z * 0.06) + 0.8 * sin(x * 0.13 - z * 0.11) + 0.22 * sin(x * 0.31 + z * 0.23)
    };
    let d = hypot2(x, z * 1.08) + 9.0 * sin(atan2(z, x) * 5.0 + 0.6);
    let m = 1.0 - sstep(r * 0.74, r, d);
    -7.0 + m * (9.5 + ridge(x, z) + lumps(x, z) * sstep(0.0, 30.0, d))
}

/// A tree of the pine wood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub x: f64,
    pub z: f64,
    pub h: f64,
    pub r: f64,
}

/// `sandboxIsland(seed)`: the obstacles and trees (the ground is [`sandbox_height`], baked by [`Baked`]).
pub fn sandbox_island(seed: f64) -> (Vec<Obstacle>, Vec<Tree>) {
    let mut r = rng(seed);
    let mut rr = || r.next_f64();
    let mut obstacles = Vec::new();
    let mut trees = Vec::new();
    let dry = |x: f64, z: f64, m: f64| sandbox_height(x, z) > m;
    for f in 0..7 {
        let cx = -110.0 + f as f64 * 34.0 + rr() * 14.0;
        let cz = 40.0 + rr() * 70.0;
        let w = 18.0 + rr() * 16.0;
        let d = 14.0 + rr() * 14.0;
        let yaw = rr() * 0.5 - 0.25;
        let (c, s) = (cos(yaw), sin(yaw));
        for (lx, lz, hx, hz) in [
            (0.0, -d / 2.0, w / 2.0, 0.3),
            (0.0, d / 2.0, w / 2.0, 0.3),
            (-w / 2.0, 0.0, 0.3, d / 2.0),
            (w / 2.0, 0.0, 0.3, d / 2.0),
        ] {
            if rr() < 0.25 {
                continue;
            }
            let gap = rr() < 0.5;
            let len = if gap { 0.45 } else { 1.0 };
            let x = cx + lx * c + lz * s;
            let z = cz - lx * s + lz * c;
            if dry(x, z, 1.2) {
                obstacles.push(Obstacle::boxed(
                    x,
                    z,
                    hx * (if hx > 1.0 { len } else { 1.0 }),
                    hz * (if hz > 1.0 { len } else { 1.0 }),
                    yaw,
                    1.05,
                    "wall",
                ));
            }
        }
    }
    for (x, z, yaw) in
        [(-40.0, 95.0, 0.3), (30.0, 130.0, -0.2), (-95.0, 120.0, 1.2), (-20.0, -10.0, 0.7), (70.0, 60.0, 0.1)]
    {
        if dry(x, z, 1.2) {
            let hx = 3.2 + rr();
            let hz = 4.2 + rr();
            obstacles.push(Obstacle::boxed(x, z, hx, hz, yaw, 2.6, "croft"));
        }
    }
    for _ in 0..70 {
        let a = rr() * std::f64::consts::PI * 2.0;
        let d = 20.0 + rr() * 150.0;
        let (x, z) = (cos(a) * d, sin(a) * d);
        if !dry(x, z, 1.5) {
            continue;
        }
        let rad = 0.8 + rr() * 1.6;
        let h = 0.9 + rad * (0.6 + rr() * 0.5);
        let mut o = Obstacle::cyl(x, z, rad, h, "rock");
        o.seed = Some(rr());
        obstacles.push(o);
    }
    for _ in 0..90 {
        let x = -165.0 + rr() * 90.0;
        let z = -70.0 + rr() * 80.0;
        if dry(x, z, 2.0) {
            let h = 7.0 + rr() * 5.0;
            let r2 = 1.4 + rr() * 0.8;
            trees.push(Tree { x, z, h, r: r2 });
        }
    }
    (obstacles, trees)
}

/// Who holds a cover spot (`cp.taken`): nobody, a member (its id), or the sandbox's defenders (`'tf'`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Taken {
    #[default]
    None,
    Id(u64),
    Tf,
}
