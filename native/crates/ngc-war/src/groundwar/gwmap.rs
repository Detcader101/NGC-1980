//! units/groundwar/gwmap.js: one battle map per island. Each island gets a height grid (`Float32Array`) baked a few
//! rows per tick the first time a battle needs it; until it is done the live terrain function answers. The obstacles
//! (the island's structures) are kept by the map, and the RUNAWAY world query over them ([`Prepared`]) is rebuilt
//! lazily when they change or when the grid becomes ready, behind a facade ([`IslandMap::with_world`]) that sees the
//! map's height as it is at the time of the call.
//!
//! **The bake budget is an input.** The JS bakes rows until `ms` milliseconds of wall-clock time have passed
//! (`maps.tick(ctx.bakeMs ?? 2)` every ground-war step: a JS defect, see findings/native-war.md: when a map turns
//! ready, and so everything after it, depends on the machine). [`IslandMaps::tick`] takes the number of rows to bake
//! instead: the JS's check comes after each row, so a tick bakes at least one row, and a map whose last row was the
//! last of the budget turns ready on the next tick (as in the JS). A replay gives the rows the JS baked.
//!
//! The terrain function is not owned: every call that may read it takes it (`terrain`), as the JS's closure reads
//! main.js's `terrainH`.

use std::cell::{OnceCell, RefCell};
use std::collections::VecDeque;

use ngc_core::jsmath::{hypot2, max, round};
use ngc_core::jsutil::js_num_str;

use crate::runaway::rwworld::{ObKind, Obstacle, Prepared, World};

/// What a battle map reads of an island: its centre and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Isle {
    pub x: f64,
    pub z: f64,
    pub r: f64,
}

/// One island's map (`M`).
#[derive(Debug)]
pub struct IslandMap {
    /// the island (an index into [`IslandMaps::isles`])
    pub isle: usize,
    pub x0: f64,
    pub z0: f64,
    pub n: usize,
    pub half: f64,
    res: f64,
    /// the height grid, `n * n`, row by row (z), each row west to east (x)
    pub grid: Vec<f32>,
    /// rows baked so far
    pub rows: usize,
    pub ready: bool,
    /// `M.obstacles`: kept across the query's rebuilds (their bases, read on the first build, and their walk stamps
    /// stay with them, as the JS's objects do)
    obstacles: RefCell<Vec<Obstacle>>,
    key: String,
    /// `M.inner`, built on first use
    inner: OnceCell<Prepared>,
}

impl IslandMap {
    /// `M.inside(x, z)`.
    pub fn inside(&self, x: f64, z: f64) -> bool {
        let e = (self.n - 1) as f64 * self.res;
        x > self.x0 && z > self.z0 && x < self.x0 + e && z < self.z0 + e
    }
    /// `M.height(x, z)`: the live terrain until the grid is ready, then the grid (bilinear) inside its box.
    pub fn height(&self, terrain: &dyn Fn(f64, f64) -> f64, x: f64, z: f64) -> f64 {
        if !self.ready {
            return terrain(x, z);
        }
        let (fx, fz) = ((x - self.x0) / self.res, (z - self.z0) / self.res);
        let (i, j) = (fx.floor(), fz.floor());
        let n = self.n;
        if i < 0.0 || j < 0.0 || i >= (n - 1) as f64 || j >= (n - 1) as f64 {
            return terrain(x, z);
        }
        let (u, v) = (fx - i, fz - j);
        let k = j as usize * n + i as usize;
        let g = |k: usize| self.grid[k] as f64;
        g(k) * (1.0 - u) * (1.0 - v) + g(k + 1) * u * (1.0 - v) + g(k + n) * (1.0 - u) * v + g(k + n + 1) * u * v
    }
    /// `M.water(x, z)`.
    pub fn water(&self, terrain: &dyn Fn(f64, f64) -> f64, x: f64, z: f64) -> bool {
        self.height(terrain, x, z) < 0.35
    }
    /// Whether the query is built (`M.inner`).
    pub fn inner_built(&self) -> bool {
        self.inner.get().is_some()
    }
    /// `cur()`: the query's prepared obstacles, built now over the map's height if there is none.
    pub fn prepared(&self, terrain: &dyn Fn(f64, f64) -> f64) -> &Prepared {
        self.inner.get_or_init(|| {
            let h = |x: f64, z: f64| self.height(terrain, x, z);
            let w = |x: f64, z: f64| self.water(terrain, x, z);
            let obs = self.obstacles.borrow().clone();
            let p = Prepared::new(&h, Some(&w), obs);
            // makeWorldQuery writes the bases onto M.obstacles themselves: a rebuild keeps them
            for (a, b) in self.obstacles.borrow_mut().iter_mut().zip(&p.obstacles) {
                a.y = b.y;
            }
            p
        })
    }
    /// `M.world`: the facade, over the map's height as it is now (the query built if it is not).
    pub fn with_world<R>(&self, terrain: &dyn Fn(f64, f64) -> f64, f: impl FnOnce(&World) -> R) -> R {
        let p = self.prepared(terrain);
        let h = |x: f64, z: f64| self.height(terrain, x, z);
        let w = |x: f64, z: f64| self.water(terrain, x, z);
        f(&World::view(&h, Some(&w), p))
    }
    /// `M.inner = null` (the obstacles keep what the query wrote on them: bases, walk stamps).
    fn drop_inner(&mut self) {
        if let Some(p) = self.inner.take() {
            for (a, b) in self.obstacles.get_mut().iter_mut().zip(&p.obstacles) {
                a.stamp.set(b.stamp.get());
            }
        }
    }
}

