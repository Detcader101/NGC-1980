//! `game/js/renderkit/nature.js`, where the instances stand: the forest's level-of-detail sets (`createForest`) and the
//! clutter ring round the camera (`createClutter`), with the view cone both refills keep to.
//!
//! - **The eye** ([`Eye`]): what main.js's `natEye` holds (the camera that renders: position, forward direction, the
//!   tangent of the half-diagonal field of view, the far clip); [`eye_from_camera`] is main.js's `place(cam)`.
//! - **The forest** ([`Forest`]): sources of trees (the zone's, built at start, with its static far set; the wild
//!   chunks', added and dropped as they stream; the zone's scrub and village trees). Each tree's instance values
//!   (`aP` x y z scale, `aR` yaw tilt-x tilt-z seed, `aC` colour) are computed once when its source is added
//!   ([`Forest::add`]). Every frame the camera moved more than 6 m (or the far clip by 40 m, or the view turned by more
//!   than `CONE_TURN`, or a source changed) a refill job scans the sources and the instance sets are rewritten in one
//!   commit: detail (within detailR + band + 12 m), mid (past detailR - band - 12 m, to the near radius or the far clip),
//!   and the zone's far set (past the near band); each kept to the view cone.
//! - **The clutter** ([`Clutter`]): 8 m cells in a ring of `clutterR` round the eye (a 3D ring: from high up nothing is
//!   in reach); each cell's grass tufts, bushes, rocks and stones are generated once from the host's `sample(x, z)`
//!   answers and cached while in reach; the sets are refilled when the eye crosses a cell, climbs or descends 2 m past
//!   a 4 m step, or turns; the tier's densities pick instances by their seed.
//!
//! The JS spreads a forest refill over frames by the clock (2 ms a frame) and stops generating clutter cells past 4 ms
//! in a frame. The result of a finished refill does not depend on that slicing; here the budgets are counts
//! ([`Forest::update_sliced`], [`Clutter::update_limited`]), and the plain `update`s run to the end in one call (what the
//! goldens record, with the JS's clock stopped).

use crate::nature::{CONE_MARGIN, CONE_TURN, NatureShared, V3, cl, lin, mixc, mulc};
use ngc_core::jsmath as m;
use ngc_world::forest::SCRUB;
use ngc_world::visibility::lod as LOD;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

#[inline]
fn fract(x: f64) -> f64 {
    x - x.floor()
}

// ------------------------------------------------------------------------------------------------- the view cone

/// The camera the sets follow (main.js `natEye`): `dir` None and / or `tan_d` 0: no cone (the whole ring).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub position: V3,
    pub dir: Option<V3>,
    /// The tangent of the half-diagonal field of view (0: no cone).
    pub tan_d: f64,
    /// The far clip (0: 1e4).
    pub far: f64,
}

/// main.js `N.place(cam)`: the eye of a perspective camera from its world matrix and projection matrix (three's
/// column-major `elements`): forward = -(third column), normalised; `tanD` from the projection, widened by an off-axis
/// XR eye's skew.
pub fn eye_from_camera(matrix_world: &[f64; 16], projection: &[f64; 16], far: f64) -> Eye {
    let mw = matrix_world;
    let p = projection;
    let d = ngc_core::three::Vector3::new(-mw[8], -mw[9], -mw[10]).normalize();
    let or1 = |v: f64| if v == 0.0 || v.is_nan() { 1.0 } else { v };
    let tan_d = m::hypot2((1.0 + p[8].abs()) / or1(p[0]).abs(), (1.0 + p[9].abs()) / or1(p[5]).abs());
    Eye { position: [mw[12], mw[13], mw[14]], dir: Some([d.x, d.y, d.z]), tan_d, far }
}

/// `viewCone(cam)`: apex, axis and half-angle (the half-diagonal field of view + `CONE_MARGIN`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub a: f64,
}

#[inline]
fn truthy(v: f64) -> bool {
    v != 0.0 && !v.is_nan()
}

