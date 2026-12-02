//! Sea navigation: a port of `createNav` in `game/js/world.js`. Ships route over a coarse grid of deep-water cells
//! (A*), so carriers sail round islands instead of beaching; paths are smoothed by line of sight.
//!
//! The A* keeps its costs in a `Float32Array` (`g`): the port stores `f32` and compares the `f64` sum with it as the
//! JS does. The open list is an unsorted array searched linearly, the chosen entry replaced by the last one: the same
//! here (`swap_remove`), so ties are broken the same way.

use ngc_core::jsmath::{hypot2, max, min, sign};

use crate::sites::BOUND;

/// The deep-water grid and its queries.
#[derive(Clone, Debug)]
pub struct Nav {
    pub n: usize,
    pub cell: f64,
    /// 1 where a ship of the given draft fits (with the margin), row-major (z, then x).
    pub ok: Vec<u8>,
}

/// `createNav(heightAt)` with the defaults: 40 m cells, a 5 m draft, a 14 m margin.
pub fn create_nav(height_at: &mut dyn FnMut(f64, f64) -> f64) -> Nav {
    create_nav_with(height_at, 20.0 * BOUND / 1280.0, -5.0, 14.0)
}

/// `createNav(heightAt, { cell, draft, margin })`.
pub fn create_nav_with(height_at: &mut dyn FnMut(f64, f64) -> f64, cell: f64, draft: f64, margin: f64) -> Nav {
    let n = (2.0 * BOUND / cell).ceil() as usize;
    let mut ok = vec![0u8; n * n];
    let cx = |i: usize| -BOUND + (i as f64 + 0.5) * cell;
    let offs = [
        (0.0, 0.0),
        (margin, 0.0),
        (-margin, 0.0),
        (0.0, margin),
        (0.0, -margin),
        (margin, margin),
        (-margin, -margin),
        (margin, -margin),
        (-margin, margin),
    ];
    for j in 0..n {
        for i in 0..n {
            let x = cx(i);
            let z = cx(j);
            let mut wet = x.abs() < BOUND - 25.0 && z.abs() < BOUND - 25.0;
            for (ox, oz) in offs {
                if wet && height_at(x + ox, z + oz) > draft {
                    wet = false;
                }
            }
            ok[j * n + i] = wet as u8;
        }
    }
    Nav { n, cell, ok }
}

impl Nav {
    #[inline]
    fn cx(&self, i: usize) -> f64 {
        -BOUND + (i as f64 + 0.5) * self.cell
    }

    /// `idx(x, z)`: the cell of a point, clamped to the grid.
    #[inline]
    fn idx(&self, x: f64, z: f64) -> (i64, i64) {
        let n1 = (self.n - 1) as f64;
        (
            min(n1, max(0.0, ((x + BOUND) / self.cell).floor())) as i64,
            min(n1, max(0.0, ((z + BOUND) / self.cell).floor())) as i64,
        )
    }

    #[inline]
    fn wet_cell(&self, a: i64, b: i64) -> bool {
        let n = self.n as i64;
        a >= 0 && b >= 0 && a < n && b < n && self.ok[(b * n + a) as usize] != 0
    }

    fn nearest_wet(&self, i: i64, j: i64) -> (i64, i64) {
        let n = self.n as i64;
        if self.ok[(j * n + i) as usize] != 0 {
            return (i, j);
        }
        for r in 1..n {
            for dj in -r..=r {
                for di in -r..=r {
                    if di.abs().max(dj.abs()) != r {
                        continue;
                    }
                    let (a, b) = (i + di, j + dj);
                    if a >= 0 && b >= 0 && a < n && b < n && self.ok[(b * n + a) as usize] != 0 {
                        return (a, b);
                    }
                }
            }
        }
        (i, j)
    }

    /// `wet(x, z)`.
    pub fn wet(&self, x: f64, z: f64) -> bool {
        let (i, j) = self.idx(x, z);
        self.ok[(j * self.n as i64 + i) as usize] != 0
    }

    /// `nearestWater(x, z)`: the centre of the nearest wet cell.
    pub fn nearest_water(&self, x: f64, z: f64) -> (f64, f64) {
        let (i, j) = self.idx(x, z);
        let (a, b) = self.nearest_wet(i, j);
        (self.cx(a as usize), self.cx(b as usize))
    }