/// `createIslandMaps({ terrainH, islands, res, pad })`.
#[derive(Debug)]
pub struct IslandMaps {
    pub isles: Vec<Isle>,
    res: f64,
    pad: f64,
    /// one slot per island
    maps: Vec<Option<IslandMap>>,
    /// the maps in the order they were made (the JS Map's order)
    order: Vec<usize>,
    queue: VecDeque<usize>,
    // the cell index for `at`: each 40 m cell keeps the islands whose reach touches it
    at_c: f64,
    at_e: f64,
    at_n: f64,
    cells: Vec<Vec<usize>>,
}

impl IslandMaps {
    /// `res` defaults to 2 m, `pad` to 50 m.
    pub fn new(isles: Vec<Isle>, res: Option<f64>, pad: Option<f64>) -> IslandMaps {
        let (res, pad) = (res.unwrap_or(2.0), pad.unwrap_or(50.0));
        let at_c = 40.0;
        let mut ext: f64 = 0.0;
        for i in &isles {
            ext = max(max(ext, i.x.abs() + i.r + pad), i.z.abs() + i.r + pad);
        }
        let at_e = (ext / at_c).ceil() * at_c;
        let at_n = round(2.0 * at_e / at_c);
        let mut cells = Vec::new();
        let mut j = 0.0;
        while j < at_n {
            let mut i = 0.0;
            while i < at_n {
                let cx = -at_e + (i + 0.5) * at_c;
                let cz = -at_e + (j + 0.5) * at_c;
                let h = at_c * 0.7072;
                cells.push(
                    (0..isles.len())
                        .filter(|&k| {
                            let s = &isles[k];
                            hypot2(cx - s.x, cz - s.z) < s.r + pad * 0.6 + h
                        })
                        .collect(),
                );
                i += 1.0;
            }
            j += 1.0;
        }
        let maps = (0..isles.len()).map(|_| None).collect();
        IslandMaps { isles, res, pad, maps, order: Vec::new(), queue: VecDeque::new(), at_c, at_e, at_n, cells }
    }

    fn make(&mut self, k: usize) {
        let s = self.isles[k];
        let half = s.r + self.pad;
        let (x0, z0) = (s.x - half, s.z - half);
        let n = (2.0 * half / self.res).ceil() as usize + 1;
        self.maps[k] = Some(IslandMap {
            isle: k,
            x0,
            z0,
            n,
            half,
            res: self.res,
            grid: vec![0.0; n * n],
            rows: 0,
            ready: false,
            obstacles: RefCell::new(Vec::new()),
            key: String::new(),
            inner: OnceCell::new(),
        });
        self.order.push(k);
        self.queue.push_back(k);
    }