/// `viewCone(cam)`: None without a direction or a field of view, or when the cone would be all round.
pub fn view_cone(cam: &Eye) -> Option<Cone> {
    let d = cam.dir?;
    if !truthy(cam.tan_d) {
        return None;
    }
    let a = m::atan(cam.tan_d) + CONE_MARGIN;
    if a >= PI * 0.98 {
        return None;
    }
    Some(Cone { x: cam.position[0], y: cam.position[1], z: cam.position[2], dx: d[0], dy: d[1], dz: d[2], a })
}

/// `inCone(C, x, y, z, r)`: does the sphere (x, y, z, r) touch the cone (always, without one)?
pub fn in_cone(c: Option<&Cone>, x: f64, y: f64, z: f64, r: f64) -> bool {
    let Some(c) = c else { return true };
    let vx = x - c.x;
    let vy = y - c.y;
    let vz = z - c.z;
    let d2 = vx * vx + vy * vy + vz * vz;
    if d2 <= r * r {
        return true;
    }
    let d = d2.sqrt();
    let b = c.a + m::asin(r / d);
    b >= PI || (vx * c.dx + vy * c.dy + vz * c.dz) / d >= m::cos(b)
}

/// The direction and field of view at the last refill (`lastDir`: `{}` until the first mark).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LastDir {
    pub mark: Option<(V3, f64)>,
}

/// `coneMoved(cam, last)`: has the view turned (or zoomed) enough since the last refill?
pub fn cone_moved(cam: &Eye, last: &LastDir) -> bool {
    let Some(d) = cam.dir else { return false };
    if !truthy(cam.tan_d) {
        return false;
    }
    match last.mark {
        None => true,
        Some((l, ltan)) => {
            d[0] * l[0] + d[1] * l[1] + d[2] * l[2] < m::cos(CONE_TURN)
                || (m::atan(cam.tan_d) - m::atan(ltan)).abs() > CONE_TURN * 0.5
        }
    }
}

/// `coneMark(cam, last)`.
pub fn cone_mark(cam: &Eye, last: &mut LastDir) {
    if let Some(d) = cam.dir {
        last.mark = Some((d, cam.tan_d));
    }
}

// ------------------------------------------------------------------------------------------------- instance sets

/// One instanced set's instances (`instanced()`): `p` = aP (x y z scale), `r` = aR (yaw tilt-x tilt-z seed), `c` = aC
/// (colour, linear), `n` instances; `visible` as the JS leaves `mesh.visible`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstSet {
    pub p: Vec<f32>,
    pub r: Vec<f32>,
    pub c: Vec<f32>,
    pub n: usize,
    pub visible: bool,
}

impl InstSet {
    /// `set.begin()`.
    pub fn begin(&mut self) {
        self.n = 0;
        self.p.clear();
        self.r.clear();
        self.c.clear();
    }
    /// `set.push(src, i)`: a tree from a source's records (8 floats a tree, 3 colour floats).
    pub fn push(&mut self, d: &[f32], c: &[f32], i: usize) {
        self.p.extend_from_slice(&d[i * 8..i * 8 + 4]);
        self.r.extend_from_slice(&d[i * 8 + 4..i * 8 + 8]);
        self.c.extend_from_slice(&c[i * 3..i * 3 + 3]);
        self.n += 1;
    }
    /// `pushRaw(set, a, o)`: a clutter instance from a cell's 11-float records.
    pub fn push_raw(&mut self, a: &[f32], o: usize) {
        self.p.extend_from_slice(&a[o..o + 4]);
        self.r.extend_from_slice(&a[o + 4..o + 8]);
        self.c.extend_from_slice(&a[o + 8..o + 11]);
        self.n += 1;
    }
    /// `set.end()`: `instanceCount = n`, visible when not empty.
    pub fn end(&mut self) {
        self.visible = self.n > 0;
    }
}

// ------------------------------------------------------------------------------------------------- the forest

/// The forest's levels, in the JS's order: detail, mid, lite, far.
pub const LEVELS: [&str; 4] = ["detail", "mid", "lite", "far"];
const KINDS: [u8; 4] = [0, 1, 2, 3];