    /// `lineClear`: every grid cell the segment touches is wet (a corner crossing needs both side cells wet).
    pub fn line_clear(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> bool {
        let (mut i, mut j) = self.idx(x0, z0);
        let (ti, tj) = self.idx(x1, z1);
        let cell = self.cell;
        let dx = x1 - x0;
        let dz = z1 - z0;
        let sx = sign(dx);
        let sz = sign(dz);
        let tx = if dx != 0.0 { cell / dx.abs() } else { f64::INFINITY };
        let tz = if dz != 0.0 { cell / dz.abs() } else { f64::INFINITY };
        let mut nx = if dx != 0.0 {
            (-BOUND + (i as f64 + (if sx > 0.0 { 1.0 } else { 0.0 })) * cell - x0) / dx
        } else {
            f64::INFINITY
        };
        let mut nz = if dz != 0.0 {
            (-BOUND + (j as f64 + (if sz > 0.0 { 1.0 } else { 0.0 })) * cell - z0) / dz
        } else {
            f64::INFINITY
        };
        let (si, sj) = (sx as i64, sz as i64);
        for _ in 0..2 * self.n + 2 {
            if !self.wet_cell(i, j) {
                return false;
            }
            if i == ti && j == tj {
                return true;
            }
            if (nx - nz).abs() < 1e-10 {
                if !self.wet_cell(i + si, j) || !self.wet_cell(i, j + sj) {
                    return false;
                }
                i += si;
                j += sj;
                nx += tx;
                nz += tz;
            } else if nx < nz {
                i += si;
                nx += tx;
            } else {
                j += sj;
                nz += tz;
            }
        }
        false
    }

    /// `path(x0, z0, x1, z1)`: world-space waypoints, smoothed by line of sight.
    pub fn path(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        let n = self.n;
        let ni = n as i64;
        let (a0, b0) = self.idx(x0, z0);
        let (si, sj) = self.nearest_wet(a0, b0);
        let (a1, b1) = self.idx(x1, z1);
        let (ti, tj) = self.nearest_wet(a1, b1);
        let s = (sj * ni + si) as usize;
        let t = (tj * ni + ti) as usize;
        let mut g = vec![1e9f32; n * n];
        let mut from = vec![-1i32; n * n];
        let mut closed = vec![0u8; n * n];
        let mut open: Vec<usize> = vec![s];
        g[s] = 0.0;
        // (the heuristic of a cell is the same every time it is asked: cached per cell, and the best entry's f kept
        // while the open list is scanned. The same comparisons on the same numbers as the JS's scan: a speed-up only)
        let mut hc = vec![f64::NAN; n * n];
        let mut hh = |k: usize| {
            if hc[k].is_nan() {
                hc[k] = hypot2((k % n) as f64 - ti as f64, (k / n) as f64 - tj as f64);
            }
            hc[k]
        };
        let mut guard = 0;
        while !open.is_empty() && {
            let gv = guard;
            guard += 1;
            gv < 20000
        } {
            let mut bi = 0;
            let mut bf = g[open[0]] as f64 + hh(open[0]);
            for k in 1..open.len() {
                let f = g[open[k]] as f64 + hh(open[k]);
                if f < bf {
                    bi = k;
                    bf = f;
                }
            }
            let c = open.swap_remove(bi);
            if c == t {
                break;
            }
            if closed[c] != 0 {
                continue;
            }
            closed[c] = 1;
            let ci = (c % n) as i64;
            let cj = (c / n) as i64;
            for dj in -1i64..=1 {
                for di in -1i64..=1 {
                    if di == 0 && dj == 0 {
                        continue;
                    }
                    let (a, b) = (ci + di, cj + dj);
                    if a < 0 || b < 0 || a >= ni || b >= ni {
                        continue;
                    }
                    let k = (b * ni + a) as usize;
                    if self.ok[k] == 0 || closed[k] != 0 {
                        continue;
                    }
                    if di != 0
                        && dj != 0
                        && (self.ok[(cj * ni + a) as usize] == 0 || self.ok[(b * ni + ci) as usize] == 0)
                    {
                        continue; // no squeezing diagonally between two land cells
                    }
                    let ng = g[c] as f64 + (if di != 0 && dj != 0 { 1.414 } else { 1.0 });
                    if ng < g[k] as f64 {
                        g[k] = ng as f32;
                        from[k] = c as i32;
                        open.push(k);
                    }
                }
            }
        }
        if from[t] < 0 && t != s {
            return vec![(x1, z1)];
        }
        let mut cells = Vec::new();
        let mut k = t as i64;
        while k != -1 {
            let ku = k as usize;
            cells.push((self.cx(ku % n), self.cx(ku / n)));
            if ku == s {
                break;
            }
            k = from[ku] as i64;
        }
        cells.reverse();
        {
            let (oi, oj) = self.idx(x1, z1);
            if self.ok[(oj * ni + oi) as usize] != 0 && !cells.is_empty() {
                let l = cells.len();
                cells[l - 1] = (x1, z1); // the exact goal when it is open water
            }
        }
        let mut out = Vec::new();
        let (mut ax, mut az) = (x0, z0);
        for k in 0..cells.len() {
            if let Some(&nx) = cells.get(k + 1)
                && self.line_clear(ax, az, nx.0, nx.1)
            {
                continue; // skip cells we can see past
            }
            out.push(cells[k]);
            (ax, az) = cells[k];
        }
        if out.is_empty() { vec![(x1, z1)] } else { out }
    }
}