    /// `maps.get(I)`: the island's map, made (and queued for baking) if it has none.
    pub fn get(&mut self, k: usize) -> &mut IslandMap {
        if self.maps[k].is_none() {
            self.make(k);
        }
        self.maps[k].as_mut().unwrap()
    }
    /// The island's map if it has one (no map is made).
    pub fn map(&self, k: usize) -> Option<&IslandMap> {
        self.maps[k].as_ref()
    }
    /// `maps.has(I)`.
    pub fn has(&self, k: usize) -> bool {
        self.maps[k].is_some()
    }
    /// The maps in the order they were made (`maps.maps`).
    pub fn maps(&self) -> impl Iterator<Item = &IslandMap> {
        self.order.iter().map(|&k| self.maps[k].as_ref().unwrap())
    }

    /// `at(x, z)`: the island a point is on (its bake reach, the nearest of several), or none.
    pub fn at(&self, x: f64, z: f64) -> Option<usize> {
        let ci = ((x + self.at_e) / self.at_c).floor();
        let cj = ((z + self.at_e) / self.at_c).floor();
        let all: Vec<usize>;
        let list: &[usize] = if ci >= 0.0 && cj >= 0.0 && ci < self.at_n && cj < self.at_n {
            &self.cells[(cj * self.at_n + ci) as usize]
        } else {
            all = (0..self.isles.len()).collect();
            &all
        };
        let (mut best, mut bd) = (None, 1e9);
        for &k in list {
            let s = &self.isles[k];
            let d = hypot2(x - s.x, z - s.z);
            if d < s.r + self.pad * 0.6 && d < bd {
                bd = d;
                best = Some(k);
            }
        }
        best
    }

    /// `maps.tick(ms)` with the budget given as rows: bake up to `rows` rows (at least one) of the queued maps in
    /// order; a map turns ready (its query to be rebuilt over the grid) when a tick finds all its rows baked. True
    /// when nothing is left to bake.
    pub fn tick(&mut self, terrain: &dyn Fn(f64, f64) -> f64, rows: usize) -> bool {
        let mut baked = 0usize;
        while let Some(&k) = self.queue.front() {
            let res = self.res;
            let m = self.maps[k].as_mut().unwrap();
            let n = m.n;
            while m.rows < n {
                let j = m.rows;
                m.rows += 1;
                let z = m.z0 + j as f64 * res;
                for i in 0..n {
                    m.grid[j * n + i] = terrain(m.x0 + i as f64 * res, z) as f32;
                }
                baked += 1;
                if baked >= rows {
                    return false;
                }
            }
            m.ready = true;
            m.drop_inner();
            self.queue.pop_front();
        }
        true
    }
    /// Brings a map to a recorded bake progress (a replay's loader): made if it has none, baked up to `rows` rows
    /// (rows already baked stay: the progress only goes forward), and ready (its query dropped, out of the queue) when
    /// `ready`. A map ready already stays ready.
    pub fn restore(&mut self, terrain: &dyn Fn(f64, f64) -> f64, k: usize, rows: usize, ready: bool) {
        let res = self.res;
        let m = self.get(k);
        let n = m.n;
        while m.rows < rows.min(n) {
            let j = m.rows;
            m.rows += 1;
            let z = m.z0 + j as f64 * res;
            for i in 0..n {
                m.grid[j * n + i] = terrain(m.x0 + i as f64 * res, z) as f32;
            }
        }
        if ready && !m.ready {
            m.ready = true;
            m.drop_inner();
            self.queue.retain(|q| *q != k);
        }
    }
    /// `bakeAll()`.
    pub fn bake_all(&mut self, terrain: &dyn Fn(f64, f64) -> f64) {
        while !self.tick(terrain, usize::MAX) {}
    }

    /// `setObstacles(I, list)`: false when the list is the one the map's built query already has (by kind, rounded
    /// position and height); else the map takes copies (their bases cleared: they are read from the map's height
    /// when the query is built) and drops its query.
    pub fn set_obstacles(&mut self, k: usize, list: Vec<Obstacle>) -> bool {
        let key = list
            .iter()
            .map(|o| {
                format!(
                    "{}{},{},{}",
                    if o.kind == ObKind::Box { "box" } else { "cyl" },
                    js_num_str(round(o.x)),
                    js_num_str(round(o.z)),
                    js_num_str(o.h)
                )
            })
            .collect::<Vec<_>>()
            .join("|");
        let m = self.get(k);
        if key == m.key && m.inner_built() {
            return false;
        }
        m.key = key;
        *m.obstacles.get_mut() = list
            .into_iter()
            .map(|mut o| {
                o.y = None;
                o
            })
            .collect();
        m.inner = OnceCell::new();
        true
    }
}