/// A source of trees (`sources.get(id)`): per tree 8 floats (x, y - 0.05, z, scale, yaw, tilt x, tilt z, seed) and a
/// colour; the species; the bounding box in x / z; whether the zone's far set draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub d: Vec<f32>,
    pub c: Vec<f32>,
    pub k: Vec<u8>,
    pub n: usize,
    pub x0: f64,
    pub z0: f64,
    pub x1: f64,
    pub z1: f64,
    pub far: bool,
}

type Src = Rc<RefCell<Source>>;

/// `stats` (the clock fields left out).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForestStats {
    pub trees: usize,
    pub detail: usize,
    pub mid: usize,
    pub far: usize,
    pub frames: usize,
    pub rebuilds: usize,
    pub tris: usize,
    pub far_on: bool,
}

/// A refill in progress (`job`).
struct Job {
    cx: f64,
    cy: f64,
    cz: f64,
    c: Option<Cone>,
    frames: usize,
    srcs: Vec<Src>,
    si: usize,
    i: usize,
    phase: u8,
    d_out: f64,
    m_out: f64,
    m_in: f64,
    f_in: f64,
    lite: bool,
    /// pick[level][kind]: (source, index) in the JS's order; level 0 detail, 1 mid, 2 far
    pick: [[Vec<(Src, usize)>; 4]; 3],
}

/// `createForest(...)`'s state: the sources, the 16 instance sets (`sets[level][kind]`, levels as [`LEVELS`]) and the
/// refill bookkeeping. `tris[level][kind]` is the triangle count of the set's mesh (nature.rs), for the statistics.
pub struct Forest {
    sources: Vec<(String, Src)>,
    pub sets: [[InstSet; 4]; 4],
    pub tris: [[usize; 4]; 4],
    dirty: bool,
    far_dirty: bool,
    last_reach: f64,
    last: V3,
    last_dir: LastDir,
    job: Option<Job>,
    pub stats: ForestStats,
}

impl Forest {
    /// `createForest`: no sources yet; `tris` from the meshes (`crate::nature::tree_geo(kind, level).tris()`, the far
    /// level being the lite mesh).
    pub fn new(tris: [[usize; 4]; 4]) -> Forest {
        Forest {
            sources: Vec::new(),
            sets: Default::default(),
            tris,
            dirty: true,
            far_dirty: true,
            last_reach: 0.0,
            last: [1e9, 0.0, 0.0],
            last_dir: LastDir::default(),
            job: None,
            stats: ForestStats::default(),
        }
    }

    /// The triangle counts of the game's meshes.
    pub fn game_tris() -> [[usize; 4]; 4] {
        use crate::nature::{Level, tree_geo};
        let lv = [Level::Detail, Level::Mid, Level::Lite, Level::Lite];
        lv.map(|l| KINDS.map(|k| tree_geo(k, l).tris()))
    }

    /// The sources' ids in their Map order.
    pub fn source_ids(&self) -> Vec<&str> {
        self.sources.iter().map(|(k, _)| k.as_str()).collect()
    }

    /// `sources.get(id)`.
    pub fn source(&self, id: &str) -> Option<std::cell::Ref<'_, Source>> {
        self.sources.iter().find(|(k, _)| k == id).map(|(_, s)| s.borrow())
    }

    /// `sources.get(id)`, to change its records in place (as the JS's `fell` does; the tests feed the JS's records in).
    pub fn source_mut(&mut self, id: &str) -> Option<std::cell::RefMut<'_, Source>> {
        self.sources.iter().find(|(k, _)| k == id).map(|(_, s)| s.borrow_mut())
    }

    /// Whether a refill job is in progress.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// `add(id, d, kinds, { far })`: trees from x y z scale per tree (`d`, a `Float32Array`) and their species; the
    /// count is `kinds.len()`. An id already there keeps its place in the order (a JS Map).
    pub fn add(&mut self, id: &str, d: &[f32], kinds: &[u8], far: bool) {
        let n = kinds.len();
        let mut dd = vec![0f32; n * 8];
        let mut cc = vec![0f32; n * 3];
        let (mut x0, mut z0, mut x1, mut z1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for i in 0..n {
            let x = d[i * 4] as f64;
            let y = d[i * 4 + 1] as f64;
            let z = d[i * 4 + 2] as f64;
            let s = d[i * 4 + 3] as f64;
            let h1 = fract(m::sin(x * 12.9898 + z * 78.233) * 43758.5453);
            let h2 = fract(h1 * 91.7 + 0.31);
            let h3 = fract(h2 * 53.3 + 0.77);
            let lean = 0.03 + 0.07 * h3;
            let la = h2 * 6.283;
            let rec = [x, y - 0.05, z, s, h1 * 6.283, m::cos(la) * lean, m::sin(la) * lean, h3];
            for (k, v) in rec.iter().enumerate() {
                dd[i * 8 + k] = *v as f32;
            }
            let warm = h2 - 0.5;
            let lum = 0.86 + 0.28 * h1;
            let col = [lum * (1.0 + warm * 0.22), lum * (1.0 + warm * 0.06), lum * (1.0 - warm * 0.2)];
            for (k, v) in col.iter().enumerate() {
                cc[i * 3 + k] = *v as f32;
            }
            x0 = m::min(x0, x);
            x1 = m::max(x1, x);
            z0 = m::min(z0, z);
            z1 = m::max(z1, z);
        }
        let src = Source { d: dd, c: cc, k: kinds.to_vec(), n, x0, z0, x1, z1, far };
        let rc = Rc::new(RefCell::new(src));
        match self.sources.iter_mut().find(|(k, _)| k == id) {
            Some(slot) => slot.1 = rc,
            None => self.sources.push((id.to_string(), rc)),
        }
        self.dirty = true;
        if far {
            self.far_dirty = true;
        }
    }

    /// `remove(id)`.
    pub fn remove(&mut self, id: &str) {
        let before = self.sources.len();
        self.sources.retain(|(k, _)| k != id);
        if self.sources.len() != before {
            self.dirty = true;
        }
    }

    /// `fell(id, i, dx, dz)`: lay a tree over (a tank pushed it): tilt about the horizontal axis across the push.
    pub fn fell(&mut self, id: &str, i: usize, dx: f64, dz: f64) {
        let Some((_, s)) = self.sources.iter().find(|(k, _)| k == id) else { return };
        let mut s = s.borrow_mut();
        let l = m::hypot2(dx, dz);
        let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
        // (a typed-array write past the end is dropped in JS: an index past the source changes nothing)
        if let Some(v) = s.d.get_mut(i * 8 + 5) {
            *v = (dz / l * 1.35) as f32;
        }
        if let Some(v) = s.d.get_mut(i * 8 + 6) {
            *v = (-dx / l * 1.35) as f32;
        }
        self.dirty = true;
        if s.far {
            self.far_dirty = true;
        }
    }

    /// `markDirty()`.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.far_dirty = true;
    }

    fn start_job(&mut self, shared: &NatureShared, cx: f64, cy: f64, cz: f64, reach: f64, c: Option<Cone>) {
        let t = shared.tier;
        self.job = Some(Job {
            cx,
            cy,
            cz,
            c,
            frames: 0,
            srcs: self.sources.iter().map(|(_, s)| s.clone()).collect(),
            si: 0,
            i: 0,
            phase: 0,
            d_out: t.detail_r + t.band + 12.0,
            m_out: m::min(LOD::NEAR + LOD::BLEND, reach) + 12.0,
            m_in: t.detail_r - t.band - 12.0,
            f_in: m::max(0.0, LOD::NEAR - LOD::BLEND - 12.0),
            lite: t.lite_mid,
            pick: Default::default(),
        });
    }

    /// `stepJob(budget)`, with a budget in trees (checked every 256 trees, where the JS reads the clock): true when
    /// the scan is done.
    fn step_job(job: &mut Job, budget: Option<usize>) -> bool {
        let (cx, cy, cz, c, d_out, m_out, m_in, f_in) =
            (job.cx, job.cy, job.cz, job.c, job.d_out, job.m_out, job.m_in, job.f_in);
        let mut n: usize = 0;
        while job.phase < 2 {
            if job.si >= job.srcs.len() {
                job.phase += 1;
                job.si = 0;
                job.i = 0;
                continue;
            }
            let src = job.srcs[job.si].clone();
            let s = src.borrow();
            if job.i == 0 {
                let bx = m::max(m::max(s.x0 - cx, 0.0), cx - s.x1);
                let bz = m::max(m::max(s.z0 - cz, 0.0), cz - s.z1);
                if if job.phase == 0 { bx * bx + bz * bz > m_out * m_out } else { !s.far } {
                    job.si += 1;
                    continue;
                }
            }
            let d = &s.d;
            while job.i < s.n {
                n += 1;
                if n & 255 == 0 && budget.is_some_and(|b| n >= b) {
                    return false;
                }
                let i = job.i;
                let dx = d[i * 8] as f64 - cx;
                let dy = d[i * 8 + 1] as f64 - cy;
                let dz = d[i * 8 + 2] as f64 - cz;
                let dd = dx * dx + dy * dy + dz * dz;
                let sc = d[i * 8 + 3] as f64;
                let k = s.k[i] as usize;
                let (x, y, z) = (d[i * 8] as f64, d[i * 8 + 1] as f64, d[i * 8 + 2] as f64);
                if job.phase == 0 {
                    if dd > m_out * m_out || !in_cone(c.as_ref(), x, y + 2.5 * sc, z, 7.0 * sc + 3.0) {
                        job.i += 1;
                        continue;
                    }
                    if dd < d_out * d_out {
                        job.pick[0][k].push((src.clone(), i));
                    }
                    if dd > m_in * m_in || m_in < 0.0 {
                        job.pick[1][k].push((src.clone(), i));
                    }
                } else {
                    if k == SCRUB as usize
                        || dd < f_in * f_in
                        || !in_cone(c.as_ref(), x, y + 2.5 * sc, z, 4.0 * sc + 2.0)
                    {
                        job.i += 1;
                        continue;
                    }
                    job.pick[2][k].push((src.clone(), i));
                }
                job.i += 1;
            }
            job.si += 1;
            job.i = 0;
        }
        true
    }

    fn commit_job(&mut self) {
        let job = self.job.take().expect("a job");
        self.far_dirty = false;
        let mid_level = if job.lite { 2 } else { 1 };
        let mut tris = 0;
        let (mut nd, mut nm) = (0, 0);
        for k in 0..4 {
            for (pi, lvl) in [(0usize, 0usize), (1, mid_level), (2, 3)] {
                let set = &mut self.sets[lvl][k];
                set.begin();
                for (src, i) in &job.pick[pi][k] {
                    let s = src.borrow();
                    set.push(&s.d, &s.c, *i);
                }
                set.end();
                tris += set.n * self.tris[lvl][k];
            }
            for lv in [1usize, 2] {
                if lv != mid_level {
                    self.sets[lv][k].begin();
                    self.sets[lv][k].end();
                }
            }
            nd += self.sets[0][k].n;
            nm += self.sets[mid_level][k].n;
        }
        let far: usize = (0..4).map(|k| self.sets[3][k].n).sum();
        self.stats.detail = nd;
        self.stats.mid = nm;
        self.stats.far = far;
        self.stats.frames = job.frames;
        self.stats.tris = tris;
        self.stats.trees = job.srcs.iter().map(|s| s.borrow().n).sum();
        self.stats.rebuilds += 1;
    }

    /// `update(cam)` with the refill run to the end in this call.
    pub fn update(&mut self, shared: &NatureShared, cam: &Eye) {
        self.update_sliced(shared, cam, None);
    }

    /// `update(cam)` with the refill's scan limited to about `budget` trees this frame (the JS: 2 ms of the clock); a
    /// refill in progress goes on next frame and is committed whole when its scan ends.
    pub fn update_sliced(&mut self, shared: &NatureShared, cam: &Eye, budget: Option<usize>) {
        let p = cam.position;
        let reach = if truthy(cam.far) { cam.far } else { 1e4 };
        let far_on = reach > LOD::NEAR - LOD::BLEND;
        let dist2 = {
            let dx = p[0] - self.last[0];
            let dy = p[1] - self.last[1];
            let dz = p[2] - self.last[2];
            dx * dx + dy * dy + dz * dz
        };
        if self.job.is_none()
            && (self.dirty || dist2 > 36.0 || (reach - self.last_reach).abs() > 40.0 || cone_moved(cam, &self.last_dir))
        {
            self.dirty = false;
            self.last = p;
            self.last_reach = reach;
            cone_mark(cam, &mut self.last_dir);
            self.start_job(shared, p[0], p[1], p[2], reach, view_cone(cam));
        }
        if let Some(job) = self.job.as_mut() {
            job.frames += 1;
            if Forest::step_job(job, budget) {
                self.commit_job();
            }
        }
        for k in 0..4 {
            self.sets[3][k].visible = far_on && self.sets[3][k].n > 0;
        }
        self.stats.far_on = far_on;
    }
}

// ------------------------------------------------------------------------------------------------- the clutter

/// The clutter's cell size (m).
pub const CELL: f64 = 8.0;
/// The clutter types in the JS's order (`types`).
pub const TYPES: [&str; 4] = ["tuft", "bush", "rock", "stone"];

/// The host's answer at (x, z) (`sample(x, z)`; None: nothing grows here): the rendered ground height, the surface
/// (one of [`cl`]), and the rock colour of the island's geology (linear) when it has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub y: f64,
    pub s: i32,
    pub rock: Option<V3>,
}

/// One generated cell: its instances per type (11 floats each: x y z scale yaw tilt-x tilt-z seed r g b, a
/// `Float32Array`), and its height span (the cone test treats it as a sphere round its middle).
#[derive(Clone, Debug, PartialEq)]
pub struct CellRec {
    pub y: f64,
    pub dy: f64,
    pub t: [Vec<f32>; 4],
    used: bool,
}

/// The clutter's statistics (the clock fields left out).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClutterStats {
    pub cells: usize,
    pub n: [usize; 4],
    pub tris: usize,
}

/// `createClutter(...)`'s state.
pub struct Clutter {
    pub sets: [InstSet; 4],
    /// Triangles per instance (tuft, bush, rock, stone).
    pub tris: [usize; 4],
    cells: HashMap<i64, CellRec>,
    ring_cache: HashMap<i64, Vec<(i64, i64)>>,
    last_i: f64,
    last_j: f64,
    last_y: f64,
    dirty: bool,
    last_dir: LastDir,
    pub stats: ClutterStats,
}

/// `key(i, j)`.
#[inline]
pub fn cell_key(i: i64, j: i64) -> i64 {
    i * 65536 + j
}

/// `gen(ci, cj)`: everything that grows in one cell (whatever the tier: the tier picks by rank at assembly), from 34
/// candidates, each asking `sample` once.
pub fn gen_cell(ci: f64, cj: f64, sample: &mut dyn FnMut(f64, f64) -> Option<Sample>) -> CellRec {
    let h = |a: f64, b: f64| fract(m::sin((ci * 127.1 + cj * 311.7) + a * 74.7 + b * 13.13) * 43758.5453);
    let mut out: [Vec<f64>; 4] = Default::default();
    let stone = lin(0x9a968c);
    let straw = [1.35, 1.12, 0.5];
    let mut put = |t: usize, x: f64, y: f64, z: f64, s: f64, seed: f64, c: V3, tilt: f64| {
        let a = seed * 6.283;
        let b = fract(seed * 17.3) * 6.283;
        out[t].extend_from_slice(&[
            x,
            y,
            z,
            s,
            a,
            m::cos(b) * tilt * fract(seed * 5.1),
            m::sin(b) * tilt * fract(seed * 5.1),
            seed,
            c[0],
            c[1],
            c[2],
        ]);
    };
    for k in 0..34 {
        let kf = k as f64;
        let x = (ci + h(kf, 1.0)) * CELL;
        let z = (cj + h(kf, 2.0)) * CELL;
        let Some(q) = sample(x, z) else { continue };
        let u = h(kf, 3.0);
        let w = h(kf, 4.0);
        let s = q.s;
        let tuft_p = if s == cl::GRASS {
            0.85
        } else if s == cl::MUD {
            0.8
        } else if s == cl::DUNE {
            0.35
        } else if s == cl::DIRT {
            0.25
        } else if s == cl::ROCK {
            0.12
        } else {
            0.0
        };
        let stone_p = if s == cl::SHINGLE {
            0.9
        } else if s == cl::ROCK {
            0.45
        } else if s == cl::DIRT {
            0.3
        } else if s == cl::SAND {
            0.06
        } else {
            0.07
        };
        let rock_p = if s == cl::ROCK {
            0.09
        } else if s == cl::SHINGLE {
            0.04
        } else if s == cl::GRASS {
            0.008
        } else {
            0.004
        };
        let bush_p = if s == cl::GRASS {
            0.012
        } else if s == cl::ROCK {
            0.018
        } else if s == cl::DUNE {
            0.01
        } else {
            0.0
        };
        if u < tuft_p {
            let dry = if s == cl::DUNE {
                0.85
            } else if w < 0.25 {
                0.55
            } else {
                0.0
            };
            let c = mixc([1.0, 1.0, 1.0], straw, dry);
            let base = if s == cl::MUD {
                1.3
            } else if s == cl::DUNE {
                1.1
            } else {
                0.5
            };
            put(0, x, q.y - 0.04, z, base + w * 0.55, h(kf, 5.0), c, 0.15);
        } else if u < tuft_p + stone_p {
            let rc = q.rock.unwrap_or(stone);
            put(3, x, q.y - 0.02, z, 0.07 + w * w * 0.22, h(kf, 6.0), mulc(rc, 0.85 + h(kf, 7.0) * 0.3), 0.4);
        } else if u < tuft_p + stone_p + rock_p {
            let rc = q.rock.unwrap_or(stone);
            put(
                2,
                x,
                q.y - 0.25 * (0.35 + w),
                z,
                0.35 + w * w * 1.1,
                h(kf, 6.0),
                mulc(rc, 0.8 + h(kf, 7.0) * 0.3),
                0.25,
            );
        } else if u < tuft_p + stone_p + rock_p + bush_p {
            let c = [1.2 + w * 0.25, 1.25 + h(kf, 9.0) * 0.15, 1.05];
            put(1, x, q.y - 0.1, z, 0.55 + w * 0.8, h(kf, 8.0), c, 0.08);
        }
    }
    // the cell's height span (types in the JS order: tuft, bush, rock, stone)
    let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
    for o in &out {
        let mut i = 1;
        while i < o.len() {
            y0 = m::min(y0, o[i]);
            y1 = m::max(y1, o[i]);
            i += 11;
        }
    }
    CellRec {
        y: if y0 <= y1 { (y0 + y1) / 2.0 } else { 0.0 },
        dy: if y0 <= y1 { (y1 - y0) / 2.0 } else { 0.0 },
        t: out.map(|v| v.iter().map(|&x| x as f32).collect()),
        used: false,
    }
}

impl Clutter {
    /// `createClutter`: `tris` per instance of tuft, bush, rock, stone (`crate::nature::clutter_geos()`).
    pub fn new(tris: [usize; 4]) -> Clutter {
        Clutter {
            sets: Default::default(),
            tris,
            cells: HashMap::new(),
            ring_cache: HashMap::new(),
            last_i: 1e9,
            last_j: 1e9,
            last_y: 1e9,
            dirty: true,
            last_dir: LastDir::default(),
            stats: ClutterStats::default(),
        }
    }

    /// The triangle counts of the game's clutter meshes.
    pub fn game_tris() -> [usize; 4] {
        crate::nature::clutter_geos().map(|b| b.tris())
    }

    /// `reset()`: forget every cell (a tier change).
    pub fn reset(&mut self) {
        self.cells.clear();
        self.dirty = true;
    }

    /// `markDirty()`.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// A generated cell, if cached.
    pub fn cell(&self, i: i64, j: i64) -> Option<&CellRec> {
        self.cells.get(&cell_key(i, j))
    }

    /// The number of cached cells.
    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    /// `update(cam)`: every cell missing in reach is generated in this call.
    pub fn update(&mut self, shared: &NatureShared, cam: &Eye, sample: &mut dyn FnMut(f64, f64) -> Option<Sample>) {
        self.update_limited(shared, cam, sample, None);
    }

    /// `update(cam)` generating at most `max_gen` new cells (the JS: until 4 ms of generation have passed); what is
    /// missing comes next frame (the refill stays dirty). True when the sets were refilled.
    pub fn update_limited(
        &mut self,
        shared: &NatureShared,
        cam: &Eye,
        sample: &mut dyn FnMut(f64, f64) -> Option<Sample>,
        max_gen: Option<usize>,
    ) -> bool {
        let t = shared.tier;
        let rr = t.clutter_r;
        let p = cam.position;
        let ci = (p[0] / CELL).floor();
        let cj = (p[2] / CELL).floor();
        let yq = m::round(p[1] / 4.0);
        let turned = cone_moved(cam, &self.last_dir);
        if !self.dirty && !turned && ci == self.last_i && cj == self.last_j && yq == self.last_y {
            return false;
        }
        cone_mark(cam, &mut self.last_dir);
        let c = view_cone(cam);
        let ground = sample(p[0], p[2]);
        let above = m::max(0.0, p[1] - ground.map(|g| g.y).unwrap_or(0.0));
        let reach = if above < rr { (rr * rr - above * above).sqrt() } else { 0.0 };
        let n = (reach / CELL).ceil() + 1.0;
        for s in &mut self.sets {
            s.begin();
        }
        let dens = [t.grass, t.bush, t.rocks, t.rocks];
        let mut complete = true;
        let mut gens = 0usize;
        let ni = n as i64;
        let order = self.ring_cache.entry(ni).or_insert_with(|| {
            let w = 2 * ni + 1;
            let mut o: Vec<(i64, i64)> = (0..w * w).map(|k| (k % w - ni, k.div_euclid(w) - ni)).collect();
            // a consistent comparator: V8's sort is stable, and so is sort_by
            o.sort_by_key(|a| a.0 * a.0 + a.1 * a.1);
            o
        });
        if reach > 0.0 {
            for &(di, dj) in order.iter() {
                let i = ci as i64 + di;
                let j = cj as i64 + dj;
                let x = (i as f64 + 0.5) * CELL - p[0];
                let z = (j as f64 + 0.5) * CELL - p[2];
                if x * x + z * z > (reach + CELL) * (reach + CELL) {
                    continue;
                }
                let key = cell_key(i, j);
                let cell = match self.cells.entry(key) {
                    std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::hash_map::Entry::Vacant(e) => {
                        if max_gen.is_some_and(|b| gens >= b) {
                            complete = false;
                            continue;
                        }
                        gens += 1;
                        e.insert(gen_cell(i as f64, j as f64, sample))
                    }
                };
                cell.used = true;
                if !in_cone(
                    c.as_ref(),
                    (i as f64 + 0.5) * CELL,
                    cell.y,
                    (j as f64 + 0.5) * CELL,
                    CELL * 0.71 + 2.5 + cell.dy,
                ) {
                    continue;
                }
                for (ti, a) in cell.t.iter().enumerate() {
                    let d = dens[ti];
                    let mut o = 0;
                    while o < a.len() {
                        if fract(a[o + 7] as f64 * 7.31) < d {
                            self.sets[ti].push_raw(a, o);
                        }
                        o += 11;
                    }
                }
            }
        }
        for (ti, s) in self.sets.iter_mut().enumerate() {
            s.end();
            self.stats.n[ti] = s.n;
        }
        // forget cells well out of reach
        let w = (2 * ni + 2) as usize;
        if self.cells.len() > 4 * w * w + 64 {
            self.cells.retain(|_, c| c.used);
        }
        for c in self.cells.values_mut() {
            c.used = false;
        }
        self.last_i = ci;
        self.last_j = cj;
        self.last_y = yq;
        self.dirty = !complete;
        self.stats.cells = self.cells.len();
        self.stats.tris = (0..4).map(|ti| self.sets[ti].n * self.tris[ti]).sum();
        true
    }
}
